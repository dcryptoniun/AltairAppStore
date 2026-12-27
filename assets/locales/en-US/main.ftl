# Altair App Store — Canonical English (US) Localization
#
# Translators:
# 1. Copy this directory (`assets/locales/en-US/main.ftl`) to `assets/locales/<bcp47>/main.ftl` (for example `de-DE`, `es-ES`, `fr-FR`, `ja-JP`, `pt-BR`).
# 2. Keep message keys on the left side of `=` and placeholders like `{ $count }` unchanged.
# 3. Missing keys automatically fall back to English (en-US).

## Navigation & Shell
nav-section-store = Store
nav-section-manage = Manage
nav-section-system = System
nav-section-app = App
nav-discover = Discover
nav-browse = Browse
nav-packs = Starter Packs
nav-library = Library
nav-updates = Updates
nav-queue = Activity Queue
nav-startup = Startup Apps
nav-logs = Activity Logs
nav-settings = Settings
nav-support = Support
nav-about = About

## TitleBar & Common Actions
tb-search-placeholder = Search apps, tools, or winget IDs...
tb-commands = Commands ({ $shortcut })
tb-sponsor = Sponsor
tb-star-github = Star on GitHub
tb-whats-new = What's New
tb-check-updates = Check Updates
action-get = Get
action-install = Install
action-update = Update
action-installed = Installed
action-uninstall = Uninstall
action-details = Details
action-launch = Launch
action-cancel = Cancel
action-retry = Retry
action-retry-admin = Retry as Admin
action-pin = Pin
action-unpin = Unpin
action-ignore = Ignore
action-unignore = Unignore
action-refresh = Refresh
action-save = Save
action-clear = Clear
action-select-all = Select All
action-select-visible = Select Visible
action-install-selected = Install Selected ({ $count })
action-update-selected = Update Selected ({ $count })
action-ignore-selected = Ignore Selected ({ $count })
action-add-to-pack = Save to Pack

## Discover & Browse
discover-stats = { $curated } curated apps • { $installed } installed on PC
discover-updates-pill = { $count } update(s) ready
browse-title-all = All Applications
browse-summary = { $matched } matching apps ({ $curated } curated • { $total } total indexed)
browse-rescan = Rescan
browse-sync-index = Sync WinGet Index

## Updates
updates-all-up-to-date = All apps are up to date
updates-available-heading = { $count } update(s) available
updates-subtitle = Respects pinned versions, ignored packages, skipped versions, and self-updating apps.
updates-check-now = Check Now
updates-checking = Checking...
updates-update-all = Update All ({ $count })

## Settings
settings-title = Settings
settings-subtitle = Configure appearance, update policies, installation defaults, localization, and shortcuts.
settings-tab-general = General & Tray
settings-tab-appearance = Appearance
settings-tab-updates = Updates & Guards
settings-tab-packages = Packages & Hooks
settings-tab-logs = Logs & Queue
settings-tab-backup = Backup
settings-tab-ignore = Ignore List
settings-tab-shortcuts = Shortcuts
settings-language-section = Language & Localization
settings-language-label = Display Language
settings-language-auto = System Auto ({ $resolved })
settings-language-hint = Uses Fluent (.ftl) translations with automatic English fallback. Drop custom .ftl files into %LocalAppData% to preview without rebuilding.
settings-language-open-folder = Open Locales Folder
settings-language-reload = Reload Translations


## Library
library-title = Installed Library
library-summary = { $shown } shown ({ $total } total detected on Windows)
library-rescan = Refresh Inventory
library-rescanning = Refreshing...
library-export-bundle = Export Bundle
library-show-all = Show All ({ $count })
library-collapse = Collapse to Top 150
library-cleanup-title = Clean Uninstall Assistant — { $count } leftover folder(s) for { $app } ({ $mb } MB total)

