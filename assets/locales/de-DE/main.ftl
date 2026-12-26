# Altair App Store — Deutsche Übersetzung (de-DE)

## Navigation & Shell
nav-section-store = Store
nav-section-manage = Verwalten
nav-section-system = System
nav-section-app = Anwendung
nav-discover = Entdecken
nav-browse = Stöbern
nav-packs = Starter-Pakete
nav-library = Bibliothek
nav-updates = Updates
nav-queue = Aktivitätswarteschlange
nav-startup = Autostart-Apps
nav-logs = Aktivitätsprotokoll
nav-settings = Einstellungen
nav-support = Support
nav-about = Über Altair

## TitleBar & Common Actions
tb-search-placeholder = Apps, Tools oder WinGet-IDs suchen...
tb-commands = Befehle ({ $shortcut })
tb-sponsor = Unterstützen
tb-star-github = Stern auf GitHub
tb-whats-new = Neuigkeiten
tb-check-updates = Nach Updates suchen
action-get = Laden
action-install = Installieren
action-update = Aktualisieren
action-installed = Installiert
action-uninstall = Deinstallieren
action-details = Details
action-launch = Starten
action-cancel = Abbrechen
action-retry = Wiederholen
action-retry-admin = Als Admin wiederholen
action-pin = Anheften
action-unpin = Lösen
action-ignore = Ignorieren
action-unignore = Nicht mehr ignorieren
action-refresh = Aktualisieren
action-save = Speichern
action-clear = Leeren
action-select-all = Alle auswählen
action-select-visible = Sichtbare auswählen
action-install-selected = Auswahl installieren ({ $count })
action-update-selected = Auswahl aktualisieren ({ $count })
action-ignore-selected = Auswahl ignorieren ({ $count })
action-add-to-pack = In Paket speichern

## Discover & Browse
discover-stats = { $curated } kuratierte Apps • { $installed } auf diesem PC installiert
discover-updates-pill = { $count } Update(s) bereit
browse-title-all = Alle Anwendungen
browse-summary = { $matched } passende Apps ({ $curated } kuratiert • { $total } indiziert)
browse-rescan = Neu scannen
browse-sync-index = WinGet-Index synchronisieren

## Updates
updates-all-up-to-date = Alle Apps sind aktuell
updates-available-heading = { $count } Update(s) verfügbar
updates-subtitle = Respektiert angeheftete Versionen, ignorierte Pakete, übersprungene Versionen und selbstaktualisierende Apps.
updates-check-now = Jetzt prüfen
updates-checking = Wird geprüft...
updates-update-all = Alle aktualisieren ({ $count })

## Settings
settings-title = Einstellungen
settings-subtitle = Erscheinungsbild, Update-Richtlinien, Installationsstandards, Sprache und Tastenkürzel anpassen.
settings-tab-general = Allgemein & Tray
settings-tab-appearance = Erscheinungsbild
settings-tab-updates = Updates & Schutz
settings-tab-packages = Pakete & Hooks
settings-tab-logs = Protokolle & Warteschlange
settings-tab-backup = Sicherung
settings-tab-ignore = Ignorierliste
settings-tab-shortcuts = Tastenkürzel
settings-language-section = Sprache & Lokalisierung
settings-language-label = Anzeigesprache
settings-language-auto = Systemautomatisch ({ $resolved })
settings-language-hint = Verwendet Fluent-Übersetzungen (.ftl) mit englischem Fallback. Eigene .ftl-Dateien in %LocalAppData% werden ohne Neubau geladen.
settings-language-open-folder = Sprachordner öffnen
settings-language-reload = Übersetzungen neu laden


## Bibliothek
library-title = Installierte Bibliothek
library-summary = { $shown } angezeigt ({ $total } insgesamt unter Windows erkannt)
library-rescan = Bestand aktualisieren
library-rescanning = Wird aktualisiert...
library-export-bundle = Paket exportieren
library-show-all = Alle anzeigen ({ $count })
library-collapse = Auf Top 150 reduzieren
library-cleanup-title = Bereinigungsassistent — { $count } Restordner für { $app } ({ $mb } MB gesamt)

