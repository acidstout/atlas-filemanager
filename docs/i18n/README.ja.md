<div align="center">
  <a href="https://atlasnative.com"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/hero-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/hero-light.webp"><img src="../images/readme/hero-dark.webp" alt="Atlas ファイルマネージャーウィンドウ" width="100%"></picture></a>
  <br>
  <h3>思考の速さで動くファイルマネージャー。</h3>
  <p>ネイティブ、GPU アクセラレーション、ローカルファースト — Windows と Linux のために Rust と GPUI で構築。</p>
  <p><sub><a href="../../README.md">English</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <b>日本語</b> · <a href="README.ko.md">한국어</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.ru.md">Русский</a></sub></p>
  <p>
    <a href="https://apps.microsoft.com/detail/9MX95D1GDMR3">Microsoft Store</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="#インストール">Linux</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com">公式サイト</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com/benchmarks">ベンチマーク</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://discord.gg/aeAvQ27bgG">Discord</a>
  </p>
</div>

<br>

## ティーザー

<div align="center">
  <a href="https://atlasnative.com/media/atlas-teaser.mp4"><img src="../images/readme/teaser.webp" alt="Atlas ティーザー映像" width="100%"></a>
  <p><sub>音声付きフル版（2:28）: <a href="https://atlasnative.com/media/atlas-teaser.mp4">1080p60 MP4</a> · <a href="https://atlasnative.com">atlasnative.com</a></sub></p>
</div>

<br>

## パフォーマンス

<p>OS ネイティブのプリミティブ上に構築 — <code>NtQueryDirectoryFile</code> によるカーネル列挙、O(1) 仮想化 GPU レンダリング、並列 <code>CopyFile2</code>、アトミックな NTFS メタデータ操作。</p>

<br>

<div align="center">
  <a href="https://atlasnative.com/benchmarks"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/stats-dark.svg"><source media="(prefers-color-scheme: light)" srcset="../images/readme/stats-light.svg"><img src="../images/readme/stats-dark.svg" alt="Windows 11 における Atlas の起動時間とエクスプローラー比較ベンチマーク" width="100%"></picture></a>
</div>

<br>

<details>
<summary>計測方法と詳細データ（Windows 11）</summary>

<br>

<p>数値は <strong>Windows 11</strong> での 3〜5 回計測の中央値（<code>AMD Ryzen 7 5800X</code>、<code>NVIDIA GeForce RTX 3070</code>、ローカル NVMe SSD、release-perf ビルド）。詳細は <a href="https://atlasnative.com/benchmarks">atlasnative.com/benchmarks</a> を参照してください。</p>

| 操作 | Atlas | Windows エクスプローラー | 高速化 |
|---|---:|---:|---:|
| ウォーム起動（初回描画 / ウィンドウ完了） | **53 ms** / **97 ms** | — | 約 100 ms |
| コールド起動（WARP 高速起動 → GPU 切替） | **155 ms** | — | プレビュー込 161 ms |
| カーネル列挙（100,000 件、`NtQueryDirectoryFile`） | **37 ms** | — | — |
| 100,000 ファイルのフォルダを開いてソート | **48 ms** | 5,000 ms+ | **100×+ 高速** |
| 同一ボリューム移動（128 MiB NTFS メタデータ） | **0.45 ms** (`<1 ms`) | 12.6 ms | **28× 高速** |
| 4 KiB 小ファイル 2,000 件コピー（並列 `CopyFile2`） | **356 ms** | 1,979 ms | **5.6× 高速** |
| 高速完全削除（2,000 件、並列） | **119 ms** | 617 ms | **5.2× 高速** |
| 128 MiB 単一ファイルコピー（`3,360 MiB/s`） | **38 ms** | 67 ms | **1.8× 高速** |

</details>

<br>

