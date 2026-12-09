# Altair App Store — Canonical English (US) Localization
#
# Translators:
# 1. Copy this directory (`assets/locales/en-US/main.ftl`) to `assets/locales/<bcp47>/main.ftl` (for example `de-DE`, `es-ES`, `fr-FR`, `ja-JP`, `pt-BR`).
# 2. Keep message keys on the left side of `=` and placeholders like `{ $count }` unchanged.
# 3. Missing keys automatically fall back to English (en-US).

## Navigation & Shell
nav-section-store = Store
nav-section-manage = Manage
nav-section-app = App
nav-discover = Discover
nav-browse = Browse
nav-packs = Starter Packs
nav-library = Library
nav-updates = Updates
nav-queue = Activity Queue
nav-startup = Startup Apps
nav-logs = Audit Logs
nav-settings = Settings
nav-support = Support
nav-sponsor = Sponsor
nav-changelog = What's New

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
settings-tab-shortcuts = Shortcuts
settings-language-section = Language & Localization
settings-language-label = Display Language
settings-language-auto = System Auto ({ $resolved })
settings-language-hint = Uses Fluent (.ftl) translations with automatic English fallback. Drop custom .ftl files into %LocalAppData% to preview without rebuilding.
settings-language-open-folder = Open Locales Folder
settings-language-reload = Reload Translations
