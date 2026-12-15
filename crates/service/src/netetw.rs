//! Per-process network rates for the Task Manager (plan Q78, verb `NetByProcess`), from a
//! real-time ETW session on Microsoft-Windows-Kernel-Network: TCP and UDP send/receive events,
//! each carrying the owning pid and the byte count. Read-only. The session starts on the first
//! request and stops after `IDLE_S` without one; a session left by a crashed run is stopped
//! before a new one starts, so at most one ever exists.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::Duration;

use supercharge_core::protocol::NetRow;
use windows_sys::core::GUID;
use windows_sys::Win32::System::Diagnostics::Etw::{
    CloseTrace, ControlTraceW, EnableTraceEx2, OpenTraceW, ProcessTrace, StartTraceW, CONTROLTRACE_HANDLE, EVENT_CONTROL_CODE_ENABLE_PROVIDER,
    EVENT_RECORD, EVENT_TRACE_CONTROL_STOP, EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES, EVENT_TRACE_REAL_TIME_MODE,
    PROCESS_TRACE_MODE_EVENT_RECORD, PROCESS_TRACE_MODE_REAL_TIME, TRACE_LEVEL_INFORMATION, WNODE_FLAG_TRACED_GUID,
};

/// Rows per reply, busiest first: a bounded reply whatever the machine runs.
pub const MAX_ROWS: usize = 256;
/// No `NetByProcess` for this long (the Task Manager tab is closed): stop the session.
const IDLE_S: u64 = 60;
/// After a failed start (not elevated, too many sessions), wait this long before trying again.
const RETRY_S: u64 = 30;
const SESSION: &str = "Supercharger-NetByProcess";
const PROVIDER: GUID = GUID::from_u128(0x7dd42a49_5329_4832_8dfd_43d979153a88);
/// KERNEL_NETWORK_KEYWORD_IPV4 | KERNEL_NETWORK_KEYWORD_IPV6.
const KEYWORDS: u64 = 0x30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Rx,
    Tx,
}

/// (pid, direction, bytes) from a traffic event. Every TCP/UDP data event, v4 and v6, starts its
/// payload with `PID: u32, size: u32`; the payload pid is the owner (the header pid is not).
pub fn parse(event_id: u16, data: &[u8]) -> Option<(u32, Dir, u32)> {
    let dir = match event_id {
        10 | 26 | 42 | 58 => Dir::Tx,
        11 | 27 | 43 | 59 => Dir::Rx,
        _ => return None,
    };
    let word = |at: usize| data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    Some((word(0)?, dir, word(4)?))
}

/// Bytes per pid in one-second buckets; holds only the last three seconds.
pub struct Meter {
    buckets: VecDeque<(u64, PerPid)>,
}

/// pid -> (received, sent) bytes.
type PerPid = HashMap<u32, (u64, u64)>;

impl Default for Meter {
    fn default() -> Self {
        Self::new()
    }
}

impl Meter {
    pub const fn new() -> Self {
        Self { buckets: VecDeque::new() }
    }

    fn prune(&mut self, now: u64) {
        while self.buckets.front().is_some_and(|(s, _)| s + 2 < now) {
            self.buckets.pop_front();
        }
    }

    pub fn add(&mut self, sec: u64, pid: u32, dir: Dir, bytes: u64) {
        if self.buckets.back().is_none_or(|(s, _)| *s < sec) {
            self.buckets.push_back((sec, HashMap::new()));
        }
        // A late event goes to its own second; one older than the kept seconds is dropped.
        let Some((_, m)) = self.buckets.iter_mut().rev().find(|(s, _)| *s == sec) else { return };
        let e = m.entry(pid).or_default();
        match dir {
            Dir::Rx => e.0 += bytes,
            Dir::Tx => e.1 += bytes,
        }
        self.prune(sec);
    }

    /// Rates over the last two whole seconds (the current one is still filling).
    pub fn rows(&mut self, now: u64) -> Vec<NetRow> {
        self.prune(now);
        let mut sum: HashMap<u32, (u64, u64)> = HashMap::new();
        for (_, m) in self.buckets.iter().filter(|(s, _)| *s < now && s + 2 >= now) {
            for (&pid, &(rx, tx)) in m {
                let e = sum.entry(pid).or_default();
                e.0 += rx;
                e.1 += tx;
            }
        }
        let mut rows: Vec<NetRow> = sum.into_iter().map(|(pid, (rx, tx))| NetRow { pid, rx_bps: rx / 2, tx_bps: tx / 2 }).filter(|r| r.rx_bps + r.tx_bps > 0).collect();
        rows.sort_by_key(|r| (std::cmp::Reverse(r.rx_bps + r.tx_bps), r.pid));
        rows.truncate(MAX_ROWS);
        rows
    }
}

