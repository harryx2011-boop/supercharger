//! One tool registry for supercharge-mcp and the built-in AI (plan 2026-11-09-v0.3, AI plan 11a).
//! Each entry names its area and the lowest level that may call it; handlers live with each host.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    Memory,
    Storage,
    Cpu,
    Gpu,
    Tweaks,
    Services,
    Diagnose,
    Queue,
}

/// Ordered: a tool runs when its level is at or below the area's level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Watch,
    Clean,
    Tune,
}

/// Which hosts serve a tool: `Both` = supercharge-mcp and the built-in AI; `App` = the AI only,
/// because its code lives in the app crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Host {
    Both,
    App,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    ClaudeCode,
    Codex,
    Gemini,
    Builtin,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaLevel {
    pub area: Area,
    pub level: Level,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub area: Area,
    pub level: Level,
    pub expert: bool,
    pub host: Host,
    /// JSON Schema object for the arguments.
    pub input_schema: &'static str,
}

const fn tool(name: &'static str, area: Area, level: Level, host: Host, input_schema: &'static str, description: &'static str) -> ToolSpec {
    ToolSpec { name, description, area, level, expert: false, host, input_schema }
}

const NONE: &str = r#"{"type":"object","properties":{}}"#;
const ID: &str = r#"{"type":"object","properties":{"id":{"type":"string","description":"Job id from queue_ask"}},"required":["id"]}"#;
const TOP_N: &str = r#"{"type":"object","properties":{"n":{"type":"integer","minimum":1,"maximum":50,"description":"Rows to return (default 10)."}}}"#;

use Area::*;
use Host::{App, Both};
use Level::*;

