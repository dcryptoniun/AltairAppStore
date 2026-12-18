<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store Icon" width="112" height="112" />
  <h1>Altair App Store</h1>
  <p><strong>A fast, GPU-accelerated, 100% open-source Windows App Store built in pure Rust with GPUI.</strong></p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Download Latest Release" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Official Website" /></a>
  </p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dcryptoniun/AltairAppStore/ci.yml?branch=main&label=CI" alt="CI Status" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases"><img src="https://img.shields.io/github/downloads/dcryptoniun/AltairAppStore/total?label=downloads&color=6366f1" alt="Total Downloads" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/stargazers"><img src="https://img.shields.io/github/stars/dcryptoniun/AltairAppStore?label=stars&color=f59e0b" alt="GitHub Stars" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 / 11" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange" alt="Built with Rust + GPUI" />
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue" alt="MIT / Apache-2.0 License" /></a>
  </p>
</div>

---

Altair replaces slow storefronts and raw package-manager tables with a curated, native Windows software center. Built with **Rust + GPUI (`gpui-kit`)** and zero Electron or WebView2 overhead, Altair unifies curated app discovery with **WinGet (`source2.msix` + CLI)**, **Microsoft Store (`msstore`)**, **Scoop**, **Chocolatey**, **GitHub Releases**, and developer-tool providers (**npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery**, **Bun**, plus opt-in **pip** & **vcpkg**).