## Aktivitätswarteschlange
queue-title = Aktivitätswarteschlange & Protokolle
queue-subtitle = Live-Paketvorgänge, angehefteter Terminal-Stream und automatisches Bereinigen.
queue-empty = Die Warteschlange ist leer. Installiere oder aktualisiere eine App, um hier den Live-Fortschritt zu verfolgen.
queue-clear-completed = Abgeschlossene leeren
queue-copy-diag = Diagnose kopieren
queue-terminal-title = LIVE-TERMINALAUSGABE

## Autostart-Apps
startup-title = Windows-Autostart-Apps
startup-rescan = Autostart neu scannen

## Prüfprotokolle
logs-title = Aktivitätsprotokoll & Verlauf
logs-export = Protokoll exportieren
logs-clear = Verlauf leeren
logs-empty = Keine Aktivitäten für den gewählten Filter gefunden.

## Pakete, Support & Neuigkeiten
packs-title = Starter-Pakete & Eigene Bundles
packs-subtitle = Erstelle eigene App-Pakete, teile .toml-Dateien oder installiere alles mit einem Klick.
support-title = Hilfe, Probleme & Funktionswünsche
support-subtitle = Fehler gefunden oder eine Idee für Altair? Öffne direkt ein Ticket auf GitHub – jede Meldung hilft weiter.
changelog-title = Altair Self-Update & Änderungsprotokoll

## Über-Ansicht
about-subtitle = Open-Source-Windows-App-Store in reinem Rust mit GPUI entwickelt von
about-free-forever = Alle Kernfunktionen bleiben dauerhaft kostenlos — keine Bezahlschranken und null Telemetrie.
about-tile-build = Build & Laufzeit
about-tile-license = Lizenz & Datenschutz
about-tile-catalog = Katalog & Sicherheit
about-tile-help = Hilfe & Feedback
about-changelog-heading = Versionsverlauf & Neuigkeiten
about-libs-heading = Verwendete Bibliotheken & SDKs
about-libs-subtitle = Open-Source-Rust-Crates, native Windows-APIs und Paket-Tools hinter dem Altair App Store.
about-expand = Ausklappen
about-collapse = Einklappen

