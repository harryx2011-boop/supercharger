//! Which `supercharge-cli.exe` may be started as administrator. The elevated launchers (the app's
//! `apply.rs` and the MCP's `agent/elevated.rs`) used the file beside the running program with no
//! check, so a copy of the app in a user-writable folder could plant its own and the UAC prompt
//! would look like Supercharger's. A release build now needs the CLI to sit in the folder the
//! installer uses (HKLM ProgramFilesDir\Supercharger), the same rule the service has (R2).
//! Debug builds skip it: a dev run starts from `target\debug`.

use std::path::{Path, PathBuf};

use supercharge_tweaks::reg::{self, Data};

const INSTALL_DIR: &str = "Supercharger";
const CLI_EXE: &str = "supercharge-cli.exe";

/// Whether `cli` is the installed copy under `program_files`; `debug` builds pass anywhere.
pub fn trusted(cli: &Path, program_files: &Path, debug: bool) -> bool {
    let want = program_files.join(INSTALL_DIR).join(CLI_EXE);
    debug || cli.as_os_str().to_string_lossy().eq_ignore_ascii_case(&want.to_string_lossy())
}

/// The Program Files folder from HKLM, which only admins can write; never the `ProgramFiles`
/// environment variable, which a user can set.
fn program_files() -> Result<PathBuf, String> {
    match reg::read(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion", "ProgramFilesDir")? {
        Data::Sz(s) if !s.is_empty() => Ok(PathBuf::from(s)),
        _ => Err("cannot read Program Files from the registry".into()),
    }
}

/// `supercharge-cli.exe` beside the running program, when it may be started as administrator.
pub fn cli_exe() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(CLI_EXE))).ok_or("cannot find Supercharger's folder")?;
    if !cfg!(debug_assertions) && !trusted(&exe, &program_files()?, false) {
        return Err(format!("{} is not in Supercharger's install folder under Program Files, so it will not be started as administrator; install Supercharger and run that copy", exe.display()));
    }
    Ok(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s1_only_the_installed_cli_may_be_started_as_administrator_in_a_release_build() {
        let pf = Path::new(r"C:\Program Files");
        assert!(trusted(Path::new(r"C:\Program Files\Supercharger\supercharge-cli.exe"), pf, false));
        assert!(trusted(Path::new(r"c:\program files\supercharger\SUPERCHARGE-CLI.EXE"), pf, false));
        for bad in [
            r"C:\Users\harry\Downloads\Supercharger\supercharge-cli.exe",
            r"C:\devprojects\Supercharge\target\release\supercharge-cli.exe",
            r"C:\Program Files\Supercharger2\supercharge-cli.exe",
            r"C:\Program Files\Supercharger\other.exe",
        ] {
            assert!(!trusted(Path::new(bad), pf, false), "{bad}");
        }
    }

    #[test]
    fn s2_a_debug_build_runs_from_its_own_target_folder() {
        assert!(trusted(Path::new(r"C:\devprojects\Supercharge\target\debug\supercharge-cli.exe"), Path::new(r"C:\Program Files"), true));
    }

    #[test]
    fn s3_program_files_comes_from_the_machine_registry() {
        let pf = program_files().expect("ProgramFilesDir in HKLM");
        assert!(pf.is_absolute() && pf.ends_with("Program Files"), "{}", pf.display());
    }
}
