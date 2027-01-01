<div align="center">
  <img src="assets/icons/altair.png" alt="Icono de Altair App Store" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Una tienda de aplicaciones y gestor de paquetes rápido y nativo para Windows, construido con Rust y GPUI.</strong></p>
  <p>Descubre, instala, actualiza, organiza y haz copias de seguridad de aplicaciones de escritorio y herramientas globales para desarrolladores desde una sola app acelerada por GPU — sin Electron, sin WebView2, sin telemetría.</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Descargar la última versión" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Sitio web de Altair" /></a>
  </p>
  <p>
    <a href="https://github.com/sponsors/dcryptoniun"><img src="https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub" /></a>
    <a href="https://buymeacoffee.com/mayankmeena"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee" /></a>
  </p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dcryptoniun/AltairAppStore/ci.yml?branch=main&label=CI" alt="Estado de CI" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases"><img src="https://img.shields.io/github/downloads/dcryptoniun/AltairAppStore/total?label=downloads&color=6366f1" alt="Descargas totales" /></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img src="https://img.shields.io/sourceforge/dt/altairappstore.svg" alt="Download AltairAppStore" /></a>
    <a href="https://github.com/dcryptoniun/AltairAppStore/stargazers"><img src="https://img.shields.io/github/stars/dcryptoniun/AltairAppStore?label=stars&color=f59e0b" alt="Estrellas en GitHub" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4" alt="Windows 10 y 11" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange" alt="Construido con Rust y GPUI" />
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue" alt="Licencia MIT y Apache 2.0" /></a>
    <a href="https://rustyard.store/apps/altair/"><img src="https://rustyard.store/badge.svg" alt="Publicado en Rustyard" /></a>
  </p>
  <p>
    <a href="https://www.producthunt.com/products/altair-app-store?embed=true&amp;utm_source=badge-featured&amp;utm_medium=badge&amp;utm_campaign=badge-altair-app-store" target="_blank" rel="noopener noreferrer"><img alt="Altair App Store - Native Windows App Store in Pure Rust | Product Hunt" width="250" height="54" src="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1388975&amp;theme=light&amp;t=1798546574707"></a>
    <a href="https://sourceforge.net/projects/altairappstore/files/latest/download"><img alt="Download AltairAppStore" src="https://a.fsdn.com/con/app/sf-download-button" /></a>
  </p>
  <p>
    <a href="README.uk-UA.md">Українська</a> ·
    <a href="README.md">English</a> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <strong>Español</strong> ·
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

## Capturas de pantalla

<p align="center">
  <img src="screenshots/home.png" alt="Pantalla principal Descubrir de Altair con aplicaciones Windows seleccionadas y paquetes de inicio" width="880" />
</p>

| Explorar y buscar | Paquetes de inicio |
| :---: | :---: |
| <img src="screenshots/browse.png" alt="Explorar aplicaciones y buscar fuentes de paquetes con filtros" width="430" /> | <img src="screenshots/starter-packs.png" alt="Paquetes de inicio seleccionados y paquetes TOML personalizados" width="430" /> |

| Biblioteca instalada | Centro de actualizaciones |
| :---: | :---: |
| <img src="screenshots/library.png" alt="Biblioteca de aplicaciones instaladas con acciones y menús desplegables" width="430" /> | <img src="screenshots/updates.png" alt="Centro de actualizaciones con diferencias de versión, insignias de seguridad y estado de fuentes" width="430" /> |

| Aplicaciones de inicio | Configuración y personalización |
| :---: | :---: |
| <img src="screenshots/startup-apps.png" alt="Gestor de aplicaciones de inicio de Windows" width="430" /> | <img src="screenshots/settings.png" alt="Configuración, proveedores, temas y controles de copia de seguridad de Altair" width="430" /> |

## Características principales

