//! Command-line parsing and the `--out` result file for the GPU write subcommands, which the app
//! runs elevated through UAC (spec F9). The elevated CLI writes to a path the unelevated app chose,
//! so `--out` is created fresh (never an existing file or link) and refused when it or its folder
//! is a junction or symlink. Curve deltas come on the command line, never from a file the
//! unelevated side could rewrite before this process reads it.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use supercharge_core::protocol::{ErrorCode, FanPoint, HistoryRange, Request, Response, MAX_VF_POINTS};

pub const USAGE: &str = "usage: supercharge-cli ping | optimize | history day|week
  | set-gpu [--power W] [--core MHz] [--mem MHz] --out <file>
  | set-fan --points 40:30,80:90 --out <file>   (--points \"\" = auto)
  | set-curve --deltas 800000:15000,900000:-30000 --out <file>   (uV:kHz, at most 256)
  | reset-gpu --out <file>
  [--server-pid <pid>]";

pub enum Command {
    Ping,
    Optimize,
    History(HistoryRange),
    /// A GPU write; the outcome goes to `out`.
    Write { request: Request, out: PathBuf },
}

/// The value after `name`, if the flag is present.
pub fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn number<T: std::str::FromStr>(args: &[String], name: &str) -> Result<Option<T>, String> {
    flag(args, name).map(|v| v.parse().map_err(|_| format!("{name} needs a number, got {v:?}"))).transpose()
}

/// `40:30,80:90` as (temp C, speed %) points; empty means hand the fans back to the driver.
pub fn fan_points(s: &str) -> Result<Vec<FanPoint>, String> {
    s.split(',')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let bad = || format!("fan point {p:?} is not temp:speed");
            let (t, v) = p.split_once(':').ok_or_else(bad)?;
            Ok(FanPoint { temp_c: t.trim().parse().map_err(|_| bad())?, speed_pct: v.trim().parse().map_err(|_| bad())? })
        })
        .collect()
}

/// `800000:15000,900000:-30000` as (microvolts, delta kHz) pairs, at most `MAX_VF_POINTS`.
pub fn curve_deltas(s: &str) -> Result<Vec<(u32, i32)>, String> {
    let pairs: Vec<(u32, i32)> = s
        .split(',')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let bad = || format!("curve point {p:?} is not uv:delta_khz");
            let (uv, d) = p.split_once(':').ok_or_else(bad)?;
            Ok((uv.trim().parse().map_err(|_| bad())?, d.trim().parse().map_err(|_| bad())?))
        })
        .collect::<Result<_, String>>()?;
    if pairs.len() > MAX_VF_POINTS {
        return Err(format!("{} curve points; at most {MAX_VF_POINTS}", pairs.len()));
    }
    Ok(pairs)
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    let request = match args.first().map(String::as_str) {
        Some("ping") => return Ok(Command::Ping),
        Some("optimize") => return Ok(Command::Optimize),
        Some("history") => {
            return match args.get(1).map(String::as_str) {
                Some("day") => Ok(Command::History(HistoryRange::Day)),
                Some("week") => Ok(Command::History(HistoryRange::Week)),
                _ => Err("usage: supercharge-cli history day|week".into()),
            }
        }
        Some("set-gpu") => Request::SetGpu {
            power_limit_w: number(args, "--power")?,
            core_offset_mhz: number(args, "--core")?,
            mem_offset_mhz: number(args, "--mem")?,
        },
        Some("set-fan") => Request::SetFanCurve { points: fan_points(flag(args, "--points").ok_or("--points is required")?)? },
        Some("set-curve") => Request::SetVfCurve { deltas: curve_deltas(flag(args, "--deltas").ok_or("--deltas is required")?)? },
        Some("reset-gpu") => Request::ResetGpu,
        _ => return Err(USAGE.into()),
    };
    let out = flag(args, "--out").ok_or("--out <file> is required")?;
    Ok(Command::Write { request, out: PathBuf::from(out) })
}

/// The `--out` body: `{"ok":true,"gpu":{...}}` or `{"ok":false,"message":"..."}`.
pub fn outcome(reply: Result<Response, String>) -> String {
    let failed = |m: &str| serde_json::json!({ "ok": false, "message": m });
    let v = match reply {
        Ok(Response::Applied { gpu }) => serde_json::json!({ "ok": true, "gpu": gpu }),
        Ok(Response::Error { code, detail }) => {
            let what = match code {
                ErrorCode::NeedsElevation => "GPU changes need administrator rights (the UAC prompt)",
                ErrorCode::NoGpu => "no supported NVIDIA GPU was found",
                ErrorCode::ReadbackMismatch => "the GPU did not keep the change, so Supercharger put back what it wrote",
                ErrorCode::BadRequest => "the service refused the request; it may be older than this app",
            };
            match detail {
                Some(d) => failed(&format!("{what} ({d})")),
                None => failed(what),
            }
        }
        Ok(other) => failed(&format!("unexpected reply: {other:?}")),
        Err(e) => failed(&e),
    };
    v.to_string()
}

