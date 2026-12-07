<div align="center">
  <a href="https://atlasnative.com"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/hero-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/hero-light.webp"><img src="../images/readme/hero-dark.webp" alt="Ventana del gestor de archivos Atlas" width="100%"></picture></a>
  <br>
  <h3>El gestor de archivos a la velocidad del pensamiento.</h3>
  <p>Nativo, acelerado por GPU y 100% local — hecho con Rust y GPUI para Windows y Linux.</p>
  <p><sub><a href="../../README.md">English</a> · <b>Español</b> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.ru.md">Русский</a></sub></p>
  <p>
    <a href="https://apps.microsoft.com/detail/9MX95D1GDMR3">Microsoft Store</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="#instalación">Linux</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com">Sitio web</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com/benchmarks">Benchmarks</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://discord.gg/aeAvQ27bgG">Discord</a>
  </p>
</div>

<br>

## Teaser

<div align="center">
  <a href="https://atlasnative.com/media/atlas-teaser.mp4"><img src="../images/readme/teaser.webp" alt="Video teaser de Atlas" width="100%"></a>
  <p><sub>Teaser completo de 2:28 con sonido: <a href="https://atlasnative.com/media/atlas-teaser.mp4">MP4 1080p60</a> · <a href="https://atlasnative.com">atlasnative.com</a></sub></p>
</div>

<br>

## Rendimiento

<p>Construido sobre primitivas nativas del sistema — enumeración del kernel con <code>NtQueryDirectoryFile</code>, renderizado virtualizado O(1) en GPU, <code>CopyFile2</code> en paralelo y renombrado atómico en NTFS.</p>

<br>

<div align="center">
  <a href="https://atlasnative.com/benchmarks"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/stats-dark.svg"><source media="(prefers-color-scheme: light)" srcset="../images/readme/stats-light.svg"><img src="../images/readme/stats-dark.svg" alt="Benchmarks medidos de Atlas en Windows 11 frente al Explorador de Windows" width="100%"></picture></a>
</div>

<br>

<details>
<summary>Metodología y cifras detalladas (Windows 11)</summary>

<br>

<p>Medianas de 3 a 5 ejecuciones en <strong>Windows 11</strong> (<code>AMD Ryzen 7 5800X</code>, <code>NVIDIA GeForce RTX 3070</code>, NVMe local, compilación release-perf). Reporte completo en <a href="https://atlasnative.com/benchmarks">atlasnative.com/benchmarks</a>.</p>

| Operación | Atlas | Explorador de Windows | Mejora |
|---|---:|---:|---:|
| Apertura en caliente (primer frame / ventana completa) | **53 ms** / **97 ms** | — | ~100 ms en total |
| Inicio en frío (arranque rápido WARP → GPU) | **155 ms** | — | 161 ms con vista previa |
| Enumeración del kernel (100,000 archivos, `NtQueryDirectoryFile`) | **37 ms** | — | — |
| Abrir y ordenar carpeta con 100,000 archivos | **48 ms** | 5,000 ms+ | **100×+ más rápido** |
| Mover en el mismo volumen (128 MiB, metadatos NTFS) | **0.45 ms** (`<1 ms`) | 12.6 ms | **28× más rápido** |
| Copiar 2,000 archivos pequeños de 4 KiB (`CopyFile2`) | **356 ms** | 1,979 ms | **5.6× más rápido** |
| Eliminación permanente rápida (2,000 archivos) | **119 ms** | 617 ms | **5.2× más rápido** |
| Copiar archivo de 128 MiB (`3,360 MiB/s`) | **38 ms** | 67 ms | **1.8× más rápido** |

</details>

<br>

