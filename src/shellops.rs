//! File operations through the Windows shell itself, so behaviour matches
//! Explorer exactly: Recycle Bin, progress and conflict dialogs, undo history,
//! shell extensions in the context menu, drag & drop with drag images.

use std::ffi::CStr;
use std::path::Path;

use windows::core::{Interface, Result, HSTRING, PCSTR, PCWSTR, PSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IDataObject, CLSCTX_ALL};
use windows::Win32::System::Ole::{IDropTarget, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    FileOperation, IContextMenu, IContextMenu2, IContextMenu3, IFileOperation, IShellFolder, IShellItem,
    SHBindToObject, SHCreateItemFromParsingName, SHDoDragDrop, SHParseDisplayName, CMF_CANRENAME, CMF_EXPLORE,
    CMF_EXTENDEDVERBS, CMF_NORMAL, CMIC_MASK_CONTROL_DOWN, CMIC_MASK_PTINVOKE, CMIC_MASK_SHIFT_DOWN,
    CMINVOKECOMMANDINFO, CMINVOKECOMMANDINFOEX, FOF_ALLOWUNDO, GCS_VERBA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, TrackPopupMenuEx, HMENU, SW_SHOWNORMAL, TPM_RETURNCMD, TPM_RIGHTBUTTON,
};

/// Not exported by the windows crate (same bit as SEE_MASK_UNICODE).
const CMIC_MASK_UNICODE: u32 = 0x4000;

/// An owned PIDL.
struct Pidl(*mut ITEMIDLIST);

impl Drop for Pidl {
    fn drop(&mut self) {
        // SAFETY: allocated by the shell with the COM task allocator.
        unsafe { CoTaskMemFree(Some(self.0 as *const _)) };
    }
}

fn hstring(path: &Path) -> HSTRING {
    HSTRING::from(path.as_os_str())
}

/// The shell folder object for a file-system directory.
fn folder(path: &Path) -> Result<IShellFolder> {
    let mut pidl = std::ptr::null_mut();
    // SAFETY: out-pointer receives a PIDL we free via `Pidl`.
    unsafe {
        SHParseDisplayName(&hstring(path), None, &mut pidl, 0, None)?;
        let pidl = Pidl(pidl);
        SHBindToObject(None, pidl.0, None)
    }
}

/// UI object (`IContextMenu`, `IDataObject`, ...) for `names` inside `dir`.
/// Names may be relative paths (search results from subfolders).
pub fn items<T: Interface>(hwnd: HWND, dir: &Path, names: &[String]) -> Result<T> {
    if names.iter().any(|n| n.contains(['\\', '/'])) {
        return items_anywhere(dir, names);
    }
    let folder = folder(dir)?;
    let mut children = Vec::with_capacity(names.len());
    for name in names {
        let mut pidl = std::ptr::null_mut();
        let mut attributes = 0u32;
        // SAFETY: relative parse inside the bound folder; PIDL freed via `Pidl`.
        unsafe { folder.ParseDisplayName(hwnd, None, &HSTRING::from(name.as_str()), None, &mut pidl, &mut attributes)? };
        children.push(Pidl(pidl));
    }
    let raw: Vec<*const ITEMIDLIST> = children.iter().map(|p| p.0 as *const _).collect();
    // SAFETY: child PIDLs stay alive for the call.
    unsafe { folder.GetUIObjectOf(hwnd, &raw, None) }
}

/// Items in different folders: an absolute shell item array bound to the handler.
fn items_anywhere<T: Interface>(dir: &Path, names: &[String]) -> Result<T> {
    use windows::Win32::UI::Shell::{SHCreateShellItemArrayFromIDLists, BHID_SFUIObject};
    let mut pidls = Vec::with_capacity(names.len());
    for name in names {
        let mut pidl = std::ptr::null_mut();
        // SAFETY: out-pointer receives a PIDL we free via `Pidl`.
        unsafe { SHParseDisplayName(&hstring(&dir.join(name)), None, &mut pidl, 0, None)? };
        pidls.push(Pidl(pidl));
    }
    let raw: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| p.0 as *const _).collect();
    // SAFETY: PIDLs stay alive for the calls.
    unsafe {
        let array = SHCreateShellItemArrayFromIDLists(&raw)?;
        array.BindToHandler(None, &BHID_SFUIObject)
    }
}

/// Context menu of the folder background (New, Paste, Properties, ...).
pub fn background_menu(hwnd: HWND, dir: &Path) -> Result<IContextMenu> {
    // SAFETY: plain COM call.
    unsafe { folder(dir)?.CreateViewObject(hwnd) }
}

