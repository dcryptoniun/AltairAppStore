<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store Icon" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Ein schneller, nativer Windows-App-Store und Paketmanager, entwickelt mit Rust und GPUI.</strong></p>
  <p>Entdecke, installiere, aktualisiere, organisiere und sichere Desktop-Apps sowie globale Entwicklertools in einer einzigen GPU-beschleunigten Anwendung — ohne Electron, ohne WebView2, ohne Telemetrie.</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Neuestes Release herunterladen" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Altair-Website" /></a>
  </p>
  <p>
    <a href="https://github.com/sponsors/dcryptoniun"><img src="https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub" /></a>
    <a href="https://buymeacoffee.com/mayankmeena"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee" /></a>
  </p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dcryptoniun/AltairAppStore/ci.yml?branch=main&label=CI" alt="CI-Status" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases"><img src="https://img.shields.io/github/downloads/dcryptoniun/AltairAppStore/total?label=downloads&color=6366f1" alt="Downloads gesamt" /></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img src="https://img.shields.io/sourceforge/dt/altairappstore.svg" alt="Download AltairAppStore" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/stargazers"><img src="https://img.shields.io/github/stars/dcryptoniun/AltairAppStore?label=stars&color=f59e0b" alt="GitHub-Sterne" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 und 11" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange" alt="Entwickelt mit Rust und GPUI" />
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue" alt="MIT- und Apache-2.0-Lizenz" /></a>
    <a href="https://rustyard.store/apps/altair/"><img src="https://rustyard.store/badge.svg" alt="Auf Rustyard gelistet" /></a>
  </p>
  <p>
    <a href="https://www.producthunt.com/products/altair-app-store?embed=true&amp;utm_source=badge-featured&amp;utm_medium=badge&amp;utm_campaign=badge-altair-app-store" target="_blank" rel="noopener noreferrer"><img alt="Altair App Store - Native Windows App Store in Pure Rust | Product Hunt" width="250" height="54" src="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1388975&amp;theme=light&amp;t=1798546574707"></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img alt="Download AltairAppStore" src="https://a.fsdn.com/con/app/sf-download-button" /></a>
  </p>
  <p>
    <a href="README.uk-UA.md">Українська</a> ·
    <a href="README.md">English</a> ·
    <strong>Deutsch</strong> ·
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
  <img src="screenshots/home.png" alt="Altair Discover-Startbildschirm mit kuratierten Windows-Apps und Starter-Paketen" width="880" />
</p>

| Durchsuchen & Suche | Starter-Pakete |
| :---: | :---: |
| <img src="screenshots/browse.png" alt="Anwendungen durchsuchen und Paketquellen mit Filtern abfragen" width="430" /> | <img src="screenshots/starter-packs.png" alt="Kuratierte Starter-Pakete und eigene TOML-Bundles" width="430" /> |

| Installierte Bibliothek | Update-Center |
| :---: | :---: |
| <img src="screenshots/library.png" alt="Bibliothek installierter Apps mit Aktionen und Überlaufmenüs" width="430" /> | <img src="screenshots/updates.png" alt="Update-Center mit Versionsvergleichen, Sicherheitsabzeichen und Quellenstatus" width="430" /> |

| Autostart-Apps | Einstellungen & Anpassung |
| :---: | :---: |
| <img src="screenshots/startup-apps.png" alt="Windows-Autostart-Manager" width="430" /> | <img src="screenshots/settings.png" alt="Altair-Einstellungen, Provider, Themes und Backup-Steuerung" width="430" /> |

## Hauptfunktionen

