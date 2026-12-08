# Hyas

**A native Win32 file manager for Windows 10 and 11.** It's small, starts instantly, uses no GPU, and sits at 0 % CPU when you aren't using it.

In Greek myth, Hyas is a son of Atlas. The file manager is one too. It's a fork of [Atlas by neondeex](https://github.com/neondeex/atlas-filemanager) and keeps Atlas's fast Rust file-system core. The GPU user interface on top of it is replaced with the plain Windows controls that Explorer, Total Commander and Everything use. The icon shows the Hyades, the V-shaped star cluster named after Hyas's sisters.

---

## Why Hyas is faster than Atlas

Atlas's core was already fast: it lists folders with large kernel queries, not per-file calls. Its slowness came from its user interface. Atlas draws everything with GPUI, a GPU renderer that repaints the **whole window on every change**: a hover, a spinner frame, a scroll step. On a gaming GPU you don't notice. On an integrated GPU, in a VM or over Remote Desktop, Atlas crawls.

Hyas keeps the core and replaces that layer with Windows itself:

- **Only what changed gets repainted.** The file list is a virtual (owner-data) ListView. Windows asks Hyas only for the rows on screen and redraws only the rectangles that changed, so scrolling a 100,000-file folder costs no more drawing than scrolling a 10-file one.
- **No GPU, no compositor.** Hyas uses GDI and common controls, and the text is ClearType. It runs the same on a gaming PC, a laptop iGPU, a VM or a remote session.
- **Idle means idle.** There are no animations, no polling loops and no background services. When nothing changes, Hyas uses no CPU once settled (measured: 0 ms), and file system changes arrive as notifications from Windows.
- **The system does the heavy lifting.** Icons come from the shell's own image list. Thumbnails and previews come from the shell's thumbnail providers and preview handlers, the same ones Explorer uses. Copy, move and delete go through `IFileOperation` with Windows' own progress and conflict dialogs.
- **Work stays off the UI thread.** Listing, thumbnails, folder-size scans, sidebar discovery (network, WSL) and file operations all run on worker threads, so the window never freezes. Even a stopped WSL distro or a slow NAS can't block it.
- **Much less to load.** The exe is 1.4 MB with 123 crates, against Atlas's 47.7 MB with 1,046 crates. Less code means a faster start, a quarter of the memory and a much smaller attack surface.

### By the numbers

**What you get:**

| | Atlas (upstream, GPUI) | Hyas |
|---|---:|---:|
| Release exe | 47.7 MB | **1.4 MB** |
| Rust source | 153,722 lines + 303,065 vendored GPUI | **13,256 lines** |
| Packages in `Cargo.lock` | 1,046 | **123** |

**Opening a folder with 100,000 files** (medians of 3 runs):

| | Atlas on the GPU | Atlas without a GPU | Hyas |
|---|---:|---:|---:|
| Window on screen | 304 ms | 162 ms | **126 ms** |
| All 100,000 files listed and painted | 1,177 ms | 1,060 ms | **639 ms** |
| CPU time spent getting there | 2,312 ms | 2,172 ms | **484 ms** |
| CPU time to scroll 60 wheel notches | 938 ms | 31,656 ms | **62 ms** |
| CPU time for 40 window resizes | 125 ms | 37,422 ms | **766 ms** |
| Memory, working set / private | 142 / 147 MB | 150 / 121 MB | **37 / 22 MB** |
| CPU while idle, once settled | — | — | **0 ms** |

Hyas lists and paints the folder almost twice as fast, using a fifth of the CPU and a quarter of the memory. Scrolling costs 15× less CPU than Atlas on a GPU. Without a GPU, which means software rendering as in VMs, Remote Desktop and many office PCs, scrolling costs 500× less and resizing 49× less. The one place Atlas wins is resizing on a fast GPU, because the graphics card does that drawing instead of the CPU.

**Folder sizes:** Hyas scans the sizes of every folder on the 910 GB NVMe system drive (534,480 folders) in about 7 s, with an 86 MB memory peak.

**How this was measured:** on 2026-12-07 with `compare.ps1` from the benchmark scripts (kept next to the repo, not in it), on a Ryzen 7 5800X with an RTX 4070 Ti SUPER and 128 GB RAM, Windows 10 22H2. The folder is on a SATA SSD and was already cached by Windows. Hyas and Atlas ran back to back in alternating order, each with a fresh config. "Without a GPU" is the same Atlas build forced onto Windows' software renderer (WARP). The Atlas build is the upstream GPUI version of 2026-11-05. Your numbers will vary with hardware, antivirus and storage.

