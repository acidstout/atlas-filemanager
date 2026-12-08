# Changelog

All notable changes to Hyas are listed here, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## 0.1.0

### 2026-12-08

#### Added
- **Toolbar icon size:** Options → Appearance → *Toolbar icons*: Small, Medium or Large (16, 20 or 24 px). The toolbar and its buttons grow with the icons.

#### Fixed
- Round toolbar icons (Refresh, Folder sizes, Properties, Options) are drawn as smooth circles instead of polygons. Glyphs are now sampled 8×8 per pixel with a gentler edge boost, at the same stroke weight.
- Dark mode on Windows 11: the column separator lines of the Details view run through the rows instead of stopping at the last one. Windows 10 is unchanged.

### 2026-12-07

#### Added
- **Hyas** gets its own name and icon: the app was renamed from Atlas to Hyas (a son of Atlas in Greek myth), with a new icon showing the Hyades on a night-blue folder.
  - Settings now live in `%APPDATA%\hyas`. An existing `%APPDATA%\atlas\settings.json` is copied over once on first start.
  - Environment variables are now `HYAS_CONFIG_DIR`, `HYAS_LOG` and `HYAS_THEME`; the log file is `hyas.log`.
- Custom folder icons from `desktop.ini`, in the file list and the folder tree. They update within about a second when a `desktop.ini` changes.
- Folder tree: drop files onto its folders, rename folders in place (**F2** or a slow double-click), and follow folders that change on disk.
- README for Hyas: what it is, why it is faster than Atlas, features and measured benchmark numbers.

#### Changed
- Folder sizes are recounted and the tree refreshed after file operations, undo, renames in the list, **Refresh** and navigation, so sizes also pick up changes made outside Hyas.
- Folder-size scans use a faster directory walk and store folder totals as a tree, which needs less memory.
- Toolbar icons are thicker, properly alpha-blended and have sharper edges.

### 2026-11-08

#### Added
- First import of the native Win32 user interface over the Atlas file-system core, as one crate: tabs, up to four panes, eight Explorer views, breadcrumb address bar, search, preview pane, sidebar (Quick access, This PC, Network, WSL, folder tree, Recycle Bin), file operations through `IFileOperation` with undo, folder sizes, light and dark themes, English and German.

#### Removed
- Code the build no longer needs, including the `sysinfo` dependency.