## Erweiterte Einstellungen
settings-stored-at = Gespeichert unter { $path }
settings-stored-portable = Gespeichert unter { $path } (Portabler Modus)
settings-profile-debug = Profil: Debug (Isoliert)
settings-profile-release = Profil: Release
settings-help-translate = Beim Übersetzen helfen
settings-startup-section = Autostart, Infoleiste & Benachrichtigungen
settings-autostart = Altair bei Windows-Anmeldung automatisch starten
settings-startup-mode = Startmodus
settings-start-window = Im Fenster starten
settings-start-tray = Minimiert in der Infoleiste starten
settings-close-tray = Beim Schließen in die Infoleiste minimieren
settings-tray-dots = Statuspunkte auf dem Infoleistensymbol anzeigen
settings-enable-desktop-notifications = Desktop-Benachrichtigungen aktivieren
settings-enable-inapp-notifications = In-App-Benachrichtigungen aktivieren
settings-toast-placement = Toast-Position
settings-toast-duration = Toast-Dauer
settings-banner-timer = Banner-Timer
settings-manual-only = Nur manuell
settings-startup-registered = Windows-Autostart: Aktiv
settings-startup-not-registered = Windows-Autostart: Nicht registriert
settings-priv-admin = Rechte: Administrator (UIPI aktiv)
settings-priv-user = Rechte: Standardbenutzer
settings-relaunch-admin = Als Admin neu starten
settings-test-notification = Testbenachrichtigung
settings-hide-tray = In Tray ausblenden
settings-quit-altair = Altair beenden
settings-storefront-section = Katalog & Startseiten-Anzeige
settings-show-installed-discover = Installierte Apps unter Entdecken anzeigen
settings-show-installed-browse = Installierte Apps unter Stöbern anzeigen
settings-skip-self-updaters = Selbstaktualisierende Apps bei Updates überspringen (Discord, VS Code, Chrome)
settings-check-edge-updates = Microsoft Edge-Updates über WinGet prüfen (bei vorinstalliertem Edge nicht empfohlen)
settings-appearance-section = Erscheinungsbild, Farben & Bewegung
settings-themes-label = Integrierte & eigene .toml-Designs
settings-import-theme = .toml-Design importieren
settings-backdrop-label = Fensterhintergrund
settings-backdrop-mica = Mica (Win11)
settings-backdrop-acrylic = Acryl
settings-backdrop-solid = Einfarbig
settings-density-label = Kartendichte
settings-density-compact = Kompakt
settings-density-comfortable = Komfortabel
settings-density-spacious = Großzügig
settings-search-width-label = Obere Suchleiste
settings-font-scale-label = Schriftgröße
settings-accent-label = Akzentfarbe
settings-accent-default = Theme-Standard
settings-accent-apply = Hex anwenden
settings-reduced-motion = Reduzierte Bewegung (Übergänge deaktivieren)
settings-os-motion = Windows-Einstellung für Animationseffekte beachten
settings-sync-win-accent = Akzentfarbe mit Windows-Design abgleichen
settings-fetch-icons = Echte App-Symbole automatisch laden & zwischenspeichern
settings-fetch-shots = Screenshots in der Detailansicht automatisch laden
settings-updates-section = Auto-Updates, Zeitplan & Schutzregeln
settings-auto-update-detect = Apps sofort automatisch aktualisieren, sobald Updates erkannt werden
settings-update-policy-label = Update-Richtlinie
settings-policy-manual = Nur manuell
settings-policy-notify = Benachrichtigen
settings-policy-silent = Stilles Auto-Update
settings-check-schedule-label = Prüfintervall
settings-bg-scheduler = Windows-Aufgabenplanung für Hintergrundprüfungen aktivieren (auch im geschlossenen Zustand)
settings-self-update-label = Altair-Selbstupdate
settings-btn-check-altair = Auf Altair-Update prüfen
settings-guard-gaming = Updates bei Spielen / Vollbild-Apps pausieren
settings-guard-metered = Bei getakteten WLAN- / Hotspot-Verbindungen pausieren
settings-guard-battery = Im Energiesparmodus (<30%) pausieren
settings-guard-quiet = Ruhezeit ({ $start }–{ $end })
settings-quiet-window-label = Ruhezeitfenster
settings-auto-elevate = Admin-Pakete automatisch per UAC erhöhen (Einzel- & Stapel-UAC)
settings-recheck-now = Jetzt neu prüfen
settings-ignored-section = Ignorierte Updates & übersprungene Versionen
settings-providers-deps-section = Quellen, Anbieterstatus & Systemabhängigkeiten
settings-providers-deps-subtitle = Paketquellen aktivieren, Live-Scanstatus prüfen, Tool-Ordner öffnen und WinGet, PowerShell, Scoop, Chocolatey sowie Git verwalten.
settings-btn-rescan-inventory = Inventar neu scannen
settings-btn-repair-winget = WinGet-Quellen reparieren
settings-btn-repairing = Repariere...
settings-btn-sync-pins = WinGet-Pins abgleichen
settings-btn-syncing = Gleiche ab...
settings-btn-check-deps = Abhängigkeiten prüfen
settings-btn-checking = Prüfe...
settings-source-github = Direkte GitHub-Releases (Versionshinweise & Indie-FOSS)
settings-install-defaults-section = Installationsstandards & Speicher
settings-network-catalog-section = Netzwerk & Katalogquellen
settings-hooks-workbench-section = PowerShell-Hooks & Ausführung
settings-scope-label = Standardbereich
settings-scope-user = Benutzer (möglichst ohne UAC)
settings-scope-machine = Systemweit (Alle Benutzer)
settings-arch-label = Architektur
settings-arch-auto = Auto
settings-prefer-scoop = Portable Builds (Scoop) bevorzugen, falls verfügbar
settings-no-desktop-lnk = Nach der Installation keine Desktop-Verknüpfungen anlegen
settings-no-startmenu-lnk = Nach der Installation keine Startmenü-Verknüpfungen anlegen
settings-interactive-installs = Installer standardmäßig interaktiv ausführen
settings-skip-hash = SHA-256-Prüfsumme bei eigenen/direkten Paketen überspringen
settings-clean-uninstall = Nach Deinstallation auf verbleibende Reste prüfen
settings-parallel-queue-label = Parallele Aufgaben
settings-btn-clear-cache = Cache leeren
settings-cache-limit-label = Cache-Limit
settings-proxy-label = HTTP-Proxy-URL
settings-btn-apply-proxy = Proxy anwenden
settings-catalog-url-label = Katalog-Feed-URL
settings-btn-check-catalog = Katalog-Updates prüfen
settings-prefer-pwsh7 = PowerShell 7 (pwsh.exe) für Admin-Runner & Hooks bevorzugen
settings-auto-sync-catalog = Externen Remote-Katalog (altair-catalog) beim Start abgleichen
settings-enable-hooks = Vor-/Nach-Installations-PowerShell-Hooks aktivieren
settings-btn-save-hooks = Hooks speichern
settings-queue-section = Warteschlangen-Terminal & Automatisches Bereinigen
settings-always-show-terminal = Terminalausgabe in der Aktivitätswarteschlange immer anzeigen
settings-queue-autoremove-desc = Entfernt ältere erledigte Aufgaben aus der Warteschlange; das Aktivitätsprotokoll bleibt vollständig erhalten.
settings-auto-remove-label = Entfernen nach
settings-removal-scope-label = Bereinigungsumfang
settings-btn-clear-queue-now = Erledigte jetzt leeren
settings-audit-section = Dauerhaftes Aktivitätsprotokoll
settings-audit-summary = Derzeit { $count } Einträge gespeichert unter { $path } (erfasst Änderungen, Installationen, Updates, Deinstallationen und Fehler).
settings-btn-open-logs-page = Aktivitätsprotokoll öffnen
settings-btn-export-audit = Aktivitätslog exportieren
settings-btn-clear-audit = Aktivitätsverlauf leeren
settings-shortcuts-section = Tastenkürzel
settings-shortcuts-hint = Auf „Neu belegen“ klicken und Kombination drücken (z. B. Ctrl+B). Standard: Ctrl+1–Ctrl+9, Ctrl+0, Ctrl+L wechseln Ansichten, Esc zurück, F5 aktualisieren.
settings-shortcut-sidebar = Seitenleiste ein-/ausblenden
settings-shortcut-refresh = Inventar & Updates manuell prüfen
settings-shortcut-palette = Befehlspalette öffnen
settings-shortcut-search = Globale Suche fokussieren
settings-btn-reset-shortcuts = Tastenkürzel zurücksetzen
settings-cli-section = Headless-CLI & Automatisierung
settings-btn-add-path = Zu Windows-PATH hinzufügen
settings-btn-remove-path = Aus PATH entfernen
settings-btn-copy = Kopieren

