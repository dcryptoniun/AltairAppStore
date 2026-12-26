# Altair App Store — Traducción al Español (es-ES)

## Navigation & Shell
nav-section-store = Tienda
nav-section-manage = Administrar
nav-section-system = Sistema
nav-section-app = Aplicación
nav-discover = Descubrir
nav-browse = Explorar
nav-packs = Paquetes Iniciales
nav-library = Biblioteca
nav-updates = Actualizaciones
nav-queue = Cola de Actividad
nav-startup = Apps de Inicio
nav-logs = Registro de Actividad
nav-settings = Ajustes
nav-support = Soporte
nav-about = Acerca de

## TitleBar & Common Actions
tb-search-placeholder = Buscar apps, herramientas o IDs de WinGet...
tb-commands = Comandos ({ $shortcut })
tb-sponsor = Patrocinar
tb-star-github = Estrella en GitHub
tb-whats-new = Novedades
tb-check-updates = Buscar Actualizaciones
action-get = Obtener
action-install = Instalar
action-update = Actualizar
action-installed = Instalada
action-uninstall = Desinstalar
action-details = Detalles
action-launch = Abrir
action-cancel = Cancelar
action-retry = Reintentar
action-retry-admin = Reintentar como Admin
action-pin = Fijar
action-unpin = Desfijar
action-ignore = Ignorar
action-unignore = Dejar de ignorar
action-refresh = Actualizar lista
action-save = Guardar
action-clear = Limpiar
action-select-all = Seleccionar Todo
action-select-visible = Seleccionar Visibles
action-install-selected = Instalar Selección ({ $count })
action-update-selected = Actualizar Selección ({ $count })
action-ignore-selected = Ignorar Selección ({ $count })
action-add-to-pack = Guardar en Paquete

## Discover & Browse
discover-stats = { $curated } apps seleccionadas • { $installed } instaladas en el PC
discover-updates-pill = { $count } actualización(es) lista(s)
browse-title-all = Todas las Aplicaciones
browse-summary = { $matched } apps coincidentes ({ $curated } seleccionadas • { $total } indexadas)
browse-rescan = Volver a escanear
browse-sync-index = Sincronizar Índice WinGet

## Updates
updates-all-up-to-date = Todas las apps están actualizadas
updates-available-heading = { $count } actualización(es) disponible(s)
updates-subtitle = Respeta versiones fijadas, paquetes ignorados, versiones omitidas y apps autoactualizables.
updates-check-now = Buscar Ahora
updates-checking = Buscando...
updates-update-all = Actualizar Todo ({ $count })

## Settings
settings-title = Ajustes
settings-subtitle = Configura apariencia, políticas de actualización, opciones de instalación, idioma y atajos.
settings-tab-general = General y Bandeja
settings-tab-appearance = Apariencia
settings-tab-updates = Actualizaciones y Guardias
settings-tab-packages = Paquetes y Hooks
settings-tab-logs = Registros y Cola
settings-tab-backup = Copia de seguridad
settings-tab-ignore = Lista de ignorados
settings-tab-shortcuts = Atajos
settings-language-section = Idioma y Localización
settings-language-label = Idioma de Pantalla
settings-language-auto = Automático del Sistema ({ $resolved })
settings-language-hint = Usa traducciones Fluent (.ftl) con respaldo automático en inglés. Añade archivos .ftl en %LocalAppData% para previsualizar sin recompilar.
settings-language-open-folder = Abrir Carpeta de Idiomas
settings-language-reload = Recargar Traducciones


## Biblioteca
library-title = Biblioteca Instalada
library-summary = { $shown } mostradas ({ $total } detectadas en Windows)
library-rescan = Actualizar Inventario
library-rescanning = Actualizando...
library-export-bundle = Exportar Paquete
library-show-all = Mostrar todo ({ $count })
library-collapse = Reducir a 150
library-cleanup-title = Asistente de Desinstalación Limpia — { $count } carpeta(s) residual(es) de { $app } ({ $mb } MB en total)

## Cola de Actividad
queue-title = Cola de Actividad y Registros
queue-subtitle = Operaciones en tiempo real, terminal fijada abajo y limpieza automática.
queue-empty = La cola está vacía. Instala o actualiza cualquier app para ver el progreso y la consola aquí.
queue-clear-completed = Limpiar Completadas
queue-copy-diag = Copiar Diagnóstico
queue-terminal-title = CONSOLA EN VIVO