## 主な機能

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-views-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-views-light.webp"><img src="../images/readme/render-views-dark.webp" alt="ペインごとに選べる 5 つのビュー" width="100%"></picture>
<p><strong>ペインごとに選べる 5 つのビュー</strong><br>グリッド、リスト、詳細、ミラーカラム、ツリーを切り替え。タブや分割ペインごとに表示形式を記憶します。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-tabs-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-tabs-light.webp"><img src="../images/readme/render-tabs-dark.webp" alt="タブ、分割ペイン、セッション自動復元" width="100%"></picture>
<p><strong>タブ、分割ペイン、セッション自動復元</strong><br>任意のタブをドラッグして左右・上下に分割。開いているタブ・分割レイアウト・フォルダパスは再起動時に自動で保存・復元されます（閉じたタブの復元は <kbd>Ctrl+Shift+T</kbd>）。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-search-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-search-light.webp"><img src="../images/readme/render-search-dark.webp" alt="約 9 ms のあいまい検索" width="100%"></picture>
<p><strong>約 9 ms のあいまい検索</strong><br>バックグラウンドインデックスで数百万パスから瞬時に検索。ライブプレビューと <kbd>Ctrl+K</kbd> フォルダジャンプに対応。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-convert-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-convert-light.webp"><img src="../images/readme/render-convert-dark.webp" alt="オフライン形式変換" width="100%"></picture>
<p><strong>オフライン形式変換</strong><br>ラジアルホイールから画像・動画・音声・ドキュメントをローカル変換。ファイルが外部送信されることはありません。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-menus-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-menus-light.webp"><img src="../images/readme/render-menus-dark.webp" alt="コマンドパレットと検索できるメニュー" width="100%"></picture>
<p><strong>コマンドパレットと検索できるメニュー</strong><br><kbd>Ctrl+Shift+P</kbd> で全操作を即座に絞り込み。右クリックメニューも入力で直接検索でき、Windows シェル拡張に対応。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-archives-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-archives-light.webp"><img src="../images/readme/render-archives-dark.webp" alt="アーカイブをフォルダのように閲覧" width="100%"></picture>
<p><strong>アーカイブをフォルダのように閲覧</strong><br>ZIP、RAR、7Z、TAR、ISO を展開せずにそのまま閲覧・検索・プレビューできます。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-preview-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-preview-light.webp"><img src="../images/readme/render-preview-dark.webp" alt="クイックルックとドロップゾーン" width="100%"></picture>
<p><strong>クイックルックとドロップゾーン</strong><br><kbd>Space</kbd> キーで画像、PDF、Office、メディア、コードを即座にプレビュー。Drop Zone にファイルを一時置きして別フォルダへ移動できます。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-storage-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-storage-light.webp"><img src="../images/readme/render-storage-dark.webp" alt="ディスク容量分析と安全なクリーンアップ" width="100%"></picture>
<p><strong>ディスク容量分析と安全なクリーンアップ</strong><br>インタラクティブなツリーマップで容量の内訳を把握し、不要データを一度に安全に解放できます。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-network-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-network-light.webp"><img src="../images/readme/render-network-dark.webp" alt="クラウド、NAS、保護フォルダ" width="100%"></picture>
<p><strong>クラウド、NAS、保護フォルダ</strong><br>Google Drive、OneDrive、Dropbox、SMB、SFTP、FTP、WebDAV をサイドバーに統合し、機密フォルダをパスワード保護できます。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-themes-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-themes-light.webp"><img src="../images/readme/render-themes-dark.webp" alt="ライブ Light / Dark テーマ" width="100%"></picture>
<p><strong>ライブ Light / Dark テーマ</strong><br>内蔵の Light、Dark、Nord、Dracula、Rose Pine テーマをライブプレビュー付きで切替可能。VS Code アイコンパックにも対応。</p>
</td>
</tr>
</table>

<details>
<summary>Windows 11 実機スクリーンショット（2560×1440）</summary>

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

## インストール

### Windows 10 / 11

