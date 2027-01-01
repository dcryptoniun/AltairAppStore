<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store icon" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>A fast, native Windows app store and package manager built in Rust and GPUI.</strong></p>
  <p>Discover, install, update, organize, and back up desktop apps and global developer tools from one GPU-accelerated app — zero Electron, zero WebView2, zero telemetry.</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Download the latest release" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Altair website" /></a>
  </p>
  <p>
    <a href="https://github.com/sponsors/dcryptoniun"><img src="https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub" /></a>
    <a href="https://buymeacoffee.com/mayankmeena"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee" /></a>
  </p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dcryptoniun/AltairAppStore/ci.yml?branch=main&label=CI" alt="CI status" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases"><img src="https://img.shields.io/github/downloads/dcryptoniun/AltairAppStore/total?label=downloads&color=6366f1" alt="Total downloads" /></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img src="https://img.shields.io/sourceforge/dt/altairappstore.svg" alt="Download AltairAppStore" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/stargazers"><img src="https://img.shields.io/github/stars/dcryptoniun/AltairAppStore?label=stars&color=f59e0b" alt="GitHub stars" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 and 11" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange" alt="Built with Rust and GPUI" />
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue" alt="MIT and Apache 2.0 license" /></a>
    <a href="https://rustyard.store/apps/altair/"><img src="https://rustyard.store/badge.svg" alt="Listed on Rustyard" /></a>
  </p>
  <p>
    <a href="https://www.producthunt.com/products/altair-app-store?embed=true&amp;utm_source=badge-featured&amp;utm_medium=badge&amp;utm_campaign=badge-altair-app-store" target="_blank" rel="noopener noreferrer"><img alt="Altair App Store - Native Windows App Store in Pure Rust | Product Hunt" width="250" height="54" src="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1388975&amp;theme=light&amp;t=1798546574707"></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img alt="Download AltairAppStore" src="https://a.fsdn.com/con/app/sf-download-button" /></a>
  </p>
  <p>
    <a href="README.uk-UA.md">Українська</a> ·
    <strong>English</strong> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <a href="README.es-ES.md">Español</a> ·
    <a href="README.fr-FR.md">Français</a> ·
    <a href="README.hi-IN.md">हिन्दी</a> ·
    <a href="README.ja-JP.md">日本語</a> ·
    <a href="README.pt-BR.md">Português (BR)</a> ·
    <a href="README.zh-CN.md">简体中文</a> ·
    <a href="README.zh-TW.md">繁體中文</a> ·
    <a href="README.th-TH.md">ไทย</a>
  </p>
</div>

---

## Screenshots

<p align="center">
  <img src="screenshots/home.png" alt="Altair Discover home screen showing curated Windows apps and Starter Packs" width="880" />
</p>

| Browse & search | Starter Packs |
| :---: | :---: |
| <img src="screenshots/browse.png" alt="Browse applications and search package sources with filters" width="430" /> | <img src="screenshots/starter-packs.png" alt="Curated Starter Packs and custom TOML bundles" width="430" /> |

| Installed Library | Updates Center |
| :---: | :---: |
| <img src="screenshots/library.png" alt="Installed application Library with actions and overflow menus" width="430" /> | <img src="screenshots/updates.png" alt="Updates center with version diffs, safety badges, and source health" width="430" /> |

| Startup Apps | Settings & customization |
| :---: | :---: |
| <img src="screenshots/startup-apps.png" alt="Windows Startup Apps manager" width="430" /> | <img src="screenshots/settings.png" alt="Altair settings, providers, themes, and backup controls" width="430" /> |

## Major features

