#![windows_subsystem = "windows"]
//! Hyas: a native Win32 file manager over the Atlas core. Owner-data
//! list views ask only for the rows they show, GDI repaints only invalidated
//! rectangles, and an idle window does no work at all.
//!
//! Keys: Enter/double-click open, Backspace or Alt+Up up, Alt+Left/Right or
//! mouse buttons 4/5 back/forward, F5 refresh, Ctrl+L / Alt+D / F4 address bar,
//! Tab switches between address bar and list. Files: Ctrl+C/X/V, Del (Shift+Del
//! permanently), F2 rename, Ctrl+Shift+N new folder, Ctrl+A select all,
//! Ctrl+Z undo the last of those (also the toolbar's Restore button),
//! Alt+Enter properties, right-click / Shift+F10 / menu key for the shell menu.
//! Layout: Ctrl+T / Ctrl+W new / close tab, Ctrl+Tab / Ctrl+Shift+Tab and
//! Ctrl+1..9 switch tabs, Ctrl+Shift+S / toolbar: another pane (up to 4), Ctrl+Shift+W close pane
//! (closing its last tab does too), F6 / Shift+F6 next / previous pane; middle-click a
//! folder (list or sidebar) opens it in a new tab. F1 / system menu: About.
//! `HYAS_LOG=1` prints timings, `HYAS_THEME=dark|light` overrides the theme,
//! `HYAS_CONFIG_DIR` relocates the settings.

mod backend;
mod model;
mod winspace;
mod about;
mod bin;
mod crumbs;
mod dropin;
mod grid;
mod options;
mod pane;
mod reentry;
mod preview;
mod session;
mod settings;
mod sizes;
mod shell;
mod shellops;
mod sidebar;
mod tabs;
mod text;
mod theme;
mod thumbs;
mod toolbar;
mod tr;
mod undo;

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;

use pane::{Nav, Pane, COLUMNS};
use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, SetProcessDpiAwarenessContext, SystemParametersInfoForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const WM_LISTED: u32 = WM_APP + 1;
/// A Recycle Bin restore / delete finished (wParam = pane, lParam = Box<Vec<String>> failures).
pub const WM_BINDONE: u32 = WM_APP + 11;
/// A copy / move / delete on its worker finished (lParam = Box<shellops::FileOpDone>).
pub const WM_FILEOP: u32 = WM_APP + 13;
/// A folder watcher saw a change (wParam = pane); coalesced by a per-pane timer.
const WM_FSCHANGE: u32 = WM_APP + 2;
/// Sidebar sections collected (lParam = Box<Vec<Section>>).
const WM_SIDEBAR: u32 = WM_APP + 3;
const TIMER_REFRESH: usize = 1; // + pane index
/// A thumbnail finished (lParam = Box<thumbs::Thumb>).
const WM_THUMB: u32 = WM_APP + 4;
/// Subfolders for an expanded sidebar folder (lParam = Box<sidebar::Kids>).
pub const WM_TREEKIDS: u32 = WM_APP + 6;
/// A drive scan ended (lParam = Box<(PathBuf, io::Result<sizes::Sizes>)>).
const WM_SIZES: u32 = WM_APP + 10;
/// Status-bar progress while a drive scan runs.
const TIMER_SIZES: usize = 30;
/// Files dropped on a pane (wParam = pane, lParam = Box<Dropped>).
const WM_DROPPED: u32 = WM_APP + 7;
/// Folder totals recounted after a file operation (lParam = Box<Vec<sizes::Recount>>).
const WM_RECOUNT: u32 = WM_APP + 14;
/// The shell saw a change inside a watched read-only subfolder (see `watch_icons`).
const WM_ICONWATCH: u32 = WM_APP + 15;
type Dropped = (Vec<PathBuf>, PathBuf, bool);
/// Debounce for the preview after the focused row changes.
const TIMER_PREVIEW: usize = 10;

/// Layout in 96-dpi units.
const GAP: i32 = 4;
const STRIP: i32 = 32;
const ADDRESS: i32 = 26;
const PAD: i32 = 6;
const STATUS: i32 = 24;

pub struct Listed {
    pub pane: usize,
    pub generation: u64,
    pub entries: Result<Vec<crate::model::file_entry::FileEntry>, String>,
    pub complete: bool,
    /// Subfolder search results rather than a folder listing.
    pub search: bool,
}

/// State shared by all panes.
pub struct Ctx {
    pub hwnd: HWND,
    pub tx: Sender<Listed>,
    pub shell: shell::Shell,
    pub text: Vec<u16>,
    pub log: bool,
    pub started: Instant,
    pub dpi: u32,
    pub dark: bool,
    pub font: HFONT,
    pub image_list: HIMAGELIST,
    pub status_dirty: bool,
    pub title_dirty: bool,
    pub thumbs: std::sync::mpsc::Sender<thumbs::Request>,
    /// Pinned Quick access folders, in order.
    pub quick: Vec<PathBuf>,
    pub quick_dirty: bool,
    pub history: undo::History,
    pub settings: settings::Settings,
    /// Folder totals per drive root (toolbar: folder sizes).
    pub sizes: std::collections::HashMap<PathBuf, std::sync::Arc<sizes::Sizes>>,
    /// Drives already scanned automatically this session (a stopped or failed
    /// scan is not restarted; the toolbar button still rescans).
    pub auto_sized: std::collections::HashSet<PathBuf>,
    /// The drive scan running now: its root, stop flag and item count.
    /// Cancels the running recount of the shown folder (a newer one replaces it).
    pub recount_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// Shell registration for desktop.ini changes, and the folders it covers.
    pub icon_notify: u32,
    pub icon_dirs: Vec<PathBuf>,
    pub sizing: Option<(PathBuf, std::sync::Arc<std::sync::atomic::AtomicBool>, std::sync::Arc<std::sync::atomic::AtomicU64>)>,
    /// `hyas.log` in the settings folder while logging is on.
    pub log_file: Option<std::fs::File>,
    /// Keep last: fields drop in order, and dropping the runtime waits for its
    /// blocking tasks.
    pub rt: tokio::runtime::Runtime,
}

impl Ctx {
    pub fn toggle_quick(&mut self, path: PathBuf) {
        if let Some(i) = self.quick.iter().position(|p| *p == path) {
            self.quick.remove(i);
        } else {
            self.quick.push(path);
        }
        self.quick_dirty = true;
    }

    pub fn log(&self, what: std::fmt::Arguments) {
        if self.log {
            let line = format!("[hyas] {:>8.1} ms  {what}", self.started.elapsed().as_secs_f64() * 1000.0);
            eprintln!("{line}");
            if let Some(mut file) = self.log_file.as_ref() {
                use std::io::Write;
                let _ = writeln!(file, "{line}");
            }
        }
    }

    /// Open (append) or close `hyas.log` to match the settings.
    #[allow(clippy::disallowed_methods)] // reason: creates the settings folder once, if missing
    pub fn sync_log(&mut self) {
        self.log = self.settings.logging();
        self.log_file = if self.settings.log {
            let dir = settings::folder();
            let _ = std::fs::create_dir_all(&dir);
            std::fs::OpenOptions::new().create(true).append(true).open(dir.join("hyas.log")).ok()
        } else {
            None
        };
    }
}

#[derive(Clone, Copy)]
enum Splitter {
    Sidebar,
    /// Between the shown panes at columns `k` and `k + 1`.
    Panes(usize),
    Preview,
}

/// Panes side by side at most.
const MAX_PANES: usize = 4;

pub struct App {
    rx: Receiver<Listed>,
    /// Every pane ever opened; closed ones keep their controls (hidden) for reuse,
    /// so a pane's index stays valid for messages already in flight.
    pub panes: Vec<Pane>,
    pub active_pane: usize,
    /// Shown panes, left to right, and their share of the pane area (sums to 1).
    pub shown: Vec<usize>,
    widths: Vec<f32>,
    side: sidebar::Sidebar,
    /// Recycle Bin strip pinned under the sidebar.
    bin: HWND,
    sidebar_width: i32, // 96-dpi units
    drag: Option<Splitter>,
    field_brush: HBRUSH,
    window_brush: HBRUSH,
    pub preview: preview::Preview,
    /// Last, so panes (watchers) are gone before the runtime shuts down.
    pub ctx: Ctx,
}

/// windows-sys handle to a `windows` crate handle.
pub fn wh(h: HWND) -> windows::Win32::Foundation::HWND {
    windows::Win32::Foundation::HWND(h)
}

// ── access to the app from window procedures ────────────────────────────────
//
// Win32 re-enters window procedures from inside calls that run a message loop
// of their own (message boxes, menus, dialogs, drag & drop, ...). A handler
// that changes state therefore never gets the app while another handler
// further up the stack has it: its work is queued and runs right after that
// handler returns. This keeps the state from changing under a handler (stale
// indexes, vectors reallocated under a reference) and keeps two `&mut App`
// from existing at once.

thread_local! {
    /// One handler at a time gets the app exclusively; see `reentry::Gate`.
    static GATE: reentry::Gate<App> = const { reentry::Gate::new() };
}

/// App work, e.g. deferred until the handler holding the app returns.
type Work = Box<dyn FnOnce(&mut App)>;

fn app_ptr(hwnd: HWND) -> *mut App {
    // SAFETY: GWLP_USERDATA of the main window holds the Box<App> pointer (or 0).
    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App }
}

/// Change state: now, or, when re-entered from a modal loop, right after the
/// handler that holds the app returns.
pub fn with_app(hwnd: HWND, f: impl FnOnce(&mut App) + 'static) {
    // SAFETY: the main window's app pointer; the gate keeps references exclusive.
    GATE.with(|gate| unsafe { gate.run_or_queue(app_ptr(hwnd), f) });
}

/// For handlers that must act now or not at all (mouse drags, timers that
/// fire again): None while another handler holds the app.
pub fn app_now<R>(hwnd: HWND, f: impl FnOnce(&mut App) -> R) -> Option<R> {
    // SAFETY: as for `with_app`.
    GATE.with(|gate| unsafe { gate.run(app_ptr(hwnd), f) })
}

/// Read-only view for painting, cursors and colours; allowed while the app is
/// held (a modal loop repaints our windows). Must not be used to change state.
pub fn app_ref<'a>(hwnd: HWND) -> Option<&'a App> {
    // SAFETY: shared reads only; the holder does not change state while the
    // modal call that led here runs.
    unsafe { app_ptr(hwnd).as_ref() }
}

/// The list view's row callbacks (display text/icon, custom draw, type-ahead)
/// must answer at once, also while a modal loop runs; they only fill display
/// caches (icon/type-name cache, text buffer). The one deliberate exception.
#[allow(clippy::mut_from_ref, clippy::not_unsafe_ptr_arg_deref)] // reason: see above; list-view display callbacks only
pub fn app_reentrant<'a>(hwnd: HWND) -> Option<&'a mut App> {
    // SAFETY: as above; callers touch display caches only.
    unsafe { app_ptr(hwnd).as_mut() }
}

pub fn scale(v: i32, dpi: u32) -> i32 {
    v * dpi as i32 / 96
}

#[allow(clippy::not_unsafe_ptr_arg_deref)] // reason: SendMessage itself validates the window handle
pub fn send(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    // SAFETY: plain message send to a window we own.
    unsafe { SendMessageW(hwnd, msg, w, l) }
}

impl App {
    pub fn pane_ctx(&mut self, i: usize) -> (&mut Pane, &mut Ctx) {
        (&mut self.panes[i], &mut self.ctx)
    }

    fn active(&mut self) -> (&mut Pane, &mut Ctx) {
        self.pane_ctx(self.active_pane)
    }

    fn pane_of_list(&self, hwnd: HWND) -> Option<usize> {
        self.panes.iter().position(|p| p.list == hwnd)
    }