## Activity Queue
queue-title = Activity Queue & Logs
queue-subtitle = Real-time package operations, sticky terminal stream, and auto-prune queue items.
queue-empty = Queue is idle. Install or update any app to watch live progress and command output here.
queue-clear-completed = Clear Completed
queue-copy-diag = Copy Diagnostics
queue-terminal-title = POWER-USER TERMINAL STREAM

## Startup Apps
startup-title = Windows Startup Apps
startup-rescan = Rescan Startup

## Audit Logs
logs-title = Activity Logs & History
logs-export = Export Log
logs-clear = Clear History
logs-empty = No activity log events match the selected filter.

## Starter Packs, Support & Changelog
packs-title = Starter Packs & Custom Bundles
packs-subtitle = Create custom app packs, save/share .toml files, or import & install all apps in one click.
support-title = Help, Issues & Feature Requests
support-subtitle = Found a bug, installer hiccup, or have an idea to make Altair better? Open a structured ticket directly on GitHub—every report is read and tracked.
changelog-title = Altair Self-Update & Changelog

## About Screen
about-subtitle = Open-source Windows app store built in pure Rust with GPUI by
about-free-forever = Every core feature stays free forever — no paywalls and zero telemetry.
about-tile-build = Build & Runtime
about-tile-license = License & Privacy
about-tile-catalog = Catalog & Security
about-tile-help = Help & Feedback
about-changelog-heading = Release History & What's New
about-libs-heading = Third-Party Libraries & SDKs
about-libs-subtitle = Open-source Rust crates, native Windows APIs, and package tooling powering Altair App Store.
about-expand = Expand
about-collapse = Collapse

