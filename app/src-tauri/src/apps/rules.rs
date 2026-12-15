//! Pure rules for the Store app remover: the listing parse, tags, input checks and the PowerShell
//! scripts. Package names and paths reach a script only after `valid_id` / `valid_location`.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tag {
    Safe,
    Caution,
    LeaveOn,
}

#[derive(Debug, Deserialize)]
pub struct Known {
    name: String,
    display: String,
    tag: Tag,
    why: String,
}

pub fn known() -> &'static [Known] {
    static K: OnceLock<Vec<Known>> = OnceLock::new();
    K.get_or_init(|| serde_json::from_str(include_str!("catalog.json")).expect("apps catalog.json is valid (tested)"))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    name: String,
    full_name: String,
    family: String,
    publisher: Option<String>,
    version: Option<String>,
    location: Option<String>,
    display: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct App {
    pub name: String,
    pub full_name: String,
    pub family: String,
    pub display: String,
    pub publisher: String,
    pub version: String,
    pub location: String,
    pub tag: Option<Tag>,
    pub why: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Outcome {
    pub id: String,
    pub ok: bool,
    #[serde(default)]
    pub message: String,
}

/// `ConvertTo-Json` writes nothing for no items and a bare object for one.
fn many<T: for<'de> Deserialize<'de>>(json: &str) -> Result<Vec<T>, String> {
    let s = json.trim().trim_start_matches('\u{feff}');
    match s.chars().next() {
        None => Ok(Vec::new()),
        Some('[') => serde_json::from_str(s).map_err(|e| format!("cannot read the app list: {e}")),
        _ => serde_json::from_str(s).map(|one| vec![one]).map_err(|e| format!("cannot read the app list: {e}")),
    }
}

/// The `CN=` part of a package publisher, or the whole string.
pub fn publisher_cn(p: &str) -> String {
    p.split(',').find_map(|part| part.trim().strip_prefix("CN=")).unwrap_or(p).trim().to_string()
}

fn rank(t: Option<Tag>) -> u8 {
    match t {
        Some(Tag::Safe) => 0,
        Some(Tag::Caution) => 1,
        None => 2,
        Some(Tag::LeaveOn) => 3,
    }
}

/// Removable apps from the listing script, tagged from `known`, safe first then by name.
pub fn parse(json: &str, known: &[Known]) -> Result<Vec<App>, String> {
    let mut apps: Vec<App> = many::<Raw>(json)?
        .into_iter()
        .filter(|r| valid_id(&r.full_name) && valid_id(&r.family))
        .map(|r| {
            let k = known.iter().find(|k| k.name.eq_ignore_ascii_case(&r.name));
            let display = r.display.filter(|d| !d.trim().is_empty()).or_else(|| k.map(|k| k.display.clone())).unwrap_or_else(|| r.name.clone());
            App {
                display,
                publisher: publisher_cn(r.publisher.as_deref().unwrap_or("")),
                version: r.version.unwrap_or_default(),
                location: r.location.unwrap_or_default(),
                tag: k.map(|k| k.tag),
                why: k.map(|k| k.why.clone()),
                name: r.name,
                full_name: r.full_name,
                family: r.family,
            }
        })
        .collect();
    apps.sort_by(|a, b| rank(a.tag).cmp(&rank(b.tag)).then_with(|| a.display.to_lowercase().cmp(&b.display.to_lowercase())));
    apps.dedup_by(|a, b| a.full_name == b.full_name);
    Ok(apps)
}

pub fn outcomes(json: &str) -> Result<Vec<Outcome>, String> {
    many(json)
}

/// A package full name or family name: letters, digits and `. _ - ~` only.
pub fn valid_id(s: &str) -> bool {
    (1..=255).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-~".contains(c))
}

/// An install folder under one of `roots`, made only of characters a script cannot misread (an
/// allowlist: PowerShell also treats curly quotes as quotes), with no parent step.
pub fn valid_location(loc: &str, roots: &[&Path]) -> bool {
    let plain = loc.chars().all(|c| c.is_ascii_alphanumeric() || r"\:._-~ ()".contains(c));
    let bad = !plain || loc.split('\\').any(|p| p == "..");
    let lower = loc.to_lowercase();
    !bad && roots.iter().any(|r| {
        let r = r.to_string_lossy().trim_end_matches('\\').to_lowercase();
        !r.is_empty() && lower.starts_with(&format!("{r}\\"))
    })
}

const PRELUDE: &str = "$ProgressPreference='SilentlyContinue'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; ";

pub fn list_script() -> String {
    format!(
        "{PRELUDE}$start=@{{}}; Get-StartApps | ForEach-Object {{ $f=($_.AppID -split '!')[0]; if(-not $start.ContainsKey($f)){{ $start[$f]=$_.Name }} }}; \
         Get-AppxPackage -PackageTypeFilter Main,Bundle | Where-Object {{ -not $_.NonRemovable -and -not $_.IsFramework -and [string]$_.SignatureKind -ne 'System' }} | \
         ForEach-Object {{ [pscustomobject]@{{ name=$_.Name; fullName=$_.PackageFullName; family=$_.PackageFamilyName; publisher=$_.Publisher; version=[string]$_.Version; location=$_.InstallLocation; display=$start[$_.PackageFamilyName] }} }} | \
         ConvertTo-Json -Compress"
    )
}

fn quoted(items: &[&str]) -> String {
    items.iter().map(|s| format!("'{s}'")).collect::<Vec<_>>().join(",")
}

fn each(items: &str, body: &str) -> String {
    format!(
        "{PRELUDE}$out=@(); foreach($p in @({items})){{ try {{ {body}; $out+=[pscustomobject]@{{id=$p;ok=$true;message=''}} }} catch {{ $out+=[pscustomobject]@{{id=$p;ok=$false;message=$_.Exception.Message}} }} }}; \
         ConvertTo-Json -Compress -InputObject @($out)"
    )
}

/// Removes each package for this user only; ids must pass `valid_id`.
pub fn remove_script(full_names: &[&str]) -> Result<String, String> {
    match full_names.iter().find(|s| !valid_id(s)) {
        Some(bad) => Err(format!("{bad:?} is not a package name")),
        None => Ok(each(&quoted(full_names), "Remove-AppxPackage -Package $p -ErrorAction Stop")),
    }
}

/// Registers each install folder's manifest again; folders must pass `valid_location`.
pub fn restore_script(locations: &[&str], roots: &[&Path]) -> Result<String, String> {
    match locations.iter().find(|l| !valid_location(l, roots)) {
        Some(bad) => Err(format!("{bad:?} is not an app install folder")),
        None => Ok(each(&quoted(locations), "Add-AppxPackage -Register (Join-Path $p 'AppxManifest.xml') -DisableDevelopmentMode -ErrorAction Stop")),
    }
}

/// The Store page that reinstalls a family whose files are gone.
pub fn store_link(family: &str) -> Option<String> {
    valid_id(family).then(|| format!("ms-windows-store://pdp/?PFN={family}"))
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