    pub fn activate_pane(&mut self, i: usize) {
        if i == self.active_pane || i >= self.panes.len() {
            return;
        }
        self.active_pane = i;
        for p in &self.panes {
            unsafe { InvalidateRect(p.strip, null(), 0) };
        }
        self.ctx.status_dirty = true;
        self.ctx.title_dirty = true;
        if self.preview.on {
            unsafe { SetTimer(self.ctx.hwnd, TIMER_PREVIEW, 120, None) };
        }
    }

    pub fn new_tab(&mut self, i: usize) {
        let p = &self.panes[i];
        // A tab still on its first listing (quick clicks on +) has no folder yet: use the one it is opening.
        let path = match (&p.pending, p.path()) {
            (Some((pending, ..)), current) if current.as_os_str().is_empty() => pending.clone(),
            (_, current) => current.to_path_buf(),
        };
        let (p, ctx) = self.pane_ctx(i);
        p.open_tab(ctx, path);
    }

    /// Repaint the status bar / title if something marked them dirty.
    pub fn after_change(&mut self) {
        if std::mem::take(&mut self.ctx.quick_dirty) {
            sidebar::collect_async(self.ctx.hwnd, WM_SIDEBAR, self.ctx.quick.clone(), false, self.ctx.settings.show_empty_drives);
        }
        let split = u16::from(self.shown.len() < MAX_PANES) << toolbar::Tool::Split as u16;
        for p in &mut self.panes {
            let bits = p.tool_bits(&self.ctx) | if p.tabs.is_empty() { 0 } else { split };
            if bits != p.tool_state {
                p.tool_state = bits;
                unsafe { InvalidateRect(p.tools, null(), 0) };
            }
        }
        // The tree follows the active pane's folder.
        let p = &self.panes[self.active_pane];
        if !p.tabs.is_empty() {
            self.side.reveal(p.path());
        }
        // Option: folder sizes of SSD drives without the button, for every
        // shown pane (the active one first), one drive at a time.
        if self.ctx.settings.auto_sizes && self.ctx.sizing.is_none() {
            let order = std::iter::once(self.active_pane).chain(self.shown.iter().copied());
            let next = order.filter(|&i| !self.panes[i].tabs.is_empty()).find_map(|i| {
                let root = sizes::drive_root(self.panes[i].path())?;
                (!self.ctx.auto_sized.contains(&root)).then_some((i, root))
            });
            if let Some((i, root)) = next {
                self.ctx.auto_sized.insert(root.clone());
                if !self.ctx.sizes.contains_key(&root) && sizes::is_ssd(&root) {
                    self.ctx.log(format_args!("sizes: scanning {} automatically", root.display()));
                    self.scan_sizes(i);
                }
            }
        }
        if std::mem::take(&mut self.ctx.status_dirty) {
            let rc = self.status_rect();
            unsafe { InvalidateRect(self.ctx.hwnd, &rc, 0) };
        }
        if std::mem::take(&mut self.ctx.title_dirty) {
            let p = &self.panes[self.active_pane];
            let name = p.tabs.get(p.active).map(pane::Tab::title).unwrap_or_default();
            let title = shell::wide(&format!("{name} - Hyas"));
            unsafe { SetWindowTextW(self.ctx.hwnd, title.as_ptr()) };
        }
    }

    /// A toolbar button of pane `i` was clicked.
    pub fn tool_click(&mut self, i: usize, tool: toolbar::Tool) {
        use toolbar::Tool;
        self.activate_pane(i);
        unsafe { SetFocus(self.panes[i].list) };
        let shift = unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0;
        if tool == Tool::Restore {
            self.undo();
            self.after_change();
            return;
        }
        if tool == Tool::Split {
            self.add_pane();
            self.after_change();
            return;
        }
        let (p, ctx) = self.pane_ctx(i);
        match tool {
            Tool::Back => p.go_back(ctx),
            Tool::Forward => p.go_forward(ctx),
            Tool::Up => p.go_up(ctx),
            Tool::Refresh => {
                self.user_refresh(i);
                self.after_change();
                return;
            }
            Tool::Cut => p.verb(ctx, c"cut", false, false),
            Tool::Copy => p.verb(ctx, c"copy", false, false),
            Tool::Paste => p.paste(ctx),
            Tool::MoveTo => p.send_to_folder(ctx, true),
            Tool::CopyTo => p.send_to_folder(ctx, false),
            Tool::Restore | Tool::Split => {}
            Tool::Delete => p.delete(ctx, shift),
            Tool::Properties => p.verb(ctx, c"properties", false, true),
            Tool::Options => {
                self.options();
                return;
            }
            Tool::Sizes => {
                self.scan_sizes(i);
                return;
            }
        }
        self.after_change();
    }

    /// A copy / move / delete finished on its worker: record it for undo.
    fn file_op_done(&mut self, done: shellops::FileOpDone) {
        use shellops::Op;
        if let Some(error) = &done.error {
            self.ctx.log(format_args!("file operation failed: {error}"));
        }
        if done.clear_clipboard && !done.done.is_empty() {
            shellops::clear_clipboard(wh(self.ctx.hwnd));
        }
        self.changed_folders(&done);
        match done.op {
            Op::Recycle => self.ctx.history.push(undo::Undo::Recycled(done.done)),
            Op::Move => self.ctx.history.push(undo::Undo::Moved(done.done)),
            Op::Copy => self.ctx.history.push(undo::Undo::Copied(done.done.into_iter().map(|(_, now)| now).collect())),
            Op::Delete => {}
        }
        // Folders without a watcher (network shares) still show the result.
        for i in 0..self.panes.len() {
            if !self.panes[i].tabs.is_empty() && self.panes[i].watcher.is_none() && !self.panes[i].in_bin() {
                let (p, ctx) = self.pane_ctx(i);
                p.refresh(ctx);
            }
        }
    }

    /// The folders a finished operation emptied or filled: re-read their tree
    /// items and recount their sizes (moved-in folders are walked).
    fn changed_folders(&mut self, done: &shellops::FileOpDone) {
        use shellops::Op;
        let (mut dirs, mut fresh): (Vec<PathBuf>, Vec<PathBuf>) = (Vec::new(), Vec::new());
        for (source, result) in &done.done {
            if !matches!(done.op, Op::Copy) {
                dirs.extend(source.parent().map(Path::to_path_buf));
            }
            if matches!(done.op, Op::Copy | Op::Move) {
                dirs.extend(result.parent().map(Path::to_path_buf));
                fresh.push(result.clone());
            }
        }
        dirs.sort_by_key(|d| d.to_string_lossy().to_lowercase());
        dirs.dedup_by_key(|d| d.to_string_lossy().to_lowercase());
        for dir in &dirs {
            self.side.refresh(dir);
        }
        self.recount(dirs, fresh, false, std::sync::Arc::default());
    }

    /// Refresh button / F5: re-list, and also re-read the tree item and
    /// recount the folder from disk (changes made outside Hyas).
    fn user_refresh(&mut self, i: usize) {
        let (p, ctx) = self.pane_ctx(i);
        p.refresh(ctx);
        let path = self.panes[i].path().to_path_buf();
        self.folder_shown(path);
    }

    /// The user opened (or refreshed) `dir`: its tree item and size total may
    /// be out of date if it changed outside Hyas. Every subfolder is walked
    /// again; opening another folder cancels the walk.
    /// Watch the read-only subfolders of the shown folders: only those can carry
    /// a desktop.ini icon, and a change inside them is invisible to the pane watcher.
    fn watch_icons(&mut self, hwnd: HWND) {
        let dirs: Vec<PathBuf> = self
            .shown
            .iter()
            .flat_map(|&i| self.panes[i].entries().iter())
            .filter(|e| e.kind() == model::file_entry::FileKind::Dir && e.is_readonly())
            .map(model::file_entry::FileEntry::path)
            .collect();
        if dirs != self.ctx.icon_dirs {
            self.ctx.icon_notify = shell::watch_folders(hwnd, WM_ICONWATCH, &dirs, self.ctx.icon_notify);
            self.ctx.icon_dirs = dirs;
        }
    }

    fn folder_shown(&mut self, dir: PathBuf) {
        self.side.refresh(&dir);
        let cancel = std::sync::Arc::<std::sync::atomic::AtomicBool>::default();
        if let Some(old) = self.ctx.recount_cancel.replace(cancel.clone()) {
            old.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.recount(vec![dir], Vec::new(), true, cancel);
    }

    /// Recount `dirs` on a worker (see `sizes::recount`); results arrive as WM_RECOUNT.
    fn recount(&self, dirs: Vec<PathBuf>, fresh: Vec<PathBuf>, all: bool, cancel: std::sync::Arc<std::sync::atomic::AtomicBool>) {
        let jobs: Vec<(PathBuf, std::sync::Arc<sizes::Sizes>)> =
            dirs.into_iter().filter_map(|d| sizes::drive_root(&d).and_then(|r| self.ctx.sizes.get(&r).cloned()).map(|s| (d, s))).collect();
        if jobs.is_empty() {
            return;
        }
        let main = self.ctx.hwnd as isize;
        std::thread::Builder::new()
            .name("hyas-recount".into())
            .spawn(move || {
                let updates: Vec<sizes::Recount> = jobs.iter().filter_map(|(dir, sizes)| sizes::recount(dir, &fresh, sizes, all, &cancel)).collect();
                drop(jobs); // the UI thread can then update the totals in place
                let boxed = Box::into_raw(Box::new(updates));
                // SAFETY: on failure the box is ours again.
                unsafe {
                    if PostMessageW(main as HWND, WM_RECOUNT, 0, boxed as isize) == 0 {
                        drop(Box::from_raw(boxed));
                    }
                }
            })
            .ok();
    }

    /// Undo the last recorded operation (Restore button, Ctrl+Z).
    pub fn undo(&mut self) {
        let undone = self.ctx.history.last().map(undo::Undo::reverse);
        let result = self.ctx.history.undo(wh(self.ctx.hwnd));
        if let Some(done) = undone {
            self.changed_folders(&done);
        }
        if let Err(message) = result {
            let text = shell::wide(&tr::f("Could not undo the last operation.\n\n{}", &[&message]));
            unsafe { MessageBoxW(self.ctx.hwnd, text.as_ptr(), w!("Hyas"), MB_ICONWARNING) };
        }
        // Folders without a watcher (e.g. network shares) still show the result.
        for i in 0..self.panes.len() {
            if !self.panes[i].tabs.is_empty() && self.panes[i].watcher.is_none() {
                let (p, ctx) = self.pane_ctx(i);
                p.refresh(ctx);
            }
        }
    }

    fn column_of(&self, pane: usize) -> Option<usize> {
        self.shown.iter().position(|&s| s == pane)
    }

    /// Create pane controls (index = `panes.len()`) styled like the first pane.
    fn spawn_pane(&mut self) -> usize {
        let index = self.panes.len();
        let ctx = &self.ctx;
        // SAFETY: child creation on our own window.
        let p = unsafe { make_pane(ctx.hwnd, index, ctx.dpi, ctx.image_list) };
        for child in [p.address, p.search, p.list] {
            send(child, WM_SETFONT, ctx.font as usize, 0);
        }
        theme_pane(&p, ctx.dark);
        for c in 0..COLUMNS.len() {
            send(p.list, LVM_SETCOLUMNWIDTH, c, send(self.panes[0].list, LVM_GETCOLUMNWIDTH, c, 0));
        }
        self.panes.push(p);
        let view = self.panes[0].grid.view;
        if view != grid::View::Details {
            self.panes[index].set_view(view, self.ctx.dpi);
        }
        index
    }

    /// Split: a new pane right of the active one, on the same folder; all panes
    /// get equal widths.
    fn add_pane(&mut self) {
        if self.shown.len() >= MAX_PANES {
            return;
        }
        let i = (0..self.panes.len()).find(|i| !self.shown.contains(i)).unwrap_or_else(|| self.spawn_pane());
        let at = self.column_of(self.active_pane).unwrap_or(0);
        self.shown.insert(at + 1, i);
        self.widths = vec![1.0 / self.shown.len() as f32; self.shown.len()];
        let path = self.panes[self.active_pane].path().to_path_buf();
        let (p, ctx) = self.pane_ctx(i);
        p.open_tab(ctx, path);
        self.focus_pane(i);
        self.layout();
    }

    /// Close pane `i` (not the last one); the rest share the width evenly.
    fn close_pane(&mut self, i: usize) {
        let Some(at) = self.column_of(i) else { return };
        if self.shown.len() == 1 {
            return;
        }
        self.shown.remove(at);
        let n = self.shown.len();
        self.widths = vec![1.0 / n as f32; n];
        let next = at.saturating_sub(1);
        self.panes[i].close_all();
        self.focus_pane(self.shown[next]);
        self.layout();
    }

    fn focus_pane(&mut self, i: usize) {
        self.activate_pane(i);
        unsafe { SetFocus(self.panes[i].list) };
    }

    /// Close a tab; closing the only tab closes the pane (when others remain).
    pub fn close_tab(&mut self, i: usize, tab: usize) {
        if self.panes[i].tabs.len() == 1 {
            self.close_pane(i);
        } else {
            let (p, ctx) = self.pane_ctx(i);
            p.close_tab(ctx, tab);
        }
    }

    fn set_view(&mut self, view: grid::View) {
        let dpi = self.ctx.dpi;
        for p in &mut self.panes {
            p.set_view(view, dpi);
        }
    }

    fn toggle_preview(&mut self) {
        self.preview.on = !self.preview.on;
        if self.preview.on {
            self.update_preview();
        } else {
            self.preview.clear();
        }
        self.layout();
    }

    /// Show the focused row of the active pane in the preview.
    fn update_preview(&mut self) {
        if !self.preview.on {
            return;
        }
        let p = &self.panes[self.active_pane];
        let target = p.focused_index().and_then(|i| p.entries().get(i)).map(|e| {
            (p.path().join(e.name.as_str()), e.kind() == crate::model::file_entry::FileKind::Dir)
        });
        let is_dir = target.as_ref().is_some_and(|t| t.1);
        if self.preview.show(target.map(|t| t.0), is_dir) {
            if let Some(path) = self.preview.path.clone() {
                let size = scale(self.preview.width.max(160), self.ctx.dpi);
                let _ = self.ctx.thumbs.send(thumbs::Request { tag: self.preview.generation, kind: 0, path, size, thumb_only: false });
            }
        }
    }

    fn client(&self) -> RECT {
        let mut rc: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(self.ctx.hwnd, &mut rc) };
        rc
    }