## Expanded Settings & Preferences
settings-stored-at = Stored at { $path }
settings-stored-portable = Stored at { $path } (Portable Mode)
settings-profile-debug = Profile: Debug Isolated
settings-profile-release = Profile: Release
settings-help-translate = Help Translate
settings-startup-section = Startup, Tray & Notifications
settings-autostart = Auto-start Altair when signing in to Windows
settings-startup-mode = Startup Mode
settings-start-window = Start in Window
settings-start-tray = Start Minimized to Tray
settings-close-tray = Minimize to System Tray when closing window
settings-tray-dots = Show Status Indicator Dots on System Tray Icon
settings-enable-desktop-notifications = Enable Desktop Notifications
settings-enable-inapp-notifications = Enable In-App Notifications
settings-toast-placement = Toast Placement
settings-toast-duration = Toast Duration
settings-banner-timer = Top Banner Timer
settings-manual-only = Manual Only
settings-startup-registered = Windows Startup: Registered
settings-startup-not-registered = Windows Startup: Not Registered
settings-priv-admin = Privileges: Administrator (UIPI active)
settings-priv-user = Privileges: Standard User
settings-relaunch-admin = Relaunch as Admin
settings-test-notification = Test Notification
settings-hide-tray = Hide to Tray
settings-quit-altair = Quit Altair
settings-storefront-section = Catalog & Storefront Display
settings-show-installed-discover = Show installed apps on Discover
settings-show-installed-browse = Show installed apps on Browse
settings-skip-self-updaters = Skip self-updating apps during update checks & auto-updates (Discord, VS Code, Chrome)
settings-check-edge-updates = Check Microsoft Edge updates via WinGet (not recommended on inbox Edge)
settings-appearance-section = Appearance, Colors & Motion
settings-themes-label = Built-in & Custom .toml Themes
settings-import-theme = Import .toml Theme
settings-backdrop-label = Window Backdrop
settings-backdrop-mica = Mica (Win11)
settings-backdrop-acrylic = Acrylic
settings-backdrop-solid = Solid
settings-density-label = Card Density
settings-density-compact = Compact
settings-density-comfortable = Comfortable
settings-density-spacious = Spacious
settings-search-width-label = Top Search Bar
settings-font-scale-label = UI Font Scale
settings-accent-label = Custom Accent
settings-accent-default = Theme Default
settings-accent-apply = Apply Hex
settings-reduced-motion = Reduced Motion (disable transition effects)
settings-os-motion = Respect Windows Visual Effects 'Animation effects' preference
settings-sync-win-accent = Sync Primary Accent with Windows Personalization
settings-fetch-icons = Automatically fetch & cache real app icons
settings-fetch-shots = Automatically fetch & cache app screenshots on Detail view
settings-updates-section = Auto-Updates, Scheduler & Smart Guards
settings-auto-update-detect = Automatically update apps as soon as updates are detected
settings-update-policy-label = Update Policy
settings-policy-manual = Manual Only
settings-policy-notify = Notify Me
settings-policy-silent = Silent Auto-Update
settings-check-schedule-label = Check Schedule
settings-bg-scheduler = Enable Windows Task Scheduler background update checks (runs headless even when Altair is closed)
settings-self-update-label = Altair Self-Update
settings-btn-check-altair = Check Altair Update
settings-guard-gaming = Pause updates while Gaming / Fullscreen app active
settings-guard-metered = Pause on Metered / Hotspot Wi-Fi
settings-guard-battery = Pause on Battery Saver (<30%)
settings-guard-quiet = Quiet Hours ({ $start }–{ $end })
settings-quiet-window-label = Quiet Window
settings-auto-elevate = Auto-Elevate Admin-Required Packages (Single & Batch UAC)
settings-recheck-now = Re-check Now
settings-ignored-section = Ignored Updates & Skipped Versions
settings-providers-deps-section = Providers, Sources & System Dependencies
settings-providers-deps-subtitle = Enable or disable sources, monitor live scan health, open tool folders, and install or update WinGet, PowerShell, Scoop, Chocolatey, and Git.
settings-btn-rescan-inventory = Rescan Inventory
settings-btn-repair-winget = Repair WinGet Sources
settings-btn-repairing = Repairing...
settings-btn-sync-pins = Sync WinGet Pins
settings-btn-syncing = Syncing...
settings-btn-check-deps = Check Dependencies
settings-btn-checking = Checking...
settings-source-github = Direct GitHub Releases (Release notes & indie FOSS)
settings-install-defaults-section = Install Defaults & Storage
settings-network-catalog-section = Network & Catalog Sources
settings-hooks-workbench-section = PowerShell Hooks & Runtime Execution
settings-scope-label = Default Scope
settings-scope-user = User (No UAC when possible)
settings-scope-machine = Machine (All Users)
settings-arch-label = Architecture
settings-arch-auto = Auto
settings-prefer-scoop = Prefer Portable (Scoop) when available
settings-no-desktop-lnk = Do not add Desktop shortcuts after install
settings-no-startmenu-lnk = Do not add Start Menu shortcuts after install
settings-interactive-installs = Run installers interactively by default
settings-skip-hash = Skip SHA-256 hash verification for custom/direct assets
settings-clean-uninstall = Offer Clean Uninstall Leftover Scan after uninstalling
settings-parallel-queue-label = Parallel Queue
settings-btn-clear-cache = Clear Cache
settings-cache-limit-label = Cache Limit
settings-proxy-label = HTTP Proxy URL
settings-btn-apply-proxy = Apply Proxy
settings-catalog-url-label = Catalog Feed URL
settings-btn-check-catalog = Check Catalog Updates
settings-prefer-pwsh7 = Prefer PowerShell 7 (pwsh.exe) for Elevated Runners & Hooks
settings-auto-sync-catalog = Auto-Sync External Remote Catalog (altair-catalog) on Startup
settings-enable-hooks = Enable Pre/Post-Install PowerShell Hooks (runs on Install & Update)
settings-btn-save-hooks = Save Install Hooks
settings-queue-section = Activity Queue Terminal & Auto-Removal
settings-always-show-terminal = Always show Terminal Output drawer in Activity Queue
settings-queue-autoremove-desc = Automatically removes aged task cards & terminal stream output from Activity Queue after the chosen interval while keeping Activity Logs intact.
settings-auto-remove-label = Auto-Remove After
settings-removal-scope-label = Removal Scope
settings-btn-clear-queue-now = Clear Completed Queue Now
settings-audit-section = Persistent Activity Logs
settings-audit-summary = Currently storing { $count } event(s) at { $path } (tracks settings changes, installs, updates, uninstalls, ignores, pins, and errors).
settings-btn-open-logs-page = Open Activity Logs
settings-btn-export-audit = Export Activity Log
settings-btn-clear-audit = Clear Activity History
settings-shortcuts-section = Keyboard Shortcuts
settings-shortcuts-hint = Click 'Rebind' and press any key combination (e.g. Ctrl+B). Built-in: Ctrl+1–Ctrl+9, Ctrl+0, Ctrl+L switch screens, Esc goes back, F5 refreshes.
settings-shortcut-sidebar = Toggle Sidebar (Collapse / Expand)
settings-shortcut-refresh = Manual Inventory & Update Refresh
settings-shortcut-palette = Open Command Palette
settings-shortcut-search = Focus Global Search Bar
settings-btn-reset-shortcuts = Reset Shortcuts to Defaults
settings-cli-section = Headless CLI & Automation Guide
settings-btn-add-path = Add to Windows PATH
settings-btn-remove-path = Remove from PATH
settings-btn-copy = Copy