## Apps de Inicio
startup-title = Apps de Inicio de Windows
startup-rescan = Reanalizar Inicio

## Registros de Auditoría
logs-title = Registro de Actividad e Historial
logs-export = Exportar Registro
logs-clear = Borrar Historial
logs-empty = No hay eventos de actividad que coincidan con el filtro.

## Paquetes, Soporte y Novedades
packs-title = Paquetes Iniciales y Bundles Propios
packs-subtitle = Crea paquetes de apps a tu medida, comparte archivos .toml o importa e instala todo en un clic.
support-title = Ayuda, Errores y Sugerencias
support-subtitle = ¿Encontraste un fallo o tienes una idea para Altair? Abre un ticket en GitHub; leemos todos los avisos.
changelog-title = Autoactualización y Cambios de Altair

## Acerca de
about-subtitle = Tienda de apps de código abierto para Windows en Rust puro y GPUI por
about-free-forever = Todas las funciones principales serán siempre gratis — sin muros de pago ni telemetría.
about-tile-build = Compilación y entorno
about-tile-license = Licencia y privacidad
about-tile-catalog = Catálogo y seguridad
about-tile-help = Ayuda y comentarios
about-changelog-heading = Historial de versiones y novedades
about-libs-heading = Bibliotecas y SDK de terceros
about-libs-subtitle = Crates de Rust, APIs nativas de Windows y herramientas de paquetes que impulsan Altair App Store.
about-expand = Mostrar
about-collapse = Ocultar