    fn status_rect(&self) -> RECT {
        let rc = self.client();
        RECT { top: rc.bottom - scale(STATUS, self.ctx.dpi), ..rc }
    }

    /// Preview column (when shown) at the right edge.
    fn preview_rect(&self) -> Option<RECT> {
        if !self.preview.on {
            return None;
        }
        let dpi = self.ctx.dpi;
        let rc = self.client();
        let width = scale(self.preview.width, dpi).clamp(scale(160, dpi), (rc.right / 2).max(scale(160, dpi)));
        Some(RECT { left: rc.right - width, top: 0, right: rc.right, bottom: rc.bottom - scale(STATUS, dpi) })
    }

    /// Pane area: (sidebar right edge, rects of the shown panes left to right).
    fn regions(&self) -> (i32, Vec<RECT>) {
        let dpi = self.ctx.dpi;
        let rc = self.client();
        let bottom = rc.bottom - scale(STATUS, dpi);
        let side = scale(self.sidebar_width, dpi).clamp(0, rc.right / 2);
        let left = side + scale(GAP, dpi);
        let right = self.preview_rect().map_or(rc.right, |p| p.left - scale(GAP, dpi));
        let gap = scale(GAP, dpi);
        let avail = (right - left - gap * (self.shown.len() as i32 - 1)).max(0) as f32;
        let mut x = 0.0;
        let panes = self
            .widths
            .iter()
            .enumerate()
            .map(|(k, w)| {
                let l = left + x as i32 + gap * k as i32;
                x += w * avail;
                RECT { left: l, top: 0, right: if k + 1 == self.widths.len() { right } else { left + x as i32 + gap * k as i32 }, bottom }
            })
            .collect();
        (side, panes)
    }

    /// Drag the boundary right of column `k` to `x`; both neighbours keep 150 px.
    fn drag_panes(&mut self, k: usize, x: i32) {
        let (_, panes) = self.regions();
        let (a, b) = (&panes[k], &panes[k + 1]);
        let pair = (b.right - a.left - scale(GAP, self.ctx.dpi)) as f32;
        let min = scale(150, self.ctx.dpi) as f32;
        if pair <= 2.0 * min {
            return;
        }
        let share = ((x - a.left) as f32).clamp(min, pair - min) / pair;
        let total = self.widths[k] + self.widths[k + 1];
        self.widths[k] = total * share;
        self.widths[k + 1] = total - self.widths[k];
        self.layout();
    }

    fn splitter_at(&self, x: i32) -> Option<Splitter> {
        let (side, panes) = self.regions();
        if x >= side && x < panes[0].left {
            return Some(Splitter::Sidebar);
        }
        if let Some(k) = panes.windows(2).position(|w| x >= w[0].right && x < w[1].left) {
            return Some(Splitter::Panes(k));
        }
        if let Some(p) = self.preview_rect() {
            let last = panes.last().map_or(0, |r| r.right);
            if x >= last && x < p.left {
                return Some(Splitter::Preview);
            }
        }
        None
    }

    fn layout(&self) {
        let dpi = self.ctx.dpi;
        let (side, rects) = self.regions();
        let bottom = self.status_rect().top;
        // Move without copying the old pixels along (that is what smears).
        let place = |h: HWND, x: i32, y: i32, w: i32, ht: i32| unsafe {
            SetWindowPos(h, null_mut(), x, y, w, ht, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS);
        };
        // SAFETY: plain geometry calls on our own windows.
        unsafe {
            let bin_h = scale(bin::HEIGHT, dpi).min(bottom);
            place(self.side.tree, 0, 0, side, bottom - bin_h);
            place(self.bin, 0, bottom - bin_h, side, bin_h);
            match self.preview_rect() {
                Some(p) => {
                    place(self.preview.host, p.left, p.top, p.right - p.left, p.bottom - p.top);
                    ShowWindow(self.preview.host, SW_SHOW);
                }
                None => {
                    ShowWindow(self.preview.host, SW_HIDE);
                }
            }
            for (i, p) in self.panes.iter().enumerate() {
                let column = self.column_of(i);
                for (h, on) in [(p.strip, true), (p.address, p.editing), (p.crumbs, !p.editing), (p.search, true), (p.tools, true), (p.list, true)] {
                    ShowWindow(h, if column.is_some() && on { SW_SHOW } else { SW_HIDE });
                }
                let Some(r) = column.map(|k| &rects[k]) else { continue };
                let strip = scale(STRIP, dpi);
                let pad = scale(PAD, dpi);
                let address = scale(ADDRESS, dpi);
                place(p.strip, r.left, r.top, r.right - r.left, strip);
                let inner = r.right - r.left - 3 * pad;
                let search_w = (inner * 3 / 10).clamp(scale(120, dpi).min(inner / 2), scale(360, dpi));
                place(p.address, r.left + pad, strip + pad, inner - search_w, address);
                place(p.crumbs, r.left + pad, strip + pad, inner - search_w, address);
                place(p.search, r.right - pad - search_w, strip + pad, search_w, address);
                let tools_y = strip + pad + address + scale(2, dpi);
                let icon = self.ctx.settings.toolbar_icons.px();
                let tools_h = scale(toolbar::height(icon), dpi);
                place(p.tools, r.left + pad, tools_y, r.right - r.left - 2 * pad, tools_h);
                toolbar::sync_tips(p.tools, p.tips, dpi, icon, r.right - r.left - 2 * pad, tools_h);
                let top = tools_y + tools_h + scale(2, dpi);
                place(p.list, r.left, top, r.right - r.left, (r.bottom - top).max(0));
                if p.grid.view == grid::View::Content {
                    p.fit_tiles(dpi);
                }
            }
            // Paint now: during a drag or live resize, input keeps WM_PAINT waiting
            // (low priority) until the mouse stops, and the moved controls smear.
            RedrawWindow(self.ctx.hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW);
        }
    }