fn idle(last_ask: u64, now: u64) -> bool {
    now > last_ask + IDLE_S
}

struct State {
    running: bool,
    last_ask: u64,
    last_fail: Option<u64>,
}

static STATE: Mutex<State> = Mutex::new(State { running: false, last_ask: 0, last_fail: None });
static METER: Mutex<Meter> = Mutex::new(Meter::new());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// The `NetByProcess` reply: starts the session when it is not running, then reads the meter.
/// Empty until the first two seconds of traffic are in (or when the session cannot start).
pub fn rows() -> Vec<NetRow> {
    let now = crate::sampler::now_s();
    {
        let mut st = lock(&STATE);
        st.last_ask = now;
        if !st.running && st.last_fail.is_none_or(|f| now >= f + RETRY_S) {
            match start() {
                Ok(()) => (st.running, st.last_fail) = (true, None),
                Err(e) => {
                    eprintln!("net by process: {e}");
                    st.last_fail = Some(now);
                }
            }
        }
    }
    lock(&METER).rows(now)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// EVENT_TRACE_PROPERTIES with room for the session name after it, 8-byte aligned.
fn properties() -> Vec<u64> {
    let size = size_of::<EVENT_TRACE_PROPERTIES>() + (SESSION.len() + 1) * 2;
    let mut buf = vec![0u64; size.div_ceil(8)];
    let p = buf.as_mut_ptr().cast::<EVENT_TRACE_PROPERTIES>();
    unsafe {
        (*p).Wnode.BufferSize = size as u32;
        (*p).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        (*p).Wnode.ClientContext = 1; // QueryPerformanceCounter timestamps
        (*p).LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        (*p).LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
    }
    buf
}

/// Stops our session if one exists (also one a crashed run left behind). Safe to call any time.
pub fn stop() {
    let mut props = properties();
    unsafe { ControlTraceW(CONTROLTRACE_HANDLE { Value: 0 }, wide(SESSION).as_ptr(), props.as_mut_ptr().cast(), EVENT_TRACE_CONTROL_STOP) };
}

unsafe extern "system" fn on_event(rec: *mut EVENT_RECORD) {
    let r = unsafe { &*rec };
    if r.UserData.is_null() {
        return;
    }
    let data = unsafe { std::slice::from_raw_parts(r.UserData.cast::<u8>(), r.UserDataLength as usize) };
    if let Some((pid, dir, bytes)) = parse(r.EventHeader.EventDescriptor.Id, data) {
        lock(&METER).add(crate::sampler::now_s(), pid, dir, bytes as u64);
    }
}

fn start() -> Result<(), String> {
    stop();
    let name = wide(SESSION);
    let mut props = properties();
    let mut session = CONTROLTRACE_HANDLE::default();
    unsafe {
        let code = StartTraceW(&mut session, name.as_ptr(), props.as_mut_ptr().cast());
        if code != 0 {
            return Err(format!("cannot start the ETW session (OS error {code})"));
        }
        let code = EnableTraceEx2(session, &PROVIDER, EVENT_CONTROL_CODE_ENABLE_PROVIDER, TRACE_LEVEL_INFORMATION as u8, KEYWORDS, 0, 0, std::ptr::null());
        if code != 0 {
            stop();
            return Err(format!("cannot enable Kernel-Network (OS error {code})"));
        }
        let mut name = name;
        let mut log: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
        log.LoggerName = name.as_mut_ptr();
        log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        log.Anonymous2.EventRecordCallback = Some(on_event);
        let trace = OpenTraceW(&mut log);
        if trace.Value == u64::MAX {
            stop();
            return Err("cannot open the ETW session".into());
        }
        // ProcessTrace blocks, calling on_event, until the session stops.
        std::thread::spawn(move || {
            ProcessTrace(&trace, 1, std::ptr::null(), std::ptr::null());
            CloseTrace(trace);
            lock(&STATE).running = false;
        });
    }
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(5));
        let st = lock(&STATE);
        if !st.running {
            return;
        }
        if idle(st.last_ask, crate::sampler::now_s()) {
            drop(st);
            stop();
            return;
        }
    });
    Ok(())
}

#[cfg(test)]
#[path = "tests/netetw.rs"]
mod tests;