logs-subtitle = { $count } recorded activity event(s) — install, update, and settings timeline (separate from Queue terminal & crash logs).
support-activity-logs-title = Activity Logs
support-activity-logs-desc = Persistent history of your app installs, updates, uninstalls, settings changes, pins, and errors (stored on disk separately from live Queue terminal output and diagnostic crash logs).
support-activity-logs-open = Open Activity Logs
about-tile-help-sub = Issues, Activity Logs & Diagnostics
settings-btn-open-folder = Open Folder
settings-audit-retention-label = Auto-Remove Logs
support-faq-title = Frequently Asked Questions (FAQ)
support-faq-subtitle = Quick answers about SmartScreen, UAC elevation, GitHub Releases tracking, Unmanaged apps, and Clean Uninstall.
about-repos-heading = Related Repositories
about-repos-subtitle = Official website and community catalog repositories powering Altair App Store.
about-repo-website-title = Altair Website
about-repo-website-desc = Official Astro download portal, CLI docs, and release changelog (altair.gerstudio.com).
about-repo-catalog-title = Community Catalog
about-repo-catalog-desc = Curated Windows app manifests, Starter Packs, and nightly SHA-256 verified SQLite catalog feeds.
about-repo-open-btn = Open Repository

browse-sort-popular = Sort: Popular
browse-sort-az = Sort: A–Z
browse-sort-updated = Sort: Updated
browse-cat-all = All
browse-flt-foss = Open Source
browse-flt-portable = Portable
browse-flt-noadmin = No Admin Needed
browse-flt-verified = Verified
browse-flt-notelemetry = No Telemetry
browse-flt-selfupdate = Self-Updating
browse-flt-raw = All Sources (WinGet)
browse-status-default = Status: Default
browse-status-not-installed = Status: Not Installed
browse-status-installed = Status: Installed
browse-src-curated = Source: Best Match
browse-src-all = Source: All
browse-reset-filters = Reset Filters
browse-select-visible = Select Visible

## Package Sources, Global Dev Tools & GitHub PAT
settings-sources-section = Enabled Package Sources & GitHub Auth
settings-sources-subtitle = Toggle active desktop providers and global developer toolchains, and view live scan health.
settings-dev-tools-heading = Global Developer Tool Providers
settings-dev-tools-scope-note = Global-scope only — Altair never reads or modifies project-local virtualenvs, node_modules, or .config/dotnet-tools.json. Unprivileged by default.
settings-github-pat-heading = GitHub API Authentication (Optional, Recommended)
settings-github-pat-info = Unauthenticated GitHub release checks share 60 requests/hr per IP. Adding a read-only Public-repos Personal Access Token (optional, strongly recommended — zero write scopes needed, stored encrypted in Windows Credential Manager) raises your quota to 5,000 requests/hr.


