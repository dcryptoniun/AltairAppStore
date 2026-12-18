<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store icon" width="112" height="112" />
  <h1>Altair App Store</h1>
  <p><strong>A native Windows app store and package manager, built with Rust and GPUI.</strong></p>
  <p>Discover, install, update, organize, and back up Windows applications and developer tools from one focused desktop app.</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Download the latest release" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Altair website" /></a>
  </p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dcryptoniun/AltairAppStore/ci.yml?branch=main&label=CI" alt="CI status" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases"><img src="https://img.shields.io/github/downloads/dcryptoniun/AltairAppStore/total?label=downloads&color=6366f1" alt="Total downloads" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/stargazers"><img src="https://img.shields.io/github/stars/dcryptoniun/AltairAppStore?label=stars&color=f59e0b" alt="GitHub stars" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 and 11" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange" alt="Built with Rust and GPUI" />
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue" alt="MIT and Apache 2.0 license" /></a>
  </p>
</div>

---

Altair brings Windows software discovery and package management into one native desktop experience. Browse a curated catalog, search package sources, manage applications already installed on your PC, review updates, and keep reusable lists of the software you rely on.

It is built in **Rust with GPUI and `gpui-kit`**. Altair does not use Electron or WebView2 for its desktop interface.

- **One place for your software:** Work with WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases, and supported global developer tools.
- **Control over updates:** Review available updates before installing them, or opt into automatic updates and configure Windows-aware safeguards.
- **Useful beyond installation:** Manage startup apps, detect duplicate installations, create package backups, and inspect activity logs.
- **Local-first and open source:** No product-usage telemetry or paywalls. Package operations run through the relevant package managers and providers on your PC.