## Ajustes ampliados
settings-stored-at = Guardado en { $path }
settings-stored-portable = Guardado en { $path } (Modo Portable)
settings-profile-debug = Perfil: Depuración aislada
settings-profile-release = Perfil: Versión final
settings-help-translate = Ayudar a traducir
settings-startup-section = Inicio, bandeja y notificaciones
settings-autostart = Iniciar Altair automáticamente al iniciar sesión en Windows
settings-startup-mode = Modo de inicio
settings-start-window = Abrir ventana al iniciar
settings-start-tray = Iniciar minimizado en la bandeja
settings-close-tray = Minimizar a la bandeja del sistema al cerrar la ventana
settings-tray-dots = Mostrar puntos de estado en el icono de la bandeja
settings-enable-desktop-notifications = Activar notificaciones de escritorio
settings-enable-inapp-notifications = Activar notificaciones en la app
settings-toast-placement = Posición de avisos
settings-toast-duration = Duración de avisos
settings-banner-timer = Temporizador del banner
settings-manual-only = Solo manual
settings-startup-registered = Inicio de Windows: Registrado
settings-startup-not-registered = Inicio de Windows: No registrado
settings-priv-admin = Privilegios: Administrador (UIPI activo)
settings-priv-user = Privilegios: Usuario estándar
settings-relaunch-admin = Reiniciar como admin
settings-test-notification = Probar notificación
settings-hide-tray = Ocultar en bandeja
settings-quit-altair = Salir de Altair
settings-storefront-section = Catálogo y pantalla principal
settings-show-installed-discover = Mostrar apps instaladas en Descubrir
settings-show-installed-browse = Mostrar apps instaladas en Explorar
settings-skip-self-updaters = Omitir apps que se actualizan solas (Discord, VS Code, Chrome)
settings-check-edge-updates = Buscar actualizaciones de Microsoft Edge mediante WinGet (no recomendado en Edge integrado)
settings-appearance-section = Apariencia, colores y movimiento
settings-themes-label = Temas integrados y .toml personalizados
settings-import-theme = Importar tema .toml
settings-backdrop-label = Fondo de ventana
settings-backdrop-mica = Mica (Win11)
settings-backdrop-acrylic = Acrílico
settings-backdrop-solid = Sólido
settings-density-label = Densidad de tarjetas
settings-density-compact = Compacta
settings-density-comfortable = Cómoda
settings-density-spacious = Amplia
settings-search-width-label = Barra de búsqueda
settings-font-scale-label = Escala de texto
settings-accent-label = Color de acento
settings-accent-default = Predeterminado
settings-accent-apply = Aplicar Hex
settings-reduced-motion = Movimiento reducido (desactivar animaciones)
settings-os-motion = Respetar las preferencias de animación de Windows
settings-sync-win-accent = Sincronizar acento con la personalización de Windows
settings-fetch-icons = Descargar y guardar iconos reales automáticamente
settings-fetch-shots = Descargar capturas automáticamente en Detalles
settings-updates-section = Actualizaciones automáticas, programación y guardias
settings-auto-update-detect = Actualizar aplicaciones automáticamente en cuanto se detecten
settings-update-policy-label = Política de actualización
settings-policy-manual = Solo manual
settings-policy-notify = Avisarme
settings-policy-silent = Automática silenciosa
settings-check-schedule-label = Frecuencia
settings-bg-scheduler = Activar comprobación en segundo plano con el Programador de tareas de Windows
settings-self-update-label = Autoactualización de Altair
settings-btn-check-altair = Buscar actualización de Altair
settings-guard-gaming = Pausar si hay un juego o app en pantalla completa
settings-guard-metered = Pausar en redes Wi-Fi o móviles de uso medido
settings-guard-battery = Pausar con ahorro de batería (<30%)
settings-guard-quiet = Horas de silencio ({ $start }–{ $end })
settings-quiet-window-label = Franja horaria
settings-auto-elevate = Elevar automáticamente paquetes de administrador (UAC único/por lote)
settings-recheck-now = Volver a comprobar
settings-ignored-section = Actualizaciones ignoradas y versiones omitidas
settings-providers-deps-section = Proveedores, Fuentes y Dependencias del Sistema
settings-providers-deps-subtitle = Activa fuentes, revisa su estado en vivo, abre carpetas de herramientas e instala o actualiza WinGet, PowerShell, Scoop, Chocolatey y Git.
settings-btn-rescan-inventory = Reescaneo de inventario
settings-btn-repair-winget = Reparar fuentes WinGet
settings-btn-repairing = Reparando...
settings-btn-sync-pins = Sincronizar fijados
settings-btn-syncing = Sincronizando...
settings-btn-check-deps = Comprobar dependencias
settings-btn-checking = Comprobando...
settings-source-github = GitHub Releases directos (Notas de versión y software libre)
settings-install-defaults-section = Valores de instalación y almacenamiento
settings-network-catalog-section = Red y orígenes del catálogo
settings-hooks-workbench-section = Hooks de PowerShell y ejecución
settings-scope-label = Ámbito por defecto
settings-scope-user = Usuario (sin UAC cuando sea posible)
settings-scope-machine = Equipo (Todos los usuarios)
settings-arch-label = Arquitectura
settings-arch-auto = Auto
settings-prefer-scoop = Preferir versión portable (Scoop) cuando esté disponible
settings-no-desktop-lnk = No crear accesos directos en el Escritorio tras instalar
settings-no-startmenu-lnk = No crear accesos directos en el Menú Inicio tras instalar
settings-interactive-installs = Ejecutar instaladores en modo interactivo por defecto
settings-skip-hash = Omitir verificación SHA-256 en enlaces directos o personalizados
settings-clean-uninstall = Buscar carpetas residuales tras desinstalar una app
settings-parallel-queue-label = Cola paralela
settings-btn-clear-cache = Vaciar caché
settings-cache-limit-label = Límite de caché
settings-proxy-label = URL de proxy HTTP
settings-btn-apply-proxy = Aplicar proxy
settings-catalog-url-label = URL del catálogo
settings-btn-check-catalog = Buscar catálogo nuevo
settings-prefer-pwsh7 = Preferir PowerShell 7 (pwsh.exe) para elevación y scripts
settings-auto-sync-catalog = Sincronizar catálogo remoto (altair-catalog) al iniciar
settings-enable-hooks = Activar hooks PowerShell antes/después de instalar o actualizar
settings-btn-save-hooks = Guardar hooks
settings-queue-section = Terminal de cola y limpieza automática
settings-always-show-terminal = Mostrar siempre el panel de terminal en la Cola de Actividad
settings-queue-autoremove-desc = Limpia automáticamente las tareas antiguas de la Cola tras el tiempo elegido sin borrar el registro de actividad.
settings-auto-remove-label = Limpiar tras
settings-removal-scope-label = Qué limpiar
settings-btn-clear-queue-now = Limpiar completadas ahora
settings-audit-section = Registro de Actividad Persistente
settings-audit-summary = Almacenando { $count } evento(s) en { $path } (registra ajustes, instalaciones, actualizaciones, desinstalaciones y errores).
settings-btn-open-logs-page = Abrir Registro de Actividad
settings-btn-export-audit = Exportar actividad
settings-btn-clear-audit = Borrar historial de actividad
settings-shortcuts-section = Atajos de teclado
settings-shortcuts-hint = Pulsa «Reasignar» y escribe una combinación (ej. Ctrl+B). Integrados: Ctrl+1–Ctrl+9, Ctrl+0, Ctrl+L cambian de vista, Esc vuelve atrás, F5 actualiza.
settings-shortcut-sidebar = Mostrar u ocultar barra lateral
settings-shortcut-refresh = Actualizar inventario y buscar cambios
settings-shortcut-palette = Abrir paleta de comandos
settings-shortcut-search = Enfocar barra de búsqueda
settings-btn-reset-shortcuts = Restablecer atajos
settings-cli-section = Guía de CLI y automatización
settings-btn-add-path = Añadir al PATH de Windows
settings-btn-remove-path = Quitar del PATH
settings-btn-copy = Copiar