/// The folder's own drop target: performs copy/move/link like Explorer does.
pub fn drop_target(hwnd: HWND, dir: &Path) -> Result<IDropTarget> {
    // SAFETY: plain COM call.
    unsafe { folder(dir)?.CreateViewObject(hwnd) }
}

fn invoke(hwnd: HWND, menu: &IContextMenu, verb: PCSTR, dir: &Path, pt: Option<POINT>, shift: bool, ctrl: bool) -> Result<()> {
    let dir = hstring(dir);
    let mut info = CMINVOKECOMMANDINFOEX {
        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
        fMask: CMIC_MASK_UNICODE,
        hwnd,
        lpVerb: verb,
        nShow: SW_SHOWNORMAL.0,
        lpDirectoryW: PCWSTR(dir.as_ptr()),
        ..Default::default()
    };
    // Integer verbs (menu ids) have no wide twin; string verbs need one for UNICODE.
    let wide_verb: Option<HSTRING> = (verb.0 as usize > 0xFFFF)
        // SAFETY: string verbs are NUL-terminated ASCII.
        .then(|| HSTRING::from(unsafe { CStr::from_ptr(verb.0.cast()) }.to_string_lossy().as_ref()));
    info.lpVerbW = match &wide_verb {
        Some(w) => PCWSTR(w.as_ptr()),
        None => PCWSTR(verb.0.cast()),
    };
    if let Some(pt) = pt {
        info.fMask |= CMIC_MASK_PTINVOKE;
        info.ptInvoke = pt;
    }
    if shift {
        info.fMask |= CMIC_MASK_SHIFT_DOWN;
    }
    if ctrl {
        info.fMask |= CMIC_MASK_CONTROL_DOWN;
    }
    // SAFETY: info outlives the call; EX layout starts with CMINVOKECOMMANDINFO.
    unsafe { menu.InvokeCommand((&raw const info).cast::<CMINVOKECOMMANDINFO>()) }
}

/// Run a canonical verb ("copy", "cut", "paste", "delete", "properties") without showing a menu.
pub fn run_verb(hwnd: HWND, menu: &IContextMenu, verb: &CStr, dir: &Path, shift: bool) -> Result<()> {
    // SAFETY: the temporary menu is destroyed after use.
    unsafe {
        let hmenu = CreatePopupMenu()?;
        let _ = menu.QueryContextMenu(hmenu, 0, 1, 0x7FFF, CMF_NORMAL);
        let result = invoke(hwnd, menu, PCSTR(verb.as_ptr().cast()), dir, None, shift, false);
        let _ = DestroyMenu(hmenu);
        result
    }
}

/// What the user picked from a shown context menu.
pub enum Picked {
    None,
    /// Inline rename has to be done by the view itself.
    Rename,
    /// "Delete" (true with Shift: permanently) and "Paste" are left to the
    /// caller, which runs them as recorded (undoable) operations.
    Delete(bool),
    Paste,
    Done,
    /// A shell command that made these new items in the watched folder ("New", "Paste shortcut").
    Created(Vec<std::path::PathBuf>),
    /// One of the caller's own items (ids from `CUSTOM_FIRST`).
    Custom(u32),
}

/// Ids at or above this belong to the caller's extra items, not the shell.
pub const CUSTOM_FIRST: u32 = 0x8000;

/// Caller items: `Item` goes below the shell's own entries, the `Top…`
/// ones (in order, followed by a separator) above them.
pub enum Extra<'a> {
    Item(u32, &'a str),
    /// id, text, enabled
    Top(u32, &'a str, bool),
    TopSubmenu(isize, &'a str),
    TopSeparator,
}

impl Extra<'_> {
    const fn is_top(&self) -> bool {
        matches!(self, Self::Top(..) | Self::TopSubmenu(..) | Self::TopSeparator)
    }
}

thread_local! {
    /// The shell menu while it is open. Not a `&mut` field the caller lends us:
    /// the compiler may drop a store through `&mut` that nothing visibly reads
    /// before it is overwritten, and then the window procedure found no menu
    /// ("New" stayed empty).
    static ACTIVE: std::cell::RefCell<Option<IContextMenu>> = const { std::cell::RefCell::new(None) };
}

/// The open shell context menu, for forwarding owner-draw/submenu messages.
pub fn active_menu() -> Option<IContextMenu> {
    ACTIVE.with(|a| a.borrow().clone())
}

/// Context menu of one item given by full path (sidebar folders, drives).
pub fn path_menu(hwnd: HWND, path: &Path) -> Result<IContextMenu> {
    use windows::Win32::UI::Shell::SHBindToParent;
    let mut pidl = std::ptr::null_mut();
    // SAFETY: the PIDL is freed via `Pidl`; `last` points into it.
    unsafe {
        SHParseDisplayName(&hstring(path), None, &mut pidl, 0, None)?;
        let pidl = Pidl(pidl);
        let mut last = std::ptr::null_mut();
        let parent: IShellFolder = SHBindToParent(pidl.0, Some(&mut last))?;
        parent.GetUIObjectOf(hwnd, &[last as *const ITEMIDLIST], None)
    }
}

/// The Recycle Bin's own context menu (Open, Empty Recycle Bin, Properties).
pub fn recycle_bin_menu(hwnd: HWND) -> Result<IContextMenu> {
    use windows::Win32::UI::Shell::{FOLDERID_RecycleBinFolder, SHBindToParent, SHGetKnownFolderIDList};
    // SAFETY: the PIDL is freed via `Pidl`; `last` points into it.
    unsafe {
        let pidl = Pidl(SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None)?);
        let mut last = std::ptr::null_mut();
        let parent: IShellFolder = SHBindToParent(pidl.0, Some(&mut last))?;
        parent.GetUIObjectOf(hwnd, &[last as *const ITEMIDLIST], None)
    }
}