On idle CPU: once Hyas has settled it uses no CPU at all. About 40 seconds after start, Windows retires its idle worker threads, which costs about 80 ms once. Everything else is the benchmark's direct measurement of process CPU time.

### Stronger, not just faster

- **Undo for real.** Renames, moves, copies, new folders and deletes all go into Hyas's own history. **Ctrl+Z** puts them back, including restoring deleted files from the Recycle Bin. That also covers drops onto a pane and the Delete, Paste and New commands of the Explorer context menu.
- **Crash-safe previews.** Preview handlers run out of process wherever the handler supports it, so a broken PDF or Office previewer can't take the window down.
- **Hardened loading.** DLLs load only from System32 and the folders Windows itself uses, never from the folder the exe sits in, which closes DLL planting.
- **Fewer moving parts.** There's no sidecar process, service, driver, extension host, licence check or network call. Hyas makes no network requests of its own.

---

## Features

**Browsing**
- Tabs (**Ctrl+T**, **Ctrl+W**, middle-click a folder for a new tab), and up to **four panes** side by side (**Ctrl+Shift+S**; **F6** to switch between them).
- Explorer's **eight views**: extra large, large, medium and small icons, list, details, tiles and content (**Ctrl+Shift+1…8**). Shell thumbnails load for the visible items only.
- A breadcrumb address bar that becomes a text box when you want to type a path (**Alt+D**, **Ctrl+L** or **F4**).
- Filter the current folder as you type. **Enter** searches all subfolders.
- A **preview pane** (**Alt+P**) using Windows' own preview handlers: PDF, Office, text, fonts, images, video and more.
- Folders first, last or mixed with files; hidden files on or off; natural sorting, so `file2` comes before `file10`.
- The window, tabs and panes come back on the next start. Or always start in a folder you choose.

**Sidebar**
- **Quick access** that you can pin, unpin and reorder.
- **This PC** with every drive, and optionally the empty ones (no disc or card).
- **Network**: mapped drives and the shares of each computer.
- **Linux**: your WSL distributions.
- A **folder tree** that loads on demand. It updates when folders change on disk, you can rename folders in it (**F2** or a slow double-click), and you can drop files onto its folders.
- A **Recycle Bin** strip. Drop files on it to delete, or open it to restore, delete for good or empty it. The bin view adds the *Date deleted* and *Original location* columns.
- Custom folder icons from `desktop.ini`, in the list and the tree. They update as soon as a `desktop.ini` in the open folder changes.

**File operations**
- Cut, copy, paste, **Move to…**, **Copy to…**, delete to the Recycle Bin (**Shift+Del** for permanent), new folder (**Ctrl+Shift+N**) and rename in place (**F2**).
- Drag and drop between panes, onto tree folders, onto the bin and to and from other applications.
- The full Explorer context menu, including shell extensions, and **Properties** (**Alt+Enter**).
- The undo history described above (**Ctrl+Z**, or the Restore button).

**Folder sizes**
- Sizes for every folder in the list, from a scan of the whole drive. When Hyas runs as administrator it reads the NTFS master file table directly. Otherwise it walks the drive in parallel with large directory reads.
- Scans start automatically on SSD and NVMe drives (optional), or on request from the toolbar.
- Sizes stay correct after copies, moves, deletes, renames, undo and **Refresh**. Opening a folder quietly recounts it, which also picks up changes made outside Hyas.

**Look and language**
- Light and dark themes, or follow Windows, including dark title bars, lists, scroll bars and the options dialog.
- English and German, matching the Windows display language by default. Shell texts come from Windows itself.
- Per-monitor DPI awareness, so everything stays sharp on mixed-DPI setups, and toolbar icons drawn from Segoe MDL2 with 8x oversampling and proper alpha blending, in three sizes (Options).

### Keyboard shortcuts