fn final_path(p: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(p).ok()
}

fn place(p: &Path) -> String {
    let s = p.display().to_string().replace('/', "\\");
    let s = match s.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => s.strip_prefix(r"\\?\").unwrap_or(&s).to_string(),
    };
    s.trim_end_matches('\\').to_lowercase()
}

/// An absolute path whose file and folder are where they say they are: `resolve` gives the final
/// location with every link followed, and a link at any level above the file moves it.
pub fn check_path(path: &Path, resolve: impl Fn(&Path) -> Option<PathBuf>) -> Result<(), String> {
    if !path.is_absolute() {
        return Err(format!("{} is not an absolute path", path.display()));
    }
    let linked = |p: &Path| resolve(p).is_some_and(|r| place(&r) != place(p));
    let folder = path.parent().unwrap_or(path);
    if resolve(folder).is_none() {
        return Err(format!("refusing {}: its folder cannot be resolved", path.display()));
    }
    if linked(path) || linked(folder) {
        return Err(format!("refusing {}: it or a folder above it is a junction or link", path.display()));
    }
    Ok(())
}

/// Creates `path` new (fails if anything is already there). Done before the request is sent,
/// so a write never applies without a place for its result.
pub fn create_out(path: &Path) -> Result<File, String> {
    check_path(path, final_path)?;
    OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| format!("cannot create {}: {e}", path.display()))
}