/// Show `menu` at `pt` (screen coordinates); while it is open, `active_menu`
/// returns it so the owner window can forward owner-draw/submenu messages.
/// With `watch`, items a shell command creates there come back as `Picked::Created`.
pub fn show_menu(hwnd: HWND, menu: IContextMenu, dir: &Path, pt: POINT, extended: bool, extra: &[Extra], watch: Option<&Path>) -> Result<Picked> {
    use windows::Win32::UI::WindowsAndMessaging::{AppendMenuW, InsertMenuW, MF_BYPOSITION, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING};
    // SAFETY: the menu handle is destroyed on every path below.
    unsafe {
        let hmenu: HMENU = CreatePopupMenu()?;
        let mut flags = CMF_NORMAL | CMF_EXPLORE | CMF_CANRENAME;
        if extended {
            flags |= CMF_EXTENDEDVERBS;
        }
        let _ = menu.QueryContextMenu(hmenu, 0, 1, 0x7FFF, flags);
        if watch.is_some() {
            drop_empty_submenus(&menu, hmenu);
        }
        let mut top = 0;
        for e in extra.iter().filter(|e| e.is_top()) {
            let _ = match e {
                Extra::Top(id, text, enabled) => {
                    let grayed = if *enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
                    InsertMenuW(hmenu, top, MF_BYPOSITION | grayed, *id as usize, &HSTRING::from(*text))
                }
                Extra::TopSubmenu(menu, text) => InsertMenuW(hmenu, top, MF_BYPOSITION | MF_POPUP, *menu as usize, &HSTRING::from(*text)),
                _ => InsertMenuW(hmenu, top, MF_BYPOSITION | MF_SEPARATOR, 0, None),
            };
            top += 1;
        }
        if top > 0 {
            let _ = InsertMenuW(hmenu, top, MF_BYPOSITION | MF_SEPARATOR, 0, None);
        }
        if extra.iter().any(|e| !e.is_top()) {
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);
            for e in extra {
                let _ = match e {
                    Extra::Item(id, text) => AppendMenuW(hmenu, MF_STRING, *id as usize, &HSTRING::from(*text)),
                    _ => Ok(()),
                };
            }
        }
        ACTIVE.with(|a| *a.borrow_mut() = Some(menu.clone()));
        let cmd = TrackPopupMenuEx(hmenu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, pt.x, pt.y, hwnd, None).0 as u32;
        ACTIVE.with(|a| *a.borrow_mut() = None);
        let result = if cmd == 0 {
            Ok(Picked::None)
        } else if cmd >= CUSTOM_FIRST {
            Ok(Picked::Custom(cmd))
        } else {
            let id = (cmd - 1) as usize;
            let mut verb = [0u8; 64];
            let verb = if menu.GetCommandString(id, GCS_VERBA, None, PSTR(verb.as_mut_ptr()), verb.len() as u32).is_ok() {
                CStr::from_bytes_until_nul(&verb).map(|v| v.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
            } else {
                String::new()
            };
            let shift = windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) < 0;
            let ctrl = windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x11) < 0;
            match verb.as_str() {
                "rename" => Ok(Picked::Rename),
                "delete" => Ok(Picked::Delete(shift)),
                "paste" => Ok(Picked::Paste),
                _ => {
                    let before = watch.map(names_in);
                    invoke(hwnd, &menu, PCSTR(id as *const u8), dir, Some(pt), shift, ctrl).map(|()| match (watch, before) {
                        (Some(dir), Some(before)) => {
                            let created: Vec<_> = names_in(dir).into_iter().filter(|n| !before.contains(n)).map(|n| dir.join(n)).collect();
                            if created.is_empty() { Picked::Done } else { Picked::Created(created) }
                        }
                        _ => Picked::Done,
                    })
                }
            }
        };
        let _ = DestroyMenu(hmenu);
        result
    }
}