- **Kuratiertes Entdecken & Multi-Quellen-Suche** — Entdecke Sammlungen, Kategorien, automatisch rotierende Starter-Pakete (mit Pause/Play & Punktindikatoren), 4 täglich aktualisierte **Heute empfohlen**-Apps, einen SHA-256-geprüften Remote-Katalog ([`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)), blitzschnelle SQLite-FTS5-Suche, optionale WinGet-`source2.msix`-Indexierung sowie Live-Suche über WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases und Entwicklertool-Quellen.
- **Detailansichten & Installationsoptionen je App** — Sieh dir Beschreibungen, Icons, Screenshots, Versionshinweise, Versionen und Herausgeberinformationen an. Wähle Paketquelle, Benutzer-/System-Scope, Architektur (`x64`/`arm64`), Installationsverzeichnis, Portabel-Modus und benutzerdefinierte Argumente oder installiere ausgewählte Apps gebündelt.
- **Vereinheitlichte Favoritenliste** — Markiere Apps mit `★` in **Entdecken**, **Durchsuchen**, **Bibliothek** und **App-Details** unabhängig von Versions-Pins, durchstöbere deinen einklappbaren Bereich **Deine Favoriten** auf Entdecken, filtere mit **Favoriten zuerst**, installiere fehlende Favoriten mit einem Klick und exportiere Favoriten als wiederverwendbares `.toml`-Bundle.
- **Vereinheitlichte Bibliothek, Multi-Laufwerk-Erkennung & Bereinigung** — Verbindet Windows-Registry-ARP-Einträge mit verwalteten Paketquellen, **externen Release-Quellen** (**GitLab**, **Gitea / Forgejo / Codeberg**, **itch.io** nur als Browser-Tracking und **Dolphin Emulator** mit direkten Windows-Downloads & datenerhaltenden `.zip`-Updates), **fairer Multi-Laufwerk-Autoerkennung** (alle festen Laufwerke + optional USB-/Wechseldatenträger, Scoop-Roots über mehrere Laufwerke, `PortableApps`, lose portable `.exe`-Dateien und `altair-portable.json`-Belege mit Scan-Status je Root & Überschneidungserkennung), **benutzerdefinierten Scan-Ordnern** & **angepinnten App-Ordnern** (nativer Ordnerdialog, Tiefe je Ordner, Laufwerk-Filterchips, Ausschlüsse, Herkunfts-/Vertrauensabzeichen mit sicherem Ausblenden für heuristische Ordner), **Pfadprüfung nach Updates** & **manifestgestützten Backups vor Updates**, einer Hauptaktion je Zeile plus Überlauf- & Kontextmenüs, eigenem **Favoriten**-Tab, **Ignorierliste** (ignorierte Apps & übersprungene Versionen getrennt von gepinnten Apps), **Duplikatfinder** (behält geteiltes `%AppData%`) und **Saubere Deinstallation** mit Restdaten-Prüfung.
- **Sicheres Update-Center, Pfaderhaltung & Smart Guards** — Standardmäßig **Nur benachrichtigen** (optional **Stilles Auto-Update**), **behält benutzerdefinierte Installationspfade bei Updates** über WinGet (`--location`), saubere Upgrades, UAC-Upgrades und In-Place-Updates für GitHub Portable (mit konfigurierbaren Datenerhaltungs-Mustern, Sicherheits-Snapshots vor Updates, Pfadsperre und globalem Standard-Installationsverzeichnis), Vorschau von Batch-Upgrades in **Update-Plan prüfen** (Versionen, Quelle, Scope, erhaltener/gesperrter Zielordner, UAC, laufende Apps, Änderungen des Installer-Hosts), überspringt Selbst-Aktualisierer sowie OS-verwaltete `Microsoft.Edge`-Updates standardmäßig und beachtet Regeln für Vollbild/Spiele, getaktete Netze, Energiesparmodus und Ruhezeiten.
- **Aktivitätswarteschlange & Live-Terminal** — Aktive Updates wechseln sauber von **Updates** in die **Aktivitätswarteschlange**, gruppiert nach *Aktiv & Eingereiht*, *Aufmerksamkeit erforderlich* und *Abgeschlossen* mit **Alle abbrechen**, einzelnem **Abbrechen**, Parallelität (`1`–`5`), Pause/Fortsetzen, Wiederholen/Admin-Wiederholung/Sauberes Upgrade, warteschlangensicheren Selbst-Update-Neustarts und einem smart mitscrollenden Terminal-Ausgabefach.
- **Paketquellen-Status, Hooks-Workbench & Einstellungssuche** — Aktualisiert Scoop-Buckets automatisch bei Online-Prüfungen, enthält eine einklappbare Statusübersicht und **Erweiterte Laufzeitpfade**, Wiederholungen je Provider, WinGet-Quellenreparatur, WinGet-Pin-Synchronisation, eigene Tool-Pfad-Überschreibungen, eine Live-**Einstellungssuche** sowie eine **PowerShell-Hooks-Workbench** (Umgebungsvariablen-Chips, Operations-Scopes, Fail-Fast-Abbruch, Timeout und Dry-Run-Testvorschau).
- **Windows-Autostart-Manager** — Prüfe, aktiviere/deaktiviere, pinne und entferne Registry-Run-Schlüssel (inkl. `WOW6432Node`), Autostart-Ordner, Anmelde-/Start-Aufgaben der Aufgabenplanung und MSIX-Autostart-Aufgaben inklusive Bereinigung fehlender Ziele.
- **Echter App-Speicherplatz-Tracker** — Direkt in der **Bibliothek** wird der reale Festplattenverbrauch jeder installierten App aufgeteilt nach **App-Binärdateien**, **Benutzerdaten** und **Cache & Temp** erfasst (keine Doppelzählung durch Eltern-Kind-Subtraktion) über einen gemeinsamen `app_paths`-Resolver (WinGet/Win32, Scoop ohne `current`-Junctions, Chocolatey, GitHub Portable und AppX/MSIX) sowie einen nicht-blockierenden Win32-`FindFirstFileExW`-Hintergrundpool (`THREAD_MODE_BACKGROUND_BEGIN`, Reparse-/Cloud-Platzhalter-Schutz, saubere Meldung bei eingeschränktem `WindowsApps`-Zugriff). Speichert Größen im SQLite-Cache (`app_footprint_cache`, 24h-TTL + `~EstimatedSize`-Fallback für sofortige Anzeige), ergänzt **Übersichtsleiste** (`Apps · gesamt · bereinigbarer Cache` + **Größen neu scannen** + **Cleaner öffnen**), Sortierung nach `Größe ↓` / `Größe ↑` / `Cache ↓`, Filter **Großer Cache** (`> 250 MB` oder `> 30%`), gelbe Bloat-Hinweise und eine anklickbare **Speicheraufschlüsselung** mit 3-Segment-Balken, Vertrauens-Pills, ausgeschlossenen *"Möglicherweise zugehörig"*-Pfaden, **Im Explorer öffnen**, gezieltem **Cache leeren** (aktualisiert automatisch & erstellt Beleg) sowie **Tiefe Deinstallation**.
- **Speicher- & Wartungs-Cleaner** — Eigene, rein manuelle, vorschauorientierte Seitenleisten-Ansicht **Speicher-Cleaner** über **Stufe 1 (Pakete & App Store):** Altair-Cache/Logs, WinGet-Temp, Scoop-/Chocolatey-Caches und verwaiste App-Reste; **Stufe 2 (Sicherer Windows-Datenmüll):** Benutzer-Temp (`>24h`), System-Temp (`UAC`), Absturzabbilder & WER (`Teilweise UAC`), Miniaturansichts- & GPU-Shader-Caches, Windows Update & Übermittlungsoptimierung (`wuauserv`-Pause/Neustart mit `UAC`) sowie Papierkorb; und **Stufe 3 (Opt-In Power-User- & Dev-Caches):** Browser-HTTP/GPU-Caches (ohne Cookies/Logins, bei laufendem Browser automatisch übersprungen), Dev-Paket-Caches (`cargo`, `npm`, `pnpm`, `yarn`, `pip`, `NuGet`, `Gradle`) und App-Medien-Caches (`Discord`, `Slack`, `VS Code`, `Spotify`, `Steam`). Jede Kategorie bietet klare Beschreibungen, Vertrauens-/Rechteabzeichen (`Empfohlen`, `Sicher zu löschen`, `Erst prüfen`, `Opt-In`, `Admin / UAC`, `Teilweise UAC`, `Läuft`), aufklappbare Einzelgrößen-Vorschauen mit Checkboxen, Überspringen gesperrter Dateien, gemeinsame Prüfung geschützter Pfade in `altair-elevator.exe`, explizite Ausschlüsse (kein Registry-Cleaner, kein `Prefetch`, kein RAM-Booster, keine Cookies oder `Downloads`) und lokale JSON-**Verlaufs- & Belegdaten**.
- **Windows-Debloater & Datenschutz-Optimierer** — Eigene Seitenleisten-Ansicht **Debloater** (5 Tabs: *Übersicht & Presets*, *Bloatware-Apps*, *Datenschutz & KI*, *System & UI*, *Snapshots & Rollback*) auf Basis deklarativer, schemavalidierter TOML-Regeln (`assets/debloat/*.toml`). Enthält Live-Suche über Apps, Tweaks, Registry-Schlüssel, Dienste und Aufgaben; 3-stufige Sicherheitsabzeichen (`Sicher`/`Moderat`/`Fortgeschritten`); 3-Wege-AppX-Klassifizierung mit anklickbaren Store-/WinGet-Neuinstallationen (auch aus Snapshots); unveränderliche Schutzsperren; Win10/11-Build- & MDM-Erkennung; Drift-Erkennung nach Updates; Vorab-Diff-Vorschau (mit Kompatibilitätswarnungen, übersprungenen Einträgen und Neustart-Hinweis); Nachprüfung & Ergebnis-Modal; Fail-Closed-JSON- + doppelklickbare UTF-16LE-`.reg`-Snapshots (für Registry, Dienste, Aufgabenplanung, optionale Features + Wiederherstellungspunkt-Sequenz); `altair-elevator.exe`-Ausführung mit nur einer UAC-Abfrage; **Profil importieren / exportieren** (`.toml`); und 1-Klick-Rollback.
- **Wiederherstellungspunkte & Wiederherstellungs-Manager** — Eigene Seitenleisten-Ansicht **Wiederherstellung** und Befehlspaletten-Aktion zum Auflisten, Erstellen und Löschen von Windows-Systemwiederherstellungspunkten (`srclient.dll` + `Get-ComputerRestorePoint` über `altair-elevator.exe`), Starten des offiziellen Microsoft-Assistenten (`rstrui.exe`) und der Systemschutzeinstellungen (`SystemPropertiesProtection.exe`) sowie direktem Sprung zu Quarantäne-Backups oder Program-Files-Waisenprüfungen.
- **Backups, Einstellungs-Sync & Pakete** — Export/Import installierter Apps (`.toml`, UniGetUI `.ubundle`/`.json`, WinGet JSON, PowerShell `.ps1`), geplante lokale Backups mit optionalem GitHub-Secret-Gist-Sync sowie **Sichern, Exportieren oder Importieren der App-Einstellungen** (`.toml`, mit automatischem Backup vor dem Import und ohne Credential-Manager-Tokens).
- **Native Anpassung & Lokalisierung** — 14 integrierte Themes (inkl. **Glass**, **Milk**, **Chai**, **Coffee**, **Retro**, **CRT**, **Cyberpunk** und **Hacker**) sowie Import/Export eigener `.toml`-Presets; Presets sperren empfohlene Akzent- & Hintergrundfarben, während Änderungen automatisch in ein lokales **Custom**-Theme verzweigt werden (mit **In Themes speichern**, **.toml exportieren** und **Zurücksetzen**); Mica-/Acrylic-/Solid-Hintergründe, Windows-Akzent-Sync, 90%–115% Skalierung, einheitliche Dichte `Kompakt` / `Komfortabel` / `Großzügig` in **Bibliothek**, **Updates**, **Warteschlange** und **Autostart**, gruppierte Seitenleiste (**Store**, **Verwalten**, **System**, **App**), Schnellaktionen über Befehlspalette (`Ctrl+K`), neu belegbare Tastenkürzel (inkl. `Alt+Links` zurück), Bildschirm-Shortcut-Overlay beim Halten von `Ctrl` (oder eigener Taste), repo-übergreifende **Community-Mitwirkende** unter **Über** (Crew-Ränge, Stempel und Maintainer-Abzeichen aus App, Katalog & Website), optionaler Solo-Dev-Unterstützungshinweis (alle 15 Tage, in Einstellungen dauerhaft ausblendbar), Reduced-Motion-Unterstützung und 12 Sprachen (`en-US`, `de-DE`, `es-ES`, `fr-FR`, `hi-IN`, `it-IT`, `ja-JP`, `pt-BR`, `th-TH`, `uk-UA`, `zh-CN`, `zh-TW`).
- **Minimale Rechte & Local-First-Sicherheit** — Läuft unprivilegiert als Standardbenutzer; nur systemweite Vorgänge laufen über die freigegebene Hilfsanwendung `altair-elevator.exe` per UAC. Scoop-Installationen im Benutzerkontext fordern niemals Adminrechte an. Die SHA-256-Prüfung arbeitet fail-closed bei Katalog- und Selbst-Updates (ungültige Dateien werden strikt abgelehnt), und Tokens liegen im Windows-Anmeldeinformationsmanager.

## Download & Installation

Lade das neueste Release unter [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest) herunter:

| Distribution | Ideal für | Details |
| :--- | :--- | :--- |
| **Setup-Installer** (`altair-vX.Y.Z-windows-x64-setup.exe`) | Die meisten Nutzer | Startmenü-Integration, optionaler Autostart & `PATH`-CLI-Registrierung, Standard-Deinstallation. |
| **Portables ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`) | Portable / isolierte Nutzung | Enthält `altair.portable`-Marker; speichert Konfiguration, Katalog und Cache in `./data` und `./cache`. |

> [!NOTE]
> Die Release-Binärdateien sind nicht Authenticode-signiert; Windows SmartScreen kann daher bei neuen Builds warnen. Prüfe die Integrität per `SHA256SUMS.txt` (`Get-FileHash <datei> -Algorithm SHA256`), über den ClamAV-/VirusTotal-Scanbericht auf der Release-Seite oder mit `gh attestation verify <datei> --repo dcryptoniun/AltairAppStore`.

## Unterstützte Paketquellen

| Kategorie | Quellen |
| :--- | :--- |
| **Desktop & Store** | **WinGet**, **Microsoft Store** (`msstore`, ohne Frameworks), **Scoop** (ohne Adminrechte), **Chocolatey** (UAC), **GitHub Releases** (Setup-/Portable-Assets & Tracking unverwalteter Apps) |
| **Globale Entwicklertools** | **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery** (`CurrentUser`), **Bun**, **pip** *(standardmäßig aus)*, **vcpkg** *(standardmäßig aus)* |
| **Nur Inventar** | **Windows-Registry (ARP)** zeigt vorhandene Desktop-Apps neben verwalteten Providern an |

Entwicklertool-Provider verwalten ausschließlich **globale** Toolchains und fassen niemals projektlokale Virtualenvs oder Lockfiles an.

## Befehlszeile (CLI)

Die Windows-CLI (`altair.com` / `altair.exe`) unterstützt Skripte und geplante Hintergrundprüfungen (über den Installer oder **Einstellungen → Tastenkürzel** zu `PATH` hinzufügen):

```powershell
altair ui                                       # GUI starten oder fokussieren
altair --version                                # Altair-Version ausgeben
altair doctor [--json]                          # Pfade, Elevation, Katalog & Provider-Status prüfen
altair sync                                     # Remote-Katalog & Scoop-Buckets synchronisieren
altair check [--source <p>] [--json]            # Ausstehende Updates über aktivierte Quellen prüfen
altair list [--updates] [--source <p>] [--json] # Vereinheitlichtes Inventar oder ausstehende Updates
altair search <query> [--source <p>] [--limit <n>] [--json] # Lokalen Katalog offline durchsuchen
altair clean scan [--age-hours <n>] [--json]    # Schreibgeschützte Vorschau auf bereinigbaren Datenmüll & Caches
altair clean receipts [--limit <n>] [--json]    # Gespeicherte lokale Speicher-Cleaner-Belege anzeigen
altair favorites [--json] [--export f.toml] [--force] # Vereinheitlichte Favoriten anzeigen oder exportieren
altair release-check --source <gitlab|gitea|itchio|dolphin> --id <target> [--json] # Externe Release-Hosts prüfen
altair update --all                             # Alle verfügbaren Updates headless ausführen
altair update --id Git.Git                      # Bestimmtes WinGet-Paket aktualisieren
altair update --id npm:@typescript/native-preview
altair export --format toml --out apps.toml     # Exportieren (toml | winget-json | ps1)
altair debloat status [--json]                  # Sauberkeitswert, OS-Build & Bloat-Anzahl
altair debloat presets                          # Kuratierte Debloat-Presets auflisten
altair debloat plan --preset safe-recommended   # Dry-Run-Diff-Vorschau (oder --profile file.toml)
altair debloat apply --preset safe-recommended  # Snapshot, anwenden & prüfen (--no-restore-point, --yes)
altair debloat import profile.toml [--apply]    # Gespeichertes Profil prüfen/vorschlagen (oder anwenden)
altair debloat undo --latest                    # Letzten Snapshot zurückrollen (einmaliges UAC)
altair debloat export profile.toml              # Angewandtes Tweaks-Profil exportieren
```

Exit-Codes: `0` Erfolg / aktuell · `1` fehlgeschlagen · `2` ungültige Argumente/ID · `3` Provider nicht verfügbar · `4` teilweiser Batch-Fehler.  
Fenster-Flags: `--minimized`, `--open-window`, `--background-check`, `--open-uri altair://updates` (`updates`, `queue`, `home`, `app/<slug>`, `install?id=<id>&source=<provider>`).

## Entwickler-Badges

Wenn deine App in [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) gelistet ist, binde ein **Listed on Altair**- oder **Install with Altair**-Badge in dein README, deine Dokumentation oder deine Website ein. Nutze den interaktiven Generator unter **[altair.gerstudio.com/docs#badges](https://altair.gerstudio.com/docs#badges)**, um Markdown-, HTML-, reStructuredText-, AsciiDoc- oder BBCode-Snippets in 7 Farben (`sky`, `indigo`, `emerald`, `slate`, `violet`, `amber`, `rose`) zu kopieren.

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

- Der Link mit `?launch=1` bleibt auf GitHub/GitLab/PyPI HTTPS-sicher, versucht deine App direkt in Altair zu öffnen (`altair://app/<slug>` ab v0.6.3+) und fällt sauber auf die Web-Seite deiner App zurück, falls Altair nicht installiert ist.
- Statische SVG-URLs: `/badge.svg` (Standard-Sky kompakt, `102×20`), `/badges/listed-<color>.svg` (`102×20`), `/badges/install-<color>.svg` (`114×20`), `/badges/listed-<color>-md.svg` (`152×36`), `/badges/install-<color>-md.svg` (`164×36`), `/badges/listed-<color>-lg.svg` (`220×54`) und `/badges/install-<color>-lg.svg` (`236×54`).
- Externe App-Einreichungs-PRs in [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) erhalten nach dem Merge automatisch ein optionales, einklappbares README-Badge-Snippet.
- Noch nicht gelistet? [PR einreichen](https://github.com/dcryptoniun/altair-catalog/blob/main/CONTRIBUTING.md) oder [deine App vorschlagen](https://github.com/dcryptoniun/altair-catalog/issues/new/choose) in [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog).

## Aus dem Quellcode bauen

Erfordert Windows 10/11, [rustup](https://rustup.rs/) (fixiert über [`rust-toolchain.toml`](rust-toolchain.toml)), Visual Studio Build Tools (C++-Workload + Windows SDK) und WinGet.

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
# Installer bauen (benötigt Inno Setup): .\packaging\windows\build-installer.ps1
```

## Projektstruktur

| Crate | Aufgabe |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | Domänenmodelle, Einstellungen (`.toml`-Backup/Export/Import), Themes, Fluent-i18n, Bundles |
| [`altair-catalog`](crates/altair-catalog) | SQLite- + FTS5-Katalogdatenbank, `source2.msix`-Parser, SHA-256-Katalogsync |
| [`altair-pm`](crates/altair-pm) | Provider, Registry-Inventar, Elevation-Helper, Bereinigung, Guards, Backups |
| [`altair-app`](crates/altair-app) | GPUI-Desktop-UI, State, CLI (`altair.com`), Tray, `altair-elevator.exe` |

## Mitwirken, Sicherheit & Lizenz

- Lies [CONTRIBUTING.md](CONTRIBUTING.md) für Setup-/PR-Richtlinien und [SECURITY.md](SECURITY.md) für Architektur und private Sicherheitsmeldungen.
- Reiche kuratierte Apps bei [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) ein oder steuere Übersetzungen unter [`assets/locales/`](assets/locales/) und Themes unter [`assets/themes/`](assets/themes/) bei.
- Altair unterstützen: [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).
- Doppelt lizenziert unter [MIT](LICENSE-MIT) oder [Apache-2.0](LICENSE-APACHE).

---

<p align="center">
  <a href="https://www.star-history.com/#dcryptoniun/AltairAppStore&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date&theme=dark" />
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" />
      <img alt="Altair App Store GitHub-Sterne-Verlauf" src="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" width="100%" />
    </picture>
  </a>
</p>
