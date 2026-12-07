//! Text Windows already has in the user's language: Explorer's folder menu
//! (shell32 MENU 215), its undo strings, and property names for the columns.
//! Every lookup falls back to English when Windows does not have it.

use std::sync::OnceLock;

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMenuItemCount, GetMenuState, GetMenuStringW, GetSubMenu, LoadMenuW, LoadStringW, HMENU, MF_BYCOMMAND, MF_BYPOSITION,
};

/// Command ids in shell32's folder background menu (MENU 215).
pub mod cmd {
    pub const DETAILS: u32 = 28747;
    pub const ASCENDING: u32 = 31488;
    pub const DESCENDING: u32 = 31489;
    /// "(None)" in Group by, which shares Ascending/Descending with Sort by.
    pub const GROUP_NONE: u32 = 30210;
    pub const REFRESH: u32 = 28931;
    pub const PASTE: u32 = 28698;
    pub const PASTE_SHORTCUT: u32 = 28700;
}

/// What an undo entry undoes, named like Explorer's "Undo …" item.
#[derive(Clone, Copy)]
pub enum UndoKind {
    Move,
    Copy,
    Delete,
    Rename,
    New,
}

fn shell32() -> HMODULE {
    static MODULE: OnceLock<usize> = OnceLock::new();
    // SAFETY: resource-only load; the handle stays valid for the process.
    *MODULE.get_or_init(|| unsafe { LoadLibraryExW(windows_sys::core::w!("shell32.dll"), std::ptr::null_mut(), LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE) as usize }) as HMODULE
}

fn string(id: u32) -> Option<String> {
    let mut buf = [0u16; 256];
    // SAFETY: the buffer outlives the call; its length is passed.
    let n = unsafe { LoadStringW(shell32(), id, buf.as_mut_ptr(), buf.len() as i32) };
    (n > 0).then(|| String::from_utf16_lossy(&buf[..n as usize]))
}

/// shell32's folder background menu, loaded once. Kept for the process.
fn folder_menu() -> HMENU {
    static MENU: OnceLock<usize> = OnceLock::new();
    // SAFETY: plain resource loads.
    *MENU.get_or_init(|| unsafe {
        let menu = LoadMenuW(shell32(), 215 as _);
        if menu.is_null() { 0 } else { GetSubMenu(menu, 0) as usize }
    }) as HMENU
}

fn menu_string(menu: HMENU, item: u32, flags: u32) -> Option<String> {
    let mut buf = [0u16; 128];
    // SAFETY: the buffer outlives the call; its length is passed.
    let n = unsafe { GetMenuStringW(menu, item, buf.as_mut_ptr(), buf.len() as i32, flags) };
    (n > 0).then(|| String::from_utf16_lossy(&buf[..n as usize]))
}

/// Windows' own text fits only when Hyas runs in the Windows display language;
/// otherwise Hyas's translation of the English fallback is used.
fn native() -> bool {
    crate::tr::lang() == crate::tr::system()
}

/// Text of an Explorer folder-menu command (with its `&` accelerator).
pub fn menu(id: u32, fallback: &'static str) -> String {
    let menu = folder_menu();
    (native() && !menu.is_null()).then(|| menu_string(menu, id, MF_BYCOMMAND)).flatten().unwrap_or_else(|| crate::tr::t(fallback).to_owned())
}

/// Title of the folder-menu submenu holding `child` (e.g. "Ansicht" for Details)
/// and not `unless` (Sort by and Group by share their direction items).
pub fn submenu(child: u32, unless: Option<u32>, fallback: &'static str) -> String {
    let menu = folder_menu();
    if native() && !menu.is_null() {
        // SAFETY: plain menu queries on a menu we keep loaded.
        unsafe {
            for i in 0..GetMenuItemCount(menu).max(0) {
                let sub = GetSubMenu(menu, i);
                let has = |id: u32| GetMenuState(sub, id, MF_BYCOMMAND) != u32::MAX;
                if !sub.is_null() && has(child) && !unless.is_some_and(has) {
                    if let Some(text) = menu_string(menu, i as u32, MF_BYPOSITION) {
                        return text;
                    }
                }
            }
        }
    }
    crate::tr::t(fallback).to_owned()
}

