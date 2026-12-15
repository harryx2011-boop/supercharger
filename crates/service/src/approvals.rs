//! Agent approvals (threat model R12): a random id, the args hash and a 120 s expiry, held in the
//! service's memory. Allowed once, then Used; a different `args_json` is Denied. Allowing an
//! Expert approval needs a High-integrity client. `args_json` is shown and hashed, never run.

use std::sync::Mutex;

use sha2::{Digest, Sha256};
use supercharge_core::protocol::{ErrorCode, Request, Response};
use supercharge_core::tools::{self, AgentKind, Approval, ApprovalStatus};
use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

pub const TTL_S: u64 = 120;
/// How long an answered or expired request stays, so a late take still says why.
const KEEP_S: u64 = 600;
/// Requests waiting at once; more are refused until Harry answers or they expire.
const MAX_LIVE: usize = 32;
/// Requests held in all, so an ask and deny loop cannot grow the service's memory.
const MAX_ENTRIES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Pending,
    Allowed,
    Denied,
    Used,
}

struct Entry {
    approval: Approval,
    hash: [u8; 32],
    state: State,
}

#[derive(Default)]
pub struct Book {
    entries: Vec<Entry>,
}

fn hash(args_json: &str) -> [u8; 32] {
    Sha256::digest(args_json.as_bytes()).into()
}

/// 16 random bytes from the system RNG, as hex.
pub fn new_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), bytes.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status != 0 {
        return Err(format!("no random id (NTSTATUS 0x{status:08x})"));
    }
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

impl Book {
    fn prune(&mut self, now: u64) {
        self.entries.retain(|e| now < e.approval.expires_t + KEEP_S);
    }

    fn live(e: &Entry, now: u64) -> bool {
        e.state == State::Pending && now < e.approval.expires_t
    }

    pub fn ask(&mut self, id: String, tool: &str, args_json: String, agent: AgentKind, expert: bool, now: u64) -> Response {
        self.prune(now);
        if tools::find(tool).is_none() {
            return Response::err_detail(ErrorCode::BadRequest, format!("{tool} is not a Supercharger tool"));
        }
        if self.entries.iter().filter(|e| Self::live(e, now)).count() >= MAX_LIVE {
            return Response::err_detail(ErrorCode::BadRequest, "Harry has not answered the earlier requests yet");
        }
        if self.entries.len() >= MAX_ENTRIES {
            if let Some(oldest) = self.entries.iter().position(|e| !Self::live(e, now)) {
                self.entries.remove(oldest);
            }
        }
        let approval = Approval { id: id.clone(), tool: tool.into(), args_json, agent, expert, expires_t: now + TTL_S };
        self.entries.push(Entry { hash: hash(&approval.args_json), approval, state: State::Pending });
        Response::ApprovalId { id }
    }

    pub fn pending(&mut self, now: u64) -> Vec<Approval> {
        self.prune(now);
        self.entries.iter().filter(|e| Self::live(e, now)).map(|e| e.approval.clone()).collect()
    }

    pub fn answer(&mut self, id: &str, allow: bool, elevated: bool, now: u64) -> Response {
        let Some(e) = self.entries.iter_mut().find(|e| e.approval.id == id) else {
            return Response::err_detail(ErrorCode::BadRequest, "no such request");
        };
        if now >= e.approval.expires_t {
            return Response::err_detail(ErrorCode::BadRequest, "that request has expired");
        }
        if e.state != State::Pending {
            return Response::err_detail(ErrorCode::BadRequest, "that request was already answered");
        }
        if allow && e.approval.expert && !elevated {
            return Response::err(ErrorCode::NeedsElevation);
        }
        e.state = if allow { State::Allowed } else { State::Denied };
        Response::Answered
    }

    pub fn take(&mut self, id: &str, args_json: &str, now: u64) -> ApprovalStatus {
        let Some(e) = self.entries.iter_mut().find(|e| e.approval.id == id) else { return ApprovalStatus::Unknown };
        if e.hash != hash(args_json) {
            return ApprovalStatus::Denied;
        }
        match e.state {
            State::Used => ApprovalStatus::Used,
            State::Denied => ApprovalStatus::Denied,
            _ if now >= e.approval.expires_t => ApprovalStatus::Expired,
            State::Pending => ApprovalStatus::Pending,
            State::Allowed => {
                e.state = State::Used;
                ApprovalStatus::Allowed
            }
        }
    }
}

static BOOK: Mutex<Book> = Mutex::new(Book { entries: Vec::new() });

pub fn handle(request: Request, elevated: bool) -> Response {
    let now = crate::sampler::now_s();
    let mut book = BOOK.lock().unwrap_or_else(|p| p.into_inner());
    match request {
        Request::ApprovalAsk { tool, args_json, agent } => {
            let expert = tools::expert_call(&tool, &args_json);
            match new_id() {
                Ok(id) => book.ask(id, &tool, args_json, agent, expert, now),
                Err(e) => Response::err_detail(ErrorCode::BadRequest, e),
            }
        }
        Request::ApprovalsPending => Response::Approvals { items: book.pending(now) },
        Request::ApprovalAnswer { id, allow } => book.answer(&id, allow, elevated, now),
        Request::ApprovalTake { id, args_json } => Response::ApprovalState { status: book.take(&id, &args_json, now) },
        other => crate::verbs::not_built(&other),
    }
}

#[cfg(test)]
#[path = "approvals/tests.rs"]
mod tests;