logs-subtitle = { $count } gespeicherte Aktivität(en) — Verlauf für Installationen, Updates und Einstellungen (getrennt von Warteschlangen- & Diagnose-Logs).
support-activity-logs-title = Aktivitätsprotokoll
support-activity-logs-desc = Dauerhafter Verlauf über App-Installationen, Updates, Deinstallationen, Einstellungsänderungen und Fehler (getrennt von Live-Terminalausgaben und Absturzdiagnosen).
support-activity-logs-open = Aktivitätsprotokoll öffnen
about-tile-help-sub = Probleme, Aktivitätslogs & Diagnose
settings-btn-open-folder = Ordner öffnen
settings-audit-retention-label = Logs automatisch löschen
support-faq-title = Häufig gestellte Fragen (FAQ)
support-faq-subtitle = Schnelle Antworten zu SmartScreen, Admin-Rechten, GitHub Releases, nicht verwalteten Apps und sauberer Deinstallation.
about-repos-heading = Zugehörige Repositories
about-repos-subtitle = Offizielle Website und Community-Katalog-Repositories rund um den Altair App Store.
about-repo-website-title = Altair Website
about-repo-website-desc = Offizielles Astro-Downloadportal, CLI-Dokumentation und Release-Changelog (altair.gerstudio.com).
about-repo-catalog-title = Community-Katalog
about-repo-catalog-desc = Kuratierte Windows-App-Manifeste, Starter-Pakete und nächtlich per SHA-256 geprüfte SQLite-Katalogfeeds.
about-repo-open-btn = Repository öffnen

