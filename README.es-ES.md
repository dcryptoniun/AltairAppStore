<div align="center">
  <img src="assets/icons/altair.png" alt="Icono de Altair App Store" width="104" height="104" />
  <h1>Altair App Store</h1>
  <p><strong>Una tienda de apps y gestor de paquetes nativo y rápido para Windows, construido en Rust y GPUI.</strong></p>
  <p>Descubre, instala, actualiza, organiza y respalda aplicaciones de escritorio y herramientas globales de desarrollo desde una sola app acelerada por GPU — sin Electron, sin WebView2, sin telemetría.</p>
  <p>
    <a href="https://github.com/dcryptoniun/AltairAppStore/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20Release-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Descargar la última versión" /></a>
    <a href="https://altair.gerstudio.com"><img src="https://img.shields.io/badge/Website-altair.gerstudio.com-1F2937?style=for-the-badge" alt="Sitio web de Altair" /></a>
  </p>
  <p>
    <a href="README.md">English</a> ·
    <a href="README.de-DE.md">Deutsch</a> ·
    <strong>Español</strong> ·
    <a href="README.fr-FR.md">Français</a> ·
    <a href="README.hi-IN.md">हिन्दी</a> ·
    <a href="README.ja-JP.md">日本語</a> ·
    <a href="README.pt-BR.md">Português (BR)</a> ·
    <a href="README.zh-CN.md">简体中文</a>
  </p>
</div>

---

## Características principales

