# Altair App Store — Traduction française (fr-FR)

## Navigation & Shell
nav-section-store = Boutique
nav-section-manage = Gérer
nav-section-system = Système
nav-section-app = Application
nav-discover = Découvrir
nav-browse = Parcourir
nav-packs = Packs de démarrage
nav-library = Bibliothèque
nav-updates = Mises à jour
nav-queue = File d'activité
nav-startup = Apps au démarrage
nav-logs = Journal d'activité
nav-settings = Paramètres
nav-support = Assistance
nav-about = À propos

## TitleBar & Common Actions
tb-search-placeholder = Rechercher des apps, outils ou ID WinGet...
tb-commands = Commandes ({ $shortcut })
tb-sponsor = Soutenir
tb-star-github = Étoiler sur GitHub
tb-whats-new = Nouveautés
tb-check-updates = Rechercher des mises à jour
action-get = Obtenir
action-install = Installer
action-update = Mettre à jour
action-installed = Installée
action-uninstall = Désinstaller
action-details = Détails
action-launch = Ouvrir
action-cancel = Annuler
action-retry = Réessayer
action-retry-admin = Réessayer en admin
action-pin = Épingler
action-unpin = Détacher
action-ignore = Ignorer
action-unignore = Ne plus ignorer
action-refresh = Actualiser
action-save = Enregistrer
action-clear = Effacer
action-select-all = Tout sélectionner
action-select-visible = Sélectionner visibles
action-install-selected = Installer la sélection ({ $count })
action-update-selected = Mettre à jour la sélection ({ $count })
action-ignore-selected = Ignorer la sélection ({ $count })
action-add-to-pack = Ajouter à un pack

## Discover & Browse
discover-stats = { $curated } apps sélectionnées • { $installed } installées sur ce PC
discover-updates-pill = { $count } mise(s) à jour prête(s)
browse-title-all = Toutes les applications
browse-summary = { $matched } apps trouvées ({ $curated } sélectionnées • { $total } indexées)
browse-rescan = Réanalyser
browse-sync-index = Synchroniser WinGet

## Updates
updates-all-up-to-date = Toutes vos applications sont à jour
updates-available-heading = { $count } mise(s) à jour disponible(s)
updates-subtitle = Tient compte des versions épinglées, paquets ignorés et apps à mise à jour automatique.
updates-check-now = Vérifier maintenant
updates-checking = Recherche en cours...
updates-update-all = Tout mettre à jour ({ $count })

## Settings
settings-title = Paramètres
settings-subtitle = Réglez l'apparence, les règles de mise à jour, l'installation, la langue et les raccourcis.
settings-tab-general = Général & Zone de notif.
settings-tab-appearance = Apparence
settings-tab-updates = Mises à jour & Sécurité
settings-tab-packages = Paquets & Scripts
settings-tab-logs = Journaux & File
settings-tab-backup = Sauvegarde
settings-tab-ignore = Liste d'exclusion
settings-tab-shortcuts = Raccourcis
settings-language-section = Langue & Localisation
settings-language-label = Langue d'affichage
settings-language-auto = Automatique (système : { $resolved })
settings-language-hint = Utilise les traductions Fluent (.ftl) avec repli automatique en anglais. Déposez vos fichiers .ftl dans %LocalAppData% pour tester directement.
settings-language-open-folder = Ouvrir le dossier des langues
settings-language-reload = Recharger les traductions


## Bibliothèque
library-title = Applications installées
library-summary = { $shown } affichées ({ $total } détectées sur ce PC)
library-rescan = Actualiser l'inventaire
library-rescanning = Actualisation...
library-export-bundle = Exporter le pack
library-show-all = Tout afficher ({ $count })
library-collapse = Réduire aux 150 premières
library-cleanup-title = Assistant de nettoyage — { $count } dossier(s) restant(s) pour { $app } ({ $mb } Mo au total)

## File d'activité
queue-title = File d'activité et journaux
queue-subtitle = Suivi des installations en direct, terminal épinglé et nettoyage automatique.
queue-empty = La file est vide. Installez ou mettez à jour une app pour suivre sa progression ici.
queue-clear-completed = Effacer terminées
queue-copy-diag = Copier le diagnostic
queue-terminal-title = FLUX TERMINAL EN DIRECT

