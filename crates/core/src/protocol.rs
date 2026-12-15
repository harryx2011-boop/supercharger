//! Pipe protocol (threat model R8, R9): a u32 little-endian length, then one JSON value.
//! Requests decode into a closed enum; no verb takes a command, path, URL or free value.

use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

use crate::alerts::Alert;
use crate::diag::{BootDelay, HeatState, Leak, StutterKind};
use crate::profiles::{valid_trigger, Profile, ProfilesState};
use crate::tools::{AgentKind, Approval, ApprovalStatus, Area, AreaLevel, Level};

/// Largest frame body either side accepts. Checked before any allocation.
pub const MAX_FRAME: usize = 64 * 1024;

/// Longest V/F curve a client may send (the 2070 SUPER has 128 core points; the mask has 256 slots).
pub const MAX_VF_POINTS: usize = 256;
/// Most points in a fan curve.
pub const MAX_FAN_POINTS: usize = 8;
/// Longest id, tool name or profile name a client may send (R8).
pub const MAX_ID: usize = 64;
/// Longest approval argument text; shown and hashed, never acted on.
pub const MAX_ARGS_JSON: usize = 4096;
pub const MAX_PROFILES: usize = 16;
pub const MAX_TRIGGERS: usize = 32;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verb", content = "args", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Ping,
    /// Trim working sets, then purge the standby list (plan Q14). 60 s cooldown for every caller (R13).
    Optimize,
    /// Bucketed history from the 24/7 sampler (plan Q64). Read-only.
    History { range: HistoryRange },
    /// GPU writes (plan Q61/Q62): High-integrity clients only (R12); every value is clamped server-side
    /// to the card's NVML range. `None` leaves that setting as it is.
    SetGpu { power_limit_w: Option<u32>, core_offset_mhz: Option<i32>, mem_offset_mhz: Option<i32> },
    /// Fan speed by GPU temperature, run by the service; empty = back to driver control.
    SetFanCurve { points: Vec<FanPoint> },
    /// Per-point V/F offsets as `(microvolts, delta_khz)`; the service snaps, writes, then reads back.
    SetVfCurve { deltas: Vec<(u32, i32)> },
    /// Stock power limit, zero offsets, auto fan, zero curve deltas.
    ResetGpu,
    /// Per-process network rates from the service's ETW session (Task Manager, plan Q78). Read-only.
    NetByProcess,
    /// Recent boot durations from the Diagnostics-Performance log (before/after, plan Q87). Read-only.
    BootTimes,
    // Plan 2026-11-09-v0.3: each group below routes to one service module (verbs.rs).
    /// Per-area AI levels (AI plan 11b). Read-only; default Watch.
    LevelsGet,
    /// High-integrity clients only.
    LevelsSet { area: Area, level: Level },
    /// An agent asks Harry first (threat model R12). `args_json` is shown and hashed, never run.
    ApprovalAsk { tool: String, args_json: String, agent: AgentKind },
    ApprovalsPending,
    /// Allowing an Expert approval needs a High-integrity client.
    ApprovalAnswer { id: String, allow: bool },
    /// Single use: `Allowed` once, then `Used`; a different `args_json` answers `Denied`.
    ApprovalTake { id: String, args_json: String },
    /// The app's hang watcher marks a stutter (the service cannot see the desktop). 30 s cooldown.
    StutterMark { kind: StutterKind, pid: Option<u32> },
    /// Diagnostics-Performance events 101-110. Read-only.
    BootDetail,
    HeatStatus,
    Leaks,
    /// Drains the alert queue for the app to show as notifications.
    AlertsTake,
    ProfilesGet,
    /// High-integrity clients only: a profile's level can raise GPU power.
    ProfilesSet { enabled: bool, profiles: Vec<Profile> },
    /// Back to the level before the last automatic switch; holds until that app exits.
    ProfileUndo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetRow {
    pub pid: u32,
    pub rx_bps: u64,
    pub tx_bps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Boot {
    /// When the boot finished, unix seconds.
    pub t: u64,
    pub ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRange {
    /// 288 five-minute buckets ending now.
    Day,
    /// 168 one-hour buckets ending now.
    Week,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FanPoint {
    pub temp_c: u8,
    pub speed_pct: u8,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case", deny_unknown_fields)]
pub enum Response {
    Pong,
    Optimized { report: CleanReport },
    Cooldown { retry_after_s: u64 },
    History { buckets: Vec<Bucket> },
    /// What the GPU reports after a write (read back, not echoed).
    Applied { gpu: GpuState },
    NetByProcess { rows: Vec<NetRow> },
    BootTimes { boots: Vec<Boot> },
    Levels { levels: Vec<AreaLevel> },
    ApprovalId { id: String },
    Approvals { items: Vec<Approval> },
    Answered,
    ApprovalState { status: ApprovalStatus },
    Marked { id: u64 },
    BootDetail { items: Vec<BootDelay> },
    Heat { heat: HeatState },
    Leaks { items: Vec<Leak> },
    Alerts { items: Vec<Alert> },
    Profiles { state: ProfilesState },
    /// `detail` says what went wrong in plain words (what was written vs read back, or the
    /// driver's error); server-to-client only, so it adds no input surface (R9).
    Error {
        code: ErrorCode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
}

impl Response {
    pub fn err(code: ErrorCode) -> Self {
        Response::Error { code, detail: None }
    }

    pub fn err_detail(code: ErrorCode, detail: impl Into<String>) -> Self {
        Response::Error { code, detail: Some(detail.into()) }
    }
}

/// Averages over one bucket; `None` when no sample landed in it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Bucket {
    /// Bucket start, unix seconds.
    pub t: u64,
    pub ram_used_pct: Option<f32>,
    pub cache_mb: Option<f32>,
    pub cpu_pct: Option<f32>,
    pub gpu_pct: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub gpu_w: Option<f32>,
    pub disk_mbps: Option<f32>,
    pub net_mbps: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuState {
    pub power_limit_w: u32,
    pub core_offset_mhz: i32,
    pub mem_offset_mhz: i32,
    pub fan_auto: bool,
    /// How many curve points carry a non-zero delta.
    pub curve_deltas: u32,
}

/// What one clean did. `freed_mb` is available memory after minus before, so it can be negative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanReport {
    pub avail_before_mb: u64,
    pub avail_after_mb: u64,
    pub freed_mb: i64,
    pub steps: Vec<StepResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepResult {
    pub id: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    /// A GPU write from a client below High integrity (R12): the app must use the UAC-elevated CLI.
    NeedsElevation,
    NoGpu,
    /// The GPU read back different values; the service reset what it wrote.
    ReadbackMismatch,
}

#[derive(Debug)]
pub enum FrameError {
    TooLarge(u32),
    Io(io::Error),
}

impl From<io::Error> for FrameError {
    fn from(e: io::Error) -> Self {
        FrameError::Io(e)
    }
}

/// The wire name of every verb. Exhaustive, so a new verb must be named here and in the allowlist test.
pub fn verb(request: &Request) -> &'static str {
    match request {
        Request::Ping => "ping",
        Request::Optimize => "optimize",
        Request::History { .. } => "history",
        Request::SetGpu { .. } => "set_gpu",
        Request::SetFanCurve { .. } => "set_fan_curve",
        Request::SetVfCurve { .. } => "set_vf_curve",
        Request::ResetGpu => "reset_gpu",
        Request::NetByProcess => "net_by_process",
        Request::BootTimes => "boot_times",
        Request::LevelsGet => "levels_get",
        Request::LevelsSet { .. } => "levels_set",
        Request::ApprovalAsk { .. } => "approval_ask",
        Request::ApprovalsPending => "approvals_pending",
        Request::ApprovalAnswer { .. } => "approval_answer",
        Request::ApprovalTake { .. } => "approval_take",
        Request::StutterMark { .. } => "stutter_mark",
        Request::BootDetail => "boot_detail",
        Request::HeatStatus => "heat_status",
        Request::Leaks => "leaks",
        Request::AlertsTake => "alerts_take",
        Request::ProfilesGet => "profiles_get",
        Request::ProfilesSet { .. } => "profiles_set",
        Request::ProfileUndo => "profile_undo",
    }
}

/// Verbs that change hardware. The service refuses them below High integrity (R12).
/// Exhaustive on purpose: a new verb must be classed here before it compiles.
pub fn is_gpu_write(request: &Request) -> bool {
    match request {
        Request::Ping | Request::Optimize | Request::History { .. } | Request::NetByProcess | Request::BootTimes => false,
        Request::SetGpu { .. } | Request::SetFanCurve { .. } | Request::SetVfCurve { .. } | Request::ResetGpu => true,
        Request::LevelsGet
        | Request::LevelsSet { .. }
        | Request::ApprovalAsk { .. }
        | Request::ApprovalsPending
        | Request::ApprovalAnswer { .. }
        | Request::ApprovalTake { .. }
        | Request::StutterMark { .. }
        | Request::BootDetail
        | Request::HeatStatus
        | Request::Leaks
        | Request::AlertsTake
        | Request::ProfilesGet
        | Request::ProfilesSet { .. }
        | Request::ProfileUndo => false,
    }
}

/// Verbs the service refuses below High integrity: the GPU writes, raising an AI level, and
/// profiles (a profile's level can raise GPU power). An Expert `ApprovalAnswer` is checked in
/// the service, since it depends on the approval.
pub fn needs_high_il(request: &Request) -> bool {
    is_gpu_write(request) || matches!(request, Request::LevelsSet { .. } | Request::ProfilesSet { .. })
}

pub fn read_frame(r: &mut impl Read) -> Result<Vec<u8>, FrameError> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len);
    if len as usize > MAX_FRAME {
        return Err(FrameError::TooLarge(len));
    }
    let mut body = vec![0u8; len as usize];
    r.read_exact(&mut body)?;
    Ok(body)
}

pub fn write_frame(w: &mut impl Write, body: &[u8]) -> io::Result<()> {
    if body.len() > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "frame too large"));
    }
    w.write_all(&(body.len() as u32).to_le_bytes())?;
    w.write_all(body)?;
    w.flush()
}

