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

- **External Catalog & Nightly Feed (`dcryptoniun/altair-catalog`):** 139 curated apps across 12 software categories with trust badges (`FOSS`, `Portable`, `Verified`, `No Telemetry`), SQLite **FTS5** + spaceless search over full `source2.msix` indexes, SHA-256 verified remote `catalog.sqlite.zst` sync (startup auto-sync + manual sync), live `winget search` discovery, cached real app icons, and on-demand App Detail screenshots with a Lightbox viewer.
- **True Native Performance & Headless CLI:** Pure GPU-rendered Rust (`gpui` + `gpui-kit`) with Windows Mica/Acrylic/Solid backdrop support, sticky headers, hover tooltips, collapsible sidebar, configurable shortcuts (`Ctrl+1`–`Ctrl+9`, `Esc` back), persistent window placement, `Ctrl+K` Command Palette, and headless CLI subcommands (`altair.exe sync | check | update | export`).
- **Starter Packs, Custom User Packs & Provisioning Exports:** Install 7 curated stacks with single-UAC batch elevation for admin installs, build/share `.toml` packs, restore from GitHub Gist, and export installed software as Altair `.toml` snapshots, native `winget import` `.json` manifests, or standalone PowerShell (`.ps1`) bootstrap scripts.
- **Unified Library, Startup Apps Manager, Updates & Audit Logs:** Fast startup detection via Windows Registry ARP merged with `winget` / `scoop` / `choco`, built-in **Package Manager & Tool Dependency Checker** (WinGet, **PowerShell 7 `pwsh`**, Scoop, Chocolatey, Git), **Windows Startup Apps Manager** (`Ctrl+9`) for `HKCU/HKLM Run` & Startup folders, `InstallerTech` (`MSI`/`MSIX`/`Inno`/`NSIS`/`Portable`) & `Admin UAC` badges, live **CLI Command Preview + Copy**, configurable **Auto-Elevate Admin Packages** toggle (preferring `pwsh 7` with 5.1 fallback), per-row & bulk **Ignore** / **Unignore**, Ignored & Skipped manager, persistent **Audit Logs** (`Ctrl+8`), Activity Queue auto-removal, Smart Guards, and Clean Uninstall Leftovers preview.
- **In-App Self-Updater & Changelog:** Automatically checks GitHub Releases for newer Altair builds (`Auto-Download & Prompt`, `Notify Only`, or `Manual`), verifies SHA-256 checksums against `SHA256SUMS.txt`, prompts to install & restart for both Setup Installer and Portable builds, and includes a built-in **Changelog** screen.
- **System Tray Status Dots, Background Scheduler & Notifications:** Renders UniGetUI-style dynamic colored status indicator dots (`Updates`, `Updating`, `Paused`, `Error`) directly on the System Tray icon with tray `Update All (N)` menu actions, isolates Debug (`[DEV]`) icons/settings cleanly from Release builds, stays strictly silent in the tray on `--minimized`, supports headless `--background-check` scheduled checks, and shows timed countdown status banners plus 6-corner jitter-free in-app toasts or Windows Action Center notifications.
- **Tabbed Settings, Themeable & Ethical Open Source:** Categorized 6-tab Settings UI, 6 built-in `.toml` themes, curated + custom `#RRGGBB` Hex accent colors with auto-contrast, UI font scaling (`90%`–`115%`), Windows accent & OS animation preference sync, custom `.toml` theme loading, zero telemetry, zero ads, and zero paywalled features.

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
│   └── themes/            # Built-in .toml theme presets
└── screenshots/           # README & release screenshots
```

## Building from Source (Windows 10 / 11)

### Prerequisites

- **Rust** (`rustup` stable toolchain, Rust 1.89+)
- **Windows 10 / 11** with Visual Studio Build Tools (C++ workload + Windows SDK)
- **WinGet** (`App Installer`, pre-installed on Windows 11)

### Run & Test

```powershell
# Run workspace tests
cargo test --workspace

# Run Clippy checks
cargo clippy --workspace --all-targets

# Launch Altair in debug mode
cargo run -p altair-app

# Build optimized release binary
cargo build --release -p altair-app

# Package Setup Installer EXE (Inno Setup 6), Portable ZIP, Standalone EXE & SHA-256 checksums
.\packaging\windows\build-installer.ps1
```

> **Install vs. Portable Mode:** Download the **Windows Setup Installer** (`altair-vX.Y.Z-windows-x64-setup.exe`) for Start Menu shortcuts, optional auto-start, and standard Windows uninstallation, or extract the **Portable ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`), which includes an `altair.portable` marker to store configuration, SQLite catalog, and cache in side-by-side `./data` and `./cache` folders instead of `%LocalAppData%\com.dc.Altair\`.

## Contributing

Contributions are warmly welcome! Whether you want to submit curated Windows apps to [**dcryptoniun/altair-catalog**](https://github.com/dcryptoniun/altair-catalog), add themes in `assets/themes/`, or improve Rust package backends, please read [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md) first.

## Sponsor

Altair is 100% free and open source. If you find it useful and want to help cover Windows code signing certificates and infrastructure, consider supporting via [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) or [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.
