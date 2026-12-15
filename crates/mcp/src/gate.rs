//! The level check before every tool call (threat model R18): each tool's area must be at or above
//! the tool's level, read from the service each call. A service that is missing or older than this
//! server counts as Watch everywhere. A Tune tool asks Harry first (ApprovalAsk, then ApprovalTake
//! every second for up to 120 s). Levels limit agents; they are not a security boundary.

use std::sync::Mutex;

use serde_json::Value;
use supercharge_cli::agent;
use supercharge_cli::{call, Server};
use supercharge_core::protocol::{Request, Response, MAX_ARGS_JSON};
use supercharge_core::tools::{AgentKind, ApprovalStatus, Area, AreaLevel, Level, ToolSpec};

/// What the gate and the server need from the PC; tests pass a fake.
pub trait Backend: Sync {
    fn levels(&self) -> Result<Vec<AreaLevel>, String>;
    fn ask(&self, tool: &str, args_json: &str, agent: AgentKind) -> Result<String, String>;
    fn take(&self, id: &str, args_json: &str) -> Result<ApprovalStatus, String>;
    fn run(&self, tool: &str, args: &Value) -> Result<Value, String>;
    /// The pause between two ApprovalTake polls.
    fn wait(&self);
}

const POLLS: usize = 120;

pub fn area_name(a: Area) -> &'static str {
    match a {
        Area::Memory => "Memory",
        Area::Storage => "Storage",
        Area::Cpu => "CPU",
        Area::Gpu => "GPU",
        Area::Tweaks => "Tweaks",
        Area::Services => "Services",
        Area::Diagnose => "Diagnose",
        Area::Queue => "Queue",
    }
}

pub fn level_name(l: Level) -> &'static str {
    match l {
        Level::Watch => "Watch",
        Level::Clean => "Clean",
        Level::Tune => "Tune",
    }
}

/// Ok when the tool may run now; else the plain-words reason for the agent.
pub fn check(b: &dyn Backend, spec: &ToolSpec, args: &Value, agent: AgentKind) -> Result<(), String> {
    let (levels, why) = match b.levels() {
        Ok(l) => (l, None),
        Err(e) => (vec![], Some(e)),
    };
    let have = levels.iter().find(|l| l.area == spec.area).map_or(Level::Watch, |l| l.level);
    if spec.level > have {
        let (area, want) = (area_name(spec.area), level_name(spec.level));
        let mut msg = format!("{} needs {area} at {want}; Harry has it at {}. Raise {area} to {want} to allow this (Supercharger, AI page, Levels).", spec.name, level_name(have));
        if let Some(why) = why {
            msg.push_str(&format!(" {why}, so every area counts as Watch."));
        }
        return Err(msg);
    }
    if spec.level == Level::Tune {
        ask_first(b, spec, args, agent)?;
    }
    Ok(())
}

fn ask_first(b: &dyn Backend, spec: &ToolSpec, args: &Value, agent: AgentKind) -> Result<(), String> {
    let args_json = args.to_string();
    if args_json.len() > MAX_ARGS_JSON {
        return Err("These arguments are too long to show Harry in one request; split the call.".into());
    }
    let id = b.ask(spec.name, &args_json, agent).map_err(|e| format!("Could not ask Harry first: {e}"))?;
    for _ in 0..=POLLS {
        match b.take(&id, &args_json).map_err(|e| format!("Could not read Harry's answer: {e}"))? {
            ApprovalStatus::Allowed => return Ok(()),
            ApprovalStatus::Pending => b.wait(),
            ApprovalStatus::Denied => return Err("Harry said no to this request, so nothing changed.".into()),
            ApprovalStatus::Expired => return Err("Harry did not answer within two minutes, so nothing changed.".into()),
            ApprovalStatus::Used | ApprovalStatus::Unknown => return Err("That approval is no longer valid, so nothing changed; ask again.".into()),
        }
    }
    Err("Harry did not answer within two minutes, so nothing changed.".into())
}

/// The installed service, the pipe client's checks (R7) and the shared handlers.
pub struct Live;

fn old(e: Option<String>) -> String {
    e.unwrap_or_else(|| "Supercharger's service is older than this tool and cannot ask Harry yet".into())
}

/// One gate call on the pipe at a time, so parallel tool calls do not find every pipe instance busy.
static PIPE: Mutex<()> = Mutex::new(());

fn one<T>(f: impl FnOnce() -> T) -> T {
    let _turn = PIPE.lock().unwrap_or_else(|p| p.into_inner());
    f()
}

impl Backend for Live {
    fn levels(&self) -> Result<Vec<AreaLevel>, String> {
        one(agent::diagnose::levels)
    }

    fn ask(&self, tool: &str, args_json: &str, agent: AgentKind) -> Result<String, String> {
        match one(|| call(Server::Service, &Request::ApprovalAsk { tool: tool.into(), args_json: args_json.into(), agent }))? {
            Response::ApprovalId { id } => Ok(id),
            Response::Error { detail, .. } => Err(old(detail)),
            _ => Err(old(None)),
        }
    }

    fn take(&self, id: &str, args_json: &str) -> Result<ApprovalStatus, String> {
        match one(|| call(Server::Service, &Request::ApprovalTake { id: id.into(), args_json: args_json.into() }))? {
            Response::ApprovalState { status } => Ok(status),
            Response::Error { detail, .. } => Err(old(detail)),
            _ => Err(old(None)),
        }
    }

    fn run(&self, tool: &str, args: &Value) -> Result<Value, String> {
        agent::handler(tool).ok_or_else(|| format!("{tool} has no handler"))?(args)
    }

    fn wait(&self) {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