/// "Paste shortcut": the clipboard's items dropped as links on `dir`'s own drop
/// target, so the shell names them like Explorer. Returns the shortcuts made.
pub fn paste_shortcuts(hwnd: HWND, dir: &Path) -> Result<Vec<std::path::PathBuf>> {
    use windows::Win32::Foundation::POINTL;
    use windows::Win32::System::Ole::OleGetClipboard;
    use windows::Win32::System::SystemServices::{MK_CONTROL, MK_LBUTTON, MK_SHIFT, MODIFIERKEYS_FLAGS};
    let before = names_in(dir);
    // SAFETY: plain OLE calls; Ctrl+Shift is the shell's "create link" drop.
    unsafe {
        let data = OleGetClipboard()?;
        let target = drop_target(hwnd, dir)?;
        let link = MODIFIERKEYS_FLAGS(MK_CONTROL.0 | MK_SHIFT.0);
        let mut effect = DROPEFFECT_LINK;
        target.DragEnter(&data, MODIFIERKEYS_FLAGS(link.0 | MK_LBUTTON.0), POINTL::default(), &mut effect)?;
        if effect.0 & DROPEFFECT_LINK.0 == 0 {
            let _ = target.DragLeave();
            return Ok(Vec::new());
        }
        let mut effect = DROPEFFECT_LINK;
        target.Drop(&data, link, POINTL::default(), &mut effect)?;
    }
    Ok(names_in(dir).into_iter().filter(|n| !before.contains(n)).map(|n| dir.join(n)).collect())
}

/// On a folder background (only there: an item menu could fill twice), remove
/// submenus that stay empty once initialised: outside Explorer's own window
/// "Give access to" has nothing to offer for the folder.
///
/// # Safety
/// `hmenu` must be the menu `menu` was queried into.
unsafe fn drop_empty_submenus(menu: &IContextMenu, hmenu: HMENU) {
    use windows::Win32::UI::WindowsAndMessaging::{DeleteMenu, GetMenuItemCount, GetSubMenu, MF_BYPOSITION, WM_INITMENUPOPUP};
    for i in (0..GetMenuItemCount(Some(hmenu)).max(0)).rev() {
        let sub = GetSubMenu(hmenu, i);
        // Both "New" and "Give access to" start with a placeholder; filled, only the latter ends up empty.
        if !sub.is_invalid() {
            let _ = forward_menu_message(menu, WM_INITMENUPOPUP, sub.0 as usize, i as isize);
            if GetMenuItemCount(Some(sub)) == 0 {
                let _ = DeleteMenu(hmenu, i as u32, MF_BYPOSITION);
            }
        }
    }
    // A removed submenu can leave two separators in a row (or one at an end).
    let is_separator = |i: i32| {
        use windows::Win32::UI::WindowsAndMessaging::{GetMenuState, MF_SEPARATOR};
        GetMenuState(hmenu, i as u32, MF_BYPOSITION) & MF_SEPARATOR.0 != 0
    };
    let mut i = GetMenuItemCount(Some(hmenu)) - 1;
    while i >= 0 {
        let count = GetMenuItemCount(Some(hmenu));
        if is_separator(i) && (i == 0 || i == count - 1 || is_separator(i - 1)) {
            let _ = DeleteMenu(hmenu, i as u32, MF_BYPOSITION);
        }
        i -= 1;
    }
}

#[allow(clippy::disallowed_methods)] // reason: one folder's names around a menu command, which itself blocks
fn names_in(dir: &Path) -> std::collections::HashSet<std::ffi::OsString> {
    std::fs::read_dir(dir).map(|it| it.filter_map(|e| e.ok().map(|e| e.file_name())).collect()).unwrap_or_default()
}

/// Forward menu messages (owner-drawn icons, "Send to"/"Open with" submenus)
/// to the open context menu. Returns the result if the menu handled it.
pub fn forward_menu_message(menu: &IContextMenu, msg: u32, wp: usize, lp: isize) -> Option<isize> {
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    // SAFETY: plain COM calls with the message's own parameters.
    unsafe {
        if let Ok(m3) = menu.cast::<IContextMenu3>() {
            let mut result = LRESULT(0);
            return m3.HandleMenuMsg2(msg, WPARAM(wp), LPARAM(lp), Some(&mut result)).ok().map(|()| result.0);
        }
        if let Ok(m2) = menu.cast::<IContextMenu2>() {
            return m2.HandleMenuMsg(msg, WPARAM(wp), LPARAM(lp)).ok().map(|()| 0);
        }
    }
    None
}

