<div align="center">
  <a href="https://atlasnative.com"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/hero-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/hero-light.webp"><img src="../images/readme/hero-dark.webp" alt="Fenêtre du gestionnaire de fichiers Atlas" width="100%"></picture></a>
  <br>
  <h3>Le gestionnaire de fichiers à la vitesse de la pensée.</h3>
  <p>Natif, accéléré par GPU et local-first — conçu en Rust et GPUI pour Windows et Linux.</p>
  <p><sub><a href="../../README.md">English</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.de.md">Deutsch</a> · <b>Français</b> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.ru.md">Русский</a></sub></p>
  <p>
    <a href="https://apps.microsoft.com/detail/9MX95D1GDMR3">Microsoft Store</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="#installation">Linux</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com">Site web</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com/benchmarks">Benchmarks</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://discord.gg/aeAvQ27bgG">Discord</a>
  </p>
</div>

<br>

## Teaser

<div align="center">
  <a href="https://atlasnative.com/media/atlas-teaser.mp4"><img src="../images/readme/teaser.webp" alt="Vidéo teaser Atlas" width="100%"></a>
  <p><sub>Teaser complet de 2:28 avec son : <a href="https://atlasnative.com/media/atlas-teaser.mp4">MP4 1080p60</a> · <a href="https://atlasnative.com">atlasnative.com</a></sub></p>
</div>

<br>

## Performances

<p>Bâti sur les primitives natives du système — énumération noyau <code>NtQueryDirectoryFile</code>, rendu GPU virtualisé O(1), <code>CopyFile2</code> parallèle et opérations atomiques de métadonnées NTFS.</p>

<br>

<div align="center">
  <a href="https://atlasnative.com/benchmarks"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/stats-dark.svg"><source media="(prefers-color-scheme: light)" srcset="../images/readme/stats-light.svg"><img src="../images/readme/stats-dark.svg" alt="Mesures de démarrage Windows 11 et comparatif Atlas face à l’Explorateur Windows" width="100%"></picture></a>
</div>

<br>

<details>
<summary>Méthodologie et chiffres bruts (Windows 11)</summary>

<br>

<p>Médianes sur 3 à 5 exécutions sous <strong>Windows 11</strong> (<code>AMD Ryzen 7 5800X</code>, <code>NVIDIA GeForce RTX 3070</code>, SSD NVMe local, build release-perf). Rapport complet sur <a href="https://atlasnative.com/benchmarks">atlasnative.com/benchmarks</a>.</p>

| Opération | Atlas | Explorateur Windows | Gain |
|---|---:|---:|---:|
| Ouverture à chaud (premier rendu / fenêtre complète) | **53 ms** / **97 ms** | — | ~100 ms au total |
| Lancement à froid (WARP rapide → bascule GPU) | **155 ms** | — | 161 ms avec aperçu |
| Énumération noyau (100 000 fichiers, `NtQueryDirectoryFile`) | **37 ms** | — | — |
| Ouvrir et trier un dossier de 100 000 fichiers | **48 ms** | 5 000 ms+ | **100×+ plus rapide** |
| Déplacement sur le même volume (128 Mio, NTFS) | **0,45 ms** (`<1 ms`) | 12,6 ms | **28× plus rapide** |
| Copie de 2 000 petits fichiers de 4 Kio (`CopyFile2`) | **356 ms** | 1 979 ms | **5,6× plus rapide** |
| Suppression définitive rapide (2 000 fichiers) | **119 ms** | 617 ms | **5,2× plus rapide** |
| Copie d’un fichier de 128 Mio (`3 360 Mio/s`) | **38 ms** | 67 ms | **1,8× plus rapide** |

</details>

<br>