browse-sort-popular = Sortierung: Beliebt
browse-sort-az = Sortierung: A–Z
browse-sort-updated = Sortierung: Aktuell
browse-cat-all = Alle
browse-flt-foss = Open Source
browse-flt-portable = Portabel
browse-flt-noadmin = Ohne Adminrechte
browse-flt-verified = Verifiziert
browse-flt-notelemetry = Keine Telemetrie
browse-flt-selfupdate = Auto-Update
browse-flt-raw = Alle Quellen (WinGet)
browse-status-default = Status: Standard
browse-status-not-installed = Status: Nicht installiert
browse-status-installed = Status: Installiert
browse-src-curated = Quelle: Empfohlen
browse-src-all = Quelle: Alle
browse-reset-filters = Filter zurücksetzen
browse-select-visible = Sichtbare wählen

## Paketquellen, Globale Dev-Tools & GitHub PAT
settings-sources-section = Aktivierte Paketquellen & GitHub-Auth
settings-sources-subtitle = Aktive Desktop-Quellen sowie globale Entwickler-Toolchains ein-/ausschalten und Scan-Status prüfen.
settings-dev-tools-heading = Globale Entwickler-Tool-Quellen
settings-dev-tools-scope-note = Nur globaler Benutzerbereich — Altair liest oder ändert niemals lokale Virtualenvs, node_modules oder .config/dotnet-tools.json. Standardmäßig ohne Adminrechte.
settings-github-pat-heading = GitHub-API-Authentifizierung (Optional, empfohlen)
settings-github-pat-info = Nicht authentifizierte GitHub-Abfragen teilen sich 60 Anfragen/Std. pro IP. Ein schreibgeschützter Public-Repos-PAT (optional, aber dringend empfohlen — verschlüsselt im Windows-Tresor) erhöht das Limit auf 5.000 Anfragen/Std.


## Empty States & Contextual Feedback
empty-filtered-title = Nichts passt zu diesen Filtern.
empty-clear-filters-cta = Filter zurücksetzen
empty-clear-search-cta = Suche leeren
empty-provider-unavailable-title = Diese Quelle ist derzeit nicht verfügbar.
empty-offline-title = Sie sind offline.
empty-offline-desc = Sie sind offline. Wir verbinden uns erneut, sobald das Netzwerk wieder verfügbar ist.
empty-scan-failed-title = Dieser Scan konnte nicht abgeschlossen werden.
empty-scan-failed-desc = Mindestens eine aktivierte Paketquelle konnte nicht gescannt werden. Prüfen Sie oben den Paketquellen-Status oder wiederholen Sie den Scan.
empty-scan-failed-cta = Scan wiederholen

loading-initial-title = Alles wird vorbereitet...
loading-initial-desc = Ihre Apps und Paketinformationen werden geladen.
loading-sources-title = Softwarequellen werden geprüft
loading-sources-desc = Suche nach verfügbaren Updates über aktivierte Anbieter.
loading-catalog-title = Katalog wird aktualisiert
loading-catalog-desc = Anwendungsinformationen und Suchindizes werden aktualisiert.
loading-startup-desc = Durchsuchen von Registry, Autostart-Ordnern, geplanten Aufgaben und Paket-Apps.