> [!IMPORTANT]
> **Feedback welcome:** Altair is actively developed. Package availability, installer behavior, and supported options depend on the package source and tools installed on your Windows system. Review the details and update plan shown by Altair before running package operations, and [open an issue](https://github.com/dcryptoniun/AltairAppStore/issues) if you hit a bug or have an idea.

## Contents

- [Download and install](#download-and-install)
- [Screenshots](#screenshots)
- [What Altair can do](#what-altair-can-do)
- [Supported package sources](#supported-package-sources)
- [Updates and safety](#updates-and-safety)
- [Backups, packs, and restore](#backups-packs-and-restore)
- [Privacy and security](#privacy-and-security)
- [Command-line interface](#command-line-interface)
- [Building from source](#building-from-source)
- [Project structure](#project-structure)
- [Contributing](#contributing)
- [Support the project](#support-the-project)
- [License](#license)

## Download and install

**The recommended way to get Altair is from the latest GitHub Release.** Choose the distribution that fits how you use Windows.

<a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Get%20Altair-Latest%20Windows%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Get Altair from GitHub Releases" /></a>

| Download | Best for | What it does |
| :--- | :--- | :--- |
| **Windows Setup Installer** (`altair-vX.Y.Z-windows-x64-setup.exe`) | Most users | Installs Altair with Start Menu integration, optional startup and `PATH` CLI registration, and standard Windows uninstall support. |
| **Portable ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`) | Portable or isolated use | Runs from an extracted folder and stores its data alongside the application in `./data` and `./cache`. |

### Quick start

1. Download and install the **Setup Installer** or extract the **Portable ZIP** from the [latest release](https://github.com/dcryptoniun/AltairAppStore/releases/latest), then launch Altair.
2. Open **Discover** or **Browse** to find applications or Starter Packs.
3. Review the selected package source and install options before queueing an installation.
4. Open **Updates** to review available updates. Fresh installations default to **Notify Me** (not silent automatic updates), and package-source availability depends on the tools installed and enabled in **Settings → Packages & Hooks**.

### Portable mode

The Portable ZIP includes an `altair.portable` marker. When that marker is present, Altair stores its configuration, SQLite catalog, and cache in folders beside the executable (`./data` and `./cache`) instead of using the normal per-user `%LocalAppData%\com.dc.Altair` location.

> [!NOTE]
> **Windows security notice:** Current release binaries are not Authenticode-signed. Windows SmartScreen or antivirus software may show a warning for a newly built executable. Each release provides SHA-256 checksums, scan summaries, and GitHub build-provenance attestations so you can verify the downloaded artifact before running it.

### Verify your download

Checksums and attestations verify artifact integrity and build provenance; they do not mean the binary is Authenticode-signed. Before running a downloaded release binary, you can:

1. Read the ClamAV and VirusTotal scan information on the [latest release page](https://github.com/dcryptoniun/AltairAppStore/releases/latest).
2. Compare the downloaded file against `SHA256SUMS.txt`:

   ```powershell
   Get-FileHash .\altair-vX.Y.Z-windows-x64-setup.exe -Algorithm SHA256
   ```

3. Verify the GitHub build attestation (requires the GitHub CLI):

   ```powershell
   gh attestation verify .\altair-vX.Y.Z-windows-x64-setup.exe --repo dcryptoniun/AltairAppStore
   ```

## Screenshots

<p align="center">
  <img src="screenshots/home.png" alt="Altair Discover home screen showing curated Windows apps and rails" width="900" />
</p>

| Browse and search | Starter Packs |
| :---: | :---: |
| <img src="screenshots/browse.png" alt="Browse applications and search package sources with filters" width="440" /> | <img src="screenshots/starter-packs.png" alt="Curated Starter Packs and custom TOML bundles" width="440" /> |
| *Search package sources and filter results before installing.* | *Install curated app collections or build reusable packs.* |

| Installed Library | Updates |
| :---: | :---: |
| <img src="screenshots/library.png" alt="Installed application Library with primary actions and overflow menus" width="440" /> | <img src="screenshots/updates.png" alt="Updates center with version diffs, safety badges, and collapsible source health" width="440" /> |
| *Review installed apps, exclusions, and duplicates in one place.* | *Review available updates and safety alerts before queueing.* |

| Startup Apps | Settings and customization |
| :---: | :---: |
| <img src="screenshots/startup-apps.png" alt="Windows Startup Apps manager" width="440" /> | <img src="screenshots/settings.png" alt="Altair settings, appearance, and dependency controls" width="440" /> |
| *Inspect, toggle, and clean up Windows startup entries.* | *Configure providers, update defaults, themes, and shortcuts.* |

## What Altair can do

### Discover and install software

- Browse a curated catalog with categories, collections, and Starter Packs, plus optional community catalog sync from [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog).
- Search the local catalog using SQLite FTS5 and search supported package sources live.
- View app descriptions, icons, screenshots, publisher details, installer metadata, and available versions where the source provides them.
- Compare supported installation sources and configure per-package options such as scope, architecture, install location, and installer arguments.
- Select multiple apps and install them together or save the selection as a reusable pack.

### Manage installed applications

- Combine installed-app inventory from Windows Registry uninstall entries and supported package managers.
- Keep **Library** calm with one contextual primary action per row (`Launch`, `Update`, or active queue state) and secondary actions (`App Details`, `Pin / Unpin`, `Ignore / Restore`, `Open Install Folder`, `Track via GitHub Releases…`, and `Uninstall…`) inside an accessible `…` overflow menu and right-click context menu.
- Manage **Library → Ignore List** as the single center for **Ignored Applications** and **Skipped Versions**, with search, sub-filters, Pin/Ignore/Skip guidance, and one-click restore.
- Detect possible duplicate installations across package sources, setup/portable copies, versions, scopes, and installation paths, and remove unwanted copies while preserving shared application data by default.
- Inspect uninstall leftovers before choosing what to remove—Altair classifies candidates and skips locations that are shared, in use, or require additional privileges.

### Keep Windows startup under control

The **Startup Apps** screen (`Ctrl+5`) brings together entries from:

- Registry Run keys, including 32-bit `WOW6432Node` entries.
- User and all-users Startup folders.
- Windows Task Scheduler logon and boot tasks.
- Microsoft Store / MSIX startup-task registrations.

Inspect entry details, find missing targets, enable or disable supported entries, and remove eligible entries with confirmation. Machine-scope changes route through Altair's separate elevation helper when required.

### Customize the desktop experience

- Six built-in themes (`Altair Midnight`, `Catppuccin Mocha`, `Fluent Mica Dark`, `Fluent Mica Light`, `Nord`, `Tokyo Night`), plus custom `.toml` theme imports.
- Mica, Acrylic, and Solid window backdrops, custom `#RRGGBB` accent colors, and UI scaling from 90% to 115%.
- Collapsible navigation, configurable shortcuts, and a Command Palette (`Ctrl+K`).
- Smooth scrolling, virtualized lists, and animations that respect Windows Reduced Motion settings.
- Eight built-in interface languages: English (`en-US`), German (`de-DE`), Spanish (`es-ES`), French (`fr-FR`), Hindi (`hi-IN`), Japanese (`ja-JP`), Brazilian Portuguese (`pt-BR`), and Simplified Chinese (`zh-CN`).

## Supported package sources

Altair delegates package operations to the package manager or provider responsible for each application. Available sources and actions depend on which tools are installed, enabled, and supported for a given package.

### Windows applications

| Source | Typical use in Altair | Availability |
| :--- | :--- | :--- |
| **WinGet** | Search, install, inventory, and update Windows packages; uses the WinGet source and CLI. | Requires WinGet / App Installer. |
| **Microsoft Store** | Discover and manage supported Store / MSIX applications while excluding known system frameworks and helper packages. | Subject to `msstore` source and package availability. |
| **Scoop** | Search, install, inventory, and compare installed versions with bucket manifests. | Requires Scoop. |
| **Chocolatey** | Manage supported packages and discover outdated packages. | Requires Chocolatey. |
| **GitHub Releases** | Install supported Windows release assets and track updates for linked repositories, including eligible unmanaged applications. | Requires supported Windows release assets; GitHub API limits apply. |

### Global developer tools

| Source / tool | Typical use in Altair | Availability |
| :--- | :--- | :--- |
| **npm** | Global npm packages. | Requires Node.js / npm; global scope only. |
| **pipx** | Python command-line applications installed in isolated environments. | Requires `pipx`. |
| **uv tool** | Python command-line tools managed by `uv`. | Requires `uv`. |
| **.NET Global Tools** | Global .NET CLI tools. | Requires the .NET CLI. |
| **Cargo** | Installed Rust tools and supported crate metadata. | Requires Cargo. |
| **PowerShell Gallery** | Supported PowerShell resources and modules (`CurrentUser` scope). | Requires PowerShell package tooling. |
| **Bun** | Globally installed Bun packages. | Requires Bun. |
| **pip** | Optional advanced global pip support. | Disabled by default; global `pip` changes can affect a Python environment (PEP 668). |
| **vcpkg** | Optional classic vcpkg support for C/C++ ports. | Disabled by default; requires a configured `vcpkg` environment. |

Altair's developer-tool integrations manage **global** tool environments only; they do not read or modify project-local virtual environments or project dependency manifests. Additionally, Windows Registry ARP scanning acts as an **inventory source** to surface already-installed desktop software alongside package managers rather than as an install source itself.

## Updates and safety

Altair is designed to let you understand pending changes before they happen.

### Review updates first

Fresh installations default to **Notify Me** (with automatic updates on detection turned off) and include a dismissible first-run explainer in **Updates**. Altair detects available updates and alerts you without silently mutating packages; you can opt into **Silent Auto-Update** in **Settings → Updates & Guards**. Existing installations keep their saved update preferences.

For batch update operations, Altair shows a **Review Update Plan** previewing:

- Installed and available versions.
- The package source that owns the installation and the source that will perform the update.
- User or Machine installation scope and whether administrator approval is required.
- Detected running applications (with an option to close them cleanly) and installer-host changes (`! Host Changed`).

### Clean handoff to Activity Queue

When you start an update from **Updates**, the item moves off the Updates list into the **Activity Queue** while surfacing an inline **Moved to Activity Queue** confirmation strip and **Open Activity Queue** button (as well as toast/banner confirmations). If a queued update fails or is cancelled and remains outdated, it reappears in **Updates** cleanly.

### Collapsible provider health & Windows-aware safeguards

- **Package source health:** A compact summary strip in **Updates** reports operational vs. failed/degraded provider counts even while collapsed, and expands on demand for per-provider status, counts, timestamps, error summaries, and single-provider retry.
- **Smart Guards:** Optional automatic updates honor Fullscreen/Gaming detection, Metered Network awareness, Battery Saver, Quiet Hours, Windows connectivity state, and pinned/ignored/skipped/self-updating rules.

### Activity Queue

The **Activity Queue** groups tasks into **Active & Queued**, **Needs Attention** (with summarized failure callouts and expandable full error details), and **Completed**, paired with a sticky terminal output drawer, task filtering, configurable concurrency (`1`–`5`), retry/admin-retry/rollback actions, and diagnostic export. Queue-safe self-update handling defers restarts until active tasks finish.

### UAC and administrator operations

Altair's main desktop process runs as a standard user. Operations that genuinely require Machine-scope privileges route through the separate `altair-elevator.exe` helper and Windows UAC. Standard user-scope Scoop operations are never elevated, even when queued alongside admin packages.

## Backups, packs, and restore

Keep a reusable record of the software and tools installed on your PC:

- Create custom packs using Altair's `.toml` format or install curated Starter Packs.
- Import supported UniGetUI (`.ubundle` / `.json`) and WinGet export `.json` files in the app.
- Export installed applications as Altair `.toml` (with typed `[dev_tools]` and optional `[preferences]` snapshots), WinGet import JSON, or a PowerShell bootstrap script.
- Schedule local backups on startup, daily, every three days, or weekly in **Settings → Backup**, with atomic staged writes and configurable retention limits.
- Optionally upload a backup to a GitHub Secret Gist using a dedicated Backup Gist token stored in Windows Credential Manager, or use the browser-based Gist copy/open flow.

> [!NOTE]
> Cloud Gist upload is an explicit user-configured action. A GitHub Secret Gist is unlisted, not private—anyone with its URL may be able to view it. Review the contents before uploading.

## Privacy and security

Altair is local-first and contains **no product-usage telemetry** and no paywalls.

- **Local data:** Settings (`settings.toml`), catalog database (`catalog.sqlite`), icon/screenshot caches, activity history (`audit.jsonl`), and diagnostic logs (`logs/`) are stored locally on your machine (under `./data` and `./cache` in Portable mode, or `%LocalAppData%\com.dc.Altair` in Setup mode).
- **Network requests:** Altair contacts configured package managers, catalog feeds, and GitHub APIs when searching, refreshing inventory, checking releases, downloading installers, or uploading an explicitly configured Gist backup.
- **Security safeguards:**
  - Fail-closed SHA-256 verification for remote catalog updates and Altair self-updates.
  - Bounded downloads and SQLite integrity validation before replacing the local catalog.
  - Strict validation of package identifiers and isolated process arguments (never constructing raw shell strings for untrusted targets).
  - Separate, allowlisted `altair-elevator.exe` helper rather than running the main GUI as Administrator.
  - Optional GitHub API and Backup Gist tokens stored in Windows Credential Manager rather than plain-text config files.

Read [SECURITY.md](SECURITY.md) for full security details and private vulnerability reporting instructions.

## Command-line interface

Altair includes a Windows CLI (`altair.com` console wrapper paired with `altair.exe`) for scripting, automation, and scheduled background checks. The Setup installer can add it to `PATH`, or you can toggle `PATH` registration in **Settings → Shortcuts**.

```powershell
# Launch or focus the Altair desktop window
altair ui

# Sync the remote community catalog and Scoop buckets
altair sync

# Check for pending updates across enabled providers
altair check

# Run all actionable pending updates headlessly
altair update --all

# Update a specific WinGet or global developer-tool package
altair update --id Git.Git
altair update --id npm:@typescript/native-preview

# Export installed applications
altair export --format toml --out apps.toml
altair export --format winget-json --out apps.json
altair export --format ps1 --out setup.ps1
```

### Exit codes

| Exit code | Meaning |
| ---: | :--- |
| `0` | Success or no updates available. |
| `1` | Command failed. |
| `2` | Invalid CLI arguments or package identifier. |
| `3` | Provider unavailable or unsupported operation. |
| `4` | Partial batch update failure. |

### Window and scheduler options

| Option | Description |
| :--- | :--- |
| `--minimized` | Start minimized to the System Tray. |
| `--open-window` | Force the desktop window to open. |
| `--background-check` | Run the headless scheduled update-check and backup pass. |
| `--open-uri altair://updates` | Open Altair and navigate to a supported deep-link target (`updates`, `queue`, `home`). |

## Building from source

### Prerequisites

- Windows 10 or Windows 11.
- Rust installed through [rustup](https://rustup.rs/) (exact toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml)).
- Visual Studio Build Tools with the C++ workload and Windows SDK.
- WinGet / App Installer for WinGet runtime and integration workflows.

### Clone, test, and run

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore

# Run workspace tests
cargo test --workspace --locked

# Run Clippy with warnings treated as errors
cargo clippy --workspace --all-targets --locked -- -D warnings

# Launch Altair in debug mode
cargo run --locked -p altair-app

# Build the optimized release binary
cargo build --release --locked -p altair-app
```

### Package Windows installers

On a Windows machine with the build toolchain and Inno Setup installed:

```powershell
.\packaging\windows\build-installer.ps1
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the full contributor setup, verification checklist, and governance guidelines.

## Project structure

| Crate | Responsibility |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | Domain models, settings, `.toml` themes, Fluent localization, and package bundles |
| [`altair-catalog`](crates/altair-catalog) | SQLite + FTS5 catalog database, `source2.msix` indexing, and SHA-256 catalog sync |
| [`altair-pm`](crates/altair-pm) | Package providers, Windows inventory, elevation, cleanup, guards, and backups |
| [`altair-app`](crates/altair-app) | GPUI desktop UI, application state, CLI (`altair.com`), tray, and `altair-elevator` |

Top-level assets and packaging directories: `assets/` (`catalog/`, `icons/`, `locales/`, `themes/`), `packaging/` (`windows/`, `winget/`, `scoop/`), and `screenshots/`.

## Contributing

Contributions are welcome across code, UI refinement, curated catalog entries, translations, and themes:

- **Bug reports & feature ideas:** Use the [Bug Report](https://github.com/dcryptoniun/AltairAppStore/issues/new?template=bug_report.yml) or [Feature Request](https://github.com/dcryptoniun/AltairAppStore/issues) templates. When reporting a bug, you can copy diagnostics from **Support → Copy Diagnostics** or **Activity Queue → Copy Diagnostics** (review exported text before sharing publicly).
- **Curated application catalog:** Submit app manifests to [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) so catalog updates reach users without waiting for a new Altair release.
- **Translations & themes:** Contribute Fluent translations under [`assets/locales/`](assets/locales/) or `.toml` themes under [`assets/themes/`](assets/themes/).
- **Security vulnerabilities:** Follow [SECURITY.md](SECURITY.md) and report privately rather than opening a public issue.

Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## Support the project

Altair is free and open source. If you find it useful, consider supporting development:

- [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun)
- [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena)

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.

---

<p align="center">
  <a href="https://www.star-history.com/#dcryptoniun/AltairAppStore&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date&theme=dark" />
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" />
      <img alt="Altair App Store star history" src="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" width="100%" />
    </picture>
  </a>
</p>