| Keys | Action |
|---|---|
| **Alt+←** / **Alt+→** / **Alt+↑**, **Backspace** | Back / forward / parent folder |
| **Alt+D**, **Ctrl+L**, **F4** | Type a path |
| **Ctrl+F**, **F3** | Search; **Enter** searches subfolders, **Esc** clears |
| **F5** | Refresh, including the folder tree and sizes |
| **Ctrl+T** / **Ctrl+W** | New tab / close tab |
| **Ctrl+Tab**, **Ctrl+1…9** | Next tab / go to tab (9 = last) |
| **Ctrl+Shift+S** / **Ctrl+Shift+W** | Open another pane / close this pane |
| **F6**, **Shift+F6** | Next / previous pane |
| **Ctrl+Shift+1…8** | Switch view |
| **Alt+P** | Preview pane |
| **Ctrl+A** | Select all |
| **Ctrl+X** / **Ctrl+C** / **Ctrl+V** | Cut / copy / paste |
| **Del** / **Shift+Del** | Delete to the Recycle Bin / permanently |
| **F2** | Rename (list and tree) |
| **Ctrl+Shift+N** | New folder |
| **Ctrl+Z** | Undo the last operation |
| **Alt+Enter** | Properties |
| **Ctrl+,** | Options |
| **F1** | About |

---

## What was left out, on purpose

A file manager should manage files. These Atlas features were removed instead of ported:

| Atlas feature | Why it's gone |
|---|---|
| GPU renderer, glass themes, animations | They are the cause of the slowness, see above |
| Linux and macOS builds | Hyas is built on Win32 from the ground up |
| Archive browsing and extraction | WinRAR and 7-Zip do this better |
| Tags and their SQLite database | Rarely used, and the database cost memory and startup time |
| Media and document converter | Not a file manager's job |
| Cloud, SFTP, FTP and WebDAV mounts | Windows and the providers' own clients already mount these |
| Private vault (WinFsp driver) | BitLocker and VeraCrypt do this properly |
| Disk-space treemap and cleanup | A separate tool's job; folder sizes stay |
| Extensions, licensing, onboarding | Not needed in a free, focused tool |

---

## Build

Requirements: Windows 10 or 11 (x64), [Rust](https://rustup.rs/) (the toolchain in [`rust-toolchain.toml`](rust-toolchain.toml) is selected automatically), and the Visual Studio Build Tools with the Windows SDK.

```powershell
cargo build --release          # target\release\hyas.exe
cargo test --release           # unit and integration tests
cargo clippy --all-targets --release -- -D warnings
```

Linking uses `rust-lld` ([`.cargo/config.toml`](.cargo/config.toml)). The icon is drawn by [`res/make_icon.py`](res/make_icon.py) (needs Pillow); run it after changing the design to rewrite `res/hyas.ico`.

### Settings and diagnostics

- Settings and the saved session live in `%APPDATA%\hyas\settings.json`. Settings from an earlier Atlas build (`%APPDATA%\atlas`) are copied over once.
- `HYAS_CONFIG_DIR=<folder>` uses another settings folder. Tests and benchmarks use this so your real settings stay untouched.
- `HYAS_LOG=1` prints timings and events to stderr. **Options → Diagnostics** writes them to `hyas.log` in the settings folder.
- `HYAS_THEME=dark|light` overrides the theme.

### Source layout

| Path | What it holds |
|---|---|
| `src/main.rs` | Window, message loop, panes, commands, folder-size and recount plumbing |
| `src/pane.rs`, `grid.rs`, `tabs.rs`, `crumbs.rs`, `toolbar.rs` | The file list and its views, tab strip, breadcrumb bar and toolbar |
| `src/sidebar.rs`, `bin.rs` | Quick access, drives, network, WSL, folder tree; Recycle Bin strip |
| `src/preview.rs`, `thumbs.rs`, `shell.rs` | Preview handlers, shell thumbnails, icons, type names and formats |
| `src/shellops.rs`, `undo.rs`, `dropin.rs` | File operations, the undo history, drag and drop |
| `src/sizes.rs` | Drive scans (MFT or parallel walk) and the folder-size tree |
| `src/options.rs`, `settings.rs`, `session.rs`, `tr.rs`, `text.rs`, `theme.rs` | Options dialog, settings, session, translations, dark mode |
| `src/backend`, `src/model`, `src/winspace` | The file-system core inherited from Atlas: listing, search, directory watching, Recycle Bin |

---

## License and credits

Hyas is licensed under the **[GNU AGPL v3.0 or later](LICENSE)**, like Atlas. Third-party crates keep their own licenses; see [NOTICE](NOTICE).

Hyas is a fork of **[Atlas by neondeex](https://github.com/neondeex/atlas-filemanager)**, and its file-system core is Atlas's work. The Atlas name and logo are not covered by the AGPL, and Hyas uses neither.
