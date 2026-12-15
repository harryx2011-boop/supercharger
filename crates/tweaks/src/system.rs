//! What the engine reads and writes on the machine, behind a seam so the rules can be tested
//! without touching real services or registry values.

use crate::catalog::{Action, StartType};
use crate::sys;
use crate::val::Val;

pub trait System {
    fn read(&self, a: &Action) -> Result<Val, String>;
    fn write(&self, a: &Action, v: &Val) -> Result<(), String>;
    /// `None` when no such service is installed.
    fn service_start(&self, name: &str) -> Result<Option<StartType>, String>;
    /// False when no such scheduled task is registered.
    fn task_exists(&self, path: &str) -> Result<bool, String>;
}

/// The real machine.
pub struct Real;

impl System for Real {
    fn read(&self, a: &Action) -> Result<Val, String> {
        sys::read(a)
    }

    fn write(&self, a: &Action, v: &Val) -> Result<(), String> {
        sys::write(a, v)
    }

    fn service_start(&self, name: &str) -> Result<Option<StartType>, String> {
        sys::service_start(name)
    }

    fn task_exists(&self, path: &str) -> Result<bool, String> {
        sys::task_exists(path)
    }
}
