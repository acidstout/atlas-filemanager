//! The Recycle Bin, pinned at the bottom of the sidebar on its own background.
//! Its icon and item count follow the bin (shell change notifications); a click
//! opens it in the active pane (a read-only location: restore, delete for good,
//! empty), right-click shows its shell menu (Empty, Properties, ...), and files
//! dropped on it go to the bin through Hyas's recorded (undoable) delete.

use std::cell::RefCell;
use std::path::PathBuf;
use std::ptr::{null, null_mut};

use windows::core::{implement, Ref};
use windows::Win32::Foundation::POINTL;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{IDropTarget, IDropTarget_Impl, DROPEFFECT, DROPEFFECT_MOVE, DROPEFFECT_NONE};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::Shell::{SHGetStockIconInfo, SHQueryRecycleBinW, SHQUERYRBINFO, SHSTOCKICONINFO, SHGSI_ICON, SHGSI_SMALLICON};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::{app_ref, scale, shell::wide, theme, with_app};

pub const CLASS: windows_sys::core::PCWSTR = w!("HyasBin");
/// Height in 96-dpi units.
pub const HEIGHT: i32 = 34;
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Bin state from the worker (wParam = item count, lParam = bytes).
const WM_STATE: u32 = WM_APP + 1;
/// The shell reports a change somewhere in the bin.
const WM_CHANGED: u32 = WM_APP + 2;
/// Files dropped on the bin (lParam = Box<Vec<PathBuf>>).
const WM_DROPPED: u32 = WM_APP + 3;
const TIMER_QUERY: usize = 1;
/// The bin's PIDL (free with CoTaskMemFree); the known-folder ID is the
/// reliable way to address it (parsing "::{645FF040-...}" was refused).
fn bin_pidl() -> Option<*mut windows_sys::Win32::UI::Shell::Common::ITEMIDLIST> {
    use windows_sys::Win32::UI::Shell::{FOLDERID_RecycleBinFolder, SHGetKnownFolderIDList};
    let mut pidl = null_mut();
    // SAFETY: out-pointer; the caller frees the PIDL.
    (unsafe { SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, null_mut(), &mut pidl) } >= 0 && !pidl.is_null()).then_some(pidl)
}
const SIID_RECYCLER: i32 = 31;
const SIID_RECYCLERFULL: i32 = 32;

struct State {
    items: i64,
    bytes: i64,
    /// Mouse over the strip / a drag over it.
    hover: bool,
    drop_hover: bool,
    /// Display name of the bin ("Papierkorb").
    name: String,
    notify: u32,
    /// Kept alive while registered.
    _target: Option<IDropTarget>,
}

pub fn register(instance: windows_sys::Win32::Foundation::HINSTANCE) {
    // SAFETY: plain class registration.
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc_),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            lpszClassName: CLASS,
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
    }
}

/// Create the strip (a child of the main window; placed by its layout).
pub unsafe fn create(parent: HWND, instance: windows_sys::Win32::Foundation::HINSTANCE) -> HWND {
    let hwnd = CreateWindowExW(0, CLASS, null(), WS_CHILD | WS_VISIBLE, 0, 0, 0, 0, parent, null_mut(), instance, null());
    let name = display_name();
    let target: IDropTarget = BinDrop { owner: hwnd as isize, files: RefCell::default() }.into();
    let _ = windows::Win32::System::Ole::RegisterDragDrop(crate::wh(hwnd), &target);
    let state = Box::new(State { items: 0, bytes: 0, hover: false, drop_hover: false, name, notify: 0, _target: Some(target) });
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
    watch(hwnd);
    query(hwnd);
    hwnd
}

/// The bin's name as Explorer shows it ("Papierkorb"); Hyas's own text if the
/// shell has none or Hyas runs in another language than Windows.
fn display_name() -> String {
    use windows_sys::Win32::UI::Shell::{SHGetNameFromIDList, SIGDN_NORMALDISPLAY};
    let fallback = || crate::tr::t("Recycle Bin").to_owned();
    if crate::tr::lang() != crate::tr::system() {
        return fallback();
    }
    // SAFETY: the PIDL and the returned string are freed with the COM allocator.
    unsafe {
        let Some(pidl) = bin_pidl() else { return fallback() };
        let mut name = null_mut();
        let ok = SHGetNameFromIDList(pidl, SIGDN_NORMALDISPLAY, &mut name) >= 0;
        windows_sys::Win32::System::Com::CoTaskMemFree(pidl as *const _);
        if !ok || name.is_null() {
            return fallback();
        }
        let len = (0..).take_while(|&i| *name.add(i) != 0).count();
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(name, len));
        windows_sys::Win32::System::Com::CoTaskMemFree(name as *const _);
        text
    }
}