/// Explorer's undo item: "Löschen &rückgängig machen\tStrg+Z", or "&Undo\tCtrl+Z" with nothing to undo.
pub fn undo(kind: Option<UndoKind>) -> String {
    let own = |id| string(id).filter(|_| native());
    let Some(kind) = kind else { return own(4165).unwrap_or_else(|| crate::tr::t("&Undo\tCtrl+Z").to_owned()) };
    let (id, english) = match kind {
        UndoKind::Move => (4145, "Move"),
        UndoKind::Copy => (4146, "Copy"),
        UndoKind::Delete => (4147, "Delete"),
        UndoKind::Rename => (4148, "Rename"),
        UndoKind::New => (4151, "New"),
    };
    let what = own(id).unwrap_or_else(|| crate::tr::t(english).to_owned());
    own(4164).filter(|t| t.contains("%s")).map_or_else(|| crate::tr::f("&Undo {}\tCtrl+Z", &[&what]), |t| t.replacen("%s", &what, 1))
}

/// Column header names as Explorer shows them (property display names).
pub fn column(i: usize) -> String {
    use windows::core::GUID;
    use windows::Win32::Foundation::PROPERTYKEY;
    const STORAGE: GUID = GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac);
    let (fmtid, pid, english) = match i {
        0 => (STORAGE, 10, "Name"),         // PKEY_ItemNameDisplay
        1 => (STORAGE, 14, "Date modified"), // PKEY_DateModified
        2 => (STORAGE, 4, "Type"),           // PKEY_ItemTypeText
        _ => (STORAGE, 12, "Size"),          // PKEY_Size
    };
    property_name(PROPERTYKEY { fmtid, pid }, english)
}

/// Column names in the Recycle Bin: 1 is "Date deleted", 4 "Original location".
pub fn bin_column(i: usize) -> String {
    use windows::core::GUID;
    use windows::Win32::Foundation::PROPERTYKEY;
    const RECYCLE: GUID = GUID::from_u128(0x9b174b33_40ff_11d2_a27e_00c04fc30871);
    match i {
        1 => property_name(PROPERTYKEY { fmtid: RECYCLE, pid: 3 }, "Date deleted"), // PKEY_DateDeleted
        4 => property_name(PROPERTYKEY { fmtid: RECYCLE, pid: 2 }, "Original location"), // PKEY_DeletedFrom
        _ => column(i),
    }
}

/// A property's display name in the Windows language (else Hyas's translation of `english`).
fn property_name(key: windows::Win32::Foundation::PROPERTYKEY, english: &'static str) -> String {
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyDescription, PSGetPropertyDescription};
    // SAFETY: plain COM calls; the returned string is freed with the COM allocator.
    let name = unsafe {
        use windows::core::Interface;
        let mut raw = std::ptr::null_mut();
        PSGetPropertyDescription(&key, &IPropertyDescription::IID, &mut raw).ok().and_then(|()| {
            let d = IPropertyDescription::from_raw(raw);
            let s = d.GetDisplayName().ok()?;
            let text = s.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(s.0 as *const _));
            Some(text)
        })
    };
    name.filter(|n| !n.is_empty() && native()).unwrap_or_else(|| crate::tr::t(english).to_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn explorer_texts_resolve() {
        // SAFETY: COM for the property-system lookups on this test thread.
        unsafe { windows::Win32::System::Ole::OleInitialize(None).unwrap() };
        let texts = [
            super::submenu(super::cmd::DETAILS, None, "View"),
            super::submenu(super::cmd::ASCENDING, Some(super::cmd::GROUP_NONE), "Sort by"),
            super::menu(super::cmd::REFRESH, "Refresh"),
            super::menu(super::cmd::PASTE, "Paste"),
            super::menu(super::cmd::PASTE_SHORTCUT, "Paste shortcut"),
            super::undo(Some(super::UndoKind::New)),
            super::undo(None),
            super::column(1),
        ];
        println!("{texts:?}");
        assert!(texts.iter().all(|t| !t.is_empty()));
        assert!(texts[5].contains('\t'), "undo text has its shortcut: {}", texts[5]);
    }
}