logs-subtitle = { $count } evento(s) registrado(s) — historial de instalaciones, actualizaciones y ajustes (separado de la consola de Cola y diagnósticos).
support-activity-logs-title = Registro de Actividad
support-activity-logs-desc = Historial persistente de instalaciones, actualizaciones, desinstalaciones, ajustes y errores (separado de la salida de consola de la Cola y los diagnósticos técnicos).
support-activity-logs-open = Abrir Registro de Actividad
about-tile-help-sub = Incidencias, Actividad y Diagnósticos
settings-btn-open-folder = Abrir carpeta
settings-audit-retention-label = Borrar registros tras
support-faq-title = Preguntas frecuentes (FAQ)
support-faq-subtitle = Respuestas rápidas sobre SmartScreen, permisos UAC, seguimiento de GitHub Releases, apps no gestionadas y desinstalación limpia.
about-repos-heading = Repositorios relacionados
about-repos-subtitle = Sitio web oficial y catálogo comunitario que impulsan Altair App Store.
about-repo-website-title = Sitio web de Altair
about-repo-website-desc = Portal oficial en Astro con descargas, documentación CLI e historial de versiones (altair.gerstudio.com).
about-repo-catalog-title = Catálogo comunitario
about-repo-catalog-desc = Manifiestos curados para Windows, paquetes iniciales y catálogo SQLite nocturno verificado con SHA-256.
about-repo-open-btn = Abrir repositorio

browse-sort-popular = Orden: Popular
browse-sort-az = Orden: A–Z
browse-sort-updated = Orden: Recientes
browse-cat-all = Todas
browse-flt-foss = Código Abierto
browse-flt-portable = Portable
browse-flt-noadmin = Sin Permisos de Admin
browse-flt-verified = Verificado
browse-flt-notelemetry = Sin Telemetría
browse-flt-selfupdate = Autoactualizable
browse-flt-raw = Todas las fuentes (WinGet)
browse-status-default = Estado: Predeterminado
browse-status-not-installed = Estado: Sin instalar
browse-status-installed = Estado: Instaladas
browse-src-curated = Fuente: Mejor opción
browse-src-all = Fuente: Todas
browse-reset-filters = Restablecer filtros
browse-select-visible = Seleccionar visibles

## Fuentes de paquetes, Herramientas Dev y GitHub PAT
settings-sources-section = Fuentes de paquetes habilitadas y autenticación GitHub
settings-sources-subtitle = Activa o desactiva proveedores de escritorio y herramientas globales, y revisa su estado en vivo.
settings-dev-tools-heading = Proveedores globales de herramientas de desarrollo
settings-dev-tools-scope-note = Solo alcance global — Altair nunca lee ni modifica entornos virtuales locales, node_modules ni .config/dotnet-tools.json. Sin privilegios de administrador por defecto.
settings-github-pat-heading = Autenticación de la API de GitHub (Opcional, recomendado)
settings-github-pat-info = Las comprobaciones sin autenticar comparten 60 solicitudes/hora por IP. Añadir un token personal de solo lectura para repos públicos (opcional pero muy recomendado — cifrado en Windows Credential Manager) amplía la cuota a 5.000/hora.