pub fn decode_request(body: &[u8]) -> Result<Request, ErrorCode> {
    let request: Request = serde_json::from_slice(body).map_err(|_| ErrorCode::BadRequest)?;
    if out_of_bounds(&request) {
        return Err(ErrorCode::BadRequest);
    }
    Ok(request)
}

fn out_of_bounds(request: &Request) -> bool {
    match request {
        Request::SetVfCurve { deltas } => deltas.len() > MAX_VF_POINTS,
        Request::SetFanCurve { points } => points.len() > MAX_FAN_POINTS,
        Request::ApprovalAsk { tool, args_json, .. } => tool.len() > MAX_ID || args_json.len() > MAX_ARGS_JSON,
        Request::ApprovalAnswer { id, .. } => id.len() > MAX_ID,
        Request::ApprovalTake { id, args_json } => id.len() > MAX_ID || args_json.len() > MAX_ARGS_JSON,
        Request::ProfilesSet { profiles, .. } => {
            profiles.len() > MAX_PROFILES
                || profiles.iter().any(|p| {
                    p.id.len() > MAX_ID || p.name.len() > MAX_ID || p.triggers.len() > MAX_TRIGGERS || !p.triggers.iter().all(|t| valid_trigger(t))
                })
        }
        _ => false,
    }
}

pub fn decode_response(body: &[u8]) -> Option<Response> {
    serde_json::from_slice(body).ok()
}

/// Our own enums always serialize; an empty body would fail to decode on the other side.
pub fn encode<T: Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).unwrap_or_default()
}

#[cfg(test)]
mod tests;
