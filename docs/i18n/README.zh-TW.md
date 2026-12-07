<div align="center">
  <a href="https://atlasnative.com"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/hero-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/hero-light.webp"><img src="../images/readme/hero-dark.webp" alt="Atlas 檔案管理器視窗" width="100%"></picture></a>
  <br>
  <h3>檔案管理器，快如思維。</h3>
  <p>原生、GPU 加速、本機優先 — 使用 Rust 與 GPUI 為 Windows 與 Linux 打造。</p>
  <p><sub><a href="../../README.md">English</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">简体中文</a> · <b>繁體中文</b> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.ru.md">Русский</a></sub></p>
  <p>
    <a href="https://apps.microsoft.com/detail/9MX95D1GDMR3">Microsoft Store</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="#安裝">Linux</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com">官方網站</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com/benchmarks">效能基準</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://discord.gg/aeAvQ27bgG">Discord</a>
  </p>
</div>

<br>

## 預告影片

<div align="center">
  <a href="https://atlasnative.com/media/atlas-teaser.mp4"><img src="../images/readme/teaser.webp" alt="Atlas 預告影片" width="100%"></a>
  <p><sub>觀看 2:28 完整有聲預告：<a href="https://atlasnative.com/media/atlas-teaser.mp4">1080p60 MP4</a> · <a href="https://atlasnative.com">atlasnative.com</a></sub></p>
</div>

<br>

## 效能表現

<p>建構於原生作業系統原語之上 — <code>NtQueryDirectoryFile</code> 核心列舉、O(1) 虛擬化 GPU 繪製、平行 <code>CopyFile2</code> 與原子級 NTFS 中繼資料操作。</p>

<br>

<div align="center">
  <a href="https://atlasnative.com/benchmarks"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/stats-dark.svg"><source media="(prefers-color-scheme: light)" srcset="../images/readme/stats-light.svg"><img src="../images/readme/stats-dark.svg" alt="Atlas 於 Windows 11 的啟動速度與 Windows 檔案總管對比基準測試" width="100%"></picture></a>
</div>

<br>

<details>
<summary>測試方法與詳細數據（Windows 11）</summary>

<br>

<p>所有數據為 <strong>Windows 11</strong> 環境 3–5 次執行之中位數（<code>AMD Ryzen 7 5800X</code>、<code>NVIDIA GeForce RTX 3070</code>、本機 NVMe SSD、release-perf 建置）。完整報告請見 <a href="https://atlasnative.com/benchmarks">atlasnative.com/benchmarks</a>。</p>

| 操作 | Atlas | Windows 檔案總管 | 倍率 |
|---|---:|---:|---:|
| 熱啟動視窗（首幀繪製 / 完整視窗） | **53 ms** / **97 ms** | — | 端到端約 100 ms |
| 冷啟動程序（WARP 快速啟動 → GPU 熱切換） | **155 ms** | — | 含預覽 161 ms |
| 核心目錄列舉（100,000 檔案，`NtQueryDirectoryFile`） | **37 ms** | — | — |
| 開啟並排序 100,000 檔案資料夾 | **48 ms** | 5,000 ms+ | **快 100×+** |
| 同磁碟區移動（128 MiB NTFS 中繼資料重新命名） | **0.45 ms** (`<1 ms`) | 12.6 ms | **快 28×** |
| 複製 2,000 個 4 KiB 小檔案（平行 `CopyFile2`） | **356 ms** | 1,979 ms | **快 5.6×** |
| 快速永久刪除（2,000 個檔案，平行） | **119 ms** | 617 ms | **快 5.2×** |
| 複製 128 MiB 單檔（`3,360 MiB/s`） | **38 ms** | 67 ms | **快 1.8×** |

</details>

<br>

