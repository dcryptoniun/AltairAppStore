//! Synchronous console CLI companion wrapper (`altair.com` / `altair-cli.exe`).
//! Resolves `altair check`, `altair sync`, `altair update`, `altair export`, and `altair ui`
//! synchronously in PowerShell/CMD while delegating GUI launches (`altair`, `altair ui`) to `altair.exe`.

#[path = "../cli/mod.rs"]
mod cli;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() <= 1 {
        std::process::exit(cli::spawn_sibling_gui(&[]));
    }

    match cli::run_cli_with_args(&args, false) {
        Some(code) => std::process::exit(code),
        None => {
            // Forward GUI/scheduler flags (e.g. `--minimized`, `--open-uri`, `altair://...`) to `altair.exe`.
            let forward: Vec<String> = args.into_iter().skip(1).collect();
            std::process::exit(cli::spawn_sibling_gui(&forward));
        }
    }
}
