# Contributing to Altair App Store

Thank you for helping build Altair! Every contribution—from curating a great Windows app to fixing UI bugs or improving package backends—helps make Windows software discovery fast, clean, and open source.

## Development Setup

1. Install **Rust** via [rustup](https://rustup.rs/) (edition 2024, Rust 1.89+).
2. Ensure **MSVC Build Tools** and the **Windows 10/11 SDK** are installed.
3. Clone the repository and verify everything builds and passes tests:

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p altair-app
```

## Code Guidelines

- **Static Typing & Clarity:** Keep functions focused, small, and strongly typed across crate boundaries (`altair-core`, `altair-catalog`, `altair-pm`, `altair-app`).
- **Crate Boundaries:**
  - `altair-core`: Pure domain structs, settings, `.toml` themes, `.toml` bundles (no GUI/WinGet subprocess dependencies).
  - `altair-catalog`: SQLite + FTS5 queries, `source2.msix` parsing, and catalog sync.
  - `altair-pm`: Package manager backends (`WinGet`, `Scoop`, `GitHub Releases`), Windows Registry ARP detection, and leftover cleanup scanning.
  - `altair-app`: GPUI + `gpui-kit` UI, state wiring, and theming.
- **Formatting & Lints:** Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` before opening a pull request.

## Curating Apps (`assets/catalog/curated.toml`)

To propose a new curated application:

1. Verify the exact WinGet ID (`winget show <Id>`) and optional Scoop / GitHub repository identifiers.
2. Add an `[[apps]]` block in `assets/catalog/curated.toml` using one or more of the 12 core category slugs:
   - `browsers`, `developer`, `media`, `design`, `productivity`, `utilities`, `gaming`, `security`, `communication`, `ai`, `cloud`, `foss-gems`
3. Only apply badges you have verified (`foss`, `portable`, `verified`, `no-telemetry`, `self-updating`, `no-admin`).
4. Run `cargo test -p altair-catalog` to verify TOML schema and starter pack integrity.

## Adding a Built-in Theme (`assets/themes/`)

Drop a `.toml` file in `assets/themes/` following the schema in `altair-midnight.toml` and run `cargo test -p altair-app` to validate all hex color values.

## Pull Request Process

1. Create a descriptive branch (`feat/...`, `fix/...`, `catalog/...`).
2. Keep PRs focused and include screenshots for UI changes.
3. Update `CHANGELOG.md` under `[Unreleased]` for user-visible changes.