empty-queue-status = WARTESCHLANGE LEER
empty-queue-idle-title = Alles ruhig an der Installationsfront.
empty-queue-idle-desc = Derzeit keine aktiven Aufgaben. Wenn Sie eine App installieren oder aktualisieren, sehen Sie hier Fortschritt und Befehlsausgabe.
empty-queue-idle-cta = Apps entdecken
empty-queue-filtered-title = Keine Aufgaben passen zu dieser Ansicht.
empty-queue-filtered-desc = Keine Aufgaben entsprechen dem aktiven Statusfilter.
empty-queue-filtered-cta = Alle Aufgaben anzeigen

empty-updates-clean-title = Sie sind auf dem neuesten Stand.
empty-updates-clean-desc = Ihre installierten Apps sehen gut aus. Wir benachrichtigen Sie, sobald Updates verfügbar sind.
empty-updates-clean-cta = Nach Updates suchen
empty-updates-filtered-desc = Löschen Sie den aktiven Anbieter- oder Ökosystem-Filter, um alle verfügbaren Updates anzuzeigen.
empty-updates-filtered-cta = Alle Anbieter anzeigen
empty-updates-queued-title = Alle ausstehenden Updates sind in der Aktivitätswarteschlange
empty-updates-queued-desc = Der Fortschritt aktiver Downloads und Installationen wird in der Aktivitätswarteschlange angezeigt.
empty-updates-queued-cta = Aktivitätswarteschlange öffnen
empty-updates-suppressed-title = Derzeit keine anstehenden Updates
empty-updates-suppressed-desc = { $count } ausgeschlossene Anwendung(en) oder übersprungene Version(en) sind in dieser Liste ausgeblendet.
empty-updates-suppressed-cta = Ausschlüsse verwalten ({ $count })

empty-library-title = Ihre Sammlung beginnt hier.
empty-library-desc = Installierte Anwendungen erscheinen hier, sobald Altair Ihr System gescannt hat.
empty-library-cta = Installierte Apps scannen
empty-library-filtered-desc = Versuchen Sie, aktive Bibliotheksfilter zurückzusetzen oder den Suchbegriff anzupassen.
empty-duplicates-title = Keine doppelten Installationen gefunden.
empty-duplicates-filtered-desc = Keine Duplikatgruppen entsprechen Ihrem aktuellen Suchfilter.
empty-duplicates-desc = Parallele Laufzeiten (VC++ Redistributable, .NET SDKs, Python) sowie Insiders/Canary-Kanäle werden automatisch ausgeschlossen.

empty-discover-title = Großartige Software wartet schon auf Sie.
empty-discover-desc = Entdecken Sie nützliche Anwendungen, finden Sie neue Tools und stellen Sie Ihr ideales Setup zusammen.
empty-discover-cta = Apps durchsuchen

empty-browse-title = Kein Treffer für diese Suche.
empty-browse-desc = Versuchen Sie einen anderen Namen, eine Paket-ID oder einen Suchbegriff. Sie können auch Filter zurücksetzen.
empty-browse-filtered-desc = Keine Anwendungen entsprechen Ihren aktiven Kategorie- oder Attributfiltern.

empty-startup-title = Ein ruhiger Start in Windows.
empty-startup-desc = Auf diesem System wurden keine Autostart-Einträge gefunden.
empty-startup-filtered-desc = Keine Autostart-Einträge für diese Ansicht gefunden.
empty-startup-cta = Autostart neu scannen

empty-ignore-overview-title = Keine App zurückgelassen.
empty-ignore-overview-desc = Anwendungen und übersprungene Versionen, die Sie von Updates ausschließen, erscheinen hier.
empty-ignore-apps-title = Derzeit sind keine Apps ignoriert.
empty-ignore-apps-filtered-title = Keine ignorierten Apps passen zu Ihrer Suche.
empty-ignore-apps-desc = Öffnen Sie das Menü (…) in Bibliothek oder Updates und wählen Sie „Updates ignorieren“, um künftige Updates für diese App auszublenden.
empty-ignore-skipped-title = Keine übersprungenen Versionen.
empty-ignore-skipped-filtered-title = Keine übersprungenen Versionen passen zu Ihrer Suche.
empty-ignore-skipped-desc = Öffnen Sie in Updates das Menü (…) eines Updates und wählen Sie „Diese Version überspringen“, um ein Release zurückzustellen.
empty-ignore-search-desc = Leeren oder ändern Sie die Suchleiste oben, um alle Ausschlüsse anzuzeigen.

