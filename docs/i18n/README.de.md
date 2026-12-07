<div align="center">
  <a href="https://atlasnative.com"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/hero-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/hero-light.webp"><img src="../images/readme/hero-dark.webp" alt="Atlas Dateimanager-Fenster" width="100%"></picture></a>
  <br>
  <h3>Der Dateimanager in Gedankengeschwindigkeit.</h3>
  <p>Nativ, GPU-beschleunigt und Local-First — mit Rust und GPUI für Windows und Linux gebaut.</p>
  <p><sub><a href="../../README.md">English</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <b>Deutsch</b> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.ru.md">Русский</a></sub></p>
  <p>
    <a href="https://apps.microsoft.com/detail/9MX95D1GDMR3">Microsoft Store</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="#installation">Linux</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com">Website</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com/benchmarks">Benchmarks</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://discord.gg/aeAvQ27bgG">Discord</a>
  </p>
</div>

<br>

## Teaser

<div align="center">
  <a href="https://atlasnative.com/media/atlas-teaser.mp4"><img src="../images/readme/teaser.webp" alt="Atlas Teaser-Video" width="100%"></a>
  <p><sub>Vollständiger 2:28-Teaser mit Ton: <a href="https://atlasnative.com/media/atlas-teaser.mp4">1080p60 MP4</a> · <a href="https://atlasnative.com">atlasnative.com</a></sub></p>
</div>

<br>

## Performance

<p>Auf nativen OS-Primitiven aufgebaut — <code>NtQueryDirectoryFile</code>-Kernel-Enumeration, virtualisiertes O(1)-GPU-Rendering, paralleles <code>CopyFile2</code> und atomare NTFS-Metadatenoperationen.</p>

<br>

<div align="center">
  <a href="https://atlasnative.com/benchmarks"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/stats-dark.svg"><source media="(prefers-color-scheme: light)" srcset="../images/readme/stats-light.svg"><img src="../images/readme/stats-dark.svg" alt="Gemessene Windows-11-Startzeiten und Explorer-Vergleichsbenchmarks von Atlas" width="100%"></picture></a>
</div>

<br>

<details>
<summary>Methodik und Rohdaten (Windows 11)</summary>

<br>

<p>Mediane aus 3–5 Durchläufen unter <strong>Windows 11</strong> (<code>AMD Ryzen 7 5800X</code>, <code>NVIDIA GeForce RTX 3070</code>, lokale NVMe-SSD, release-perf-Build). Vollständiger Bericht unter <a href="https://atlasnative.com/benchmarks">atlasnative.com/benchmarks</a>.</p>

| Vorgang | Atlas | Windows Explorer | Faktor |
|---|---:|---:|---:|
| Warmstart-Fenster (erster Frame / vollständiges Fenster) | **53 ms** / **97 ms** | — | ~100 ms gesamt |
| Kaltstart (WARP Fast-Boot → GPU-Hot-Swap) | **155 ms** | — | 161 ms mit Vorschau |
| Kernel-Enumeration (100.000 Dateien, `NtQueryDirectoryFile`) | **37 ms** | — | — |
| Ordner mit 100.000 Dateien öffnen & sortieren | **48 ms** | 5.000 ms+ | **100×+ schneller** |
| Verschieben auf demselben Volume (128 MiB NTFS) | **0,45 ms** (`<1 ms`) | 12,6 ms | **28× schneller** |
| 2.000 kleine Dateien (4 KiB) kopieren (`CopyFile2`) | **356 ms** | 1.979 ms | **5,6× schneller** |
| Schnelles endgültiges Löschen (2.000 Dateien) | **119 ms** | 617 ms | **5,2× schneller** |
| 128-MiB-Einzeldatei kopieren (`3.360 MiB/s`) | **38 ms** | 67 ms | **1,8× schneller** |

</details>

<br>

