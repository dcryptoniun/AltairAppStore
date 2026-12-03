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

- **Curated Storefront First, Full WinGet Live Search Second:** Canonical entries across 12 software categories with trust badges (`FOSS`, `Portable`, `Verified`, `No Telemetry`), SQLite **FTS5** + spaceless search over full `source2.msix` indexes, automatic live `winget search` discovery, cached real app icons, and on-demand App Detail screenshots with a Lightbox viewer.
- **True Native Performance:** Pure GPU-rendered Rust (`gpui` + `gpui-kit`) with Windows Mica/Acrylic/Solid backdrop support, collapsible sidebar, configurable shortcuts, and `Ctrl+K` Command Palette.
- **Starter Packs, Custom User Packs & `.toml` PC Snapshots:** Install curated stacks (*Fresh Windows Essentials*, *Privacy Hardened Setup*, *Developer Workstation*, *Creator & Streamer Studio*), build your own custom app packs, save/share them as `.toml` files, import any pack or GitHub Gist to install all apps in one go, and export full PC snapshots.
- **Unified Library, Updates Center & Smart Queue:** Fast startup detection via Windows Registry ARP merged with `winget` / `scoop` / `choco`, auto-detected **All Users** vs **Per-User** install scope routing, one-click **Launch** button, bulk update/uninstall actions, version pinning, skip/ignore controls, inline release notes, queue Pause/Resume, download speed & Rollback, **Retry as Admin** / **2-step Clean Upgrade (Preserves Settings)**, running-process detection, Windows Smart Guards (Gaming/Fullscreen, Metered Network, Battery Saver, Quiet Hours), and a global **Clean Uninstall Leftovers** prompt.
- **In-App Self-Updater & Changelog:** Automatically checks GitHub Releases for newer Altair builds (`Auto-Download & Prompt`, `Notify Only`, or `Manual`), verifies SHA-256 checksums against `SHA256SUMS.txt`, prompts to install & restart for both Setup Installer and Portable builds, and includes a built-in **Changelog** screen.
- **System Tray, Standard-User Security & Foreground/Background Notifications:** Runs standard-user by default so Windows UIPI never blocks global/screenshot hotkeys while Altair is focused (elevating only via one-shot UAC prompts when needed), supports minimize to tray on close and Windows sign-in auto-start (`StartupApproved`-aware), and shows in-app toasts when active in foreground or Windows Action Center notifications when running in the background.
- **Themeable & Ethical Open Source:** 6 built-in `.toml` themes (*Altair Midnight OLED*, *Fluent Mica Dark/Light*, *Catppuccin Mocha*, *Tokyo Night*, *Nord*), live Windows accent color sync, custom `.toml` theme loading, zero telemetry, zero ads, and zero paywalled features.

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

Contributions are warmly welcome! Whether you want to curate new Windows apps in `assets/catalog/curated.toml`, add themes in `assets/themes/`, or improve package manager backends, please read [CONTRIBUTING.md](CONTRIBUTING.md) first.

## Sponsor

Altair is 100% free and open source. If you find it useful and want to help cover Windows code signing certificates and infrastructure, consider supporting via [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) or [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.
