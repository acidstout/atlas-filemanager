//! A file pane: tab strip, address bar and an owner-data Details list. Each
//! tab keeps its own folder, listing, history, sort and selection, so switching
//! tabs is instant; the active tab is re-listed in the background afterwards.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::time::Instant;

use crate::model::file_entry::{FileEntry, FileKind, SortColumn, SortDir};
use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    ClientToScreen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, InvalidateRect,
    ScreenToClient, SetBkMode, SetTextColor, UpdateWindow, DT_END_ELLIPSIS, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, TRANSPARENT,
};
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_SHIFT};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::{scale, send, shell, shellops, theme, wh, Ctx, Listed, WM_LISTED};

/// Width (96 dpi) and right alignment of Name, Date modified, Type, Size and,
/// in the Recycle Bin only, Original location; the names come from Windows
/// (`text::column`, `text::bin_column`).
pub const COLUMNS: [(i32, bool); 5] = [(320, false), (150, false), (170, false), (90, true), (140, false)];

#[derive(Clone, Copy, PartialEq)]
pub enum Nav {
    Push,
    Back,
    Forward,
    Refresh,
}

/// Per-tab state. The active tab's entries are what the list shows.
pub struct Tab {
    pub path: PathBuf,
    pub entries: Vec<FileEntry>,
    pub back: Vec<PathBuf>,
    pub forward: Vec<PathBuf>,
    pub sort: (SortColumn, SortDir),
    /// Selection and scroll saved while the tab is in the background.
    saved: Option<(HashSet<String>, Option<String>, usize)>,
}

impl Tab {
    pub fn new(path: PathBuf) -> Self {
        Tab { path, entries: Vec::new(), back: Vec::new(), forward: Vec::new(), sort: (SortColumn::Name, SortDir::Asc), saved: None }
    }

    pub fn title(&self) -> String {
        if crate::bin::is_bin(&self.path) {
            return crate::bin::name();
        }
        self.path.file_name().map_or_else(|| self.path.display().to_string(), |n| n.to_string_lossy().into_owned())
    }
}

pub struct Pane {
    pub index: usize,
    pub strip: HWND,
    pub address: HWND,
    pub search: HWND,
    pub list: HWND,
    pub header: HWND,
    pub tabs: Vec<Tab>,
    pub active: usize,
    generation: u64,
    pub pending: Option<(PathBuf, Nav, Option<String>, Instant)>,
    shown_first: bool,
    pub watcher: Option<crate::backend::fs::watcher::WatcherHandle>,
    pub fs_tx: flume::Sender<()>,
    /// Selection to re-apply after a refresh: names and the focused one.
    restore: Option<(HashSet<String>, Option<String>)>,
    /// Start inline rename on this entry once it is listed (new folder).
    edit_after_list: Option<String>,
    /// Free/total bytes of the volume, for the status bar.
    pub space: Option<(u64, u64)>,
    /// Text in the search box; filters the folder listing as you type.
    filter: String,
    /// The unfiltered folder listing while a filter or search result is shown.
    full: Option<Vec<FileEntry>>,
    /// Subfolder search: generation and whether it is still running.
    pub searching: Option<(u64, bool)>,
    search_generation: u64,
    /// Set while the search box text is changed by code, not by typing.
    quiet: bool,
    pub grid: crate::grid::Grid,
    /// Breadcrumb bar over the address edit; the edit shows only while `editing`.
    pub crumbs: HWND,
    pub crumb_hover: Option<usize>,
    pub editing: bool,
    /// Toolbar under the address bar, its tooltips, and its mouse / enabled state.
    pub tools: HWND,
    pub tips: HWND,
    pub tool_hover: Option<usize>,
    pub tool_down: Option<usize>,
    pub tool_state: u16,
    /// Mouse is over the tab strip's "+".
    pub plus_hover: bool,
    /// Tab strip scroll offset (px) and the active tab it was last fitted to.
    pub tab_scroll: std::cell::Cell<(i32, usize)>,
    /// Width of the bin's "Original location" column while it is removed.
    pub bin_width: std::cell::Cell<i32>,
}

/// Custom id of "Pin to / Unpin from Quick access".
const PIN_ID: u32 = crate::shellops::CUSTOM_FIRST + 0x2000;
const UNDO_ID: u32 = crate::shellops::CUSTOM_FIRST + 0x2001;
const PASTE_ID: u32 = crate::shellops::CUSTOM_FIRST + 0x2002;
const PASTE_LINK_ID: u32 = crate::shellops::CUSTOM_FIRST + 0x2003;
const REFRESH_ID: u32 = crate::shellops::CUSTOM_FIRST + 0x2004;
/// + `View::code()` 0..=7
const VIEW_ID: u32 = crate::shellops::CUSTOM_FIRST + 0x2020;
const ASC_ID: u32 = crate::shellops::CUSTOM_FIRST + 0x2007;
const DESC_ID: u32 = crate::shellops::CUSTOM_FIRST + 0x2008;
/// + header column 0..=3
const SORT_ID: u32 = crate::shellops::CUSTOM_FIRST + 0x2010;

/// What the context menu leaves to the app (it affects every pane).
pub enum MenuAction {
    None,
    Undo,
    View(crate::grid::View),
}

/// Delete `paths`: to the Recycle Bin (undoable) or, with `permanent`, for good.
/// Runs on a worker; the undo entry is recorded when it is done (`App::file_op_done`).
pub fn delete_paths(ctx: &mut Ctx, paths: Vec<PathBuf>, permanent: bool) {
    let items: Vec<_> = paths.into_iter().map(|p| (p, None)).collect();
    if items.is_empty() {
        return;
    }
    let op = if permanent { shellops::Op::Delete } else { shellops::Op::Recycle };
    shellops::file_op_async(wh(ctx.hwnd), crate::WM_FILEOP, op, items, false, false);
}

/// Popup of radio items `(id, text)`; `checked` gets the dot. `None` is a separator.
/// It is attached to (and destroyed with) the context menu.
fn radio_menu(items: &[Option<(u32, String)>], checked: &[u32]) -> isize {
    // SAFETY: plain menu calls on a menu we just created.
    unsafe {
        let menu = CreatePopupMenu();
        for item in items {
            match item {
                Some((id, text)) => {
                    AppendMenuW(menu, MF_STRING, *id as usize, shell::wide(text).as_ptr());
                    if checked.contains(id) {
                        let mut info: MENUITEMINFOW = std::mem::zeroed();
                        info.cbSize = size_of::<MENUITEMINFOW>() as u32;
                        info.fMask = MIIM_FTYPE | MIIM_STATE;
                        info.fType = MFT_RADIOCHECK;
                        info.fState = MFS_CHECKED;
                        SetMenuItemInfoW(menu, *id, 0, &info);
                    }
                }
                None => {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                }
            }
        }
        menu as isize
    }
}

/// Explorer's own entries on a folder's background, which the shell only adds
/// inside Explorer: View, Sort by, Refresh, Paste, Paste shortcut, Undo.
fn background_items(p: &Pane, ctx: &Ctx) -> (isize, isize, [String; 6], bool) {
    use crate::text::{self, cmd};
    let views: Vec<_> = crate::grid::View::ALL
        .iter()
        .map(|v| {
            let (id, english) = v.menu_text();
            Some((VIEW_ID + u32::from(v.code()), text::menu(id, english)))
        })
        .collect();
    let view = radio_menu(&views, &[VIEW_ID + u32::from(p.grid.view.code())]);
    let (column, ascending) = p.sort_state();
    let mut items: Vec<_> = (0..4).map(|i| Some((SORT_ID + i as u32, text::column(i)))).collect();
    items.push(None);
    items.push(Some((ASC_ID, text::menu(cmd::ASCENDING, "&Ascending"))));
    items.push(Some((DESC_ID, text::menu(cmd::DESCENDING, "&Descending"))));
    let sort = radio_menu(&items, &[SORT_ID + column as u32, if ascending { ASC_ID } else { DESC_ID }]);
    let texts = [
        text::submenu(cmd::DETAILS, None, "&View"),
        text::submenu(cmd::ASCENDING, Some(cmd::GROUP_NONE), "S&ort by"),
        text::menu(cmd::REFRESH, "R&efresh"),
        text::menu(cmd::PASTE, "&Paste"),
        text::menu(cmd::PASTE_SHORTCUT, "Paste &shortcut"),
        text::undo(ctx.history.last_kind()),
    ];
    let paste = unsafe { windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable(shellops::CF_HDROP) } != 0;
    (view, sort, texts, paste)
}

/// Case-insensitive substring filter on the name.
fn filter_entries(all: &[FileEntry], needle: &str) -> Vec<FileEntry> {
    let needle = needle.to_lowercase();
    all.iter().filter(|e| e.name.to_lowercase().contains(&needle)).cloned().collect()
}

impl Pane {
    #[allow(clippy::too_many_arguments)] // reason: the pane's own controls, created together in main.rs
    pub fn new(index: usize, strip: HWND, address: HWND, search: HWND, list: HWND, header: HWND, fs_tx: flume::Sender<()>, dpi: u32) -> Self {
        Pane {
            index, strip, address, search, list, header,
            tabs: Vec::new(), active: 0, generation: 0, pending: None, shown_first: false,
            watcher: None, fs_tx, restore: None, edit_after_list: None, space: None,
            filter: String::new(), full: None, searching: None, search_generation: 0, quiet: false,
            grid: crate::grid::Grid::new(scale(96, dpi)),
            crumbs: std::ptr::null_mut(), crumb_hover: None, editing: false,
            tools: std::ptr::null_mut(), tips: std::ptr::null_mut(), tool_hover: None, tool_down: None, tool_state: 0, plus_hover: false,
            tab_scroll: std::cell::Cell::new((0, usize::MAX)),
            bin_width: std::cell::Cell::new(scale(COLUMNS[4].0, dpi)),
        }
    }