## Fonctionnalités

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-views-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-views-light.webp"><img src="../images/readme/render-views-dark.webp" alt="Cinq vues, par panneau" width="100%"></picture>
<p><strong>Cinq vues, par panneau</strong><br>Grille, Liste, Détails, Colonnes Miller et Arborescence — chaque onglet et panneau scindé mémorise sa disposition.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-tabs-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-tabs-light.webp"><img src="../images/readme/render-tabs-dark.webp" alt="Onglets, volets scindés et restauration de session" width="100%"></picture>
<p><strong>Onglets, volets scindés et restauration de session</strong><br>Glissez un onglet pour diviser horizontalement ou verticalement. Les onglets ouverts, dispositions scindées et chemins sont automatiquement sauvegardés et restaurés au redémarrage (<kbd>Ctrl+Shift+T</kbd> rouvre un onglet fermé).</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-search-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-search-light.webp"><img src="../images/readme/render-search-dark.webp" alt="Recherche floue instantanée" width="100%"></picture>
<p><strong>Recherche floue instantanée</strong><br>Un service d’indexation en arrière-plan trouve vos fichiers parmi des millions de chemins en ~9 ms avec aperçu en direct et saut <kbd>Ctrl+K</kbd>.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-convert-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-convert-light.webp"><img src="../images/readme/render-convert-dark.webp" alt="Conversion de formats hors ligne" width="100%"></picture>
<p><strong>Conversion de formats hors ligne</strong><br>Convertissez images, vidéos, audio et documents localement depuis la roue radiale sans envoyer un seul octet en ligne.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-menus-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-menus-light.webp"><img src="../images/readme/render-menus-dark.webp" alt="Palette de commandes et menus filtrables" width="100%"></picture>
<p><strong>Palette de commandes et menus filtrables</strong><br>Filtrez chaque action avec <kbd>Ctrl+Shift+P</kbd> ou faites un clic droit et tapez directement, extensions shell Windows incluses.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-archives-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-archives-light.webp"><img src="../images/readme/render-archives-dark.webp" alt="Archives comme des dossiers" width="100%"></picture>
<p><strong>Archives comme des dossiers</strong><br>Parcourez, recherchez et prévisualisez le contenu des archives ZIP, RAR, 7Z, TAR et ISO sans les extraire.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-preview-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-preview-light.webp"><img src="../images/readme/render-preview-dark.webp" alt="Aperçu rapide et Drop Zone" width="100%"></picture>
<p><strong>Aperçu rapide et Drop Zone</strong><br>Appuyez sur <kbd>Space</kbd> pour prévisualiser images, PDF, documents Office, médias et code. Déposez des fichiers dans la Drop Zone le temps de naviguer ailleurs.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-storage-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-storage-light.webp"><img src="../images/readme/render-storage-dark.webp" alt="Espace disque et nettoyage sûr" width="100%"></picture>
<p><strong>Espace disque et nettoyage sûr</strong><br>Visualisez ce qui remplit chaque lecteur avec une carte interactive et libérez des gigaoctets en toute sécurité.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-network-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-network-light.webp"><img src="../images/readme/render-network-dark.webp" alt="Cloud, NAS et coffre privé" width="100%"></picture>
<p><strong>Cloud, NAS et coffre privé</strong><br>Montez Google Drive, OneDrive, Dropbox, SMB, SFTP, FTP et WebDAV dans une barre latérale et verrouillez vos dossiers sensibles par mot de passe.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-themes-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-themes-light.webp"><img src="../images/readme/render-themes-dark.webp" alt="Thèmes clair et sombre en direct" width="100%"></picture>
<p><strong>Thèmes clair et sombre en direct</strong><br>Passez de Light à Dark, Nord, Dracula ou Rose Pine avec aperçu instantané et packs d’icônes VS Code.</p>
</td>
</tr>
</table>

<details>
<summary>Captures d’écran Windows 11 (2560×1440)</summary>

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

