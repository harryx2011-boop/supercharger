//! The app side of the chat loop: running jobs, Harry's inline Allow/Deny for Tune tools, the
//! service approval for Expert tools (answered in the approval dialog, whose Allow needs the UAC
//! confirm), and where tools run: the shared CLI handlers for `Both`, the app's own for `App`.

use super::agent::{Call, Event, Host};
use super::tools_app;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::sync::Mutex;
use std::time::Duration;
use supercharge_cli::{call, Server};
use supercharge_core::protocol::{Request, Response};
use supercharge_core::tools::{AgentKind, ApprovalStatus, AreaLevel, Host as ToolHost, ToolSpec};
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

const DECLINED: &str = "Harry declined this.";
/// An inline ask nobody answers is denied after the same wait agents get.
const ASK_WAIT: Duration = Duration::from_secs(120);

#[derive(Default)]
struct Job {
    handle: Option<tauri::async_runtime::JoinHandle<()>>,
    answers: HashMap<String, oneshot::Sender<bool>>,
}

static JOBS: Mutex<Option<HashMap<String, Job>>> = Mutex::new(None);

fn jobs<R>(f: impl FnOnce(&mut HashMap<String, Job>) -> R) -> R {
    let mut g = JOBS.lock().unwrap_or_else(|p| p.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Wire<'a> {
    job_id: &'a str,
    #[serde(flatten)]
    event: &'a Event,
}

fn emit(app: &AppHandle, job_id: &str, event: &Event) {
    let _ = app.emit("ai-event", Wire { job_id, event });
}

/// Runs one chat turn in the background; its end emits `done`, or `error` with the reason.
pub fn start(app: AppHandle, job_id: String, work: impl Future<Output = Result<(), String>> + Send + 'static) {
    jobs(|j| j.insert(job_id.clone(), Job::default()));
    let id = job_id.clone();
    let handle = tauri::async_runtime::spawn(async move {
        let end = match work.await {
            Ok(()) => Event { kind: "done", ..Default::default() },
            Err(m) => Event { kind: "error", message: Some(m), ..Default::default() },
        };
        jobs(|j| j.remove(&id));
        emit(&app, &id, &end);
    });
    jobs(|j| j.get_mut(&job_id).map(|job| job.handle = Some(handle)));
}

/// Drops the turn where it stands: an open model stream closes, a pending approval is denied.
pub fn stop(app: &AppHandle, job_id: &str) -> bool {
    let Some(job) = jobs(|j| j.remove(job_id)) else { return false };
    if let Some(h) = job.handle {
        h.abort();
    }
    emit(app, job_id, &Event { kind: "done", message: Some("Stopped.".into()), ..Default::default() });
    true
}

pub fn answer(job_id: &str, call_id: &str, allow: bool) -> bool {
    jobs(|j| j.get_mut(job_id).and_then(|job| job.answers.remove(call_id))).is_some_and(|tx| tx.send(allow).is_ok())
}

async fn pipe(req: Request) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || call(Server::Service, &req)).await.map_err(|e| e.to_string())?
}

/// Harry's inline answer, or a deny once `wait` passes so a job never hangs on a closed tab.
async fn answered(rx: oneshot::Receiver<bool>, wait: Duration) -> Result<(), String> {
    match tokio::time::timeout(wait, rx).await {
        Ok(Ok(true)) => Ok(()),
        Ok(_) => Err(DECLINED.into()),
        Err(_) => Err("No answer came in 2 minutes, so this did not run.".into()),
    }
}

pub struct AppHost {
    pub app: AppHandle,
    pub job_id: String,
}

impl AppHost {
    /// Waits on the service approval Harry answers in the approval dialog. A Deny in the chat
    /// ends the wait too.
    async fn uac(&self, spec: &ToolSpec, call: &Call, mut chat: oneshot::Receiver<bool>) -> Result<(), String> {
        let args_json = call.args.to_string();
        let id = match pipe(Request::ApprovalAsk { tool: spec.name.into(), args_json: args_json.clone(), agent: AgentKind::Builtin }).await {
            Ok(Response::ApprovalId { id }) => id,
            Ok(_) => return Err("The Supercharger service is older than this app, so it cannot ask Windows for permission. Reinstall Supercharger.".into()),
            Err(e) => return Err(format!("Could not ask Windows for permission: {e}")),
        };
        let mut watching = true;
        loop {
            if watching {
                match chat.try_recv() {
                    Ok(true) => watching = false,
                    Ok(false) | Err(oneshot::error::TryRecvError::Closed) => return Err(DECLINED.into()),
                    Err(oneshot::error::TryRecvError::Empty) => {}
                }
            }
            match pipe(Request::ApprovalTake { id: id.clone(), args_json: args_json.clone() }).await {
                Ok(Response::ApprovalState { status: ApprovalStatus::Pending }) => tokio::time::sleep(Duration::from_secs(1)).await,
                Ok(Response::ApprovalState { status: ApprovalStatus::Allowed }) => return Ok(()),
                Ok(Response::ApprovalState { status: ApprovalStatus::Denied }) => return Err(DECLINED.into()),
                Ok(Response::ApprovalState { status: ApprovalStatus::Expired }) => return Err("The permission request timed out.".into()),
                Ok(_) => return Err("The permission request is no longer valid.".into()),
                Err(e) => return Err(format!("Lost the permission request: {e}")),
            }
        }
    }
}

impl Host for AppHost {
    fn emit(&self, e: Event) {
        emit(&self.app, &self.job_id, &e);
    }

    async fn levels(&self) -> Vec<AreaLevel> {
        match pipe(Request::LevelsGet).await {
            Ok(Response::Levels { levels }) => levels,
            _ => Vec::new(),
        }
    }

    fn approve(&self, call: &Call, spec: &ToolSpec, expert: bool) -> impl Future<Output = Result<(), String>> + Send {
        let (tx, rx) = oneshot::channel();
        jobs(|j| j.get_mut(&self.job_id).map(|job| job.answers.insert(call.id.clone(), tx)));
        async move {
            if expert {
                return self.uac(spec, call, rx).await;
            }
            let r = answered(rx, ASK_WAIT).await;
            jobs(|j| j.get_mut(&self.job_id).map(|job| job.answers.remove(&call.id)));
            r
        }
    }

    async fn run(&self, spec: &'static ToolSpec, args: Value) -> Result<Value, String> {
        match spec.host {
            ToolHost::App => tools_app::run(&self.app, spec.name, args).await,
            ToolHost::Both => {
                let h = supercharge_cli::agent::handler(spec.name).ok_or_else(|| format!("{} is not built yet.", spec.name))?;
                tauri::async_runtime::spawn_blocking(move || h(&args)).await.map_err(|e| e.to_string())?
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/host.rs"]
mod tests;
