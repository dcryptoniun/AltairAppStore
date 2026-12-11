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

Altair replaces slow storefronts and raw package-manager tables with a curated, native Windows software center. Built on **GPUI + `gpui-kit`** with zero Electron or WebView2 overhead, Altair pairs canonical curated entries with direct **WinGet (`source2.msix` + CLI)**, **Scoop**, and **GitHub Releases** integration.

> **Early Stage Notice:** Altair App Store is currently in early active development. While core browsing, WinGet/Scoop management, and theming already work, you may occasionally run into unexpected bugs or rough edges. If you encounter an issue or have a suggestion, please politely let us know by opening an [issue on GitHub](https://github.com/dcryptoniun/AltairAppStore/issues)—every report helps make Altair better!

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

<p align="center">
  <img src="screenshots/settings.png" alt="Altair Settings & Customization" width="440" />
</p>

## Key Features

- **External Catalog & Nightly Feed (`dcryptoniun/altair-catalog`):** 152 bundled apps (expanding to **282+ verified Windows apps** via nightly `dcryptoniun/altair-catalog` feeds with live `winget show` enrichment) across 12 software categories with trust badges (`FOSS`, `Portable`, `Verified`, `No Telemetry`), SQLite **FTS5** + spaceless search over full `source2.msix` indexes, HTTPS + SHA-256 verified remote `catalog.sqlite.zst` sync with SQLite `PRAGMA integrity_check` & atomic rollback, live `winget search` discovery, cached real app icons, and App Detail screenshots + SHA-256 verification badges.
- **True Native Performance & Batch Workflows:** Pure GPU-rendered Rust (`gpui` + `gpui-kit`) with Windows Mica/Acrylic/Solid backdrop support, multi-select checkboxes and bulk actions across **Discover**, **Browse**, **Library**, **Updates**, and **Startup Apps**, collapsible sidebar with live red **Updates** indicator dot, configurable shortcuts (`Ctrl+1`–`Ctrl+9`, `Esc` back), persistent window placement, `Ctrl+K` Command Palette, and unified synchronous Windows CLI (`altair ui | check | sync | update | export | restore`).
- **Starter Packs, UniGetUI Bundles & Custom Install Rules:** Install 7 curated stacks with single-UAC batch elevation, import/export Altair `.toml` packs, UniGetUI `.ubundle` / `.json` lists, native `winget import` JSON manifests, or hardened standalone PowerShell (`.ps1`) scripts, customize **Default Installation Behavior** (suppress Desktop/Start Menu shortcuts, interactive mode, hash checks), and persist per-app install/update options across updates.
- **Unified Library, Multi-Provider Updates, Startup Apps & Audit Logs:** Fast startup detection via Windows Registry ARP merged with **WinGet**, **Scoop** (native manifest vs. bucket version diffing), and **Chocolatey** (`choco outdated -r`), resilient Windows Registry `PATH` & custom executable path overrides for WinGet, **PowerShell 7 `pwsh`**, Scoop (user + global), Chocolatey, and Git, **Automatically update apps as soon as updates are detected** toggle ON by default (respecting Smart Guards & Windows NLA internet connectivity), non-blocking **`! Host Changed`** warning badges & tooltips when an update changes download domains, **Repair WinGet Sources** & **Sync WinGet Pins**, running-app close/continue prompts, sticky bottom Activity Queue terminal stream with **Copy Diagnostics**, **Settings** switches to show or hide installed apps on Discover & Browse and skip self-updating apps (on by default across GUI & CLI), explicit current vs. pending update versions across **Updates** & **Library**, **Windows Startup Apps Manager** (`Ctrl+9`) with single and batch toggles, `InstallerTech` & `Admin UAC` badges, live **CLI Command Preview + Copy**, automatic **Auto-Elevate Admin Packages** via the native in-house **`altair-elevator.exe`** helper (strictly preserving unprivileged Scoop), per-row & bulk **Ignore**, persistent **Audit Logs** (`Ctrl+8`), Smart Guards, and Clean Uninstall Leftovers preview.
- **Fail-Closed Self-Updater & Changelog:** Automatically checks GitHub Releases (`Auto-Download & Prompt`, `Notify Only`, or `Manual`) with full SemVer prerelease comparison, mandatory `SHA256SUMS.txt` verification, trusted release host allowlists, Zip Slip protection, elevated Inno Setup or recoverable Portable `.exe` swap + `--open-window` relaunch, and a built-in **Changelog** screen.
- **System Tray Status Dots, Background Scheduler & Clickable Notifications:** Renders UniGetUI-style dynamic colored status indicator dots (`Updates`, `Updating`, `Paused`, `Error`) directly on the System Tray icon with tray `Update All (N)` menu actions, isolates Debug (`[DEV]`) icons/settings/protocols cleanly from Release builds, stays strictly silent in the tray on `--minimized`, supports headless `--background-check` scheduled checks, and ensures clicking Windows Action Center toasts (`Activated` + `altair://open` / `altair://updates` protocol) always restores and foregrounds Altair.
- **Tabbed Settings, Localization & Ethical Open Source:** Categorized 6-tab Settings UI including an interactive **Headless CLI & Automation Guide**, Fluent (`fluent-bundle`) localization base with OS locale detection & live external `.ftl` reload, 6 built-in `.toml` themes, curated + custom `#RRGGBB` Hex accent colors with auto-contrast, UI font scaling (`90%`–`115%`), Windows accent & OS animation preference sync, custom `.toml` theme loading, zero telemetry, zero ads, and zero paywalled features.

## Headless CLI & Automation

Run `altair` directly from PowerShell or Windows Task Scheduler via its dual-subsystem wrapper (`altair.com` + `altair.exe`) for synchronous terminal output and `$LASTEXITCODE` (the Windows Setup installer registers Altair in `PATH` by default, or click **Add to Windows PATH** inside **Settings → Shortcuts → Headless CLI & Automation Guide**):

```powershell
# Launch or focus the Altair GUI desktop window
altair ui

# Sync remote SHA-256 verified community catalog and Scoop buckets
altair sync

# List pending updates across WinGet, Scoop, and Chocolatey (respecting pinned & ignored packages)
altair check

# Install pending updates headlessly (all actionable or one package ID)
altair update --all
altair update --id Git.Git

# Export installed applications (.toml bundle, winget import JSON, or .ps1 bootstrap)
altair export --format toml --out apps.toml
altair export --format winget-json --out apps.json
altair export --format ps1 --out setup.ps1
```

**Deterministic CLI Exit Codes:** `0` = success / up to date, `1` = command failed, `2` = invalid arguments or package ID, `3` = provider unavailable or unsupported, `4` = partial batch update failure.

**Window & Scheduler Flags:** `--minimized` (boot silently to System Tray), `--open-window` (force-show UI), `--background-check` (Task Scheduler headless pass), and `--open-uri altair://updates` (protocol deep-link activation).

## Architecture

```text
AltairAppStore/
├── crates/
│   ├── altair-core/       # Domain models, settings, .toml themes, .toml PC bundles
│   ├── altair-catalog/    # SQLite + FTS5 engine, source2.msix parser, zstd catalog sync
│   ├── altair-pm/         # PackageProvider trait, WinGet, Scoop, Registry ARP, GitHub Releases
│   └── altair-app/        # GPUI + gpui-kit desktop application
├── assets/
│   ├── catalog/           # Bundled curated.toml & starter_packs.toml
│   ├── icons/             # Application icon (.png, .ico, .svg)
│   ├── locales/           # Fluent (.ftl) UI translation bundles (en-US, de-DE, es-ES, hi-IN)
│   └── themes/            # Built-in .toml theme presets
└── screenshots/           # README & release screenshots
```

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

# Build optimized release binary
cargo build --release --locked -p altair-app

# Package Setup Installer EXE (Inno Setup 6), Portable ZIP & SHA-256 checksums
.\packaging\windows\build-installer.ps1
```

> **Install vs. Portable Mode:** Download the **Windows Setup Installer** (`altair-vX.Y.Z-windows-x64-setup.exe`) for Start Menu shortcuts, optional auto-start, and standard Windows uninstallation, or extract the **Portable ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`), which includes an `altair.portable` marker to store configuration, SQLite catalog, and cache in side-by-side `./data` and `./cache` folders instead of `%LocalAppData%\com.dc.Altair\`.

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

Altair is 100% free and open source. If you find it useful and want to help cover Windows code signing certificates and infrastructure, consider supporting via [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) or [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.