    unsafe fn paint(&self) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(self.ctx.hwnd, &mut ps);
        let rc = self.status_rect();
        let (bg, fg) = if self.ctx.dark { (theme::rgb(18, 18, 18), theme::rgb(170, 170, 170)) } else { (theme::rgb(232, 232, 232), theme::rgb(70, 70, 70)) };
        let brush = CreateSolidBrush(bg);
        FillRect(hdc, &rc, brush);
        // Splitter gaps share the strip colour so panes read as separate.
        let (side, panes) = self.regions();
        let preview_gap = self.preview_rect().map(|p| RECT { left: panes.last().map_or(0, |r| r.right), right: p.left, top: 0, bottom: rc.top });
        for gap in std::iter::once(RECT { left: side, right: panes[0].left, top: 0, bottom: rc.top })
            .chain(panes.windows(2).map(|w| RECT { left: w[0].right, right: w[1].left, top: 0, bottom: rc.top }))
            .chain(preview_gap)
        {
            FillRect(hdc, &gap, brush);
        }
        DeleteObject(brush);
        let old = SelectObject(hdc, self.ctx.font);
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, fg);
        let p = &self.panes[self.active_pane];
        let (count, selected, bytes) = p.status();
        let mut left = match p.searching {
            Some((_, true)) => tr::t("Searching subfolders...").to_owned(),
            Some((_, false)) => tr::f("{} found in subfolders", &[&count]),
            None => tr::f("{} items", &[&count]),
        };
        if selected > 0 {
            left.push_str(&format!("    {}", tr::f("{} selected", &[&selected])));
            if bytes > 0 {
                left.push_str(&format!("  ({})", shell::format_bytes(bytes)));
            }
        }
        let right = match &self.ctx.sizing {
            Some((root, _, count)) => tr::f("Folder sizes of {}: {} items...", &[&root.display(), &count.load(std::sync::atomic::Ordering::Relaxed)]),
            None => p.space.map(|(free, total)| tr::f("{} free of {}", &[&shell::format_bytes(free), &shell::format_bytes(total)])).unwrap_or_default(),
        };
        let pad = scale(10, self.ctx.dpi);
        let mut text_rc = RECT { left: rc.left + pad, right: rc.right - pad, ..rc };
        for (s, flags) in [(left, DT_LEFT), (right, DT_RIGHT)] {
            let w: Vec<u16> = s.encode_utf16().collect();
            if w.is_empty() {
                continue; // observed: DrawTextW with an empty buffer (len 0, dangling ptr) never returned
            }
            DrawTextW(hdc, w.as_ptr(), w.len() as i32, &mut text_rc, flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        }
        SelectObject(hdc, old);
        EndPaint(self.ctx.hwnd, &ps);
    }

    fn apply_font(&mut self) {
        // SAFETY: ICONMETRICSW is sized; the old font is freed after its users switched.
        unsafe {
            let mut metrics: ICONMETRICSW = std::mem::zeroed();
            metrics.cbSize = size_of::<ICONMETRICSW>() as u32;
            SystemParametersInfoForDpi(SPI_GETICONMETRICS, metrics.cbSize, (&raw mut metrics).cast(), 0, self.ctx.dpi);
            let font = CreateFontIndirectW(&metrics.lfFont);
            for p in &self.panes {
                for child in [p.address, p.search, p.list] {
                    SendMessageW(child, WM_SETFONT, font as usize, 1);
                }
                InvalidateRect(p.strip, null(), 0);
            }
            SendMessageW(self.side.tree, WM_SETFONT, font as usize, 1);
            if !self.ctx.font.is_null() {
                DeleteObject(self.ctx.font);
            }
            self.ctx.font = font;
        }
    }

    /// Folder sizes for the active pane's drive, scanned in the background; a
    /// second click while it runs stops it.
    fn scan_sizes(&mut self, i: usize) {
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        use std::sync::Arc;
        if let Some((_, stop, _)) = &self.ctx.sizing {
            stop.store(true, Ordering::Relaxed);
            return;
        }
        let Some(root) = sizes::drive_root(self.panes[i].path()) else { return };
        let (stop, count) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
        self.ctx.sizing = Some((root.clone(), stop.clone(), count.clone()));
        let hwnd = self.ctx.hwnd as isize;
        std::thread::Builder::new()
            .name("hyas-sizes".into())
            .spawn(move || {
                let result = sizes::scan(&root, &stop, &count);
                let boxed = Box::into_raw(Box::new((root, result)));
                // SAFETY: the receiver frees the box; a failed post frees it here.
                unsafe {
                    if PostMessageW(hwnd as HWND, WM_SIZES, 0, boxed as isize) == 0 {
                        drop(Box::from_raw(boxed));
                    }
                }
            })
            .ok();
        unsafe { SetTimer(self.ctx.hwnd, TIMER_SIZES, 250, None) };
        self.ctx.status_dirty = true;
    }

    /// Options dialog: on OK apply what changed and save.
    fn options(&mut self) {
        let old = self.ctx.settings.clone();
        let Some(new) = options::show(self.ctx.hwnd, &old, self.ctx.font, self.ctx.dpi, self.ctx.dark) else { return };
        if new == old {
            return;
        }
        if let Err(error) = settings::save(&new) {
            let text = shell::wide(&format!("{}\n\n{error}", settings::folder().join("settings.json").display()));
            unsafe { MessageBoxW(self.ctx.hwnd, text.as_ptr(), w!("Hyas"), MB_ICONWARNING) };
        }
        self.ctx.settings = new.clone();
        self.ctx.sync_log();
        if new.lang() != old.lang() {
            tr::set(new.lang());
            self.relabel();
        }
        let dark = new.dark();
        if dark != self.ctx.dark {
            self.set_dark(dark);
        }
        if new.show_empty_drives != old.show_empty_drives && new.lang() == old.lang() {
            // (a language change already re-collects the sidebar)
            sidebar::collect_async(self.ctx.hwnd, WM_SIDEBAR, self.ctx.quick.clone(), false, new.show_empty_drives);
        }
        if new.toolbar_icons != old.toolbar_icons {
            self.layout();
        }
        if new.show_hidden != old.show_hidden || new.folders != old.folders {
            for i in 0..self.panes.len() {
                if !self.panes[i].tabs.is_empty() {
                    let (p, ctx) = self.pane_ctx(i);
                    p.refresh(ctx);
                }
            }
        }
        self.after_change();
    }

    /// Light/dark at runtime (options, or Windows' own switch).
    fn set_dark(&mut self, dark: bool) {
        self.ctx.dark = dark;
        theme::init_app(dark);
        // SAFETY: the old brushes are no longer selected anywhere.
        unsafe {
            DeleteObject(self.field_brush);
            DeleteObject(self.window_brush);
        }
        self.apply_theme();
        unsafe { RedrawWindow(self.ctx.hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME) };
    }

    /// Texts set once at creation, after the language changed.
    fn relabel(&mut self) {
        for p in &self.panes {
            toolbar::retitle(p.tools, p.tips);
            send(p.search, EM_SETCUEBANNER, 1, shell::wide(tr::t("Search (Enter: subfolders)")).as_ptr() as isize);
            send(p.address, EM_SETCUEBANNER, 1, shell::wide(tr::t("Type a path")).as_ptr() as isize);
        }
        about::relabel_system_menu(self.ctx.hwnd);
        bin::relabel(self.bin);
        sidebar::collect_async(self.ctx.hwnd, WM_SIDEBAR, self.ctx.quick.clone(), true, self.ctx.settings.show_empty_drives);
        self.ctx.status_dirty = true;
        unsafe { RedrawWindow(self.ctx.hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN) };
    }

    fn apply_theme(&mut self) {
        let dark = self.ctx.dark;
        theme::set_dark_now(dark);
        let palette = if dark { theme::DARK } else { theme::LIGHT };
        theme::caption(self.ctx.hwnd, dark);
        for p in &self.panes {
            theme_pane(p, dark);
        }
        theme::set_theme(self.side.tree, dark, w!("DarkMode_Explorer"), w!("Explorer"));
        let side_bg = if dark { theme::rgb(32, 32, 32) } else { theme::rgb(248, 248, 248) };
        send(self.side.tree, TVM_SETBKCOLOR, 0, side_bg as isize);
        send(self.side.tree, TVM_SETTEXTCOLOR, 0, palette.text as isize);
        // SAFETY: brushes are owned by App and freed on WM_DESTROY.
        unsafe {
            self.field_brush = CreateSolidBrush(palette.field);
            self.window_brush = CreateSolidBrush(palette.window);
        }
    }

    fn restore_session(&mut self, saved: &session::Session, start_path: Option<PathBuf>) {
        self.ctx.quick = saved.quick_access.clone().unwrap_or_else(sidebar::default_quick);
        if let Some(w) = saved.sidebar_width {
            self.sidebar_width = w.clamp(0, 600);
        }
        if let Some(w) = saved.preview_width {
            self.preview.width = w.clamp(160, 1200);
        }
        self.preview.on = saved.preview;
        // Older sessions only knew Details and the (large icon) grid.
        let view = saved.view.map_or(if saved.grid { grid::View::Large } else { grid::View::Details }, grid::View::from_code);
        if view != grid::View::Details {
            self.set_view(view);
        }
        if saved.columns.len() == COLUMNS.len() {
            for p in &self.panes {
                for (i, w) in saved.columns.iter().enumerate() {
                    send(p.list, LVM_SETCOLUMNWIDTH, i, scale((*w).clamp(20, 2000), self.ctx.dpi) as isize);
                }
            }
        }
        let widths = match (saved.pane_widths.as_slice(), saved.split_ratio) {
            ([], _) if !saved.split => vec![1.0],
            ([], r) => {
                let r = r.unwrap_or(0.5).clamp(0.1, 0.9);
                vec![r, 1.0 - r] // session of a two-pane Hyas
            }
            (w, _) => w.iter().take(MAX_PANES).map(|w| w.max(0.05)).collect(),
        };
        // A start folder from the options replaces the saved tabs (not the layout).
        let start_folder = self.ctx.settings.start_folder.clone().filter(|_| start_path.is_none());
        let saved_panes = if start_folder.is_some() { &[][..] } else { &saved.panes[..] };
        // The first pane always shows; the others only if they still have a folder.
        for (k, pane) in saved_panes.iter().take(widths.len()).enumerate() {
            let i = if k == 0 { 0 } else { self.spawn_pane() };
            let (p, ctx) = self.pane_ctx(i);
            p.restore(ctx, pane);
            if k > 0 && self.panes[i].tabs.is_empty() {
                continue;
            }
            if k > 0 {
                self.shown.push(i);
                self.widths.push(widths[k]);
            } else {
                self.widths[0] = widths[0];
            }
            if k == saved.active_pane {
                self.active_pane = i;
            }
        }
        let sum: f32 = self.widths.iter().sum();
        self.widths.iter_mut().for_each(|w| *w /= sum);
        if let Some(path) = start_path.or(start_folder) {
            let (p, ctx) = self.pane_ctx(0);
            p.open_tab(ctx, path);
        } else if self.panes[0].tabs.is_empty() {
            let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("C:\\"));
            let (p, ctx) = self.pane_ctx(0);
            p.open_tab(ctx, home);
        }
        for p in &self.panes {
            unsafe { InvalidateRect(p.strip, null(), 0) };
        }
        self.ctx.title_dirty = true;
        self.after_change();
    }

    fn session(&self) -> session::Session {
        let mut placement: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
        placement.length = size_of::<WINDOWPLACEMENT>() as u32;
        let window = (unsafe { GetWindowPlacement(self.ctx.hwnd, &mut placement) } != 0).then(|| {
            let r = placement.rcNormalPosition;
            (r.left, r.top, r.right, r.bottom, placement.showCmd == SW_SHOWMAXIMIZED as u32)
        });
        let columns = (0..COLUMNS.len())
            .map(|i| send(self.panes[0].list, LVM_GETCOLUMNWIDTH, i, 0) as i32 * 96 / self.ctx.dpi as i32)
            .collect();
        session::Session {
            window,
            sidebar_width: Some(self.sidebar_width),
            active_pane: self.column_of(self.active_pane).unwrap_or(0),
            panes: self.shown.iter().map(|&i| self.panes[i].session()).collect(),
            pane_widths: self.widths.clone(),
            columns,
            preview: self.preview.on,
            view: Some(self.panes[0].grid.view.code()),
            preview_width: Some(self.preview.width),
            quick_access: Some(self.ctx.quick.clone()),
            ..Default::default()
        }
    }

    /// WM_NOTIFY from the sidebar tree.
    unsafe fn on_sidebar_notify(&mut self, lp: LPARAM) -> LRESULT {
        let hdr = &*(lp as *const NMHDR);
        match hdr.code {
            NM_CLICK => {
                let (item, on_button) = self.side.hit_at_cursor();
                if item != 0 && !on_button {
                    self.sidebar_activate(item, false);
                }
                0
            }
            NM_RCLICK => {
                let (item, _) = self.side.hit_at_cursor();
                if item != 0 {
                    self.sidebar_menu(item);
                }
                1
            }
            TVN_SELCHANGEDW => {
                let tv = &*(lp as *const NMTREEVIEWW);
                if tv.action == TVC_BYKEYBOARD {
                    self.sidebar_activate(tv.itemNew.hItem, true);
                }
                0
            }
            // Slow double-click or F2: subfolders only; returns TRUE to refuse.
            TVN_BEGINLABELEDITW => {
                let info = &*(lp as *const NMTVDISPINFOW);
                LRESULT::from(self.side.renamable(info.item.hItem).is_none())
            }
            TVN_ENDLABELEDITW => {
                let info = &*(lp as *const NMTVDISPINFOW);
                let Some(path) = self.side.renamable(info.item.hItem) else { return 0 };
                if info.item.pszText.is_null() {
                    return 0; // cancelled
                }
                let len = (0..).take_while(|&k| *info.item.pszText.add(k) != 0).count();
                let new = String::from_utf16_lossy(std::slice::from_raw_parts(info.item.pszText, len)).trim().to_owned();
                let old = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if new.is_empty() || new == old {
                    return 0;
                }
                match shellops::rename(wh(self.ctx.hwnd), &path, &new) {
                    Ok(()) => {
                        let now = path.with_file_name(&new);
                        self.ctx.history.push(undo::Undo::Renamed { now: now.clone(), old_name: old });
                        // Like a move: the item is re-read under its new name, its size recounted.
                        self.changed_folders(&shellops::FileOpDone { op: shellops::Op::Move, done: vec![(path, now)], clear_clipboard: false, error: None });
                    }
                    Err(error) => self.ctx.log(format_args!("rename failed: {error}")),
                }
                0
            }
            // Gap rows are never selected.
            TVN_SELCHANGINGW => {
                let tv = &*(lp as *const NMTREEVIEWW);
                LRESULT::from(matches!(self.side.node(tv.itemNew.hItem), Some(sidebar::Node::Spacer)))
            }
            TVN_ITEMEXPANDINGW => {
                let tv = &*(lp as *const NMTREEVIEWW);
                if tv.action == TVE_EXPAND {
                    self.side.load(tv.itemNew.hItem);
                } else if tv.action == TVE_COLLAPSE {
                    self.side.collapsed_folder(tv.itemNew.hItem);
                }
                self.side.header_toggled(tv.itemNew.hItem, tv.action == TVE_COLLAPSE);
                0
            }
            // Gap rows draw nothing (no text, no hover highlight).
            NM_CUSTOMDRAW => {
                let draw = &*(lp as *const NMTVCUSTOMDRAW);
                match draw.nmcd.dwDrawStage {
                    CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW as LRESULT,
                    CDDS_ITEMPREPAINT if matches!(self.side.node(draw.nmcd.dwItemSpec as HTREEITEM), Some(sidebar::Node::Spacer)) => CDRF_SKIPDEFAULT as LRESULT,
                    _ => CDRF_DODEFAULT as LRESULT,
                }
            }
            _ => 0,
        }
    }

    /// Click or keyboard selection: headers toggle, folders open.
    fn sidebar_activate(&mut self, item: HTREEITEM, keyboard: bool) {
        match self.side.node(item).cloned() {
            Some(sidebar::Node::Header(_)) if !keyboard => {
                send(self.side.tree, TVM_EXPAND, TVE_TOGGLE as usize, item);
            }
            Some(sidebar::Node::Folder { path, .. }) if sidebar::is_server_root(&path) => {
                // A computer: show its shares (it has no listing of its own).
                if !keyboard {
                    send(self.side.tree, TVM_EXPAND, TVE_TOGGLE as usize, item);
                }
            }
            Some(sidebar::Node::Folder { path, .. }) => {
                let (p, ctx) = self.active();
                p.navigate(ctx, path, Nav::Push, None);
                if !keyboard {
                    unsafe { SetFocus(p.list) };
                }
            }
            _ => {}
        }
    }

    /// Right-click in the sidebar.
    fn sidebar_menu(&mut self, item: HTREEITEM) {
        const OPEN_TAB: u32 = shellops::CUSTOM_FIRST;
        const PIN: u32 = shellops::CUSTOM_FIRST + 1;
        const UP: u32 = shellops::CUSTOM_FIRST + 2;
        const DOWN: u32 = shellops::CUSTOM_FIRST + 3;
        let mut pt = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut pt) };
        match self.side.node(item).cloned() {
            Some(sidebar::Node::Folder { path, section, .. }) => {
                let pinned_here = section == sidebar::Section::Quick && self.side.node(send(self.side.tree, TVM_GETNEXTITEM, TVGN_PARENT as usize, item)).is_some_and(|n| matches!(n, sidebar::Node::Header(_)));
                let pinned = self.ctx.quick.contains(&path);
                let mut extra = vec![shellops::Extra::Item(OPEN_TAB, tr::t("Open in new tab"))];
                extra.push(shellops::Extra::Item(PIN, tr::t(if pinned { "Unpin from Quick access" } else { "Pin to Quick access" })));
                if pinned_here {
                    extra.push(shellops::Extra::Item(UP, tr::t("Move up")));
                    extra.push(shellops::Extra::Item(DOWN, tr::t("Move down")));
                }
                let hwnd = wh(self.ctx.hwnd);
                let wpt = windows::Win32::Foundation::POINT { x: pt.x, y: pt.y };
                let dir = path.parent().map_or_else(|| path.clone(), Path::to_path_buf);
                let picked = shellops::path_menu(hwnd, &path).and_then(|menu| shellops::show_menu(hwnd, menu, &dir, wpt, false, &extra, None));
                match picked {
                    Ok(shellops::Picked::Delete(permanent)) => pane::delete_paths(&mut self.ctx, vec![path], permanent),
                    Ok(shellops::Picked::Paste) => {
                        let i = self.active_pane;
                        let (p, ctx) = self.pane_ctx(i);
                        p.paste_into(ctx, &path);
                    }
                    Ok(shellops::Picked::Custom(OPEN_TAB)) => {
                        let i = self.active_pane;
                        let (p, ctx) = self.pane_ctx(i);
                        p.open_tab(ctx, path);
                    }
                    Ok(shellops::Picked::Custom(PIN)) => self.ctx.toggle_quick(path),
                    Ok(shellops::Picked::Custom(id @ (UP | DOWN))) => {
                        if let Some(i) = self.ctx.quick.iter().position(|p| *p == path) {
                            let j = if id == UP { i.checked_sub(1) } else { Some(i + 1).filter(|&j| j < self.ctx.quick.len()) };
                            if let Some(j) = j {
                                self.ctx.quick.swap(i, j);
                                self.ctx.quick_dirty = true;
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(error) => self.ctx.log(format_args!("sidebar menu failed: {error}")),
                }
            }
            Some(sidebar::Node::Header(sidebar::Section::Quick)) => {
                // SAFETY: the popup menu is destroyed after the modal TrackPopupMenu.
                let cmd = unsafe {
                    let menu = CreatePopupMenu();
                    AppendMenuW(menu, MF_STRING, 1, shell::wide(tr::t("&Reset Quick access")).as_ptr());
                    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, self.ctx.hwnd, null());
                    DestroyMenu(menu);
                    cmd
                };
                if cmd == 1 {
                    self.ctx.quick = sidebar::default_quick();
                    self.ctx.quick_dirty = true;
                }
            }
            _ => {}
        }
    }
}