// ── the bin as a pane location ──────────────────────────────────────────────

/// A tab showing the bin has this path (the bin's shell parsing name).
pub const PATH: &str = "::{645FF040-5081-101B-9F08-08002B30309D}";

pub fn is_bin(path: &std::path::Path) -> bool {
    path.as_os_str().eq_ignore_ascii_case(PATH)
}

thread_local! {
    static NAME: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The bin's display name, cached (tab titles ask on every paint).
pub fn name() -> String {
    NAME.with(|n| n.borrow_mut().get_or_insert_with(display_name).clone())
}

/// Typed into the address bar: the bin's name, `shell:RecycleBinFolder` or its parsing name.
pub fn is_typed_bin(text: &str) -> bool {
    text.eq_ignore_ascii_case(&name()) || text.eq_ignore_ascii_case("shell:RecycleBinFolder") || text.eq_ignore_ascii_case(PATH)
}

/// The bin's items (all drives), sorted like a folder.
pub fn list(sort: &(crate::model::file_entry::SortColumn, crate::model::file_entry::SortDir), order: crate::model::pane::FolderOrder) -> Vec<crate::model::file_entry::FileEntry> {
    let mut entries = crate::backend::fs::recycle_bin::read_recycle_bin(&sort.0, &sort.1);
    crate::backend::fs::list::sort_entries(&mut entries, &sort.0, &sort.1, order);
    entries
}

/// Put items back where they were deleted from. Returns a message per failure.
#[allow(clippy::disallowed_methods)] // reason: runs on a worker (Pane::bin_restore)
pub fn restore(entries: &[crate::model::file_entry::FileEntry]) -> Vec<String> {
    let mut failed = Vec::new();
    for entry in entries {
        let Some(info) = entry.recycle_info() else { continue };
        let original = &info.original_path;
        if original.exists() {
            failed.push(crate::tr::f("{} already exists.", &[&original.display()]));
            continue;
        }
        if let Some(parent) = original.parent() {
            let _ = std::fs::create_dir_all(parent); // its folder may have been deleted too
        }
        match std::fs::rename(entry.path(), original) {
            Ok(()) => {
                let _ = std::fs::remove_file(&info.i_file);
            }
            Err(error) => failed.push(crate::tr::f("Could not restore {}.\n\n{}", &[&original.display(), &error])),
        }
    }
    failed
}

/// Remove items from the bin for good. Returns a message per failure.
#[allow(clippy::disallowed_methods)] // reason: runs on a worker (Pane::bin_delete)
pub fn delete_forever(entries: &[crate::model::file_entry::FileEntry]) -> Vec<String> {
    let mut failed = Vec::new();
    for entry in entries {
        let Some(info) = entry.recycle_info() else { continue };
        let path = entry.path();
        let result = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        match result {
            Ok(()) => {
                let _ = std::fs::remove_file(&info.i_file);
            }
            Err(error) => failed.push(crate::tr::f("Could not delete {}.\n\n{}", &[&entry.name, &error])),
        }
    }
    failed
}

/// Hyas changed the bin itself (restore, delete for good): update the strip.
pub fn changed(main: HWND) {
    // SAFETY: plain window lookup and post.
    unsafe {
        let strip = FindWindowExW(main, null_mut(), CLASS, null());
        if !strip.is_null() {
            PostMessageW(strip, WM_CHANGED, 0, 0);
        }
    }
}

/// Windows' own "Empty Recycle Bin" (its confirmation and progress).
pub fn empty(owner: HWND) {
    // SAFETY: null root = every drive's bin.
    unsafe { windows_sys::Win32::UI::Shell::SHEmptyRecycleBinW(owner, null(), 0) };
}

/// After a language change.
pub fn relabel(hwnd: HWND) {
    NAME.with(|n| *n.borrow_mut() = None);
    if let Some(s) = state(hwnd) {
        s.name = display_name();
        // SAFETY: our own window.
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

fn state<'a>(hwnd: HWND) -> Option<&'a mut State> {
    // SAFETY: GWLP_USERDATA holds the Box<State> until WM_DESTROY.
    unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State).as_mut() }
}

/// Ask the shell to tell us about changes in the bin (deletes from anywhere, emptying).
unsafe fn watch(hwnd: HWND) {
    use windows_sys::Win32::UI::Shell::{SHChangeNotifyRegister, SHChangeNotifyEntry, SHCNE_ALLEVENTS, SHCNRF_InterruptLevel, SHCNRF_NewDelivery, SHCNRF_ShellLevel};
    let Some(pidl) = bin_pidl() else { return };
    let entry = SHChangeNotifyEntry { pidl, fRecursive: 1 };
    let id = SHChangeNotifyRegister(hwnd, SHCNRF_ShellLevel | SHCNRF_InterruptLevel | SHCNRF_NewDelivery, SHCNE_ALLEVENTS as i32, WM_CHANGED, 1, &entry);
    windows_sys::Win32::System::Com::CoTaskMemFree(pidl as *const _);
    if let Some(s) = state(hwnd) {
        s.notify = id;
    }
}

/// Count the bin's items off the UI thread (it touches every drive's bin).
fn query(hwnd: HWND) {
    let target = hwnd as isize;
    std::thread::Builder::new()
        .name("hyas-bin".into())
        .spawn(move || {
            let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, i64Size: 0, i64NumItems: 0 };
            // SAFETY: null root = all drives' bins; posting to a stale window just fails.
            unsafe {
                if SHQueryRecycleBinW(null(), &mut info) >= 0 {
                    PostMessageW(target as HWND, WM_STATE, info.i64NumItems as usize, info.i64Size as isize);
                }
            }
        })
        .ok();
}