## Empty States & Contextual Feedback
empty-filtered-title = Nada coincide con estos filtros.
empty-clear-filters-cta = Limpiar filtros
empty-clear-search-cta = Limpiar búsqueda
empty-provider-unavailable-title = Esta fuente no está disponible actualmente.
empty-offline-title = Estás sin conexión.
empty-offline-desc = Estás sin conexión. Volveremos a conectarnos cuando regrese la red.
empty-scan-failed-title = No pudimos completar este análisis.
empty-scan-failed-desc = Una o más fuentes habilitadas fallaron al analizar. Abre el estado de fuentes arriba o vuelve a intentarlo.
empty-scan-failed-cta = Reintentar análisis

loading-initial-title = Preparando todo...
loading-initial-desc = Cargando tus aplicaciones e información de paquetes.
loading-sources-title = Comprobando tus fuentes de software
loading-sources-desc = Buscando actualizaciones disponibles en los proveedores habilitados.
loading-catalog-title = Actualizando el catálogo
loading-catalog-desc = Actualizando información de aplicaciones e índices de búsqueda.
loading-startup-desc = Analizando Registro de Windows, carpetas de Inicio, Tareas programadas y apps empaquetadas.

empty-queue-status = COLA INACTIVA
empty-queue-idle-title = Todo tranquilo en la cola de instalación.
empty-queue-idle-desc = No hay tareas activas ahora mismo. Al instalar o actualizar una app, verás aquí su progreso y salida de comandos.
empty-queue-idle-cta = Explorar aplicaciones
empty-queue-filtered-title = Ninguna tarea coincide con esta vista.
empty-queue-filtered-desc = Ninguna tarea coincide con el filtro de estado activo.
empty-queue-filtered-cta = Mostrar todas las tareas

empty-updates-clean-title = Estás al día.
empty-updates-clean-desc = Tus aplicaciones instaladas están en orden. Te avisaremos cuando haya actualizaciones disponibles.
empty-updates-clean-cta = Buscar actualizaciones
empty-updates-filtered-desc = Limpia el filtro de proveedor o ecosistema para ver todas las actualizaciones disponibles.
empty-updates-filtered-cta = Mostrar todos los proveedores
empty-updates-queued-title = Todas las actualizaciones pendientes están en la Cola de actividad
empty-updates-queued-desc = El progreso de descargas e instalaciones activas se muestra en la Cola de actividad.
empty-updates-queued-cta = Abrir Cola de actividad
empty-updates-suppressed-title = No hay actualizaciones activas por ahora
empty-updates-suppressed-desc = { $count } aplicación(es) excluida(s) o versión(es) omitida(s) están ocultas en esta lista.
empty-updates-suppressed-cta = Gestionar exclusiones ({ $count })

empty-library-title = Tu colección empieza aquí.
empty-library-desc = Las aplicaciones instaladas aparecerán aquí cuando Altair analice tu sistema.
empty-library-cta = Analizar apps instaladas
empty-library-filtered-desc = Prueba limpiando los filtros de Biblioteca o ajustando tu búsqueda.
empty-duplicates-title = No se encontraron instalaciones duplicadas.
empty-duplicates-filtered-desc = Ningún grupo de duplicados coincide con tu filtro actual.
empty-duplicates-desc = Los entornos paralelos (VC++ Redistributable, .NET SDKs, Python) y canales Insiders/Canary se excluyen automáticamente.

empty-discover-title = El mejor software está a la vuelta de la esquina.
empty-discover-desc = Explora aplicaciones útiles, descubre nuevas herramientas y arma tu configuración ideal.
empty-discover-cta = Explorar catálogo

empty-browse-title = Sin suerte con esa búsqueda.
empty-browse-desc = Prueba con otro nombre, ID de paquete o término. También puedes limpiar algunos filtros.
empty-browse-filtered-desc = Ninguna aplicación coincide con los filtros de categoría o atributos seleccionados.