## 主要功能

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-views-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-views-light.webp"><img src="../images/readme/render-views-dark.webp" alt="五種檢視，依窗格記憶" width="100%"></picture>
<p><strong>五種檢視，依窗格記憶</strong><br>於格狀、清單、詳細資料、Miller 欄位與樹狀檢視間切換，每個分頁與分割窗格皆各自記住版面。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-tabs-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-tabs-light.webp"><img src="../images/readme/render-tabs-dark.webp" alt="分頁、分割窗格與工作階段自動還原" width="100%"></picture>
<p><strong>分頁、分割窗格與工作階段自動還原</strong><br>拖曳任意分頁即可水平或垂直分割。已開啟的分頁、分割配置與路徑會在重新啟動後自動儲存並還原（亦可按 <kbd>Ctrl+Shift+T</kbd> 重新開啟已關閉分頁）。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-search-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-search-light.webp"><img src="../images/readme/render-search-dark.webp" alt="即時模糊搜尋" width="100%"></picture>
<p><strong>即時模糊搜尋</strong><br>背景索引服務在約 9 ms 內跨數百萬路徑搜尋檔案，搭配即時預覽與 <kbd>Ctrl+K</kbd> 資料夾跳轉。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-convert-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-convert-light.webp"><img src="../images/readme/render-convert-dark.webp" alt="離線本機格式轉換" width="100%"></picture>
<p><strong>離線本機格式轉換</strong><br>透過放射狀轉盤在本機直接轉換圖片、影片、音訊與文件，無須上傳任何位元組。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-menus-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-menus-light.webp"><img src="../images/readme/render-menus-dark.webp" alt="命令面板與可搜尋右鍵選單" width="100%"></picture>
<p><strong>命令面板與可搜尋右鍵選單</strong><br>以 <kbd>Ctrl+Shift+P</kbd> 即時篩選動作與快速鍵，或按右鍵直接鍵入並支援 Windows 原生殼層擴充。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-archives-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-archives-light.webp"><img src="../images/readme/render-archives-dark.webp" alt="像資料夾般瀏覽壓縮檔" width="100%"></picture>
<p><strong>像資料夾般瀏覽壓縮檔</strong><br>無須先解壓縮，直接瀏覽、搜尋與預覽 ZIP、RAR、7Z、TAR 與 ISO 內部檔案。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-preview-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-preview-light.webp"><img src="../images/readme/render-preview-dark.webp" alt="空白鍵快速預覽與暫存區" width="100%"></picture>
<p><strong>空白鍵快速預覽與暫存區</strong><br>按 <kbd>Space</kbd> 即時預覽圖片、PDF、Office 文件、影音與程式碼；可將檔案暫放於 Drop Zone 同時瀏覽其他資料夾。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-storage-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-storage-light.webp"><img src="../images/readme/render-storage-dark.webp" alt="磁碟空間分析與安全清理" width="100%"></picture>
<p><strong>磁碟空間分析與安全清理</strong><br>以互動式空間圖表掌握每個磁碟區占用狀況，一鍵安全釋放數 GB 空間。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-network-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-network-light.webp"><img src="../images/readme/render-network-dark.webp" alt="雲端、NAS 與私密保險箱" width="100%"></picture>
<p><strong>雲端、NAS 與私密保險箱</strong><br>於同一側邊欄掛載 Google Drive、OneDrive、Dropbox、SMB、SFTP、FTP 與 WebDAV，並以密碼保護私密資料夾。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-themes-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-themes-light.webp"><img src="../images/readme/render-themes-dark.webp" alt="即時淺色與深色佈景主題" width="100%"></picture>
<p><strong>即時淺色與深色佈景主題</strong><br>內建 Light、Dark、Nord、Dracula 與 Rose Pine 主題，支援即時預覽與 VS Code 圖示包。</p>
</td>
</tr>
</table>

<details>
<summary>Windows 11 實機截圖（2560×1440）</summary>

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

## 安裝

### Windows 10 / 11