## Empty States & Contextual Feedback
empty-filtered-title = Nothing matches these filters.
empty-clear-filters-cta = Clear filters
empty-clear-search-cta = Clear search
empty-provider-unavailable-title = This source is currently unavailable.
empty-offline-title = You're offline.
empty-offline-desc = You're offline. We'll reconnect when the network is back.
empty-scan-failed-title = We couldn't complete this scan.
empty-scan-failed-desc = One or more enabled package sources failed to scan. Expand Package source health above or retry scanning before assuming everything is up to date.
empty-scan-failed-cta = Retry scan

loading-initial-title = Getting things ready...
loading-initial-desc = Preparing your apps and package information.
loading-sources-title = Checking your software sources
loading-sources-desc = Looking for available updates across enabled providers.
loading-catalog-title = Refreshing the catalog
loading-catalog-desc = Updating application information and search indexes.
loading-startup-desc = Scanning Windows Registry, Startup folders, Scheduled Tasks, and packaged apps.

empty-queue-status = QUEUE IDLE
empty-queue-idle-title = All quiet on the install front.
empty-queue-idle-desc = No active tasks right now. When you install or update an app, you'll see its progress and command output here.
empty-queue-idle-cta = Explore apps
empty-queue-filtered-title = No tasks match this view.
empty-queue-filtered-desc = No queued or completed tasks match the active status filter.
empty-queue-filtered-cta = Show all tasks

empty-updates-clean-title = You're all caught up.
empty-updates-clean-desc = Your installed apps are looking good. We'll let you know when updates are available.
empty-updates-clean-cta = Check for updates
empty-updates-filtered-desc = Clear the active provider or ecosystem filter to view all available updates.
empty-updates-filtered-cta = Show all providers
empty-updates-queued-title = All pending updates are in Activity Queue
empty-updates-queued-desc = Progress for active downloads and installs is shown in the Activity Queue.
empty-updates-queued-cta = Open Activity Queue
empty-updates-suppressed-title = No actionable updates right now
empty-updates-suppressed-desc = { $count } excluded application(s) or skipped version(s) are hidden from this list.
empty-updates-suppressed-cta = Manage Exclusions ({ $count })

empty-library-title = Your collection starts here.
empty-library-desc = Installed applications will appear here once Altair scans your system.
empty-library-cta = Scan installed apps
empty-library-filtered-desc = Try clearing active Library filters or adjusting your search query.
empty-duplicates-title = No duplicate installations found.
empty-duplicates-filtered-desc = No duplicate groups match your current search filter.
empty-duplicates-desc = Side-by-side runtimes (VC++ Redistributable, .NET SDKs, Python) and Insiders/Canary tracks are excluded automatically to avoid false positives.

empty-discover-title = Great software is just around the corner.
empty-discover-desc = Explore useful applications, discover new tools and build your perfect setup.
empty-discover-cta = Browse apps

empty-browse-title = No luck with that search.
empty-browse-desc = Try another name, package ID or search term. You can also clear some filters.
empty-browse-filtered-desc = No applications matched your active category or attribute filters.

empty-startup-title = A quiet start to Windows.
empty-startup-desc = No startup entries were detected on this system.
empty-startup-filtered-desc = No startup entries were found matching this view.
empty-startup-cta = Rescan startup entries

