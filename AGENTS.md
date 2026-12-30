# AI Agent Instructions — Altair App Store

Follow these rules whenever modifying or extending this repository:

## Project Stack & Architecture

- **Language:** Pure Rust (Edition 2024), strictly statically typed.
- **UI Framework:** `gpui-kit` (`1.0.0` — GPUI + `gpui-component` + `gpui-base` + `gpui-kit-assets`). Zero WebView/Electron.
- **Async Runtime Bridge:** `altair-app` runs GPUI's UI executor alongside a shared `tokio::runtime::Runtime` (`state.runtime`). Never call `tokio::process` or `reqwest` directly inside `cx.spawn` without running inside `state.runtime.spawn(...)` and bridging back via `tokio::sync::oneshot` or `mpsc::unbounded_channel`.
- **Workspace Layout & Strict Dependency Graph (Acyclic DAG):**
  - `crates/altair-core`: Domain models, settings, `.toml` themes, `.toml` bundles, `fluent-bundle` i18n. Keep free of GUI/process/SQLite/network dependencies.
  - `crates/altair-catalog`: `rusqlite` (bundled) + FTS5 search, `source2.msix` parser, `zstd` catalog sync (depends only on `altair-core`).
  - `crates/altair-pm`: `PackageProvider` trait, WinGet CLI, Scoop, Chocolatey, Registry ARP scanner, GitHub Releases client, leftover scanner, shortcut guard (depends only on `altair-core`).
  - `crates/altair-app`: GPUI views (`src/views/`), reusable components (`src/components.rs`), theme loader (`src/theme_loader.rs`), headless CLI (`src/cli.rs`), and Windows resource embedding (`build.rs`). Never introduce circular crate dependencies.
- **Security & Provider Invariants:**
  - Never construct shell strings or pass unvalidated arguments to `cmd /C` or PowerShell: validate identifiers/targets via `validate_package_identifier` / `validate_scoop_target` and always pass isolated arguments via `Command::args(&[...])`.
  - Never request or force UAC Administrator elevation (`requires_elevation()`) for standard user-scoped **Scoop** packages, and keep mixed batch queues strictly split.
  - Keep SHA-256 verification fail-closed on catalog sync and self-updates, and keep `cargo clippy --workspace --all-targets --locked -- -D warnings` clean.
- **Catalog, Provider ID & Scope Accuracy Rules:**
  - **Exact Case-Sensitive WinGet IDs:** Verify every WinGet ID against live WinGet with `winget show --id <Id> --exact` (e.g., `kangfenmao.CherryStudio`, not `KangfenMao.CherryStudio`; never invent or guess `Publisher.App` IDs). Remove upstream-deleted WinGet IDs rather than leaving `No package found` entries.
  - **Scope & Elevation Accuracy (`no_admin_required`):** Before marking `no_admin_required = true` or adding the `"no-admin"` badge in `dcryptoniun/altair-catalog`, verify `winget show --id <Id> --exact --scope user` actually resolves an installer (or that a Scoop / portable user-scope source is primary). When `WingetProvider` installs under default `User` scope and receives `No applicable installer found` (`0x8A150010` / `0x8A150014`), recover cleanly via Machine/unscoped retry and cross-source fallback.
  - **Scoop, Chocolatey & GitHub Slugs:** Verify Scoop manifests against official buckets (`main/<pkg>` for `Main`, `extras/<pkg>` for GUI/Extras apps, `games/<pkg>` for Games — never leave an Extras package unprefixed), verify Chocolatey IDs exist, and verify every `github_repo` (`owner/repo`) returns HTTP `200` and publishes Windows assets (`.msi`, `.msix`, `.exe`, or `.zip`). Prefer adding exact/glob `{version}` asset hints (`github_setup_asset`, `github_portable_asset`, `github_arm64_asset`) when a GitHub repository ships multiple Windows variants.
  - **Reject Low-Quality Submissions:** Never curate abandonware, adware/PUP installers, unattributed repacks, or thin broken wrappers lacking an official upstream publisher, valid HTTPS homepage, and working Windows releases.
- **Multi-Repo Single-Source-of-Truth Sync Rule:**
  - When updating Windows CLI flags, settings workflows, catalog schema, or user-facing features in `AltairAppStore`, synchronize matching documentation/scripts in **`dcryptoniun/altair-website`** and **`dcryptoniun/altair-catalog`** as appropriate (never leave `altair.exe` legacy examples or stale release metadata).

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
2. **Release-Time `CHANGELOG.md` Generation (Avoid PR Merge Conflicts):**
   - Follow [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) with `## [Unreleased]` at the top.
   - **For normal feature/fix/i18n/docs PRs:** **Do NOT edit `CHANGELOG.md`** on normal PRs — use clear Conventional Commit PR titles (`feat(...)`, `fix(...)`, `refactor(...)`, `docs(...)`, `chore(...)`). Contributor credits are tracked automatically via `thanks.yml`, `### Contributors`, and GitHub merged PR history.
   - **When preparing an authorized version bump (`X.Y.Z`):**
     1. Run `python .github/scripts/release_helper.py draft --version X.Y.Z` to generate grouped `Added` / `Changed` / `Fixed` / `Removed` / `Security` bullets and `### Contributors` from commits since the last `v*` tag (reconcile with any manual notes already under `## [Unreleased]`).
     2. Add a concise `### Highlights` summary under `## [X.Y.Z] - YYYY-MM-DD`, leave an empty `## [Unreleased]` heading above it, and update the comparison links at the bottom of `CHANGELOG.md`.
     3. Validate metadata with `python .github/scripts/release_helper.py check --require-version-section`.
     4. Merging/pushing the authorized `Cargo.toml` version bump to `main` automatically triggers `.github/workflows/release.yml`, which builds Windows x64 binaries, tags `vX.Y.Z`, and creates the GitHub Release using the extracted `CHANGELOG.md` notes.

## Documentation & Governance Sync

Always review and keep **all** repository documentation synchronized whenever user-facing features, dependencies, CLI flags, permissions, or workflows change:
- `README.md`: Keep `README.md` as an evergreen, comprehensive feature overview of **all** current app capabilities—whenever any new feature is added, or an existing feature, dependency, CLI flag, shortcut, or workflow is changed or removed, update `README.md` (features, architecture layout, CLI commands, keyboard shortcuts, and build prerequisites) rather than writing version-only notes.
- `CONTRIBUTING.md`: Keep contributor setup, external `dcryptoniun/altair-catalog` curation rules, PR/changelog checks, and **Contributor vs. Maintainer vs. Admin (`@dcryptoniun`)** rules accurate.
- `SECURITY.md`: Keep elevation policy, SHA-256 catalog/self-update verification notes, and reporting channels accurate.
- `CHANGELOG.md` & `Docs/roadmap.md`: Reconcile completed items, version history, and Milestone roadmaps (keep `Docs/` ignored and never committed).
- `.github/` (`CODEOWNERS`, `dependabot.yml`, `ISSUE_TEMPLATE/*`, `PULL_REQUEST_TEMPLATE.md`, `workflows/*`): Verify labels, permission gates (`admin`/`maintain` vs contributor), and Windows CI checks match current workflows.

## Verification Checklist

Before concluding any change, always run and verify:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --locked -p altair-app
python .github/scripts/i18n_check.py --strict
python .github/scripts/vt_scan.py test
python .github/scripts/release_helper.py test
python .github/scripts/release_helper.py check
python .github/scripts/release_helper.py notes --if-present
```
