//! Where the big folders are (plan 2026-11-09-v0.3, goal 8): Steam games from each library in
//! `libraryfolders.vdf` and its `appmanifest_*.acf`, Epic games from the launcher's manifests,
//! and the model folders of Ollama (`OLLAMA_MODELS`), Hugging Face (`HF_HOME`) and LM Studio
//! (`downloadsFolder` in `~/.lmstudio/settings.json`). File contents are data: only paths and
//! sizes are read from them.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
}

/// The `"path"` of every library in `libraryfolders.vdf`.
enum Tok {
    Str(String),
    Open,
    Close,
}

fn tokens(text: &str) -> Option<Vec<Tok>> {
    let (mut out, mut it) = (vec![], text.chars());
    while let Some(c) = it.next() {
        match c {
            '"' => {
                let mut s = String::new();
                loop {
                    match it.next()? {
                        '"' => break,
                        '\\' => s.push(it.next()?),
                        c => s.push(c),
                    }
                }
                out.push(Tok::Str(s));
            }
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            _ => {}
        }
    }
    Some(out)
}

/// `(depth, key, value)` of every key with a plain value in a Valve KeyValues text.
fn pairs(text: &str) -> Vec<(usize, String, String)> {
    let toks = tokens(text).unwrap_or_default();
    let (mut out, mut i, mut depth) = (vec![], 0, 0usize);
    while i < toks.len() {
        match (&toks[i], toks.get(i + 1)) {
            (Tok::Str(k), Some(Tok::Str(v))) => {
                out.push((depth, k.clone(), v.clone()));
                i += 2;
            }
            (Tok::Str(_), Some(Tok::Open)) => {
                depth += 1;
                i += 2;
            }
            (Tok::Close, _) => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// A single folder name: no separators, no drive, not `.` or `..`.
fn plain_name(s: &str) -> bool {
    !s.is_empty() && s != "." && s != ".." && !s.contains(['\\', '/', ':'])
}

pub fn vdf_libraries(text: &str) -> Vec<PathBuf> {
    pairs(text).into_iter().filter(|(d, k, _)| *d == 2 && k == "path").map(|(_, _, v)| PathBuf::from(v)).filter(|p| p.is_absolute()).collect()
}

/// A Steam game from its `appmanifest_<id>.acf`, under `library`.
pub fn acf_game(text: &str, library: &Path) -> Option<Game> {
    let p = pairs(text);
    let get = |key: &str| p.iter().find(|(d, k, _)| *d == 1 && k == key).map(|(_, _, v)| v.as_str());
    let appid = get("appid").filter(|a| !a.is_empty() && a.bytes().all(|b| b.is_ascii_digit()))?;
    let dir = get("installdir").filter(|d| plain_name(d))?;
    let bytes = get("SizeOnDisk").and_then(|s| s.parse().ok()).unwrap_or(0);
    Some(Game { id: format!("steam:{appid}"), name: get("name").unwrap_or(dir).into(), path: library.join(r"steamapps\common").join(dir), bytes })
}

/// An Epic game from a launcher `.item` manifest; add-ons hidden in the launcher are skipped.
pub fn epic_game(text: &str) -> Option<Game> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let hidden = v["AppCategories"].as_array().is_some_and(|a| a.iter().any(|c| c == "hidden"));
    if hidden || v["bIsIncompleteInstall"] == true {
        return None;
    }
    let app = v["AppName"].as_str().filter(|a| !a.is_empty() && a.len() <= 64 && a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))?;
    let path = PathBuf::from(v["InstallLocation"].as_str()?);
    path.is_absolute().then_some(())?;
    Some(Game { id: format!("epic:{app}"), name: v["DisplayName"].as_str().unwrap_or(app).into(), path, bytes: v["InstallSize"].as_u64().unwrap_or(0) })
}

fn setting(value: Option<&str>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|p| p.is_absolute())
}

pub fn ollama_dir(env: Option<&str>, home: &Path) -> PathBuf {
    setting(env).unwrap_or_else(|| home.join(r".ollama\models"))
}

pub fn hf_dir(env: Option<&str>, home: &Path) -> PathBuf {
    setting(env).unwrap_or_else(|| home.join(r".cache\huggingface"))
}