## Démarrage Windows
startup-title = Applications au démarrage
startup-rescan = Réanalyser le démarrage

## Journaux d'audit
logs-title = Journal d'activité et historique
logs-export = Exporter le journal
logs-clear = Vider l'historique
logs-empty = Aucune activité ne correspond au filtre sélectionné.

## Packs, Assistance et Nouveautés
packs-title = Packs de démarrage et sélections perso
packs-subtitle = Créez vos propres packs d'apps, partagez des fichiers .toml ou installez tout en un clic.
support-title = Aide, bugs et suggestions
support-subtitle = Un souci ou une idée pour Altair ? Ouvrez un ticket sur GitHub : chaque retour est lu attentivement.
changelog-title = Mise à jour d'Altair et nouveautés

## À propos
about-subtitle = Store Windows open source en Rust pur avec GPUI par
about-free-forever = Toutes les fonctions essentielles restent gratuites à vie — sans abonnement ni télémétrie.
about-tile-build = Compilation & moteur
about-tile-license = Licence & vie privée
about-tile-catalog = Catalogue & sécurité
about-tile-help = Aide & retours
about-changelog-heading = Historique des versions et nouveautés
about-libs-heading = Bibliothèques et SDK tiers
about-libs-subtitle = Crates Rust open source, API Windows natives et outils de paquets intégrés à Altair App Store.
about-expand = Afficher
about-collapse = Masquer