    /// Switch to one of Explorer's views.
    pub fn set_view(&mut self, view: crate::grid::View, dpi: u32) {
        use crate::grid::View;
        if let Some(tile) = view.tile() {
            let size = scale(tile, dpi);
            if size != self.grid.size {
                self.grid = crate::grid::Grid::new(size);
            }
            send(self.list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, self.grid.list);
        }
        self.grid.view = view;
        let mode = match view {
            View::ExtraLarge | View::Large | View::Medium => {
                let (w, h) = (self.grid.size + scale(28, dpi), self.grid.size + scale(44, dpi));
                send(self.list, LVM_SETICONSPACING, 0, ((h << 16) | w) as isize);
                LV_VIEW_ICON
            }
            View::Small => LV_VIEW_SMALLICON,
            View::List => LV_VIEW_LIST,
            View::Details => LV_VIEW_DETAILS,
            View::Tiles | View::Content => {
                self.fit_tiles(dpi);
                LV_VIEW_TILE
            }
        };
        send(self.list, LVM_SETVIEW, mode as usize, 0);
        if let Some(i) = self.focused_index() {
            send(self.list, LVM_ENSUREVISIBLE, self.row_of(i), 0);
        }
        unsafe { InvalidateRect(self.list, null(), 1) };
    }

    /// Tile layout. Tiles: type and size under the name. Content: one row per
    /// item as wide as the list (so call again on resize) with type, date and
    /// size, Explorer's Content view in spirit.
    pub fn fit_tiles(&self, dpi: u32) {
        let content = self.grid.view == crate::grid::View::Content;
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetClientRect(self.list, &mut rc) };
        let mut info: LVTILEVIEWINFO = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<LVTILEVIEWINFO>() as u32;
        info.dwMask = LVTVIM_COLUMNS | LVTVIM_TILESIZE;
        info.dwFlags = if content { LVTVIF_FIXEDSIZE } else { LVTVIF_AUTOSIZE };
        let width = if content { (rc.right - scale(24, dpi)).max(scale(300, dpi)) } else { 0 };
        info.sizeTile = windows_sys::Win32::Foundation::SIZE { cx: width, cy: if content { scale(72, dpi) } else { 0 } };
        info.cLines = if content { 3 } else { 2 };
        send(self.list, LVM_SETTILEVIEWINFO, 0, (&raw mut info) as isize);
    }

    // ── search ──────────────────────────────────────────────────────────────

    /// Drop any filter/search state; the tab's entries become the folder listing again.
    fn reset_search(&mut self) {
        if let Some(full) = self.full.take() {
            if let Some(tab) = self.tabs.get_mut(self.active) {
                tab.entries = full;
            }
        }
        self.filter.clear();
        self.searching = None;
        self.search_generation += 1; // results of a running search are ignored
        self.quiet = true;
        unsafe { SetWindowTextW(self.search, w!("")) };
        self.quiet = false;
    }

    fn show_entries(&self, ctx: &mut Ctx) {
        send(self.list, LVM_SETITEMCOUNT, self.row_count(), 0);
        self.select_only(0);
        unsafe { InvalidateRect(self.list, null(), 1) };
        ctx.status_dirty = true;
    }

    /// EN_CHANGE of the search box: filter the current folder as you type.
    pub fn on_search_change(&mut self, ctx: &mut Ctx) {
        if self.quiet || self.tabs.is_empty() {
            return;
        }
        let mut buf = [0u16; 512];
        let n = unsafe { GetWindowTextW(self.search, buf.as_mut_ptr(), buf.len() as i32) };
        let text = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        // Typing again leaves subfolder results and filters the folder.
        self.searching = None;
        self.search_generation += 1;
        let all = self.full.take().unwrap_or_else(|| std::mem::take(&mut self.tab_mut().entries));
        if text.is_empty() {
            self.tab_mut().entries = all;
        } else {
            self.tab_mut().entries = filter_entries(&all, &text);
            self.full = Some(all);
        }
        self.filter = text;
        self.show_entries(ctx);
    }

    /// Enter in the search box: search all subfolders (core, up to 500 hits).
    pub fn search_subfolders(&mut self, ctx: &mut Ctx) {
        let query = self.filter.trim().to_owned();
        if query.is_empty() || self.tabs.is_empty() || self.in_bin() {
            return;
        }
        if self.full.is_none() {
            self.full = Some(std::mem::take(&mut self.tab_mut().entries));
        }
        self.search_generation += 1;
        let generation = self.search_generation;
        self.searching = Some((generation, true));
        ctx.status_dirty = true;
        let (tx, pane, root, hwnd) = (ctx.tx.clone(), self.index, self.path().to_path_buf(), ctx.hwnd as isize);
        ctx.rt.spawn(async move {
            let result = crate::backend::search::name::search_names_recursive(root, query, false).await;
            let _ = tx.send(Listed { pane, generation, entries: result.map_err(|e| format!("{e:#}")), complete: true, search: true });
            unsafe { PostMessageW(hwnd as HWND, WM_LISTED, 0, 0) };
        });
    }

    fn on_search_results(&mut self, ctx: &mut Ctx, listed: Listed) {
        if self.searching.map(|(g, _)| g) != Some(listed.generation) {
            return;
        }
        self.searching = Some((listed.generation, false));
        match listed.entries {
            Ok(entries) => {
                ctx.log(format_args!("pane {}: search found {}", self.index, entries.len()));
                self.tab_mut().entries = entries;
            }
            Err(error) => {
                ctx.log(format_args!("search failed: {error}"));
                self.tab_mut().entries.clear();
            }
        }
        self.show_entries(ctx);
    }

    /// Esc in the search box.
    pub fn clear_search(&mut self, ctx: &mut Ctx) {
        let had = self.full.is_some();
        self.reset_search();
        if had {
            self.show_entries(ctx);
        }
        unsafe { SetFocus(self.list) };
    }

    pub fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    /// Empty until the pane gets its first tab (the second pane before a split).
    pub fn path(&self) -> &Path {
        self.tabs.get(self.active).map_or(Path::new(""), |t| t.path.as_path())
    }

    pub fn entries(&self) -> &[FileEntry] {
        self.tabs.get(self.active).map_or(&[], |t| t.entries.as_slice())
    }

    // ── rows: an optional ".." row sits above the entries ──────────────────

    /// 1 when a ".." row is shown (a real folder with a parent, not results).
    /// The folder above, if any. The bin's "::{...}" path has an empty parent: none.
    pub fn parent(&self) -> Option<&Path> {
        self.path().parent().filter(|p| !p.as_os_str().is_empty())
    }

    pub fn up_rows(&self) -> usize {
        usize::from(self.searching.is_none() && !self.tabs.is_empty() && self.parent().is_some())
    }

    fn row_count(&self) -> usize {
        self.entries().len() + self.up_rows()
    }

    /// Entry shown in list row `row` (None for the ".." row).
    pub fn entry_of_row(&self, row: usize) -> Option<usize> {
        row.checked_sub(self.up_rows()).filter(|&i| i < self.entries().len())
    }

    fn row_of(&self, entry: usize) -> usize {
        entry + self.up_rows()
    }

    fn is_up_row(&self, row: usize) -> bool {
        self.up_rows() == 1 && row == 0
    }

    /// Activation of a list row: ".." goes up, everything else opens.
    pub fn open_row(&mut self, ctx: &mut Ctx, row: usize) {
        if self.is_up_row(row) {
            self.go_up(ctx);
        } else if let Some(i) = self.entry_of_row(row) {
            self.open_index(ctx, i);
        }
    }

    // ── tabs ────────────────────────────────────────────────────────────────

    /// Recreate saved tabs. Only the active one is listed now; the others are
    /// listed when first switched to (`switch_tab` refreshes).
    pub fn restore(&mut self, ctx: &mut Ctx, saved: &crate::session::PaneSession) {
        let tabs: Vec<_> = saved.tabs.iter().filter(|t| t.path.is_dir() || crate::bin::is_bin(&t.path)).collect();
        if tabs.is_empty() {
            return;
        }
        let active = saved.active.min(tabs.len() - 1);
        for (i, t) in tabs.iter().enumerate() {
            // The active tab starts empty so `navigate` records no history entry.
            let mut tab = Tab::new(if i == active { PathBuf::new() } else { t.path.clone() });
            tab.sort = crate::session::sort_from(t.sort, t.descending);
            self.tabs.push(tab);
        }
        self.active = active;
        self.show_active(ctx);
        self.navigate(ctx, tabs[active].path.clone(), Nav::Push, None);
    }

    pub fn session(&self) -> crate::session::PaneSession {
        crate::session::PaneSession {
            tabs: self
                .tabs
                .iter()
                .map(|t| crate::session::TabSession { path: t.path.clone(), sort: crate::session::sort_to_u8(&t.sort.0), descending: t.sort.1 == SortDir::Desc })
                .collect(),
            active: self.active,
        }
    }

    pub fn open_tab(&mut self, ctx: &mut Ctx, path: PathBuf) {
        self.save_view();
        self.tabs.push(Tab::new(PathBuf::new()));
        self.active = self.tabs.len() - 1;
        self.show_active(ctx);
        self.navigate(ctx, path, Nav::Push, None);
    }

    pub fn close_tab(&mut self, ctx: &mut Ctx, index: usize) {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return;
        }
        if index != self.active {
            self.tabs.remove(index);
            if index < self.active {
                self.active -= 1;
            }
            unsafe { InvalidateRect(self.strip, null(), 0) };
            return;
        }
        self.full = None; // belongs to the tab being closed
        self.reset_search();
        self.tabs.remove(index);
        self.active = index.min(self.tabs.len() - 1);
        self.show_active(ctx);
        self.refresh(ctx);
    }

    /// The pane was closed: drop every tab; it is kept hidden for reuse.
    pub fn close_all(&mut self) {
        self.reset_search();
        self.generation += 1; // drop listings still in flight
        self.pending = None;
        self.tabs.clear();
        self.active = 0;
        self.watcher = None;
        self.space = None;
        self.editing = false;
        send(self.list, LVM_SETITEMCOUNT, 0, 0);
    }

    pub fn switch_tab(&mut self, ctx: &mut Ctx, index: usize) {
        if index >= self.tabs.len() || index == self.active {
            return;
        }
        self.save_view();
        self.active = index;
        self.show_active(ctx);
        self.refresh(ctx); // pick up changes made while it was in the background
    }

    /// Leaving the active tab (new tab, switch).
    fn save_view(&mut self) {
        if self.tabs.is_empty() {
            return;
        }
        // Its first listing may still run (a new or restored tab): leaving cancels
        // it, so give the tab its folder now; it is listed when switched back to.
        if let (Some(tab), Some((pending, ..))) = (self.tabs.get_mut(self.active), &self.pending) {
            if tab.path.as_os_str().is_empty() {
                tab.path = pending.clone();
            }
        }
        self.reset_search();
        let saved = (self.selected_names().into_iter().collect(), self.focused_name(), send(self.list, LVM_GETTOPINDEX, 0, 0).max(0) as usize);
        self.tab_mut().saved = Some(saved);
    }

    /// Put the active tab's cached listing on screen.
    fn show_active(&mut self, ctx: &mut Ctx) {
        self.generation += 1; // drop results for the previous tab
        self.pending = None;
        let count = self.row_count();
        send(self.list, LVM_SETITEMCOUNT, count, 0);
        if let Some((names, focus, top)) = self.tab_mut().saved.take() {
            self.select_names(&names, focus.as_deref());
            // Scroll so `top` is the first row: ensure the last row, then `top`.
            send(self.list, LVM_ENSUREVISIBLE, count.saturating_sub(1), 0);
            send(self.list, LVM_ENSUREVISIBLE, top, 0);
        }
        self.update_sort_arrows();
        self.sync_columns();
        if self.in_bin() {
            (self.watcher, self.space) = (None, None);
        } else {
            self.watch(ctx);
        }
        self.sync_address();
        ctx.shell.forget_file_icons();
        unsafe {
            InvalidateRect(self.list, null(), 1);
            InvalidateRect(self.strip, null(), 0);
        }
        ctx.status_dirty = true;
    }

    fn watch(&mut self, ctx: &Ctx) {
        // Dropping the old handle stops watching the previous folder. System
        // folders are excluded by the core; F5 still works there.
        self.watcher = crate::backend::fs::watcher::watch_path(self.path(), self.fs_tx.clone()).ok();
        self.space = shell::disk_space(self.path());
        let _ = ctx;
    }

    // ── listing ─────────────────────────────────────────────────────────────

    pub fn navigate(&mut self, ctx: &mut Ctx, path: PathBuf, nav: Nav, select: Option<String>) {
        self.generation += 1;
        let generation = self.generation;
        let pane = self.index;
        self.pending = Some((path.clone(), nav, select, Instant::now()));
        self.shown_first = false;
        let tx = ctx.tx.clone();
        let hwnd = ctx.hwnd as isize;
        let (col, dir) = self.tab().sort.clone();
        let (hidden, order) = (ctx.settings.show_hidden, ctx.settings.folder_order());
        if crate::bin::is_bin(&path) {
            let tx = ctx.tx.clone();
            ctx.rt.spawn(async move {
                let entries = tokio::task::spawn_blocking(move || crate::bin::list(&(col, dir), order)).await.map_err(|e| e.to_string());
                let _ = tx.send(Listed { pane, generation, entries, complete: true, search: false });
                unsafe { PostMessageW(hwnd as HWND, WM_LISTED, 0, 0) };
            });
            return;
        }
        let post = move || {
            // SAFETY: posting to a window handle is valid from any thread; a stale
            // handle after exit just fails.
            unsafe { PostMessageW(hwnd as HWND, WM_LISTED, 0, 0) };
        };
        ctx.rt.spawn(async move {
            let (preview_tx, preview_post) = (tx.clone(), post);
            let result = crate::backend::fs::list::list_dir_with_preview(
                &path, hidden, col, dir, order,
                move |batch| {
                    let _ = preview_tx.send(Listed { pane, generation, entries: Ok(batch), complete: false, search: false });
                    preview_post();
                },
            )
            .await;
            let _ = tx.send(Listed { pane, generation, entries: result.map_err(|e| format!("{e:#}")), complete: true, search: false });
            post();
        });
    }

    /// Returns the folder when a navigation to it (not a refresh) finished listing.
    pub fn on_listed(&mut self, ctx: &mut Ctx, listed: Listed) -> Option<PathBuf> {
        if listed.search {
            self.on_search_results(ctx, listed);
            return None;
        }
        if listed.generation != self.generation {
            return None;
        }
        let (path, nav, select, requested) = self.pending.clone()?;
        let opened = (listed.complete && nav != Nav::Refresh && listed.entries.is_ok()).then(|| path.clone());
        match listed.entries {
            Err(error) => {
                self.pending = None;
                ctx.log(format_args!("list {} failed: {error}", path.display()));
                unsafe { MessageBeep(MB_ICONWARNING) };
                self.sync_address();
                if nav != Nav::Refresh {
                    let text = shell::wide(&format!("{}\n\n{error}", path.display()));
                    unsafe { MessageBoxW(ctx.hwnd, text.as_ptr(), w!("Hyas"), MB_ICONWARNING) };
                }
            }
            // A refresh replaces the list once, complete: shrinking to the
            // 256-entry preview first would flash and lose the scroll position.
            Ok(_) if nav == Nav::Refresh && !listed.complete => {}
            Ok(entries) => {
                let first = !self.shown_first;
                if first {
                    self.commit(ctx, path, nav);
                }
                let focused = self.focused_name();
                self.tab_mut().entries = entries;
                if !self.filter.is_empty() {
                    // A refresh while filtering: keep the filter on the new listing.
                    let all = std::mem::take(&mut self.tab_mut().entries);
                    self.tab_mut().entries = filter_entries(&all, &self.filter);
                    self.full = Some(all);
                }
                send(self.list, LVM_SETITEMCOUNT, self.row_count(), (LVSICF_NOSCROLL | LVSICF_NOINVALIDATEALL) as isize);
                if let Some((names, focus)) = self.restore.take().filter(|_| nav == Nav::Refresh) {
                    self.select_names(&names, focus.as_deref());
                } else {
                    // The wanted entry (e.g. the folder we came up from) may only be in
                    // the complete listing, not in the first preview batch.
                    let wanted = select.as_deref().and_then(|name| self.index_of(name));
                    let keep = focused.as_deref().and_then(|name| self.index_of(name));
                    if let Some(index) = wanted.or(if first { Some(0) } else { keep }) {
                        self.select_only(index);
                    }
                }
                self.apply_sizes(ctx);
                self.shown_first = true;
                if listed.complete {
                    if let Some(index) = self.edit_after_list.take().and_then(|name| self.index_of(&name)) {
                        self.select_only(index);
                        send(self.list, LVM_EDITLABELW, self.row_of(index), 0);
                    }
                }
                // SAFETY: repaint our own list now so the timing includes the paint.
                unsafe {
                    InvalidateRect(self.list, null(), 0);
                    UpdateWindow(self.list);
                }
                ctx.status_dirty = true;
                let ms = requested.elapsed().as_secs_f64() * 1000.0;
                if listed.complete {
                    self.pending = None;
                    ctx.log(format_args!("pane {}: listed {} entries in {ms:.1} ms (painted)", self.index, self.entries().len()));
                } else {
                    ctx.log(format_args!("pane {}: first {} entries painted in {ms:.1} ms", self.index, self.entries().len()));
                }
            }
        }
        opened
    }

    fn commit(&mut self, ctx: &mut Ctx, path: PathBuf, nav: Nav) {
        let changed = path != self.tab().path;
        if nav != Nav::Refresh {
            self.full = None; // the new folder's listing replaces it
            self.reset_search();
        }
        let tab = self.tab_mut();
        if nav != Nav::Refresh && changed && !tab.path.as_os_str().is_empty() {
            let old = std::mem::replace(&mut tab.path, path.clone());
            match nav {
                Nav::Push => {
                    tab.back.push(old);
                    tab.forward.clear();
                }
                Nav::Back => tab.forward.push(old),
                Nav::Forward => tab.back.push(old),
                Nav::Refresh => {}
            }
        }
        tab.path = path;
        self.sync_columns();
        if self.in_bin() {
            self.watcher = None; // the bin strip's shell notifications refresh it
            self.space = None;
        } else if changed || self.watcher.is_none() {
            self.watch(ctx);
        }
        ctx.shell.forget_file_icons();
        if changed {
            self.grid.forget_requests();
        }
        self.sync_address();
        unsafe { InvalidateRect(self.strip, null(), 0) };
        ctx.title_dirty = true;
    }

    pub fn sync_address(&self) {
        let text = if self.in_bin() { shell::wide(&crate::bin::name()) } else { shell::wide_path(self.path()) };
        // SAFETY: NUL-terminated text.
        unsafe {
            SetWindowTextW(self.address, text.as_ptr());
            InvalidateRect(self.crumbs, null(), 0);
        }
    }

    /// Swap the breadcrumbs for the editable address field, full path selected.
    pub fn begin_edit(&mut self) {
        self.editing = true;
        self.sync_address();
        // SAFETY: our own child windows.
        unsafe {
            ShowWindow(self.address, SW_SHOW);
            ShowWindow(self.crumbs, SW_HIDE);
            SetFocus(self.address);
        }
        send(self.address, EM_SETSEL, 0, -1);
    }

    /// Back to the breadcrumbs (address lost focus).
    pub fn end_edit(&mut self) {
        if std::mem::take(&mut self.editing) {
            // SAFETY: our own child windows.
            unsafe {
                ShowWindow(self.crumbs, SW_SHOW);
                ShowWindow(self.address, SW_HIDE);
            }
        }
    }

    pub fn go_up(&mut self, ctx: &mut Ctx) {
        let Some(parent) = self.parent().map(Path::to_path_buf) else { return };
        let child = self.path().file_name().map(|n| n.to_string_lossy().into_owned());
        self.navigate(ctx, parent, Nav::Push, child);
    }

    pub fn go_back(&mut self, ctx: &mut Ctx) {
        if let Some(path) = self.tab_mut().back.pop() {
            self.navigate(ctx, path, Nav::Back, None);
        }
    }

    pub fn go_forward(&mut self, ctx: &mut Ctx) {
        if let Some(path) = self.tab_mut().forward.pop() {
            self.navigate(ctx, path, Nav::Forward, None);
        }
    }

    pub fn refresh(&mut self, ctx: &mut Ctx) {
        if self.restore.is_none() {
            self.restore = Some((self.selected_names().into_iter().collect(), self.focused_name()));
        }
        self.navigate(ctx, self.path().to_path_buf(), Nav::Refresh, None);
    }

    /// Refresh after an operation and select `name` (renamed / created entry).
    fn refresh_selecting(&mut self, ctx: &mut Ctx, name: &str) {
        self.restore = Some((HashSet::from([name.to_owned()]), Some(name.to_owned())));
        self.refresh(ctx);
    }

    /// Folder a middle-click on `row` opens in a new tab: ".." and folders.
    pub fn tab_target(&self, row: usize) -> Option<PathBuf> {
        if self.is_up_row(row) {
            return self.parent().map(Path::to_path_buf);
        }
        if self.in_bin() {
            return None;
        }
        let entry = self.entries().get(self.entry_of_row(row)?)?;
        let path = self.path().join(entry.name.as_str());
        (entry.kind() == FileKind::Dir).then_some(path)
    }

    pub fn open_index(&mut self, ctx: &mut Ctx, index: usize) {
        if self.in_bin() {
            return; // deleted items are restored first, not opened
        }
        let Some(entry) = self.entries().get(index) else { return };
        let path = self.path().join(entry.name.as_str());
        if entry.kind() == FileKind::Dir {
            self.navigate(ctx, path, Nav::Push, None);
        } else {
            let file = shell::wide_path(&path);
            let dir = shell::wide_path(self.path());
            // SAFETY: NUL-terminated strings; ShellExecute runs the default verb.
            unsafe { ShellExecuteW(ctx.hwnd, w!("open"), file.as_ptr(), null(), dir.as_ptr(), SW_SHOWNORMAL) };
        }
    }

    pub fn submit_address(&mut self, ctx: &mut Ctx) {
        let mut buf = vec![0u16; 32_768];
        // SAFETY: buffer length passed.
        let n = unsafe { GetWindowTextW(self.address, buf.as_mut_ptr(), buf.len() as i32) };
        let text = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        let text = text.trim().trim_matches('"');
        if text.is_empty() {
            self.sync_address();
            return;
        }
        if crate::bin::is_typed_bin(text) {
            self.navigate(ctx, PathBuf::from(crate::bin::PATH), Nav::Push, None);
            unsafe { SetFocus(self.list) };
            return;
        }
        let path = PathBuf::from(crate::expand_env(text));
        let path = if path.is_relative() { self.path().join(path) } else { path };
        if path.is_file() {
            // Typing a file path opens its folder with the file selected.
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            self.navigate(ctx, path.parent().map(Path::to_path_buf).unwrap_or(path), Nav::Push, name);
        } else {
            self.navigate(ctx, path, Nav::Push, None);
        }
        unsafe { SetFocus(self.list) };
    }

    // ── selection ───────────────────────────────────────────────────────────

    fn index_of(&self, name: &str) -> Option<usize> {
        self.entries().iter().position(|e| e.name.eq_ignore_ascii_case(name))
    }

    /// Entry with the keyboard focus (None when ".." or nothing is focused).
    pub fn focused_index(&self) -> Option<usize> {
        let row = send(self.list, LVM_GETNEXTITEM, usize::MAX, LVNI_FOCUSED as isize);
        usize::try_from(row).ok().and_then(|r| self.entry_of_row(r))
    }

    fn focused_name(&self) -> Option<String> {
        self.focused_index().map(|i| self.entries()[i].name.to_string())
    }

    pub fn selected_indices(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let mut i = usize::MAX;
        while let Ok(next) = usize::try_from(send(self.list, LVM_GETNEXTITEM, i, LVNI_SELECTED as isize)) {
            if next >= self.row_count() {
                break;
            }
            // The ".." row is never part of a selection that operations act on.
            if let Some(entry) = self.entry_of_row(next) {
                out.push(entry);
            }
            i = next;
        }
        out
    }

    pub fn selected_names(&self) -> Vec<String> {
        self.selected_indices().into_iter().map(|i| self.entries()[i].name.to_string()).collect()
    }

    /// Select and focus one entry (an empty folder focuses its ".." row).
    fn select_only(&self, index: usize) {
        let row = if self.entries().is_empty() {
            if self.up_rows() == 0 {
                return;
            }
            0
        } else {
            self.row_of(index)
        };
        let mut clear: LVITEMW = unsafe { std::mem::zeroed() };
        clear.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
        send(self.list, LVM_SETITEMSTATE, usize::MAX, (&raw mut clear) as isize);
        let mut set = clear;
        set.state = LVIS_SELECTED | LVIS_FOCUSED;
        send(self.list, LVM_SETITEMSTATE, row, (&raw mut set) as isize);
        send(self.list, LVM_ENSUREVISIBLE, row, 0);
    }

    /// Re-apply a selection by name without scrolling (refresh keeps the view still).
    fn select_names(&self, names: &HashSet<String>, focus: Option<&str>) {
        let mut state: LVITEMW = unsafe { std::mem::zeroed() };
        state.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
        send(self.list, LVM_SETITEMSTATE, usize::MAX, (&raw mut state) as isize);
        for (i, entry) in self.entries().iter().enumerate() {
            let selected = names.contains(entry.name.as_str());
            let focused = focus == Some(entry.name.as_str());
            if selected || focused {
                state.state = (if selected { LVIS_SELECTED } else { 0 }) | (if focused { LVIS_FOCUSED } else { 0 });
                send(self.list, LVM_SETITEMSTATE, self.row_of(i), (&raw mut state) as isize);
            }
        }
    }

    pub fn select_all(&self) {
        let mut state: LVITEMW = unsafe { std::mem::zeroed() };
        state.stateMask = LVIS_SELECTED;
        state.state = LVIS_SELECTED;
        send(self.list, LVM_SETITEMSTATE, usize::MAX, (&raw mut state) as isize);
        if self.up_rows() == 1 {
            state.state = 0;
            send(self.list, LVM_SETITEMSTATE, 0, (&raw mut state) as isize);
        }
    }

    /// "12 items", "3 selected · 4.2 MB" style counts for the status bar.
    pub fn status(&self) -> (usize, usize, u64) {
        let selected = self.selected_indices();
        let bytes = selected
            .iter()
            .map(|&i| &self.entries()[i])
            .filter(|e| e.kind() != FileKind::Dir)
            .map(|e| e.size().unwrap_or(0))
            .sum();
        (self.entries().len(), selected.len(), bytes)
    }

    // ── file operations (shell) ─────────────────────────────────────────────

    /// Run a shell verb on the selection, or on the folder itself if nothing is selected
    /// and `folder_fallback` is set (Properties, Paste).
    pub fn verb(&mut self, ctx: &mut Ctx, verb: &std::ffi::CStr, shift: bool, folder_fallback: bool) {
        if self.in_bin() {
            unsafe { MessageBeep(MB_ICONWARNING) };
            return;
        }
        let names = self.selected_names();
        let hwnd = wh(ctx.hwnd);
        let menu = if names.is_empty() {
            if !folder_fallback {
                return;
            }
            shellops::background_menu(hwnd, self.path())
        } else {
            shellops::items(hwnd, self.path(), &names)
        };
        if let Err(error) = menu.and_then(|menu| shellops::run_verb(hwnd, &menu, verb, self.path(), shift)) {
            ctx.log(format_args!("verb {verb:?} failed: {error}"));
        }
    }

    /// Files from the clipboard into this folder (moved if they were cut).
    pub fn paste(&mut self, ctx: &mut Ctx) {
        if self.read_only() {
            unsafe { MessageBeep(MB_ICONWARNING) };
            return;
        }
        let dest = self.path().to_path_buf();
        self.paste_into(ctx, &dest);
    }

    /// Files from the clipboard into `dest` (moved if they were cut).
    pub fn paste_into(&mut self, ctx: &mut Ctx, dest: &Path) {
        let Some((files, cut)) = shellops::clipboard_files(wh(ctx.hwnd)) else { return };
        self.start_transfer(ctx, files, dest, cut, cut);
    }

    /// Copy or move `sources` into `dest` on a worker; recorded for undo when done.
    pub fn transfer(&mut self, ctx: &mut Ctx, sources: Vec<PathBuf>, dest: &Path, mv: bool) {
        self.start_transfer(ctx, sources, dest, mv, false);
    }

    /// `clear_clipboard`: pasted cut files, so the clipboard empties once they moved.
    fn start_transfer(&mut self, ctx: &mut Ctx, sources: Vec<PathBuf>, dest: &Path, mv: bool, clear_clipboard: bool) {
        // Copying into the same folder makes "x - Copy" like Explorer; moving there is a no-op.
        let same = sources.iter().all(|s| s.parent() == Some(dest));
        let items: Vec<_> = sources
            .into_iter()
            .filter(|s| !(mv && s.parent() == Some(dest)))
            .filter_map(|s| s.file_name().map(|n| dest.join(n)).map(|t| (s, Some(t))))
            .collect();
        if items.is_empty() {
            return;
        }
        let op = if mv { shellops::Op::Move } else { shellops::Op::Copy };
        shellops::file_op_async(wh(ctx.hwnd), crate::WM_FILEOP, op, items, same && !mv, clear_clipboard);
    }

    /// "Move to" / "Copy to": pick a folder, then transfer the selection there.
    pub fn send_to_folder(&mut self, ctx: &mut Ctx, mv: bool) {
        let sources = self.selected_paths();
        if sources.is_empty() || self.read_only() {
            return;
        }
        let title = crate::tr::t(if mv { "Move to" } else { "Copy to" });
        if let Some(dest) = shellops::pick_folder(wh(ctx.hwnd), title, self.path()) {
            self.transfer(ctx, sources, &dest, mv);
        }
    }

    /// Delete the selection: to the Recycle Bin (undoable) or, with `permanent`, for good.
    pub fn delete(&mut self, ctx: &mut Ctx, permanent: bool) {
        if self.in_bin() {
            self.bin_delete(ctx); // in the bin, Delete is always for good
            return;
        }
        delete_paths(ctx, self.selected_paths(), permanent);
    }

    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.selected_names().into_iter().map(|n| self.path().join(n)).collect()
    }

    /// Which toolbar buttons are enabled (bit per `toolbar::BUTTONS` index).
    pub fn tool_bits(&self, ctx: &Ctx) -> u16 {
        if self.tabs.is_empty() {
            return 0;
        }
        let tab = self.tab();
        let mut selected = send(self.list, LVM_GETSELECTEDCOUNT, 0, 0) as usize;
        if self.up_rows() == 1 && send(self.list, LVM_GETITEMSTATE, 0, LVIS_SELECTED as isize) != 0 {
            selected -= 1; // ".." is never acted on
        }
        let sel = selected > 0;
        let writable = !self.read_only();
        let bin = self.in_bin();
        let paste = writable && unsafe { windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable(shellops::CF_HDROP) } != 0;
        let bits = [
            !tab.back.is_empty(),
            !tab.forward.is_empty(),
            self.parent().is_some(),
            true,
            sel && writable,
            sel && !bin,
            paste,
            sel && writable,
            sel && writable,
            !ctx.history.is_empty(),
            sel && (writable || bin),
            crate::sizes::drive_root(self.path()).is_some(),
            !bin,
            true, // Options
        ];
        bits.iter().enumerate().fold(0, |acc, (i, &on)| acc | (u16::from(on) << i))
    }

    pub fn new_folder(&mut self, ctx: &mut Ctx) {
        if self.read_only() {
            unsafe { MessageBeep(MB_ICONWARNING) };
            return;
        }
        let name = (1..)
            .map(|n| if n == 1 { crate::tr::t("New folder").to_owned() } else { crate::tr::f("New folder ({})", &[&n]) })
            .find(|name| !self.path().join(name).exists())
            .unwrap_or_default();
        match std::fs::create_dir(self.path().join(&name)) {
            Ok(()) => {
                ctx.history.push(crate::undo::Undo::Created(self.path().join(&name)));
                self.edit_after_list = Some(name.clone());
                self.refresh_selecting(ctx, &name);
            }
            Err(error) => {
                let text = shell::wide(&crate::tr::f("Could not create a folder here.\n\n{}", &[&error]));
                unsafe { MessageBoxW(ctx.hwnd, text.as_ptr(), w!("Hyas"), MB_ICONWARNING) };
            }
        }
    }

    pub fn begin_rename(&self) {
        if let Some(index) = self.focused_index() {
            unsafe { SetFocus(self.list) };
            send(self.list, LVM_EDITLABELW, self.row_of(index), 0);
        }
    }

    /// LVN_BEGINLABELEDITW: preselect the name without its extension, like Explorer.
    /// Returns true to cancel (search results show relative paths, not names).
    pub fn on_begin_label_edit(&self, item: &LVITEMW) -> bool {
        let Some(entry) = usize::try_from(item.iItem).ok().and_then(|r| self.entry_of_row(r)).and_then(|i| self.entries().get(i)) else { return true };
        if self.searching.is_some() || self.read_only() {
            return true;
        }
        let name = entry.name.as_str();
        let stem = match name.rfind('.') {
            Some(dot) if dot > 0 && entry.kind() != FileKind::Dir => &name[..dot],
            _ => name,
        };
        let edit = send(self.list, LVM_GETEDITCONTROL, 0, 0) as HWND;
        // Posted so it runs after the control applies its own select-all.
        unsafe { PostMessageW(edit, EM_SETSEL, 0, stem.encode_utf16().count() as isize) };
        false
    }

    /// LVN_ENDLABELEDITW: rename through the shell (undoable, conflict dialogs).
    /// `text` is the edited name (None: cancelled), copied out of the notification.
    /// Returns the old and new path of a done rename.
    pub fn on_end_label_edit(&mut self, ctx: &mut Ctx, row: i32, text: Option<String>) -> Option<(PathBuf, PathBuf)> {
        let new = text?.trim().to_owned(); // None: cancelled
        let old = usize::try_from(row).ok().and_then(|r| self.entry_of_row(r)).and_then(|i| self.entries().get(i)).map(|e| e.name.to_string())?;
        if new.is_empty() || new == old {
            return None;
        }
        match shellops::rename(wh(ctx.hwnd), &self.path().join(&old), &new) {
            Ok(()) => {
                ctx.history.push(crate::undo::Undo::Renamed { now: self.path().join(&new), old_name: old.clone() });
                self.refresh_selecting(ctx, &new);
                Some((self.path().join(&old), self.path().join(&new)))
            }
            Err(error) => {
                ctx.log(format_args!("rename failed: {error}"));
                None
            }
        }
    }

    pub fn is_editing(&self) -> bool {
        send(self.list, LVM_GETEDITCONTROL, 0, 0) != 0
    }

    /// Right-click / Shift+F10 / menu key. `at` is None for the keyboard.
    /// Returns what the app has to do for every pane (Undo, the view mode).
    pub fn context_menu(&mut self, ctx: &mut Ctx, at: Option<(i32, i32)>) -> MenuAction {
        if self.in_bin() {
            return self.bin_menu(ctx, at);
        }
        let extended = unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0;
        let (pt, on_item) = match at {
            Some((x, y)) => {
                let mut hit: LVHITTESTINFO = unsafe { std::mem::zeroed() };
                hit.pt = POINT { x, y };
                unsafe { ScreenToClient(self.list, &mut hit.pt) };
                let row = send(self.list, LVM_HITTEST, 0, (&raw mut hit) as isize);
                (POINT { x, y }, usize::try_from(row).ok().and_then(|r| self.entry_of_row(r)).is_some())
            }
            None => {
                let mut rc: RECT = unsafe { std::mem::zeroed() };
                let index = self.focused_index().filter(|_| !self.selected_indices().is_empty());
                if let Some(i) = index {
                    rc.left = LVIR_LABEL as i32;
                    send(self.list, LVM_GETITEMRECT, self.row_of(i), (&raw mut rc) as isize);
                }
                let mut pt = POINT { x: rc.left + scale(8, ctx.dpi), y: rc.bottom };
                unsafe { ClientToScreen(self.list, &mut pt) };
                (pt, index.is_some())
            }
        };
        let names = if on_item { self.selected_names() } else { Vec::new() };
        if !on_item {
            // Like Explorer: right-clicking empty space drops the selection.
            let mut clear: LVITEMW = unsafe { std::mem::zeroed() };
            clear.stateMask = LVIS_SELECTED;
            send(self.list, LVM_SETITEMSTATE, usize::MAX, (&raw mut clear) as isize);
        }
        let hwnd = wh(ctx.hwnd);
        let menu = if names.is_empty() {
            shellops::background_menu(hwnd, self.path())
        } else {
            shellops::items(hwnd, self.path(), &names)
        };
        let pt = windows::Win32::Foundation::POINT { x: pt.x, y: pt.y };
        let path = self.path().to_path_buf();
        // One folder selected: offer to (un)pin it in Quick access.
        let one_dir = match self.selected_indices().as_slice() {
            [i] if self.entries()[*i].kind() == FileKind::Dir => Some(path.join(self.entries()[*i].name.as_str())),
            _ => None,
        };
        let mut extra = Vec::new();
        if let Some(dir) = &one_dir {
            let pinned = ctx.quick.contains(dir);
            extra.push(shellops::Extra::Item(PIN_ID, crate::tr::t(if pinned { "Unpin from Quick access" } else { "Pin to Quick access" })));
        }
        let background = names.is_empty().then(|| background_items(self, ctx));
        if let Some((view, sort, texts, paste)) = &background {
            extra.push(shellops::Extra::TopSubmenu(*view, &texts[0]));
            extra.push(shellops::Extra::TopSubmenu(*sort, &texts[1]));
            extra.push(shellops::Extra::Top(REFRESH_ID, &texts[2], true));
            extra.push(shellops::Extra::TopSeparator);
            extra.push(shellops::Extra::Top(PASTE_ID, &texts[3], *paste));
            extra.push(shellops::Extra::Top(PASTE_LINK_ID, &texts[4], *paste));
            if !ctx.history.is_empty() {
                extra.push(shellops::Extra::Top(UNDO_ID, &texts[5], true));
            }
        }
        let watch = names.is_empty().then_some(path.as_path());
        let picked = menu.and_then(|menu| shellops::show_menu(hwnd, menu, &path, pt, extended, &extra, watch));
        match picked {
            Ok(shellops::Picked::Custom(UNDO_ID)) => return MenuAction::Undo,
            Ok(shellops::Picked::Custom(id)) if (VIEW_ID..VIEW_ID + 8).contains(&id) => return MenuAction::View(crate::grid::View::from_code((id - VIEW_ID) as u8)),
            Ok(shellops::Picked::Custom(REFRESH_ID)) => self.refresh(ctx),
            Ok(shellops::Picked::Custom(id @ (ASC_ID | DESC_ID))) => self.set_sort(ctx, self.sort_state().0, id == ASC_ID),
            Ok(shellops::Picked::Custom(id)) if (SORT_ID..SORT_ID + 4).contains(&id) => {
                let ascending = self.sort_state().1;
                self.set_sort(ctx, (id - SORT_ID) as usize, ascending);
            }
            Ok(shellops::Picked::Custom(PASTE_ID)) => self.paste(ctx),
            Ok(shellops::Picked::Custom(PASTE_LINK_ID)) => match shellops::paste_shortcuts(hwnd, &path) {
                Ok(made) => made.into_iter().for_each(|m| ctx.history.push(crate::undo::Undo::Created(m))),
                Err(error) => ctx.log(format_args!("paste shortcut failed: {error}")),
            },
            Ok(shellops::Picked::Delete(permanent)) => delete_paths(ctx, names.iter().map(|n| path.join(n)).collect(), permanent),
            // On a folder, Paste puts the files into it.
            Ok(shellops::Picked::Paste) => self.paste_into(ctx, one_dir.as_deref().unwrap_or(&path)),
            Ok(shellops::Picked::Created(created)) => {
                // Like Explorer: a single new item ("New > Text document") starts in rename.
                if let [one] = created.as_slice() {
                    if let Some(name) = one.file_name().map(|n| n.to_string_lossy().into_owned()) {
                        self.edit_after_list = Some(name.clone());
                        self.refresh_selecting(ctx, &name);
                    }
                }
                for item in created {
                    ctx.history.push(crate::undo::Undo::Created(item));
                }
            }
            Ok(shellops::Picked::Custom(PIN_ID)) => {
                if let Some(dir) = one_dir {
                    ctx.toggle_quick(dir);
                }
            }
            Ok(shellops::Picked::Rename) => self.begin_rename(),
            Ok(_) => {}
            Err(error) => ctx.log(format_args!("context menu failed: {error}")),
        }
        MenuAction::None
    }

    // ── folder sizes (drive scan) ───────────────────────────────────────────

    /// Give the listed folders their totals from a scan of this drive, if any;
    /// re-sorted when sorted by size. True if something changed.
    pub fn apply_sizes(&mut self, ctx: &Ctx) -> bool {
        let Some(sizes) = crate::sizes::drive_root(self.path()).and_then(|root| ctx.sizes.get(&root).cloned()) else { return false };
        let totals = sizes.subfolders(self.path());
        let order = ctx.settings.folder_order();
        let tab = self.tab_mut();
        let mut any = false;
        for entry in tab.entries.iter_mut().filter(|e| e.kind() == FileKind::Dir) {
            if let Some(&bytes) = totals.get(entry.name.to_lowercase().as_str()) {
                entry.set_size(bytes);
                any = true;
            }
        }
        if any && tab.sort.0 == SortColumn::Size {
            crate::backend::fs::list::sort_entries(&mut tab.entries, &tab.sort.0, &tab.sort.1, order);
        }
        any
    }

    // ── the Recycle Bin as a location ───────────────────────────────────────

    pub fn in_bin(&self) -> bool {
        crate::bin::is_bin(self.path())
    }

    /// The bin: nothing is written into it.
    fn read_only(&self) -> bool {
        self.in_bin()
    }

    fn selected_entries(&self) -> Vec<FileEntry> {
        self.selected_indices().into_iter().filter_map(|i| self.entries().get(i).cloned()).collect()
    }

    /// Column 1 is "Date deleted" and column 4 "Original location" in the bin.
    fn sync_columns(&self) {
        let bin = self.in_bin();
        let text = shell::wide(&if bin { crate::text::bin_column(1) } else { crate::text::column(1) });
        let mut col: LVCOLUMNW = unsafe { std::mem::zeroed() };
        col.mask = LVCF_TEXT;
        col.pszText = text.as_ptr().cast_mut();
        send(self.list, LVM_SETCOLUMNW, 1, (&raw mut col) as isize);
        // The bin's extra "Original location" column.
        let has = self.column_count() == COLUMNS.len();
        if bin && !has {
            let mut text = shell::wide(&crate::text::bin_column(4));
            col.mask = LVCF_TEXT | LVCF_WIDTH | LVCF_FMT;
            col.fmt = LVCFMT_LEFT;
            col.cx = self.bin_width.get();
            col.pszText = text.as_mut_ptr();
            send(self.list, LVM_INSERTCOLUMNW, 4, (&raw mut col) as isize);
        } else if !bin && has {
            self.bin_width.set(send(self.list, LVM_GETCOLUMNWIDTH, 4, 0) as i32);
            send(self.list, LVM_DELETECOLUMN, 4, 0);
        }
    }

    /// Columns the list has now (4, or 5 in the bin).
    pub fn column_count(&self) -> usize {
        send(self.header, HDM_GETITEMCOUNT, 0, 0).max(0) as usize
    }

    /// A restore / delete-forever finished on its worker (WM_BINDONE).
    pub fn bin_done(&mut self, ctx: &mut Ctx, failed: &[String]) {
        if !failed.is_empty() {
            let text = shell::wide(&failed.join("\n\n"));
            unsafe { MessageBoxW(ctx.hwnd, text.as_ptr(), w!("Hyas"), MB_ICONWARNING) };
        }
        crate::bin::changed(ctx.hwnd);
        if self.in_bin() {
            self.refresh(ctx);
        }
    }

    /// Run a bin operation on a worker: deleting big folders for good must not
    /// freeze the window. The result comes back as WM_BINDONE.
    fn bin_work(&self, ctx: &Ctx, entries: Vec<FileEntry>, work: fn(&[FileEntry]) -> Vec<String>) {
        let (hwnd, pane) = (ctx.hwnd as isize, self.index);
        std::thread::Builder::new()
            .name("hyas-bin-op".into())
            .spawn(move || {
                let boxed = Box::into_raw(Box::new(work(&entries)));
                // SAFETY: the receiver frees the box; a failed post frees it here.
                unsafe {
                    if PostMessageW(hwnd as HWND, crate::WM_BINDONE, pane, boxed as isize) == 0 {
                        drop(Box::from_raw(boxed));
                    }
                }
            })
            .ok();
    }

    /// Put the selected items back where they came from.
    pub fn bin_restore(&mut self, ctx: &mut Ctx) {
        let entries = self.selected_entries();
        if !entries.is_empty() {
            self.bin_work(ctx, entries, crate::bin::restore);
        }
    }

    /// Delete the selected items for good, after asking.
    pub fn bin_delete(&mut self, ctx: &mut Ctx) {
        let entries = self.selected_entries();
        let question = match entries.as_slice() {
            [] => return,
            [one] => crate::tr::f("Permanently delete \"{}\"?", &[&one.name]),
            many => crate::tr::f("Permanently delete these {} items?", &[&many.len()]),
        };
        let text = shell::wide(&question);
        if unsafe { MessageBoxW(ctx.hwnd, text.as_ptr(), shell::wide(&crate::bin::name()).as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) } != IDYES {
            return;
        }
        self.bin_work(ctx, entries, crate::bin::delete_forever);
    }

    /// Context menu in the bin: Restore / Delete on items; View, Sort by,
    /// Refresh and Empty Recycle Bin on the background.
    fn bin_menu(&mut self, ctx: &mut Ctx, at: Option<(i32, i32)>) -> MenuAction {
        const RESTORE: u32 = 1;
        const DELETE: u32 = 2;
        const EMPTY: u32 = 3;
        let pt = at.map_or_else(
            || {
                let mut pt = POINT { x: 0, y: 0 };
                unsafe { GetCursorPos(&mut pt) };
                pt
            },
            |(x, y)| POINT { x, y },
        );
        // Right-clicking empty space drops the selection, like elsewhere.
        let on_item = at.is_none_or(|(x, y)| {
            let mut hit: LVHITTESTINFO = unsafe { std::mem::zeroed() };
            hit.pt = POINT { x, y };
            unsafe { ScreenToClient(self.list, &mut hit.pt) };
            let row = send(self.list, LVM_HITTEST, 0, (&raw mut hit) as isize);
            usize::try_from(row).ok().and_then(|r| self.entry_of_row(r)).is_some()
        }) && !self.selected_indices().is_empty();
        if !on_item {
            let mut clear: LVITEMW = unsafe { std::mem::zeroed() };
            clear.stateMask = LVIS_SELECTED;
            send(self.list, LVM_SETITEMSTATE, usize::MAX, (&raw mut clear) as isize);
        }
        let label = |s| shell::wide(crate::tr::t(s));
        // SAFETY: the menu (and its submenus) is destroyed after the modal TrackPopupMenu.
        let cmd = unsafe {
            let menu = CreatePopupMenu();
            if on_item {
                AppendMenuW(menu, MF_STRING, RESTORE as usize, label("&Restore").as_ptr());
                AppendMenuW(menu, MF_STRING, DELETE as usize, label("&Delete").as_ptr());
            } else {
                let (view, sort, texts, _) = background_items(self, ctx);
                AppendMenuW(menu, MF_POPUP, view as usize, shell::wide(&texts[0]).as_ptr());
                AppendMenuW(menu, MF_POPUP, sort as usize, shell::wide(&texts[1]).as_ptr());
                AppendMenuW(menu, MF_STRING, REFRESH_ID as usize, shell::wide(&texts[2]).as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                let any = !self.entries().is_empty();
                AppendMenuW(menu, if any { MF_STRING } else { MF_STRING | MF_GRAYED }, EMPTY as usize, label("Empty Recycle &Bin").as_ptr());
            }
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, ctx.hwnd, null()) as u32;
            DestroyMenu(menu);
            cmd
        };
        match cmd {
            RESTORE => self.bin_restore(ctx),
            DELETE => self.bin_delete(ctx),
            EMPTY => {
                crate::bin::empty(ctx.hwnd);
                self.bin_done(ctx, &[]);
            }
            REFRESH_ID => self.refresh(ctx),
            id if (VIEW_ID..VIEW_ID + 8).contains(&id) => return MenuAction::View(crate::grid::View::from_code((id - VIEW_ID) as u8)),
            id @ (ASC_ID | DESC_ID) => self.set_sort(ctx, self.sort_state().0, id == ASC_ID),
            id if (SORT_ID..SORT_ID + 4).contains(&id) => {
                let ascending = self.sort_state().1;
                self.set_sort(ctx, (id - SORT_ID) as usize, ascending);
            }
            _ => {}
        }
        MenuAction::None
    }

    pub fn drag_out(&mut self, ctx: &mut Ctx) {
        if self.in_bin() {
            return; // restore instead
        }
        let names = self.selected_names();
        if names.is_empty() {
            return;
        }
        if let Err(error) = shellops::drag_out(wh(ctx.hwnd), self.path(), &names) {
            ctx.log(format_args!("drag failed: {error}"));
        }
    }

    /// Folder that receives a drop at `screen`: a folder row under the cursor, or
    /// the current folder. Also returns the row to highlight.
    pub fn drop_target_at(&self, screen: POINT) -> (PathBuf, Option<usize>) {
        let mut hit: LVHITTESTINFO = unsafe { std::mem::zeroed() };
        hit.pt = screen;
        unsafe { ScreenToClient(self.list, &mut hit.pt) };
        let row = usize::try_from(send(self.list, LVM_HITTEST, 0, (&raw mut hit) as isize)).ok();
        if let Some(parent) = row.filter(|&r| self.is_up_row(r)).and_then(|_| self.parent()) {
            return (parent.to_path_buf(), Some(0));
        }
        match row.and_then(|r| self.entry_of_row(r).map(|i| (r, &self.entries()[i]))) {
            Some((r, entry)) if entry.kind() == FileKind::Dir => (self.path().join(entry.name.as_str()), Some(r)),
            _ => (self.path().to_path_buf(), None),
        }
    }

    pub fn highlight_drop(&self, row: Option<usize>) {
        let mut state: LVITEMW = unsafe { std::mem::zeroed() };
        state.stateMask = LVIS_DROPHILITED;
        send(self.list, LVM_SETITEMSTATE, usize::MAX, (&raw mut state) as isize);
        if let Some(row) = row {
            state.state = LVIS_DROPHILITED;
            send(self.list, LVM_SETITEMSTATE, row, (&raw mut state) as isize);
        }
    }

    // ── sorting and display ─────────────────────────────────────────────────

    pub fn sort_by(&mut self, ctx: &mut Ctx, column: usize) {
        let col = match column {
            1 => SortColumn::Modified,
            2 => SortColumn::Extension,
            3 => SortColumn::Size,
            _ => SortColumn::Name,
        };
        let current = self.tab().sort.clone();
        let sort = if current.0 == col {
            (col, if current.1 == SortDir::Asc { SortDir::Desc } else { SortDir::Asc })
        } else {
            // Explorer starts dates and sizes with the largest first.
            let dir = if matches!(col, SortColumn::Modified | SortColumn::Size) { SortDir::Desc } else { SortDir::Asc };
            (col, dir)
        };
        self.apply_sort(ctx, sort);
    }

    /// Header column (0 Name … 3 Size) the tab is sorted by, and whether ascending.
    pub fn sort_state(&self) -> (usize, bool) {
        let column = match self.tab().sort.0 {
            SortColumn::Modified => 1,
            SortColumn::Extension => 2,
            SortColumn::Size => 3,
            _ => 0,
        };
        (column, self.tab().sort.1 == SortDir::Asc)
    }

    /// Sort by header `column` in the given direction (Sort by menu).
    pub fn set_sort(&mut self, ctx: &mut Ctx, column: usize, ascending: bool) {
        let col = match column {
            1 => SortColumn::Modified,
            2 => SortColumn::Extension,
            3 => SortColumn::Size,
            _ => SortColumn::Name,
        };
        self.apply_sort(ctx, (col, if ascending { SortDir::Asc } else { SortDir::Desc }));
    }

    fn apply_sort(&mut self, ctx: &mut Ctx, sort: (SortColumn, SortDir)) {
        let focused = self.focused_name();
        let names: HashSet<String> = self.selected_names().into_iter().collect();
        let started = Instant::now();
        let order = ctx.settings.folder_order();
        let tab = self.tab_mut();
        tab.sort = sort;
        crate::backend::fs::list::sort_entries(&mut tab.entries, &tab.sort.0, &tab.sort.1, order);
        ctx.log(format_args!("sorted {} entries in {:.1} ms", self.entries().len(), started.elapsed().as_secs_f64() * 1000.0));
        self.update_sort_arrows();
        self.select_names(&names, focused.as_deref());
        if let Some(index) = self.focused_index() {
            send(self.list, LVM_ENSUREVISIBLE, self.row_of(index), 0);
        }
        unsafe { InvalidateRect(self.list, null(), 0) };
    }

    fn update_sort_arrows(&self) {
        let active = match self.tab().sort.0 {
            SortColumn::Modified => 1,
            SortColumn::Extension => 2,
            SortColumn::Size => 3,
            _ => 0,
        };
        for i in 0..self.column_count() {
            let mut item: HDITEMW = unsafe { std::mem::zeroed() };
            item.mask = HDI_FORMAT;
            send(self.header, HDM_GETITEMW, i, (&raw mut item) as isize);
            item.fmt &= !(HDF_SORTUP | HDF_SORTDOWN);
            if i == active {
                item.fmt |= if self.tab().sort.1 == SortDir::Asc { HDF_SORTUP } else { HDF_SORTDOWN };
            }
            send(self.header, HDM_SETITEMW, i, (&raw mut item) as isize);
        }
    }

    /// Text of one cell, appended to `out`.
    fn cell_text(&self, ctx: &mut Ctx, index: usize, column: i32, out: &mut Vec<u16>) {
        let Some(entry) = self.entries().get(index) else { return };
        match column {
            0 => out.extend(entry.name.encode_utf16()),
            1 => {
                if let Some(t) = entry.modified {
                    shell::format_time(t, out);
                }
            }
            2 => out.extend_from_slice(ctx.shell.type_name(entry)),
            3 => {
                // Folders have a size only after a drive scan (toolbar: folder sizes);
                // their totals read better as "193 GB" than in Explorer's KB.
                match entry.size() {
                    Some(bytes) if entry.kind() == FileKind::Dir => out.extend(shell::format_bytes(bytes).encode_utf16()),
                    Some(bytes) => shell::format_size(bytes, out),
                    None => {}
                }
            }
            4 => {
                // Only the bin has this column: "Original location".
                if let Some(info) = entry.recycle_info() {
                    out.extend(info.original_path.parent().unwrap_or(&info.original_path).as_os_str().to_string_lossy().encode_utf16());
                }
            }
            _ => {}
        }
    }

    /// LVN_GETDISPINFOW: text and icon for one visible cell.
    pub fn display_info(&self, ctx: &mut Ctx, info: &mut NMLVDISPINFOW) {
        let Ok(row) = usize::try_from(info.item.iItem) else { return };
        if self.is_up_row(row) {
            if info.item.mask & LVIF_IMAGE != 0 {
                let folder = ctx.shell.folder_icon();
                info.item.iImage = if self.grid.on() {
                    let grid = &self.grid as *const crate::grid::Grid as *mut crate::grid::Grid;
                    unsafe { (*grid).icon_tile(folder) }
                } else {
                    folder
                };
            }
            if info.item.mask & LVIF_TEXT != 0 && !info.item.pszText.is_null() && info.item.cchTextMax > 2 && info.item.iSubItem == 0 {
                unsafe {
                    *info.item.pszText = u16::from(b'.');
                    *info.item.pszText.add(1) = u16::from(b'.');
                    *info.item.pszText.add(2) = 0;
                }
            }
            return;
        }
        let Some(index) = self.entry_of_row(row) else { return };
        if info.item.mask & LVIF_IMAGE != 0 {
            let system = ctx.shell.icon(&self.entries()[index], self.path());
            info.item.iImage = if self.grid.on() {
                let (entry, dir) = (&self.tabs[self.active].entries[index], &self.tabs[self.active].path);
                // SAFETY of the cast: `grid` is a separate field from `tabs`.
                let grid = &self.grid as *const crate::grid::Grid as *mut crate::grid::Grid;
                unsafe { (*grid).image_for(entry, dir, system, self.index, &ctx.thumbs) }
            } else {
                system
            };
        }
        if info.item.mask & LVIF_COLUMNS != 0 && !info.item.puColumns.is_null() {
            // Detail lines of the tile views: header column indexes.
            let columns: &[u32] = match self.grid.view {
                crate::grid::View::Tiles => &[2, 3],
                crate::grid::View::Content => &[2, 1, 3],
                _ => &[],
            };
            // cColumns arrives as the buffer's capacity.
            let n = columns.len().min(info.item.cColumns as usize);
            // SAFETY: the control's buffer holds cColumns entries.
            unsafe { std::ptr::copy_nonoverlapping(columns.as_ptr(), info.item.puColumns, n) };
            info.item.cColumns = n as u32;
        }
        if info.item.mask & LVIF_TEXT == 0 || info.item.pszText.is_null() || info.item.cchTextMax <= 0 {
            return;
        }
        let mut text = std::mem::take(&mut ctx.text);
        text.clear();
        self.cell_text(ctx, index, info.item.iSubItem, &mut text);
        let n = text.len().min(info.item.cchTextMax as usize - 1);
        // SAFETY: the control's buffer holds cchTextMax units.
        unsafe {
            std::ptr::copy_nonoverlapping(text.as_ptr(), info.item.pszText, n);
            *info.item.pszText.add(n) = 0;
        }
        ctx.text = text;
    }

    /// LVN_ODFINDITEMW: type-ahead in an owner-data list.
    pub fn find_item(&self, find: &NMLVFINDITEMW) -> isize {
        if find.lvfi.flags & (LVFI_STRING | LVFI_PARTIAL) == 0 || find.lvfi.psz.is_null() {
            return -1;
        }
        // SAFETY: psz is a NUL-terminated string owned by the control.
        let needle = unsafe {
            let len = (0..).take_while(|&i| *find.lvfi.psz.add(i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(find.lvfi.psz, len)).to_lowercase()
        };
        let n = self.entries().len();
        if n == 0 {
            return -1;
        }
        let start = usize::try_from(find.iStart).ok().and_then(|r| self.entry_of_row(r)).unwrap_or(0);
        (0..n)
            .map(|k| (start + k) % n)
            .find(|&i| self.entries()[i].name.to_lowercase().starts_with(&needle))
            .map_or(-1, |i| self.row_of(i) as isize)
    }

    /// Dark mode draws whole rows itself: the dark list theme ignores custom
    /// colours for selected rows and paints them bright blue.
    pub fn custom_draw(&self, ctx: &mut Ctx, draw: &mut NMLVCUSTOMDRAW) -> isize {
        if !ctx.dark || self.grid.view != crate::grid::View::Details {
            return CDRF_DODEFAULT as isize;
        }
        match draw.nmcd.dwDrawStage {
            CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW as isize,
            CDDS_ITEMPREPAINT => {
                let row = draw.nmcd.dwItemSpec;
                if row >= self.row_count() {
                    return CDRF_DODEFAULT as isize;
                }
                let entry = self.entry_of_row(row);
                let hdc = draw.nmcd.hdc;
                let state = send(self.list, LVM_GETITEMSTATE, row, (LVIS_SELECTED | LVIS_DROPHILITED) as isize) as u32;
                let focused = unsafe { GetFocus() } == self.list;
                let background = if state & LVIS_DROPHILITED != 0 || (state & LVIS_SELECTED != 0 && focused) {
                    theme::rgb(77, 77, 77)
                } else if state & LVIS_SELECTED != 0 {
                    theme::rgb(56, 56, 56)
                } else {
                    theme::DARK.window
                };
                let mut row_rc: RECT = unsafe { std::mem::zeroed() };
                row_rc.left = LVIR_BOUNDS as i32;
                send(self.list, LVM_GETITEMRECT, row, (&raw mut row_rc) as isize);
                // SAFETY: GDI calls on the control's paint DC.
                unsafe {
                    let brush = CreateSolidBrush(background);
                    FillRect(hdc, &row_rc, brush);
                    DeleteObject(brush);
                    if background == theme::DARK.window && theme::is_windows_11() {
                        // Windows 11's list theme draws column lines only below the last
                        // row; continue them through the plain rows.
                        let line = CreateSolidBrush(theme::rgb(59, 59, 59));
                        for column in 1..=self.column_count() {
                            let mut cell: RECT = std::mem::zeroed();
                            cell.top = (column.min(self.column_count() - 1)) as i32;
                            cell.left = LVIR_BOUNDS as i32;
                            send(self.list, LVM_GETSUBITEMRECT, row, (&raw mut cell) as isize);
                            let edge = if column == self.column_count() { cell.right } else { cell.left };
                            let rc = RECT { left: edge - 1, top: row_rc.top, right: edge, bottom: row_rc.bottom };
                            FillRect(hdc, &rc, line);
                        }
                        DeleteObject(line);
                    }
                    let mut icon: RECT = std::mem::zeroed();
                    icon.left = LVIR_ICON as i32;
                    send(self.list, LVM_GETITEMRECT, row, (&raw mut icon) as isize);
                    let image = match entry {
                        Some(i) => ctx.shell.icon(&self.entries()[i], self.path()),
                        None => ctx.shell.folder_icon(),
                    };
                    let size = scale(16, 96); // system small icons are 16 px at the system DPI
                    ImageList_Draw(ctx.image_list, image, hdc, icon.left + (icon.right - icon.left - size) / 2, icon.top + (icon.bottom - icon.top - size) / 2, ILD_TRANSPARENT);
                    SetBkMode(hdc, TRANSPARENT as i32);
                    SetTextColor(hdc, theme::DARK.text);
                }
                let pad = scale(6, ctx.dpi);
                let mut text = std::mem::take(&mut ctx.text);
                for (column, (_, right)) in COLUMNS.iter().enumerate().take(self.column_count()) {
                    let mut cell: RECT = unsafe { std::mem::zeroed() };
                    if column == 0 {
                        cell.left = LVIR_LABEL as i32;
                        send(self.list, LVM_GETITEMRECT, row, (&raw mut cell) as isize);
                    } else {
                        cell.top = column as i32;
                        cell.left = LVIR_BOUNDS as i32;
                        send(self.list, LVM_GETSUBITEMRECT, row, (&raw mut cell) as isize);
                    }
                    cell.left += if column == 0 { pad / 2 } else { pad };
                    cell.right -= pad;
                    text.clear();
                    match entry {
                        Some(i) => self.cell_text(ctx, i, column as i32, &mut text),
                        None if column == 0 => text.extend("..".encode_utf16()),
                        None => {}
                    }
                    if text.is_empty() {
                        continue; // observed: DrawTextW with an empty buffer (len 0, dangling ptr) never returned
                    }
                    let align = if *right { DT_RIGHT } else { 0 };
                    // SAFETY: text and rect are valid for the call.
                    unsafe {
                        DrawTextW(hdc, text.as_ptr(), text.len() as i32, &mut cell, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | align);
                    }
                }
                ctx.text = text;
                CDRF_SKIPDEFAULT as isize
            }
            _ => CDRF_DODEFAULT as isize,
        }
    }
}
