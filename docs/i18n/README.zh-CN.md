<div align="center">
  <a href="https://atlasnative.com"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/hero-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/hero-light.webp"><img src="../images/readme/hero-dark.webp" alt="Atlas 文件管理器窗口" width="100%"></picture></a>
  <br>
  <h3>文件管理器，快如思维。</h3>
  <p>原生、GPU 加速、本地优先 — 使用 Rust 与 GPUI 为 Windows 和 Linux 构建。</p>
  <p><sub><a href="../../README.md">English</a> · <a href="README.es.md">Español</a> · <b>简体中文</b> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.ru.md">Русский</a></sub></p>
  <p>
    <a href="https://apps.microsoft.com/detail/9MX95D1GDMR3">Microsoft Store</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="#安装">Linux</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com">官网</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com/benchmarks">性能基准</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://discord.gg/aeAvQ27bgG">Discord</a>
  </p>
</div>

<br>

## 预告视频

<div align="center">
  <a href="https://atlasnative.com/media/atlas-teaser.mp4"><img src="../images/readme/teaser.webp" alt="Atlas 预告视频" width="100%"></a>
  <p><sub>观看 2:28 完整有声预告：<a href="https://atlasnative.com/media/atlas-teaser.mp4">1080p60 MP4</a> · <a href="https://atlasnative.com">atlasnative.com</a></sub></p>
</div>

<br>

## 性能表现

<p>基于原生操作系统原语构建 — <code>NtQueryDirectoryFile</code> 内核枚举、O(1) 虚拟化 GPU 渲染、感知寻道开销的并行 <code>CopyFile2</code> 与原子级 NTFS 元数据操作。</p>

<br>

<div align="center">
  <a href="https://atlasnative.com/benchmarks"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/stats-dark.svg"><source media="(prefers-color-scheme: light)" srcset="../images/readme/stats-light.svg"><img src="../images/readme/stats-dark.svg" alt="Atlas 在 Windows 11 上的启动速度与对比 Windows 资源管理器基准测试" width="100%"></picture></a>
</div>

<br>

<details>
<summary>测试方法与详细数据（Windows 11）</summary>

<br>

<p>所有数据为 <strong>Windows 11</strong> 环境下 3–5 次运行的中位数（<code>AMD Ryzen 7 5800X</code>、<code>NVIDIA GeForce RTX 3070</code>、本地 NVMe SSD、release-perf 构建）。完整报告见 <a href="https://atlasnative.com/benchmarks">atlasnative.com/benchmarks</a>。</p>

| 操作 | Atlas | Windows 资源管理器 | 提升 |
|---|---:|---:|---:|
| 热启动窗口（首帧渲染 / 完整窗口） | **53 ms** / **97 ms** | — | 端到端约 100 ms |
| 冷启动进程（WARP 快速启动 → GPU 热切换） | **155 ms** | — | 含预览 161 ms |
| 内核目录枚举（100,000 文件，`NtQueryDirectoryFile`） | **37 ms** | — | — |
| 打开并排序 100,000 文件目录 | **48 ms** | 5,000 ms+ | **快 100×+** |
| 同卷移动（128 MiB NTFS 元数据重命名） | **0.45 ms** (`<1 ms`) | 12.6 ms | **快 28×** |
| 复制 2,000 个 4 KiB 小文件（并行 `CopyFile2`） | **356 ms** | 1,979 ms | **快 5.6×** |
| 快速永久删除（2,000 个文件，并行） | **119 ms** | 617 ms | **快 5.2×** |
| 复制 128 MiB 单文件（`3,360 MiB/s`） | **38 ms** | 67 ms | **快 1.8×** |

</details>

<br>

