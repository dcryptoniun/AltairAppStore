<div align="center">
  <img src="assets/icons/altair.png" alt="Icône Altair App Store" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Un magasin d'applications et gestionnaire de paquets Windows rapide et natif, développé en Rust et GPUI.</strong></p>
  <p>Découvrez, installez, mettez à jour, organisez et sauvegardez vos applications de bureau et outils de développement globaux depuis une seule app accélérée par GPU — zéro Electron, zéro WebView2, zéro télémétrie.</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Télécharger la dernière version" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Site web d'Altair" /></a>
  </p>
  <p>
    <a href="https://github.com/sponsors/dcryptoniun"><img src="https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub" /></a>
    <a href="https://buymeacoffee.com/mayankmeena"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee" /></a>
  </p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dcryptoniun/AltairAppStore/ci.yml?branch=main&label=CI" alt="Statut CI" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases"><img src="https://img.shields.io/github/downloads/dcryptoniun/AltairAppStore/total?label=downloads&color=6366f1" alt="Téléchargements totaux" /></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img src="https://img.shields.io/sourceforge/dt/altairappstore.svg" alt="Download AltairAppStore" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/stargazers"><img src="https://img.shields.io/github/stars/dcryptoniun/AltairAppStore?label=stars&color=f59e0b" alt="Étoiles GitHub" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 et 11" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange" alt="Développé avec Rust et GPUI" />
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue" alt="Licence MIT et Apache 2.0" /></a>
    <a href="https://rustyard.store/apps/altair/"><img src="https://rustyard.store/badge.svg" alt="Listé sur Rustyard" /></a>
  </p>
  <p>
    <a href="https://www.producthunt.com/products/altair-app-store?embed=true&amp;utm_source=badge-featured&amp;utm_medium=badge&amp;utm_campaign=badge-altair-app-store" target="_blank" rel="noopener noreferrer"><img alt="Altair App Store - Native Windows App Store in Pure Rust | Product Hunt" width="250" height="54" src="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1388975&amp;theme=light&amp;t=1798546574707"></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img alt="Download AltairAppStore" src="https://a.fsdn.com/con/app/sf-download-button" /></a>
  </p>
  <p>
    <a href="README.uk-UA.md">Українська</a> ·
    <a href="README.md">English</a> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <a href="README.es-ES.md">Español</a> ·
    <strong>Français</strong> ·
    <a href="README.hi-IN.md">हिन्दी</a> ·
    <a href="README.ja-JP.md">日本語</a> ·
    <a href="README.pt-BR.md">Português (BR)</a> ·
    <a href="README.zh-CN.md">简体中文</a> ·
    <a href="README.zh-TW.md">繁體中文</a> ·
    <a href="README.th-TH.md">ไทย</a>
  </p>
</div>

---

## Captures d'écran

<p align="center">
  <img src="screenshots/home.png" alt="Écran d'accueil Découvrir d'Altair présentant les apps Windows sélectionnées et les packs de démarrage" width="880" />
</p>

| Parcourir et rechercher | Packs de démarrage |
| :---: | :---: |
| <img src="screenshots/browse.png" alt="Parcourir les applications et rechercher les sources de paquets avec des filtres" width="430" /> | <img src="screenshots/starter-packs.png" alt="Packs de démarrage sélectionnés et bundles TOML personnalisés" width="430" /> |

| Bibliothèque installée | Centre de mises à jour |
| :---: | :---: |
| <img src="screenshots/library.png" alt="Bibliothèque des applications installées avec actions et menus contextuels" width="430" /> | <img src="screenshots/updates.png" alt="Centre de mises à jour avec différences de versions, badges de sécurité et état des sources" width="430" /> |

| Applications au démarrage | Paramètres et personnalisation |
| :---: | :---: |
| <img src="screenshots/startup-apps.png" alt="Gestionnaire des applications au démarrage Windows" width="430" /> | <img src="screenshots/settings.png" alt="Paramètres Altair, fournisseurs, thèmes et sauvegardes" width="430" /> |