## Características

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-views-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-views-light.webp"><img src="../images/readme/render-views-dark.webp" alt="Cinco vistas, por panel" width="100%"></picture>
<p><strong>Cinco vistas, por panel</strong><br>Alterna entre Cuadrícula, Lista, Detalles, Columnas Miller y Árbol. Cada pestaña y panel dividido recuerda su propia vista.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-tabs-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-tabs-light.webp"><img src="../images/readme/render-tabs-dark.webp" alt="Pestañas, paneles divididos y restauración de sesión" width="100%"></picture>
<p><strong>Pestañas, paneles divididos y restauración de sesión</strong><br>Arrastra cualquier pestaña para dividir horizontal o verticalmente. Las pestañas abiertas, paneles divididos y rutas se guardan y restauran automáticamente al volver a abrir Atlas (además de <kbd>Ctrl+Shift+T</kbd> para reabrir pestañas cerradas).</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-search-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-search-light.webp"><img src="../images/readme/render-search-dark.webp" alt="Búsqueda difusa instantánea" width="100%"></picture>
<p><strong>Búsqueda difusa instantánea</strong><br>Servicio indexado en segundo plano que busca entre millones de rutas en ~9 ms con vistas previas en vivo y salto rápido <kbd>Ctrl+K</kbd>.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-convert-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-convert-light.webp"><img src="../images/readme/render-convert-dark.webp" alt="Conversión local sin conexión" width="100%"></picture>
<p><strong>Conversión local sin conexión</strong><br>Convierte imágenes, video, audio y documentos localmente desde la rueda radial sin subir un solo byte.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-menus-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-menus-light.webp"><img src="../images/readme/render-menus-dark.webp" alt="Paleta de comandos y menús con búsqueda" width="100%"></picture>
<p><strong>Paleta de comandos y menús con búsqueda</strong><br>Filtra cualquier acción y atajo con <kbd>Ctrl+Shift+P</kbd>, o haz clic derecho y escribe al instante incluyendo extensiones nativas de Windows.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-archives-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-archives-light.webp"><img src="../images/readme/render-archives-dark.webp" alt="Comprimidos como carpetas" width="100%"></picture>
<p><strong>Comprimidos como carpetas</strong><br>Explora, busca y previsualiza archivos dentro de ZIP, RAR, 7Z, TAR e ISO sin extraerlos antes.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-preview-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-preview-light.webp"><img src="../images/readme/render-preview-dark.webp" alt="Vista rápida y Drop Zone" width="100%"></picture>
<p><strong>Vista rápida y Drop Zone</strong><br>Pulsa <kbd>Space</kbd> para previsualizar imágenes, PDFs, Office, multimedia y código. Deja archivos en la Drop Zone mientras navegas a otra carpeta.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-storage-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-storage-light.webp"><img src="../images/readme/render-storage-dark.webp" alt="Espacio en disco y limpieza segura" width="100%"></picture>
<p><strong>Espacio en disco y limpieza segura</strong><br>Visualiza qué ocupa cada unidad con un mapa interactivo y libera gigabytes de forma segura en una sola pasada.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-network-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-network-light.webp"><img src="../images/readme/render-network-dark.webp" alt="Nube, NAS y bóveda privada" width="100%"></picture>
<p><strong>Nube, NAS y bóveda privada</strong><br>Monta Google Drive, OneDrive, Dropbox, SMB, SFTP, FTP y WebDAV en una barra lateral y protege carpetas sensibles con contraseña.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-themes-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-themes-light.webp"><img src="../images/readme/render-themes-dark.webp" alt="Temas Light y Dark en vivo" width="100%"></picture>
<p><strong>Temas Light y Dark en vivo</strong><br>Cambia entre temas integrados Light, Dark, Nord, Dracula y Rose Pine con vista previa al instante y packs de iconos de VS Code.</p>
</td>
</tr>
</table>

<details>
<summary>Capturas reales en Windows 11 (2560×1440)</summary>

<br>

<table>
<tr>
<td width="50%"><img src="../images/screenshots/atlas-store-01-split.png" alt="Split panes and tabs" width="100%"></td>
<td width="50%"><img src="../images/screenshots/atlas-store-02-search.png" alt="Subfolder search with PDF preview" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="../images/screenshots/atlas-store-03-preview-img.png" alt="Image preview pane" width="100%"></td>
<td width="50%"><img src="../images/screenshots/atlas-store-04-convert.png" alt="Radial local format converter" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="../images/screenshots/atlas-store-05-palette.png" alt="Command palette" width="100%"></td>
<td width="50%"><img src="../images/screenshots/atlas-store-06-tree.png" alt="Tree view" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="../images/screenshots/atlas-store-07-archive.png" alt="Archive browsing" width="100%"></td>
<td width="50%"><img src="../images/screenshots/atlas-store-08-cloud.png" alt="Cloud and server connections" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="../images/screenshots/atlas-store-09-theme.png" alt="Light and dark themes" width="100%"></td>
<td width="50%"><img src="../images/screenshots/atlas-store-10-settings.png" alt="Settings and Win+E integration" width="100%"></td>
</tr>
</table>

</details>

<br>

## Instalación

### Windows 10 / 11