## Paramètres complets
settings-stored-at = Enregistré dans { $path }
settings-stored-portable = Enregistré dans { $path } (Mode portable)
settings-profile-debug = Profil : Debug isolé
settings-profile-release = Profil : Release
settings-help-translate = Aider à traduire
settings-startup-section = Démarrage, zone de notification et alertes
settings-autostart = Lancer Altair automatiquement à l'ouverture de Windows
settings-startup-mode = Mode de lancement
settings-start-window = Ouvrir la fenêtre
settings-start-tray = Réduire dans la zone de notification
settings-close-tray = Réduire dans la zone de notification à la fermeture
settings-tray-dots = Afficher les pastilles d'état sur l'icône système
settings-enable-desktop-notifications = Activer les notifications de bureau
settings-enable-inapp-notifications = Activer les notifications intégrées
settings-toast-placement = Position des alertes
settings-toast-duration = Durée d'affichage
settings-banner-timer = Minuteur du bandeau
settings-manual-only = Manuel uniquement
settings-startup-registered = Démarrage Windows : Activé
settings-startup-not-registered = Démarrage Windows : Non enregistré
settings-priv-admin = Droits : Administrateur (UIPI actif)
settings-priv-user = Droits : Utilisateur standard
settings-relaunch-admin = Relancer en admin
settings-test-notification = Tester la notification
settings-hide-tray = Masquer dans le tray
settings-quit-altair = Quitter Altair
settings-storefront-section = Affichage du catalogue
settings-show-installed-discover = Afficher les apps déjà installées dans Découvrir
settings-show-installed-browse = Afficher les apps déjà installées dans Parcourir
settings-skip-self-updaters = Ignorer les apps à mise à jour automatique (Discord, VS Code, Chrome)
settings-check-edge-updates = Vérifier les mises à jour de Microsoft Edge via WinGet (déconseillé sur Edge intégré)
settings-appearance-section = Apparence, couleurs et animations
settings-themes-label = Thèmes intégrés et .toml personnalisés
settings-import-theme = Importer un thème .toml
settings-backdrop-label = Arrière-plan
settings-backdrop-mica = Mica (Win11)
settings-backdrop-acrylic = Acrylique
settings-backdrop-solid = Uni
settings-density-label = Densité des cartes
settings-density-compact = Compacte
settings-density-comfortable = Confortable
settings-density-spacious = Espacée
settings-search-width-label = Barre de recherche
settings-font-scale-label = Taille du texte
settings-accent-label = Couleur d'accent
settings-accent-default = Thème par défaut
settings-accent-apply = Appliquer Hex
settings-reduced-motion = Réduire les animations (désactiver les transitions)
settings-os-motion = Suivre les effets visuels d'animation de Windows
settings-sync-win-accent = Synchroniser l'accent avec Windows
settings-fetch-icons = Télécharger et mettre en cache les icônes automatiquement
settings-fetch-shots = Charger les captures d'écran sur la fiche produit
settings-updates-section = Mises à jour auto, planificateur et protections
settings-auto-update-detect = Mettre à jour automatiquement dès qu'une version est trouvée
settings-update-policy-label = Politique
settings-policy-manual = Manuel uniquement
settings-policy-notify = Me prévenir
settings-policy-silent = Auto silencieuse
settings-check-schedule-label = Fréquence
settings-bg-scheduler = Activer la vérification en arrière-plan via le Planificateur de tâches Windows
settings-self-update-label = Mise à jour d'Altair
settings-btn-check-altair = Vérifier les mises à jour d'Altair
settings-guard-gaming = Mettre en pause pendant un jeu ou en plein écran
settings-guard-metered = Mettre en pause sur connexion Wi-Fi/mobile limitée
settings-guard-battery = Mettre en pause sous 30% de batterie
settings-guard-quiet = Heures silencieuses ({ $start }–{ $end })
settings-quiet-window-label = Plage horaire
settings-auto-elevate = Demander l'élévation UAC en une seule fois pour les paquets admin
settings-recheck-now = Revérifier
settings-ignored-section = Mises à jour ignorées et versions passées
settings-providers-deps-section = Fournisseurs, sources et dépendances système
settings-providers-deps-subtitle = Activez vos sources, suivez l'état des analyses en direct, ouvrez les dossiers des outils et gérez WinGet, PowerShell, Scoop, Chocolatey et Git.
settings-btn-rescan-inventory = Actualiser l'inventaire
settings-btn-repair-winget = Réparer WinGet
settings-btn-repairing = Réparation...
settings-btn-sync-pins = Sync. épingles WinGet
settings-btn-syncing = Sync...
settings-btn-check-deps = Vérifier outils
settings-btn-checking = Vérification...
settings-source-github = GitHub Releases directes (Notes de version & indie FOSS)
settings-install-defaults-section = Options d'installation et stockage
settings-network-catalog-section = Réseau et sources du catalogue
settings-hooks-workbench-section = Hooks PowerShell et exécution
settings-scope-label = Portée par défaut
settings-scope-user = Utilisateur (sans UAC si possible)
settings-scope-machine = Machine (Tous les utilisateurs)
settings-arch-label = Architecture
settings-arch-auto = Auto
settings-prefer-scoop = Privilégier Scoop portable dès que disponible
settings-no-desktop-lnk = Ne pas créer de raccourcis sur le Bureau
settings-no-startmenu-lnk = Ne pas créer de raccourcis dans le Menu Démarrer
settings-interactive-installs = Lancer les installeurs en mode interactif par défaut
settings-skip-hash = Ignorer la vérification SHA-256 pour les fichiers personnalisés
settings-clean-uninstall = Proposer le nettoyage des dossiers restants après désinstallation
settings-parallel-queue-label = File parallèle
settings-btn-clear-cache = Vider le cache
settings-cache-limit-label = Limite du cache
settings-proxy-label = Proxy HTTP
settings-btn-apply-proxy = Appliquer proxy
settings-catalog-url-label = URL du catalogue
settings-btn-check-catalog = Vérifier le catalogue
settings-prefer-pwsh7 = Préférer PowerShell 7 (pwsh.exe) pour l'élévation et les scripts
settings-auto-sync-catalog = Synchroniser le catalogue distant (altair-catalog) au démarrage
settings-enable-hooks = Activer les scripts PowerShell pré/post-installation
settings-btn-save-hooks = Enregistrer scripts
settings-queue-section = Terminal de file d'attente et purge auto
settings-always-show-terminal = Toujours afficher le tiroir terminal dans la file d'activité
settings-queue-autoremove-desc = Nettoie automatiquement les anciennes tâches terminées de la file tout en conservant le journal d'activité.
settings-auto-remove-label = Nettoyer après
settings-removal-scope-label = Cible du nettoyage
settings-btn-clear-queue-now = Vider les tâches terminées
settings-audit-section = Journal d'activité persistant
settings-audit-summary = { $count } événement(s) enregistré(s) dans { $path } (modifications, installations, mises à jour et erreurs).
settings-btn-open-logs-page = Ouvrir le journal d'activité
settings-btn-export-audit = Exporter l'activité
settings-btn-clear-audit = Effacer l'historique
settings-shortcuts-section = Raccourcis clavier
settings-shortcuts-hint = Cliquez sur « Réassigner » puis pressez une touche (ex. Ctrl+B). Intégrés : Ctrl+1–Ctrl+9, Ctrl+0, Ctrl+L changent d'écran, Échap revient, F5 actualise.
settings-shortcut-sidebar = Afficher / masquer le menu latéral
settings-shortcut-refresh = Actualiser l'inventaire et les mises à jour
settings-shortcut-palette = Ouvrir la palette de commandes
settings-shortcut-search = Activer la barre de recherche
settings-btn-reset-shortcuts = Réinitialiser
settings-cli-section = CLI en ligne de commande et automatisation
settings-btn-add-path = Ajouter au PATH Windows
settings-btn-remove-path = Retirer du PATH
settings-btn-copy = Copier

