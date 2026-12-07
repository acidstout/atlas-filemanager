//! Shell-provided presentation: system image list icons, type names and the
//! Explorer formats for size and date. Everything is cached per extension so a
//! repaint never touches the disk for ordinary files.

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::file_entry::{FileEntry, FileKind};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, DATE_SHORTDATE, TIME_NOSECONDS};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows_sys::Win32::UI::Controls::HIMAGELIST;
use windows_sys::Win32::UI::Shell::{
    SHGetFileInfoW, StrFormatKBSizeW, SHFILEINFOW, SHGFI_SMALLICON, SHGFI_SYSICONINDEX, SHGFI_TYPENAME,
    SHGFI_USEFILEATTRIBUTES,
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn wide_path(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}

/// Extensions whose icon lives in the file itself (or its target), so the
/// extension alone cannot tell the icon.
fn icon_is_per_file(ext: &str) -> bool {
    matches!(ext, "exe" | "ico" | "lnk" | "url" | "cur" | "ani" | "scr" | "msc" | "appref-ms")
}

fn query(path: &[u16], attributes: u32, flags: u32) -> SHFILEINFOW {
    // SAFETY: NUL-terminated path, correctly sized output struct.
    unsafe {
        let mut info: SHFILEINFOW = std::mem::zeroed();
        SHGetFileInfoW(path.as_ptr(), attributes, &mut info, size_of::<SHFILEINFOW>() as u32, flags);
        info
    }
}

#[derive(Default)]
pub struct Shell {
    icons: HashMap<String, i32>,
    file_icons: HashMap<std::path::PathBuf, i32>,
    types: HashMap<String, Vec<u16>>,
    dir_icon: Option<i32>,
    dir_type: Vec<u16>,
}

impl Shell {
    /// The process-wide small system image list (owned by the shell: never destroy it).
    pub fn small_image_list() -> HIMAGELIST {
        let path = wide("x");
        // SAFETY: as in `query`; the return value is the image list handle.
        unsafe {
            let mut info: SHFILEINFOW = std::mem::zeroed();
            SHGetFileInfoW(
                path.as_ptr(),
                FILE_ATTRIBUTE_NORMAL,
                &mut info,
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_SYSICONINDEX | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES,
            ) as HIMAGELIST
        }
    }

    pub fn icon(&mut self, entry: &FileEntry, dir: &Path) -> i32 {
        // Explorer reads a folder's desktop.ini only when the folder is read-only
        // (or system), so only those need a per-folder lookup.
        if entry.kind() == FileKind::Dir && !entry.is_readonly() {
            return self.folder_icon();
        }
        let ext: String = entry.extension().map(|e| e.to_lowercase().into()).unwrap_or_default();
        if entry.kind() == FileKind::Dir || icon_is_per_file(&ext) {
            let path = dir.join(entry.name.as_str());
            if let Some(&i) = self.file_icons.get(&path) {
                return i;
            }
            // shortcut: synchronous per-file lookup for visible rows only; move to a
            // worker thread if folders full of .exe/.lnk on slow drives stutter.
            let i = if entry.kind() == FileKind::Dir {
                custom_folder_icon(&path)
            } else {
                query(&wide_path(&path), 0, SHGFI_SYSICONINDEX | SHGFI_SMALLICON).iIcon
            };
            self.file_icons.insert(path, i);
            return i;
        }
        *self.icons.entry(ext).or_insert_with_key(|ext| {
            query(&wide(&format!("x.{ext}")), FILE_ATTRIBUTE_NORMAL, SHGFI_SYSICONINDEX | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES).iIcon
        })
    }

    /// The generic folder icon (".." rows, sidebar subfolders).
    pub fn folder_icon(&mut self) -> i32 {
        *self.dir_icon.get_or_insert_with(|| {
            query(&wide("folder"), FILE_ATTRIBUTE_DIRECTORY, SHGFI_SYSICONINDEX | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES).iIcon
        })
    }

    /// Explorer's "Type" text, e.g. "Text Document" or "File folder".
    pub fn type_name(&mut self, entry: &FileEntry) -> &[u16] {
        fn name(info: &SHFILEINFOW) -> Vec<u16> {
            let len = info.szTypeName.iter().position(|&c| c == 0).unwrap_or(0);
            info.szTypeName[..len].to_vec()
        }
        if entry.kind() == FileKind::Dir {
            if self.dir_type.is_empty() {
                self.dir_type = name(&query(&wide("folder"), FILE_ATTRIBUTE_DIRECTORY, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES));
            }
            return &self.dir_type;
        }
        let ext: String = entry.extension().map(|e| e.to_lowercase().into()).unwrap_or_default();
        self.types.entry(ext).or_insert_with_key(|ext| {
            name(&query(&wide(&format!("x.{ext}")), FILE_ATTRIBUTE_NORMAL, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES))
        })
    }

    pub fn forget_file_icons(&mut self) {
        self.file_icons.clear();
    }
}

/// Small icon of a read-only folder: the one its desktop.ini names, else the
/// shell's. Reading desktop.ini ourselves matters after it changes: the shell
/// keeps answering from its per-process cache.
pub fn custom_folder_icon(dir: &Path) -> i32 {
    use windows_sys::Win32::UI::Shell::Shell_GetCachedImageIndexW;
    if let Some((file, index)) = desktop_ini_icon(dir) {
        // SAFETY: NUL-terminated path.
        let i = unsafe { Shell_GetCachedImageIndexW(wide_path(&file).as_ptr(), index, 0) };
        if i >= 0 {
            return i;
        }
    }
    query(&wide_path(dir), 0, SHGFI_SYSICONINDEX | SHGFI_SMALLICON).iIcon
}

/// The icon location in `dir\desktop.ini`: `IconResource=file,index`, or the
/// older `IconFile` + `IconIndex`, with %VARS% expanded and relative to `dir`.
fn desktop_ini_icon(dir: &Path) -> Option<(std::path::PathBuf, i32)> {
    #[allow(clippy::disallowed_methods)] // reason: a tiny file, read only for read-only folders (like the per-file icon lookups)
    let bytes = std::fs::read(dir.join("desktop.ini")).ok()?;
    let text = match bytes.strip_prefix(&[0xFF, 0xFE]) {
        Some(utf16) => String::from_utf16_lossy(&utf16.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        None => String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes)).into_owned(),
    };
    let (resource, file, index) = parse_icon_keys(&text);
    let (file, index) = match resource {
        Some(r) => match r.rsplit_once(',') {
            Some((f, i)) => (f.trim().to_owned(), i.trim().parse().unwrap_or(0)),
            None => (r, 0),
        },
        None => (file?, index.and_then(|i| i.parse().ok()).unwrap_or(0)),
    };
    let file = expand_env(file.trim_matches('"'));
    (!file.is_empty()).then(|| (dir.join(file), index))
}

