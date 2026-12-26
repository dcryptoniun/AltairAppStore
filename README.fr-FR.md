<div align="center">
  <img src="assets/icons/altair.png" alt="Icône Altair App Store" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Une boutique d'applications et un gestionnaire de paquets Windows natif et rapide, écrit en Rust et GPUI.</strong></p>
  <p>Découvrez, installez, mettez à jour, organisez et sauvegardez vos applications et outils de développement globaux depuis une seule app accélérée par GPU — zéro Electron, zéro WebView2, zéro télémétrie.</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Télécharger la dernière version" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Site web d'Altair" /></a>
  </p>
  <p>
    <a href="README.md">English</a> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <a href="README.es-ES.md">Español</a> ·
    <strong>Français</strong> ·
    <a href="README.hi-IN.md">हिन्दी</a> ·
    <a href="README.ja-JP.md">日本語</a> ·
    <a href="README.pt-BR.md">Português (BR)</a> ·
    <a href="README.zh-CN.md">简体中文</a>
  </p>
</div>

---

## Fonctionnalités principales

- **Découverte organisée & recherche multi-sources** — Packs de démarrage à rotation automatique (avec pause/lecture et indicateurs), 4 applications **À la une aujourd'hui** renouvelées chaque jour, catalogue distant vérifié SHA-256 ([`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)), recherche instantanée SQLite FTS5, indexation optionnelle `source2.msix` et recherche en direct sur WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases et registres dev.
- **Détails complets & options par application** — Choisissez source, portée Utilisateur/Machine, architecture (`x64`/`arm64`), dossier, mode portable et arguments personnalisés, ou installez en lot.
- **Liste unifiée des favoris** — Marquez vos apps avec `★` sur **Découvrir**, **Parcourir**, **Bibliothèque** et **Détails** indépendamment des versions épinglées, installez-les en un clic et exportez-les en `.toml`.
- **Bibliothèque unifiée, exclusions & nettoyage** — Inventaire ARP combiné aux sources gérées, **Liste ignorée**, **Détecteur de doublons** et **Désinstallation propre**.
- **Centre de mises à jour sûr & garde-fous** — Mode **M'avertir** par défaut, aperçu **Vérifier le plan de mise à jour**, exclusion des auto-mises à jour et `Microsoft.Edge`, et règles Plein écran/Jeux, réseau limité, économiseur de batterie et heures calmes.
- **File d'activité & terminal en direct** — Groupée en *En cours*, *Attention requise* et *Terminées* avec concurrence (`1`–`5`), pause/reprise, annulation, relance admin et terminal à défilement intelligent.
- **Gestionnaire de démarrage Windows** — Clés Run du registre, dossiers Démarrage, tâches planifiées et tâches MSIX.
- **Debloater Windows & confidentialité** — 5 onglets pilotés par règles TOML validées (`assets/debloat/*.toml`), instantanés, rollback `.reg` et exécution `altair-elevator.exe` avec une seule invite UAC.
- **Points de restauration & récupération** — Liste, création et suppression des points de restauration système et lancement direct de `rstrui.exe`.
- **Sauvegardes, paramètres & packs** — Export/import `.toml`, UniGetUI `.ubundle`, WinGet JSON et `.ps1` + synchronisation optionnelle GitHub Secret Gist.
- **Personnalisation, raccourcis & 8 langues** — 6 thèmes intégrés + `.toml`, Mica/Acrylic/Solid, densité unifiée (`Compacte`/`Confortable`/`Aérée`), palette de commandes (`Ctrl+K`), `Alt+Left` pour revenir, **maintenir `Ctrl` (ou touche personnalisée)** pour afficher tous les raccourcis à l'écran, rappel poli de soutien tous les 15 jours (désactivable définitivement) et 8 langues.
- **Sécurité moindre privilège** — Fonctionne sans privilèges; seul `altair-elevator.exe` élève les opérations machine. Scoop utilisateur n'élève jamais. Vérification SHA-256 stricte.

## Téléchargement et installation

Récupérez la dernière version sur [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest) :

| Distribution | Idéal pour | Détails |
| :--- | :--- | :--- |
| **Installateur Setup** (`altair-vX.Y.Z-windows-x64-setup.exe`) | La plupart | Menu Démarrer, démarrage auto optionnel & CLI dans `PATH`. |
| **ZIP Portable** (`altair-vX.Y.Z-windows-x64-portable.zip`) | Portable / isolé | Inclut `altair.portable`; config et cache dans `./data` et `./cache`. |

> [!NOTE]
> Les binaires ne sont pas signés Authenticode; Windows SmartScreen peut avertir. Vérifiez via `SHA256SUMS.txt`, le rapport ClamAV/VirusTotal ou `gh attestation verify <fichier> --repo dcryptoniun/AltairAppStore`.

## Sources de paquets prises en charge

- **Bureau & Store :** **WinGet**, **Microsoft Store**, **Scoop** (non privilégié), **Chocolatey** (UAC), **GitHub Releases**
- **Outils dev globaux :** **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery**, **Bun**, **pip** *(désactivé par défaut)*, **vcpkg** *(désactivé par défaut)*
- **Inventaire seul :** **Windows Registry (ARP)**

## Interface en ligne de commande (CLI)

```powershell
altair ui                                       # Lancer ou focaliser l'interface
altair sync                                     # Synchroniser catalogue distant & Scoop
altair check                                    # Vérifier les mises à jour
altair list [--updates] [--source <p>] [--json] # Lister les apps ou mises à jour
altair favorites [--export favorites.toml]      # Voir ou exporter les favoris
altair update --all                             # Tout mettre à jour sans GUI
altair export --format toml --out apps.toml     # Exporter (toml | winget-json | ps1)
altair debloat status [--json]                  # État debloat & build Windows
altair debloat plan --preset safe-recommended   # Aperçu à sec
altair debloat apply --preset safe-recommended  # Instantané, appliquer & vérifier
altair debloat undo --latest                    # Restaurer le dernier instantané
```

Codes de sortie : `0` succès · `1` échec · `2` arguments invalides · `3` fournisseur indisponible · `4` échec partiel.

## Compiler depuis les sources

Nécessite Windows 10/11, [rustup](https://rustup.rs/), Visual Studio Build Tools (C++ & Windows SDK) et WinGet :

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
```

## Structure du projet

| Crate | Rôle |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | Modèles, paramètres, thèmes, i18n Fluent, packs |
| [`altair-catalog`](crates/altair-catalog) | SQLite + FTS5, parseur `source2.msix`, sync SHA-256 |
| [`altair-pm`](crates/altair-pm) | Fournisseurs, inventaire ARP, élévation, nettoyage, gardes |
| [`altair-app`](crates/altair-app) | UI GPUI, CLI (`altair.com`), barre d'état, `altair-elevator.exe` |

## Contribution, sécurité & licence

- Consultez [CONTRIBUTING.md](CONTRIBUTING.md) et [SECURITY.md](SECURITY.md).
- Soutenir Altair : [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).
- Double licence [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE).
