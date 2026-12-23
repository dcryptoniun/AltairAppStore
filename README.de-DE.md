<div align="center">
  <img src="assets/icons/altair.png" alt="Altair App Store Icon" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Ein schneller, nativer Windows-App-Store und Paketmanager — entwickelt in Rust und GPUI.</strong></p>
  <p>Entdecke, installiere, aktualisiere, organisiere und sichere Desktop-Apps und globale Entwicklertools in einer GPU-beschleunigten App — ohne Electron, ohne WebView2, ohne Telemetrie.</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Neueste Version herunterladen" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Altair-Website" /></a>
  </p>
  <p>
    <a href="README.md">English</a> ·
    <strong>Deutsch</strong> ·
    <a href="README.es-ES.md">Español</a> ·
    <a href="README.fr-FR.md">Français</a> ·
    <a href="README.hi-IN.md">हिन्दी</a> ·
    <a href="README.ja-JP.md">日本語</a> ·
    <a href="README.pt-BR.md">Português (BR)</a> ·
    <a href="README.zh-CN.md">简体中文</a>
  </p>
</div>

---

## Hauptfunktionen

- **Kuratiertes Entdecken & Multi-Quellen-Suche** — Entdecke Sammlungen, Kategorien, automatisch rotierende Starter-Pakete (mit Pause/Play & Punktindikatoren), 4 täglich wechselnde **Heute empfohlen**-Apps und einen SHA-256-geprüften Remote-Katalog ([`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)) mit SQLite-FTS5-Suche, optionaler WinGet-`source2.msix`-Indexierung sowie Live-Suche über WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases und Entwicklertool-Quellen.
- **Detailansichten & Installationsoptionen** — Wähle Quelle, Benutzer-/System-Scope, Architektur (`x64`/`arm64`), Installationspfad, Portabel-Modus und benutzerdefinierte Argumente oder installiere mehrere Apps gleichzeitig.
- **Vereinheitlichte Favoriten** — Markiere Apps mit `★` in **Entdecken**, **Durchsuchen**, **Bibliothek** und **App-Details** unabhängig von Versions-Pins, installiere fehlende Favoriten mit einem Klick und exportiere sie als `.toml`.
- **Bibliothek, Ausschlüsse & Bereinigung** — Verbindet Windows-Registry-ARP-Einträge mit verwalteten Paketquellen inklusive **Ignorierliste**, **Duplikatfinder** und **Saubere Deinstallation** mit Restdaten-Prüfung.
- **Sicheres Update-Center & Smart Guards** — Standardmäßig **Nur benachrichtigen** (optional stilles Auto-Update), Vorschau im **Update-Plan prüfen**, Überspringen von Selbst-Aktualisierern und `Microsoft.Edge` sowie Schutzregeln für Vollbild/Spiele, getaktete Netze, Energiesparmodus und Ruhezeiten.
- **Aktivitätswarteschlange & Live-Terminal** — Gruppiert nach *Aktiv & Eingereiht*, *Aufmerksamkeit erforderlich* und *Abgeschlossen* mit Parallelität (`1`–`5`), Pause/Fortsetzen, Abbrechen, Admin-Wiederholung und Smart-Scroll-Terminal.
- **Windows-Autostart-Manager** — Verwalte Registry-Run-Schlüssel, Autostart-Ordner, Aufgabenplanung und MSIX-Autostart-Einträge inklusive Bereinigung fehlender Ziele.
- **Windows-Debloater & Datenschutz-Optimierer** — 5 Tabs auf Basis validierter TOML-Regeln (`assets/debloat/*.toml`) mit 3-stufigen Sicherheitsbewertungen, Snapshots, `.reg`-Rollback und `altair-elevator.exe`-Ausführung mit nur einer UAC-Abfrage.
- **Wiederherstellungspunkte & Rettung** — Erstelle, prüfe und lösche Windows-Systemwiederherstellungspunkte direkt aus Altair oder starte `rstrui.exe`.
- **Backups, Einstellungen-Sync & Pakete** — Export/Import in `.toml`, UniGetUI `.ubundle`, WinGet JSON und PowerShell `.ps1` sowie optionaler GitHub-Secret-Gist-Sync.
- **Anpassung, Tastaturkürzel & 8 Sprachen** — 6 integrierte Themes + `.toml`-Import, Mica/Acrylic/Solid, einheitliche Dichte (`Kompakt`/`Komfortabel`/`Großzügig`), Befehlspalette (`Ctrl+K`), `Alt+Left`-Zurücknavigation, **Strg gedrückt halten** (oder eigene Taste) für Tastenkürzel direkt in der Oberfläche, höfliche 15-Tage-Unterstützungserinnerung (dauerhaft abschaltbar) und 8 Sprachen (`en-US`, `de-DE`, `es-ES`, `fr-FR`, `hi-IN`, `ja-JP`, `pt-BR`, `zh-CN`).
- **Least-Privilege-Sicherheit** — Läuft unprivilegiert; nur System-Operationen nutzen `altair-elevator.exe` via UAC. Scoop-Installationen im Benutzerbereich benötigen niemals Administratorrechte. SHA-256-Prüfungen sind fail-closed.

## Download & Installation

Aktuelle Builds findest du unter [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest):

| Variante | Ideal für | Details |
| :--- | :--- | :--- |
| **Setup-Installer** (`altair-vX.Y.Z-windows-x64-setup.exe`) | Die meisten Nutzer | Startmenü-Integration, optionaler Autostart & `PATH`-CLI-Registrierung. |
| **Portables ZIP** (`altair-vX.Y.Z-windows-x64-portable.zip`) | Portabel / isoliert | Enthält `altair.portable`; Daten und Cache bleiben in `./data` und `./cache`. |

> [!NOTE]
> Release-Binaries sind nicht Authenticode-signiert; Windows SmartScreen kann warnen. Prüfe Dateien über `SHA256SUMS.txt`, den ClamAV-/VirusTotal-Bericht oder `gh attestation verify <datei> --repo dcryptoniun/AltairAppStore`.

## Unterstützte Paketquellen

- **Desktop & Store:** **WinGet**, **Microsoft Store**, **Scoop** (unprivilegiert), **Chocolatey** (UAC), **GitHub Releases**
- **Globale Entwicklertools:** **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery**, **Bun**, **pip** *(standardmäßig aus)*, **vcpkg** *(standardmäßig aus)*
- **Nur Inventar:** **Windows Registry (ARP)**

## Befehlszeile (CLI)

```powershell
altair ui                                       # GUI öffnen oder fokussieren
altair sync                                     # Remote-Katalog & Scoop-Buckets synchronisieren
altair check                                    # Ausstehende Updates prüfen
altair list [--updates] [--source <p>] [--json] # Installierte Apps / Updates auflisten
altair favorites [--export favorites.toml]      # Favoriten anzeigen oder exportieren
altair update --all                             # Alle Updates headless installieren
altair export --format toml --out apps.toml     # Export (toml | winget-json | ps1)
altair debloat status [--json]                  # Debloat-Status & OS-Build
altair debloat plan --preset safe-recommended   # Vorschau ohne Änderungen
altair debloat apply --preset safe-recommended  # Snapshot, anwenden & prüfen
altair debloat undo --latest                    # Letzten Snapshot zurückrollen
```

Exit-Codes: `0` Erfolg · `1` Fehler · `2` Ungültige Argumente · `3` Anbieter nicht verfügbar · `4` Teilfehler.

## Aus dem Quellcode bauen

Erfordert Windows 10/11, [rustup](https://rustup.rs/), Visual Studio Build Tools (C++ & Windows SDK) und WinGet:

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
```

## Projektstruktur

| Crate | Aufgabe |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | Domänenmodelle, Einstellungen, Themes, Fluent-i18n, Bundles |
| [`altair-catalog`](crates/altair-catalog) | SQLite- + FTS5-Katalog, `source2.msix`-Parser, SHA-256-Sync |
| [`altair-pm`](crates/altair-pm) | Paket-Anbieter, Registry-Inventar, Elevation, Cleanup, Guards |
| [`altair-app`](crates/altair-app) | GPUI-Oberfläche, CLI (`altair.com`), Tray, `altair-elevator.exe` |

## Mitwirken, Sicherheit & Lizenz

- Lies [CONTRIBUTING.md](CONTRIBUTING.md) und [SECURITY.md](SECURITY.md).
- Unterstützung: [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).
- Dual-lizenziert unter [MIT](LICENSE-MIT) oder [Apache-2.0](LICENSE-APACHE).
