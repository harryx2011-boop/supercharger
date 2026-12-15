//! Which processes cpu_lower must leave alone (ResourceManager `cpu/protect.mjs`, from AetherRM's
//! protect list): Windows itself, the window in front, games, the protect list, anything listening
//! on a port, what a protected app started, and this server's own parents.

use std::collections::{HashMap, HashSet};

use supercharge_core::games::GAMES;

use crate::agent::sys::Proc;

const NEVER: &[&str] = &["system", "system idle process", "registry", "smss.exe", "csrss.exe", "wininit.exe", "services.exe", "lsass.exe", "winlogon.exe", "memory compression"];
const GUARD: &[(&str, &str)] = &[
    ("explorer.exe", "Windows shell"),
    ("dwm.exe", "Windows desktop compositor"),
    ("svchost.exe", "Windows service host"),
    ("sihost.exe", "Windows shell host"),
    ("fontdrvhost.exe", "Windows font driver host"),
    ("msmpeng.exe", "Windows Defender"),
];
/// Session roots and the shell: what they start is not shielded by them.
const NO_SHIELD: &[&str] = &["explorer.exe", "code.exe", "code-insiders.exe", "claude.exe"];

enum Name {
    Prefix(&'static [&'static str]),
    Contains(&'static str),
    Exact(&'static [&'static str]),
    Any,
}