pub fn write_out(path: &Path, body: &str) -> Result<(), String> {
    create_out(path)?.write_all(body.as_bytes()).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use supercharge_core::protocol::GpuState;

    fn argv(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    fn value(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn cli_set_gpu_set_fan_and_reset_parse() {
        let Ok(Command::Write { request, out }) = parse(&argv(r"set-gpu --power 200 --mem -50 --out C:\t\o.json")) else { panic!() };
        assert_eq!(request, Request::SetGpu { power_limit_w: Some(200), core_offset_mhz: None, mem_offset_mhz: Some(-50) });
        assert_eq!(out, PathBuf::from(r"C:\t\o.json"));
        let mut auto = argv("set-fan --points");
        auto.extend(["".into(), "--out".into(), "o".into()]);
        let Ok(Command::Write { request, .. }) = parse(&auto) else { panic!() };
        assert_eq!(request, Request::SetFanCurve { points: vec![] });
        assert_eq!(fan_points("40:30,80:90").unwrap(), [FanPoint { temp_c: 40, speed_pct: 30 }, FanPoint { temp_c: 80, speed_pct: 90 }]);
        assert!(fan_points("40-30").is_err() && fan_points("400:30").is_err());
        assert!(matches!(parse(&argv("reset-gpu --out o")), Ok(Command::Write { request: Request::ResetGpu, .. })));
        assert!(parse(&argv("reset-gpu")).is_err(), "--out is required");
        assert!(parse(&argv("set-gpu --power lots --out o")).is_err());
    }

    #[test]
    fn cli_set_curve_takes_deltas_on_the_command_line() {
        let Ok(Command::Write { request, .. }) = parse(&argv("set-curve --deltas 700000:-15000,712500:30000 --out o")) else { panic!() };
        assert_eq!(request, Request::SetVfCurve { deltas: vec![(700_000, -15_000), (712_500, 30_000)] });
        assert_eq!(curve_deltas("").unwrap(), []);
        assert!(curve_deltas("700000-15000").is_err() && curve_deltas("-5:10").is_err() && curve_deltas("1:x").is_err());
        let max = vec!["800000:0"; MAX_VF_POINTS].join(",");
        assert_eq!(curve_deltas(&max).unwrap().len(), MAX_VF_POINTS);
        assert!(curve_deltas(&format!("{max},800000:0")).is_err(), "257 points");
        assert!(parse(&argv("set-curve --file c.json --out o")).is_err(), "no file input any more");
    }

    #[test]
    fn cli_outcome_shapes_match_the_app() {
        let gpu = GpuState { power_limit_w: 200, core_offset_mhz: 105, mem_offset_mhz: 0, fan_auto: true, curve_deltas: 3 };
        assert_eq!(
            value(&outcome(Ok(Response::Applied { gpu }))),
            json!({"ok": true, "gpu": {"power_limit_w": 200, "core_offset_mhz": 105, "mem_offset_mhz": 0, "fan_auto": true, "curve_deltas": 3}})
        );
        for code in [ErrorCode::NeedsElevation, ErrorCode::NoGpu, ErrorCode::ReadbackMismatch, ErrorCode::BadRequest] {
            let v = value(&outcome(Ok(Response::err(code))));
            assert!(v["ok"] == false && v["message"].as_str().is_some_and(|m| !m.is_empty()) && v.get("gpu").is_none(), "{code:?}");
        }
        let v = value(&outcome(Ok(Response::err_detail(ErrorCode::ReadbackMismatch, "power limit: wrote 200 W, card reads 215 W"))));
        assert!(v["message"].as_str().is_some_and(|m| m.ends_with("(power limit: wrote 200 W, card reads 215 W)")), "{v}");
        assert_eq!(value(&outcome(Err("the Supercharge service is not running".into()))), json!({"ok": false, "message": "the Supercharge service is not running"}));
    }

    /// A resolver where everything under `C:\Users\h` is really under `D:\vault`; the rest is itself.
    fn vault(p: &Path) -> Option<PathBuf> {
        match p.strip_prefix(r"C:\Users\h") {
            Ok(rest) => Some(Path::new(r"D:\vault").join(rest)),
            Err(_) => Some(p.to_path_buf()),
        }
    }

    #[test]
    fn out_paths_refuse_a_link_at_any_level_above_the_file() {
        assert!(check_path(Path::new(r"C:\Users\h\AppData\Local\Temp\o.json"), vault).is_err(), "a junction four levels up");
        assert!(check_path(Path::new(r"C:\Users\h\o.json"), vault).is_err(), "a junction at the parent");
        assert!(check_path(Path::new(r"C:\Users\other\AppData\Local\Temp\o.json"), vault).is_ok());
    }

    #[test]
    fn out_paths_refuse_a_file_that_is_itself_a_link_a_folder_that_cannot_be_resolved_and_relative_paths() {
        let leaf_linked = |p: &Path| Some(if p == Path::new(r"C:\t\o.json") { PathBuf::from(r"C:\Windows\o.json") } else { p.to_path_buf() });
        assert!(check_path(Path::new(r"C:\t\o.json"), leaf_linked).is_err(), "the file is a link");
        assert!(check_path(Path::new(r"C:\t\o.json"), |_| None).is_err(), "folder cannot be resolved");
        assert!(check_path(Path::new("o.json"), |p| Some(p.to_path_buf())).is_err(), "relative");
    }

    #[test]
    fn out_paths_accept_a_folder_whose_final_path_is_the_same_place_spelled_differently() {
        let verbatim = |p: &Path| Some(PathBuf::from(format!(r"\\?\{}", p.display().to_string().to_uppercase())));
        assert!(check_path(Path::new(r"C:\Users\h\Temp\o.json"), verbatim).is_ok());
        let unc = |p: &Path| p.extension().is_none().then(|| PathBuf::from(r"\\?\UNC\srv\share\t"));
        assert!(check_path(Path::new(r"\\srv\share\t\o.json"), unc).is_ok());
    }

    #[test]
    fn a_real_junction_above_the_out_file_is_refused() {
        let root = final_path(&std::env::temp_dir()).unwrap().join(format!("supercharge-junction-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (real, link) = (root.join("real"), root.join("link"));
        std::fs::create_dir_all(real.join("sub")).unwrap();
        let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&real).output();
        if !made.is_ok_and(|o| o.status.success()) {
            eprintln!("skipped: a junction could not be made here");
            std::fs::remove_dir_all(&root).unwrap();
            return;
        }
        assert!(create_out(&link.join("sub").join("o.json")).is_err(), "through the junction");
        assert!(!real.join("sub").join("o.json").exists(), "nothing was written through it");
        assert!(create_out(&real.join("sub").join("o.json")).is_ok(), "the real folder works");
        std::fs::remove_dir(&link).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn out_is_created_fresh_and_never_overwrites() {
        let path = final_path(&std::env::temp_dir()).unwrap().join(format!("supercharge-cli-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        write_out(&path, "{}").unwrap();
        assert!(write_out(&path, "x").is_err(), "an existing file is refused");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
        std::fs::remove_file(&path).unwrap();
    }
}