empty-logs-title = Noch nichts zu berichten.
empty-logs-desc = Installationen, Updates, Deinstallationen und Einstellungsänderungen werden hier protokolliert.
empty-logs-filtered-desc = Keine protokollierten Ereignisse entsprechen dem aktiven Filter oder Suchbegriff.

empty-backup-title = Ihr erstes Backup wartet darauf, erstellt zu werden.
empty-backup-desc = Speichern Sie jederzeit eine lokale .toml- oder .ubundle-Sicherung Ihrer installierten Apps und Einstellungen.
empty-backup-cta = Jetzt sichern
# Deep Uninstaller & Quarantine
uninst-confirm-cancel = Abbrechen
uninst-confirm-start = Deinstallation starten
uninst-confirm-dry-run = Testlauf starten
uninst-confirm-force = Scannen & erzwingen
uninst-opt-restore-point = Windows-Wiederherstellungspunkt erstellen
uninst-opt-silent-fallback = Still deinstallieren (bei Bedarf interaktiv fortfahren)
uninst-opt-close-running = Laufende App-Prozesse automatisch schließen
uninst-opt-scan-leftovers = Nach der Deinstallation nach Resten suchen
uninst-opt-dry-run = Nur simulieren / Testlauf (keine Dateien löschen)
uninst-quarantine-title = Deinstallations-Sicherungen & Quarantäne
uninst-quarantine-restore = Wiederherstellen
uninst-quarantine-purge = Abgelaufene löschen
uninst-audit-program-files = Programme-Ordner prüfen
nav-recovery = Wiederherstellungspunkte
recovery-title = Wiederherstellungspunkte & Rettung
recovery-subtitle = Erstellen, prüfen und verwalten Sie Windows-Systemwiederherstellungspunkte sowie Altair-Quarantänesicherungen.
recovery-open-rstrui = Systemwiederherstellung öffnen
recovery-create-title = Manuellen Wiederherstellungspunkt erstellen
recovery-create-cta = Punkt erstellen

# Windows Debloater
nav-debloater = Debloater
debloat-title = Windows-Debloater & Datenschutz
debloat-subtitle = Reduzieren Sie Telemetrie, Werbung, KI-Ballast und Promo-Apps sicher mit Live-Diff-Vorschau und Rollback.

