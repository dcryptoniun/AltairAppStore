//! Standalone GUI-free CLI library shared by `altair-cli` (`altair.com` / standalone `altair.exe`)
//! and the desktop GPUI shell (`altair-app`).

pub mod banner;
pub mod cli;
pub mod gui_installer;
pub mod ipc_pipe;

pub use cli::{run_cli_with_args, spawn_sibling_gui};