- **Microsoft Store（推奨）:** [Microsoft Store で Atlas を入手](https://apps.microsoft.com/detail/9MX95D1GDMR3) — 無料・自動更新。オプトインの <kbd>Win+E</kbd> 統合はアンインストール時にエクスプローラーへきれいに復元されます。

### Linux (`x86_64`)

署名済み APT / DNF / Pacman / Zypper リポジトリ、AUR、AppImage、Nix を提供しています。

```bash
# 汎用インストーラー（APT · DNF · Pacman · Zypper）
curl -fsSL https://neondeex.github.io/atlas-filemanager/install-linux.sh | sudo bash
```

```bash
# Arch Linux（AUR）
paru -S atlas-filemanager-bin
```

- **AppImage / tarball:** [GitHub Releases](https://github.com/neondeex/atlas-filemanager/releases/latest)
- **署名済みリポジトリと GPG:** [neondeex.github.io/atlas-filemanager](https://neondeex.github.io/atlas-filemanager/)
- **Nix:** リポジトリ直下に `flake.nix` を同梱しています。

> **対応プラットフォーム:** Windows 10/11 と Linux に対応済み、macOS は計画中です。
>
> **無料・オープンソース:** アカウント不要で無料利用できます。買い切りの **Founding License** で上限拡張と独立開発の支援が可能です — [atlasnative.com/#pricing](https://atlasnative.com/#pricing)。

<br>

## キーボードショートカット

すべてのショートカットは設定（<kbd>Ctrl+,</kbd>）で検索・再割り当てできます。

| ショートカット | 動作 |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | コマンドパレット |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | フォルダへ移動（あいまい検索） |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | アドレスバーにフォーカス |
| <kbd>Ctrl</kbd>+<kbd>T</kbd> / <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd> | 新規 / 閉じる / 閉じたタブを復元 |
| <kbd>Ctrl</kbd>+<kbd>Tab</kbd>, <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>9</kbd> | タブ切替 |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | 水平 / 垂直分割 |
| <kbd>F6</kbd>, <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> | ペイン間フォーカス移動 |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd> / <kbd>Alt</kbd>+<kbd>↑</kbd> | 戻る / 進む / 親フォルダ |
| <kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | フォルダ絞込 / サブフォルダ検索 |
| <kbd>Space</kbd>, <kbd>Ctrl</kbd>+<kbd>I</kbd> | クイックルック / インスペクター |
| <kbd>F2</kbd> | リネーム / 一括リネーム |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> | ファイル操作の元に戻す / やり直し |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | ローカル形式変換 |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | 設定 |

<br>

## ソースからビルド

**必要環境:** [Rust](https://rustup.rs/)（ツールチェーンは [`rust-toolchain.toml`](../../rust-toolchain.toml) に固定され、`cargo` が自動選択します）。

- **Windows 10/11:** Visual Studio Build Tools（MSVC + Windows SDK）。
- **Linux:** `clang`、`pkg-config`、Vulkan、X11/Wayland、OpenSSL、ALSA、Fontconfig、bzip2、lzma、`ffmpeg` 開発パッケージ（[`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) を参照）。

```bash
git clone https://github.com/neondeex/atlas-filemanager.git
cd atlas-filemanager

cargo run --release          # ビルドして Atlas を起動
cargo check --workspace      # ワークスペース全体を型チェック
cargo test --workspace       # 全テストを実行
```

初回ビルドは GPUI のコンパイルに数分かかります。便利なエイリアスは [`.cargo/config.toml`](../../.cargo/config.toml) にあります。Free 版制限の詳細は [Build editions](../../docs/build-editions.md) を参照してください。

<br>

## プロジェクト構成

| パス | 役割 |
|---|---|
| `crates/atlas-model` | 共通データ型、設定、アプリ状態 |
| `crates/atlas-core` | ファイルシステム、検索、プレビュー、変換、アーカイブ、クラウドとネットワーク |
| `crates/atlas-ui` | GPUI デスクトップ UI：ビュー、オーバーレイ、D&D、テーマ、多言語対応 |
| `crates/atlas-win-space` | Windows ディスク容量アナライザーとクリーンアップエンジン |
| `crates/atlas-search-service` | バックグラウンドインデックス検索サービス |
| `extensions/` | 公式宣言型・サイドカー拡張（アイコン、サムネイル、Pandoc、Opus、クラウド） |
| `vendor/` | パッチ適用済み GPUI および `gpui-component`（Apache-2.0） |
| `docs/` | アーキテクチャガイド、ビルドエディション、拡張 SDK ドキュメント |

クレート依存ルールは [ARCHITECTURE.md](../../ARCHITECTURE.md)、拡張作成は [docs/extensions.md](../../docs/extensions.md) を参照してください。

<br>

## コントリビュート

バグ報告、翻訳、プルリクエストを歓迎します。

- PR を開く前に [CONTRIBUTING.md](../../CONTRIBUTING.md) と [行動規範](../../CODE_OF_CONDUCT.md) をご確認ください。
- バグ報告や提案は [issue](https://github.com/neondeex/atlas-filemanager/issues) へどうぞ。
- 開発者との議論やロードマップへの投票は [Discord](https://discord.gg/aeAvQ27bgG) へ。
- セキュリティ報告は [SECURITY.md](../../SECURITY.md) をご覧ください。

## License

Atlas は **[GNU AGPL v3.0 以降](../../LICENSE)** でライセンスされています。サードパーティ製コンポーネントは各ライセンスに従います（[NOTICE](../../NOTICE)、[`legal/THIRD-PARTY-NOTICES.txt`](../../legal/THIRD-PARTY-NOTICES.txt)）。

Atlas の名称およびロゴは AGPL ライセンスの対象外です。