> **Early Stage Notice:** Altair App Store is in active development. If you run into a bug or have an idea, please open an [issue on GitHub](https://github.com/dcryptoniun/AltairAppStore/issues)—every report helps improve Altair.

> [!NOTE]
> **Windows SmartScreen & Antivirus False Positives:** Altair release binaries are currently **unsigned** (open-source code signing is pending). Because freshly compiled Rust + Inno Setup executables lack an Authenticode signature, **Microsoft Defender SmartScreen** ("Windows protected your PC") or a few minor AV engines can occasionally raise generic ML heuristic false positives. Every GitHub Release includes **ClamAV** & **VirusTotal v3** scan results, **GitHub SLSA Build Provenance Attestations** (`gh attestation verify`), and **`SHA256SUMS.txt`** digests so you can verify authenticity before running, or build directly from source below.

## Screenshots

<p align="center">
  <img src="screenshots/home.png" alt="Altair Discover Home Storefront" width="900" />
</p>

| Browse & Live WinGet Search | Starter Packs |
| :---: | :---: |
| <img src="screenshots/browse.png" alt="Altair Browse and Search" width="440" /> | <img src="screenshots/starter-packs.png" alt="Altair Starter Packs" width="440" /> |

| Installed Library | Updates & Smart Guards |
| :---: | :---: |
| <img src="screenshots/library.png" alt="Altair Installed Library" width="440" /> | <img src="screenshots/updates.png" alt="Altair Updates Center" width="440" /> |

| Windows Startup Apps | Settings & Customization |
| :---: | :---: |
| <img src="screenshots/startup-apps.png" alt="Altair Windows Startup Apps Manager" width="440" /> | <img src="screenshots/settings.png" alt="Altair Settings & Customization" width="440" /> |

---

## Features

### Storefront, Search & Catalog
- **Curated + Live Community Feed (`dcryptoniun/altair-catalog`):** Bundled storefront entries plus nightly SHA-256 verified remote `catalog.sqlite.zst` sync with SQLite `PRAGMA integrity_check`, atomic rollback, stale sidecar pruning, externalized localized categories/Discover collections/Starter Packs (`categories.toml`, `discover_collections.toml`, `starter_packs.toml` with 3-tier locale fallback), separate non-editable toggleable Official Altair Catalog vs. optional Custom Catalog feed URL, dynamic Discover rail rotation on refresh cycles, and automatic backfill of hidden installed slots with unseen curated apps.
- **Instant Hybrid Search, Dynamic Categories & Capability-Aware Provider Browse:** SQLite **FTS5** full-text + spaceless matching across dynamic catalog categories (16 built-in defaults with aliases and localized descriptions) and full `source2.msix` WinGet indexes, live **WinGet**, **Microsoft Store (`msstore`)**, **npm**, **NuGet .NET Tool**, **crates.io Cargo**, **PSGallery**, **Bun**, and **vcpkg** search, exact-ID PyPI install cards for **pipx**, **uv tool**, and **pip**, stackable **Open Source**, **Portable**, **No Admin**, **Verified**, **No Telemetry**, **Self-Updating**, **Install Status**, and **Source** filters, and inline **Reset Filters**.
- **Rich App Detail View & Source-Aware Options:** Cached real icons, live GitHub README & `winget show` overview descriptions, README (`![...]` + `<img>`) / OpenGraph screenshot gallery with keyboard Lightbox (bounded streaming + dimension verification), installer technology (`MSI`, `MSIX`, `Inno`, `NSIS`, `Portable`) and `Admin UAC` badges, published GitHub Release & WinGet SHA-256 verification badges, WinGet version & GitHub tag pickers, live CLI / install mechanism preview, per-app **Source** selector (`WinGet`, `Scoop`, `GitHub`, `Chocolatey`), GitHub **Asset Mode** (`Auto` vs `Prefer Portable`) with exact `{version}`/`{tag}`/glob asset hint matching and live asset preview, and per-package custom overrides (`--location`, `--override`, scope, architecture, hash skip).
- **Multi-Select Batch Actions:** Checkboxes and sticky batch toolbars across **Discover**, **Browse**, **Library**, **Updates**, and **Startup Apps** to bulk install, update, ignore, export, or save selections as custom packs.

### Updates, Library & Reliability
- **Unified Package Management, Dual-Source GitHub Fallback & Global Dev Tools:** Combines Windows Registry ARP scanning (including `QuietUninstallString` support and tracked portable installs under `%LocalAppData%\Programs\AltairPortable`) with **WinGet**, **Microsoft Store** (excluding MSIX system frameworks), **Scoop** (native manifest vs. bucket version diffing), **Chocolatey** (`choco outdated -r`), HTTPS **GitHub Releases** (native-first / GitHub-fallback update tracking with `ETag`/`If-None-Match` TTL caching and recommended read-only Credential Manager PAT raising quotas from `60` to `5,000 req/hr`), and auto-enabled **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery**, and **Bun** (plus advanced opt-in **pip** & classic **vcpkg**) when installed.
- **Library Duplicate App Detection, Sidebar Alert & Safe AppData Preservation:** Automatically detects duplicate installations across providers (`Setup + Portable`), versions (`v0.8.2` vs `v0.9.0`), install scopes (`User` vs `All Users`), and install folders while excluding intentional side-by-side runtimes (VC++, .NET SDKs, Python) and preview channels (`Insiders`, `Canary`, `Beta`). Surfaces an amber count badge on **Library** in the sidebar when duplicates exist, lets you choose which copy to keep, preserves **%APPDATA% & Settings** by default when removing duplicates (or lets you opt into cross-checked Clean Uninstall leftovers), and keeps pinned/GitHub tracking overrides intact.
- **Smart Auto-Updates & Windows Guards:** Defaults to **Notify Me** on fresh installs so you can review, pin, or ignore pending updates first, with opt-in **Silent Auto-Update** (`Automatically update apps as soon as updates are detected`) that checks and updates apps while respecting pinned packages, ignored apps, skipped versions, self-updating apps, Windows **Smart Guards** (Fullscreen/Gaming detection, Metered Network awareness, Battery Saver, Quiet Hours), and Windows NLA **Connectivity State** (`Online`, `Constrained`, `Offline`) with automatic resume on reconnect.
- **Update Safety, Per-Provider Health & Bulk Review Plan:** Surfaces a clickable per-provider scan health strip across WinGet, Scoop, Chocolatey, enabled dev tools, GitHub Releases, and Registry (`Ready`, `ScanFailed`, `Unavailable`, `Offline`, `Disabled`, timestamps, single-provider **Retry**, and stale-safe preservation on partial failure), previews owning vs. updating sources (`WinGet → Update via GitHub`), scopes, UAC expectations, running apps, and `! Host Changed` alerts in **Review Update Plan**, handles `0x8A150114` Clean Upgrade recovery, and offers inline release notes.
- **In-House Admin Elevator (`altair-elevator.exe`):** Dedicated native Rust UAC elevation helper with Altair branding, command allowlists, single-UAC batching across packs/updates, and strict non-elevation preservation for user-scoped Scoop packages.
- **Activity Queue & Sticky Terminal Drawer:** TitleBar live activity chip showing the current app, phase, and percentage; shared dynamic parallel concurrency (`1`–`5` across both standard and admin-elevated batches) with duplicate-process prevention and action confirmations; pinned bottom terminal stream (default-on via Settings, with smart auto-scroll that pauses on scroll-up and resumes at bottom, Compact/Expand height toggle, live `\r`/`\n` streaming logs, per-task filtering, `All` / `Active` / `Failed` filters), non-admin and admin Retry Failed, Task Rollback, and 1-click Markdown diagnostic export.
- **Safety-Classified Clean Uninstall & Shortcut Guard:** Automatically scans `%APPDATA%`, `%LOCALAPPDATA%`, `%LOCALAPPDATA%Low`, and read-only `%ProgramData%` post-uninstall while cross-checking still-installed apps and running processes (`Safe to Remove`, `Caution / Shared`, `Needs Admin`, `In Use — Skipped`) with interactive checkboxes and File Explorer inspection, and suppresses newly created `.lnk`/`.url` shortcuts across Desktop and Start Menu folders.

### Packs, Bundles & System Tools
- **Starter Packs, PC Snapshots & Dedicated Backup Tab + Gist Sync:** One-click provisioning for curated Starter Packs, custom `.toml` pack builder, **UniGetUI (`.ubundle` / `.json`)** & **`winget import` JSON** import/restore, standalone `.toml` (with typed `[dev_tools]` & optional `[preferences]` snapshot), WinGet JSON, and hardened `.ps1` PC snapshot export, plus a dedicated **Settings → Backup** tab (`On Startup` / `Daily` / `Every 3 Days` / `Weekly`, timestamped filenames enabled by default, atomic staged writes with post-commit oldest-first copy limit pruning, **Backup Now**, isolated **Backup Gist Token** Secret Gist upload with unlisted-URL disclosure, and no-PAT **Browser Gist** clipboard/web flow) and a dedicated **Settings → Ignore List** tab.
- **Windows Startup Apps Manager (`Ctrl+5`):** Discover, sort, pin, and inspect startup entries across **Registry** (`HKCU\...\Run`, `HKLM\...\Run`, and 32-bit `WOW6432Node\...\Run`), **Startup Folders** (User & All Users), **Task Scheduler** logon/boot tasks (including hidden tasks), and **Microsoft Store / MSIX** `StartupTask` registrations—complete with missing-target alerts, one-click **Clean Missing Targets** & multi-select batch cleanup, publisher metadata, `Show Hidden & System` toggle, single-UAC `altair-elevator.exe` routing for Machine-scope entries, Explorer target reveal, single/batch enable/disable, and guarded Recycle Bin / registration removal with confirmation modal.
- **Persistent Activity Logs (`Ctrl+L`, inside Support), Local Diagnostics & FAQ:** Filterable, searchable, exportable `audit.jsonl` history (`15`-day default retention) and daily rolling `altair-diag-YYYY-MM-DD.log` diagnostic logs (`14`-day recommended auto-pruning, configurable in **Settings → Logs & Queue**) — strictly 100% local on-device with one-click **Copy Diagnostics** / **Open Logs Folder** for attaching to GitHub issues — plus an interactive **Support FAQ** covering SmartScreen, UAC, Unmanaged GitHub tracking, GitHub PAT setup, Dual-Source precedence, multi-provider/dev-tool search & install, scheduled backups & Gist sync, Official vs. Custom catalogs, and Clean Uninstall safety.
- **Split Package Sources, GitHub Auth & System Dependencies:** Dedicated **Enabled Package Sources & GitHub Auth** controls (desktop + Microsoft Store sources, global dev tools, and optional/recommended Windows Credential Manager GitHub PAT) alongside **System Dependencies & Custom Paths** for **WinGet**, **PowerShell 7 (`pwsh`)** (plus **Windows PowerShell 5.1** fallback visibility), **Scoop**, **Chocolatey**, **Git**, **Node / npm**, **pipx**, **uv**, **.NET CLI**, **Cargo**, **Bun**, **pip**, and **vcpkg** with `Open Folder` shortcuts and custom executable overrides.

### Desktop Shell, Tray, Self-Update & Localization
- **Customizable GPU UI with Smooth Scrolling & Virtualization:** Frameless Windows 10/11 shell with Mica, Acrylic, and Solid backdrops, 6 built-in `.toml` themes plus custom theme imports, curated + custom `#RRGGBB` Hex accent colors, UI font scaling (`90%`–`115%`), 120fps eased mouse-wheel scrolling, virtualized Browse catalog grids and Library app lists, subtle hover and entrance animations respecting Windows Reduced Motion, collapsible sidebar, icon-only TitleBar Refresh & `Ctrl+K` Command Palette triggers, persistent multi-monitor window bounds, and configurable shortcuts + sidebar-ordered screen navigation (`Ctrl+1`–`Ctrl+9`, `Ctrl+0`, `Ctrl+L` documented in **Settings → Shortcuts**).
- **System Tray, Scheduler & Notifications:** Dynamic Tray status dots (`Updates`, `Updating`, `Paused`, `Error`), tray `Update All`, silent `--minimized` startup, optional Windows Task Scheduler `--background-check` pass, independent **Desktop Notifications** and **In-App Notifications** toggles, clickable Windows Action Center toasts (`altair://` deep-links), and isolated `[DEV]` debug profiles.
- **Unified About, Sponsor & Fail-Closed Self-Updater:** Consolidated **About** sidebar screen (with quick **Sponsor** button preserved in the TitleBar and clickable **Catalog & Security** (`altair.gerstudio.com`) and **Help & Feedback** (`Support`) tiles) combining version/channel status, SemVer GitHub Releases checks (`SHA256SUMS.txt` digest verification, Zip Slip protection, Setup / Portable / Scoop update handoff, and queue-safe automatic restart deferral until active tasks finish cleanly), Sponsor links, and default-collapsed **Release Changelog** and **Third-Party Libraries & SDKs** panels.
- **Full-Coverage Fluent Localization & Privacy:** Fluent (`.ftl`) multi-language UI across **8 languages** (`en-US`, `de-DE`, `es-ES`, `fr-FR`, `hi-IN`, `ja-JP`, `pt-BR`, `zh-CN` — `271` keys covering navigation, storefront, Browse filters, Library, Updates, Support & FAQ & Activity Logs, Queue, About, and all 8 Settings tabs) with dropdown picker, automatic OS locale detection, corrupt `settings.toml` backup recovery, and live `%LocalAppData%` override reload—with zero telemetry and zero paywalls.

---

## Headless CLI & Automation

Run `altair` directly from PowerShell or Windows Task Scheduler via its dual-subsystem wrapper (`altair.com` + `altair.exe`) for synchronous terminal output and `$LASTEXITCODE` (registered on `PATH` by the Setup installer, or toggled inside **Settings → Shortcuts**):

```powershell
# Launch or focus the Altair GUI desktop window
altair ui

# Sync remote SHA-256 verified community catalog and Scoop buckets
altair sync

# List pending updates across enabled desktop providers, dev tools, & GitHub links (respecting pins & ignores)
altair check

# Install pending updates headlessly (all actionable or one package ID / dev-tool prefix)
altair update --all
altair update --id Git.Git
altair update --id npm:@typescript/native-preview

# Export installed applications (.toml bundle, winget import JSON, or .ps1 bootstrap)
altair export --format toml --out apps.toml
altair export --format winget-json --out apps.json
altair export --format ps1 --out setup.ps1

# Restore packages from an Altair .toml pack, UniGetUI .ubundle/.json, or winget JSON
altair restore apps.toml
```

**Deterministic CLI Exit Codes:** `0` = success / up to date, `1` = command failed, `2` = invalid arguments or package ID, `3` = provider unavailable or unsupported, `4` = partial batch update failure.

**Window & Scheduler Flags:** `--minimized` (boot silently to System Tray), `--open-window` (force-show UI), `--background-check` (Task Scheduler headless pass), and `--open-uri altair://updates` (protocol deep-link activation).

---

## Architecture

```text
AltairAppStore/
├── crates/
│   ├── altair-core/       # Domain models, settings, .toml themes, Fluent i18n, packs/bundles
│   ├── altair-catalog/    # SQLite + FTS5 engine, source2.msix parser, zstd catalog sync
│   ├── altair-pm/         # PackageProvider trait, WinGet, Scoop, Choco, GitHub, npm/pipx/uv/dotnet, elevation, secrets
│   └── altair-app/        # GPUI + gpui-kit desktop shell, CLI (altair.com/altair-cli), altair-elevator
├── assets/
│   ├── catalog/           # Bundled categories.toml, discover_collections.toml, curated.toml & starter_packs.toml
│   ├── icons/             # Application icon (.png, .ico, .svg)
│   ├── locales/           # Fluent (.ftl) UI translation bundles (8 built-in languages)
│   └── themes/            # Built-in .toml theme presets
├── packaging/
│   ├── windows/           # Inno Setup 7 (7.1.1 x64) installer script & Portable ZIP packager
│   ├── winget/            # Pre-submission WinGet manifests (Mayank.Altair)
│   └── scoop/             # Scoop bucket manifest (altair.json)
└── screenshots/           # README & release screenshots
```

---

## Building from Source (Windows 10 / 11)

### Prerequisites

- **Rust** (`rustup` toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml), Rust 1.100.1)
- **Windows 10 / 11** with Visual Studio Build Tools (C++ workload + Windows SDK)
- **WinGet** (`App Installer`, pre-installed on Windows 11)

