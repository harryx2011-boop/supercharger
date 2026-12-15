//! Shared rules: tweak, cleaner, sensor and profile registries live here.

pub mod alerts;
pub mod auth;
pub mod diag;
pub mod games;
pub mod memory;
pub mod profiles;
pub mod protocol;
pub mod tools;

/// Pipe name the service listens on and every client connects to.
pub const PIPE_NAME: &str = r"\\.\pipe\supercharge";

#[cfg(test)]
mod tests {
    #[test]
    fn pipe_name_is_the_win32_local_pipe_form() {
        assert_eq!(super::PIPE_NAME, r"\\.\pipe\supercharge");
    }
}