pub fn lmstudio_dir(settings: Option<&str>, home: &Path) -> PathBuf {
    let v: Option<serde_json::Value> = settings.and_then(|s| serde_json::from_str(s).ok());
    setting(v.as_ref().and_then(|v| v["downloadsFolder"].as_str())).unwrap_or_else(|| home.join(r".lmstudio\models"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VDF: &str = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"228980"		"83186284"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"label"		"games \"fast\""
		"apps"
		{
			"322170"		"336130896"
		}
	}
}"#;

    const ACF: &str = r#""AppState"
{
	"appid"		"322170"
	"name"		"Geometry Dash"
	"installdir"		"Geometry Dash"
	"SizeOnDisk"		"336130896"
	"InstalledDepots"
	{
		"322171"
		{
			"manifest"		"1"
			"size"		"5"
		}
	}
}"#;

    #[test]
    fn c4_steam_libraries_and_games_parse_from_fixtures() {
        assert_eq!(vdf_libraries(VDF), [PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"D:\SteamLibrary")]);
        let g = acf_game(ACF, Path::new(r"D:\SteamLibrary")).unwrap();
        assert_eq!(g, Game { id: "steam:322170".into(), name: "Geometry Dash".into(), path: PathBuf::from(r"D:\SteamLibrary\steamapps\common\Geometry Dash"), bytes: 336_130_896 });
        assert_eq!(acf_game(&ACF.replace("\"installdir\"\t\t\"Geometry Dash\"", "\"installdir\"\t\t\"..\\\\..\\\\Windows\""), Path::new(r"D:\L")), None, "an installdir that leaves the library");
        assert_eq!(acf_game(&ACF.replace("322170", "12ab"), Path::new(r"D:\L")), None);
        assert_eq!(acf_game("not a manifest", Path::new(r"D:\L")), None);
        assert!(vdf_libraries("{ broken").is_empty());
    }

    #[test]
    fn c4_epic_manifests_parse_and_hidden_add_ons_are_skipped() {
        let fortnite = r#"{"FormatVersion":0,"bIsIncompleteInstall":false,"DisplayName":"Fortnite","InstallLocation":"C:\\Program Files\\Epic Games\\Fortnite","InstallSize":66832853778,"AppName":"Fortnite","AppCategories":["games","applications"]}"#;
        assert_eq!(epic_game(fortnite).unwrap(), Game { id: "epic:Fortnite".into(), name: "Fortnite".into(), path: PathBuf::from(r"C:\Program Files\Epic Games\Fortnite"), bytes: 66_832_853_778 });
        assert_eq!(epic_game(&fortnite.replace("[\"games\",\"applications\"]", "[\"hidden\"]")), None);
        assert_eq!(epic_game(&fortnite.replace("\"bIsIncompleteInstall\":false", "\"bIsIncompleteInstall\":true")), None);
        assert_eq!(epic_game(&fortnite.replace("\"AppName\":\"Fortnite\"", "\"AppName\":\"../x\"")), None);
        assert_eq!(epic_game(&fortnite.replace(r"C:\\Program Files", r"relative")), None, "not an absolute path");
        assert_eq!(epic_game("{"), None);
    }

    #[test]
    fn c4_ai_model_folders_follow_their_settings() {
        let home = Path::new(r"C:\Users\h");
        assert_eq!(ollama_dir(Some(r"E:\models"), home), PathBuf::from(r"E:\models"));
        assert_eq!(ollama_dir(None, home), PathBuf::from(r"C:\Users\h\.ollama\models"));
        assert_eq!(ollama_dir(Some(""), home), PathBuf::from(r"C:\Users\h\.ollama\models"));
        assert_eq!(hf_dir(Some(r"D:\hf-cache"), home), PathBuf::from(r"D:\hf-cache"));
        assert_eq!(hf_dir(None, home), PathBuf::from(r"C:\Users\h\.cache\huggingface"));
        assert_eq!(lmstudio_dir(Some(r#"{"language":"en","downloadsFolder":"F:\\lm\\models"}"#), home), PathBuf::from(r"F:\lm\models"));
        assert_eq!(lmstudio_dir(Some(r#"{"language":"en"}"#), home), PathBuf::from(r"C:\Users\h\.lmstudio\models"));
        assert_eq!(lmstudio_dir(Some("not json"), home), PathBuf::from(r"C:\Users\h\.lmstudio\models"));
        assert_eq!(lmstudio_dir(None, home), PathBuf::from(r"C:\Users\h\.lmstudio\models"));
    }
}