# --- v0.7.0 Localization Expansion ---
common-cancel = Abbrechen
common-clear = Leeren
common-details = Details
common-installed = Installiert
common-not-installed = Nicht installiert
common-selected-count = { $count } ausgewählt
discover-browse-all = Alle Apps durchsuchen
discover-explore-pack = Paket ansehen
discover-favorites-title = Deine Favoriten ({ $count })
discover-favorites-view-all = Alle in Durchsuchen →
discover-featured-pack-badge = EMPFOHLENES STARTER-PAKET
discover-featured-today-badge = Täglich neu
discover-featured-today-subtitle = Vier kuratierte Empfehlungen, die jeden Tag wechseln
discover-featured-today-title = Heute empfohlen
discover-install-all = Alle installieren ({ $count })
discover-install-selected = Auswahl installieren ({ $count })
discover-save-as-pack = Als Paket speichern
discover-scanning-banner = Installierte Windows-Apps werden gescannt und auf Updates geprüft...
donation-banner-dismiss = Schließen
donation-banner-donate = Spenden
donation-banner-message = Altair wird von einem Solo-Entwickler gebaut — kostenlos & werbefrei. Wenn dir die App Zeit spart, hilft eine kleine Spende weiter!
donation-banner-never = Nicht mehr erinnern
palette-apps-header = APPS (Kuratiert + Live WinGet)
palette-apps-searching = APPS (WinGet-Live-Suche...)
palette-check-updates = Updates prüfen / starten
palette-density-comfortable = Dichte: Komfortabel
palette-density-compact = Dichte: Kompakt
palette-density-spacious = Dichte: Großzügig
palette-favorites = ★ Favoriten ({ $count })
palette-footer-hint = Enter: Top-Treffer öffnen • Alt+Links: zurück • Esc: schließen
palette-go-library = Zur Bibliothek
palette-ignore-list = Ignorierliste
palette-open-settings = Einstellungen öffnen
palette-quick-actions = SCHNELLAKTIONEN
sc-hud-back = Zurück / Schließen
sc-hud-close = Schließen / Zurück
sc-hud-hold-hint = { $key } gedrückt halten • Esc zum Ausblenden
sc-hud-logs = Aktivitätsprotokoll
sc-hud-palette = Befehlspalette
sc-hud-refresh = Aktualisieren
sc-hud-screens = Ansichten wechseln
sc-hud-search = Suche fokussieren
sc-hud-sidebar = Seitenleiste umschalten
sc-hud-title = TASTENKÜRZEL
settings-btn-copy-diag = Diagnose kopieren
settings-btn-open-logs-folder = Protokollordner öffnen
settings-donation-disable-hint = Standardmäßig aus, damit Altair alle 15 Tage höflich an die Solo-Entwicklung erinnert. Aktivieren, um die Erinnerung dauerhaft auszublenden.
settings-donation-disable-label = Nicht mehr an Spenden erinnern
settings-logs-privacy-badge = Nur lokal
settings-logs-privacy-desc = Alle Aktivitätsprotokolle, Warteschlangen-Ausgaben und Diagnosedaten bleiben ausschließlich auf deinem PC und werden niemals automatisch versendet. Automatisches Bereinigen (Standard: 15 Tage / 14 Tage) hält den Speicherverbrauch klein.
settings-logs-privacy-title = 100 % lokaler Datenschutz & Fehlerberichte
settings-nav-shortcuts-desc = Integrierte Tastenkürzel folgen deiner Seitenleiste. Halte die Overlay-Taste gedrückt, um die Hinweise direkt in der Oberfläche anzuzeigen:
settings-nav-shortcuts-section = Navigations-Tastenkürzel
settings-shortcut-back = Zurück navigieren
settings-shortcut-overlay-custom = Eigene Taste
settings-shortcut-overlay-desc = Halte diese Taste (Standard: Strg) gedrückt, um Tastenkürzel direkt in der Seitenleiste, Titelleiste und einer Kurzübersicht anzuzeigen.
settings-shortcut-overlay-key = Haltetaste:
settings-shortcut-overlay-press = Taste drücken... (Esc Abbruch)
settings-shortcut-overlay-section = Tastenkürzel-Hinweise auf dem Bildschirm
settings-support-section = Unterstützung & Erinnerungen
support-card-all-cta = Alle GitHub-Issues ansehen
support-card-all-desc = Prüfe bestehende Diskussionen, bekannte Probleme und geplante Fixes auf GitHub.
support-card-all-title = Offene Issues durchsuchen
support-card-app-cta = App-Vorschlag einreichen
support-card-app-desc = Empfehle eine großartige kostenlose/Open-Source-Windows-App für den Altair-Katalog.
support-card-app-title = Kuratierte App vorschlagen
support-card-bug-cta = Fehlerbericht öffnen
support-card-bug-desc = Melde Abstürze, WinGet-/Scoop-Fehler, UI-Probleme oder Startfehler über die Vorlage.
support-card-bug-title = Fehler / Problem melden
support-card-feat-cta = Funktionswunsch öffnen
support-card-feat-desc = Schlage neue Storefront-Features, Tastatur-Workflows oder Starter-Pakete vor.
support-card-feat-title = Funktion wünschen
support-header-badge = GITHUB-ISSUES • COMMUNITY-SUPPORT
about-contributors-heading = Community-Mitwirkende
about-contributors-subtitle = Vielen Dank an alle, die den Altair App Store durch Code, Übersetzungen und Kuration verbessern.
about-contributors-empty = Sei die erste Person hier! Erstelle einen PR für einen Bugfix, eine App-Kuration oder eine Übersetzung auf GitHub.
about-contributors-cta = Mitwirken