empty-ignore-overview-title = No apps left behind.
empty-ignore-overview-desc = Applications and skipped versions you exclude from updates will appear here.
empty-ignore-apps-title = No apps are currently ignored.
empty-ignore-apps-filtered-title = No ignored applications match your search.
empty-ignore-apps-desc = Open the overflow menu (…) on any row in Library or Updates and choose 'Ignore Updates' to hide all future updates for that app.
empty-ignore-skipped-title = No skipped versions.
empty-ignore-skipped-filtered-title = No skipped versions match your search.
empty-ignore-skipped-desc = In Updates, open the overflow menu (…) on any pending update and choose 'Skip This Version' to defer a specific release.
empty-ignore-search-desc = Clear or adjust the top search box to view all excluded entries.

empty-logs-title = Nothing to report just yet.
empty-logs-desc = Installs, updates, uninstalls, and settings changes will appear here once recorded.
empty-logs-filtered-desc = No recorded activity log events match the active category or search filter.

empty-backup-title = Your first backup is waiting to be created.
empty-backup-desc = Save a local .toml or .ubundle snapshot of your installed apps and preferences anytime.
empty-backup-cta = Back up now
# Deep Uninstaller & Quarantine
uninst-confirm-cancel = Cancel
uninst-confirm-start = Start Uninstall
uninst-confirm-dry-run = Run Dry-Run Scan
uninst-confirm-force = Scan & Force Remove
uninst-opt-restore-point = Create Windows System Restore Point
uninst-opt-silent-fallback = Uninstall silently (fallback to interactive if needed)
uninst-opt-close-running = Close running app processes automatically
uninst-opt-scan-leftovers = Scan for leftovers after uninstall
uninst-opt-dry-run = Simulate / Dry Run only (no files deleted)
uninst-quarantine-title = Uninstall Safety Backups & Quarantine
uninst-quarantine-restore = Restore
uninst-quarantine-purge = Purge Expired
uninst-audit-program-files = Audit Program Files
nav-recovery = Restore Points
recovery-title = Restore Points & Recovery
recovery-subtitle = Create, inspect, and safely manage Windows System Restore Points alongside Altair uninstall quarantine backups.
recovery-open-rstrui = Open System Restore
recovery-create-title = Create Manual Restore Point
recovery-create-cta = Create Restore Point

# Windows Debloater
nav-debloater = Debloater
debloat-title = Windows Debloater & Privacy
debloat-subtitle = Safely reduce telemetry, ads, AI clutter, and promo apps with live diff previews and instant rollback.