/// Start a drag of `names` from `dir` (modal until the drop finishes).
pub fn drag_out(hwnd: HWND, dir: &Path, names: &[String]) -> Result<()> {
    let data: IDataObject = items(hwnd, dir, names)?;
    let allowed = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);
    // SAFETY: the shell supplies the drag source and drag image.
    unsafe { SHDoDragDrop(Some(hwnd), &data, None, allowed).map(|_| ()) }
}

/// Rename through IFileOperation (undoable, shows the shell's conflict dialogs).
pub fn rename(hwnd: HWND, path: &Path, new_name: &str) -> Result<()> {
    // SAFETY: plain COM calls.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&hstring(path), None)?;
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOwnerWindow(hwnd)?;
        op.SetOperationFlags(FOF_ALLOWUNDO)?;
        op.RenameItem(&item, &HSTRING::from(new_name), None)?;
        op.PerformOperations()
    }
}

// ── recorded file operations (toolbar, keys; feed the undo history) ─────────

/// What a recorded operation does with its items.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Recycle,
    Delete,
    Copy,
    Move,
}

type Done = std::rc::Rc<std::cell::RefCell<Vec<(std::path::PathBuf, std::path::PathBuf)>>>;

/// Collects `(source, result)` for every item the shell actually processed.
#[windows::core::implement(windows::Win32::UI::Shell::IFileOperationProgressSink)]
struct Sink {
    done: Done,
}

fn item_path(item: Option<&IShellItem>) -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Shell::SIGDN_FILESYSPATH;
    // SAFETY: the returned string is freed with the COM allocator.
    unsafe {
        let name = item?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        path.map(std::path::PathBuf::from)
    }
}

impl Sink {
    /// Skipped / failed items have no newly created item.
    fn record(&self, item: windows_core::Ref<'_, IShellItem>, created: windows_core::Ref<'_, IShellItem>) {
        if let (Some(from), true) = (item_path(item.as_ref()), created.as_ref().is_some()) {
            // A recycled item may not resolve to a file path; undo then searches the bin.
            self.done.borrow_mut().push((from, item_path(created.as_ref()).unwrap_or_default()));
        }
    }
}

