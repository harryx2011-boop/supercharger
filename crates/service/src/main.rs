//! supercharge-service: the elevated engine (sampler, cleaners, tweaks, pipe server).
//! `run` is what the service manager starts; `console` serves the pipe in this window for testing,
//! allowing only the user who runs it; `install` and `uninstall` need an elevated shell.

mod alerts;
mod approvals;
mod boot;
mod cleaners;
mod diag;
mod gpu;
mod history;
mod install;
mod levels;
mod netetw;
mod pipe;
mod profiles;
mod sampler;
mod service;
mod store;
mod token;
mod verbs;

use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::core::BOOL;
use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

static CONSOLE_STOP: AtomicBool = AtomicBool::new(false);

fn console() -> Result<(), String> {
    let me = token::own().ok_or("cannot read this process's token")?;
    eprintln!("serving {} for {} (console mode, Ctrl+C to stop)", supercharge_core::PIPE_NAME, me.sid);
    sampler::spawn(&CONSOLE_STOP, me.integrity >= install::HIGH_RID);
    gpu::fan::spawn(&CONSOLE_STOP);
    diag::spawn(&CONSOLE_STOP);
    profiles::spawn(&CONSOLE_STOP);
    // Ctrl+C stops the pipe loop instead of killing the process, so the fans go back to auto.
    unsafe { SetConsoleCtrlHandler(Some(on_ctrl), 1) };
    let served = pipe::serve(&me.sid, &CONSOLE_STOP);
    gpu::fan::release_if_active();
    served
}

/// CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT: Windows ends the process as soon as
/// the handler returns, so the fans go back to auto here, not after the pipe loop.
fn killed_after_handler(kind: u32) -> bool {
    matches!(kind, 2 | 5 | 6)
}

unsafe extern "system" fn on_ctrl(kind: u32) -> BOOL {
    CONSOLE_STOP.store(true, Ordering::SeqCst);
    if killed_after_handler(kind) {
        gpu::fan::release_if_active();
    }
    1
}

fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        Some("run") => service::run(),
        Some("console") => console(),
        Some("install") => install::install(),
        Some("uninstall") => install::uninstall(),
        _ => Err("usage: supercharge-service run | console | install | uninstall".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn close_logoff_and_shutdown_release_the_fans_in_the_handler() {
        assert!([2, 5, 6].into_iter().all(super::killed_after_handler));
        assert!(![0, 1].into_iter().any(super::killed_after_handler), "Ctrl+C and Ctrl+Break return through the pipe loop");
    }
}