/// The bin's stock icon, full or empty (small, like the tree's icons).
unsafe fn icon(full: bool) -> HICON {
    let mut info: SHSTOCKICONINFO = std::mem::zeroed();
    info.cbSize = size_of::<SHSTOCKICONINFO>() as u32;
    let id = if full { SIID_RECYCLERFULL } else { SIID_RECYCLER };
    if SHGetStockIconInfo(id, SHGSI_ICON | SHGSI_SMALLICON, &mut info) < 0 {
        return null_mut();
    }
    info.hIcon
}

unsafe fn paint(hwnd: HWND, s: &State) {
    let Some(app) = app_ref(GetParent(hwnd)) else { return };
    let (dpi, dark) = (app.ctx.dpi, app.ctx.dark);
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let screen = BeginPaint(hwnd, &mut ps);
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    let hdc = CreateCompatibleDC(screen);
    let bitmap = CreateCompatibleBitmap(screen, rc.right.max(1), rc.bottom.max(1));
    let old_bitmap = SelectObject(hdc, bitmap);
    let old_font = SelectObject(hdc, app.ctx.font);
    SetBkMode(hdc, TRANSPARENT as i32);
    // A solid band of its own, a shade off the sidebar; lighter while hovered or dragged over.
    let lit = s.hover || s.drop_hover;
    let (bg, line, fg, muted) = if dark {
        (if lit { theme::rgb(58, 58, 58) } else { theme::rgb(44, 44, 44) }, theme::rgb(70, 70, 70), theme::DARK.text, theme::rgb(160, 160, 160))
    } else {
        (if lit { theme::rgb(218, 218, 218) } else { theme::rgb(232, 232, 232) }, theme::rgb(205, 205, 205), theme::LIGHT.text, theme::rgb(100, 100, 100))
    };
    let fill = |r: &RECT, c: u32| {
        let brush = CreateSolidBrush(c);
        FillRect(hdc, r, brush);
        DeleteObject(brush);
    };
    fill(&rc, bg);
    fill(&RECT { bottom: scale(1, dpi).max(1), ..rc }, line);
    let size = scale(16, dpi);
    let pad = scale(12, dpi);
    let icon = icon(s.items > 0);
    if !icon.is_null() {
        DrawIconEx(hdc, pad, (rc.bottom - size) / 2, icon, size, size, 0, null_mut(), DI_NORMAL);
        DestroyIcon(icon);
    }
    let mut text_rc = RECT { left: pad + size + scale(8, dpi), right: rc.right - pad, ..rc };
    let draw = |hdc: HDC, t: &str, r: &mut RECT, color: u32, flags: u32| {
        let w = wide(t);
        if w.len() > 1 {
            SetTextColor(hdc, color);
            DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, r, flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        }
    };
    draw(hdc, &s.name, &mut text_rc, fg, DT_LEFT);
    if s.items > 0 {
        let count = crate::tr::f("{} items", &[&s.items]);
        draw(hdc, &count, &mut text_rc, muted, DT_RIGHT);
    }
    BitBlt(screen, 0, 0, rc.right, rc.bottom, hdc, 0, 0, SRCCOPY);
    SelectObject(hdc, old_font);
    SelectObject(hdc, old_bitmap);
    DeleteObject(bitmap);
    DeleteDC(hdc);
    EndPaint(hwnd, &ps);
}