# --- v0.7.0 Localization Expansion ---
common-cancel = Cancel
common-clear = Clear
common-details = Details
common-installed = Installed
common-not-installed = Not Installed
common-selected-count = { $count } selected
discover-browse-all = Browse All Applications
discover-explore-pack = Explore Pack
discover-favorites-title = Your Favorites ({ $count })
discover-favorites-view-all = View all in Browse →
discover-featured-pack-badge = FEATURED STARTER PACK
discover-featured-today-badge = Refreshes daily
discover-featured-today-subtitle = Four curated picks rotated automatically every day
discover-featured-today-title = Featured Today
discover-install-all = Install All ({ $count })
discover-install-selected = Install Selected ({ $count })
discover-save-as-pack = Save as Pack
discover-scanning-banner = Scanning installed Windows apps and checking for updates...
donation-banner-dismiss = Dismiss
donation-banner-donate = Donate
donation-banner-message = Altair is built by a solo developer — free & ad-free. If it saves you time, a small donation helps keep it going!
donation-banner-never = Don't remind me again
palette-apps-header = APPLICATIONS (Curated + Live WinGet)
palette-apps-searching = APPLICATIONS (Searching WinGet live...)
palette-check-updates = Check / Run Updates
palette-density-comfortable = Density: Comfortable
palette-density-compact = Density: Compact
palette-density-spacious = Density: Spacious
palette-favorites = ★ Favorites ({ $count })
palette-footer-hint = Enter: open top match • Alt+Left: back • Esc: close
palette-go-library = Go to Library
palette-ignore-list = Ignore List
palette-open-settings = Open Settings
palette-quick-actions = QUICK ACTIONS
sc-hud-back = Back / Close
sc-hud-close = Close / Back
sc-hud-hold-hint = Hold { $key } to view • Esc to hide
sc-hud-logs = Activity Logs
sc-hud-palette = Command Palette
sc-hud-refresh = Refresh
sc-hud-screens = Switch Screens
sc-hud-search = Focus Search
sc-hud-sidebar = Toggle Sidebar
sc-hud-title = KEYBOARD SHORTCUTS
settings-btn-copy-diag = Copy Diagnostics
settings-btn-open-logs-folder = Open Logs Folder
settings-donation-disable-hint = Off by default so Altair shows a polite solo-dev support reminder every 15 days. Turn on to hide it permanently.
settings-donation-disable-label = Don't remind me to donate again
settings-logs-privacy-badge = On-Device Only
settings-logs-privacy-desc = All Activity Logs, Queue output, and Local Diagnostics stay strictly on your PC and are never sent anywhere automatically. Auto-pruning (default: 15 days for Activity Logs, 14 days for Diagnostics) keeps disk usage small while preserving multi-day context.
settings-logs-privacy-title = 100% Local Privacy & Issue Reporting
settings-nav-shortcuts-desc = Built-in screen shortcuts follow your sidebar order. Hold your shortcut overlay key anytime to reveal keycaps directly on the UI:
settings-nav-shortcuts-section = Screen Navigation Shortcuts
settings-shortcut-back = Navigate Back
settings-shortcut-overlay-custom = Set Custom Key
settings-shortcut-overlay-desc = Hold this key (default: Ctrl) to reveal shortcut badges directly on the sidebar, titlebar, and a quick-reference bar.
settings-shortcut-overlay-key = Hold Key:
settings-shortcut-overlay-press = Press any key... (Esc cancel)
settings-shortcut-overlay-section = On-Screen Shortcut Hints
settings-support-section = Support & Reminders
support-card-all-cta = View All GitHub Issues
support-card-all-desc = Check existing discussions, known issues, and active roadmap fixes on GitHub before posting.
support-card-all-title = Browse Open Issues
support-card-app-cta = Submit App Suggestion
support-card-app-desc = Recommend an awesome free/open-source Windows app or utility for Altair's curated catalog.
support-card-app-title = Suggest a Curated App
support-card-bug-cta = Open Bug Report Form
support-card-bug-desc = Report crashes, WinGet/Scoop parsing errors, UI glitches, or startup issues using the Bug Report template.
support-card-bug-title = Report a Bug / Issue
support-card-feat-cta = Open Feature Request Form
support-card-feat-desc = Propose new storefront features, keyboard workflows, package manager options, or Starter Pack improvements.
support-card-feat-title = Request a Feature
support-header-badge = GITHUB ISSUES • COMMUNITY SUPPORT
about-contributors-heading = Community Contributors
about-contributors-subtitle = Thank you to everyone who helps improve Altair App Store through code, translations, and curation.
about-contributors-empty = Be the first to appear here! Open a PR for a bug fix, app curation, or translation on GitHub.
about-contributors-cta = Contribute
settings-language-tooltip = Choose Altair interface language
settings-language-open-tooltip = Open local .ftl folder to test custom community translations without rebuilding
settings-language-reload-tooltip = Re-scan embedded and local .ftl translation files
settings-language-contribute-hint = Want to help translate Altair into your language or refine a translation? Contributions are warmly welcome on GitHub!
about-sha256-verified = SHA-256 Verified Releases
about-github-release = GitHub Release
self-upd-checking = Checking GitHub...
self-upd-available = Update { $tag } available
self-upd-download = Download { $tag }
self-upd-scoop-restart = Update via Scoop & Restart
self-upd-up-to-date = Up to Date
self-upd-check = Check for Updates