/// `IconResource`, `IconFile` and `IconIndex` from the `[.ShellClassInfo]` section.
fn parse_icon_keys(text: &str) -> (Option<String>, Option<String>, Option<String>) {
    let (mut section, mut keys) = (false, (None, None, None));
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.eq_ignore_ascii_case("[.ShellClassInfo]");
        } else if let Some((k, v)) = line.split_once('=').filter(|_| section) {
            let v = Some(v.trim().to_owned());
            match k.trim().to_ascii_lowercase().as_str() {
                "iconresource" => keys.0 = v,
                "iconfile" => keys.1 = v,
                "iconindex" => keys.2 = v,
                _ => {}
            }
        }
    }
    keys
}

fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut parts = s.split('%');
    out.push_str(parts.next().unwrap_or_default());
    while let Some(name) = parts.next() {
        match (std::env::var(name), parts.clone().next()) {
            (Ok(value), Some(_)) => {
                out.push_str(&value);
                out.push_str(parts.next().unwrap_or_default());
            }
            _ => {
                out.push('%');
                out.push_str(name);
            }
        }
    }
    out
}

/// Have the shell post `msg` to `hwnd` when something inside one of `dirs`
/// changes (not recursive). Replaces registration `old`; returns the new one (0: none).
pub fn watch_folders(hwnd: windows_sys::Win32::Foundation::HWND, msg: u32, dirs: &[std::path::PathBuf], old: u32) -> u32 {
    use windows_sys::Win32::UI::Shell::{
        ILCreateFromPathW, ILFree, SHChangeNotifyDeregister, SHChangeNotifyEntry, SHChangeNotifyRegister, SHCNE_CREATE, SHCNE_DELETE,
        SHCNE_RENAMEITEM, SHCNE_UPDATEITEM, SHCNRF_InterruptLevel, SHCNRF_NewDelivery, SHCNRF_ShellLevel,
    };
    // SAFETY: pidls come from ILCreateFromPathW and are freed after the shell copied them.
    unsafe {
        if old != 0 {
            SHChangeNotifyDeregister(old);
        }
        let entries: Vec<SHChangeNotifyEntry> = dirs
            .iter()
            .map(|d| SHChangeNotifyEntry { pidl: ILCreateFromPathW(wide_path(d).as_ptr()), fRecursive: 0 })
            .filter(|e| !e.pidl.is_null())
            .collect();
        if entries.is_empty() {
            return 0;
        }
        let events = SHCNE_CREATE | SHCNE_DELETE | SHCNE_RENAMEITEM | SHCNE_UPDATEITEM;
        let id = SHChangeNotifyRegister(
            hwnd,
            SHCNRF_ShellLevel | SHCNRF_InterruptLevel | SHCNRF_NewDelivery,
            events as i32,
            msg,
            entries.len() as i32,
            entries.as_ptr(),
        );
        for e in &entries {
            ILFree(e.pidl);
        }
        id
    }
}