/// The bin's own shell context menu (Open, Empty Recycle Bin, Properties, ...).
unsafe fn menu(hwnd: HWND, x: i32, y: i32) {
    let owner = GetParent(hwnd);
    let pt = windows::Win32::Foundation::POINT { x, y };
    let desktop = dirs::desktop_dir().unwrap_or_default();
    let picked = crate::shellops::recycle_bin_menu(crate::wh(owner))
        .and_then(|m| crate::shellops::show_menu(crate::wh(owner), m, &desktop, pt, false, &[], None));
    if let (Err(error), Some(app)) = (picked, app_ref(owner)) {
        app.ctx.log(format_args!("recycle bin menu failed: {error}"));
    }
    query(hwnd);
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(s) = state(hwnd) else { return DefWindowProcW(hwnd, msg, wp, lp) };
    match msg {
        WM_PAINT => {
            paint(hwnd, s);
            0
        }
        WM_ERASEBKGND => 1,
        WM_STATE => {
            let (items, bytes) = (wp as i64, lp as i64);
            if (items, bytes) != (s.items, s.bytes) {
                (s.items, s.bytes) = (items, bytes);
                InvalidateRect(hwnd, null(), 0);
                // Panes showing the bin follow it (deletes elsewhere, emptying).
                with_app(GetParent(hwnd), |app| {
                    for i in 0..app.panes.len() {
                        if !app.panes[i].tabs.is_empty() && app.panes[i].in_bin() {
                            let (p, ctx) = app.pane_ctx(i);
                            p.refresh(ctx);
                        }
                    }
                });
            }
            0
        }
        WM_CHANGED => {
            // A delete of many files sends many: count once things settle.
            SetTimer(hwnd, TIMER_QUERY, 300, None);
            0
        }
        WM_TIMER if wp == TIMER_QUERY => {
            KillTimer(hwnd, TIMER_QUERY);
            query(hwnd);
            0
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            let over = msg == WM_MOUSEMOVE;
            if s.hover != over {
                s.hover = over;
                InvalidateRect(hwnd, null(), 0);
            }
            if over {
                let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut tme);
            }
            0
        }
        WM_LBUTTONUP => {
            // Open the bin in the active pane.
            with_app(GetParent(hwnd), |app| {
                let i = app.active_pane;
                let (p, ctx) = app.pane_ctx(i);
                p.navigate(ctx, PathBuf::from(PATH), crate::pane::Nav::Push, None);
                unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(p.list) };
                app.after_change();
            });
            0
        }
        WM_RBUTTONUP => {
            let mut pt = POINT { x: i32::from(lp as u16 as i16), y: i32::from((lp >> 16) as u16 as i16) };
            ClientToScreen(hwnd, &mut pt);
            menu(hwnd, pt.x, pt.y);
            0
        }
        WM_DROPPED => {
            let files = *Box::from_raw(lp as *mut Vec<PathBuf>);
            with_app(GetParent(hwnd), move |app| {
                crate::pane::delete_paths(&mut app.ctx, files, false);
                app.after_change();
            });
            0
        }
        WM_DESTROY => {
            if s.notify != 0 {
                windows_sys::Win32::UI::Shell::SHChangeNotifyDeregister(s.notify);
            }
            let _ = windows::Win32::System::Ole::RevokeDragDrop(crate::wh(hwnd));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(s as *mut State));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Drop target: files dragged onto the bin are recycled (recorded for undo).
#[implement(IDropTarget)]
struct BinDrop {
    owner: isize,
    files: RefCell<Vec<PathBuf>>,
}

impl BinDrop_Impl {
    fn set_hover(&self, on: bool) {
        let hwnd = self.owner as HWND;
        if let Some(s) = state(hwnd) {
            s.drop_hover = on;
            // SAFETY: our own window.
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
    }
}

impl IDropTarget_Impl for BinDrop_Impl {
    fn DragEnter(&self, data: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let files = data.as_ref().map(crate::shellops::dropped_files).unwrap_or_default();
        let any = !files.is_empty();
        *self.files.borrow_mut() = files;
        self.set_hover(any);
        // SAFETY: the caller's out-pointer.
        unsafe { *effect = if any { DROPEFFECT_MOVE } else { DROPEFFECT_NONE } };
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        // SAFETY: the caller's out-pointer.
        unsafe { *effect = if self.files.borrow().is_empty() { DROPEFFECT_NONE } else { DROPEFFECT_MOVE } };
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        self.files.borrow_mut().clear();
        self.set_hover(false);
        Ok(())
    }