- **Descubrimiento curado y búsqueda multifuente** — Explora colecciones, categorías, paquetes iniciales con rotación automática (con pausa/reproducción e indicadores), 4 apps aleatorias de **Destacados de hoy** renovadas cada día y un catálogo remoto verificado con SHA-256 ([`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog)), búsqueda instantánea SQLite FTS5, indexación opcional `source2.msix` y búsqueda en vivo en WinGet, Microsoft Store, Scoop, Chocolatey, GitHub Releases y herramientas de desarrollo.
- **Detalles enriquecidos y opciones por app** — Elige fuente, ámbito Usuario/Máquina, arquitectura (`x64`/`arm64`), directorio, modo portable y argumentos personalizados, o instala apps por lotes.
- **Lista unificada de favoritos** — Marca apps con `★` en **Descubrir**, **Explorar**, **Biblioteca** y **Detalle** independientemente de las versiones fijadas, instálalas en un clic y expórtalas en `.toml`.
- **Biblioteca unificada, exclusiones y limpieza** — Combina el inventario ARP del registro con fuentes gestionadas, **Lista de ignorados**, **Buscador de duplicados** y **Desinstalación limpia**.
- **Centro de actualizaciones seguro y protecciones inteligentes** — Por defecto **Notificarme**, vista previa en **Revisar plan de actualización**, exclusión de autoactualizadores y `Microsoft.Edge`, y reglas para pantalla completa/juegos, red de uso medido, ahorro de batería y horas tranquilas.
- **Cola de actividad y terminal en vivo** — Agrupada en *Activas y en cola*, *Requiere atención* y *Completadas* con concurrencia (`1`–`5`), pausa/reanudación, cancelación, reintento como administrador y terminal con auto-scroll inteligente.
- **Administrador de inicio de Windows** — Inspecciona, activa, fija y elimina entradas de inicio del Registro, carpetas de inicio, tareas programadas y MSIX.
- **Debloater y optimizador de privacidad de Windows** — 5 pestañas impulsadas por reglas TOML validadas (`assets/debloat/*.toml`) con niveles de seguridad, instantáneas, reversión `.reg` y ejecución mediante `altair-elevator.exe` con un solo aviso UAC.
- **Puntos de restauración y recuperación** — Lista, crea y elimina puntos de restauración del sistema y abre `rstrui.exe` desde Altair.
- **Copias de seguridad, ajustes y paquetes** — Exportación/importación `.toml`, UniGetUI `.ubundle`, WinGet JSON y `.ps1`, además de sincronización opcional con GitHub Secret Gist.
- **Personalización, atajos e 8 idiomas** — 6 temas integrados + `.toml`, Mica/Acrylic/Solid, densidad unificada (`Compacta`/`Cómoda`/`Amplia`), paleta de comandos (`Ctrl+K`), `Alt+Left` para volver, **mantener `Ctrl` (o tecla personalizada)** para mostrar atajos en toda la interfaz, recordatorio amable cada 15 días (desactivable para siempre) y 8 idiomas.
- **Seguridad con privilegios mínimos** — Corre sin privilegios; solo operaciones de sistema usan `altair-elevator.exe`. Scoop de usuario nunca eleva permisos. Verificación SHA-256 estricta.

## Descarga e instalación

Obtén la última versión en [GitHub Releases](https://github.com/dcryptoniun/AltairAppStore/releases/latest):

| Distribución | Mejor para | Detalles |
| :--- | :--- | :--- |
| **Instalador Setup** (`altair-vX.Y.Z-windows-x64-setup.exe`) | La mayoría | Menú Inicio, inicio automático opcional y registro CLI en `PATH`. |
| **ZIP Portable** (`altair-vX.Y.Z-windows-x64-portable.zip`) | Uso portable | Incluye `altair.portable`; datos y caché en `./data` y `./cache`. |

> [!NOTE]
> Los binarios no están firmados con Authenticode, por lo que Windows SmartScreen puede mostrar una advertencia. Verifica con `SHA256SUMS.txt`, el informe ClamAV/VirusTotal o `gh attestation verify <archivo> --repo dcryptoniun/AltairAppStore`.

## Fuentes de paquetes compatibles

- **Escritorio y tienda:** **WinGet**, **Microsoft Store**, **Scoop** (sin privilegios), **Chocolatey** (UAC), **GitHub Releases**
- **Herramientas globales de desarrollo:** **npm**, **pipx**, **uv tool**, **.NET Global Tools**, **Cargo**, **PowerShell Gallery**, **Bun**, **pip** *(desactivado por defecto)*, **vcpkg** *(desactivado por defecto)*
- **Solo inventario:** **Windows Registry (ARP)**

## Interfaz de línea de comandos (CLI)

```powershell
altair ui                                       # Abrir o enfocar la ventana
altair sync                                     # Sincronizar catálogo remoto y Scoop
altair check                                    # Comprobar actualizaciones pendientes
altair list [--updates] [--source <p>] [--json] # Listar apps instaladas o actualizaciones
altair favorites [--export favorites.toml]      # Ver o exportar favoritos
altair update --all                             # Instalar todas las actualizaciones
altair export --format toml --out apps.toml     # Exportar (toml | winget-json | ps1)
altair debloat status [--json]                  # Estado del debloater y build de Windows
altair debloat plan --preset safe-recommended   # Vista previa sin cambios
altair debloat apply --preset safe-recommended  # Instantánea, aplicar y verificar
altair debloat undo --latest                    # Revertir la última instantánea
```

Códigos de salida: `0` éxito · `1` error · `2` argumentos inválidos · `3` proveedor no disponible · `4` fallo parcial.

## Compilar desde el código fuente

Requiere Windows 10/11, [rustup](https://rustup.rs/), Visual Studio Build Tools (C++ y Windows SDK) y WinGet:

```powershell
git clone https://github.com/dcryptoniun/AltairAppStore.git
cd AltairAppStore
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p altair-app
```

## Estructura del proyecto

| Crate | Responsabilidad |
| :--- | :--- |
| [`altair-core`](crates/altair-core) | Modelos, ajustes, temas, i18n Fluent y paquetes |
| [`altair-catalog`](crates/altair-catalog) | Base SQLite + FTS5, parser `source2.msix` y sync SHA-256 |
| [`altair-pm`](crates/altair-pm) | Proveedores, inventario ARP, elevación, limpieza y protecciones |
| [`altair-app`](crates/altair-app) | UI GPUI, CLI (`altair.com`), bandeja y `altair-elevator.exe` |

## Contribuir, seguridad y licencia

- Lee [CONTRIBUTING.md](CONTRIBUTING.md) y [SECURITY.md](SECURITY.md).
- Apoya Altair: [GitHub Sponsors (@dcryptoniun)](https://github.com/sponsors/dcryptoniun) · [Buy Me a Coffee](https://buymeacoffee.com/mayankmeena).
- Licencia dual [MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE).