- **Curated Discovery & Multi-Source Search** — Explore collections, categories, auto-rotating Featured Starter Packs (with pause/play and dot indicators), 4 daily-refreshed **Featured Today** picks, and a SHA-256-verified remote catalog ([`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)), instant SQLite FTS5 search, optional WinGet `source2.msix` indexing, and live search across WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases, and dev-tool registries.
- **Rich App Details & Per-App Install Options** — View descriptions, icons, screenshots, release notes, versions, and publisher info. Choose install source, User/Machine scope, architecture (`x64`/`arm64`), install directory, portable mode, and custom args, or batch-install selected apps.
- **Unified Favorites App List** — Star (`★`) favorite apps across **Discover**, **Browse**, **Library**, and **App Detail** independently of version pins, browse your collapsible **Your Favorites** shelf on Discover, filter with **Favorites First**, install missing favorites in one click, and export favorites as a reusable `.toml` bundle.
- **Unified Library, Multi-Drive Detection & Cleanup** — Combines Windows Registry ARP inventory with managed package sources, **External Release Sources** (**GitLab**, **Gitea / Forgejo / Codeberg**, **itch.io** browser-only tracking, and **Dolphin Emulator** with direct Windows downloads & data-preserving `.zip` updates), **fair multi-drive auto-detection** (all fixed drives + optional USB/removable drives, multi-drive Scoop roots, `PortableApps`, loose portable `.exe`s, and `altair-portable.json` receipts with per-root scan status & overlap detection), **Custom Scan Folders** & **Pinned App Folders** (native folder picker, per-folder depth, drive filter chips, exclusions, provenance/confidence badges with safe hide-only controls for heuristic folders), **post-update location verification** & **manifest-backed pre-update backups**, one primary action per row plus overflow & right-click menus, a dedicated **Favorites** tab, **Ignore List** (ignored apps & skipped versions separate from pinned apps), **Duplicate Finder** (preserves shared `%AppData%`), and **Clean Uninstall** leftover inspection.
- **Safe Updates Center, Location Preservation & Smart Guards** — Defaults to **Notify Me** (opt-in **Silent Auto-Update**), **preserves custom install locations on updates** across WinGet (`--location`), Clean Upgrades, UAC elevated upgrades, and in-place GitHub Portable updates (with configurable data-preservation patterns, pre-update safety snapshots, location locking, and global default install root), previews batch upgrades in **Review Update Plan** (versions, source, scope, preserved/locked target folder, UAC, running apps, installer-host changes), skips self-updaters and OS-managed `Microsoft.Edge` updates by default, and respects Gaming/Fullscreen, Metered Network, Battery Saver, and Quiet Hours guards.
- **Activity Queue & Live Terminal** — Active updates move cleanly off **Updates** into **Activity Queue**, grouped into *Active & Queued*, *Needs Attention*, and *Completed* with **Cancel All**, individual **Cancel**, concurrency (`1`–`5`), pause/resume, retry/admin-retry/clean-upgrade, queue-safe self-update restarts, and a smart auto-scrolling terminal output drawer.
- **Package Source Health, Hooks Workbench & Settings Search** — Auto-refreshes Scoop buckets on online checks (with a 30-minute TTL on auto scans and 30-second timeout), shows per-provider freshness labels (`Last ok`, `Unavailable (cached ...)`, `Disabled`), includes a collapsible health summary and **Advanced Runtime Paths** drawer, per-provider retry, WinGet source repair, WinGet pin sync, custom tool-path overrides, a live **Settings Search** bar, and a **PowerShell Hooks Workbench** (`-ExecutionPolicy Bypass` for user hooks, env-var reference chips, operation scopes, fail-fast abort, timeout, and dry-run test preview).
- **Windows Startup Manager** — Inspect, toggle, pin, and remove Registry Run keys (including `WOW6432Node`), Startup folders, logon/boot Scheduled Tasks, and MSIX startup tasks, with missing-target cleanup.
- **True App Storage Footprint Tracker** — Directly inside **Library**, tracks every installed app's real disk usage partitioned across **App Binaries**, **User Data**, and **Cache & Temp** (zero double-counting via parent-child subtraction) using a shared `app_paths` resolver (WinGet/Win32, Scoop skipping `current` junctions, Chocolatey, GitHub Portable, and AppX/MSIX) and a non-blocking Win32 `FindFirstFileExW` background worker pool (`THREAD_MODE_BACKGROUND_BEGIN`, reparse/cloud-placeholder guards, graceful `WindowsApps` partial-access reporting). Persists cached sizes in SQLite (`app_footprint_cache`, 24h TTL + `~EstimatedSize` fallback for instant first paint), adds **Summary Strip** (`apps · total · cleanable cache` + **Rescan Sizes** + **Open Cleaner**), `Size ↓` / `Size ↑` / `Cache ↓` sorting, `Large Cache` filtering (`> 250 MB` or `> 30%`), amber bloat pills, and a clickable **Storage Breakdown** drawer with a 3-segment stacked bar, confidence pills, excluded *"Possibly related"* paths, **Open in Explorer**, scoped **Clean Cache** (auto-refreshes & writes a receipt), and **Deep Uninstall** integration.
- **Storage & Maintenance Cleaner** — Dedicated, manual-only, preview-first **Storage Cleaner** sidebar screen spanning **Tier 1 (Package & App Store):** Altair cache/logs, WinGet temp, Scoop/Chocolatey caches, and orphaned app leftovers; **Tier 2 (Safe Windows Junk):** User Temp (`>24h`), System Temp (`UAC`), Crash Dumps & WER (`Partial UAC`), Thumbnail & GPU Shader caches, Windows Update & Delivery Optimization (`wuauserv` pause/restart under `UAC`), and Recycle Bin; and **Tier 3 (Opt-In Power-User & Dev Caches):** Browser HTTP/GPU caches (never touching cookies/logins, auto-skipped while running), dev package caches (`cargo`, `npm`, `pnpm`, `yarn`, `pip`, `NuGet`, `Gradle`), and app media caches (`Discord`, `Slack`, `VS Code`, `Spotify`, `Steam`). Defaults to a recoverable **Move to Recycle Bin** toggle (`SHFileOperationW(FOF_ALLOWUNDO)` — switchable to permanent deletion), enforces overflow-safe age cutoffs and TOCTOU root/reparse re-checks, records distinct receipt counters (`recent`, `missing`, `locked`, `access denied`, `blocked`, `failed`, and `partial` status), skips running apps, re-validates protected-path allowlists inside `altair-elevator.exe`, explicitly excludes registry cleaners, `Prefetch`, RAM boosters, cookies, and `Downloads`, and stores local JSON **History & Receipts**.
- **Windows Debloater & Privacy Optimizer** — Dedicated **Debloater** sidebar screen (5 tabs: *Overview & Presets*, *Bloatware Apps*, *Privacy & AI*, *System & UI*, *Snapshots & Rollback*) powered by declarative, schema-validated TOML rules (`assets/debloat/*.toml`). Includes live search across apps, tweaks, registry keys, services, and tasks; 3-tier safety badges (`Safe`/`Moderate`/`Advanced`); 3-way AppX classification with clickable Store/WinGet reinstall actions (including from Snapshots); immutable protected-component locks; Win10/11 build & MDM detection; post-update drift detection; Pre-Apply Diff Preview (with System Restore Point pre-flight warnings, compatibility warnings, skipped items, and reboot advisory); post-apply verification & Result Summary modal; fail-closed JSON + double-clickable UTF-16LE `.reg` snapshots (covering registry, services, scheduled tasks, and optional features + Restore Point sequence tracking); single-UAC `altair-elevator.exe` execution; **Import / Export Profile** `.toml`; and 1-click rollback.
- **Restore Points & Recovery Manager** — Dedicated **Recovery** sidebar screen and Command Palette action to list, create, and delete Windows System Restore Points (`srclient.dll` + `Get-ComputerRestorePoint` via `altair-elevator.exe`), surface non-blocking pre-flight warnings when System Protection is disabled or within the 24-hour throttle window, launch Microsoft's official System Restore wizard (`rstrui.exe`) and System Protection settings (`SystemPropertiesProtection.exe`), and jump straight to Uninstall Quarantine backups or Program Files orphan audits.
- **Backups, Settings Sync & Packs** — Export/import installed apps (`.toml`, UniGetUI `.ubundle`/`.json`, WinGet JSON, PowerShell `.ps1`), schedule local backups with optional GitHub Secret Gist sync, and **back up, export, or import app settings** (`.toml`, auto-backing up before import and excluding Credential Manager tokens).
- **Native Customization, Onboarding & Localization** — 3-step **First-Run Onboarding Wizard** (language/theme, sources & safety defaults, update mode — replayable anytime via **Settings → Run Setup Wizard**); 14 built-in themes (incl. **Glass**, **Milk**, **Chai**, **Coffee**, **Retro**, **CRT**, **Cyberpunk**, and **Hacker**) plus custom `.toml` preset imports/exports; presets apply their recommended accent & backdrop locked, while edits auto-fork to a device-local **Custom** theme (with **Save to Themes**, **Export .toml**, and **Reset**); Mica/Acrylic/Solid backdrops, Windows accent sync, 90%–115% scaling, unified `Compact` / `Comfortable` / `Spacious` density across **Library**, **Updates**, **Queue**, and **Startup**, grouped sidebar (**Store**, **Manage**, **System**, **App**), Command Palette (`Ctrl+K`) quick actions, rebindable shortcuts (incl. `Alt+Left` back navigation), hold-`Ctrl` (or custom key) on-screen shortcut overlay, profile-scoped Windows Named Pipe `altair://` single-instance IPC, cross-repo **Community Contributors** on **About** (crew ranks, stamps, and maintainer badges across app, catalog & website), optional solo-dev support reminder (every 15 days, permanently hideable in Settings), Reduced Motion support, and 12 languages (`en-US`, `de-DE`, `es-ES`, `fr-FR`, `hi-IN`, `it-IT`, `ja-JP`, `pt-BR`, `th-TH`, `uk-UA`, `zh-CN`, `zh-TW`).
- **Least-Privilege Elevation & Local-First Security** — Runs unprivileged as standard user; only Machine-scope ops route through the allowlisted `altair-elevator.exe` helper via UAC. Scoop user-scope installs never elevate. SHA-256 verification fails closed on catalog and self-updates, and tokens live in Windows Credential Manager.

## Download and install

Get the latest build from [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest):

| Distribution | Best for | Details |
| :--- | :--- | :--- |
| **Setup Installer** (`altair-vX.Y.Z-windows-x64-setup.exe`) | Most users | Start Menu integration, optional startup & `PATH` CLI registration, standard uninstall. |
| **Portable ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`) | Portable / isolated use | Includes `altair.portable` marker; keeps config, catalog, and cache in `./data` and `./cache`. |

> [!NOTE]
> Release binaries are not Authenticode-signed, so Windows SmartScreen may warn on new builds. Verify integrity using `SHA256SUMS.txt` (`Get-FileHash <file> -Algorithm SHA256`), the ClamAV/VirusTotal scan report on the release page, or `gh attestation verify <file> --repo dcryptoniun/AltairAppStore`.

## Supported package sources

| Category | Sources |
| :--- | :--- |
| **Desktop & Store** | **WinGet**, **Microsoft Store** (`msstore`, frameworks excluded), **Scoop** (unprivileged), **Chocolatey** (UAC), **GitHub Releases** (setup/portable assets & unmanaged app tracking) |
| **Global Dev Tools** | **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery** (`CurrentUser`), **Bun**, **pip** *(off by default)*, **vcpkg** *(off by default)* |
| **Inventory Only** | **Windows Registry (ARP)** surfaces existing desktop apps alongside managed providers |

Developer-tool providers manage **global** toolchains only and never touch project-local virtualenvs or lockfiles.

## Command-line interface

The Windows CLI (`altair.com` / `altair.exe`) supports scripting and scheduled background checks (add to `PATH` via the installer or **Settings → Shortcuts**):

```powershell
altair ui                                       # Launch or focus the GUI
altair install <id-or-slug> [--source <p>] [--version <v>] [--gui | --headless] [--focus] [--json]
                                                # Install a package (queues in GUI if running, else headless)
altair install gui [--silent|--yes] [--version <v>] [--json]
                                                # Download (SHA-256 verified) & install the Desktop GUI
altair status [--json]                          # Show running Altair GUI status via ControlPipe
altair refresh [--check-updates] [--json]       # Trigger inventory/update refresh in running GUI
altair queue <list|pause|resume|cancel <id>> [--json]
                                                # Inspect or control the running GUI Activity Queue
altair --version                                # Print Altair version
altair doctor [--json]                          # Inspect paths, elevation, catalog & provider health
altair sync                                     # Sync remote catalog & Scoop buckets
altair check [--source <p>] [--json]            # Check pending updates across enabled sources
altair list [--updates] [--source <p>] [--json] # Unified local inventory or pending updates
altair search <query> [--source <p>] [--limit <n>] [--json] # Search local catalog (offline)
altair clean scan [--age-hours <n>] [--json]    # Read-only preview of reclaimable junk & caches
altair clean apply [--age-hours <n>] [--category <id>] [--nobin] --yes [--json]
                                                # Clean eligible items (Recycle Bin default unless --nobin)
altair clean receipts [--limit <n>] [--json]    # View saved local Storage Cleaner receipts
altair favorites [--json] [--export f.toml] [--force] # View or export unified favorites
altair favorites add <id> [--source <p>] [--name <n>] [--json] # Add to Favorites
altair favorites remove <id> [--json]           # Remove from Favorites
altair uninstall <id> [--source <p>] --yes [--json] # Uninstall a package headlessly
altair startup <list|enable|disable|remove> [id] [--yes] [--json] # Manage Windows startup entries
altair pack <list|create|import|install|delete> ... [--json] # Manage & install custom app packs
altair duplicates [--json]                      # Detect duplicate installed apps
altair restore-points <list|create|delete <seq>> [--desc <d>] [--yes] [--json] # Manage System Restore Points
altair settings <list|get <k>|set <k> <v>> [--json] # Inspect or update safe settings
altair release-check --source <gitlab|gitea|itchio|dolphin> --id <target> [--json] # Check external release hosts
altair update --all [--gui | --headless] [--focus] [--json] # Run or queue all actionable updates
altair update --id Git.Git                      # Update a specific WinGet package
altair update --id npm:@typescript/native-preview
altair export --format toml --out apps.toml     # Export (toml | winget-json | ps1)
altair debloat status [--json]                  # Cleanliness score, OS build & bloat count
altair debloat presets                          # List curated debloat presets
altair debloat plan --preset safe-recommended   # Dry-run diff preview (or --profile file.toml)
altair debloat apply --preset safe-recommended  # Snapshot, apply & verify (--no-restore-point, --yes)
altair debloat import profile.toml [--apply]    # Validate/preview (or apply) saved profile
altair debloat undo --latest                    # Roll back most recent snapshot (single UAC)
altair debloat export profile.toml              # Export applied tweaks profile
```

Exit codes: `0` success / up to date · `1` failed · `2` invalid args/ID · `3` provider unavailable · `4` partial batch failure.  
Window flags: `--minimized`, `--open-window`, `--background-check`, `--open-uri altair://updates` (`updates`, `queue`, `home`, `app/<slug>`, `install?id=<id>&source=<provider>`).

## Developer badges

If your app is listed in [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog), embed a **Listed on Altair** or **Install with Altair** badge in your README, docs, or website. Use the interactive generator at **[altair.gerstudio.com/docs#badges](https://altair.gerstudio.com/docs#badges)** to copy Markdown, HTML, reStructuredText, AsciiDoc, or BBCode snippets in 7 colors (`sky`, `indigo`, `emerald`, `slate`, `violet`, `amber`, `rose`).

<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-sky.svg" alt="Listed on Altair (sky)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-indigo.svg" alt="Listed on Altair (indigo)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-emerald.svg" alt="Listed on Altair (emerald)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-slate.svg" alt="Listed on Altair (slate)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-violet.svg" alt="Listed on Altair (violet)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-amber.svg" alt="Listed on Altair (amber)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-rose.svg" alt="Listed on Altair (rose)" height="20" /></a>
</p>
<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-sky.svg" alt="Install with Altair (sky)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-indigo.svg" alt="Install with Altair (indigo)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-emerald.svg" alt="Install with Altair (emerald)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-slate.svg" alt="Install with Altair (slate)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-violet.svg" alt="Install with Altair (violet)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-amber.svg" alt="Install with Altair (amber)" height="20" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-rose.svg" alt="Install with Altair (rose)" height="20" /></a>
</p>

<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-sky-md.svg" alt="Install with Altair (medium, sky)" height="36" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-indigo-md.svg" alt="Install with Altair (medium, indigo)" height="36" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-emerald-md.svg" alt="Install with Altair (medium, emerald)" height="36" /></a>
</p>
<p>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/listed-sky-lg.svg" alt="Listed on Altair App Store (large, sky)" height="54" /></a>
  <a href="https://altair.gerstudio.com/docs#badges"><img src="https://altair.gerstudio.com/badges/install-indigo-lg.svg" alt="Install with Altair App Store (large, indigo)" height="54" /></a>
</p>

```markdown
<!-- Large button badge (54px) -->
[![Install with Altair](https://altair.gerstudio.com/badges/install-indigo-lg.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)

<!-- Medium button badge (36px) -->
[![Listed on Altair](https://altair.gerstudio.com/badges/listed-sky-md.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)

<!-- Listed on Altair (default sky blue, compact 20px) -->
[![Listed on Altair](https://altair.gerstudio.com/badge.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)

<!-- Install with Altair (pick any color: sky | indigo | emerald | slate | violet | amber | rose) -->
[![Install with Altair](https://altair.gerstudio.com/badges/install-indigo.svg)](https://altair.gerstudio.com/apps/<slug>?launch=1)
```

- Linking with `?launch=1` stays HTTPS-safe on GitHub/GitLab/PyPI, attempts to open your app directly in Altair (`altair://app/<slug>` on v0.6.3+), and falls back cleanly to your app's web page if Altair is not installed.
- Static SVG URLs: `/badge.svg` (default sky compact, `102×20`), `/badges/listed-<color>.svg` (`102×20`), `/badges/install-<color>.svg` (`114×20`), `/badges/listed-<color>-md.svg` (`152×36`), `/badges/install-<color>-md.svg` (`164×36`), `/badges/listed-<color>-lg.svg` (`220×54`), and `/badges/install-<color>-lg.svg` (`236×54`).
- External app submission PRs in [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) also receive an optional collapsible README badge snippet automatically after merge.
- Not listed yet? [Submit a PR](https://github.com/dcryptoniun/altair-catalog/blob/main/CONTRIBUTING.md) or [suggest your app](https://github.com/dcryptoniun/altair-catalog/issues/new/choose) in [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog).

## Building from source

Requires Windows 10/11, [rustup](https://rustup.rs/) (pinned via [`rust-toolchain.toml`](rust-toolchain.toml)), Visual Studio Build Tools (C++ workload + Windows SDK), and WinGet.

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
# Build installer (requires Inno Setup): .\packaging\windows\build-installer.ps1
```

## Project structure

| Crate | Responsibility |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | Domain models, settings (`.toml` backup/export/import), themes, Fluent i18n, bundles |
| [`altair-catalog`](crates/altair-catalog) | SQLite + FTS5 catalog DB, `source2.msix` parser, SHA-256 catalog sync |
| [`altair-pm`](crates/altair-pm) | Providers, Registry inventory, elevation helper, cleanup, guards, backups |
| [`altair-app`](crates/altair-app) | GPUI desktop UI, state, CLI (`altair.com`), tray, `altair-elevator.exe` |

## Contributing, security & license

- Read [CONTRIBUTING.md](CONTRIBUTING.md) for setup/PR guidelines and [SECURITY.md](SECURITY.md) for architecture and private vulnerability reporting.
- Submit curated apps to [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog), or contribute translations under [`assets/locales/`](assets/locales/) and themes under [`assets/themes/`](assets/themes/).
- Support Altair: [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).
- Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).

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
