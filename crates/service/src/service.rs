//! The Windows service entry: the SCM starts `supercharge-service.exe run`, which hands control to
//! the dispatcher. Stop and shutdown set a flag the pipe loop and the sampler check.

use std::ffi::OsString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows_service::service::{ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::{define_windows_service, service_dispatcher};

pub const NAME: &str = "supercharge";

static STOP: AtomicBool = AtomicBool::new(false);

define_windows_service!(ffi_main, service_main);

pub fn run() -> Result<(), String> {
    service_dispatcher::start(NAME, ffi_main).map_err(|e| format!("not started by the service manager: {e}"))
}

fn service_main(_args: Vec<OsString>) {
    let _ = run_service();
}

fn status(state: ServiceState, controls: ServiceControlAccept, code: u32) -> ServiceStatus {
    ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: controls,
        exit_code: ServiceExitCode::Win32(code),
        checkpoint: 0,
        wait_hint: Duration::default(),
        process_id: None,
    }
}

fn run_service() -> windows_service::Result<()> {
    let handle = service_control_handler::register(NAME, |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            STOP.store(true, Ordering::SeqCst);
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    })?;
    handle.set_service_status(status(ServiceState::Running, ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN, 0))?;
    crate::sampler::spawn(&STOP, true);
    crate::gpu::fan::spawn(&STOP);
    crate::diag::spawn(&STOP);
    crate::profiles::spawn(&STOP);
    let code = match crate::install::allowed_sid().and_then(|sid| crate::pipe::serve(&sid, &STOP)) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    };
    // A stop must never leave the fans on our curve (plan risks).
    crate::gpu::fan::release_if_active();
    handle.set_service_status(status(ServiceState::Stopped, ServiceControlAccept::empty(), code))
}