    fn Drop(&self, _: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let files = std::mem::take(&mut *self.files.borrow_mut());
        self.set_hover(false);
        // SAFETY: the caller's out-pointer; the box is freed by the receiver (or here on failure).
        unsafe {
            // NONE: the source must not delete anything itself; recycling runs after Drop returns.
            *effect = DROPEFFECT_NONE;
            if !files.is_empty() {
                let boxed = Box::into_raw(Box::new(files));
                if PostMessageW(self.owner as HWND, WM_DROPPED, 0, boxed as isize) == 0 {
                    drop(Box::from_raw(boxed));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // reason: tests set up and remove temp files
mod tests {
    use super::*;

    /// The bin's menu, name and drop target work without touching any file:
    /// a drag over the strip offers Move, and Drop reports NONE to the source.
    #[test]
    fn bin_menu_name_and_drop_target() {
        unsafe { windows::Win32::System::Ole::OleInitialize(None).unwrap() };
        assert!(crate::shellops::recycle_bin_menu(windows::Win32::Foundation::HWND::default()).is_ok());
        assert!(bin_pidl().is_some());
        assert!(!display_name().is_empty());
        let dir = std::env::temp_dir().join(format!("hyas-bin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        // No owner window: the drop is not posted anywhere, so nothing is recycled.
        let target: IDropTarget = BinDrop { owner: 0, files: RefCell::default() }.into();
        let data: IDataObject = crate::shellops::items(windows::Win32::Foundation::HWND::default(), &dir, &["a.txt".to_owned()]).unwrap();
        let mut effect = DROPEFFECT(DROPEFFECT_MOVE.0 | windows::Win32::System::Ole::DROPEFFECT_COPY.0);
        unsafe {
            target.DragEnter(&data, MODIFIERKEYS_FLAGS(1), POINTL::default(), &mut effect).unwrap();
            assert_eq!(effect, DROPEFFECT_MOVE);
            target.Drop(&data, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut effect).unwrap();
        }
        assert_eq!(effect, DROPEFFECT_NONE);
        assert!(dir.join("a.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A bin item as the core lists it, made of plain temp files ($R content, $I metadata).
    fn fake_item(bin: &std::path::Path, id: &str, original: PathBuf) -> crate::model::file_entry::FileEntry {
        use crate::model::file_entry::{FileEntryData, FileKind, RecycleBinInfo};
        let (r, i) = (bin.join(format!("$R{id}.txt")), bin.join(format!("$I{id}.txt")));
        std::fs::write(&r, b"content").unwrap();
        std::fs::write(&i, b"meta").unwrap();
        FileEntryData {
            name: original.file_name().unwrap().to_string_lossy().as_ref().into(),
            path: r,
            kind: FileKind::File,
            size: Some(7),
            modified: None,
            is_hidden: false,
            is_symlink: false,
            recycle_info: Some(RecycleBinInfo { original_path: original, deleted_at: std::time::SystemTime::now(), i_file: i }),
        }
        .into()
    }

    /// Restore puts the file back (re-creating its folder) and drops the $I file;
    /// an existing original blocks it; delete-forever removes both files.
    #[test]
    fn restore_and_delete_forever_on_fake_bin_files() {
        let root = std::env::temp_dir().join(format!("hyas-binops-{}", std::process::id()));
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let back = root.join("gone").join("a.txt"); // its folder no longer exists
        let a = fake_item(&bin, "AAA", back.clone());
        assert!(restore(std::slice::from_ref(&a)).is_empty());
        assert_eq!(std::fs::read(&back).unwrap(), b"content");
        assert!(!bin.join("$RAAA.txt").exists() && !bin.join("$IAAA.txt").exists());

        let b = fake_item(&bin, "BBB", back.clone()); // same original: already exists again
        assert_eq!(restore(std::slice::from_ref(&b)).len(), 1);
        assert!(bin.join("$RBBB.txt").exists());

        assert!(delete_forever(&[b]).is_empty());
        assert!(!bin.join("$RBBB.txt").exists() && !bin.join("$IBBB.txt").exists());
        assert!(back.exists(), "the restored file is untouched");
        let _ = std::fs::remove_dir_all(&root);
    }
}
