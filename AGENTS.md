# AI Agent Instructions — Altair App Store

Follow these rules whenever modifying or extending this repository:

## Project Stack & Architecture

- **Language:** Pure Rust (Edition 2024), strictly statically typed.
- **UI Framework:** `gpui-kit` (`0.11.x` — GPUI + `gpui-component` + `gpui-base` + `gpui-kit-assets`). Zero WebView/Electron.
- **Async Runtime Bridge:** `altair-app` runs GPUI's UI executor alongside a shared `tokio::runtime::Runtime` (`state.runtime`). Never call `tokio::process` or `reqwest` directly inside `cx.spawn` without running inside `state.runtime.spawn(...)` and bridging back via `tokio::sync::oneshot` or `mpsc::unbounded_channel`.
- **Workspace Layout:**
  - `crates/altair-core`: Domain models, settings, `.toml` themes, `.toml` bundles. Keep free of GUI/process/SQLite dependencies.
  - `crates/altair-catalog`: `rusqlite` (bundled) + FTS5 search, `source2.msix` parser, `zstd` catalog sync.
  - `crates/altair-pm`: `PackageProvider` trait, WinGet CLI, Scoop, Chocolatey, Registry ARP scanner, GitHub Releases client, leftover scanner.
  - `crates/altair-app`: GPUI views (`src/views/`), reusable components (`src/components.rs`), theme loader (`src/theme_loader.rs`), and Windows resource embedding (`build.rs`).

## Coding & UI Conventions

- Use `gpui_kit::assets::IconName` with `AllAssets` (via `AltairAssets`) for Lucide icons and `altair_logo(size)` (`assets/icons/altair.png`) for Altair branding.
- Edit global theme state exclusively via `Theme::update(cx, |theme| ...)` so `colors`, `tokens`, and `gpui-base` projections remain synchronized.
- Keep `FluentBuilder as _`, `Sizable as _`, `StyledExt as _`, and `ActiveTheme as _` imported where needed.
- Never duplicate UI card/chip rendering logic—reuse helpers in `crates/altair-app/src/components.rs`.
- Never commit private planning docs (`Docs/` or `*product_engineering_plan.md`); verify `git status` keeps them ignored.

## Versioning, Changelog & Release Governance

1. **Never Bump App Version Without Explicit Permission:**
   - **Always ask the user/maintainer before updating `[workspace.package].version` in `Cargo.toml`.**
   - Only authorized maintainers (`@dcryptoniun` or collaborators with `admin`/`maintain` permissions, enforced by `.github/CODEOWNERS` and CI) may authorize or commit a version bump.
2. **Always Check & Update `CHANGELOG.md`:**
   - Follow [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) with `## [Unreleased]` at the top.
   - **For normal feature/fix/catalog changes:** Whenever a change affects users, add concise entries under `## [Unreleased]` (`Added`, `Changed`, `Fixed`, `Removed`, `Security`).
   - **When preparing an authorized version bump (`X.Y.Z`):**
     1. Inspect **all commits and changes since the last version tag** (`git log v<prev>..HEAD --oneline`, or `git log --oneline` for the first release) and reconcile them with `## [Unreleased]`.
     2. Move all changes since the previous release into a new dated heading `## [X.Y.Z] - YYYY-MM-DD`, leave an empty `## [Unreleased]` heading above it, and update the comparison links at the bottom of `CHANGELOG.md`.
     3. Validate metadata with `python .github/scripts/release_helper.py check --require-version-section`.
     4. Merging/pushing the authorized `Cargo.toml` version bump to `main` automatically triggers `.github/workflows/release.yml`, which builds Windows x64 binaries, tags `vX.Y.Z`, and creates the GitHub Release using the extracted `CHANGELOG.md` notes.

## Verification Checklist

Before concluding any change, always run and verify:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p altair-app
python .github/scripts/release_helper.py test
python .github/scripts/release_helper.py check
python .github/scripts/release_helper.py notes --if-present
```