- **Microsoft Store（推薦）：** [於 Microsoft Store 取得 Atlas](https://apps.microsoft.com/detail/9MX95D1GDMR3) — 免費自動更新，支援選用 <kbd>Win+E</kbd> 整合，解除安裝時自動完整還原檔案總管。

### Linux (`x86_64`)

提供已簽署的 APT、DNF、Pacman、Zypper 原生套件庫，以及 AUR、AppImage 與 Nix：

```bash
# 通用安裝腳本（APT · DNF · Pacman · Zypper）
curl -fsSL https://neondeex.github.io/atlas-filemanager/install-linux.sh | sudo bash
```

```bash
# Arch Linux（AUR）
paru -S atlas-filemanager-bin
```

- **AppImage 與封存檔：** [GitHub Releases](https://github.com/neondeex/atlas-filemanager/releases/latest)
- **已簽署套件庫與 GPG：** [neondeex.github.io/atlas-filemanager](https://neondeex.github.io/atlas-filemanager/)
- **Nix：** 儲存庫根目錄隨附 `flake.nix`。

> **支援平台：** 現已支援 Windows 10/11 與 Linux；macOS 規劃中。
>
> **免費開源：** Atlas 永久免費且無須帳號。選購的一次性 **Founding License** 可提高上限（窗格、設定檔、雲端連線、每日轉換與批次重新命名）並支持獨立開發 — 詳見 [atlasnative.com/#pricing](https://atlasnative.com/#pricing)。

<br>

## 鍵盤快速鍵

所有快速鍵皆可在設定（<kbd>Ctrl+,</kbd>）中搜尋並重新對應。

| 快速鍵 | 動作 |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | 命令面板 |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | 前往資料夾（模糊跳轉） |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | 聚焦並選取網址列 |
| <kbd>Ctrl</kbd>+<kbd>T</kbd> / <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd> | 新增 / 關閉 / 重新開啟分頁 |
| <kbd>Ctrl</kbd>+<kbd>Tab</kbd>, <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>9</kbd> | 切換分頁 |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | 水平 / 垂直分割 |
| <kbd>F6</kbd>, <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> | 在窗格間移動焦點 |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd> / <kbd>Alt</kbd>+<kbd>↑</kbd> | 上一頁 / 下一頁 / 上層資料夾 |
| <kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | 篩選目前資料夾 / 搜尋子資料夾 |
| <kbd>Space</kbd>, <kbd>Ctrl</kbd>+<kbd>I</kbd> | 快速預覽 / 檢閱器 |
| <kbd>F2</kbd> | 重新命名 / 批次重新命名 |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> | 復原 / 重做檔案操作 |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | 本機格式轉換器 |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | 設定 |

<br>

## 從原始碼建置

**需求：** [Rust](https://rustup.rs/)（工具鏈固定於 [`rust-toolchain.toml`](../../rust-toolchain.toml)，由 `cargo` 自動選取）。

- **Windows 10/11：** Visual Studio Build Tools（MSVC + Windows SDK）。
- **Linux：** `clang`、`pkg-config`、Vulkan、X11/Wayland、OpenSSL、ALSA、Fontconfig、bzip2、lzma 與 `ffmpeg` 開發套件（見 [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)）。

```bash
git clone https://github.com/neondeex/atlas-filemanager.git
cd atlas-filemanager

cargo run --release          # 建置並啟動 Atlas
cargo check --workspace      # 檢查整個 workspace 型別
cargo test --workspace       # 執行所有測試
```

首次建置需編譯 GPUI，約需數分鐘。常用別名位於 [`.cargo/config.toml`](../../.cargo/config.toml)；如需測試 Free 版上限，請參閱 [Build editions](../../docs/build-editions.md)。

<br>

## 專案結構

| 路徑 | 職責 |
|---|---|
| `crates/atlas-model` | 共用資料型別、設定與應用程式狀態 |
| `crates/atlas-core` | 檔案系統、搜尋、預覽、本機轉換、壓縮檔、雲端與網路 |
| `crates/atlas-ui` | GPUI 桌面介面：檢視、浮層、拖放、佈景主題與語系 |
| `crates/atlas-win-space` | Windows 磁碟空間分析與清理引擎 |
| `crates/atlas-search-service` | 背景索引搜尋服務 |
| `extensions/` | 官方宣告式與 sidecar 擴充套件（圖示、縮圖、Pandoc、Opus、雲端） |
| `vendor/` | 經修補的 GPUI 與 `gpui-component` 分支（Apache-2.0） |
| `docs/` | 架構指南、建置版本說明與擴充套件 SDK 文件 |

請參閱 [ARCHITECTURE.md](../../ARCHITECTURE.md) 了解 crate 相依規則，並參閱 [docs/extensions.md](../../docs/extensions.md) 開發擴充套件。

<br>

## 參與貢獻

歡迎回報問題、提供翻譯與提交 Pull Request。

- 開啟 PR 前請先閱讀 [CONTRIBUTING.md](../../CONTRIBUTING.md) 與 [行為準則](../../CODE_OF_CONDUCT.md)。
- 透過 [issue](https://github.com/neondeex/atlas-filemanager/issues) 回報錯誤或討論提案。
- 加入 [Discord](https://discord.gg/aeAvQ27bgG) 參與討論與路線圖回饋。
- 安全性通報請參閱 [SECURITY.md](../../SECURITY.md)。

## License

Atlas 採用 **[GNU AGPL v3.0 或更新版本](../../LICENSE)** 授權。第三方元件保有各自授權；詳見 [NOTICE](../../NOTICE) 與 [`legal/THIRD-PARTY-NOTICES.txt`](../../legal/THIRD-PARTY-NOTICES.txt)。

Atlas 名稱與標誌不在 AGPL 授權範圍內。