logs-subtitle = { $count } événement(s) enregistré(s) — historique des installations, mises à jour et réglages (séparé de la console et des logs de diagnostic).
support-activity-logs-title = Journal d'activité
support-activity-logs-desc = Historique persistant des installations, mises à jour, désinstallations, réglages et erreurs (distinct des sorties console de la file et des diagnostics système).
support-activity-logs-open = Ouvrir le journal d'activité
about-tile-help-sub = Tickets, Activité & Diagnostics
settings-btn-open-folder = Ouvrir le dossier
settings-audit-retention-label = Purge auto des journaux
support-faq-title = Foire aux questions (FAQ)
support-faq-subtitle = Réponses rapides sur SmartScreen, l'élévation UAC, le suivi GitHub Releases, les applications non gérées et la désinstallation propre.
about-repos-heading = Dépôts associés
about-repos-subtitle = Site web officiel et catalogue communautaire qui alimentent Altair App Store.
about-repo-website-title = Site web Altair
about-repo-website-desc = Portail officiel Astro pour les téléchargements, la doc CLI et les notes de version (altair.gerstudio.com).
about-repo-catalog-title = Catalogue communautaire
about-repo-catalog-desc = Manifestes Windows vérifiés, packs de démarrage et flux SQLite nocturnes contrôlés par SHA-256.
about-repo-open-btn = Ouvrir le dépôt

browse-sort-popular = Tri : Populaire
browse-sort-az = Tri : A–Z
browse-sort-updated = Tri : Récents
browse-cat-all = Tout
browse-flt-foss = Open Source
browse-flt-portable = Portable
browse-flt-noadmin = Sans droits admin
browse-flt-verified = Vérifié
browse-flt-notelemetry = Sans télémétrie
browse-flt-selfupdate = Mise à jour auto
browse-flt-raw = Toutes sources (WinGet)
browse-status-default = État : Par défaut
browse-status-not-installed = État : Non installées
browse-status-installed = État : Installées
browse-src-curated = Source : Recommandée
browse-src-all = Source : Toutes
browse-reset-filters = Réinitialiser les filtres
browse-select-visible = Tout sélectionner

