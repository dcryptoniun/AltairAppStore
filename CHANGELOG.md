# Changelog

All notable changes to **Altair App Store** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.7] - 2026-12-13

### Added
- **Bulk Update Plan Preview Modal (`state.rs`, `app/{mod,queue_runner}.rs`, `views/updates/mod.rs`):** Clicking **Update All** or **Update Selected** now opens an interactive **Review Update Plan** confirmation dialog displaying each target app's scope, `UAC Admin` requirement, `Running` state, `! Host Changed` alert, and per-item checkboxes before queueing updates.
- **Provider Scan Health & PowerShell 5.1 Fallback Visibility (`altair-pm/src/{provider,deps}.rs`, `app/sync_tasks.rs`, `views/{updates,library,settings/updates_packages/packages_hooks}.rs`):** Added explicit per-provider `InventoryScanReport` tracking across WinGet, Scoop, Chocolatey, and Registry ARP (surfacing an `Incomplete Scan` indicator and explanatory tooltips for `Unmanaged` apps instead of silently dropping errors), plus a **Windows PowerShell 5.1 (`powershell.exe`)** fallback card in **Settings → Dependencies** (`Active Fallback` when PowerShell 7 is missing, `Standby Fallback` otherwise).
- **Four Everyday Community Localizations & View Wiring (`assets/locales/{fr-FR,pt-BR,ja-JP,zh-CN}/main.ftl`, `altair-core/src/i18n.rs`, `views/*.rs`):** Expanded built-in Fluent UI localization from 4 to **8 full-parity languages** (`en-US`, `de-DE`, `es-ES`, `fr-FR`, `hi-IN`, `ja-JP`, `pt-BR`, `zh-CN` — `95` keys at 100% parity) written in natural, conversational everyday phrasing, and wired localization keys across **Discover**, **Browse**, **Library**, **Updates**, **Activity Queue**, **Startup Apps**, **Audit Logs**, **Starter Packs**, **Support**, and **Changelog**.
- **Safety-Classified Clean Uninstall Assistant (`altair-pm/src/cleanup.rs`, `views/library.rs`, `app/{actions,chrome,queue_runner}.rs`):** Extended post-uninstall leftover scanning across `%APPDATA%`, `%LOCALAPPDATA%`, `%LOCALAPPDATA%Low`, and read-only `%ProgramData%`, cross-checking still-installed apps, shared publisher directories, active install paths, and running processes (`Safe to Remove`, `Caution / Shared`, `Needs Admin (Manual)`, `In Use — Skipped`), with per-folder selection checkboxes, `Safe Only` / `Select Removable` presets, and direct File Explorer `Open` buttons.
- **Always-Show Queue Terminal Preference (`altair-core/src/settings.rs`, `app/actions.rs`, `views/settings/logs_shortcuts.rs`):** Added an **Always show live terminal drawer in Activity Queue** setting (enabled by default) so the terminal output drawer stays expanded automatically whenever opening the Queue.
- **Queue Elapsed Timers, Monospace Terminal & Updates Self-Update Action (`views/queue.rs`, `views/updates/mod.rs`, `app/queue_runner.rs`):** Displayed live per-task elapsed timers (`1s` ticks while viewing Queue), rendered the terminal stream in `Consolas`, and surfaced a direct **Check / Download / Install Altair Update** button in the Updates header whenever Altair is listed under self-updaters or an update is ready.

### Changed
- **Discover Storefront Rotation, Backfill & Chip Clarity (`views/discover.rs`, `app/sync_tasks.rs`):** Fixed Discover's misleading active-looking **All Categories** chip by turning it into a neutral **Browse All Applications** quick-jump pill, dynamically backfilled hidden installed slots with unseen curated apps, and rotated Discover rails on each update/inventory refresh timer cycle.
- **Altair App Store Self-Updating Classification (`altair-pm/src/provider.rs`):** Marked `Mayank.Altair` / `dcryptoniun.AltairAppStore` / `Altair App Store` as `is_self_updating` so Altair manages its own verified updates cleanly via its in-app SHA-256 self-updater.
- **Clean Uninstall Timing & UI Motion Polish (`views/library.rs`, `components.rs`, `app/mod.rs`):** Removed premature pre-uninstall `Scan Leftovers` buttons from already-installed Library rows so scans run naturally post-uninstall, and refined tactile hover/active press feedback, card elevation shadows, chip highlights, and cleanup/modal entrance animations across the app.
- **Inno Setup 7.1.1 (64-bit) Installer Toolchain (`.github/workflows/release.yml`, `packaging/windows/`, `.github/scripts/release_helper.py`):** Upgraded the Windows Setup Installer pipeline and `altair-setup.iss` from Inno Setup 6 to native 64-bit **Inno Setup 7.1.1** (`SetupArchitecture=x64`, adaptive `WizardStyle=modern dynamic`, `JRSoftware.InnoSetup.7` + SHA-256 verified fallback, `-RequireInno7` enforcement, and pinned `vedantmgoyal9/winget-releaser` commit).
- **Library, Audit Logs, Pack Picker & Version Picker Show-All Pagination + Browse Filter Reset (`views/{library,logs,packs,detail/options,browse}.rs`, `state.rs`):** Replaced fixed item caps (`150` in Library, `300` in Audit Logs, `24` in Pack Builder picker, `10` in App Detail version chips) with explicit counts and **Show All / Collapse** toggles, and added a one-click **Reset All Filters** button when Browse filters yield no matches.
- **Dynamic HTTP `User-Agent` & SmartScreen / Antivirus Documentation (`state.rs`, `cli.rs`, `altair-pm/src/github.rs`, `README.md`, `SECURITY.md`):** Replaced hardcoded `Altair-App-Store/0.x` strings with `env!("CARGO_PKG_VERSION")` and documented Windows SmartScreen & antivirus ML false-positive verification steps (`ClamAV`, `VirusTotal v3`, `SHA256SUMS.txt`, and `gh attestation verify`).

