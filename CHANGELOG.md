# Changelog

All notable changes to **Altair App Store** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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

[Unreleased]: https://github.com/dcryptoniun/AltairAppStore/HEAD
