# AI Agent Instructions — Altair App Store

Follow these rules whenever modifying or extending this repository:

## Project Stack & Architecture

- **Language:** Pure Rust (Edition 2024), strictly statically typed.
- **UI Framework:** `gpui-kit` (`0.11.x` — GPUI + `gpui-component` + `gpui-base` + `gpui-kit-assets`). Zero WebView/Electron.
- **Async Runtime Bridge:** `altair-app` runs GPUI's UI executor alongside a shared `tokio::runtime::Runtime` (`state.runtime`). Never call `tokio::process` or `reqwest` directly inside `cx.spawn` without running inside `state.runtime.spawn(...)` and bridging back via `tokio::sync::oneshot` or `mpsc::unbounded_channel`.
- **Workspace Layout:**
  - `crates/altair-core`: Domain models, settings, `.toml` themes, `.toml` bundles. Keep free of GUI/process/SQLite dependencies.
  - `crates/altair-catalog`: `rusqlite` (bundled) + FTS5 search, `source2.msix` parser, `zstd` catalog sync.
  - `crates/altair-pm`: `PackageProvider` trait, WinGet CLI, Scoop, Registry ARP scanner, GitHub Releases client, leftover scanner.
  - `crates/altair-app`: GPUI views (`src/views/`), reusable components (`src/components.rs`), theme loader (`src/theme_loader.rs`), and Windows resource embedding (`build.rs`).

## Coding & UI Conventions

- Use `gpui_kit::assets::IconName` with `AllAssets` (via `AltairAssets`) for Lucide icons and `altair_logo(size)` (`assets/icons/altair.png`) for Altair branding.
- Edit global theme state exclusively via `Theme::update(cx, |theme| ...)` so `colors`, `tokens`, and `gpui-base` projections remain synchronized.
- Keep `FluentBuilder as _`, `Sizable as _`, `StyledExt as _`, and `ActiveTheme as _` imported where needed.
- Never duplicate UI card/chip rendering logic—reuse helpers in `crates/altair-app/src/components.rs`.
- Never commit private planning docs (`Docs/` or `*product_engineering_plan.md`); verify `git status` keeps them ignored.

## Verification Checklist

Before concluding any change, always run and verify:

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build -p altair-app
```
