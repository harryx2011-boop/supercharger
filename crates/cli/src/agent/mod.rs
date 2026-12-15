//! Handlers for every `Host::Both` tool in `supercharge_core::tools::TOOLS`, shared by
//! supercharge-mcp and the app's built-in AI (plan 2026-11-09-v0.3). One module per group, each
//! with its own `HANDLERS` list; a new tool is one line in its group's list.

pub mod cpu;
pub mod diagnose;
mod elevated;
pub mod gpu;
mod lockdir;
pub mod memory;
pub mod queue;
pub mod sys;
pub mod time;
pub mod tweaks;

use serde_json::Value;

pub type Handler = fn(&Value) -> Result<Value, String>;

const GROUPS: &[&[(&str, Handler)]] = &[memory::HANDLERS, queue::HANDLERS, diagnose::HANDLERS, cpu::HANDLERS, gpu::HANDLERS, tweaks::HANDLERS];

const COUNT: usize = {
    let (mut n, mut i) = (0, 0);
    while i < GROUPS.len() {
        n += GROUPS[i].len();
        i += 1;
    }
    n
};

const fn join() -> [(&'static str, Handler); COUNT] {
    let mut out = [GROUPS[0][0]; COUNT];
    let (mut k, mut g) = (0, 0);
    while g < GROUPS.len() {
        let mut i = 0;
        while i < GROUPS[g].len() {
            out[k] = GROUPS[g][i];
            k += 1;
            i += 1;
        }
        g += 1;
    }
    out
}

/// `(tool name, handler)`, every group joined.
pub const HANDLERS: &[(&str, Handler)] = &join();

pub fn handler(name: &str) -> Option<Handler> {
    HANDLERS.iter().find(|(n, _)| *n == name).map(|(_, h)| *h)
}

pub(crate) fn u64_arg(args: &Value, key: &str) -> Option<u64> {
    args.get(key).and_then(Value::as_u64)
}

pub(crate) fn str_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

/// `n` from cpu_top / gpu_top: 1-50, default 10.
pub(crate) fn top_n(args: &Value) -> usize {
    args.get("n").and_then(Value::as_f64).map_or(10, |n| (n.trunc() as i64).clamp(1, 50) as usize)
}

/// `%USERPROFILE%`, where the gate CLI keeps its state.
pub(crate) fn home() -> std::path::PathBuf {
    std::env::var_os("USERPROFILE").map(Into::into).unwrap_or_default()
}

#[cfg(test)]
mod tests;
