//! Desktop and terminal clients share batch semantics, archive layout and version checks.
pub mod control;
#[cfg(any(windows, target_os = "macos", test))]
pub mod desktop;
pub mod installation;
pub mod send;
pub mod update;