- **Microsoft Store (recommandé) :** [Obtenir Atlas sur le Microsoft Store](https://apps.microsoft.com/detail/9MX95D1GDMR3) — gratuit, mises à jour automatiques et intégration <kbd>Win+E</kbd> optionnelle qui restaure proprement l’Explorateur à la désinstallation.

### Linux (`x86_64`)

Dépôts natifs signés pour APT, DNF, Pacman et Zypper, plus AUR, AppImage et Nix :

```bash
# Installateur universel (APT · DNF · Pacman · Zypper)
curl -fsSL https://neondeex.github.io/atlas-filemanager/install-linux.sh | sudo bash
```

```bash
# Arch Linux (AUR)
paru -S atlas-filemanager-bin
```

- **AppImage et archives :** [GitHub Releases](https://github.com/neondeex/atlas-filemanager/releases/latest)
- **Dépôts signés et GPG :** [neondeex.github.io/atlas-filemanager](https://neondeex.github.io/atlas-filemanager/)
- **Nix :** un fichier `flake.nix` est inclus à la racine du dépôt.

> **Plateformes :** Windows 10/11 et Linux sont disponibles ; macOS est prévu.
>
> **Gratuit et open source :** Atlas est utilisable gratuitement sans compte. Une **Founding License** optionnelle à paiement unique relève les limites et finance le développement indépendant — voir [atlasnative.com/#pricing](https://atlasnative.com/#pricing).

<br>

## Raccourcis clavier

Chaque raccourci peut être recherché et modifié dans les Paramètres (<kbd>Ctrl+,</kbd>).

| Raccourci | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | Palette de commandes |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Aller au dossier (recherche floue) |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | Activer la barre d’adresse |
| <kbd>Ctrl</kbd>+<kbd>T</kbd> / <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd> | Nouvel onglet / fermer / rouvrir |
| <kbd>Ctrl</kbd>+<kbd>Tab</kbd>, <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>9</kbd> | Changer d’onglet |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | Scinder horizontalement / verticalement |
| <kbd>F6</kbd>, <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> | Déplacer le focus entre volets |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd> / <kbd>Alt</kbd>+<kbd>↑</kbd> | Précédent / suivant / dossier parent |
| <kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | Filtrer le dossier / rechercher dans les sous-dossiers |
| <kbd>Space</kbd>, <kbd>Ctrl</kbd>+<kbd>I</kbd> | Aperçu rapide / inspecteur |
| <kbd>F2</kbd> | Renommer / renommage par lot |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> | Annuler / rétablir une opération |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | Convertisseur local de formats |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Paramètres |

<br>

## Compiler depuis les sources

**Prérequis :** [Rust](https://rustup.rs/) (chaîne d’outils fixée dans [`rust-toolchain.toml`](../../rust-toolchain.toml), sélectionnée automatiquement par `cargo`).

- **Windows 10/11 :** Visual Studio Build Tools (MSVC + Windows SDK).
- **Linux :** `clang`, `pkg-config`, Vulkan, X11/Wayland, OpenSSL, ALSA, Fontconfig, bzip2, lzma et paquets de développement `ffmpeg` (voir [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)).

```bash
git clone https://github.com/neondeex/atlas-filemanager.git
cd atlas-filemanager

cargo run --release          # compiler et lancer Atlas
cargo check --workspace      # vérifier les types du workspace
cargo test --workspace       # lancer tous les tests
```

La première compilation construit GPUI et prend quelques minutes. Les alias utiles figurent dans [`.cargo/config.toml`](../../.cargo/config.toml). Pour les limites de l’édition Free, voir [Build editions](../../docs/build-editions.md).

<br>

## Structure du projet

| Chemin | Rôle |
|---|---|
| `crates/atlas-model` | Types partagés, paramètres et état de l’application |
| `crates/atlas-core` | Système de fichiers, recherche, aperçu, conversion locale, archives, cloud et réseau |
| `crates/atlas-ui` | Interface GPUI : vues, superpositions, glisser-déposer, thèmes et traductions |
| `crates/atlas-win-space` | Analyseur d’espace disque et moteur de nettoyage Windows |
| `crates/atlas-search-service` | Service d’indexation et recherche en arrière-plan |
| `extensions/` | Extensions officielles déclaratives et sidecar (icônes, vignettes, Pandoc, Opus, cloud) |
| `vendor/` | Forks patchés de GPUI et `gpui-component` (Apache-2.0) |
| `docs/` | Guides d’architecture, éditions et documentation SDK d’extensions |

Consultez [ARCHITECTURE.md](../../ARCHITECTURE.md) pour les règles de dépendances et [docs/extensions.md](../../docs/extensions.md) pour créer une extension.

<br>

## Contribuer

Les rapports de bugs, traductions et pull requests sont les bienvenus.

- Lisez [CONTRIBUTING.md](../../CONTRIBUTING.md) et le [Code de conduite](../../CODE_OF_CONDUCT.md) avant d’ouvrir une PR.
- Ouvrez une [issue](https://github.com/neondeex/atlas-filemanager/issues) pour signaler un bug ou proposer une évolution.
- Rejoignez [Discord](https://discord.gg/aeAvQ27bgG) pour échanger et suivre la feuille de route.
- Pour signaler une faille de sécurité, consultez [SECURITY.md](../../SECURITY.md).

## License

Atlas est distribué sous licence **[GNU AGPL v3.0 ou ultérieure](../../LICENSE)**. Les composants tiers conservent leurs licences respectives ; voir [NOTICE](../../NOTICE) et [`legal/THIRD-PARTY-NOTICES.txt`](../../legal/THIRD-PARTY-NOTICES.txt).

Le nom et le logo Atlas ne sont pas couverts par la licence AGPL.