### Run & Test

```powershell
# Run workspace tests
cargo test --workspace --locked

# Run Clippy checks
cargo clippy --workspace --all-targets --locked -- -D warnings

# Launch Altair in debug mode
cargo run --locked -p altair-app

# Build optimized release binaries
cargo build --release --locked -p altair-app

# Package Setup Installer EXE (Inno Setup 7.1.1 x64), Portable ZIP & SHA-256 checksums
.\packaging\windows\build-installer.ps1
```

> **Install vs. Portable Mode:** Download the **Windows Setup Installer** (`altair-vX.Y.Z-windows-x64-setup.exe`) for Start Menu shortcuts, optional auto-start, and standard Windows uninstallation, or extract the **Portable ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`), which includes an `altair.portable` marker to store configuration, SQLite catalog, and cache in side-by-side `./data` and `./cache` folders instead of `%LocalAppData%\com.dc.Altair\`.
>
> **Verify Downloads Before Running:** Check the ClamAV/VirusTotal summary on the [release page](https://github.com/dcryptoniun/AltairAppStore/releases/latest), compare `Get-FileHash <file> -Algorithm SHA256` against `SHA256SUMS.txt`, or run `gh attestation verify <file> --repo dcryptoniun/AltairAppStore`.

---

## Star History

<a href="https://www.star-history.com/#dcryptoniun/AltairAppStore&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date&theme=dark" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" width="100%" />
  </picture>
</a>

## Contributing

Contributions are warmly welcome! Whether you want to submit curated Windows apps to [**dcryptoniun/altair-catalog**](https://github.com/dcryptoniun/altair-catalog), translate UI strings in [`assets/locales/`](CONTRIBUTING.md#translating-altair-ui-assetslocales), add themes in `assets/themes/`, or improve Rust package backends, please read [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md) first.

## Sponsor

Altair is 100% free and open source. If you find it useful, consider supporting development via [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) or [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.
