//! Standalone console CLI executable (`altair-cli.exe`).
//!
//! - When installed **alongside** the GUI as `altair.com`, invoking `altair` with no arguments
//!   or GUI flags (`--open-uri`, `--minimized`, `altair://...`) delegates cleanly to `altair.exe`.
//! - When installed **standalone** (CLI-only installer) with no sibling GUI, invoking `altair`
//!   prints the terminal artwork banner and quick-start help instead of attempting to spawn itself.

use altair_cli::{banner, cli, gui_installer};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() <= 1 {
        if let Some(gui_exe) = gui_installer::find_sibling_gui_exe() {
            std::process::exit(cli::spawn_gui_exe(&gui_exe, &[]));
        }
        banner::print_banner_if_allowed(false, false);
        println!("Quick start:");
        println!("  altair help              Show all available commands");
        println!("  altair doctor            Check paths, elevation, catalog & providers");
        println!("  altair search <query>    Search the local catalog");
        println!("  altair check             Check pending app updates");
        println!("  altair install gui       Download & install the full Altair Desktop GUI");
        std::process::exit(0);
    }

    match cli::run_cli_with_args(&args, false) {
        Some(code) => std::process::exit(code),
        None => {
            let forward: Vec<String> = args.into_iter().skip(1).collect();
            if let Some(gui_exe) = gui_installer::find_gui_exe() {
                std::process::exit(cli::spawn_gui_exe(&gui_exe, &forward));
            }
            eprintln!(
                "Altair Desktop GUI is not installed. Run `altair install gui` to install it."
            );
            std::process::exit(3);
        }
    }
}