## Sources de paquets, Outils Dev & PAT GitHub
settings-sources-section = Sources de paquets activées et authentification GitHub
settings-sources-subtitle = Activez les sources bureau et les chaînes d'outils globales, et suivez l'état des analyses.
settings-dev-tools-heading = Fournisseurs d'outils de développement globaux
settings-dev-tools-scope-note = Portée globale uniquement — Altair ne lit ni ne modifie les virtualenvs locaux, node_modules ou .config/dotnet-tools.json. Sans droits admin par défaut.
settings-github-pat-heading = Authentification API GitHub (Optionnel, recommandé)
settings-github-pat-info = Les requêtes GitHub non authentifiées partagent 60 appels/h par IP. Ajouter un jeton personnel en lecture seule sur dépôts publics (optionnel mais recommandé — chiffré dans le Gestionnaire d'identification Windows) porte le quota à 5 000/h.


## Empty States & Contextual Feedback
empty-filtered-title = Rien ne correspond à ces filtres.
empty-clear-filters-cta = Effacer les filtres
empty-clear-search-cta = Effacer la recherche
empty-provider-unavailable-title = Cette source est actuellement indisponible.
empty-offline-title = Vous êtes hors ligne.
empty-offline-desc = Vous êtes hors ligne. La reconnexion s'effectuera dès le retour du réseau.
empty-scan-failed-title = Impossible de terminer cette analyse.
empty-scan-failed-desc = Une ou plusieurs sources activées ont échoué. Développez l'état des sources ci-dessus ou relancez l'analyse.
empty-scan-failed-cta = Relancer l'analyse

loading-initial-title = Préparation en cours...
loading-initial-desc = Préparation de vos applications et des informations de paquets.
loading-sources-title = Vérification de vos sources logicielles
loading-sources-desc = Recherche de mises à jour disponibles parmi les sources activées.
loading-catalog-title = Actualisation du catalogue
loading-catalog-desc = Mise à jour des fiches d'applications et des index de recherche.
loading-startup-desc = Analyse du Registre Windows, des dossiers Démarrage, des tâches planifiées et des apps empaquetées.

empty-queue-status = FILE INACTIVE
empty-queue-idle-title = Tout est calme côté installations.
empty-queue-idle-desc = Aucune tâche active pour l'instant. Lorsque vous installez ou mettez à jour une app, sa progression et la sortie de commande apparaîtront ici.
empty-queue-idle-cta = Découvrir les apps
empty-queue-filtered-title = Aucune tâche ne correspond à cette vue.
empty-queue-filtered-desc = Aucune tâche ne correspond au filtre de statut actif.
empty-queue-filtered-cta = Afficher toutes les tâches

empty-updates-clean-title = Tout est à jour.
empty-updates-clean-desc = Vos applications installées sont à niveau. Nous vous avertirons dès qu'une mise à jour sera disponible.
empty-updates-clean-cta = Vérifier les mises à jour
empty-updates-filtered-desc = Effacez le filtre de source ou d'écosystème pour voir toutes les mises à jour disponibles.
empty-updates-filtered-cta = Toutes les sources
empty-updates-queued-title = Toutes les mises à jour sont dans la file d'activité
empty-updates-queued-desc = La progression des téléchargements et installations actifs s'affiche dans la file d'activité.
empty-updates-queued-cta = Ouvrir la file d'activité
empty-updates-suppressed-title = Aucune mise à jour active pour le moment
empty-updates-suppressed-desc = { $count } application(s) exclue(s) ou version(s) ignorée(s) sont masquées dans cette liste.
empty-updates-suppressed-cta = Gérer les exclusions ({ $count })

empty-library-title = Votre collection commence ici.
empty-library-desc = Les applications installées apparaîtront ici dès qu'Altair aura analysé votre système.
empty-library-cta = Analyser les apps installées
empty-library-filtered-desc = Essayez de réinitialiser les filtres de la bibliothèque ou de modifier votre recherche.
empty-duplicates-title = Aucune installation en double détectée.
empty-duplicates-filtered-desc = Aucun groupe de doublons ne correspond à votre filtre actuel.
empty-duplicates-desc = Les runtimes côte à côte (VC++ Redistributable, SDK .NET, Python) et canaux Insiders/Canary sont exclus automatiquement.

empty-discover-title = Les meilleurs logiciels vous attendent.
empty-discover-desc = Explorez des applications utiles, découvrez de nouveaux outils et composez votre configuration idéale.
empty-discover-cta = Parcourir les apps

empty-browse-title = Aucun résultat pour cette recherche.
empty-browse-desc = Essayez un autre nom, identifiant de paquet ou mot-clé. Vous pouvez aussi effacer certains filtres.
empty-browse-filtered-desc = Aucune application ne correspond aux filtres de catégorie ou d'attribut actifs.

empty-startup-title = Un démarrage Windows tout en calme.
empty-startup-desc = Aucune entrée de démarrage détectée sur ce système.
empty-startup-filtered-desc = Aucune entrée de démarrage trouvée pour cette vue.
empty-startup-cta = Réanalyser le démarrage

empty-ignore-overview-title = Aucune app laissée de côté.
empty-ignore-overview-desc = Les applications et versions ignorées que vous excluez des mises à jour apparaîtront ici.
empty-ignore-apps-title = Aucune application ignorée actuellement.
empty-ignore-apps-filtered-title = Aucune application ignorée ne correspond à votre recherche.
empty-ignore-apps-desc = Ouvrez le menu (…) d'une ligne dans Bibliothèque ou Mises à jour puis choisissez « Ignorer les mises à jour ».
empty-ignore-skipped-title = Aucune version ignorée.
empty-ignore-skipped-filtered-title = Aucune version ignorée ne correspond à votre recherche.
empty-ignore-skipped-desc = Dans Mises à jour, ouvrez le menu (…) d'une mise à jour et choisissez « Ignorer cette version ».
empty-ignore-search-desc = Effacez ou modifiez la recherche en haut pour afficher toutes les exclusions.

empty-logs-title = Rien à signaler pour l'instant.
empty-logs-desc = Les installations, mises à jour, désinstallations et changements de paramètres s'afficheront ici.
empty-logs-filtered-desc = Aucun événement du journal ne correspond aux filtres actifs.

empty-backup-title = Votre première sauvegarde n'attend que vous.
empty-backup-desc = Enregistrez à tout moment un instantané local .toml ou .ubundle de vos applications et préférences.
empty-backup-cta = Sauvegarder maintenant
# Deep Uninstaller & Quarantine
uninst-confirm-cancel = Annuler
uninst-confirm-start = Lancer la désinstallation
uninst-confirm-dry-run = Lancer la simulation
uninst-confirm-force = Analyser et forcer la suppression
uninst-opt-restore-point = Créer un point de restauration Windows
uninst-opt-silent-fallback = Désinstaller en silence (mode interactif en secours)
uninst-opt-close-running = Fermer automatiquement les processus actifs
uninst-opt-scan-leftovers = Rechercher les résidus après désinstallation
uninst-opt-dry-run = Simuler uniquement (aucun fichier supprimé)
uninst-quarantine-title = Sauvegardes de désinstallation et quarantaine
uninst-quarantine-restore = Restaurer
uninst-quarantine-purge = Purger les expirées
uninst-audit-program-files = Auditer Program Files
nav-recovery = Points de restauration
recovery-title = Points de restauration et récupération
recovery-subtitle = Créez, consultez et gérez les points de restauration Windows ainsi que les sauvegardes en quarantaine d'Altair.
recovery-open-rstrui = Ouvrir la restauration
recovery-create-title = Créer un point de restauration manuel
recovery-create-cta = Créer le point

# Windows Debloater
nav-debloater = Débloater
debloat-title = Débloater Windows & confidentialité
debloat-subtitle = Réduisez la télémétrie, les publicités, l'IA et les apps promo en toute sécurité avec aperçu et restauration.

# --- v0.7.0 Localization Expansion ---
common-cancel = Annuler
common-clear = Effacer
common-details = Détails
common-installed = Installé
common-not-installed = Non installé
common-selected-count = { $count } sélectionnés
discover-browse-all = Parcourir toutes les apps
discover-explore-pack = Explorer le pack
discover-favorites-title = Vos favoris ({ $count })
discover-favorites-view-all = Voir tout dans Parcourir →
discover-featured-pack-badge = PACK DE DÉMARRAGE À LA UNE
discover-featured-today-badge = Renouvelé chaque jour
discover-featured-today-subtitle = Quatre applications choisies automatiquement chaque jour
discover-featured-today-title = À la une aujourd'hui
discover-install-all = Tout installer ({ $count })
discover-install-selected = Installer la sélection ({ $count })
discover-save-as-pack = Enregistrer en pack
discover-scanning-banner = Analyse des apps Windows installées et recherche de mises à jour...
donation-banner-dismiss = Fermer
donation-banner-donate = Faire un don
donation-banner-message = Altair est développé en solo — gratuit et sans pub. S'il vous fait gagner du temps, un petit don aide à le faire vivre !
donation-banner-never = Ne plus me le rappeler
palette-apps-header = APPLICATIONS (Sélection + WinGet en direct)
palette-apps-searching = APPLICATIONS (Recherche WinGet...)
palette-check-updates = Vérifier / Lancer les mises à jour
palette-density-comfortable = Densité : Confortable
palette-density-compact = Densité : Compacte
palette-density-spacious = Densité : Aérée
palette-favorites = ★ Favoris ({ $count })
palette-footer-hint = Entrée : ouvrir • Alt+Gauche : retour • Échap : fermer
palette-go-library = Aller à la Bibliothèque
palette-ignore-list = Liste ignorée
palette-open-settings = Ouvrir les Paramètres
palette-quick-actions = ACTIONS RAPIDES
sc-hud-back = Retour / Fermer
sc-hud-close = Fermer / Retour
sc-hud-hold-hint = Maintenir { $key } • Échap pour masquer
sc-hud-logs = Journaux d'activité
sc-hud-palette = Palette de commandes
sc-hud-refresh = Actualiser
sc-hud-screens = Changer d'écran
sc-hud-search = Rechercher
sc-hud-sidebar = Afficher/masquer le volet
sc-hud-title = RACCOURCIS CLAVIER
settings-btn-copy-diag = Copier le diagnostic
settings-btn-open-logs-folder = Ouvrir le dossier des logs
settings-donation-disable-hint = Désactivé par défaut afin d'afficher un rappel poli tous les 15 jours. Activez cette option pour le masquer définitivement.
settings-donation-disable-label = Ne plus me rappeler de faire un don
settings-logs-privacy-badge = Local uniquement
settings-logs-privacy-desc = Tous les journaux d'activité, sorties de la file et diagnostics restent strictement sur votre PC et ne sont jamais envoyés automatiquement. La purge automatique (15 j / 14 j) limite l'espace disque.
settings-logs-privacy-title = Confidentialité 100 % locale et signalement
settings-nav-shortcuts-desc = Les raccourcis intégrés suivent l'ordre du volet latéral. Maintenez votre touche d'affichage pour voir les touches directement dans l'interface :
settings-nav-shortcuts-section = Raccourcis de navigation
settings-shortcut-back = Revenir en arrière
settings-shortcut-overlay-custom = Touche personnalisée
settings-shortcut-overlay-desc = Maintenez cette touche (par défaut : Ctrl) pour afficher les badges de raccourcis dans le volet latéral, la barre de titre et un bandeau récapitulatif.
settings-shortcut-overlay-key = Touche :
settings-shortcut-overlay-press = Appuyez sur une touche... (Échap annuler)
settings-shortcut-overlay-section = Indices de raccourcis à l'écran
settings-support-section = Soutien et rappels
support-card-all-cta = Voir toutes les issues GitHub
support-card-all-desc = Consultez les discussions, bugs connus et correctifs prévus sur GitHub avant de publier.
support-card-all-title = Parcourir les issues ouvertes
support-card-app-cta = Suggérer une application
support-card-app-desc = Recommandez une excellente app Windows gratuite ou open source pour le catalogue Altair.
support-card-app-title = Proposer une app
support-card-bug-cta = Ouvrir le formulaire de bug
support-card-bug-desc = Signalez les plantages, erreurs WinGet/Scoop, soucis d'interface ou de démarrage.
support-card-bug-title = Signaler un bug
support-card-feat-cta = Proposer une fonctionnalité
support-card-feat-desc = Suggérez de nouvelles fonctionnalités, raccourcis clavier ou packs de démarrage.
support-card-feat-title = Demander une fonctionnalité
support-header-badge = ISSUES GITHUB • SUPPORT COMMUNAUTAIRE
about-contributors-heading = Contributeurs de la communauté
about-contributors-subtitle = Merci à toutes celles et ceux qui améliorent Altair App Store par du code, des traductions et la curation.
about-contributors-empty = Soyez le premier ici ! Ouvrez une PR pour un correctif, une fiche d’app ou une traduction sur GitHub.
about-contributors-cta = Contribuer