/// Plan 2026-11-09-v0.3, "Tool list". ResourceManager's 17 keep their names and argument shapes.
pub const TOOLS: &[ToolSpec] = &[
    tool("memory_status", Memory, Watch, Both, NONE, "RAM now on this PC: total, free MB and free %, the 10 programs using most memory and the running game. Read-only. Call before heavy work (build, render, model run)."),
    tool("memory_optimize", Memory, Clean, Both, NONE, "Free RAM now: Supercharger's service trims process working sets and clears the standby list. Never ends a program; skips games and Discord. Returns freed MB. Runs at most once a minute."),
    tool("memory_clear_standby", Memory, Clean, Both, NONE, "Clear the Windows standby list (cached file pages) and trim, through Supercharger's service. The same clean as memory_optimize; files read later load from disk again."),
    tool("memory_history", Memory, Watch, Both, r#"{"type":"object","properties":{"hours":{"type":"number","description":"Window in hours, 1-168 (default 24)"}}}"#, "Free RAM over the last hours from Supercharger's 24/7 sampler: now, min and average free % and up to 48 points."),
    tool("resources_now", Diagnose, Watch, Both, NONE, "One snapshot of this PC: CPU %, RAM total/free, GPU % and VRAM, the running game, Harry's hold and the queue head. Read-only. Takes a second or two."),
    tool("pc_check", Queue, Watch, Both, NONE, "May heavy work run now? Returns ok, the reason, the running game, Harry's hold state and CPU/GPU load. Use queue_ask to actually take a slot."),
    tool("queue_ask", Queue, Watch, Both, r#"{"type":"object","properties":{"kind":{"type":"string","enum":["build","test","render","install"],"description":"Job kind"},"label":{"type":"string","description":"Short text, e.g. 'HyperGL: full test suite'"},"priority":{"type":"number","description":"Higher runs first (default 0)"},"by":{"type":"string","description":"Your session name or id"}},"required":["kind","label"]}"#, "Ask for a slot before heavy work (build, test, render, install). Returns verdict admit (go) or wait (poll with queue_poll). Always call queue_done when the job ends."),
    tool("queue_poll", Queue, Watch, Both, ID, "Re-check a waiting job. Call every 30 s while waiting; a job not polled for 10 min is dropped. verdict admit means start now."),
    tool("queue_done", Queue, Watch, Both, r#"{"type":"object","properties":{"id":{"type":"string","description":"Job id from queue_ask"},"failed":{"type":"boolean","description":"True if the job failed"}},"required":["id"]}"#, "Tell the queue your job ended, so the next job is admitted. Set failed true if it failed. Also cancels a job you no longer need."),
    tool("queue_status", Queue, Watch, Both, NONE, "The queue now: running, waiting and held jobs, the last 5 finished, CPU/RAM/GPU load and whether Harry's global hold is on."),
    tool("queue_hold", Queue, Watch, Both, ID, "Park one waiting job so it is not admitted. This holds a single job only; Harry's global hold is not available here."),
    tool("queue_release", Queue, Watch, Both, ID, "Put a held job back in the queue. Releases a single job only."),
    tool("queue_bump", Queue, Watch, Both, r#"{"type":"object","properties":{"id":{"type":"string","description":"Job id from queue_ask"},"match":{"type":"string","description":"Words from the job label, e.g. 'cortex build'"}}}"#, "Move a waiting job above the top waiting job. Give its id, or match with words from its label (best label match wins)."),
    tool("cpu_top", Cpu, Watch, Both, TOP_N, "Top processes by CPU share (percent of all cores) over a one-second read. Each row has pid, startTime, priority and a protected reason (null when cpu_lower may touch it). Read-only."),
    tool("cpu_lower", Cpu, Clean, Both, r#"{"type":"object","properties":{"pid":{"type":"integer"},"startTime":{"type":"integer","description":"startTime from cpu_top (ms since epoch)."},"mode":{"type":"string","enum":["belownormal","eco"]}},"required":["pid","startTime","mode"]}"#, "Lower ONE process so the PC stays responsive: mode belownormal (priority) or eco (EcoQoS power throttling). Needs pid and startTime from cpu_top. Refuses protected processes (games, browsers, Discord, listeners, the window in front) and a start-time mismatch. Never kills, never uses Idle. Undo with cpu_restore."),
    tool("cpu_restore", Cpu, Clean, Both, r#"{"type":"object","properties":{"pid":{"type":"integer","description":"Restore only this pid (default: all recorded)."}}}"#, "Undo cpu_lower: put one recorded process (pid) or all of them (no pid) back. Only acts when the start time still matches and the priority or throttling is still what cpu_lower set."),
    tool("gpu_top", Gpu, Watch, Both, TOP_N, "Per-process GPU use: busiest-engine percent and dedicated VRAM in MB, by pid and named, busiest first. Read-only. Use it to see who holds the GPU before queueing GPU work."),
    tool("levels_get", Diagnose, Watch, Both, NONE, "What Harry lets agents do per area (memory, storage, cpu, gpu, tweaks, services, diagnose, queue): watch (read only), clean (safe cleanups) or tune (safe tweaks, asks first). Only Harry raises a level, in Supercharger."),
    tool("stutters_list", Diagnose, Watch, Both, NONE, "Recorded stutters and hangs, newest first: when, what kind, which app and the top suspect. Read-only."),
    tool("stutter_get", Diagnose, Watch, Both, r#"{"type":"object","properties":{"id":{"type":"string","description":"Stutter id from stutters_list"}},"required":["id"]}"#, "One recorded stutter: the suspects with their evidence and the CPU, DPC, hard-fault and GPU series around it. Read-only."),
    tool("boot_explain", Diagnose, Watch, Both, NONE, "Why Windows starts slowly: recent boot times, the trend and the apps, services and drivers that delayed boot, slowest first. Read-only."),
    tool("heat_status", Diagnose, Watch, Both, NONE, "Is the CPU or GPU slowing down from heat or power limits right now, for how long, and the likely cause. Read-only."),
    tool("leaks_list", Diagnose, Watch, Both, NONE, "Processes whose private memory keeps growing (likely leaks): name, pid, size, growth and MB per hour. Read-only."),
    tool("tweaks_list", Tweaks, Watch, Both, NONE, "Supercharger's Windows tweaks with their live state (on, off, partial), what each does, its evidence and costs, and whether it is an Expert tweak. Read-only."),
    tool("tweaks_apply", Tweaks, Tune, Both, r#"{"type":"object","properties":{"on":{"type":"array","items":{"type":"string"},"description":"Tweak ids from tweaks_list to turn on"},"off":{"type":"array","items":{"type":"string"},"description":"Tweak ids to turn back off"}}}"#, "Turn Supercharger tweaks on or off. Asks Harry first; Windows then shows its admin prompt, which is also the confirm for Expert tweaks. A restore point and undo record are made before any change."),
    tool("culprits", Diagnose, Watch, App, NONE, "What is slowing the PC now, worst first: each app's CPU, memory, disk and GPU share, the reasons and a suggested fix."),
    tool("health", Diagnose, Watch, App, NONE, "The PC's health summary: memory, disk space, temperatures and what needs attention."),
    tool("storage_overview", Storage, Watch, App, NONE, "Drives with used and free space, and the known junk and cache folders with their sizes."),
    tool("storage_scan", Storage, Watch, App, r#"{"type":"object","properties":{"root":{"type":"string","description":"Folder or drive to scan, e.g. 'C:\\'"}},"required":["root"]}"#, "Find the biggest folders and files under a folder or drive. Read-only."),
    tool("storage_recycle", Storage, Clean, App, r#"{"type":"object","properties":{"paths":{"type":"array","items":{"type":"string"},"description":"Files or folders to move to the Recycle Bin"}},"required":["paths"]}"#, "Move files or folders to the Recycle Bin, so Harry can still restore them."),
    tool("storage_clean", Storage, Clean, App, r#"{"type":"object","properties":{"ids":{"type":"array","items":{"type":"string"},"description":"Junk group ids from storage_overview"}},"required":["ids"]}"#, "Empty known junk and cache groups (temp files, caches) by id."),
    tool("startup_list", Cpu, Watch, App, NONE, "Programs that start with Windows, whether each is on, and its startup impact."),
    tool("startup_toggle", Cpu, Tune, App, r#"{"type":"object","properties":{"id":{"type":"string","description":"Startup entry id from startup_list"},"enabled":{"type":"boolean"}},"required":["id","enabled"]}"#, "Turn one startup entry on or off. Asks Harry first."),
    tool("proc_action", Cpu, Tune, App, r#"{"type":"object","properties":{"pid":{"type":"integer"},"action":{"type":"string","enum":["end","priority","affinity","trim"]},"priority":{"type":"string","enum":["idle","below_normal","normal","above_normal","high"]},"affinity":{"type":"integer","description":"Core mask for action affinity"}},"required":["pid","action"]}"#, "End a process, change its priority or cores, or trim its memory. Asks Harry first; Windows' own processes are refused."),
];

pub fn find(name: &str) -> Option<&'static ToolSpec> {
    TOOLS.iter().find(|t| t.name == name)
}

/// Does this one call need UAC and a High-integrity approver? The tool is Expert itself, or a
/// `tweaks_apply` call names a tweak the catalog marks Expert (audit supercharge-security-1).
pub fn expert_call(name: &str, args_json: &str) -> bool {
    if find(name).is_some_and(|t| t.expert) {
        return true;
    }
    if name != "tweaks_apply" {
        return false;
    }
    let Ok(args) = serde_json::from_str::<serde_json::Value>(args_json) else { return false };
    let cat = supercharge_tweaks::catalog::all();
    ["on", "off"].iter().filter_map(|k| args.get(k)?.as_array()).flatten().filter_map(|v| v.as_str()).any(|id| cat.find(id).is_some_and(|t| t.expert))
}

/// Tools that ask Harry on every call although their level alone would not (audit supercharge-security-7).
pub fn asks_first(name: &str) -> bool {
    const ASKS_FIRST: &[&str] = &["storage_recycle"];
    ASKS_FIRST.contains(&name)
}

/// A pending approval as the service holds it (threat model R12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub id: String,
    pub tool: String,
    /// Shown to Harry as quoted data and hashed; never acted on by the service.
    pub args_json: String,
    pub agent: AgentKind,
    pub expert: bool,
    pub expires_t: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    Pending,
    Allowed,
    Denied,
    Expired,
    Used,
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_ordered_watch_clean_tune() {
        assert!(Level::Watch < Level::Clean && Level::Clean < Level::Tune);
    }

    #[test]
    fn tool_names_are_unique() {
        let mut names: Vec<_> = TOOLS.iter().map(|t| t.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), TOOLS.len());
    }
}