/// A label, a lower-case name test, and lower-case command-line pieces (`\` as the separator).
struct Rule(&'static str, Name, &'static [&'static str]);

const RULES: &[Rule] = &[
    Rule("Discord", Name::Prefix(&["discord"]), &[r"\discord\", r"\discordptb\", r"\discordcanary\"]),
    Rule("llama-server", Name::Prefix(&["llama-server"]), &[]),
    Rule("Roblox", Name::Contains("roblox"), &[]),
    Rule("Geometry Dash", Name::Prefix(&["geometrydash"]), &[]),
    Rule("Spotify", Name::Prefix(&["spotify"]), &[]),
    Rule("Steam", Name::Prefix(&["steam"]), &[]),
    Rule("Epic Games launcher", Name::Prefix(&["epicgameslauncher", "epicwebhelper", "fortnitelauncher", "easyanticheat"]), &[]),
    Rule("Battle.net", Name::Prefix(&["battle.net"]), &[r"\battle.net\"]),
    Rule("EA app", Name::Prefix(&["eadesktop", "eabackgroundservice", "ealauncher", "origin"]), &[]),
    Rule("Ubisoft Connect", Name::Prefix(&["upc", "ubisoftconnect", "uplaywebcore"]), &[]),
    Rule("Riot or GOG launcher", Name::Prefix(&["riotclientservices", "riotclientux", "galaxyclient"]), &[]),
    Rule("Wispr Flow", Name::Contains("wispr"), &[]),
    Rule("Harness script under ~/.claude/scripts", Name::Any, &[r"\.claude\scripts\"]),
    Rule("Medal clip recorder", Name::Prefix(&["medal"]), &[]),
    Rule("Task Manager or Process Explorer", Name::Prefix(&["taskmgr", "procexp"]), &[]),
    Rule("Windows WMI host", Name::Prefix(&["wmiprvse"]), &[]),
    Rule("VS Code", Name::Exact(&["code.exe", "code-insiders.exe"]), &[]),
    Rule("Browser", Name::Exact(&["firefox.exe", "chrome.exe", "chrome-headless-shell.exe", "msedge.exe", "msedgewebview2.exe", "brave.exe", "opera.exe", "vivaldi.exe"]), &[]),
    Rule("Windows audio engine", Name::Exact(&["audiodg.exe"]), &[]),
    Rule("OBS Studio", Name::Prefix(&["obs"]), &[]),
    Rule("Zoom", Name::Prefix(&["zoom"]), &[]),
    Rule("Microsoft Teams", Name::Exact(&["ms-teams.exe", "teams.exe"]), &[]),
    Rule("Claude Code", Name::Exact(&["claude.exe"]), &["anthropic.claude-code", r"@anthropic-ai\claude-code", r"\claude.exe"]),
    Rule("Claude Desktop", Name::Any, &[r"windowsapps\claude_"]),
];

const PORTS: &[(u16, &str)] = &[(9400, "Proton"), (7402, "Helix Extract"), (7400, "Helix"), (7440, "Helix Search"), (9700, "Aether"), (9300, "qmd"), (9500, "QoL"), (9000, "Voice Core"), (7700, "HyperGL MCP")];

impl Name {
    fn hit(&self, name: &str) -> bool {
        match self {
            Name::Prefix(p) => p.iter().any(|p| name.starts_with(p)),
            Name::Contains(c) => name.contains(c),
            Name::Exact(e) => e.contains(&name),
            Name::Any => false,
        }
    }
}

pub struct World {
    ports_of: HashMap<u32, Vec<u16>>,
    serving: HashSet<u32>,
    self_chain: HashSet<u32>,
    foreground: Option<u32>,
    cmds: HashMap<u32, String>,
    shielded: HashMap<u32, String>,
}

/// Parents of `pid`, nearest first; a parent that started after the child is a reused pid, not a parent.
fn chain(by_pid: &HashMap<u32, &Proc>, p: &Proc) -> Vec<u32> {
    let mut out = vec![];
    let mut cur = p;
    while let Some(up) = by_pid.get(&cur.ppid).filter(|up| up.pid != cur.pid && up.start_ms <= cur.start_ms && !out.contains(&up.pid) && out.len() < 64) {
        out.push(up.pid);
        cur = up;
    }
    out
}

impl World {
    pub fn build(procs: &[Proc], cmds: &HashMap<u32, String>, ports: &[(u32, u16)], foreground: Option<u32>, self_pid: u32) -> World {
        let by_pid: HashMap<u32, &Proc> = procs.iter().map(|p| (p.pid, p)).collect();
        let mut w = World { ports_of: HashMap::new(), serving: HashSet::new(), self_chain: HashSet::from([self_pid]), foreground, cmds: HashMap::new(), shielded: HashMap::new() };
        w.cmds = cmds.iter().map(|(pid, c)| (*pid, c.to_lowercase().replace('/', "\\"))).collect();
        for &(pid, port) in ports {
            w.ports_of.entry(pid).or_default().push(port);
            if let Some(p) = by_pid.get(&pid) {
                w.serving.insert(pid);
                w.serving.extend(chain(&by_pid, p));
            }
        }
        if let Some(me) = by_pid.get(&self_pid) {
            w.self_chain.extend(chain(&by_pid, me));
        }
        for p in procs {
            if NO_SHIELD.contains(&p.name.to_lowercase().as_str()) {
                continue;
            }
            let Some(why) = w.own(p) else { continue };
            for c in procs.iter().filter(|c| c.pid != p.pid && chain(&by_pid, c).contains(&p.pid)) {
                w.shielded.entry(c.pid).or_insert_with(|| format!("Below {} (pid {}): {why}", p.name, p.pid));
            }
        }
        w
    }

    fn own(&self, p: &Proc) -> Option<String> {
        let name = p.name.to_lowercase();
        if p.pid <= 4 {
            return Some("Windows kernel process".into());
        }
        if NEVER.contains(&name.as_str()) {
            return Some("Core Windows process".into());
        }
        if let Some((_, label)) = GUARD.iter().find(|(n, _)| *n == name) {
            return Some((*label).into());
        }
        if self.foreground == Some(p.pid) {
            return Some("Owns the window in front (a game, a call or a video)".into());
        }
        if let Some(g) = GAMES.iter().find(|g| g.exe.eq_ignore_ascii_case(&name)) {
            return Some(format!("{} is a game", g.name));
        }
        let cmd = self.cmds.get(&p.pid).map_or("", String::as_str);
        if let Some(Rule(label, ..)) = RULES.iter().find(|Rule(_, n, c)| n.hit(&name) || (!cmd.is_empty() && c.iter().any(|piece| cmd.contains(piece)))) {
            return Some(format!("{label} is on the protect list"));
        }
        let ports = self.ports_of.get(&p.pid).map_or(&[][..], Vec::as_slice);
        if let Some((port, label)) = PORTS.iter().find(|(port, _)| ports.contains(port)) {
            return Some(format!("{label} :{port} is on the protect list"));
        }
        self.serving.contains(&p.pid).then(|| "Listens on a port, or is the parent of a process that does".into())
    }

    /// Why `p` must not be lowered, or None when cpu_lower may touch it.
    pub fn reason(&self, p: &Proc) -> Option<String> {
        self.own(p).or_else(|| self.shielded.get(&p.pid).cloned()).or_else(|| self.self_chain.contains(&p.pid).then(|| "This server, or a process that started it".into()))
    }
}