### Fixed
- **Non-English Windows WinGet Inventory & Update Detection (`altair-pm/src/winget.rs`, `app/sync_tasks.rs` — fixes #33):** Rewrote fixed-width table parsing with UTF-8 character-offset column calculation, localized header dictionaries across Windows display languages (e.g. Spanish `Nombre / Id / Versión / Disponible / Origen`, French `ID`, German, Portuguese, Russian, CJK), multi-section `winget upgrade` sub-table parsing, language-agnostic prose/footer filtering, structural column-gap fallback, and `tracing::warn!` inventory failure logging.
- **WinGet Upgrade Denied (`0x8A150114` / `-1978334956`) & Upgrade Flag Fix (`altair-pm/src/winget.rs`, `app/queue_runner.rs`, `views/queue.rs` — fixes #32):** Added `0x8A150114` (`UpgradeBehavior: deny`) diagnostics, `Clean Upgrade` recovery for general apps, dedicated **Upgrade via Choco** + **Ignore in WinGet** buttons for `Chocolatey.Chocolatey`, and fixed `upgrade_with_options` mistakenly forwarding `interactive` to `--uninstall-previous`.
- **Live Carriage-Return (`\r`) Streaming for Large WinGet Downloads (`altair-pm/src/winget.rs` — helps #26):** Streamed non-elevated `winget` download progress and logs on every `\r` or `\n` boundary (`read_cr_or_lf_chunk`) and supported comma decimal separators in `parse_size_mb` so multi-hundred-MB installers show live progress & terminal logs instead of appearing stuck.

## [0.5.6] - 2026-12-11

### Added
- **TitleBar Live Activity Indicator (`state.rs`, `app/chrome.rs`):** Moved the active-queue status indicator from the bottom-right overlay into a compact, clickable **TitleBar** activity pill (`summarize_active_queue`) displaying the active app name, phase (`Downloading`, `Installing`, `Updating`, `Uninstalling`, `Queued`), progress percentage, and multi-task tooltip details.
- **Subtle Animations & Hover Transitions (`components.rs`, `app/{chrome,mod}.rs`, `views/*.rs`):** Added `animate_pop_in`, `hover_card_div`, and `selectable_hover_row` micro-interactions across storefront cards, Library/Updates/Startup/Queue/Audit rows, banners, detail tabs/screenshots, and confirmation modals, all respecting Windows/in-app Reduced Motion settings.
- **Community Locales & Language Dropdown (`assets/locales/`, `.github/scripts/i18n_check.py`, `views/settings/general_appearance.rs`, `altair-core/src/i18n.rs`):** Added full-parity **German (`de-DE`)**, **Spanish (`es-ES`)**, and **Hindi (`hi-IN`)** Fluent UI translations, replaced upfront locale chips in Settings with a clean dropdown selector hiding redundant `100%` tags and inviting community translators, and upgraded `i18n_check.py` with brace-depth tracking for multi-line Fluent select expressions plus built-in unit tests (`i18n_check.py test`).
- **Live Package Manager Dependency Update Checks (`altair-pm/src/deps.rs`, `views/settings/updates_packages/packages_hooks.rs`):** Probes actual available updates for **WinGet**, **PowerShell 7**, **Scoop**, **Chocolatey**, and **Git**, displaying `Update vX.Y.Z` badges and surfacing **Update** action buttons only when a newer release exists.

### Changed
- **Sponsor Screen Attribution & Action Layout (`views/sponsor.rs`):** Centered header branding with a clickable **Mayank Meena (`@dcryptoniun`)** GitHub profile button, removed the middle placeholder cards, removed outer card hover outlines, centered the sponsor action buttons, and gave **Buy Me a Coffee** custom signature styling.
- **Documentation, Screenshots & Governance (`README.md`, `screenshots/`, `AGENTS.md`):** Reorganized `README.md` into an evergreen feature showcase across all Altair capabilities, refreshed `screenshots/` (`home.png`, `browse.png`, `starter-packs.png`, `library.png`, and added `startup-apps.png`), and updated `AGENTS.md` to require evergreen `README.md` updates on future feature changes.
- **View Modularization & WinGet Identifier Prep (`views/{updates,detail,settings/updates_packages}`, `packaging/winget/`):** Split large view modules (`updates/{mod,rows,suppressed}.rs`, `settings/updates_packages/{mod,packages_hooks}.rs`, `detail/options.rs`) into smaller focused files and updated pre-submission WinGet manifests to `Mayank.Altair`.

### Fixed
- **Desktop & Start Menu Shortcut Suppression (`altair-pm/src/{shortcuts_guard,elevated}.rs`, `app/queue_runner.rs`, `main.rs`):** Resolved `User Shell Folders` Registry paths (covering OneDrive Desktop redirects, Public Desktop, and ProgramData Start Menu), added empty Start Menu subfolder cleanup, and wired `shortcuts_guard` directly inside elevated `altair-elevator.exe` jobs and background scheduler runs so Desktop/Start Menu shortcut toggles reliably suppress admin-created shortcuts too.

## [0.5.5] - 2026-12-10

### Added
- **In-House Admin Elevator Binary (`crates/altair-app/src/bin/altair_elevator.rs`, `altair-pm/src/elevated.rs`, `packaging/windows/`):** Replaced intermediate PowerShell UAC launches with a dedicated native Rust `altair-elevator.exe` companion invoked via Win32 `ShellExecuteExW("runas")`, displaying Altair's own icon and metadata in the Windows UAC dialog, validating elevated programs against an explicit package-manager allowlist, and streaming output live.
- **Sticky Bottom Queue Terminal Drawer & Queue Filters (`components.rs`, `views/queue.rs`, `state.rs`):** Moved the **Power-User Terminal Stream** into a pinned bottom footer (`sticky_page_with_footer`) so logs never scroll out of view on long queues, added Compact/Expand height toggle, per-task log filtering, `All`/`Active`/`Failed` filter chips, non-admin **Retry Failed (N)**, and 1-click **Copy Diagnostics** across Queue & Support.
- **Internet Connectivity Handling & Recovery (`altair-pm/src/{guards,winget}.rs`, `app/{chrome,sync_tasks,queue_runner}.rs`, `views/updates.rs`):** Added Windows NLA `ConnectivityState` detection (`Online`, `Constrained`, `Offline`), TitleBar & Updates **Offline** indicator with manual override/re-check, automatic pausing of background syncs/updates while offline with auto-refresh on reconnect, and extended WinGet HRESULT hints (`0x80072EE2`/`EE7`/`EFD`, `0x8A15000F`/`11`/`14`/`2B`).
- **WinGet Source Repair, Pin Sync & Running-App Conflict Prompt (`altair-pm/src/winget.rs`, `views/settings/updates_packages.rs`, `app/{mod,queue_runner,sync_tasks}.rs`):** Added **Repair WinGet Sources** (`winget source reset --force && winget source update`), **Sync WinGet Pins** (`winget pin list`), and a pre-update prompt (**Close App & Continue / Continue Anyway / Cancel**) when manually updating an app whose process is running.
- **Weekly Security Audit & WinGet/Scoop Manifest Prep (`.github/workflows/security-audit.yml`, `packaging/{winget,scoop,SUBMISSION.md}`):** Added scheduled weekly `cargo-audit` runs plus `Altair.Altair` WinGet 1.6+ and Scoop (`persist: ["data", "cache"]`) manifest templates for post-`v0.5.5` submission.

### Changed
- **Release Packaging Simplified to Setup Installer + Portable ZIP (`packaging/windows/`, `.github/workflows/release.yml`, `altair-pm/src/self_update.rs`):** Dropped the standalone `altair-vX.Y.Z-windows-x64.exe` artifact, keeping **Inno Setup Installer** and **Portable ZIP** (`altair.exe`, `altair.com`, `altair-elevator.exe`, `altair.portable`) + `SHA256SUMS.txt`.
- **Architecture & Binary Size Optimization (`Cargo.toml`, `assets/icons/altair*.png`, `crates/altair-app/src/app/`):** Split the 280 KB `app/mod.rs` into focused submodules (`actions.rs`, `chrome.rs`, `queue_runner.rs`, `sync_tasks.rs`, `tray_bridge.rs`), resized/recompressed `altair.png` (`1.16 MB` → `210 KB`), and configured `[profile.release]` (`lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`).
- **CI/CD, Antivirus Rescan & Issue Templates (#23–#28):** Hardened ClamAV signature caching and `freshclam` execution, added VirusTotal unsigned-binary heuristic thresholds and `security_rescan_tag` release re-scanning, strengthened PR governance checks, and added an **Altair App Store Version** field to `.github/ISSUE_TEMPLATE/bug_report.yml`.

### Fixed
- **Updates Auto-Refresh Race on Queue Completion (`state.rs`, `app/{queue_runner,sync_tasks}.rs`):** Queued pending refreshes instead of dropping them when `scanning_inventory` is active, and cleared completed packages optimistically from pending updates immediately on task completion.

## [0.5.4] - 2026-12-09

### Added
- **Scoop & Chocolatey Live Update Discovery (`altair-pm/src/{scoop,choco,provider,lib}.rs`, `app/mod.rs`, `cli.rs`):** Implemented native Rust Scoop live update discovery by comparing `<root>/apps/<app>/current/{manifest,install}.json` against `<root>/buckets/<bucket>/bucket/<app>.json` (skipping held/nightly apps and supporting optional `ScoopProvider::refresh_buckets()` on manual Refresh and `altair sync`), implemented `ChocoProvider::list_updates()` via `choco outdated -r --ignore-unfound` (skipping pinned packages), added `PackageProvider::requires_elevation()` + `source_requires_elevation()`, and wired multi-provider inventory/updates across **Updates**, Tray counts, `altair check`, `altair update`, and `altair export`.
- **Scoop Pre-Check, ANSI Log Cleaning & CLI Contract Tests (`altair-pm/src/{scoop,process}.rs`, `altair-app/src/cli.rs`):** Added `strip_ansi_escapes()` for clean Scoop/Chocolatey queue logs, avoided redundant `scoop bucket add` calls when bucket directories already exist locally, prevented non-global Scoop tasks from being queued under UAC elevation (including admin retries), and expanded CLI unit tests covering deterministic exit codes (`0`–`4`).
- **Installer Host Change Warnings (`views/updates.rs`, `state.rs`, `app/mod.rs`, `altair-pm/src/{winget,scoop}.rs`, `settings.rs`):** Detects when a pending WinGet or Scoop update downloads from a different hostname than the currently installed version, surfacing a non-blocking amber **`! Host Changed`** badge and detailed hover warning tooltip (`Old` vs. `New` host).
- **Auto-Update on Detection Toggle ON by Default (`settings.rs`, `views/settings/updates_packages.rs`, `app/mod.rs`):** Added a **Settings → Updates & Guards** toggle (**Automatically update apps as soon as updates are detected**, enabled by default alongside `UpdateMode::SilentAuto`), queuing detected non-running updates automatically as soon as scans finish (respecting Smart Guards, pinned/ignored apps, and Skip self-updating).
- **In-App Star on GitHub Button (`app/chrome.rs`, `views/sponsor.rs`, `assets/locales/en-US/main.ftl`):** Added a TitleBar and Sponsor screen **Star on GitHub** quick-action button opening `dcryptoniun/AltairAppStore`.
- **Release Antivirus, VirusTotal & SLSA Build Provenance Pipeline (`.github/workflows/{ci,release}.yml`, `.github/scripts/vt_scan.py`):** Added `security-audit` (`cargo-audit`) in CI and a post-release `security-scan-and-attest` job running GitHub SLSA Build Provenance (`actions/attest-build-provenance@v2`), ClamAV scanning, free-tier rate-limited (`<= 4 req/min`, 16s pacing, `429` backoff) VirusTotal API v3 artifact scanning with a Markdown detection table appended to GitHub Release notes, and `repository_dispatch` website sync triggers.

## [0.5.3] - 2026-12-08

### Added
- **Multi-Select Checkboxes & Batch Actions Across Views (`views/{discover,browse,updates,startup}.rs`, `components.rs`, `app/mod.rs`):** Added card & row selection checkboxes and contextual batch toolbars across **Discover** & **Browse** (`Install Selected`, `Save as Pack`, `Select Visible`), **Updates** (`Select All`, `Update Selected`, `Ignore Selected`), and **Startup Apps** (`Select Visible`, `Enable Selected`, `Disable Selected`) alongside **Library** (resolves `#20`).
- **Default Install Options & Shortcut Suppression (`altair-pm/src/shortcuts_guard.rs`, `settings.rs`, `views/settings/updates_packages.rs`):** Added global toggles under **Settings → Packages & Dependencies** to suppress new Desktop `.lnk`/`.url` icons (`no_desktop_shortcut`), suppress Start Menu shortcuts (`no_start_menu_shortcuts`), default to interactive installers (`default_interactive_installs`), and default hash-skip behavior (`default_skip_hash_check`), backed by post-install snapshot diff pruning.
- **Persistent Per-App Install & Update Options (`settings.rs`, `views/detail/mod.rs`, `app/mod.rs`):** Remember per-package scope, architecture, install directory, custom CLI arguments, skip-hash, shortcut guards, and interactive preference in App Detail and automatically apply them across installs, manual updates, auto-updates, Admin retries, and headless CLI runs.
- **UniGetUI `.ubundle` / `.json` & `winget export` Bundle Import (`altair-core/src/bundle.rs`, `views/packs.rs`, `cli.rs`):** Added native parsing and import support for UniGetUI `.ubundle`/`.json` package lists and `winget export` JSON manifests in Pack import, Gist/URL restore, and headless `altair restore`.
- **Installer SHA-256 Verification Badges (`altair-pm/src/github.rs`, `views/detail/mod.rs`):** Resolves published installer SHA-256 checksums from GitHub Releases (`SHA256SUMS.txt`, `.sha256` sidecars, or release bodies) and `winget show` manifests directly in **App Detail**.
- **Custom Tool Executable Overrides (`altair-pm/src/tool_paths.rs`, `views/settings/updates_packages.rs`):** Added **Path...** browse and Clear controls per package manager/tool (`WinGet`, `PowerShell 7`, `Scoop`, `Chocolatey`, `Git`) in **Settings → Packages & Dependencies**.
- **Fluent Localization Base & Community Kit (`assets/locales/en-US/main.ftl`, `altair-core/src/i18n.rs`, `views/settings/general_appearance.rs`, `.github/scripts/i18n_check.py`, `.github/ISSUE_TEMPLATE/translation.yml`):** Added embedded `fluent-bundle` / `unic-langid` localization (`en-US` canonical base, OS locale detection, external `<data_dir>/locales/` live override reload, Settings **Language & Localization** controls, and strict CI key/syntax checks).
- **Catalog Visibility & Self-Updater Controls (`settings.rs`, `views/settings/general_appearance.rs`, `views/{discover,updates,library}.rs`, `altair-pm/src/lib.rs`, `cli.rs`):** Added **Show installed apps on Discover** and **Show installed apps on Browse** switches (enabled by default) in **Settings → General**, added an inline **Skip self-updating** switch & skipped counter directly in **Updates** (enabled by default, synced across GUI, self-updating package ID detection, and CLI `check`/`update --all`), and displayed explicit **Installed → Update** version badges and labels across both **Updates** and **Library**.
- **Bundled & External Catalog Expansion (`assets/catalog/curated.toml`, `dcryptoniun/altair-catalog`):** Expanded bundled curated apps to **152** (+13 WinGet-verified **ArtCraft / storytold** pure-Rust creative and productivity apps: `PhotoCraft`, `LightCraft`, `VectorCraft`, `TextureCraft`, `MaterialCraft`, `FilmCraft`, `EffectCraft`, `CADCraft`, `WordCraft`, `GridCraft`, `DeckCraft`, `PdfCraft`, `Craft Anything`) and opened `dcryptoniun/altair-catalog#1` expanding the remote catalog to **282** live-verified Windows apps with `scripts/enrich_winget.py` nightly `winget show` enrichment.

### Fixed
- **Reliable Windows Package Manager & Tool Resolution (`altair-pm/src/tool_paths.rs`, `deps.rs`, `winget.rs`, `scoop.rs`, `choco.rs`, `powershell.rs`):** Read fresh `HKLM`/`HKCU` Registry `Environment` `PATH` & variables, probe canonical install paths and `WindowsApps` reparse aliases via `symlink_metadata`, and scan both user (`%SCOOP%`) and global (`%SCOOP_GLOBAL%`) Scoop roots uniformly across detection, CLI invocations, and elevated batches (resolves `#19`).
- **TOML vs. JSON Bundle Detection (`altair-core/src/bundle.rs`):** Ensured `.toml` bundle headers starting with `[meta]` are parsed strictly as TOML rather than JSON arrays.

## [0.5.2] - 2026-12-07

### Added
- **Unified Console CLI (`altair.com`) & Windows `PATH` Registration (`altair-pm/src/cli_path.rs`, `packaging/windows/altair-setup.iss`, `build-installer.ps1`, `self_update.rs`):** Shipped a synchronous console-subsystem `altair.com` launcher alongside `altair.exe` (via `altair-cli.exe` packaged as `altair.com`) so `altair check | sync | update | export | ui` works directly in PowerShell 7 / CMD with live output, pipes, and `$LASTEXITCODE` (using `altair ui` / `altair launch` or bare `altair` to open the GUI), registered `{app}` on Windows `PATH` (`HKCU`/`HKLM`) + `App Paths` during Setup (`addtopath`, checked by default, cleanly removed on uninstall), and added an in-app **Add to Windows PATH / Remove from PATH** toggle + status badge (`WM_SETTINGCHANGE` broadcast) inside **Settings → Shortcuts**.
- **Reproducible Toolchain & Release Verification (`rust-toolchain.toml`, `Cargo.lock`, `.github/workflows/{ci,release}.yml`):** Committed workspace `Cargo.lock`, pinned Rust `1.100.1` (with `rustfmt` and `clippy`), enforced `--locked` across CI checks and release builds, and added automated verification of the Setup EXE, Portable ZIP (`altair.exe`, `altair.com`, `altair.portable`), and `SHA256SUMS.txt` layout in `.github/workflows/release.yml`.
- **Clean-Uninstall Safety Guards (`altair-pm/src/cleanup.rs`, `views/library.rs`, `app/`):** Separated `LeftoverConfidence::Exact` vs. `Candidate` directory matches, tracked bounded directory-sizing completeness (`size_incomplete`, prefixing `"at least "` when capped), stripped Windows `\\?\` / `\\?\UNC\` verbatim prefixes before containment checks, skipped symlinks and NTFS junction/reparse points (`FILE_ATTRIBUTE_REPARSE_POINT`), and re-validated candidate paths immediately before deletion.

### Changed
- **Headless CLI Guide Moved to Settings → Shortcuts (`views/settings/logs_shortcuts.rs`, `updates_packages.rs`):** Relocated the interactive **Headless CLI & Automation Guide** card from **Settings → Updates & Guards** into **Settings → Shortcuts**, updated examples to `altair ui` / `altair check` / `altair sync` / `altair update` / `altair export`, and surfaced live Windows `PATH` registration status.
- **Direct TitleBar Self-Update Action (`app/chrome.rs`):** Clicking the TitleBar **Update vX.Y.Z** / **Restart vX.Y.Z** button now directly starts the verified in-app download or installs and restarts Altair (showing live `Updating {tag} ({percent:.0}%)` progress directly in the TitleBar) instead of redirecting to the **Changelog** screen.
- **Modular UI Architecture (`app/`, `views/settings/`, `views/detail/`):** Split `app.rs`, `views/settings.rs`, and `views/detail.rs` into focused submodules (`app/chrome.rs`, `views/settings/{general_appearance,updates_packages,logs_shortcuts}.rs`, `views/detail/tabs.rs`) while maintaining zero synchronous UI-thread disk/process I/O across view modules.

### Fixed
- **Clean Progress Display Without Misleading `0%` (`views/queue.rs`, `state.rs`):** Fixed an inverted progress formatting condition in Activity Queue cards that appended `(0%)` before WinGet reported real progress (`>= 1%`), kept indeterminate sliding bars until actual percentages arrive, hid empty `0%` bars on failed/cancelled rows, and averaged only tasks with real progress in the floating Queue pill—while keeping real percentage progress on Altair's own self-update flows in TitleBar and **Changelog**.

## [0.5.1] - 2026-12-07

### Added
- **TitleBar Top Search Bar Width Setting (`altair-core`, `app.rs`, `views/settings.rs`):** Added `SearchBarWidth` (`Compact (360px)`, `Comfortable (520px)`, `Full Width`) under **Settings → Appearance** so users can keep the centered search box compact or let it fill available TitleBar width dynamically.
- **Collapsed Sidebar Updates Dot (`app.rs`):** Renders a crisp crimson circular indicator dot (`#DC2626`) on the top-right corner of the collapsed **Updates** sidebar icon strictly when pending updates are available (`update_count > 0`).
- **Startup Apps Toggle Switch (`views/startup.rs`):** Replaced the per-row `Enable` / `Disable` button with a cleaner `Switch` toggle in **Startup Apps** (`Ctrl+9`).
- **In-App Headless CLI & Automation Guide (`views/settings.rs`):** Added an interactive **Headless CLI & Automation Guide** card inside **Settings → Updates & Guards** with one-click **Copy** buttons and deterministic CLI exit code documentation (`0`–`4`).
- **Typed `ProviderError`, Concise UI Error Summaries & CLI Exit Parity (`altair-pm/src/provider.rs`, `process.rs`, `cli.rs`, `app.rs`):** Added `ProviderError` (`Unavailable`, `Unsupported`, `InvalidInput`, `NotFound`, `Cancelled`, `PartialFailure`, `CommandFailed`) and `concise_error()` producing crisp 1-line UI banners/toasts while preserving verbose diagnostics in Queue Terminal and Audit Logs.

### Changed
- **Documentation Sync Across Repositories (`README.md`, `SECURITY.md`, `CONTRIBUTING.md`, `dcryptoniun/altair-catalog`, `dcryptoniun/altair-website`):** Added full Headless CLI & Automation documentation, CLI exit codes, updated `SECURITY.md` fail-closed verification & injection guarantees, documented Scoop/Chocolatey update-discovery limitations accurately, and synchronized docs on `altair-catalog` and `altair-website`.

### Fixed
- **Automatic Admin Elevation Consistency (`app.rs`, `main.rs`):** Fixed `UpdateMode::SilentAuto` in-app policy runs, `--background-check` Windows Task Scheduler passes, and single-app installs (`Browse` / `App Detail`) so `auto_elevate_admin_packages = true` automatically batches Machine-scope MSIs, Chocolatey, and `likely_requires_admin()` packages via UAC instead of skipping All-Users MSIs.
- **Windows Notification Click Activation & Window Raising (`notifications.rs`, `single_instance.rs`, `tray.rs`, `main.rs`):** Wired both live WinRT `ToastNotification::Activated` handlers and per-profile HKCU URL protocols (`altair://open` / `altair://updates` / `altair://queue`, isolated as `altair-dev://` in Debug), plus `AttachThreadInput` + `BringWindowToTop` in `restore_main_window`, so clicking any notification reliably opens and foregrounds Altair—even after `--background-check` exits.
- **Scoop Provider Safety & Accurate Status (`altair-pm/src/scoop.rs`, `choco.rs`, `winget.rs`, `process.rs`):** Replaced Scoop `cmd /C` shell execution with direct PowerShell `scoop.ps1` invocation when available, enforced strict package/bucket identifier & `-`/`/` flag-injection validation across all providers, stopped ignoring `bucket add` errors, returned explicit `ProviderError::Unsupported` from Scoop/Choco `list_updates()`, attached Windows Job Objects (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) with `CREATE_NO_WINDOW`, and bounded lossy stdout/stderr ring buffers.
- **PowerShell Provisioning Export Reliability (`altair-pm/src/export.rs`):** Tracked `$LASTEXITCODE` on every package command in exported `.ps1` scripts, exited non-zero when any install fails, and sanitized title strings against CR/LF comment injection.

### Security
- **Fail-Closed Catalog Sync & Recoverable Windows Swap (`altair-catalog/src/sync.rs`):** Enforced HTTPS-only URLs, bounded streaming downloads/zstd decompression, mandatory 64-char SHA-256 digests, single-flight sync locking, read-only SQLite `PRAGMA integrity_check` + schema validation, stale WAL/SHM sidecar cleanup, and checked `CatalogDb::reopen` with automatic `.bak` rollback on swap or reopen failure.
- **Fail-Closed Self-Updater (`altair-pm/src/self_update.rs`):** Required valid `SHA256SUMS.txt` checksums before downloading/installing, restricted release/checksum URLs to trusted GitHub release hosts, switched version comparison to `semver` for accurate prerelease ordering, enforced byte-count matching + `.part` cleanup on errors, and added Zip Slip `enclosed_name()` + size-cap validation during portable extraction.

## [0.5.0] - 2026-12-07

### Added
- **External `dcryptoniun/altair-catalog` Repository & Nightly SHA-256 Catalog Sync (`altair-catalog/src/sync.rs`, `app.rs`, `views/settings.rs`):** Pointed `DEFAULT_CATALOG_MANIFEST_URL` to `dcryptoniun/altair-catalog` nightly releases (`catalog.sqlite.zst` + `manifest.json`), added Windows-safe locked SQLite swap handling (`sync_catalog_into_db`), and added `auto_sync_remote_catalog` startup sync (enabled by default).
- **PowerShell 7 (`pwsh.exe`) Preference & Dependency Support (`altair-pm/src/powershell.rs`, `elevated.rs`, `deps.rs`, `winget.rs`, `self_update.rs`):** Added `resolve_powershell_exe(prefer_pwsh7)` preferring installed PowerShell 7.x (`pwsh.exe`) with seamless built-in Windows PowerShell 5.1 fallback across elevated UAC batches, install hooks, dependency setup, and self-updater helpers, plus **PowerShell 7** probing & one-click install/update in Settings.
- **Configurable Auto-Elevation Policy for Admin Packages (`altair-core`, `app.rs`, `views/settings.rs`):** Added `auto_elevate_admin_packages` (ON by default, toggleable in **Settings → Updates & Guards**) and generalized `likely_requires_admin()` so single and batch Machine-scope/Chocolatey operations batch under a single upfront UAC prompt when enabled, or run standard-user with manual **Retry as Admin** when turned off.
- **System Tray Dynamic Color Status Indicator Dots & Quick Update All (`tray.rs`, `app.rs`, `views/settings.rs`):** Composited UniGetUI-inspired colored badge circles directly onto the Win32 System Tray `HICON` (`Updates Available` sky blue, `Updating` indigo, `Paused` amber, `Error` red, toggleable via `show_tray_status_badges`) alongside live tooltips and a tray right-click **Update All (N)** menu action.
- **Library Ignore Controls (`views/library.rs`, `app.rs`):** Added per-row **Ignore** / **Unignore** buttons and a bulk **Ignore Selected** action in Library multi-select.
- **Windows Startup Apps Manager (`altair-pm/src/windows_startup.rs`, `views/startup.rs`, `Ctrl+9`):** Inspects `HKCU/HKLM Run` and Startup folders alongside `StartupApproved` flags with filter chips and safe non-destructive Enable / Disable toggles.
- **WinGet JSON & PowerShell Bootstrap Export + Headless CLI (`altair-pm/src/export.rs`, `cli.rs`, `main.rs`, `views/library.rs`):** Export installed software as native `winget import` JSON manifests or `.ps1` provisioning scripts, and run `altair.exe sync | check | update | export` headlessly from PowerShell/cmd.
- **Installer Technology & CLI Command Preview (`altair-core`, `views/detail.rs`, `views/updates.rs`):** Displays `MSI` / `MSIX` / `Inno Setup` / `NSIS` / `Portable` / `EXE` and `Admin UAC` vs `No Admin Required` badges plus a live **CLI Command Preview** with one-click **Copy CLI** in App Detail.

### Changed
- **Documentation & Governance Alignment (`AGENTS.md`, `CONTRIBUTING.md`, `README.md`, `Docs/roadmap.md`):** Updated stack documentation (`gpui-kit 0.12.x`), contributor/maintainer/admin rules, external catalog submission workflow, and mandatory multi-doc sync checks.

## [0.4.1] - 2026-12-07

### Added
- **Ignored Updates & Skipped Versions Manager (`updates.rs`, `library.rs`, `detail.rs`, `settings.rs`, `app.rs`):** Added full visibility and one-click restore controls for ignored packages and skipped versions across **Updates** (`Ignored / Skipped` toggle panel + empty-state shortcut), **Settings → Updates & Guards** (`Ignored Updates & Skipped Versions` list including uninstalled package IDs and `Restore All`), **Library** (`Ignored` filter chip, `Ignored` badge, and `Unignore` button), and **App Detail** (`Pin`/`Unpin`, `Ignore Updates`/`Unignore Updates`, and `Clear Skip` controls with header badges), plus status banner feedback and audit log tracking.
- **Auto-Dismissing Top Status Banner with Visual Countdown & Timer Setting (`altair-core`, `state.rs`, `app.rs`, `views/settings.rs`):** Added a timed, hover-pausable top status banner with a live bottom countdown progress strip and a **Top Banner Timer** setting (`4s`, `6s`, `8s`, `12s`, or `Manual Only`), while keeping failure banners with an actionable **Retry Failed as Admin** button pinned until dismissed or retried.
- **Debug vs. Release Build Visual & Profile Isolation (`altair-core`, `altair-pm`, `altair-app`, `assets/icons/altair-dev.*`):** Separated Debug builds from installed Release builds with distinct `altair-dev.ico` / `altair-dev.png` amber `DEV` badge icons, TitleBar/Sidebar/Tray `DEV` indicators, isolated `%LocalAppData%\com.dc.AltairDev` (`./data-dev` in portable mode) paths, and scoped Windows AUMID (`com.dc.Altair.Dev`), startup (`AltairAppStoreDev`), and scheduler task names.
- **Persistent Audit Logs Page & Sidebar Entry (`altair-core/src/audit.rs`, `views/logs.rs`, `app.rs`):** Added a dedicated **Logs** page (`Screen::Logs`, `Ctrl+8`) backed by `<data_dir>/logs/audit.jsonl` recording app lifecycle events, settings updates, package installs/updates/uninstalls, pins/ignores/skips, failures, and dependency checks with category filters, live search, and `.txt`/`.jsonl` export.
- **Activity Queue Auto-Removal Interval (`altair-core`, `state.rs`, `views/settings.rs`):** Added independent `queue_auto_clear_minutes` (`Off`, `5m`, `15m`, `30m`, `1h`, `24h`) and `queue_auto_clear_scope` (`Completed Only` vs `All Finished`) settings to periodically prune finished Activity Queue items without touching persistent Audit Logs.
- **System Package Manager Dependency Checker & Installer/Updater (`altair-pm/src/deps.rs`, `views/settings.rs`, `app.rs`):** Concurrently detects installed status, versions, and executable paths for **WinGet**, **Scoop**, **Chocolatey**, and **Git**, offering one-click **Install** / **Update** / **Check Dependencies** controls in Settings plus a global alert banner if WinGet is missing.
- **Hover Tooltips Everywhere (`components.rs`, `app.rs`, `views/*.rs`):** Added descriptive hover tooltips across TitleBar actions, Sidebar controls, App Cards, category/filter chips, Library/Updates/Queue/Detail controls, and Settings tabs.

### Changed
- **Tabbed Settings & Sticky Page Headers (`views/settings.rs`, `components.rs`, `app.rs`, `views/*.rs`):** Reorganized Settings into 6 focused tabs (**General & Tray**, **Appearance**, **Updates & Guards**, **Packages & Dependencies**, **Logs & Queue**, **Shortcuts**) and refactored page layouts with a shared `sticky_page(...)` wrapper so top headers, category chips, filter bars, and bulk toolbars stay pinned while scrolling.

### Fixed
- **Single-Instance Launch Guard & Existing Window Activation (`single_instance.rs`, `main.rs`, `tray.rs`, `startup.rs`, `self_update.rs`):** Enforced one GUI instance per build profile (keeping Debug `[DEV]` and Release builds independent) using a named Win32 mutex; secondary launches signal the running tray HWND (`ChangeWindowMessageFilterEx` UIPI-safe) to restore and foreground the existing window instead of opening duplicate windows or tray icons, while intentional `--relaunch` flows (`Run as Admin`, self-update) hand off cleanly and `--background-check` skips duplicate work if the GUI is active.

## [0.4.0] - 2026-12-03

### Added
- **Customizable Accent Colors, UI Scale & OS Motion Sync (`altair-core`, `theme_loader.rs`, Settings):** Wired custom accent color selection (`custom_accent_hex`) with curated swatches, live `#RRGGBB` Hex entry, and automatic contrast foreground computation; wired `font_scale` (`90%`–`115%`) UI scaling; and synced Windows *"Show animations"* (`SPI_GETCLIENTAREAANIMATION`) alongside `reduced_motion`.
- **Persistent Window Placement & Strict Tray-Only Boot Mode (`main.rs`, `tray.rs`, `app.rs`):** Saved and restored window mode (`Windowed`, `Maximized`, `Fullscreen`) and monitor-clamped `(x, y, width, height)` geometry across launches and tray hides; enforced silent background-only startup (`--minimized` / `start_minimized_to_tray`) so the window opens strictly on explicit System Tray or notification actions.
- **Jitter-Free In-App Toast Overlay & Notification Placement (`toasts.rs`, Settings):** Replaced `gpui-component`'s dual-spring `96px` toast animation with a GPU-smooth custom in-app toast overlay featuring configurable 6-corner **Notification Placement**, customizable toast duration, hover-to-pause, click-to-dismiss, auto-clearance above the floating queue pill, and an interactive **Preview Toast** button.
- **Universal App Detail & Post-Operation Controls (`views/{library,updates,queue,detail}.rs`, `state.rs`):** Enabled clicking rows or **Details** on every installed or queued application (curated or non-curated Registry/WinGet/Scoop/Chocolatey); added **Launch** and **Details** buttons directly on completed **Queue** entries (`Install`/`Update`/`Adopt`), added **Launch** on **App Detail**, added individual entry removal (`×`) and per-card **Clear Log** / Terminal Drawer **Clear Logs** actions, and rendered cached/monogram app icons across **Library**, **Updates**, and **Queue**.
- **Single-UAC Pack Batching, Windows Task Scheduler & Expanded Catalog (`altair-pm/src/scheduler.rs`, `altair-catalog`, `assets/catalog/`):** Added upfront single-UAC batch detection for Starter Packs, Custom Packs, Bundle Restores, and Bulk Actions; opt-in headless `--background-check` Windows Task Scheduler (`schtasks`) update checks; remote `catalog.sqlite.zst` sync UI in Settings; and expanded `curated.toml` & `starter_packs.toml` to 139 curated Windows apps and 7 Starter Packs.
- **Quick Screen Shortcuts (`app.rs`):** Added `Ctrl+1`–`Ctrl+7` shortcuts to jump directly between Discover, Browse, Starter Packs, Library, Updates, Queue, and Settings alongside `Esc` back-navigation from App Detail.

### Changed
- **Runtime, SQLite & UI Performance (`db.rs`, `components.rs`, `app.rs`, `views/library.rs`):** Stabilized screen-entrance animation keys across background progress updates, enabled SQLite `temp_store = MEMORY` and 64 MB `mmap_size`, eliminated per-frame `is_file()` disk stat and repeated per-row elevation checks during renders, batched `ProgressEvent` and `ElevatedBatchEvent` UI notifications once per tick, and parallelized catalog icon prefetch downloads.

## [0.3.1] - 2026-12-03

### Added
- **Auto-Detected Install Scope (`All Users` / `Per-User`) & Smart Scope Routing:** Detected per-app installation scope (`HKLM` vs `HKCU` + MSI uninstall string detection) during Windows Registry ARP scanning, surfaced **All Users**, **Per-User**, and **Needs Admin** badges in **Library** and **Updates**, automatically passed `--scope machine` (+ `--custom ALLUSERS=1` for All-Users MSIs) so updates match how apps were installed, skipped non-elevated background auto-updates for All-Users MSIs to prevent predictable `1603` loops, and routed manual All-Users MSI updates through a single UAC prompt upfront.
- **2-Step Clean Upgrade (Preserves Settings) & One-Shot Elevated Retry (`altair-pm/src/elevated.rs`, Queue, Updates, Library, Detail, Failure Banner):** Added **Retry as Admin** on failed Queue cards, **Retry Failed as Admin** on the Queue header and failure banners (executing all failed tasks sequentially under one single UAC prompt with live log streaming while keeping the GUI standard-user), true 2-step **Clean Upgrade (Preserves Settings)** (`winget uninstall` followed by `winget install --scope <detected>`) with an explicit notice that app settings & `%AppData%` profiles are preserved (leftover cleanup is skipped), automatic `--scope machine --custom ALLUSERS=1` fallback when MSI `1603` reports per-machine installation, and **Retry Admin** shortcuts on failed apps in **Updates**, **Library**, and **App Detail**.

### Fixed
- **Queue Completion Deadlock at 100% & Semaphore Starvation:** Dropped the original `prog_tx` channel sender before awaiting the progress-forwarding task in `enqueue_package_op_with_options`, fixing the deadlock that froze installs, updates (including failed auto-updates holding parallel semaphore permits and blocking subsequent queued apps), and uninstalls in active/processing state.
- **Silent Auto-Update Re-Queue Loop & Actionable WinGet / MSI Error Surfacing:** Stopped post-operation inventory refreshes from immediately re-triggering auto-updates outside startup/scheduled ticks, skipped packages whose latest update already failed during the session, preserved `previous_version` for auto-update rollback, parsed WinGet `Installer log is available at: ...` files for real MSI `1603` causes (such as `ALLUSERS=1`), and surfaced `0x80072ee2` network timeout and technology-mismatch hints directly in Queue cards.
- **Foreground vs. Background Notifications (`app.rs`, `tray.rs`):** Showed only in-app toast notifications when the Altair window is visible and focused in the foreground, reserving Windows Action Center / tray notifications for background, minimized, or hidden-to-tray states.
- **Uninstall Status Classification & Queue Labels:** Checked `"uninstalling"` before `"installing"` in `WingetProvider::classify_winget_status` and rendered task-kind-aware status badges across Queue rows (`Uninstalling`, `Updating`, `Installing`), eliminating misleading `"Installing"`/`"Downloading"` labels during uninstalls.
- **Post-Uninstall Leftover Prompt Visibility & Performance:** Moved leftover directory scans and deletions onto background blocking tasks, looked up installed/curated publisher names instead of passing `""`, surfaced any per-folder deletion errors, and rendered a global **Clean Uninstall Leftovers** prompt banner across all screens (not just Library).
- **Windows Shortcut Focus & Standard-User Setup Launch:** Stopped launching Altair elevated by default from the Setup finish page (`altair-setup.iss` now uses `runasoriginaluser` without `Verb: runas`, and the Inno Setup self-updater only elevates when writing to restricted directories), preventing Windows UIPI from blocking third-party screenshot/global hotkeys while Altair is focused; also guarded `on_key_down` / `KeyboardShortcuts::matches_unreserved` against `Win` (`platform`) and `Fn` modifiers.
- **Queue Retry Deduplication (`state.rs`):** Automatically pruned superseded `Failed` or `Cancelled` queue entries (and cleared stale failure banners once no failed tasks remain) whenever an operation is retried via **Retry**, **Retry as Admin**, **Clean Upgrade**, **Update**, **Install**, **Uninstall**, or **Retry Failed as Admin**, preventing stale failed cards and duplicate retry buttons.
- **Child Process Cancellation & Registry Merge Metadata:** Added `kill_on_drop(true)` across `WingetProvider`, `ScoopProvider`, and `ChocoProvider`, drained Scoop/Choco `stderr` streams cleanly, preserved Registry ARP `install_location`, `uninstall_command`, `estimated_size_kb`, `install_date`, and `publisher` when merging WinGet inventory, retained `previous_version` for App Detail updates to enable Queue rollback, and prevented duplicate active queue submissions.

### Changed
- Added a Windows UIPI guidance notice in Settings when Altair is explicitly running with Administrator privileges.

## [0.3.0] - 2026-12-02

### Added
- **In-App Self-Updater & Changelog Screen:** Added `altair-pm/src/self_update.rs` (`check_for_altair_update`, SHA-256 verification against `SHA256SUMS.txt`, and Setup Installer / Portable EXE swap & relaunch), **Altair Self-Update** policy selector (`Auto-Download & Prompt`, `Notify Only`, `Manual`) in Settings, TitleBar + banner **Install & Restart** prompt when an update is ready, and a dedicated **Changelog** view (`Screen::Changelog`) displaying bundled + live release history.
- **Custom User App Packs & GitHub Gist Restore:** Built an interactive Custom Pack Builder under **Starter Packs** to create, edit, delete, save/download shareable `.toml` pack files (native Windows Save As / Open File pickers), restore bundles from GitHub Gist or raw URLs, and import any `.toml` pack to install all missing apps in one click.
- **Cached Real App Icons & On-Demand Screenshots:** Automatically fetches and caches validated PNG icons (`cache/icons/`) and lazily fetches app screenshots on App Detail (`cache/screenshots/` from GitHub README / OpenGraph `og:image` with a manual Refresh button), with individual default-ON toggles in Settings, deterministic squircle fallbacks, and a clickable `Left`/`Right`/`Esc` lightbox modal.
- **Separate Support & Sponsor Pages + Sidebar GitHub Link:** Split **Support** (direct GitHub **Report a Bug**, **Request a Feature**, **Suggest an App**, and **Browse Issues** buttons backed by `.github/ISSUE_TEMPLATE/feature_request.yml` and `bug_report.yml`) from **Sponsor** (GitHub Sponsors `@dcryptoniun`, Buy Me a Coffee `mayankmeena`, and `gerstudio.com`), and added a direct GitHub repository icon button next to the version label in the Sidebar footer.
- **App Detail Version Picker & Install Options:** Added `winget show --versions` version selection alongside custom `--location` directory and `--override` installer flags directly on App Detail.
- **Library App Launcher & Inline Update Notes:** Added a **Launch** button on Library rows (resolving installed `.exe` or Start Menu `.lnk` shortcuts) and an expandable **Release Notes** panel inside Updates rows.
- **Queue Pause/Resume, Download Speed & Rollback:** Added **Pause/Resume Queue**, live `MB/s` download throughput tracking, configurable parallel queue concurrency (`1..=5`), and one-click **Rollback** to the previous version on completed updates.
- **Settings Integrations:** Wired live Windows Personalization accent color sync (`HKCU\Software\Microsoft\Windows\DWM\AccentColor`), custom `.toml` theme import, HTTP proxy URL configuration, cache size limit selector & **Clear Cache**, opt-in **Pre/Post-Install PowerShell Hooks**, and Administrator privilege badge with one-click **Relaunch as Admin**.

### Changed
- Updated Starter Packs, Discover Spotlight, and Command Palette app chips to display cached real app icons alongside deterministic fallbacks.
- Refreshed README screenshots showcase & Sponsor links and wired release-triggered rebuilds for `altair.gerstudio.com`.

### Fixed
- **Windows Boot / Sign-In Auto-Start:** Enabled `launch_at_login` by default, updated setup installer defaults, reset `Explorer\StartupApproved\Run` enabled flags when registering startup, and pinned startup working directory to the executable folder so Windows sign-in launches reliably.
- **Setup Finish-Page Launch:** Configured Inno Setup `[Run]` with `Verb: runas` (`shellexec`) and `--open-window` so launching Altair directly after installation starts elevated and opens visibly in its main window instead of minimized.
- **Local Screenshot Rendering:** Passed `PathBuf` image sources directly to GPUI in App Detail thumbnails and the Lightbox overlay so locally cached screenshots render reliably.

### Removed
- Removed unused `bandwidth_limit_kbps` field from `AltairSettings` (not supported by WinGet/Scoop CLIs).

## [0.2.0] - 2026-12-01

### Added
- Initial pure-Rust 4-crate Cargo workspace (`altair-core`, `altair-catalog`, `altair-pm`, `altair-app`).
- Native GPU-accelerated UI built on GPUI + `gpui-kit` with custom titlebar, collapsible sidebar, `Ctrl+K` command palette, and floating queue pill.
- SQLite + FTS5 local catalog engine seeded with curated Windows apps across 12 categories and 4 one-click Starter Packs.
- Direct WinGet `source2.msix` ZIP/SQLite index extractor and importer.
- Package management integration for WinGet CLI, Scoop, Chocolatey (`ChocoProvider`), GitHub Releases notes, and fast Windows Registry ARP inventory detection with catalog adoption.
- PC Snapshot `.toml` bundle export and import, plus safe Clean Uninstall leftover folder preview.
- Six built-in `.toml` theme presets (*Altair Midnight OLED*, *Fluent Mica Dark/Light*, *Catppuccin Mocha*, *Tokyo Night*, *Nord*) with Mica/Acrylic/Solid backdrop switching.
- Embedded official Altair application icon (`.png` in UI and multi-size `.ico` in Windows executable resources).
- Configurable global keyboard shortcuts (`Ctrl+B` sidebar toggle, `Ctrl+R` / `F5` manual refresh, `Ctrl+K` command palette, `Ctrl+F` search focus) with live key rebinding in Settings.
- TitleBar Sponsor shortcut button, per-source install actions on App Detail, queue task Cancel/Retry controls, automatic post-operation inventory refresh, and spinner loading banners across views.
- Automated PR governance checks, maintainer-only version guard, `CHANGELOG.md` validator, and version-triggered GitHub Release workflow.
- Subtle `EffectTransition` screen entrance, floating queue pill, and command palette fade animations respecting the Reduced Motion setting.
- Discover view live summary strip showing curated/installed counts, clickable pending update badge, and quick refresh button.
- Press-Enter in the Command Palette opens the top matching app directly, alongside clear active status pills, spinners, and determinate/indeterminate progress bars across Detail, Library, Updates, Queue, and App Cards.
- Live Windows Smart Guards runtime detector (`altair-pm/src/guards.rs`) checking gaming/fullscreen mode, metered/hotspot networks, battery saver / low battery (<30%), and configurable Quiet Hours (`HH:MM`–`HH:MM` overnight-aware).
- Native Win32 ToolHelp running-process detection highlighting active applications with a `Running` badge in Updates and Library.
- In-app Auto-Update Scheduler honoring `Manual` / `Notify` / `SilentAuto` policy, `UpdateSchedule` cadence (`On Startup`, `Every 4h/6h/12h/24h`), Smart Guard pauses, self-updater auto-ignore, and skipping running apps during silent background updates.
- Settings controls for update check cadence, Quiet Hours window presets, and live Smart Guard system diagnostics.
- Windows System Tray integration (`tray.rs`) with minimize-to-tray on close, Start in Window vs. Start Minimized to Tray (`--minimized`) startup modes, and Tray context menu (`Open`, `Check for Updates`, `Quit`).
- Windows sign-in auto-start registration (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) via `altair-pm/src/startup.rs` and Settings toggles.
- Native Windows desktop notifications alongside in-app toast alerts for background update checks and queued package completions/failures, plus a Settings **Test Notification** action.
- Bulk **Update Selected** and **Uninstall Selected** actions in the Library view.
- Windows Setup Installer packaging (`packaging/windows/altair-setup.iss` & `packaging/windows/build-installer.ps1`) integrated into `.github/workflows/release.yml` to publish `altair-vX.Y.Z-windows-x64-setup.exe` alongside the Portable ZIP, Standalone EXE, and `SHA256SUMS.txt`.
- Live WinGet repository search (`winget search`) with automatic debounce in the global Search bar and `Ctrl+K` Command Palette, allowing instant discovery and installation of any non-curated WinGet package (such as `JRSoftware.InnoSetup`).
- Spaceless substring & WinGet-ID matching in SQLite catalog search plus full `source2.msix` indexing (removed the 4,000-package cap).
- Native Windows Action Center / Notification History integration via WinRT `ToastNotificationManager` with `com.dc.Altair` AppUserModelID registration and app icon attribution.
- Buy Me a Coffee (`mayankmeena`) funding option on the Sponsor screen and `.github/FUNDING.yml`.

### Changed
- Command Palette trigger button in the TitleBar now displays descriptive text (`Commands (<shortcut>)`) with terminal icon instead of the shortcut key alone.
- WinGet streaming output parser now emits explicit phase labels (`Downloading...`, `Installing...`, `Uninstalling...`) and `MB / MB` ratio progress.
- Unified **Sponsor** naming across TitleBar, Sidebar, and Sponsor screen; positioned the **Sponsor** button beside the app title and centered the TitleBar Search bar.
- Release workflow (`.github/workflows/release.yml`) now upgrades to the latest Inno Setup 6 via Chocolatey before building the Setup Installer.
- Removed the minimize-to-tray background notice notification when closing the window to the system tray.

### Fixed
- TitleBar Search box and action buttons now block window-drag hit testing (`.occlude()`) so clicks register reliably on Windows.
- Sidebar pending updates counter now renders as an inline rounded pill badge with high-contrast white numerals on crimson background across all themes (`danger_foreground` set explicitly in `theme_loader.rs`).
- Package task matching across installed/catalog rows now matches `slug`, `winget`, `scoop`, and `choco` IDs uniformly, surfacing completion/failure notifications, status banners, and automatic inventory refreshes.
- Embedded executable `FileDescription` in `build.rs` updated to `Altair App Store` for clean Task Manager and Windows notification headers.

[Unreleased]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.5.7...HEAD
[0.5.7]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.5.6...v0.5.7
[0.5.6]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.5.5...v0.5.6
[0.5.5]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.5.4...v0.5.5
[0.5.4]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.5.3...v0.5.4
[0.5.3]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.5.2...v0.5.3
[0.5.2]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/dcryptoniun/AltairAppStore/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/dcryptoniun/AltairAppStore/releases/tag/v0.2.0