## 核心功能

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-views-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-views-light.webp"><img src="../images/readme/render-views-dark.webp" alt="五种视图，按窗格记忆" width="100%"></picture>
<p><strong>五种视图，按窗格记忆</strong><br>在网格、列表、详细信息、Miller 分栏和树状视图间切换，每个标签页和分屏独立记忆布局。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-tabs-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-tabs-light.webp"><img src="../images/readme/render-tabs-dark.webp" alt="标签页、分屏与会话自动恢复" width="100%"></picture>
<p><strong>标签页、分屏与会话自动恢复</strong><br>拖拽任意标签页即可水平或垂直分屏。所有已打开的标签页、分屏布局与路径会在重启后自动保存并恢复（支持 <kbd>Ctrl+Shift+T</kbd> 重新打开已关闭标签页）。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-search-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-search-light.webp"><img src="../images/readme/render-search-dark.webp" alt="毫秒级模糊搜索" width="100%"></picture>
<p><strong>毫秒级模糊搜索</strong><br>后台索引服务在约 9 ms 内跨数百万路径检索文件，配合实时内联预览与 <kbd>Ctrl+K</kbd> 文件夹跳转。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-convert-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-convert-light.webp"><img src="../images/readme/render-convert-dark.webp" alt="离线本地格式转换" width="100%"></picture>
<p><strong>离线本地格式转换</strong><br>通过径向轮盘在本地转换图片、视频、音频和文档，无需上传任何字节。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-menus-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-menus-light.webp"><img src="../images/readme/render-menus-dark.webp" alt="命令面板与可搜索右键菜单" width="100%"></picture>
<p><strong>命令面板与可搜索右键菜单</strong><br>使用 <kbd>Ctrl+Shift+P</kbd> 过滤任意操作与快捷键，或右键直接输入筛选菜单与 Windows 外壳扩展。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-archives-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-archives-light.webp"><img src="../images/readme/render-archives-dark.webp" alt="像文件夹一样浏览压缩包" width="100%"></picture>
<p><strong>像文件夹一样浏览压缩包</strong><br>无需先解压，直接浏览、搜索和预览 ZIP、RAR、7Z、TAR 与 ISO 内的文件。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-preview-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-preview-light.webp"><img src="../images/readme/render-preview-dark.webp" alt="空格快速预览与暂存区" width="100%"></picture>
<p><strong>空格快速预览与暂存区</strong><br>按 <kbd>Space</kbd> 即时预览图片、PDF、Office 文档、音视频与代码；可将文件暂存到 Drop Zone 后自由切换目录。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-storage-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-storage-light.webp"><img src="../images/readme/render-storage-dark.webp" alt="磁盘空间分析与安全清理" width="100%"></picture>
<p><strong>磁盘空间分析与安全清理</strong><br>通过交互式空间气泡图看清每块磁盘的占用分布，一键安全释放数 GB 空间。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-network-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-network-light.webp"><img src="../images/readme/render-network-dark.webp" alt="云盘、NAS 与加密文件夹" width="100%"></picture>
<p><strong>云盘、NAS 与加密文件夹</strong><br>在同一侧边栏挂载 Google Drive、OneDrive、Dropbox、SMB、SFTP、FTP 与 WebDAV，并用密码保护私密文件夹。</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-themes-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-themes-light.webp"><img src="../images/readme/render-themes-dark.webp" alt="实时浅色与深色主题" width="100%"></picture>
<p><strong>实时浅色与深色主题</strong><br>内置 Light、Dark、Nord、Dracula 与 Rose Pine 主题，支持即时预览与 VS Code 图标包。</p>
</td>
</tr>
</table>

<details>
<summary>Windows 11 实机截图（2560×1440）</summary>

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

## 安装

### Windows 10 / 11