empty-startup-title = Un inicio tranquilo para Windows.
empty-startup-desc = No se detectaron entradas de inicio en este sistema.
empty-startup-filtered-desc = No se encontraron entradas de inicio para esta vista.
empty-startup-cta = Volver a analizar inicio

empty-ignore-overview-title = Ninguna app olvidada.
empty-ignore-overview-desc = Aquí aparecerán las aplicaciones y versiones omitidas que excluyas de las actualizaciones.
empty-ignore-apps-title = No hay apps ignoradas actualmente.
empty-ignore-apps-filtered-title = Ninguna app ignorada coincide con tu búsqueda.
empty-ignore-apps-desc = Abre el menú (…) en cualquier fila de Biblioteca o Actualizaciones y elige «Ignorar actualizaciones» para ocultar futuras versiones.
empty-ignore-skipped-title = No hay versiones omitidas.
empty-ignore-skipped-filtered-title = Ninguna versión omitida coincide con tu búsqueda.
empty-ignore-skipped-desc = En Actualizaciones, abre el menú (…) de una actualización pendiente y elige «Omitir esta versión».
empty-ignore-search-desc = Limpia o ajusta el cuadro de búsqueda superior para ver todas las exclusiones.

empty-logs-title = Nada que reportar por ahora.
empty-logs-desc = Las instalaciones, actualizaciones, desinstalaciones y cambios de ajustes aparecerán aquí.
empty-logs-filtered-desc = Ningún evento de registro coincide con la categoría o búsqueda actual.

empty-backup-title = Tu primera copia espera ser creada.
empty-backup-desc = Guarda en cualquier momento una instantánea local .toml o .ubundle de tus apps y preferencias.
empty-backup-cta = Hacer copia ahora
# Deep Uninstaller & Quarantine
uninst-confirm-cancel = Cancelar
uninst-confirm-start = Iniciar desinstalación
uninst-confirm-dry-run = Ejecutar simulación
uninst-confirm-force = Escanear y forzar eliminación
uninst-opt-restore-point = Crear punto de restauración de Windows
uninst-opt-silent-fallback = Desinstalar en silencio (modo interactivo si falla)
uninst-opt-close-running = Cerrar procesos en ejecución automáticamente
uninst-opt-scan-leftovers = Buscar archivos residuales tras desinstalar
uninst-opt-dry-run = Solo simular (sin eliminar archivos)
uninst-quarantine-title = Copias de seguridad y cuarentena de desinstalación
uninst-quarantine-restore = Restaurar
uninst-quarantine-purge = Limpiar vencidas
uninst-audit-program-files = Auditar Archivos de programa
nav-recovery = Puntos de restauración
recovery-title = Puntos de restauración y recuperación
recovery-subtitle = Crea, revisa y gestiona puntos de restauración de Windows junto con las copias en cuarentena de Altair.
recovery-open-rstrui = Abrir Restaurar sistema
recovery-create-title = Crear punto de restauración manual
recovery-create-cta = Crear punto

# Windows Debloater
nav-debloater = Optimizador
debloat-title = Debloater y privacidad de Windows
debloat-subtitle = Reduce telemetría, anuncios, IA y apps promocionales de forma segura con vista previa y reversión instantánea.