- **Microsoft Store (recomendado):** [Descargar Atlas en Microsoft Store](https://apps.microsoft.com/detail/9MX95D1GDMR3) — gratis, con actualizaciones automáticas e integración opcional con <kbd>Win+E</kbd> que restaura el Explorador al desinstalar.

### Linux (`x86_64`)

Repositorios nativos firmados para APT, DNF, Pacman y Zypper, además de AUR, AppImage y Nix:

```bash
# Instalador universal (APT · DNF · Pacman · Zypper)
curl -fsSL https://neondeex.github.io/atlas-filemanager/install-linux.sh | sudo bash
```

```bash
# Arch Linux (AUR)
paru -S atlas-filemanager-bin
```

- **AppImage y tarballs:** [GitHub Releases](https://github.com/neondeex/atlas-filemanager/releases/latest)
- **Repositorios firmados y GPG:** [neondeex.github.io/atlas-filemanager](https://neondeex.github.io/atlas-filemanager/)
- **Nix:** se incluye `flake.nix` en la raíz del repositorio.

> **Plataformas:** Windows 10/11 y Linux disponibles ahora; macOS está en el roadmap.
>
> **Gratis y código abierto:** Atlas es gratuito sin necesidad de cuenta. Una **Founding License** opcional de pago único amplía límites (paneles, perfiles, conexiones en la nube, conversiones diarias y renombrado masivo) y financia el desarrollo independiente — ver [atlasnative.com/#pricing](https://atlasnative.com/#pricing).

<br>

## Atajos de teclado

Todos los atajos se pueden buscar y reasignar en Configuración (<kbd>Ctrl+,</kbd>).

| Atajo | Acción |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | Paleta de comandos |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Ir a carpeta (salto difuso) |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | Enfocar barra de direcciones |
| <kbd>Ctrl</kbd>+<kbd>T</kbd> / <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd> | Nueva / cerrar / reabrir pestaña |
| <kbd>Ctrl</kbd>+<kbd>Tab</kbd>, <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>9</kbd> | Cambiar de pestaña |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | Dividir horizontal / verticalmente |
| <kbd>F6</kbd>, <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> | Mover foco entre paneles |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd> / <kbd>Alt</kbd>+<kbd>↑</kbd> | Atrás / adelante / carpeta superior |
| <kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | Filtrar carpeta / buscar subcarpetas |
| <kbd>Space</kbd>, <kbd>Ctrl</kbd>+<kbd>I</kbd> | Vista rápida / inspector |
| <kbd>F2</kbd> | Renombrar / renombrado masivo |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> | Deshacer / rehacer operaciones |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | Conversor local de formatos |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Configuración |

<br>

## Compilar desde el código fuente

**Requisitos:** [Rust](https://rustup.rs/) (toolchain fijado en [`rust-toolchain.toml`](../../rust-toolchain.toml), seleccionado automáticamente por `cargo`).

- **Windows 10/11:** Visual Studio Build Tools (MSVC + Windows SDK).
- **Linux:** `clang`, `pkg-config`, Vulkan, X11/Wayland, OpenSSL, ALSA, Fontconfig, bzip2, lzma y paquetes de desarrollo de `ffmpeg` (ver [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)).

```bash
git clone https://github.com/neondeex/atlas-filemanager.git
cd atlas-filemanager

cargo run --release          # compilar y ejecutar Atlas
cargo check --workspace      # verificar tipos del workspace
cargo test --workspace       # ejecutar pruebas
```

La primera compilación construye GPUI y toma unos minutos. Los alias útiles están en [`.cargo/config.toml`](../../.cargo/config.toml). Para los límites de la edición Free, consulta [Build editions](../../docs/build-editions.md).

<br>

## Estructura del proyecto

| Ruta | Responsabilidad |
|---|---|
| `crates/atlas-model` | Tipos compartidos, configuración y estado de la aplicación |
| `crates/atlas-core` | Sistema de archivos, búsqueda, vista previa, conversión local, comprimidos y red |
| `crates/atlas-ui` | Interfaz GPUI: vistas, superposiciones, arrastrar y soltar, temas e idiomas |
| `crates/atlas-win-space` | Analizador de espacio en disco y limpieza para Windows |
| `crates/atlas-search-service` | Servicio de búsqueda indexada en segundo plano |
| `extensions/` | Extensiones oficiales declarativas y sidecar (iconos, miniaturas, Pandoc, Opus, nube) |
| `vendor/` | Forks parcheados de GPUI y `gpui-component` (Apache-2.0) |
| `docs/` | Guías de arquitectura, ediciones y SDK de extensiones |

Consulta [ARCHITECTURE.md](../../ARCHITECTURE.md) para las reglas de dependencias y [docs/extensions.md](../../docs/extensions.md) para crear extensiones.

<br>

## Contribuir

Reportes de errores, traducciones y pull requests son bienvenidos.

- Lee [CONTRIBUTING.md](../../CONTRIBUTING.md) y el [Código de Conducta](../../CODE_OF_CONDUCT.md) antes de abrir un PR.
- Abre un [issue](https://github.com/neondeex/atlas-filemanager/issues) para reportar errores o proponer cambios.
- Únete a [Discord](https://discord.gg/aeAvQ27bgG) para conversar y votar en el roadmap.
- Para reportar vulnerabilidades de seguridad, revisa [SECURITY.md](../../SECURITY.md).

## License

Atlas se distribuye bajo **[GNU AGPL v3.0 o posterior](../../LICENSE)**. Los componentes de terceros conservan sus licencias originales; consulta [NOTICE](../../NOTICE) y [`legal/THIRD-PARTY-NOTICES.txt`](../../legal/THIRD-PARTY-NOTICES.txt).

El nombre y el logotipo de Atlas no están cubiertos por la licencia AGPL.