## Funktionen

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-views-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-views-light.webp"><img src="../images/readme/render-views-dark.webp" alt="Fünf Ansichten pro Bereich" width="100%"></picture>
<p><strong>Fünf Ansichten pro Bereich</strong><br>Raster, Liste, Details, Miller-Spalten und Baumansicht — jeder Tab und jeder geteilte Bereich merkt sich sein Layout.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-tabs-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-tabs-light.webp"><img src="../images/readme/render-tabs-dark.webp" alt="Tabs, Split-Panes & Sitzungswiederherstellung" width="100%"></picture>
<p><strong>Tabs, Split-Panes & Sitzungswiederherstellung</strong><br>Ziehe jeden Tab in eine horizontale oder vertikale Teilung. Offene Tabs, Split-Layouts und Pfade werden beim Neustart automatisch gespeichert und wiederhergestellt (<kbd>Ctrl+Shift+T</kbd> öffnet geschlossene Tabs erneut).</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-search-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-search-light.webp"><img src="../images/readme/render-search-dark.webp" alt="Sofortige Fuzzy-Suche" width="100%"></picture>
<p><strong>Sofortige Fuzzy-Suche</strong><br>Der Hintergrund-Index findet Dateien über Millionen Pfade in ~9 ms inklusive Live-Vorschau und <kbd>Ctrl+K</kbd> Ordnersprung.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-convert-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-convert-light.webp"><img src="../images/readme/render-convert-dark.webp" alt="Offline-Formatkonvertierung" width="100%"></picture>
<p><strong>Offline-Formatkonvertierung</strong><br>Konvertiere Bilder, Videos, Audio und Dokumente lokal über das Radialmenü ohne ein einziges Byte hochzuladen.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-menus-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-menus-light.webp"><img src="../images/readme/render-menus-dark.webp" alt="Befehlspalette & durchsuchbare Menüs" width="100%"></picture>
<p><strong>Befehlspalette & durchsuchbare Menüs</strong><br>Filtere alle Aktionen und Kürzel sofort mit <kbd>Ctrl+Shift+P</kbd> oder per Rechtsklick und direkter Eingabe inklusive Windows-Shell-Erweiterungen.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-archives-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-archives-light.webp"><img src="../images/readme/render-archives-dark.webp" alt="Archive wie Ordner durchsuchen" width="100%"></picture>
<p><strong>Archive wie Ordner durchsuchen</strong><br>ZIP, RAR, 7Z, TAR und ISO direkt durchstöbern, durchsuchen und in der Vorschau ansehen — ohne vorheriges Entpacken.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-preview-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-preview-light.webp"><img src="../images/readme/render-preview-dark.webp" alt="Quick Look & Drop Zone" width="100%"></picture>
<p><strong>Quick Look & Drop Zone</strong><br><kbd>Space</kbd> zeigt Bilder, PDFs, Office-Dateien, Medien und Code sofort an. Lege Dateien in der Drop Zone ab, während du frei navigierst.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-storage-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-storage-light.webp"><img src="../images/readme/render-storage-dark.webp" alt="Speicheranalyse & sichere Bereinigung" width="100%"></picture>
<p><strong>Speicheranalyse & sichere Bereinigung</strong><br>Erkenne mit der interaktiven Treemap sofort große Speicherfresser und gib Gigabyte sicher in einem Durchgang frei.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-network-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-network-light.webp"><img src="../images/readme/render-network-dark.webp" alt="Cloud, NAS & privater Tresor" width="100%"></picture>
<p><strong>Cloud, NAS & privater Tresor</strong><br>Google Drive, OneDrive, Dropbox, SMB, SFTP, FTP und WebDAV in einer Seitenleiste sowie passwortgeschützte Ordner.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-themes-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-themes-light.webp"><img src="../images/readme/render-themes-dark.webp" alt="Live Light- & Dark-Themes" width="100%"></picture>
<p><strong>Live Light- & Dark-Themes</strong><br>Wechsle zwischen Light, Dark, Nord, Dracula und Rose Pine mit sofortiger Live-Vorschau und VS-Code-Icon-Packs.</p>
</td>
</tr>
</table>

<details>
<summary>Windows-11-Screenshots (2560×1440)</summary>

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

## Installation

### Windows 10 / 11