#[allow(non_snake_case)]
impl windows::Win32::UI::Shell::IFileOperationProgressSink_Impl for Sink_Impl {
    fn StartOperations(&self) -> Result<()> { Ok(()) }
    fn FinishOperations(&self, _: windows_core::HRESULT) -> Result<()> { Ok(()) }
    fn PreRenameItem(&self, _: u32, _: windows_core::Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostRenameItem(&self, _: u32, _: windows_core::Ref<'_, IShellItem>, _: &PCWSTR, _: windows_core::HRESULT, _: windows_core::Ref<'_, IShellItem>) -> Result<()> { Ok(()) }
    fn PreMoveItem(&self, _: u32, _: windows_core::Ref<'_, IShellItem>, _: windows_core::Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostMoveItem(&self, _: u32, item: windows_core::Ref<'_, IShellItem>, _: windows_core::Ref<'_, IShellItem>, _: &PCWSTR, _: windows_core::HRESULT, created: windows_core::Ref<'_, IShellItem>) -> Result<()> {
        self.record(item, created);
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: windows_core::Ref<'_, IShellItem>, _: windows_core::Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostCopyItem(&self, _: u32, item: windows_core::Ref<'_, IShellItem>, _: windows_core::Ref<'_, IShellItem>, _: &PCWSTR, _: windows_core::HRESULT, created: windows_core::Ref<'_, IShellItem>) -> Result<()> {
        self.record(item, created);
        Ok(())
    }
    fn PreDeleteItem(&self, _: u32, _: windows_core::Ref<'_, IShellItem>) -> Result<()> { Ok(()) }
    fn PostDeleteItem(&self, _: u32, item: windows_core::Ref<'_, IShellItem>, _: windows_core::HRESULT, created: windows_core::Ref<'_, IShellItem>) -> Result<()> {
        self.record(item, created); // `created` is the item in the Recycle Bin; none when deleted for good
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: windows_core::Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostNewItem(&self, _: u32, _: windows_core::Ref<'_, IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: windows_core::HRESULT, _: windows_core::Ref<'_, IShellItem>) -> Result<()> { Ok(()) }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> { Ok(()) }
    fn ResetTimer(&self) -> Result<()> { Ok(()) }
    fn PauseTimer(&self) -> Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> Result<()> { Ok(()) }
}

/// Run one IFileOperation over `items` (source, and for Copy/Move the full
/// target path). Shows the shell's progress, confirmation and conflict dialogs.
/// Returns `(source, result)` for each item that was processed (Recycle: the
/// item's path in the Recycle Bin, possibly empty when it cannot be resolved).
pub fn file_op(hwnd: HWND, op: Op, items: &[(std::path::PathBuf, Option<std::path::PathBuf>)], rename_on_collision: bool) -> Result<Vec<(std::path::PathBuf, std::path::PathBuf)>> {
    use windows::Win32::UI::Shell::{IFileOperationProgressSink, FILEOPERATION_FLAGS, FOFX_RECYCLEONDELETE, FOF_RENAMEONCOLLISION};
    let done = Done::default();
    let sink: IFileOperationProgressSink = Sink { done: done.clone() }.into();
    // SAFETY: plain COM calls; the sink is unadvised before returning.
    unsafe {
        let fo: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        fo.SetOwnerWindow(hwnd)?;
        let mut flags = match op {
            Op::Recycle => FOF_ALLOWUNDO.0 | FOFX_RECYCLEONDELETE.0,
            Op::Delete => 0,
            Op::Copy | Op::Move => FOF_ALLOWUNDO.0,
        };
        if rename_on_collision {
            flags |= FOF_RENAMEONCOLLISION.0;
        }
        fo.SetOperationFlags(FILEOPERATION_FLAGS(flags))?;
        let cookie = fo.Advise(&sink)?;
        for (source, target) in items {
            let item: IShellItem = SHCreateItemFromParsingName(&hstring(source), None)?;
            match (op, target) {
                (Op::Recycle | Op::Delete, _) => fo.DeleteItem(&item, None)?,
                (_, Some(target)) => {
                    let folder: IShellItem = SHCreateItemFromParsingName(&hstring(target.parent().unwrap_or(target)), None)?;
                    let name = target.file_name().map(HSTRING::from);
                    let name = name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
                    if op == Op::Move {
                        fo.MoveItem(&item, &folder, name, None)?;
                    } else {
                        fo.CopyItem(&item, &folder, name, None)?;
                    }
                }
                _ => {}
            }
        }
        // Cancelling (or a failed item) is not an error: report what did happen.
        let _ = fo.PerformOperations();
        let _ = fo.Unadvise(cookie);
    }
    Ok(done.take())
}

/// A file operation that ran on its worker (`file_op_async`), for the undo
/// history: what was asked and what the shell actually did.
pub struct FileOpDone {
    pub op: Op,
    /// `(source, result)` per processed item, as `file_op` returns it.
    pub done: Vec<(std::path::PathBuf, std::path::PathBuf)>,
    /// Cut files were pasted: empty the clipboard if anything moved.
    pub clear_clipboard: bool,
    pub error: Option<String>,
}

/// `file_op` on its own thread: a long copy (and its progress and conflict
/// dialogs) must not run a message loop inside a UI handler, and Hyas stays
/// usable meanwhile. The result arrives as `msg` (lParam = Box<FileOpDone>).
pub fn file_op_async(owner: HWND, msg: u32, op: Op, items: Vec<(std::path::PathBuf, Option<std::path::PathBuf>)>, rename_on_collision: bool, clear_clipboard: bool) {
    let owner_raw = owner.0 as isize;
    std::thread::Builder::new()
        .name("hyas-file-op".into())
        .spawn(move || {
            use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
            let owner = HWND(owner_raw as *mut _);
            // SAFETY: an STA for this thread's shell calls; posting to a gone window just fails.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let result = file_op(owner, op, &items, rename_on_collision);
                let (done, error) = match result {
                    Ok(done) => (done, None),
                    Err(e) => (Vec::new(), Some(e.to_string())),
                };
                CoUninitialize();
                let boxed = Box::into_raw(Box::new(FileOpDone { op, done, clear_clipboard, error }));
                if windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(owner_raw as _, msg, 0, boxed as isize) == 0 {
                    drop(Box::from_raw(boxed));
                }
            }
        })
        .ok();
}

/// Folder picker for "Move to" / "Copy to", starting in `start`.
pub fn pick_folder(hwnd: HWND, title: &str, start: &Path) -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS};
    // SAFETY: plain COM calls.
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        dialog.SetOptions(dialog.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        dialog.SetTitle(&HSTRING::from(title)).ok()?;
        if let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&hstring(start), None) {
            let _ = dialog.SetFolder(&folder);
        }
        dialog.Show(Some(hwnd)).ok()?; // Err when cancelled
        item_path(Some(&dialog.GetResult().ok()?))
    }
}

pub const CF_HDROP: u32 = 15;

