//! Adds the `supercharger` MCP entry to a coding agent's config (Claude Code `~/.claude.json`,
//! Codex `~/.codex/config.toml`, Gemini `~/.gemini/settings.json`). Every other entry stays; the
//! file is backed up first and each write is logged for the Safety page. A file that does not
//! parse is left alone.

use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

pub const NAME: &str = "supercharger";
const SECTION: &str = "[mcp_servers.supercharger]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Client {
    ClaudeCode,
    Codex,
    Gemini,
}

pub const CLIENTS: [Client; 3] = [Client::ClaudeCode, Client::Codex, Client::Gemini];

impl Client {
    pub fn id(self) -> &'static str {
        match self {
            Client::ClaudeCode => "claude_code",
            Client::Codex => "codex",
            Client::Gemini => "gemini",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Client::ClaudeCode => "Claude Code",
            Client::Codex => "Codex",
            Client::Gemini => "Gemini CLI",
        }
    }

    pub fn parse(id: &str) -> Option<Client> {
        CLIENTS.into_iter().find(|c| c.id() == id)
    }

    /// The config file, and the folder whose presence means the agent is installed.
    pub fn paths(self, home: &Path) -> (PathBuf, PathBuf) {
        match self {
            Client::ClaudeCode => (home.join(".claude.json"), home.join(".claude")),
            Client::Codex => (home.join(".codex").join("config.toml"), home.join(".codex")),
            Client::Gemini => (home.join(".gemini").join("settings.json"), home.join(".gemini")),
        }
    }
}

pub fn configured(client: Client, text: &str) -> bool {
    match client {
        Client::Codex => text.lines().any(|l| l.trim() == SECTION),
        _ => serde_json::from_str::<Value>(text).is_ok_and(|v| v["mcpServers"].get(NAME).is_some()),
    }
}

/// TOML: a literal string unless the path holds a quote, then a basic string.
fn toml_string(s: &str) -> String {
    if s.contains('\'') { format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")) } else { format!("'{s}'") }
}

/// `text` with the entry added or replaced.
pub fn with_entry(client: Client, text: &str, exe: &str) -> Result<String, String> {
    if client == Client::Codex {
        let mut out: Vec<&str> = vec![];
        let mut skipping = false;
        for line in text.lines() {
            let t = line.trim();
            if t.starts_with('[') {
                skipping = t == SECTION;
            }
            if !skipping {
                out.push(line);
            }
        }
        while out.last().is_some_and(|l| l.trim().is_empty()) {
            out.pop();
        }
        let head = if out.is_empty() { String::new() } else { format!("{}\n\n", out.join("\n")) };
        return Ok(format!("{head}{SECTION}\ncommand = {}\nargs = []\n", toml_string(exe)));
    }
    let mut v: Value = if text.trim().is_empty() { json!({}) } else { serde_json::from_str(text).map_err(|e| format!("the file is not valid JSON ({e}), so it was left alone"))? };
    let root = v.as_object_mut().ok_or("the file is not a JSON object, so it was left alone")?;
    let servers = root.entry("mcpServers").or_insert_with(|| Value::Object(Map::new())).as_object_mut().ok_or("mcpServers is not an object, so the file was left alone")?;
    let entry = match client {
        Client::ClaudeCode => json!({ "type": "stdio", "command": exe, "args": [] }),
        _ => json!({ "command": exe, "args": [] }),
    };
    servers.insert(NAME.into(), entry);
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}

pub struct Written {
    pub backup: Option<PathBuf>,
}

pub fn write(client: Client, path: &Path, exe: &str, t: u64) -> Result<Written, String> {
    let shown = path.display();
    let old = match std::fs::read_to_string(path) {
        Ok(s) => Some(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("cannot read {shown}: {e}")),
    };
    let new = with_entry(client, old.as_deref().unwrap_or(""), exe)?;
    let backup = match &old {
        Some(_) => {
            let b = (1..)
                .map(|n| PathBuf::from(if n == 1 { format!("{}.supercharger-{t}.bak", path.display()) } else { format!("{}.supercharger-{t}-{n}.bak", path.display()) }))
                .find(|b| !b.exists())
                .unwrap_or_default();
            std::fs::copy(path, &b).map_err(|e| format!("cannot back up {shown}, so nothing changed: {e}"))?;
            Some(b)
        }
        None => None,
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let tmp = PathBuf::from(format!("{}.supercharger.tmp", path.display()));
    std::fs::write(&tmp, new).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot replace {shown}: {e}"))?;
    Ok(Written { backup })
}

/// `%LOCALAPPDATA%\Supercharger\agent-configs.json`, read by the Safety page.
pub fn log_path() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Supercharger").join("agent-configs.json")
}

pub fn log_to(log: &Path, client: &str, path: &Path, backup: Option<&Path>, t: u64) -> Result<(), String> {
    let mut rows: Vec<Value> = std::fs::read_to_string(log).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    rows.push(json!({ "client": client, "path": path.display().to_string(), "backup": backup.map(|b| b.display().to_string()), "t": t }));
    if let Some(dir) = log.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(log, serde_json::to_string_pretty(&rows).unwrap_or_default()).map_err(|e| format!("cannot write {}: {e}", log.display()))
}