- **Microsoft Store (empfohlen):** [Atlas im Microsoft Store](https://apps.microsoft.com/detail/9MX95D1GDMR3) — kostenlos, mit automatischen Updates und optionaler <kbd>Win+E</kbd>-Integration, die den Explorer bei Deinstallation sauber wiederherstellt.

### Linux (`x86_64`)

Signierte native Repositories für APT, DNF, Pacman und Zypper sowie AUR, AppImage und Nix:

```bash
# Universelles Installationsskript (APT · DNF · Pacman · Zypper)
curl -fsSL https://neondeex.github.io/atlas-filemanager/install-linux.sh | sudo bash
```

```bash
# Arch Linux (AUR)
paru -S atlas-filemanager-bin
```

- **AppImage & Tarballs:** [GitHub Releases](https://github.com/neondeex/atlas-filemanager/releases/latest)
- **Signierte Repositories & GPG:** [neondeex.github.io/atlas-filemanager](https://neondeex.github.io/atlas-filemanager/)
- **Nix:** Eine `flake.nix` liegt im Projekt-Root.

> **Plattformen:** Windows 10/11 und Linux sind verfügbar; macOS ist geplant.
>
> **Kostenlos & Open Source:** Atlas ist ohne Konto kostenlos nutzbar. Eine optionale einmalige **Founding License** erhöht Limits und finanziert die unabhängige Entwicklung — siehe [atlasnative.com/#pricing](https://atlasnative.com/#pricing).

<br>

## Tastenkürzel

Alle Tastenkürzel lassen sich in den Einstellungen (<kbd>Ctrl+,</kbd>) suchen und anpassen.

| Kürzel | Aktion |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | Befehlspalette |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Zu Ordner springen (Fuzzy) |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | Adressleiste fokussieren |
| <kbd>Ctrl</kbd>+<kbd>T</kbd> / <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd> | Neuer / schließen / Tab wiederherstellen |
| <kbd>Ctrl</kbd>+<kbd>Tab</kbd>, <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>9</kbd> | Tabs wechseln |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | Horizontal / vertikal teilen |
| <kbd>F6</kbd>, <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> | Fokus zwischen Bereichen bewegen |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd> / <kbd>Alt</kbd>+<kbd>↑</kbd> | Zurück / vor / übergeordneter Ordner |
| <kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | Ordner filtern / Unterordner durchsuchen |
| <kbd>Space</kbd>, <kbd>Ctrl</kbd>+<kbd>I</kbd> | Quick-Look-Vorschau / Inspektor |
| <kbd>F2</kbd> | Umbenennen / Stapelumbenennung |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> | Dateiaktionen rückgängig / wiederholen |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | Lokaler Formatkonverter |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Einstellungen |

<br>

## Aus dem Quellcode bauen

**Voraussetzungen:** [Rust](https://rustup.rs/) (Toolchain in [`rust-toolchain.toml`](../../rust-toolchain.toml) fixiert, wird von `cargo` automatisch gewählt).

- **Windows 10/11:** Visual Studio Build Tools (MSVC + Windows SDK).
- **Linux:** `clang`, `pkg-config`, Vulkan, X11/Wayland, OpenSSL, ALSA, Fontconfig, bzip2, lzma und `ffmpeg`-Entwicklungspakete (siehe [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)).

```bash
git clone https://github.com/neondeex/atlas-filemanager.git
cd atlas-filemanager

cargo run --release          # Atlas bauen und starten
cargo check --workspace      # Typprüfung für den Workspace
cargo test --workspace       # Alle Tests ausführen
```

Der erste Build kompiliert GPUI und dauert einige Minuten. Aliase finden sich in [`.cargo/config.toml`](../../.cargo/config.toml), Infos zur Free-Edition unter [Build editions](../../docs/build-editions.md).

<br>

## Projektstruktur

| Pfad | Aufgabe |
|---|---|
| `crates/atlas-model` | Gemeinsame Datentypen, Einstellungen und Anwendungszustand |
| `crates/atlas-core` | Dateisystem, Suche, Vorschau, lokale Konvertierung, Archive, Cloud & Netzwerk |
| `crates/atlas-ui` | GPUI-Desktop-Oberfläche: Ansichten, Overlays, Drag & Drop, Themes und Lokalisierung |
| `crates/atlas-win-space` | Windows-Speicheranalyse und Bereinigungs-Engine |
| `crates/atlas-search-service` | Hintergrund-Suchdienst mit Index |
| `extensions/` | Offizielle deklarative und Sidecar-Erweiterungen (Icons, Thumbnails, Pandoc, Opus, Cloud) |
| `vendor/` | Gepatchte Forks von GPUI und `gpui-component` (Apache-2.0) |
| `docs/` | Architektur-Guides, Build-Editionen und Erweiterungs-SDK |

Siehe [ARCHITECTURE.md](../../ARCHITECTURE.md) für Crate-Abhängigkeiten und [docs/extensions.md](../../docs/extensions.md) für eigene Erweiterungen.

<br>

## Mitwirken

Fehlerberichte, Übersetzungen und Pull Requests sind willkommen.

- Lies [CONTRIBUTING.md](../../CONTRIBUTING.md) und den [Verhaltenskodex](../../CODE_OF_CONDUCT.md) vor dem Öffnen eines PR.
- Öffne ein [Issue](https://github.com/neondeex/atlas-filemanager/issues) für Fehler oder Vorschläge.
- Tritt dem [Discord](https://discord.gg/aeAvQ27bgG) für Austausch und Roadmap-Feedback bei.
- Sicherheitslücken bitte privat gemäß [SECURITY.md](../../SECURITY.md) melden.

## License

Atlas steht unter der **[GNU AGPL v3.0 oder neuer](../../LICENSE)**. Drittanbieterkomponenten behalten ihre eigenen Lizenzen; siehe [NOTICE](../../NOTICE) und [`legal/THIRD-PARTY-NOTICES.txt`](../../legal/THIRD-PARTY-NOTICES.txt).

Name und Logo von Atlas fallen nicht unter die AGPL-Lizenz.