- **Descubrimiento seleccionado y búsqueda multifuente** — Explora colecciones, categorías, paquetes de inicio rotativos (con pausa/reproducción e indicadores), 4 apps **Destacadas de hoy** renovadas diariamente, un catálogo remoto verificado con SHA-256 ([`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)), búsqueda instantánea SQLite FTS5, indexación opcional de `source2.msix` de WinGet y búsqueda en vivo en WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases y registros de herramientas para desarrolladores.
- **Detalles completos y opciones por aplicación** — Consulta descripciones, iconos, capturas, notas de versión, versiones e información del editor. Elige la fuente, alcance Usuario/Sistema, arquitectura (`x64`/`arm64`), directorio de instalación, modo portátil y argumentos personalizados, o instala varias apps en lote.
- **Lista unificada de favoritos** — Marca apps con `★` en **Descubrir**, **Explorar**, **Biblioteca** y **Detalles** independientemente de las versiones fijadas, consulta la sección plegable **Tus favoritos** en Descubrir, filtra con **Favoritos primero**, instala los favoritos faltantes en un clic y expórtalos como un paquete `.toml` reutilizable.
- **Biblioteca unificada, detección multiunidad y limpieza** — Combina el inventario ARP del registro de Windows con fuentes gestionadas, **fuentes de versiones externas** (**GitLab**, **Gitea / Forgejo / Codeberg**, seguimiento solo en navegador de **itch.io** y **Dolphin Emulator** con descargas directas para Windows y actualizaciones `.zip` que preservan datos), **detección automática justa en múltiples unidades** (todas las unidades fijas + opcionalmente USB/extraíbles, raíces de Scoop en varios discos, `PortableApps`, ejecutables `.exe` portátiles sueltos y recibos `altair-portable.json` con estado de escaneo por raíz y detección de solapamientos), **carpetas de escaneo personalizadas** y **carpetas de apps fijadas** (selector nativo, profundidad por carpeta, filtros por unidad, exclusiones, insignias de origen/confianza con ocultado seguro para carpetas heurísticas), **verificación de ubicación tras actualizar** y **copias de seguridad previas basadas en manifiesto**, una acción principal por fila más menús desbordantes y contextuales, pestaña **Favoritos**, **Lista de ignorados** (apps ignoradas y versiones omitidas separadas de las fijadas), **Buscador de duplicados** (preserva `%AppData%` compartido) e inspección de residuos en **Desinstalación limpia**.
- **Centro de actualizaciones seguro, preservación de rutas y protecciones inteligentes** — Por defecto **Solo notificar** (**Autoactualización silenciosa** opcional), **preserva las rutas de instalación personalizadas al actualizar** en WinGet (`--location`), actualizaciones limpias, elevadas con UAC y portátiles de GitHub in situ (con patrones configurables de preservación de datos, instantáneas previas, bloqueo de ubicación y raíz predeterminada global), vista previa de lotes en **Revisar plan de actualización** (versiones, fuente, alcance, carpeta preservada/bloqueada, UAC, apps en ejecución, cambios de host del instalador), omite por defecto autoactualizadores y `Microsoft.Edge`, y respeta las protecciones de Juegos/Pantalla completa, Red de uso medido, Ahorro de batería y Horas de silencio.
- **Cola de actividad y terminal en vivo** — Las actualizaciones activas pasan limpiamente de **Actualizaciones** a la **Cola de actividad**, agrupadas en *Activas y en cola*, *Requiere atención* y *Completadas* con **Cancelar todo**, **Cancelar** individual, concurrencia (`1`–`5`), pausa/reanudación, reintento/reintento admin/actualización limpia, reinicios seguros para autoactualización y un panel de terminal con autodesplazamiento inteligente.
- **Estado de fuentes, espacio de hooks y búsqueda en configuración** — Actualiza los buckets de Scoop automáticamente en comprobaciones en línea, incluye un resumen plegable de salud y panel de **Rutas de ejecución avanzadas**, reintento por proveedor, reparación de fuentes WinGet, sincronización de pins WinGet, rutas personalizadas de herramientas, **Búsqueda en configuración** en tiempo real y un **Espacio de trabajo de hooks PowerShell** (chips de variables de entorno, ámbitos de operación, aborto rápido ante fallo, tiempo límite y vista previa en seco).
- **Gestor de inicio de Windows** — Inspecciona, activa/desactiva, fija y elimina claves Run del registro (incluido `WOW6432Node`), carpetas de inicio, tareas programadas de inicio/sesión y tareas de inicio MSIX, con limpieza de destinos inexistentes.
- **Rastreador real del espacio ocupado por app** — Directamente en **Biblioteca**, mide el uso real en disco de cada app separando **Binarios de la app**, **Datos del usuario** y **Caché y temp** (sin doble conteo mediante sustracción padre-hijo) usando un resolvedor compartido `app_paths` (WinGet/Win32, Scoop omitiendo junctions `current`, Chocolatey, GitHub Portable y AppX/MSIX) y un grupo en segundo plano Win32 `FindFirstFileExW` no bloqueante (`THREAD_MODE_BACKGROUND_BEGIN`, protección contra reparse points y marcadores en la nube, reporte parcial elegante para `WindowsApps`). Guarda los tamaños en caché SQLite (`app_footprint_cache`, TTL de 24h + respaldo `~EstimatedSize` para carga instantánea), añade **Barra resumen** (`apps · total · caché limpiable` + **Reescanear tamaños** + **Abrir limpiador**), ordenación `Tamaño ↓` / `Tamaño ↑` / `Caché ↓`, filtro **Caché grande** (`> 250 MB` o `> 30%`), indicadores ámbar de tamaño excesivo y un panel **Desglose de almacenamiento** con barra apilada de 3 segmentos, píldoras de confianza, rutas excluidas *"Posiblemente relacionadas"*, **Abrir en Explorador**, **Limpiar caché** por app (refresca y guarda recibo) e integración con **Desinstalación profunda**.
- **Limpiador de almacenamiento y mantenimiento** — Pantalla dedicada en la barra lateral **Limpiador de almacenamiento**, manual y con vista previa previa, que abarca **Nivel 1 (Paquetes y tienda):** caché/logs de Altair, temp de WinGet, cachés de Scoop/Chocolatey y residuos huérfanos; **Nivel 2 (Basura segura de Windows):** Temp de usuario (`>24h`), Temp del sistema (`UAC`), volcados de fallos y WER (`UAC parcial`), cachés de miniaturas y shaders GPU, Windows Update y Optimización de distribución (pausa/reinicio de `wuauserv` bajo `UAC`) y Papelera de reciclaje; y **Nivel 3 (Cachés opcionales de usuario avanzado y desarrollo):** cachés HTTP/GPU de navegadores (sin tocar cookies/sesiones, omitidos si están en ejecución), cachés de desarrollo (`cargo`, `npm`, `pnpm`, `yarn`, `pip`, `NuGet`, `Gradle`) y cachés multimedia (`Discord`, `Slack`, `VS Code`, `Spotify`, `Steam`). Cada categoría muestra descripciones claras, insignias de confianza/elevación (`Recomendado`, `Seguro limpiar`, `Revisar primero`, `Opcional`, `Admin / UAC`, `UAC parcial`, `En ejecución`), vista previa desplegable por elemento con casillas individuales, omisión de archivos bloqueados, revalidación de lista protegida compartida dentro de `altair-elevator.exe`, exclusiones explícitas (sin limpiador de registro, `Prefetch`, optimizador de RAM, cookies ni `Descargas`) e **Historial y recibos** JSON locales.
- **Debloater y optimizador de privacidad de Windows** — Pantalla dedicada **Debloater** (5 pestañas: *Resumen y preajustes*, *Apps bloatware*, *Privacidad e IA*, *Sistema e interfaz*, *Instantáneas y reversión*) impulsada por reglas TOML declarativas y validadas por esquema (`assets/debloat/*.toml`). Incluye búsqueda en vivo en apps, ajustes, registro, servicios y tareas; insignias de seguridad de 3 niveles (`Seguro`/`Moderado`/`Avanzado`); clasificación AppX de 3 vías con acciones clicables de reinstalación desde Store/WinGet (incluso desde instantáneas); bloqueos inmutables de componentes protegidos; detección de build Win10/11 y MDM; detección de desviaciones tras actualizaciones; vista previa de cambios antes de aplicar (con avisos de compatibilidad, elementos omitidos y recomendación de reinicio); verificación posterior y modal de resumen; instantáneas JSON fail-closed + archivos `.reg` UTF-16LE ejecutables con doble clic (registro, servicios, tareas programadas, características opcionales + seguimiento de secuencia de punto de restauración); ejecución en `altair-elevator.exe` con una sola UAC; **Importar / Exportar perfil** `.toml`; y reversión en un clic.
- **Puntos de restauración y gestor de recuperación** — Pantalla dedicada **Recuperación** y acción en la paleta de comandos para listar, crear y eliminar puntos de restauración de Windows (`srclient.dll` + `Get-ComputerRestorePoint` vía `altair-elevator.exe`), abrir el asistente oficial (`rstrui.exe`) y Protección del sistema (`SystemPropertiesProtection.exe`), y saltar directamente a copias de cuarentena de desinstalación o auditorías de huérfanos en `Program Files`.
- **Copias de seguridad, sincronización de ajustes y paquetes** — Exporta/importa apps instaladas (`.toml`, UniGetUI `.ubundle`/`.json`, WinGet JSON, PowerShell `.ps1`), programa copias locales con sincronización opcional en GitHub Secret Gist y **respalda, exporta o importa la configuración de la app** (`.toml`, con copia automática antes de importar y excluyendo tokens del Administrador de credenciales).
- **Personalización nativa y localización** — 14 temas integrados (incl. **Glass**, **Milk**, **Chai**, **Coffee**, **Retro**, **CRT**, **Cyberpunk** y **Hacker**) más importación/exportación de presets `.toml`; los presets aplican su acento y fondo bloqueados mientras los cambios se bifurcan automáticamente a un tema **Custom** local (con **Guardar en temas**, **Exportar .toml** y **Restablecer**); fondos Mica/Acrylic/Solid, sincronización de acento de Windows, escala 90%–115%, densidad unificada `Compacta` / `Cómoda` / `Espaciosa` en **Biblioteca**, **Actualizaciones**, **Cola** e **Inicio**, barra lateral agrupada (**Tienda**, **Gestionar**, **Sistema**, **App**), paleta de comandos (`Ctrl+K`), atajos reasignables (incl. `Alt+Izquierda` para volver), superposición de atajos al mantener `Ctrl` (o tecla personalizada), sección multirrepositorio **Colaboradores de la comunidad** en **Acerca de** (rangos, sellos e insignias de mantenedores en app, catálogo y web), recordatorio opcional de apoyo (cada 15 días, ocultable permanentemente en Configuración), soporte de movimiento reducido y 12 idiomas (`en-US`, `de-DE`, `es-ES`, `fr-FR`, `hi-IN`, `it-IT`, `ja-JP`, `pt-BR`, `th-TH`, `uk-UA`, `zh-CN`, `zh-TW`).
- **Elevación de mínimo privilegio y seguridad local** — Funciona sin privilegios como usuario estándar; solo las operaciones a nivel de equipo pasan por `altair-elevator.exe` (lista permitida) mediante UAC. Las instalaciones de Scoop por usuario nunca solicitan elevación. La verificación SHA-256 falla de forma cerrada (fail-closed) en actualizaciones del catálogo y autoactualizaciones (rechazando archivos inválidos), y los tokens se guardan en el Administrador de credenciales de Windows.

## Descarga e instalación

Obtén la compilación más reciente en [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest):

| Distribución | Ideal para | Detalles |
| :--- | :--- | :--- |
| **Instalador** (`altair-vX.Y.Z-windows-x64-setup.exe`) | La mayoría de usuarios | Integración con el menú Inicio, inicio automático opcional, registro CLI en `PATH` y desinstalación estándar. |
| **ZIP portátil** (`altair-vX.Y.Z-windows-x64-portable.zip`) | Uso portátil / aislado | Incluye el marcador `altair.portable`; guarda configuración, catálogo y caché en `./data` y `./cache`. |

> [!NOTE]
> Los binarios de release no están firmados con Authenticode, por lo que Windows SmartScreen puede mostrar una advertencia en versiones nuevas. Verifica la integridad con `SHA256SUMS.txt` (`Get-FileHash <archivo> -Algorithm SHA256`), el informe de escaneo ClamAV/VirusTotal en la página del release o `gh attestation verify <archivo> --repo dcryptoniun/AltairAppStore`.

## Fuentes de paquetes compatibles

| Categoría | Fuentes |
| :--- | :--- |
| **Escritorio y tienda** | **WinGet**, **Microsoft Store** (`msstore`, sin frameworks), **Scoop** (sin privilegios), **Chocolatey** (UAC), **GitHub Releases** (assets instalador/portátil y seguimiento de apps no gestionadas) |
| **Herramientas globales de desarrollo** | **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery** (`CurrentUser`), **Bun**, **pip** *(desactivado por defecto)*, **vcpkg** *(desactivado por defecto)* |
| **Solo inventario** | **Registro de Windows (ARP)** muestra aplicaciones de escritorio existentes junto con los proveedores gestionados |

Los proveedores de desarrollo gestionan solo toolchains **globales** y nunca modifican entornos virtuales locales ni lockfiles de proyectos.

## Interfaz de línea de comandos (CLI)

La CLI de Windows (`altair.com` / `altair.exe`) permite scripting y comprobaciones programadas en segundo plano (agrégala al `PATH` desde el instalador o **Configuración → Atajos**):

```powershell
altair ui                                       # Abrir o enfocar la interfaz gráfica
altair --version                                # Mostrar la versión de Altair
altair doctor [--json]                          # Inspeccionar rutas, elevación, catálogo y proveedores
altair sync                                     # Sincronizar catálogo remoto y buckets de Scoop
altair check [--source <p>] [--json]            # Comprobar actualizaciones pendientes en fuentes activas
altair list [--updates] [--source <p>] [--json] # Inventario local unificado o actualizaciones pendientes
altair search <query> [--source <p>] [--limit <n>] [--json] # Buscar en el catálogo local (sin conexión)
altair clean scan [--age-hours <n>] [--json]    # Vista previa de solo lectura de basura y cachés recuperables
altair clean receipts [--limit <n>] [--json]    # Ver recibos locales guardados del limpiador
altair favorites [--json] [--export f.toml] [--force] # Ver o exportar favoritos unificados
altair release-check --source <gitlab|gitea|itchio|dolphin> --id <target> [--json] # Comprobar hosts externos
altair update --all                             # Ejecutar todas las actualizaciones disponibles sin GUI
altair update --id Git.Git                      # Actualizar un paquete WinGet específico
altair update --id npm:@typescript/native-preview
altair export --format toml --out apps.toml     # Exportar (toml | winget-json | ps1)
altair debloat status [--json]                  # Puntuación de limpieza, build del SO y conteo de bloat
altair debloat presets                          # Listar preajustes de debloat seleccionados
altair debloat plan --preset safe-recommended   # Vista previa diff en seco (o --profile file.toml)
altair debloat apply --preset safe-recommended  # Instantánea, aplicar y verificar (--no-restore-point, --yes)
altair debloat import profile.toml [--apply]    # Validar/previsualizar (o aplicar) un perfil guardado
altair debloat undo --latest                    # Revertir la última instantánea (una sola UAC)
altair debloat export profile.toml              # Exportar perfil de ajustes aplicados
```

Códigos de salida: `0` éxito / actualizado · `1` fallo · `2` argumentos/ID inválidos · `3` proveedor no disponible · `4` fallo parcial en lote.  
Flags de ventana: `--minimized`, `--open-window`, `--background-check`, `--open-uri altair://updates` (`updates`, `queue`, `home`, `app/<slug>`, `install?id=<id>&source=<provider>`).

## Insignias para desarrolladores

Si tu aplicación está en [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog), inserta una insignia **Listed on Altair** o **Install with Altair** en tu README, documentación o sitio web. Usa el generador interactivo en **[altair.gerstudio.com/docs#badges](https://altair.gerstudio.com/docs#badges)** para copiar fragmentos Markdown, HTML, reStructuredText, AsciiDoc o BBCode en 7 colores (`sky`, `indigo`, `emerald`, `slate`, `violet`, `amber`, `rose`).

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

- El enlace con `?launch=1` sigue siendo HTTPS seguro en GitHub/GitLab/PyPI, intenta abrir tu app directamente en Altair (`altair://app/<slug>` desde v0.6.3+) y redirige suavemente a la página web de tu app si Altair no está instalado.
- URLs estáticas de SVG: `/badge.svg` (sky compacto por defecto, `102×20`), `/badges/listed-<color>.svg` (`102×20`), `/badges/install-<color>.svg` (`114×20`), `/badges/listed-<color>-md.svg` (`152×36`), `/badges/install-<color>-md.svg` (`164×36`), `/badges/listed-<color>-lg.svg` (`220×54`) y `/badges/install-<color>-lg.svg` (`236×54`).
- Los PR externos de envío de apps en [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog) también reciben automáticamente un fragmento desplegable opcional de insignia para el README tras fusionarse.
- ¿Aún no está publicada? [Envía un PR](https://github.com/dcryptoniun/altair-catalog/blob/main/CONTRIBUTING.md) o [sugiere tu aplicación](https://github.com/dcryptoniun/altair-catalog/issues/new/choose) en [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog).

## Compilar desde el código fuente

Requiere Windows 10/11, [rustup](https://rustup.rs/) (fijado mediante [`rust-toolchain.toml`](rust-toolchain.toml)), Visual Studio Build Tools (carga C++ + Windows SDK) y WinGet.

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
# Compilar instalador (requiere Inno Setup): .\packaging\windows\build-installer.ps1
```

## Estructura del proyecto

| Crate | Responsabilidad |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | Modelos de dominio, configuración (respaldo/exportación/importación `.toml`), temas, Fluent i18n, paquetes |
| [`altair-catalog`](crates/altair-catalog) | Base de datos SQLite + FTS5, parser `source2.msix`, sincronización SHA-256 del catálogo |
| [`altair-pm`](crates/altair-pm) | Proveedores, inventario del registro, helper de elevación, limpieza, protecciones, copias |
| [`altair-app`](crates/altair-app) | Interfaz de escritorio GPUI, estado, CLI (`altair.com`), bandeja, `altair-elevator.exe` |

## Contribuir, seguridad y licencia

- Lee [CONTRIBUTING.md](CONTRIBUTING.md) para ver las guías de configuración/PR y [SECURITY.md](SECURITY.md) para la arquitectura y reporte privado de vulnerabilidades.
- Envía apps seleccionadas a [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog), o colabora con traducciones en [`assets/locales/`](assets/locales/) y temas en [`assets/themes/`](assets/themes/).
- Apoya a Altair: [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).
- Licencia dual bajo [MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE).

---

<p align="center">
  <a href="https://www.star-history.com/#dcryptoniun/AltairAppStore&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date&theme=dark" />
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" />
      <img alt="Historial de estrellas de Altair App Store en GitHub" src="https://api.star-history.com/svg?repos=dcryptoniun/AltairAppStore&type=Date" width="100%" />
    </picture>
  </a>
</p>