/// Files on the clipboard (CF_HDROP) and whether they were cut rather than copied.
pub fn clipboard_files(hwnd: HWND) -> Option<(Vec<std::path::PathBuf>, bool)> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    // SAFETY: the clipboard is opened and closed on every path; handles are owned by it.
    unsafe {
        if OpenClipboard(hwnd.0) == 0 {
            return None;
        }
        let drop = GetClipboardData(CF_HDROP);
        let files = if drop.is_null() { Vec::new() } else { hdrop_paths(drop) };
        let effect = GetClipboardData(RegisterClipboardFormatW(windows_sys::core::w!("Preferred DropEffect")));
        let mut cut = false;
        if !effect.is_null() {
            let p = GlobalLock(effect).cast::<u32>();
            if !p.is_null() {
                cut = *p & DROPEFFECT_MOVE.0 != 0;
                GlobalUnlock(effect);
            }
        }
        CloseClipboard();
        (!files.is_empty()).then_some((files, cut))
    }
}

/// The paths in a CF_HDROP handle.
///
/// # Safety
/// `drop` must be a valid HDROP.
unsafe fn hdrop_paths(drop: *mut core::ffi::c_void) -> Vec<std::path::PathBuf> {
    use windows_sys::Win32::UI::Shell::DragQueryFileW;
    (0..DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0))
        .map(|i| {
            let len = DragQueryFileW(drop, i, std::ptr::null_mut(), 0);
            let mut buf = vec![0u16; len as usize + 1];
            let n = DragQueryFileW(drop, i, buf.as_mut_ptr(), buf.len() as u32);
            std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]))
        })
        .collect()
}

/// File-system paths carried by dragged data (CF_HDROP); empty for other data
/// (virtual items such as mail attachments or files inside a zip).
pub fn dropped_files(data: &IDataObject) -> Vec<std::path::PathBuf> {
    use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
    use windows::Win32::System::Ole::ReleaseStgMedium;
    let format = FORMATETC { cfFormat: CF_HDROP as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    // SAFETY: the medium is released after its HGLOBAL has been read.
    unsafe {
        let Ok(mut medium) = data.GetData(&format) else { return Vec::new() };
        let files = if medium.tymed == TYMED_HGLOBAL.0 as u32 { hdrop_paths(medium.u.hGlobal.0) } else { Vec::new() };
        ReleaseStgMedium(&mut medium);
        files
    }
}

/// After pasting cut files, the clipboard must not offer them again.
pub fn clear_clipboard(hwnd: HWND) {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard};
    // SAFETY: plain clipboard calls.
    unsafe {
        if OpenClipboard(hwnd.0) != 0 {
            EmptyClipboard();
            CloseClipboard();
        }
    }
}

// ── network: computers (shell's Network folder) and their shares ────────────

/// Computers in Explorer's Network folder as `(parsing name, display name)`,
/// e.g. `("\\NAS01", "NAS01")`. Waits for discovery (~30 s); call off the UI
/// thread with COM initialised.
pub fn network_computers() -> Vec<(String, String)> {
    use windows::Win32::UI::Shell::Common::STRRET;
    use windows::Win32::UI::Shell::{
        IEnumIDList, SHGetKnownFolderIDList, StrRetToStrW, FOLDERID_NetworkFolder, SHCONTF_FOLDERS, SHGDN_FORPARSING, SHGDN_NORMAL, SHGDNF,
    };
    // SAFETY: every PIDL is owned by `Pidl`; strings are freed with the COM allocator.
    unsafe {
        let Ok(root) = SHGetKnownFolderIDList(&FOLDERID_NetworkFolder, 0, None) else { return Vec::new() };
        let root = Pidl(root);
        let Ok(folder) = SHBindToObject::<_, _, IShellFolder>(None, root.0, None) else { return Vec::new() };
        let mut list: Option<IEnumIDList> = None;
        if folder.EnumObjects(HWND::default(), SHCONTF_FOLDERS.0 as u32, &mut list).is_err() {
            return Vec::new();
        }
        let Some(list) = list else { return Vec::new() };
        let name_of = |child: *const ITEMIDLIST, flags: SHGDNF| -> Option<String> {
            let mut ret = STRRET::default();
            folder.GetDisplayNameOf(child, flags, &mut ret).ok()?;
            let mut text = windows::core::PWSTR::null();
            StrRetToStrW(&mut ret, Some(child), &mut text).ok()?;
            let s = text.to_string().ok();
            CoTaskMemFree(Some(text.0 as *const _));
            s
        };
        let mut out = Vec::new();
        loop {
            let mut item = [std::ptr::null_mut()];
            let mut fetched = 0u32;
            if list.Next(&mut item, Some(&mut fetched)).0 != 0 || fetched == 0 {
                break;
            }
            let child = Pidl(item[0]);
            if let (Some(parsing), Some(display)) = (name_of(child.0, SHGDN_FORPARSING), name_of(child.0, SHGDN_NORMAL)) {
                out.push((parsing, display));
            }
        }
        out
    }
}