- **Microsoft Store（推荐）：** [在 Microsoft Store 获取 Atlas](https://apps.microsoft.com/detail/9MX95D1GDMR3) — 免费自动更新，支持可选 <kbd>Win+E</kbd> 接管，卸载时自动干净恢复系统资源管理器。

### Linux (`x86_64`)

提供已签名的 APT、DNF、Pacman、Zypper 原生软件源，以及 AUR、AppImage 和 Nix：

```bash
# 通用安装脚本（APT · DNF · Pacman · Zypper）
curl -fsSL https://neondeex.github.io/atlas-filemanager/install-linux.sh | sudo bash
```

```bash
# Arch Linux（AUR）
paru -S atlas-filemanager-bin
```

- **AppImage 与压缩包：** [GitHub Releases](https://github.com/neondeex/atlas-filemanager/releases/latest)
- **签名仓库与 GPG：** [neondeex.github.io/atlas-filemanager](https://neondeex.github.io/atlas-filemanager/)
- **Nix：** 仓库根目录包含 `flake.nix`。

> **支持平台：** 现已支持 Windows 10/11 与 Linux；macOS 已列入计划。
>
> **免费开源：** Atlas 永久免费且无需账号。可选的一次性 **Founding License** 可提高上限（分屏数、配置文件、云连接、每日转换与批量重命名）并资助独立开发 — 详见 [atlasnative.com/#pricing](https://atlasnative.com/#pricing)。

<br>

## 快捷键

所有快捷键均可在设置（<kbd>Ctrl+,</kbd>）中搜索和自定义。

| 快捷键 | 操作 |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | 命令面板 |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | 跳转到文件夹（模糊搜索） |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | 聚焦并选中地址栏 |
| <kbd>Ctrl</kbd>+<kbd>T</kbd> / <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd> | 新建 / 关闭 / 重新打开标签页 |
| <kbd>Ctrl</kbd>+<kbd>Tab</kbd>, <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>9</kbd> | 切换标签页 |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | 水平 / 垂直分屏 |
| <kbd>F6</kbd>, <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> | 在窗格间切换焦点 |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd> / <kbd>Alt</kbd>+<kbd>↑</kbd> | 后退 / 前进 / 上级目录 |
| <kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | 筛选当前目录 / 搜索子目录 |
| <kbd>Space</kbd>, <kbd>Ctrl</kbd>+<kbd>I</kbd> | 快速预览 / 检查器 |
| <kbd>F2</kbd> | 重命名 / 批量重命名 |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> | 撤销 / 重做文件操作 |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | 本地格式转换器 |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | 设置 |

<br>

## 从源码构建

**前置要求：** [Rust](https://rustup.rs/)（工具链版本固定于 [`rust-toolchain.toml`](../../rust-toolchain.toml)，`cargo` 会自动选用）。

- **Windows 10/11：** Visual Studio Build Tools（MSVC + Windows SDK）。
- **Linux：** `clang`、`pkg-config`、Vulkan、X11/Wayland、OpenSSL、ALSA、Fontconfig、bzip2、lzma 及 `ffmpeg` 开发包（详见 [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)）。

```bash
git clone https://github.com/neondeex/atlas-filemanager.git
cd atlas-filemanager

cargo run --release          # 构建并启动 Atlas
cargo check --workspace      # 检查整个 workspace 的类型
cargo test --workspace       # 运行所有测试
```

首次构建需编译 GPUI，耗时数分钟。常用别名见 [`.cargo/config.toml`](../../.cargo/config.toml)；如需启用 Free 版限额，见 [Build editions](../../docs/build-editions.md)。

<br>

## 项目结构

| 路径 | 职责 |
|---|---|
| `crates/atlas-model` | 共享数据类型、设置与应用状态 |
| `crates/atlas-core` | 文件系统、搜索、预览、本地转换、压缩包、云盘与网络 |
| `crates/atlas-ui` | GPUI 桌面界面：视图、浮层、拖拽、主题与多语言 |
| `crates/atlas-win-space` | Windows 磁盘空间分析与清理引擎 |
| `crates/atlas-search-service` | 后台索引搜索服务 |
| `extensions/` | 官方声明式与 sidecar 扩展（图标、缩略图、Pandoc、Opus、云存储） |
| `vendor/` | 打过补丁的 GPUI 与 `gpui-component` 分支（Apache-2.0） |
| `docs/` | 架构指南、构建版本说明与扩展 SDK 文档 |

阅读 [ARCHITECTURE.md](../../ARCHITECTURE.md) 了解 crate 依赖规则，阅读 [docs/extensions.md](../../docs/extensions.md) 开发扩展。

<br>

## 参与贡献

欢迎提交错误报告、翻译改进和 Pull Request。

- 提交 PR 前请先阅读 [CONTRIBUTING.md](../../CONTRIBUTING.md) 与 [行为准则](../../CODE_OF_CONDUCT.md)。
- 通过 [issue](https://github.com/neondeex/atlas-filemanager/issues) 反馈问题或讨论改动。
- 加入 [Discord](https://discord.gg/aeAvQ27bgG) 参与交流与路线图反馈。
- 安全漏洞披露请参阅 [SECURITY.md](../../SECURITY.md)。

## License

Atlas 采用 **[GNU AGPL v3.0 或更高版本](../../LICENSE)** 许可。第三方组件保留其各自许可；详见 [NOTICE](../../NOTICE) 与 [`legal/THIRD-PARTY-NOTICES.txt`](../../legal/THIRD-PARTY-NOTICES.txt)。

Atlas 名称与徽标不受 AGPL 许可覆盖。