pub fn expand_env(text: &str) -> String {
    if text == "~" || text.starts_with("~\\") || text.starts_with("~/") {
        if let Some(home) = dirs::home_dir() {
            return format!("{}{}", home.display(), &text[1..]);
        }
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                out.push_str(&std::env::var(name).unwrap_or_else(|_| format!("%{name}%")));
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Address bar: Enter navigates, Esc restores. Subclass id = pane index + 1.
unsafe extern "system" fn address_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, main: usize) -> LRESULT {
    let (pane, main) = (id - 1, main as HWND);
    match msg {
        WM_KEYDOWN if wp == usize::from(VK_RETURN) => {
            with_app(main, move |app| {
                let (p, ctx) = app.pane_ctx(pane);
                p.submit_address(ctx);
                app.after_change();
            });
            return 0;
        }
        WM_KEYDOWN if wp == usize::from(VK_ESCAPE) => {
            with_app(main, move |app| {
                app.panes[pane].sync_address();
                unsafe { SetFocus(app.panes[pane].list) };
            });
            return 0;
        }
        // Swallow the characters of Enter/Esc so the edit does not beep.
        WM_CHAR if wp == 0x0d || wp == 0x1b => return 0,
        WM_SETFOCUS => with_app(main, move |app| {
            app.activate_pane(pane);
            app.after_change();
        }),
        WM_KILLFOCUS => {
            let result = DefSubclassProc(hwnd, msg, wp, lp);
            with_app(main, move |app| {
                app.panes[pane].sync_address(); // drop half-typed text
                app.panes[pane].end_edit();
            });
            return result;
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// Search box: typing filters (EN_CHANGE), Enter searches subfolders, Esc
/// clears, Down moves into the list. Subclass id = pane index + 11.
unsafe extern "system" fn search_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, main: usize) -> LRESULT {
    let (pane, main) = (id - 11, main as HWND);
    match msg {
        WM_KEYDOWN if wp == usize::from(VK_RETURN) => {
            with_app(main, move |app| {
                let (p, ctx) = app.pane_ctx(pane);
                p.search_subfolders(ctx);
                app.after_change();
            });
            return 0;
        }
        WM_KEYDOWN if wp == usize::from(VK_ESCAPE) => {
            with_app(main, move |app| {
                let (p, ctx) = app.pane_ctx(pane);
                p.clear_search(ctx);
                app.after_change();
            });
            return 0;
        }
        WM_KEYDOWN if wp == usize::from(VK_DOWN) => {
            if let Some(app) = app_ref(main) {
                SetFocus(app.panes[pane].list);
            }
            return 0;
        }
        WM_CHAR if wp == 0x0d || wp == 0x1b => return 0,
        WM_SETFOCUS => with_app(main, move |app| {
            app.activate_pane(pane);
            app.after_change();
        }),
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// The header lives inside the list view, so its custom-draw notifications go to
/// the list: subclass it to paint header text light in dark mode.
unsafe extern "system" fn list_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, main: usize) -> LRESULT {
    let main = main as HWND;
    if msg == WM_MBUTTONUP {
        // Middle-click a folder: open it in a new tab.
        let mut hit: LVHITTESTINFO = std::mem::zeroed();
        hit.pt = POINT { x: i32::from(lp as u16 as i16), y: i32::from((lp >> 16) as u16 as i16) };
        let row = send(hwnd, LVM_HITTEST, 0, (&raw mut hit) as isize);
        let pane = id - 1;
        with_app(main, move |app| {
            if let Some(path) = usize::try_from(row).ok().and_then(|r| app.panes[pane].tab_target(r)) {
                app.activate_pane(pane);
                let (p, ctx) = app.pane_ctx(pane);
                p.open_tab(ctx, path);
                app.after_change();
            }
        });
        return 0;
    }
    if msg == WM_NOTIFY {
        let hdr = &*(lp as *const NMHDR);
        if hdr.code == NM_CUSTOMDRAW {
            if let Some(app) = app_ref(main) {
                if app.ctx.dark && hdr.hwndFrom == app.panes[id - 1].header {
                    let draw = &*(lp as *const NMCUSTOMDRAW);
                    if draw.dwDrawStage == CDDS_PREPAINT {
                        return CDRF_NOTIFYITEMDRAW as LRESULT;
                    }
                    if draw.dwDrawStage == CDDS_ITEMPREPAINT {
                        SetTextColor(draw.hdc, theme::DARK.text);
                        return CDRF_DODEFAULT as LRESULT;
                    }
                }
            }
        }
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// Sidebar: middle-click a folder to open it in a new tab of the active pane.
unsafe extern "system" fn tree_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, main: usize) -> LRESULT {
    if msg == WM_MBUTTONDOWN {
        return 0; // the tree would take focus and light up its selection
    }
    if msg == WM_KEYDOWN && wp == usize::from(VK_F2) {
        let item = SendMessageW(hwnd, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
        SendMessageW(hwnd, TVM_EDITLABELW, 0, item);
        return 0;
    }
    if msg == WM_MBUTTONUP {
        with_app(main as HWND, |app| {
            let (item, _) = app.side.hit_at_cursor();
            if let Some(sidebar::Node::Folder { path, .. }) = app.side.node(item).cloned() {
                let i = app.active_pane;
                let (p, ctx) = app.pane_ctx(i);
                p.open_tab(ctx, path);
                app.after_change();
            }
        });
        return 0;
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// A list-view notification. Display callbacks answer at once (they only fill
/// caches); everything else is copied out of the notification and runs as
/// ordinary app work (queued if a modal loop re-entered us).
unsafe fn on_list_notify(hwnd: HWND, i: usize, lp: LPARAM) -> LRESULT {
    let hdr = &*(lp as *const NMHDR);
    match hdr.code {
        LVN_GETDISPINFOW => {
            if let Some(app) = app_reentrant(hwnd) {
                let (p, ctx) = app.pane_ctx(i);
                p.display_info(ctx, &mut *(lp as *mut NMLVDISPINFOW));
            }
            return 0;
        }
        LVN_ODFINDITEMW => return app_ref(hwnd).map_or(-1, |app| app.panes[i].find_item(&*(lp as *const NMLVFINDITEMW))),
        NM_CUSTOMDRAW => {
            return app_reentrant(hwnd).map_or(CDRF_DODEFAULT as LRESULT, |app| {
                let (p, ctx) = app.pane_ctx(i);
                p.custom_draw(ctx, &mut *(lp as *mut NMLVCUSTOMDRAW))
            });
        }
        LVN_BEGINLABELEDITW => {
            return app_ref(hwnd).map_or(1, |app| LRESULT::from(app.panes[i].on_begin_label_edit(&(*(lp as *const NMLVDISPINFOW)).item)));
        }
        _ => {}
    }
    // The rest acts on copied data: the notification struct is gone by the time
    // queued work runs.
    let work: Option<Work> = match hdr.code {
        LVN_ITEMACTIVATE => {
            let row = usize::try_from((*(lp as *const NMITEMACTIVATE)).iItem).ok();
            Some(Box::new(move |app: &mut App| {
                if let Some(row) = row {
                    let (p, ctx) = app.pane_ctx(i);
                    p.open_row(ctx, row);
                }
            }))
        }
        LVN_COLUMNCLICK => {
            let column = (*(lp as *const NMLISTVIEW)).iSubItem as usize;
            Some(Box::new(move |app: &mut App| {
                let (p, ctx) = app.pane_ctx(i);
                p.sort_by(ctx, column);
            }))
        }
        LVN_KEYDOWN => {
            let key = std::ptr::read_unaligned(lp as *const NMLVKEYDOWN).wVKey;
            let ctrl = GetKeyState(i32::from(VK_CONTROL)) < 0;
            let shift = GetKeyState(i32::from(VK_SHIFT)) < 0;
            Some(Box::new(move |app: &mut App| {
                let (p, ctx) = app.pane_ctx(i);
                match key {
                    VK_BACK => p.go_up(ctx),
                    VK_ESCAPE if p.searching.is_some() => p.clear_search(ctx),
                    VK_DELETE => p.delete(ctx, shift),
                    k if ctrl && k == u16::from(b'Z') => app.undo(),
                    VK_F2 => p.begin_rename(),
                    k if ctrl && k == u16::from(b'A') => p.select_all(),
                    k if ctrl && k == u16::from(b'C') => p.verb(ctx, c"copy", false, false),
                    k if ctrl && k == u16::from(b'X') => p.verb(ctx, c"cut", false, false),
                    k if ctrl && k == u16::from(b'V') => p.paste(ctx),
                    k if ctrl && shift && k == u16::from(b'N') => p.new_folder(ctx),
                    _ => {}
                }
            }))
        }
        LVN_ENDLABELEDITW => {
            let item = &(*(lp as *const NMLVDISPINFOW)).item;
            // The edited text belongs to the control only during this notification.
            let text = (!item.pszText.is_null()).then(|| {
                let len = (0..).take_while(|&k| *item.pszText.add(k) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(item.pszText, len))
            });
            let row = item.iItem;
            Some(Box::new(move |app: &mut App| {
                let (p, ctx) = app.pane_ctx(i);
                if let Some(renamed) = p.on_end_label_edit(ctx, row, text) {
                    app.changed_folders(&shellops::FileOpDone { op: shellops::Op::Move, done: vec![renamed], clear_clipboard: false, error: None });
                }
            }))
        }
        LVN_BEGINDRAG | LVN_BEGINRDRAG => Some(Box::new(move |app: &mut App| {
            let (p, ctx) = app.pane_ctx(i);
            p.drag_out(ctx);
        })),
        LVN_ITEMCHANGED | LVN_ODSTATECHANGED => Some(Box::new(|app: &mut App| {
            app.ctx.status_dirty = true;
            if app.preview.on {
                unsafe { SetTimer(app.ctx.hwnd, TIMER_PREVIEW, 120, None) };
            }
        })),
        NM_SETFOCUS => Some(Box::new(move |app: &mut App| {
            app.activate_pane(i);
            // Selected rows change colour with focus in dark mode.
            unsafe { InvalidateRect(app.panes[i].list, null(), 0) };
        })),
        NM_KILLFOCUS => Some(Box::new(move |app: &mut App| unsafe {
            InvalidateRect(app.panes[i].list, null(), 0);
        })),
        _ => None,
    };
    if let Some(work) = work {
        with_app(hwnd, move |app| {
            work(app);
            app.after_change();
        });
    }
    if hdr.code == LVN_ENDLABELEDITW {
        return 0; // owner data: the control must not keep the text
    }
    0
}

/// Take ownership of a boxed message payload (lParam) and hand it to app work.
unsafe fn take<T: 'static>(lp: LPARAM) -> Box<T> {
    Box::from_raw(lp as *mut T)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_LISTED => {
            with_app(hwnd, move |app| {
                while let Ok(listed) = app.rx.try_recv() {
                    let (p, ctx) = app.pane_ctx(listed.pane);
                    if let Some(opened) = p.on_listed(ctx, listed) {
                        app.folder_shown(opened);
                    }
                }
                app.watch_icons(hwnd);
                app.after_change();
            });
            0
        }
        WM_ICONWATCH => {
            let paths = shell::changed_paths(wp, lp);
            let _ = app_ref(hwnd).map(|app| {
                app.ctx.log(format_args!("icons: shell change {paths:?}"));
                for ini in paths.iter().filter(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("desktop.ini"))) {
                    let Some(parent) = ini.parent().and_then(Path::parent) else { continue };
                    for &i in &app.shown {
                        if app.panes[i].path() == parent {
                            // The pane re-list re-reads folder icons and refreshes the tree.
                            unsafe { SetTimer(hwnd, TIMER_REFRESH + i, 150, None) };
                        }
                    }
                }
            });
            0
        }
        WM_NOTIFY => {
            let hdr = &*(lp as *const NMHDR);
            let Some(app) = app_ref(hwnd) else { return 0 };
            if let Some(i) = app.pane_of_list(hdr.hwndFrom) {
                return on_list_notify(hwnd, i, lp);
            }
            if hdr.hwndFrom == app.side.tree {
                // Tree notifications answer at once (expand / select); none can
                // arrive from a modal loop we started, so they get the app now.
                return app_now(hwnd, |app| {
                    let result = app.on_sidebar_notify(lp);
                    app.after_change();
                    result
                })
                .unwrap_or(0);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_COMMAND if (wp >> 16) as u32 == EN_CHANGE => {
            let edit = lp as HWND;
            with_app(hwnd, move |app| {
                if let Some(i) = app.panes.iter().position(|p| p.search == edit) {
                    let (p, ctx) = app.pane_ctx(i);
                    p.on_search_change(ctx);
                    app.after_change();
                }
            });
            0
        }
        WM_CONTEXTMENU => {
            let Some(i) = app_ref(hwnd).and_then(|app| app.pane_of_list(wp as HWND)) else { return DefWindowProcW(hwnd, msg, wp, lp) };
            let at = (lp != -1).then(|| (i32::from(lp as u16 as i16), i32::from((lp >> 16) as u16 as i16)));
            with_app(hwnd, move |app| {
                app.activate_pane(i);
                let (p, ctx) = app.pane_ctx(i);
                match p.context_menu(ctx, at) {
                    pane::MenuAction::Undo => app.undo(),
                    pane::MenuAction::View(view) => app.set_view(view),
                    pane::MenuAction::None => {}
                }
                app.after_change();
            });
            0
        }
        // While a shell context menu is open its owner-drawn icons and dynamic
        // submenus ("Send to", "Open with") need these messages.
        WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR => {
            if let Some(menu) = shellops::active_menu() {
                if let Some(result) = shellops::forward_menu_message(&menu, msg, wp, lp) {
                    return result;
                }
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_FSCHANGE => {
            // Coalesce bursts (a copy of 1,000 files) into one re-list.
            SetTimer(hwnd, TIMER_REFRESH + wp, 150, None);
            0
        }
        WM_TIMER if (TIMER_REFRESH..TIMER_REFRESH + MAX_PANES).contains(&wp) => {
            // While another handler holds the app the timer just fires again.
            let _ = app_now(hwnd, |app| {
                let i = wp - TIMER_REFRESH;
                let (p, ctx) = app.pane_ctx(i);
                if p.searching.is_some() || p.tabs.is_empty() {
                    unsafe { KillTimer(hwnd, wp) }; // showing search results, not the folder
                } else if p.pending.is_none() && !p.is_editing() {
                    unsafe { KillTimer(hwnd, wp) };
                    p.refresh(ctx);
                    let path = app.panes[i].path().to_path_buf();
                    app.side.refresh(&path);
                } // else keep the timer: retry after the listing/edit is done
            });
            0
        }
        WM_TIMER if wp == TIMER_PREVIEW => {
            let _ = app_now(hwnd, |app| {
                unsafe { KillTimer(hwnd, wp) };
                app.update_preview();
            });
            0
        }
        WM_THUMB => {
            let thumb = take::<thumbs::Thumb>(lp);
            if app_ref(hwnd).is_none() {
                DeleteObject(thumb.bitmap);
                return 0;
            }
            with_app(hwnd, move |app| {
                let thumb = *thumb;
                match thumb.kind {
                    0 => {
                        if !app.preview.set_thumbnail(thumb.tag, thumb.bitmap) {
                            unsafe { DeleteObject(thumb.bitmap) };
                        }
                    }
                    _ => {
                        if let Some(p) = app.panes.get_mut(thumb.tag as usize) {
                            // Icon view does not re-ask for images on a plain invalidate.
                            let name = thumb.path.strip_prefix(p.path()).ok().map(|n| n.to_string_lossy().into_owned());
                            if p.grid.add_thumb(thumb.path, thumb.bitmap) && p.grid.on() {
                                if let Some(i) = name.and_then(|n| p.entries().iter().position(|e| e.name.as_str() == n)) {
                                    send(p.list, LVM_REDRAWITEMS, i, i as isize);
                                }
                            }
                        } else {
                            unsafe { DeleteObject(thumb.bitmap) };
                        }
                    }
                }
            });
            0
        }
        WM_SIDEBAR => {
            let collected = take::<sidebar::Collected>(lp);
            with_app(hwnd, move |app| {
                let folder = app.ctx.shell.folder_icon();
                let c = &*collected;
                let what = [("quick", c.quick.as_ref()), ("drives", c.drives.as_ref()), ("network", c.network.as_ref()), ("wsl", c.wsl.as_ref())]
                    .iter()
                    .filter_map(|(name, v)| v.map(|v| format!("{name}={}", v.len())))
                    .collect::<Vec<_>>()
                    .join(" ");
                app.ctx.log(format_args!("sidebar: {what}"));
                app.side.apply(*collected, folder);
            });
            0
        }
        WM_DROPPED => {
            let dropped = take::<Dropped>(lp);
            with_app(hwnd, move |app| {
                let (files, dest, mv) = *dropped;
                let (p, ctx) = app.pane_ctx(wp);
                p.transfer(ctx, files, &dest, mv);
            });
            0
        }
        WM_FILEOP => {
            let done = take::<shellops::FileOpDone>(lp);
            with_app(hwnd, move |app| {
                app.file_op_done(*done);
                app.after_change();
            });
            0
        }
        WM_SIZES => {
            let result = take::<(PathBuf, std::io::Result<sizes::Sizes>)>(lp);
            KillTimer(hwnd, TIMER_SIZES);
            with_app(hwnd, move |app| {
                let (root, result) = *result;
                app.ctx.sizing = None;
                match result {
                    Ok(sizes) => {
                        app.ctx.log(format_args!("sizes of {}: {} files ({})", root.display(), sizes.files, if sizes.mft { "MFT" } else { "walk" }));
                        app.ctx.sizes.insert(root, std::sync::Arc::new(sizes));
                        for i in 0..app.panes.len() {
                            let (p, ctx) = app.pane_ctx(i);
                            if !p.tabs.is_empty() && p.apply_sizes(ctx) {
                                unsafe { InvalidateRect(p.list, null(), 0) };
                            }
                        }
                    }
                    Err(error) => app.ctx.log(format_args!("sizes of {} stopped: {error}", root.display())),
                }
                app.ctx.status_dirty = true;
                app.after_change();
            });
            0
        }
        WM_RECOUNT => {
            let updates = take::<Vec<sizes::Recount>>(lp);
            with_app(hwnd, move |app| {
                for update in *updates {
                    if let Some(sizes) = sizes::drive_root(&update.dir).and_then(|root| app.ctx.sizes.get_mut(&root)) {
                        let (sizes, dir) = (std::sync::Arc::make_mut(sizes), update.dir.clone());
                        sizes.apply(update);
                        let total = sizes.get(&dir).unwrap_or(0);
                        app.ctx.log(format_args!("sizes: {} recounted, {total} bytes", dir.display()));
                    }
                }
                for i in 0..app.panes.len() {
                    let (p, ctx) = app.pane_ctx(i);
                    if !p.tabs.is_empty() && p.apply_sizes(ctx) {
                        unsafe { InvalidateRect(p.list, null(), 0) };
                    }
                }
                app.after_change();
            });
            0
        }
        WM_BINDONE => {
            let failed = take::<Vec<String>>(lp);
            with_app(hwnd, move |app| {
                if wp < app.panes.len() {
                    let (p, ctx) = app.pane_ctx(wp);
                    p.bin_done(ctx, &failed);
                }
                app.after_change();
            });
            0
        }
        WM_TIMER if wp == TIMER_SIZES => {
            let _ = app_now(hwnd, |app| {
                app.ctx.status_dirty = true;
                app.after_change();
            });
            0
        }
        WM_TREEKIDS => {
            let kids = take::<sidebar::Kids>(lp);
            with_app(hwnd, move |app| {
                let folder = app.ctx.shell.folder_icon();
                app.ctx.log(format_args!("tree: {} subfolders of {}", kids.names.len(), kids.path.display()));
                app.side.add_kids(*kids, folder);
            });
            0
        }
        WM_SYSCOMMAND if wp & 0xFFF0 == about::SC_ABOUT => {
            about::show(hwnd);
            0
        }
        WM_SYSCOMMAND if wp & 0xFFF0 == about::SC_OPTIONS => {
            with_app(hwnd, App::options);
            0
        }
        // Windows switched between light and dark: follow it when the design is "Like Windows".
        WM_SETTINGCHANGE if lp != 0 && wide_eq(lp as *const u16, "ImmersiveColorSet") => {
            with_app(hwnd, |app| {
                let dark = app.ctx.settings.dark();
                if dark != app.ctx.dark {
                    app.set_dark(dark);
                }
            });
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_CLIPBOARDUPDATE => {
            with_app(hwnd, App::after_change);
            0
        }
        WM_DEVICECHANGE if wp == 0x8000 || wp == 0x8004 => {
            // A drive arrived or was removed.
            with_app(hwnd, move |app| sidebar::collect_async(hwnd, WM_SIDEBAR, app.ctx.quick.clone(), true, app.ctx.settings.show_empty_drives));
            1
        }
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            let Some(app) = app_ref(hwnd) else { return 0 };
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            ScreenToClient(hwnd, &mut pt);
            if app.splitter_at(pt.x).is_some() && pt.y < app.status_rect().top {
                SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        // Divider drags: input, so act now or not at all.
        WM_LBUTTONDOWN => {
            let x = i32::from(lp as u16 as i16);
            let _ = app_now(hwnd, |app| {
                if let Some(s) = app.splitter_at(x) {
                    app.drag = Some(s);
                    unsafe { SetCapture(hwnd) };
                }
            });
            0
        }
        WM_MOUSEMOVE => {
            let x = i32::from(lp as u16 as i16);
            let _ = app_now(hwnd, |app| match app.drag {
                Some(Splitter::Sidebar) => {
                    app.sidebar_width = (x * 96 / app.ctx.dpi as i32).clamp(0, 600);
                    app.layout();
                }
                Some(Splitter::Preview) => {
                    let rc = app.client();
                    app.preview.width = ((rc.right - x) * 96 / app.ctx.dpi as i32).clamp(160, 1200);
                    app.layout();
                }
                Some(Splitter::Panes(k)) => app.drag_panes(k, x),
                None => {}
            });
            0
        }
        WM_LBUTTONUP => {
            let _ = app_now(hwnd, |app| {
                if app.drag.take().is_some() {
                    unsafe { ReleaseCapture() };
                }
            });
            0
        }
        WM_PAINT => {
            if let Some(app) = app_ref(hwnd) {
                app.paint();
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SIZE => {
            if let Some(app) = app_ref(hwnd) {
                app.layout();
            }
            0
        }
        WM_SETFOCUS => {
            if let Some(app) = app_ref(hwnd) {
                SetFocus(app.panes[app.active_pane].list);
            }
            0
        }
        WM_CTLCOLOREDIT => {
            let Some(app) = app_ref(hwnd) else { return 0 };
            let palette = if app.ctx.dark { theme::DARK } else { theme::LIGHT };
            SetTextColor(wp as HDC, palette.text);
            SetBkColor(wp as HDC, palette.field);
            app.field_brush as LRESULT
        }
        WM_ERASEBKGND => {
            let Some(app) = app_ref(hwnd) else { return 0 };
            let rc = app.client();
            FillRect(wp as HDC, &rc, app.window_brush);
            1
        }
        WM_DPICHANGED => {
            let suggested = *(lp as *const RECT);
            let dpi = u32::from((wp >> 16) as u16);
            with_app(hwnd, move |app| unsafe {
                let old = app.ctx.dpi;
                app.ctx.dpi = dpi;
                SetWindowPos(hwnd, null_mut(), suggested.left, suggested.top, suggested.right - suggested.left, suggested.bottom - suggested.top, SWP_NOZORDER | SWP_NOACTIVATE);
                app.apply_font();
                for p in &app.panes {
                    for i in 0..COLUMNS.len() {
                        let width = send(p.list, LVM_GETCOLUMNWIDTH, i, 0) as i32;
                        send(p.list, LVM_SETCOLUMNWIDTH, i, (width * app.ctx.dpi as i32 / old as i32) as isize);
                    }
                }
                app.layout();
            });
            0
        }
        WM_DESTROY => {
            with_app(hwnd, |app| unsafe {
                session::save(&app.session());
                app.preview.clear();
                for p in &mut app.panes {
                    let _ = windows::Win32::System::Ole::RevokeDragDrop(wh(p.list));
                    p.watcher = None;
                }
                DeleteObject(app.ctx.font);
                DeleteObject(app.field_brush);
                DeleteObject(app.window_brush);
            });
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Window-wide shortcuts, handled before the focused control sees them.
fn pre_translate(app: &mut App, msg: &MSG) -> bool {
    let ctrl = unsafe { GetKeyState(i32::from(VK_CONTROL)) } < 0;
    let shift = unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0;
    let key = msg.wParam as u16;
    let focus = unsafe { GetFocus() };
    let i = app.active_pane;
    match msg.message {
        WM_SYSKEYDOWN => {
            let (p, ctx) = app.pane_ctx(i);
            match key {
                VK_LEFT => p.go_back(ctx),
                VK_RIGHT => p.go_forward(ctx),
                VK_UP => p.go_up(ctx),
                k if k == u16::from(b'D') => p.begin_edit(),
                k if k == u16::from(b'P') => {
                    app.toggle_preview();
                    return true;
                }
                VK_RETURN if focus == p.list => p.verb(ctx, c"properties", false, true),
                _ => return false,
            }
        }
        WM_KEYDOWN => match key {
            VK_F5 => app.user_refresh(i),
            VK_F6 if app.shown.len() > 1 => {
                let n = app.shown.len();
                let k = app.column_of(i).unwrap_or(0);
                app.focus_pane(app.shown[if shift { (k + n - 1) % n } else { (k + 1) % n }]);
            }
            VK_TAB if ctrl => {
                let p = &app.panes[i];
                let n = p.tabs.len();
                let next = if shift { (p.active + n - 1) % n } else { (p.active + 1) % n };
                let (p, ctx) = app.pane_ctx(i);
                p.switch_tab(ctx, next);
            }
            VK_TAB => {
                let p = &mut app.panes[i];
                if focus == p.address {
                    unsafe { SetFocus(p.list) };
                } else {
                    p.begin_edit();
                }
            }
            VK_F4 => app.panes[i].begin_edit(),
            VK_F1 => about::show(app.ctx.hwnd),
            VK_OEM_COMMA if ctrl => app.options(),
            VK_F3 => focus_search(&app.panes[i]),
            k if ctrl && k == u16::from(b'F') => focus_search(&app.panes[i]),
            k if ctrl && k == u16::from(b'L') => app.panes[i].begin_edit(),
            k if ctrl && k == u16::from(b'T') => app.new_tab(i),
            k if ctrl && shift && k == u16::from(b'W') => app.close_pane(i),
            k if ctrl && k == u16::from(b'W') => app.close_tab(i, app.panes[i].active),
            k if ctrl && shift && k == u16::from(b'S') => app.add_pane(),
            // Explorer's view shortcuts: Ctrl+Shift+1 extra large icons .. 8 content.
            k if ctrl && shift && (u16::from(b'1')..=u16::from(b'8')).contains(&k) => app.set_view(grid::View::from_code((k - u16::from(b'1')) as u8)),
            k if ctrl && (u16::from(b'1')..=u16::from(b'9')).contains(&k) => {
                let n = app.panes[i].tabs.len();
                let target = if k == u16::from(b'9') { n - 1 } else { usize::from(k - u16::from(b'1')) };
                let (p, ctx) = app.pane_ctx(i);
                p.switch_tab(ctx, target);
            }
            _ => return false,
        },
        WM_XBUTTONUP => {
            let (p, ctx) = app.pane_ctx(i);
            match (msg.wParam >> 16) as u16 {
                1 => p.go_back(ctx),
                2 => p.go_forward(ctx),
                _ => return false,
            }
        }
        _ => return false,
    }
    app.after_change();
    true
}

fn theme_pane(p: &Pane, dark: bool) {
    let palette = if dark { theme::DARK } else { theme::LIGHT };
    theme::set_theme(p.list, dark, w!("DarkMode_Explorer"), w!("Explorer"));
    theme::set_theme(p.header, dark, w!("DarkMode_ItemsView"), w!("ItemsView"));
    theme::set_theme(p.address, dark, w!("DarkMode_CFD"), w!("CFD"));
    theme::set_theme(p.tips, dark, w!("DarkMode_Explorer"), w!("Explorer"));
    theme::set_theme(p.search, dark, w!("DarkMode_CFD"), w!("CFD"));
    unsafe {
        InvalidateRect(p.crumbs, null(), 0);
        InvalidateRect(p.tools, null(), 0);
    }
    send(p.list, LVM_SETBKCOLOR, 0, palette.window as isize);
    send(p.list, LVM_SETTEXTBKCOLOR, 0, palette.window as isize);
    send(p.list, LVM_SETTEXTCOLOR, 0, palette.text as isize);
}

fn focus_search(p: &Pane) {
    unsafe { SetFocus(p.search) };
    send(p.search, EM_SETSEL, 0, -1);
}

/// Pane `index` with its watcher-event thread and drop target.
unsafe fn make_pane(hwnd: HWND, index: usize, dpi: u32, image_list: HIMAGELIST) -> Pane {
    // One watcher channel per pane; events wake the UI thread tagged with it.
    let (fs_tx, fs_rx) = flume::unbounded::<()>();
    let main = hwnd as isize;
    std::thread::Builder::new()
        .name(format!("lite-fs-events-{index}"))
        .spawn(move || {
            for _ in fs_rx.iter() {
                PostMessageW(main as HWND, WM_FSCHANGE, index, 0);
            }
        })
        .ok();
    let p = create_pane(hwnd, GetModuleHandleW(null()), index, dpi, image_list, fs_tx);
    let drop_target = dropin::ListDrop::create(dropin::View {
        target_at: Box::new(move |pt| {
            let pt = POINT { x: pt.x, y: pt.y };
            // Read-only: the drag may be our own (drag_out holds the app).
            app_ref(main as HWND).map_or_else(|| (PathBuf::new(), None), |app| app.panes[index].drop_target_at(pt))
        }),
        highlight: Box::new(move |row| {
            if let Some(app) = app_ref(main as HWND) {
                app.panes[index].highlight_drop(row); // list-view state only
            }
        }),
        dropped: Box::new(move |files, dest, mv| {
            let boxed = Box::into_raw(Box::new((files, dest, mv) as Dropped));
            if PostMessageW(main as HWND, WM_DROPPED, index, boxed as isize) == 0 {
                drop(Box::from_raw(boxed));
            }
        }),
        owner: wh(hwnd),
        list: wh(p.list),
    });
    let _ = windows::Win32::System::Ole::RegisterDragDrop(wh(p.list), &drop_target);
    // Dropping onto a tab puts the files into that tab's folder.
    let strip = p.strip as isize;
    let tab_target = dropin::ListDrop::create(dropin::View {
        target_at: Box::new(move |pt| {
            let pt = POINT { x: pt.x, y: pt.y };
            let folder = app_ref(main as HWND).and_then(|app| tabs::folder_at(strip as HWND, app, index, pt));
            (folder.unwrap_or_default(), None)
        }),
        highlight: Box::new(|_| {}),
        dropped: Box::new(move |files, dest, mv| {
            let boxed = Box::into_raw(Box::new((files, dest, mv) as Dropped));
            if PostMessageW(main as HWND, WM_DROPPED, index, boxed as isize) == 0 {
                drop(Box::from_raw(boxed));
            }
        }),
        owner: wh(hwnd),
        list: wh(p.strip),
    });
    let _ = windows::Win32::System::Ole::RegisterDragDrop(wh(p.strip), &tab_target);
    p
}

/// Create one pane's controls (hidden until laid out).
unsafe fn create_pane(hwnd: HWND, instance: windows_sys::Win32::Foundation::HINSTANCE, index: usize, dpi: u32, image_list: HIMAGELIST, fs_tx: flume::Sender<()>) -> Pane {
    let strip = CreateWindowExW(0, tabs::CLASS, null(), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 0, 0, hwnd, null_mut(), instance, null());
    SetWindowLongPtrW(strip, GWLP_USERDATA, index as isize);
    // Always framed: a switch to dark mode repaints the frame dark (theme::dark_frame).
    let edge = WS_EX_CLIENTEDGE;
    let address = CreateWindowExW(edge, w!("Edit"), null(), WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, 0, 0, 0, hwnd, null_mut(), instance, null());
    let search = CreateWindowExW(edge, w!("Edit"), null(), WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, 0, 0, 0, hwnd, null_mut(), instance, null());
    SendMessageW(search, EM_SETCUEBANNER, 1, shell::wide(tr::t("Search (Enter: subfolders)")).as_ptr() as isize);
    SetWindowSubclass(search, Some(search_proc), index + 11, hwnd as usize);
    theme::dark_frame(address);
    theme::dark_frame(search);
    let list = CreateWindowExW(
        0,
        w!("SysListView32"),
        null(),
        WS_CHILD | WS_TABSTOP | LVS_REPORT | LVS_OWNERDATA | LVS_SHAREIMAGELISTS | LVS_SHOWSELALWAYS | LVS_EDITLABELS,
        0, 0, 0, 0, hwnd, null_mut(), instance, null(),
    );
    let ex = LVS_EX_DOUBLEBUFFER | LVS_EX_FULLROWSELECT | LVS_EX_HEADERDRAGDROP | LVS_EX_LABELTIP;
    SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, ex as usize, ex as isize);
    // Like Explorer: no dotted focus rectangle around the focused row.
    SendMessageW(list, WM_CHANGEUISTATE, ((UISF_HIDEFOCUS << 16) | UIS_SET) as usize, 0);
    SendMessageW(list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, image_list);
    // Original location (index 4) is added only while the bin is shown.
    for (i, (width, right)) in COLUMNS.iter().enumerate().take(4) {
        let mut col: LVCOLUMNW = std::mem::zeroed();
        col.mask = LVCF_TEXT | LVCF_WIDTH | LVCF_FMT;
        col.fmt = if *right { LVCFMT_RIGHT } else { LVCFMT_LEFT };
        col.cx = scale(*width, dpi);
        // Windows' own (localised) column names; the control copies the text.
        let mut name = shell::wide(&text::column(i));
        col.pszText = name.as_mut_ptr();
        SendMessageW(list, LVM_INSERTCOLUMNW, i, (&raw mut col) as isize);
    }
    let header = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
    SendMessageW(address, EM_SETCUEBANNER, 1, shell::wide(tr::t("Type a path")).as_ptr() as isize);
    SetWindowSubclass(address, Some(address_proc), index + 1, hwnd as usize);
    SetWindowSubclass(list, Some(list_proc), index + 1, hwnd as usize);
    let crumbs = CreateWindowExW(0, crumbs::CLASS, null(), WS_CHILD, 0, 0, 0, 0, hwnd, null_mut(), instance, null());
    SetWindowLongPtrW(crumbs, GWLP_USERDATA, index as isize);
    let mut pane = Pane::new(index, strip, address, search, list, header, fs_tx, dpi);
    pane.crumbs = crumbs;
    (pane.tools, pane.tips) = toolbar::create(hwnd, instance, index);
    pane
}

fn main() {
    // DLLs loaded later (by Hyas or a library) come from System32 and the
    // folders Windows itself uses, never from the folder hyas.exe sits in:
    // a planted uxtheme.dll next to it in Downloads must not load.
    // SAFETY: plain process-wide setting, before any other thread exists.
    unsafe {
        use windows_sys::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS};
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    }
    let started = Instant::now();
    let settings = settings::load();
    tr::set(settings.lang());
    let log = settings.logging();
    let start_path = std::env::args_os().nth(1).map(PathBuf::from);
    let saved = session::load();
    let dark = settings.dark();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let (tx, rx) = channel();

    // SAFETY: standard Win32 window creation; handles are checked before use.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // STA + OLE: clipboard, drag & drop and shell context menus need it.
        let _ = windows::Win32::System::Ole::OleInitialize(None);
        let icc = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES | ICC_TREEVIEW_CLASSES | ICC_STANDARD_CLASSES };
        InitCommonControlsEx(&icc);
        theme::init_app(dark);

        let instance = GetModuleHandleW(null());
        tabs::register(instance);
        preview::register(instance);
        crumbs::register(instance);
        toolbar::register(instance);
        bin::register(instance);
        let class = w!("HyasMain");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            // Resource 1 (build.rs); the small icon is picked from the same group.
            hIcon: LoadIconW(instance, about::ICON),
            hIconSm: LoadImageW(instance, about::ICON, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), 0) as HICON,
            lpszClassName: class,
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(0, class, w!("Hyas"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 0, 0, null_mut(), null_mut(), instance, null());
        if hwnd.is_null() {
            return;
        }
        let dpi = GetDpiForWindow(hwnd);
        about::add_to_system_menu(hwnd);
        let image_list = shell::Shell::small_image_list();

        let sidebar = CreateWindowExW(
            0,
            w!("SysTreeView32"),
            null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | TVS_HASBUTTONS | TVS_LINESATROOT | TVS_FULLROWSELECT | TVS_SHOWSELALWAYS | TVS_TRACKSELECT | TVS_NOHSCROLL | TVS_EDITLABELS,
            0, 0, 0, 0, hwnd, null_mut(), instance, null(),
        );
        SendMessageW(sidebar, TVM_SETEXTENDEDSTYLE, TVS_EX_DOUBLEBUFFER as usize, TVS_EX_DOUBLEBUFFER as isize);
        SendMessageW(sidebar, TVM_SETIMAGELIST, TVSIL_NORMAL as usize, image_list);
        SetWindowSubclass(sidebar, Some(tree_proc), 1, hwnd as usize);

        let panes = vec![make_pane(hwnd, 0, dpi, image_list)];
        // Dropping onto a tree folder moves/copies into it (through the active pane).
        let main = hwnd as isize;
        let tree_target = dropin::ListDrop::create(dropin::View {
            target_at: Box::new(move |pt| {
                let pt = POINT { x: pt.x, y: pt.y };
                match app_ref(main as HWND).map(|app| app.side.folder_at(pt)) {
                    Some((item, Some(path))) => (path, Some(item as usize)),
                    _ => (PathBuf::new(), None),
                }
            }),
            highlight: Box::new(move |item| {
                send(sidebar, TVM_SELECTITEM, TVGN_DROPHILITE as usize, item.unwrap_or(0) as isize);
            }),
            dropped: Box::new(move |files, dest, mv| {
                let index = app_ref(main as HWND).map_or(0, |app| app.active_pane);
                let boxed = Box::into_raw(Box::new((files, dest, mv) as Dropped));
                if PostMessageW(main as HWND, WM_DROPPED, index, boxed as isize) == 0 {
                    drop(Box::from_raw(boxed));
                }
            }),
            owner: wh(hwnd),
            list: wh(sidebar),
        });
        let _ = windows::Win32::System::Ole::RegisterDragDrop(wh(sidebar), &tree_target);

        let preview_host = CreateWindowExW(0, preview::CLASS, null(), WS_CHILD | WS_CLIPCHILDREN, 0, 0, 0, 0, hwnd, null_mut(), instance, null());
        let thumbs = thumbs::spawn(hwnd, WM_THUMB);
        let ctx = Ctx {
            quick: Vec::new(),
            quick_dirty: false,
            history: undo::History::default(),
            thumbs,
            hwnd, rt, tx, shell: shell::Shell::default(), text: Vec::with_capacity(260), log, started, dpi, dark,
            font: null_mut(), image_list, status_dirty: true, title_dirty: true,
            settings, log_file: None, sizes: std::collections::HashMap::new(), auto_sized: std::collections::HashSet::new(), sizing: None, recount_cancel: None, icon_notify: 0, icon_dirs: Vec::new(),
        };
        let app = Box::new(App {
            ctx, rx, panes, active_pane: 0, shown: vec![0], widths: vec![1.0],
            side: sidebar::Sidebar::new(sidebar), bin: bin::create(hwnd, instance), sidebar_width: 220, drag: None,
            field_brush: null_mut(), window_brush: null_mut(),
            preview: preview::Preview::new(preview_host),
        });
        let app_ptr = Box::into_raw(app);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, app_ptr as isize);

        // Setup holds the app like a handler: messages it triggers (sizing,
        // focus) are read-only or queued until it is done.
        let _ = app_now(hwnd, |app| {
        app.ctx.sync_log();
        app.apply_font();
        app.apply_theme();
        let show = match saved.window {
            Some((l, t, r, b, maximized)) if r - l > 200 && b - t > 150 => {
                SetWindowPos(hwnd, null_mut(), l, t, r - l, b - t, SWP_NOZORDER);
                if maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }
            }
            _ => {
                SetWindowPos(hwnd, null_mut(), 0, 0, scale(1280, dpi), scale(760, dpi), SWP_NOMOVE | SWP_NOZORDER);
                SW_SHOWDEFAULT
            }
        };
        app.restore_session(&saved, start_path);
        app.layout();
        // Paste button follows the clipboard.
        windows_sys::Win32::System::DataExchange::AddClipboardFormatListener(hwnd);
        sidebar::collect_async(hwnd, WM_SIDEBAR, app.ctx.quick.clone(), true, app.ctx.settings.show_empty_drives);
        ShowWindow(hwnd, show);
        UpdateWindow(hwnd);
        SetFocus(app.panes[app.active_pane].list);
        app.ctx.log(format_args!("window shown"));
        });

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            // Window-wide shortcuts get the app like any handler (never held here:
            // this is the outermost message loop).
            if app_now(hwnd, |app| pre_translate(app, &msg)).unwrap_or(false) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(Box::from_raw(app_ptr));
    }
}

/// Compare a NUL-terminated wide string with `text`.
///
/// # Safety
/// `p` must point to a NUL-terminated UTF-16 string.
unsafe fn wide_eq(p: *const u16, text: &str) -> bool {
    let len = (0..).take_while(|&i| *p.add(i) != 0).count();
    std::slice::from_raw_parts(p, len).iter().copied().eq(text.encode_utf16())
}
