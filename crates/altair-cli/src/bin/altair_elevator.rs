#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! In-house elevated package execution helper (`altair-elevator.exe`).
//! Launched via Win32 `ShellExecuteExW("runas", ...)` so Windows UAC displays
//! Altair's own application icon and metadata instead of Windows PowerShell.

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut manifest_path: Option<PathBuf> = None;

    while let Some(arg) = args.next() {
        if arg == "--job" {
            manifest_path = args.next().map(PathBuf::from);
            break;
        }
    }

    let Some(path) = manifest_path else {
        std::process::exit(2);
    };

    std::process::exit(altair_pm::elevated::execute_elevated_manifest(&path));
}