/// Visible disk shares of `\\server` (no `C$`-style admin shares), like `net view`.
/// Plain netapi32 rather than the shell: parsing `\\server` through the shell
/// on a worker thread never returned inside the app.
pub fn server_shares(server: &Path) -> Vec<String> {
    use windows_sys::Win32::NetworkManagement::NetManagement::{NetApiBufferFree, MAX_PREFERRED_LENGTH};
    use windows_sys::Win32::Storage::FileSystem::{NetShareEnum, SHARE_INFO_1, STYPE_DISKTREE, STYPE_MASK, STYPE_SPECIAL};
    let name: Vec<u16> = server.as_os_str().to_string_lossy().trim_end_matches('\\').encode_utf16().chain(Some(0)).collect();
    let mut out = Vec::new();
    // SAFETY: the buffer comes from netapi32 and is freed with NetApiBufferFree.
    unsafe {
        let (mut buf, mut read, mut total) = (std::ptr::null_mut(), 0u32, 0u32);
        if NetShareEnum(name.as_ptr(), 1, &mut buf, MAX_PREFERRED_LENGTH, &mut read, &mut total, std::ptr::null_mut()) == 0 && !buf.is_null() {
            for share in std::slice::from_raw_parts(buf as *const SHARE_INFO_1, read as usize) {
                if share.shi1_type & STYPE_MASK == STYPE_DISKTREE && share.shi1_type & STYPE_SPECIAL == 0 {
                    let len = (0..).take_while(|&i| *share.shi1_netname.add(i) != 0).count();
                    out.push(String::from_utf16_lossy(std::slice::from_raw_parts(share.shi1_netname, len)));
                }
            }
        }
        if !buf.is_null() {
            NetApiBufferFree(buf as *const _);
        }
    }
    out
}

#[cfg(test)]
mod net_tests {
    /// Needs a reachable server in `HYAS_TEST_SERVER` (e.g. `\\NAS01`); run with --ignored.
    #[test]
    #[ignore]
    fn lists_shares_of_a_server() {
        let server = std::env::var("HYAS_TEST_SERVER").expect("HYAS_TEST_SERVER");
        let shares = super::server_shares(std::path::Path::new(&server));
        println!("{server}: {shares:?}");
        assert!(!shares.is_empty());
        assert!(shares.iter().all(|s| !s.ends_with('$')));
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // reason: tests set up and remove temp files
mod menu_tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuItemID};

    /// Canonical verbs of the menu's top-level shell items.
    fn verbs(menu: &IContextMenu) -> Vec<String> {
        // SAFETY: the temporary menu is destroyed after use.
        unsafe {
            let hmenu = CreatePopupMenu().unwrap();
            let _ = menu.QueryContextMenu(hmenu, 0, 1, 0x7FFF, CMF_NORMAL | CMF_EXPLORE | CMF_CANRENAME);
            let mut out = Vec::new();
            for i in 0..GetMenuItemCount(Some(hmenu)) {
                let id = GetMenuItemID(hmenu, i);
                let mut verb = [0u8; 64];
                if id != u32::MAX && id > 0 && menu.GetCommandString((id - 1) as usize, GCS_VERBA, None, PSTR(verb.as_mut_ptr()), 64).is_ok() {
                    out.push(CStr::from_bytes_until_nul(&verb).unwrap().to_string_lossy().to_ascii_lowercase());
                }
            }
            let _ = DestroyMenu(hmenu);
            out
        }
    }

    /// `show_menu` hands these verbs to Hyas's recorded operations; check the shell uses these names.
    #[test]
    fn shell_menus_use_the_verbs_hyas_intercepts() {
        // SAFETY: COM/OLE for this test thread.
        unsafe { windows::Win32::System::Ole::OleInitialize(None).unwrap() };
        let dir = std::env::temp_dir().join(format!("hyas-verbs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        let item = verbs(&items(HWND::default(), &dir, &["a.txt".to_owned()]).unwrap());
        assert!(item.iter().any(|v| v == "delete") && item.iter().any(|v| v == "rename"), "{item:?}");
        let folder = verbs(&path_menu(HWND::default(), &dir).unwrap());
        assert!(folder.iter().any(|v| v == "delete"), "{folder:?}"); // "paste" only appears with files on the clipboard
        let _ = std::fs::remove_dir_all(&dir);
    }

}