## Fonctionnalités principales

- **Découverte organisée et recherche multi-sources** — Explorez collections, catégories, packs de démarrage à rotation automatique (avec pause/lecture et indicateurs), 4 sélections **À la une aujourd'hui** renouvelées chaque jour, un catalogue distant vérifié par SHA-256 ([`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)), une recherche instantanée SQLite FTS5, l'indexation optionnelle `source2.msix` de WinGet et la recherche en direct sur WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases et les registres d'outils développeur.
- **Fiches détaillées et options d'installation par app** — Consultez descriptions, icônes, captures, notes de version, versions et éditeur. Choisissez la source, la portée Utilisateur/Machine, l'architecture (`x64`/`arm64`), le dossier d'installation, le mode portable et les arguments personnalisés, ou installez plusieurs apps en lot.
- **Liste unifiée des favoris** — Marquez vos apps avec `★` dans **Découvrir**, **Parcourir**, **Bibliothèque** et **Détails** indépendamment des versions épinglées, retrouvez la section repliable **Vos favoris** sur Découvrir, filtrez avec **Favoris d'abord**, installez les favoris manquants en un clic et exportez-les en bundle `.toml` réutilisable.
- **Bibliothèque unifiée, détection multi-lecteurs et nettoyage** — Fusionne l'inventaire ARP du registre Windows avec les sources gérées, les **sources de releases externes** (**GitLab**, **Gitea / Forgejo / Codeberg**, suivi **itch.io** via navigateur uniquement et **Dolphin Emulator** avec téléchargements Windows directs et mises à jour `.zip` préservant les données), la **détection automatique multi-lecteurs** (tous les disques fixes + USB/amovibles en option, racines Scoop multi-disques, `PortableApps`, exécutables `.exe` portables libres et reçus `altair-portable.json` avec état d'analyse par racine et détection de chevauchements), les **dossiers d'analyse personnalisés** et **dossiers d'apps épinglés** (sélecteur natif, profondeur par dossier, filtres par lecteur, exclusions, badges d'origine/confiance avec masquage sûr pour les dossiers heuristiques), la **vérification d'emplacement après mise à jour** et les **sauvegardes pré-mise à jour basées sur manifeste**, une action principale par ligne plus menus débordants et contextuels, un onglet **Favoris**, une **Liste d'ignorés** (apps ignorées et versions sautées distinctes des apps épinglées), un **Détecteur de doublons** (préserve `%AppData%` partagé) et l'inspection des résidus de **Désinstallation propre**.
- **Centre de mises à jour sûr, préservation des dossiers et gardes intelligents** — Par défaut **Me notifier** (**Mise à jour auto silencieuse** optionnelle), **préserve les emplacements d'installation personnalisés lors des mises à jour** via WinGet (`--location`), mises à niveau propres, élevées UAC et portables GitHub sur place (motifs de préservation des données configurables, instantanés de sécurité, verrouillage d'emplacement et racine par défaut globale), prévisualise les lots dans **Vérifier le plan de mise à jour** (versions, source, portée, dossier préservé/verrouillé, UAC, apps actives, changement d'installateur), ignore par défaut les auto-mises à jour et `Microsoft.Edge`, et respecte les gardes Jeu/Plein écran, Réseau mesuré, Économiseur de batterie et Heures calmes.
- **File d'activité et terminal en direct** — Les mises à jour actives basculent proprement de **Mises à jour** vers la **File d'activité**, regroupées en *Actives & en file*, *Attention requise* et *Terminées* avec **Tout annuler**, **Annuler** individuel, concurrence (`1`–`5`), pause/reprise, réessai/réessai admin/mise à niveau propre, redémarrages sûrs pour l'auto-mise à jour et tiroir de terminal à défilement automatique intelligent.
- **Santé des sources, atelier de hooks et recherche de paramètres** — Actualise automatiquement les buckets Scoop lors des vérifications en ligne, inclut un résumé de santé repliable et **Chemins d'exécution avancés**, nouvelle tentative par fournisseur, réparation des sources WinGet, synchro des pins WinGet, chemins d'outils personnalisés, **Recherche dans les paramètres** en direct et **Atelier de hooks PowerShell** (chips de variables d'environnement, portées d'opération, arrêt immédiat en cas d'échec, délai d'expiration et aperçu en mode simulation).
- **Gestionnaire de démarrage Windows** — Inspectez, activez/désactivez, épinglez et supprimez les clés Run du registre (y compris `WOW6432Node`), les dossiers de démarrage, les tâches planifiées à la session/au démarrage et les tâches MSIX, avec nettoyage des cibles manquantes.
- **Suivi réel de l'espace disque des applications** — Directement dans **Bibliothèque**, suit l'usage disque réel de chaque app réparti entre **Binaires**, **Données utilisateur** et **Cache & Temp** (zéro double comptage via soustraction parent-enfant) grâce au résolveur partagé `app_paths` (WinGet/Win32, Scoop en ignorant les jonctions `current`, Chocolatey, GitHub Portable et AppX/MSIX) et un pool d'arrière-plan Win32 `FindFirstFileExW` non bloquant (`THREAD_MODE_BACKGROUND_BEGIN`, protection reparse/cloud-placeholder, rapport partiel propre pour `WindowsApps`). Persiste les tailles dans SQLite (`app_footprint_cache`, TTL 24h + repli `~EstimatedSize` pour un affichage instantané), ajoute **Bandeau récapitulatif** (`apps · total · cache nettoyable` + **Réanalyser** + **Ouvrir le nettoyeur**), tri `Taille ↓` / `Taille ↑` / `Cache ↓`, filtre **Gros cache** (`> 250 Mo` ou `> 30%`), pastilles ambrées et tiroir **Répartition du stockage** avec barre empilée à 3 segments, badges de confiance, chemins exclus *"Possiblement liés"*, **Ouvrir dans l'Explorateur**, **Vider le cache** ciblé (rafraîchit et écrit un reçu) et **Désinstallation profonde**.
- **Nettoyeur de stockage et maintenance** — Écran latéral dédié **Nettoyeur de stockage**, manuel et à aperçu préalable, couvrant **Niveau 1 (Paquets & App Store) :** cache/journaux Altair, temp WinGet, caches Scoop/Chocolatey et restes orphelins ; **Niveau 2 (Fichiers inutiles Windows sûrs) :** Temp utilisateur (`>24h`), Temp système (`UAC`), vidages sur incident et WER (`UAC partiel`), caches de miniatures et shaders GPU, Windows Update et Optimisation de distribution (pause/redémarrage de `wuauserv` sous `UAC`) et Corbeille ; **Niveau 3 (Caches avancés et dev sur opt-in) :** caches HTTP/GPU de navigateurs (sans jamais toucher cookies/connexions, ignorés si en cours), caches dev (`cargo`, `npm`, `pnpm`, `yarn`, `pip`, `NuGet`, `Gradle`) et caches médias (`Discord`, `Slack`, `VS Code`, `Spotify`, `Steam`). Chaque catégorie inclut descriptions claires, badges de confiance/élévation (`Recommandé`, `Nettoyage sûr`, `Vérifier d'abord`, `Opt-In`, `Admin / UAC`, `UAC partiel`, `En cours`), aperçu dépliable par élément avec cases à cocher, fichiers verrouillés ignorés, revalidation de liste protégée partagée dans `altair-elevator.exe`, exclusions explicites (pas de nettoyeur de registre, `Prefetch`, booster RAM, cookies ni `Téléchargements`) et **Historique & reçus** JSON locaux.
- **Debloater et optimiseur de confidentialité Windows** — Écran dédié **Debloater** (5 onglets : *Vue d'ensemble & préréglages*, *Apps superflues*, *Confidentialité & IA*, *Système & UI*, *Instantanés & restauration*) piloté par des règles TOML déclaratives validées (`assets/debloat/*.toml`). Inclut recherche en direct dans les apps, réglages, registre, services et tâches ; badges de sécurité à 3 niveaux (`Sûr`/`Modéré`/`Avancé`) ; classification AppX à 3 voies avec réinstallation Store/WinGet cliquable (y compris depuis les instantanés) ; verrouillages immuables des composants protégés ; détection build Win10/11 et MDM ; détection de dérive après mise à jour ; aperçu diff avant application (avertissements de compatibilité, éléments ignorés et conseil de redémarrage) ; vérification post-application et fenêtre de résumé ; instantanés JSON fail-closed + fichiers `.reg` UTF-16LE ouvrables par double-clic (registre, services, tâches planifiées, fonctionnalités optionnelles + suivi de séquence de point de restauration) ; exécution `altair-elevator.exe` avec une seule invite UAC ; **Importer / Exporter le profil** `.toml` ; et restauration en 1 clic.
- **Points de restauration et gestionnaire de récupération** — Écran dédié **Récupération** et action de palette de commandes pour lister, créer et supprimer des points de restauration système Windows (`srclient.dll` + `Get-ComputerRestorePoint` via `altair-elevator.exe`), lancer l'assistant officiel (`rstrui.exe`) et Protection du système (`SystemPropertiesProtection.exe`), et accéder directement aux sauvegardes de quarantaine ou aux audits d'orphelins `Program Files`.
- **Sauvegardes, synchro des paramètres et packs** — Export/import des apps installées (`.toml`, UniGetUI `.ubundle`/`.json`, WinGet JSON, PowerShell `.ps1`), sauvegardes locales planifiées avec synchro optionnelle GitHub Secret Gist et **sauvegarde, export ou import des paramètres** (`.toml`, avec sauvegarde auto avant import et exclusion des jetons du Gestionnaire d'identifiants).
- **Personnalisation native et localisation** — 14 thèmes intégrés (dont **Glass**, **Milk**, **Chai**, **Coffee**, **Retro**, **CRT**, **Cyberpunk** et **Hacker**) plus import/export de presets `.toml` ; les presets appliquent leur accent et fond recommandés verrouillés, tandis que les modifications se dupliquent automatiquement vers un thème **Custom** local (**Enregistrer dans les thèmes**, **Exporter .toml**, **Réinitialiser**) ; fonds Mica/Acrylic/Solid, synchro d'accent Windows, mise à l'échelle 90%–115%, densité unifiée `Compacte` / `Confortable` / `Spacieuse` dans **Bibliothèque**, **Mises à jour**, **File** et **Démarrage**, barre latérale groupée (**Store**, **Gérer**, **Système**, **App**), actions rapides de la palette de commandes (`Ctrl+K`), raccourcis reconfigurables (dont `Alt+Gauche` pour revenir), rappel visuel des raccourcis en maintenant `Ctrl` (ou touche personnalisée), section **Contributeurs de la communauté** multi-dépôts dans **À propos** (rangs, tampons et badges de mainteneur sur app, catalogue et site web), rappel optionnel de soutien solo-dev (tous les 15 jours, masquable définitivement dans les Paramètres), mode Mouvement réduit et 12 langues (`en-US`, `de-DE`, `es-ES`, `fr-FR`, `hi-IN`, `it-IT`, `ja-JP`, `pt-BR`, `th-TH`, `uk-UA`, `zh-CN`, `zh-TW`).
- **Élévation à moindre privilège et sécurité locale** — Fonctionne sans privilèges en utilisateur standard ; seules les opérations machine passent par l'utilitaire autorisé `altair-elevator.exe` via UAC. Les installations Scoop utilisateur ne demandent jamais d'élévation. La vérification SHA-256 échoue de manière fermée (fail-closed) lors des mises à jour du catalogue et de l'application (les fichiers invalides sont refusés), et les jetons sont stockés dans le Gestionnaire d'identifiants Windows.

## Téléchargement et installation

Récupérez la dernière version depuis [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest) :

| Distribution | Idéal pour | Détails |
| :--- | :--- | :--- |
| **Installateur** (`altair-vX.Y.Z-windows-x64-setup.exe`) | La plupart des utilisateurs | Intégration au menu Démarrer, démarrage auto et ajout CLI au `PATH` en option, désinstallation standard. |
| **ZIP portable** (`altair-vX.Y.Z-windows-x64-portable.zip`) | Usage portable / isolé | Inclut le marqueur `altair.portable` ; conserve config, catalogue et cache dans `./data` et `./cache`. |

> [!NOTE]
> Les binaires ne sont pas signés Authenticode ; Windows SmartScreen peut donc avertir sur les nouvelles versions. Vérifiez l'intégrité via `SHA256SUMS.txt` (`Get-FileHash <fichier> -Algorithm SHA256`), le rapport ClamAV/VirusTotal sur la page de release ou `gh attestation verify <fichier> --repo dcryptoniun/AltairAppStore`.

## Sources de paquets prises en charge

| Catégorie | Sources |
| :--- | :--- |
| **Bureau & Store** | **WinGet**, **Microsoft Store** (`msstore`, frameworks exclus), **Scoop** (sans privilèges), **Chocolatey** (UAC), **GitHub Releases** (installateur/portable et suivi d'apps non gérées) |
| **Outils de dev globaux** | **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery** (`CurrentUser`), **Bun**, **pip** *(désactivé par défaut)*, **vcpkg** *(désactivé par défaut)* |
| **Inventaire uniquement** | **Registre Windows (ARP)** affiche les apps de bureau existantes aux côtés des fournisseurs gérés |

Les fournisseurs d'outils développeur ne gèrent que les toolchains **globales** et ne touchent jamais aux environnements virtuels ni aux lockfiles locaux des projets.

## Interface en ligne de commande (CLI)

La CLI Windows (`altair.com` / `altair.exe`) prend en charge le scripting et les vérifications planifiées en arrière-plan (ajoutez-la au `PATH` via l'installateur ou **Paramètres → Raccourcis**) :

```powershell
altair ui                                       # Lancer ou focaliser l'interface graphique
altair --version                                # Afficher la version d'Altair
altair doctor [--json]                          # Inspecter chemins, élévation, catalogue & fournisseurs
altair sync                                     # Synchroniser le catalogue distant & les buckets Scoop
altair check [--source <p>] [--json]            # Vérifier les mises à jour sur les sources actives
altair list [--updates] [--source <p>] [--json] # Inventaire local unifié ou mises à jour en attente
altair search <query> [--source <p>] [--limit <n>] [--json] # Rechercher dans le catalogue local (hors ligne)
altair clean scan [--age-hours <n>] [--json]    # Aperçu en lecture seule des fichiers & caches récupérables
altair clean receipts [--limit <n>] [--json]    # Voir les reçus locaux du nettoyeur de stockage
altair favorites [--json] [--export f.toml] [--force] # Voir ou exporter les favoris unifiés
altair release-check --source <gitlab|gitea|itchio|dolphin> --id <target> [--json] # Vérifier les hôtes externes
altair update --all                             # Exécuter toutes les mises à jour en mode headless
altair update --id Git.Git                      # Mettre à jour un paquet WinGet précis
altair update --id npm:@typescript/native-preview
altair export --format toml --out apps.toml     # Exporter (toml | winget-json | ps1)
altair debloat status [--json]                  # Score de propreté, build OS & nombre de bloatwares
altair debloat presets                          # Lister les préréglages de debloat
altair debloat plan --preset safe-recommended   # Aperçu diff à sec (ou --profile file.toml)
altair debloat apply --preset safe-recommended  # Instantané, appliquer & vérifier (--no-restore-point, --yes)
altair debloat import profile.toml [--apply]    # Valider/prévisualiser (ou appliquer) un profil enregistré
altair debloat undo --latest                    # Restaurer le dernier instantané (UAC unique)
altair debloat export profile.toml              # Exporter le profil des réglages appliqués
```

Codes de sortie : `0` succès / à jour · `1` échec · `2` arguments/ID invalides · `3` fournisseur indisponible · `4` échec partiel du lot.  
Options de fenêtre : `--minimized`, `--open-window`, `--background-check`, `--open-uri altair://updates` (`updates`, `queue`, `home`, `app/<slug>`, `install?id=<id>&source=<provider>`).

## Badges développeur

Si votre application est listée dans [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog), intégrez un badge **Listed on Altair** ou **Install with Altair** dans votre README, documentation ou site web. Utilisez le générateur interactif sur **[altair.gerstudio.com/docs#badges](https://altair.gerstudio.com/docs#badges)** pour copier les extraits Markdown, HTML, reStructuredText, AsciiDoc ou BBCode en 7 couleurs (`sky`, `indigo`, `emerald`, `slate`, `violet`, `amber`, `rose`).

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

- Le lien avec `?launch=1` reste sûr en HTTPS sur GitHub/GitLab/PyPI, tente d'ouvrir votre app directement dans Altair (`altair://app/<slug>` dès v0.6.3+) et bascule proprement vers la page web de votre app si Altair n'est pas installé.
- URLs SVG statiques : `/badge.svg` (sky compact par défaut, `102×20`), `/badges/listed-<color>.svg` (`102×20`), `/badges/install-<color>.svg` (`114×20`), `/badges/listed-<color>-md.svg` (`152×36`), `/badges/install-<color>-md.svg` (`164×36`), `/badges/listed-<color>-lg.svg` (`220×54`) et `/badges/install-<color>-lg.svg` (`236×54`).
- Les PR externes d'ajout d'apps dans [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) reçoivent aussi automatiquement un extrait de badge README repliable optionnel après fusion.
- Pas encore listé ? [Soumettez une PR](https://github.com/dcryptoniun/altair-catalog/blob/main/CONTRIBUTING.md) ou [proposez votre app](https://github.com/dcryptoniun/altair-catalog/issues/new/choose) dans [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog).

## Compiler depuis les sources

Nécessite Windows 10/11, [rustup](https://rustup.rs/) (épinglé via [`rust-toolchain.toml`](rust-toolchain.toml)), Visual Studio Build Tools (charge C++ + Windows SDK) et WinGet.

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
# Compiler l'installateur (requiert Inno Setup) : .\packaging\windows\build-installer.ps1
```

## Structure du projet

| Crate | Responsabilité |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | Modèles de domaine, paramètres (sauvegarde/export/import `.toml`), thèmes, Fluent i18n, bundles |
| [`altair-catalog`](crates/altair-catalog) | Base SQLite + FTS5, parseur `source2.msix`, synchronisation SHA-256 du catalogue |
| [`altair-pm`](crates/altair-pm) | Fournisseurs, inventaire registre, utilitaire d'élévation, nettoyage, gardes, sauvegardes |
| [`altair-app`](crates/altair-app) | Interface bureau GPUI, état, CLI (`altair.com`), barre d'état, `altair-elevator.exe` |

## Contribution, sécurité & licence

- Consultez [CONTRIBUTING.md](CONTRIBUTING.md) pour la configuration/les PR et [SECURITY.md](SECURITY.md) pour l'architecture et le signalement privé de vulnérabilités.
- Proposez des apps sélectionnées sur [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog), ou contribuez aux traductions dans [`assets/locales/`](assets/locales/) et aux thèmes dans [`assets/themes/`](assets/themes/).
- Soutenir Altair : [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).
- Double licence [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE).

---

<p align="center">
  <a href="https://www.star-history.com/#dcryptoniun/AltairAppStore&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date&theme=dark" />
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" />
      <img alt="Historique des étoiles GitHub d'Altair App Store" src="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" width="100%" />
    </picture>
  </a>
</p>