/// The paths a `watch_folders` message is about (one, or old and new for a rename).
pub fn changed_paths(wp: usize, lp: isize) -> Vec<std::path::PathBuf> {
    use windows_sys::Win32::UI::Shell::{Common::ITEMIDLIST, SHChangeNotification_Lock, SHChangeNotification_Unlock, SHGetPathFromIDListW};
    let mut paths = Vec::new();
    // SAFETY: wp/lp are the lock handle and process id of a NewDelivery message.
    unsafe {
        let mut pidls: *mut *mut ITEMIDLIST = std::ptr::null_mut();
        let mut event = 0;
        let lock = SHChangeNotification_Lock(wp as _, lp as u32, &mut pidls, &mut event);
        if lock.is_null() {
            return paths;
        }
        for i in 0..2 {
            let pidl = *pidls.add(i);
            let mut buf = [0u16; 32768];
            if !pidl.is_null() && SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) != 0 {
                let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
                paths.push(std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len])));
            }
        }
        SHChangeNotification_Unlock(lock);
    }
    paths
}

/// Explorer's size column: whole kilobytes, rounded up, with grouping ("1,234 KB").
pub fn format_size(bytes: u64, out: &mut Vec<u16>) {
    let mut buf = [0u16; 64];
    // SAFETY: 64-unit buffer, length passed.
    unsafe { StrFormatKBSizeW(bytes as i64, buf.as_mut_ptr(), buf.len() as u32) };
    let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
    out.extend_from_slice(&buf[..len]);
}

/// Short date and time in the user's locale and time zone.
pub fn format_time(time: SystemTime, out: &mut Vec<u16>) {
    let Ok(since) = time.duration_since(UNIX_EPOCH) else { return };
    let ticks = since.as_nanos() / 100 + 116_444_736_000_000_000;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    // SAFETY: valid in/out structs; null zone/locale mean "current user".
    unsafe {
        let mut utc: SYSTEMTIME = std::mem::zeroed();
        let mut local: SYSTEMTIME = std::mem::zeroed();
        if FileTimeToSystemTime(&ft, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 {
            return;
        }
        let mut buf = [0u16; 64];
        let n = GetDateFormatEx(std::ptr::null(), DATE_SHORTDATE, &local, std::ptr::null(), buf.as_mut_ptr(), 64, std::ptr::null());
        if n > 1 {
            out.extend_from_slice(&buf[..n as usize - 1]);
            out.push(u16::from(b' '));
        }
        let n = GetTimeFormatEx(std::ptr::null(), TIME_NOSECONDS, &local, std::ptr::null(), buf.as_mut_ptr(), 64);
        if n > 1 {
            out.extend_from_slice(&buf[..n as usize - 1]);
        }
    }
}

/// Shell display name and small-icon index of a real path (touches the disk; call
/// off the UI thread for drives).
pub fn display(path: &Path) -> (String, i32) {
    use windows_sys::Win32::UI::Shell::SHGFI_DISPLAYNAME;
    let info = query(&wide_path(path), 0, SHGFI_DISPLAYNAME | SHGFI_SYSICONINDEX | SHGFI_SMALLICON);
    let len = info.szDisplayName.iter().position(|&c| c == 0).unwrap_or(0);
    let name = String::from_utf16_lossy(&info.szDisplayName[..len]);
    let name = if name.is_empty() { path.display().to_string() } else { name };
    (name, info.iIcon)
}

/// Free and total bytes of the volume holding `path`.
pub fn disk_space(path: &Path) -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: NUL-terminated path, valid out-pointers.
    let ok = unsafe { GetDiskFreeSpaceExW(wide_path(path).as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    (ok != 0).then_some((free, total))
}

/// "12.3 GB" in the user's locale.
pub fn format_bytes(bytes: u64) -> String {
    use windows_sys::Win32::UI::Shell::StrFormatByteSizeEx;
    let mut buf = [0u16; 64];
    // SAFETY: 64-unit buffer, length passed. Flag 1 = SFBS_FLAGS_ROUND_TO_NEAREST_DISPLAYED_DIGIT.
    unsafe { StrFormatByteSizeEx(bytes, 1, buf.as_mut_ptr(), buf.len() as u32) };
    let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
    String::from_utf16_lossy(&buf[..len])
}

#[cfg(test)]
mod tests {
    #[test]
    fn desktop_ini_icon_keys() {
        let ini = "[ViewState]\r\nIconResource=nope,1\r\n[.ShellClassInfo]\r\nIconResource=%SystemRoot%\\system32\\imageres.dll,-184\r\n";
        assert_eq!(super::parse_icon_keys(ini).0.as_deref(), Some("%SystemRoot%\\system32\\imageres.dll,-184"));
        let old = "[.ShellClassInfo]\nIconFile=folder.ico\nIconIndex=2\n";
        assert_eq!(super::parse_icon_keys(old), (None, Some("folder.ico".into()), Some("2".into())));
        std::env::set_var("HYAS_TEST_ROOT", "C:\\W");
        assert_eq!(super::expand_env("%HYAS_TEST_ROOT%\\a.dll"), "C:\\W\\a.dll");
        assert_eq!(super::expand_env("50% off"), "50% off");
    }
}