# --- v0.7.0 Localization Expansion ---
common-cancel = Cancelar
common-clear = Limpiar
common-details = Detalles
common-installed = Instalado
common-not-installed = No instalado
common-selected-count = { $count } seleccionados
discover-browse-all = Explorar todas las apps
discover-explore-pack = Explorar paquete
discover-favorites-title = Tus favoritos ({ $count })
discover-favorites-view-all = Ver todos en Explorar →
discover-featured-pack-badge = PAQUETE INICIAL DESTACADO
discover-featured-today-badge = Se renueva cada día
discover-featured-today-subtitle = Cuatro apps destacadas seleccionadas automáticamente cada día
discover-featured-today-title = Destacados de hoy
discover-install-all = Instalar todo ({ $count })
discover-install-selected = Instalar selección ({ $count })
discover-save-as-pack = Guardar como paquete
discover-scanning-banner = Analizando apps de Windows instaladas y buscando actualizaciones...
donation-banner-dismiss = Descartar
donation-banner-donate = Donar
donation-banner-message = Altair está creado por un desarrollador independiente — gratis y sin anuncios. Si te ahorra tiempo, ¡una pequeña donación ayuda a mantenerlo!
donation-banner-never = No volver a recordarme
palette-apps-header = APLICACIONES (Curadas + WinGet en vivo)
palette-apps-searching = APLICACIONES (Buscando en WinGet...)
palette-check-updates = Buscar / Ejecutar actualizaciones
palette-density-comfortable = Densidad: Cómoda
palette-density-compact = Densidad: Compacta
palette-density-spacious = Densidad: Amplia
palette-favorites = ★ Favoritos ({ $count })
palette-footer-hint = Enter: abrir mejor coincidencia • Alt+Izq: volver • Esc: cerrar
palette-go-library = Ir a Biblioteca
palette-ignore-list = Lista de ignorados
palette-open-settings = Abrir Ajustes
palette-quick-actions = ACCIONES RÁPIDAS
sc-hud-back = Atrás / Cerrar
sc-hud-close = Cerrar / Atrás
sc-hud-hold-hint = Mantén { $key } para ver • Esc para ocultar
sc-hud-logs = Registros de actividad
sc-hud-palette = Paleta de comandos
sc-hud-refresh = Actualizar
sc-hud-screens = Cambiar pantalla
sc-hud-search = Enfocar búsqueda
sc-hud-sidebar = Alternar barra lateral
sc-hud-title = ATAJOS DE TECLADO
settings-btn-copy-diag = Copiar diagnóstico
settings-btn-open-logs-folder = Abrir carpeta de registros
settings-donation-disable-hint = Desactivado por defecto para recordar amablemente cada 15 días el apoyo al desarrollador independiente. Actívalo para ocultarlo para siempre.
settings-donation-disable-label = No volver a recordarme donar
settings-logs-privacy-badge = Solo en tu equipo
settings-logs-privacy-desc = Todos los registros, salidas de la cola y diagnósticos locales permanecen únicamente en tu PC y nunca se envían automáticamente. La limpieza automática (15 días / 14 días) mantiene bajo el uso de disco.
settings-logs-privacy-title = Privacidad 100 % local y reporte de problemas
settings-nav-shortcuts-desc = Los atajos de pantalla siguen el orden de la barra lateral. Mantén pulsada la tecla de ayuda para verlos en la interfaz:
settings-nav-shortcuts-section = Atajos de navegación
settings-shortcut-back = Ir atrás
settings-shortcut-overlay-custom = Tecla personalizada
settings-shortcut-overlay-desc = Mantén esta tecla (por defecto: Ctrl) para mostrar los atajos en la barra lateral, barra de título y una guía inferior.
settings-shortcut-overlay-key = Tecla:
settings-shortcut-overlay-press = Pulsa una tecla... (Esc cancelar)
settings-shortcut-overlay-section = Atajos visibles en pantalla
settings-support-section = Apoyo y recordatorios
support-card-all-cta = Ver todos los issues en GitHub
support-card-all-desc = Consulta discusiones, problemas conocidos y correcciones planificadas antes de abrir un issue.
support-card-all-title = Explorar issues abiertos
support-card-app-cta = Enviar sugerencia de app
support-card-app-desc = Recomienda una excelente app gratuita o de código abierto para el catálogo curado de Altair.
support-card-app-title = Sugerir una app curada
support-card-bug-cta = Abrir formulario de error
support-card-bug-desc = Informa cierres, errores de WinGet/Scoop, fallos visuales o de inicio usando la plantilla.
support-card-bug-title = Informar un error
support-card-feat-cta = Abrir solicitud de función
support-card-feat-desc = Propón nuevas funciones, flujos de teclado, opciones de gestores o mejoras de paquetes.
support-card-feat-title = Solicitar una función
support-header-badge = ISSUES DE GITHUB • SOPORTE COMUNITARIO
about-contributors-heading = Colaboradores de la comunidad
about-contributors-subtitle = Gracias a todos los que ayudan a mejorar Altair App Store con código, traducciones y curación.
about-contributors-empty = ¡Sé el primero en aparecer aquí! Abre un PR de corrección, curación de apps o traducción en GitHub.
about-contributors-cta = Contribuir
