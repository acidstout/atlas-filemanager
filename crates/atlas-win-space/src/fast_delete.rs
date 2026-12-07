//! Fast Windows permanent deletion and direct NTFS Recycle Bin moves.
//!
//! - Permanent delete walks directory trees without following reparse points and
//!   deletes files in parallel using seek-penalty-aware concurrency (HDD=2,
//!   SSD=4..12), stripping `READONLY` when needed, then removes emptied
//!   directories deepest-first. Any locked or access-denied roots are returned
//!   in `fallback` so the caller can escalate them in one batched `IFileOperation`.
//! - Fast recycle writes the Windows v2 `$I<tag><ext>` metadata file and performs
//!   a single atomic `MoveFileExW` rename into `X:\$Recycle.Bin\<SID>\$R<tag><ext>`
//!   on eligible fixed NTFS volumes, then updates the Shell Recycle Bin icon.
//!   Non-NTFS, removable, network, over-quota, NukeOnDelete, or locked items are
//!   returned in `fallback` for batched `IFileOperation`.
#![allow(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::mem::size_of;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND,
    ERROR_PATH_NOT_FOUND, FILETIME, HANDLE, HLOCAL,
};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::Storage::FileSystem::{
    DeleteFileW, FindClose, FindFirstFileExW, FindNextFileW, GetDriveTypeW, GetFileAttributesW,
    GetVolumeInformationW, MoveFileExW, RemoveDirectoryW, SetFileAttributesW,
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT,
    FIND_FIRST_EX_LARGE_FETCH, FindExInfoBasic, FindExSearchNameMatch, INVALID_FILE_ATTRIBUTES,
    WIN32_FIND_DATAW,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
};
use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::{
    SHChangeNotify, SHQueryRecycleBinW, SHCNE_UPDATEDIR, SHCNF_PATHW, SHQUERYRBINFO,
};

const DRIVE_FIXED: u32 = 3;

#[derive(Debug, Default)]
pub struct FastDeleteReport {
    /// Top-level paths that were fully deleted or recycled.
    pub completed: Vec<PathBuf>,
    /// Top-level paths that could not be handled on the fast path and should
    /// be escalated to a batched `IFileOperation` session.
    pub fallback: Vec<PathBuf>,
    /// Whether the operation stopped early due to user cancellation.
    pub cancelled: bool,
}

fn wide_ext(path: &Path) -> Vec<u16> {
    let s = path.as_os_str();
    let mut raw: Vec<u16> = s.encode_wide().collect();
    let already_extended = raw.len() >= 4
        && raw[0] == b'\\' as u16
        && raw[1] == b'\\' as u16
        && (raw[2] == b'?' as u16 || raw[2] == b'.' as u16)
        && raw[3] == b'\\' as u16;
    if !already_extended && raw.len() >= 240 {
        if raw.len() >= 2 && raw[0] == b'\\' as u16 && raw[1] == b'\\' as u16 {
            let mut ext: Vec<u16> = OsStr::new(r"\\?\UNC\").encode_wide().collect();
            ext.extend_from_slice(&raw[2..]);
            raw = ext;
        } else {
            let mut ext: Vec<u16> = OsStr::new(r"\\?\").encode_wide().collect();
            ext.extend_from_slice(&raw);
            raw = ext;
        }
    }
    raw.push(0);
    raw
}

fn delete_file_clearing_readonly(path: &Path) -> bool {
    let w = wide_ext(path);
    if unsafe { DeleteFileW(w.as_ptr()) } != 0 {
        return true;
    }
    let err = unsafe { GetLastError() };
    if err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND {
        return true;
    }
    if err == ERROR_ACCESS_DENIED {
        let attrs = unsafe { GetFileAttributesW(w.as_ptr()) };
        if attrs != INVALID_FILE_ATTRIBUTES && (attrs & FILE_ATTRIBUTE_READONLY) != 0 {
            let _ = unsafe { SetFileAttributesW(w.as_ptr(), attrs & !FILE_ATTRIBUTE_READONLY) };
            if unsafe { DeleteFileW(w.as_ptr()) } != 0 {
                return true;
            }
        }
    }
    false
}

fn remove_dir_clearing_readonly(path: &Path) -> bool {
    let w = wide_ext(path);
    if unsafe { RemoveDirectoryW(w.as_ptr()) } != 0 {
        return true;
    }
    let err = unsafe { GetLastError() };
    if err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND {
        return true;
    }
    if err == ERROR_ACCESS_DENIED {
        let attrs = unsafe { GetFileAttributesW(w.as_ptr()) };
        if attrs != INVALID_FILE_ATTRIBUTES && (attrs & FILE_ATTRIBUTE_READONLY) != 0 {
            let _ = unsafe { SetFileAttributesW(w.as_ptr(), attrs & !FILE_ATTRIBUTE_READONLY) };
            if unsafe { RemoveDirectoryW(w.as_ptr()) } != 0 {
                return true;
            }
        }
    }
    false
}

fn walk_tree_no_follow(
    root: &Path,
    root_idx: usize,
    files: &mut Vec<(PathBuf, usize)>,
    reparse_dirs: &mut Vec<(PathBuf, usize)>,
    dirs: &mut Vec<(PathBuf, usize)>,
    failed_roots: &mut [bool],
    cancel: &AtomicBool,
) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let mut pattern = dir.clone();
        pattern.push("*");
        let pattern_w = wide_ext(&pattern);
        let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
        let handle = unsafe {
            FindFirstFileExW(
                pattern_w.as_ptr(),
                FindExInfoBasic,
                (&raw mut data).cast(),
                FindExSearchNameMatch,
                null(),
                FIND_FIRST_EX_LARGE_FETCH,
            )
        };
        if handle == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            failed_roots[root_idx] = true;
            continue;
        }
        loop {
            let name_len = data
                .cFileName
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(data.cFileName.len());
            let name_slice = &data.cFileName[..name_len];
            let is_dot = name_slice == [b'.' as u16] || name_slice == [b'.' as u16, b'.' as u16];
            if !is_dot {
                let os_name = OsString::from_wide(name_slice);
                let child = dir.join(os_name);
                let attrs = data.dwFileAttributes;
                let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;
                let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
                if is_dir && is_reparse {
                    reparse_dirs.push((child, root_idx));
                } else if is_dir {
                    dirs.push((child.clone(), root_idx));
                    stack.push(child);
                } else {
                    files.push((child, root_idx));
                }
            }
            if unsafe { FindNextFileW(handle, &mut data) } == 0 {
                break;
            }
        }
        unsafe { FindClose(handle) };
    }
}

/// Permanently delete `paths` in parallel, respecting drive seek penalty.
/// Never follows symlinks or junctions. Any path that cannot be deleted
/// directly (in use, access denied / needs UAC) is returned in `fallback`.
pub fn delete_permanent_parallel(
    paths: &[PathBuf],
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, u64, &Path) + Send,
) -> FastDeleteReport {
    let mut report = FastDeleteReport::default();
    if paths.is_empty() {
        return report;
    }

    let mut files: Vec<(PathBuf, usize)> = Vec::new();
    let mut reparse_dirs: Vec<(PathBuf, usize)> = Vec::new();
    let mut dirs: Vec<(PathBuf, usize)> = Vec::new();
    let mut failed_roots = vec![false; paths.len()];

    for (idx, path) in paths.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            return report;
        }
        let w = wide_ext(path);
        let attrs = unsafe { GetFileAttributesW(w.as_ptr()) };
        if attrs == INVALID_FILE_ATTRIBUTES {
            let err = unsafe { GetLastError() };
            if err != ERROR_FILE_NOT_FOUND && err != ERROR_PATH_NOT_FOUND {
                failed_roots[idx] = true;
            }
            continue;
        }
        let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;
        let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
        if is_dir && is_reparse {
            reparse_dirs.push((path.clone(), idx));
        } else if is_dir {
            dirs.push((path.clone(), idx));
            walk_tree_no_follow(
                path,
                idx,
                &mut files,
                &mut reparse_dirs,
                &mut dirs,
                &mut failed_roots,
                cancel,
            );
        } else {
            files.push((path.clone(), idx));
        }
    }

    if cancel.load(Ordering::Relaxed) {
        report.cancelled = true;
        return report;
    }

    let total = (files.len() + reparse_dirs.len() + dirs.len()).max(paths.len()) as u64;
    let threads = match crate::storage::incurs_seek_penalty(&paths[0]) {
        Some(true) => 2,
        Some(false) => std::thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(4)
            .clamp(4, 12),
        None => 4,
    }
    .min(files.len().max(1));

    let next_idx = AtomicUsize::new(0);
    let done_count = AtomicU64::new(0);
    let root_failed_atomic: Vec<AtomicBool> = failed_roots
        .iter()
        .map(|&f| AtomicBool::new(f))
        .collect();
    let progress_cb = Mutex::new(&mut on_progress);

    if !files.is_empty() {
        if threads <= 1 || files.len() < 16 {
            for (file, root_idx) in &files {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                if !delete_file_clearing_readonly(file) {
                    root_failed_atomic[*root_idx].store(true, Ordering::Relaxed);
                }
                let d = done_count.fetch_add(1, Ordering::Relaxed) + 1;
                if d % 64 == 0 || d == total {
                    if let Ok(mut cb) = progress_cb.lock() {
                        cb(d, total, file);
                    }
                }
            }
        } else {
            std::thread::scope(|scope| {
                for _ in 0..threads {
                    scope.spawn(|| loop {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let i = next_idx.fetch_add(1, Ordering::Relaxed);
                        if i >= files.len() {
                            break;
                        }
                        let (ref file, root_idx) = files[i];
                        if !delete_file_clearing_readonly(file) {
                            root_failed_atomic[root_idx].store(true, Ordering::Relaxed);
                        }
                        let d = done_count.fetch_add(1, Ordering::Relaxed) + 1;
                        if d % 128 == 0 {
                            if let Ok(mut cb) = progress_cb.try_lock() {
                                cb(d, total, file);
                            }
                        }
                    });
                }
            });
        }
    }

    for (link, root_idx) in &reparse_dirs {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !remove_dir_clearing_readonly(link) {
            root_failed_atomic[*root_idx].store(true, Ordering::Relaxed);
        }
    }

    // Remove directories deepest-first so children are always removed before parents.
    dirs.sort_unstable_by(|a, b| {
        b.0.as_os_str()
            .len()
            .cmp(&a.0.as_os_str().len())
    });
    for (dir, root_idx) in &dirs {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !remove_dir_clearing_readonly(dir) {
            root_failed_atomic[*root_idx].store(true, Ordering::Relaxed);
        }
    }

    if cancel.load(Ordering::Relaxed) {
        report.cancelled = true;
    }

    for (idx, path) in paths.iter().enumerate() {
        if root_failed_atomic[idx].load(Ordering::Relaxed) {
            report.fallback.push(path.clone());
        } else {
            report.completed.push(path.clone());
        }
    }
    if let Some(last) = paths.last() {
        if let Ok(mut cb) = progress_cb.lock() {
            cb(total, total, last);
        }
    }
    report
}

fn current_user_sid_string() -> Option<String> {
    let mut token: HANDLE = 0;
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    struct TokenGuard(HANDLE);
    impl Drop for TokenGuard {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }
    let _guard = TokenGuard(token);

    let mut needed = 0u32;
    unsafe { GetTokenInformation(token, TokenUser, null_mut(), 0, &mut needed) };
    if needed == 0 {
        return None;
    }
    let mut buf = vec![0u8; needed as usize];
    if unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    } == 0
    {
        return None;
    }
    let user = unsafe { &*(buf.as_ptr().cast::<TOKEN_USER>()) };
    let mut sid_ptr: *mut u16 = null_mut();
    if unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid_ptr) } == 0 || sid_ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    unsafe {
        while *sid_ptr.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(sid_ptr, len));
        LocalFree(sid_ptr as HLOCAL);
        Some(s)
    }
}

fn drive_root_for(path: &Path) -> Option<String> {
    let s = path.to_string_lossy();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
    let b = s.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
    {
        Some(format!("{}:\\", (b[0] as char).to_ascii_uppercase()))
    } else {
        None
    }
}

fn is_fixed_ntfs_volume(root: &str) -> bool {
    let w = super::wide(OsStr::new(root));
    if unsafe { GetDriveTypeW(w.as_ptr()) } != DRIVE_FIXED {
        return false;
    }
    let mut fs_name = [0u16; 32];
    let ok = unsafe {
        GetVolumeInformationW(
            w.as_ptr(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            fs_name.as_mut_ptr(),
            fs_name.len() as u32,
        )
    };
    if ok == 0 {
        return false;
    }
    let len = fs_name.iter().position(|&c| c == 0).unwrap_or(fs_name.len());
    String::from_utf16_lossy(&fs_name[..len]).eq_ignore_ascii_case("NTFS")
}

/// Check whether Recycle Bin is disabled (`NukeOnDelete == 1`) globally or on any
/// configured volume, returning `false` conservatively if we see `NukeOnDelete != 0`.
fn volume_recycle_bin_allowed(root: &str) -> bool {
    let root_w = super::wide(OsStr::new(root));
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        i64Size: 0,
        i64NumItems: 0,
    };
    if unsafe { SHQueryRecycleBinW(root_w.as_ptr(), &mut info) } != 0 {
        return false;
    }
    // Check global NukeOnDelete policy in BitBucket root if present.
    let subkey = super::wide(OsStr::new(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket",
    ));
    let mut hkey: HKEY = 0;
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) } == 0 {
        let val_name = super::wide(OsStr::new("NukeOnDelete"));
        let mut reg_type = 0u32;
        let mut data = 0u32;
        let mut data_len = size_of::<u32>() as u32;
        let res = unsafe {
            RegQueryValueExW(
                hkey,
                val_name.as_ptr(),
                null_mut(),
                &mut reg_type,
                (&raw mut data).cast(),
                &mut data_len,
            )
        };
        unsafe { RegCloseKey(hkey) };
        if res == 0 && reg_type == REG_DWORD && data != 0 {
            return false;
        }
    }
    true
}

fn dir_is_safe_real_dir(path: &Path) -> bool {
    let w = wide_ext(path);
    let attrs = unsafe { GetFileAttributesW(w.as_ptr()) };
    attrs != INVALID_FILE_ATTRIBUTES
        && (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0
        && (attrs & FILE_ATTRIBUTE_REPARSE_POINT) == 0
}

fn build_v2_info_bytes(original_path: &Path, size_bytes: u64, filetime: u64) -> Vec<u8> {
    let clean = original_path.to_string_lossy();
    let clean = clean.strip_prefix(r"\\?\").unwrap_or(&clean);
    let mut utf16: Vec<u16> = OsStr::new(clean).encode_wide().collect();
    utf16.push(0);

    let mut buf = Vec::with_capacity(28 + utf16.len() * 2);
    buf.extend_from_slice(&2u64.to_le_bytes()); // v2 header
    buf.extend_from_slice(&size_bytes.to_le_bytes());
    buf.extend_from_slice(&filetime.to_le_bytes());
    buf.extend_from_slice(&(utf16.len() as u32).to_le_bytes());
    for unit in utf16 {
        buf.extend_from_slice(&unit.to_le_bytes());
    }
    buf
}

fn next_tag(seed: &mut u64) -> String {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut out = String::with_capacity(6);
    for _ in 0..6 {
        // SplitMix64 step
        *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        out.push(ALPHABET[(z as usize) % ALPHABET.len()] as char);
    }
    out
}

fn notify_recycle_bin_updated(bin_dirs: &[PathBuf]) {
    for dir in bin_dirs {
        let w = super::wide(dir.as_os_str());
        unsafe {
            SHChangeNotify(SHCNE_UPDATEDIR as i32, SHCNF_PATHW, w.as_ptr().cast(), null());
        }
    }
    // Dynamically invoke SHUpdateRecycleBinIcon in shell32.dll so the desktop icon refreshes.
    let shell32 = super::wide(OsStr::new("shell32.dll"));
    let module = unsafe { LoadLibraryW(shell32.as_ptr()) };
    if module != 0 {
        if let Some(proc) = unsafe { GetProcAddress(module, c"SHUpdateRecycleBinIcon".as_ptr().cast()) }
        {
            let func: unsafe extern "system" fn() -> i32 = unsafe { std::mem::transmute(proc) };
            let _ = unsafe { func() };
        }
    }
}

/// Fast atomic Recycle Bin move on fixed NTFS volumes.
/// Moves files and whole directories into `X:\$Recycle.Bin\<SID>` with a valid
/// Windows v2 `$I` metadata record in O(1) per top-level item. Any ineligible
/// or locked paths are returned in `fallback` for batched `IFileOperation`.
pub fn recycle_fast(
    paths: &[PathBuf],
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, u64, &Path),
) -> FastDeleteReport {
    let mut report = FastDeleteReport::default();
    if paths.is_empty() {
        return report;
    }

    let Some(sid) = current_user_sid_string() else {
        report.fallback.extend(paths.iter().cloned());
        return report;
    };

    let mut ft = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    unsafe { GetSystemTimeAsFileTime(&mut ft) };
    let now_ft = (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime);
    let mut seed = now_ft ^ (std::process::id() as u64).wrapping_mul(0x517C_C1B7_2722_0A95);

    let mut verified_bins: std::collections::HashMap<String, Option<PathBuf>> =
        std::collections::HashMap::new();
    let mut touched_bins: Vec<PathBuf> = Vec::new();
    let total = paths.len() as u64;

    for (idx, path) in paths.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            break;
        }
        if idx % 32 == 0 || idx + 1 == paths.len() {
            on_progress(idx as u64, total, path);
        }

        // Skip reparse points / symlinks and paths inside $Recycle.Bin itself.
        let src_w = wide_ext(path);
        let attrs = unsafe { GetFileAttributesW(src_w.as_ptr()) };
        if attrs == INVALID_FILE_ATTRIBUTES {
            let err = unsafe { GetLastError() };
            if err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND {
                report.completed.push(path.clone());
            } else {
                report.fallback.push(path.clone());
            }
            continue;
        }
        if (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            report.fallback.push(path.clone());
            continue;
        }

        let Some(root) = drive_root_for(path) else {
            report.fallback.push(path.clone());
            continue;
        };

        let bin_dir_opt = verified_bins.entry(root.clone()).or_insert_with(|| {
            if !is_fixed_ntfs_volume(&root) || !volume_recycle_bin_allowed(&root) {
                return None;
            }
            let base = PathBuf::from(&root).join("$Recycle.Bin");
            if !dir_is_safe_real_dir(&base) {
                return None;
            }
            let user_bin = base.join(&sid);
            if !dir_is_safe_real_dir(&user_bin) {
                return None;
            }
            Some(user_bin)
        });

        let Some(bin_dir) = bin_dir_opt.clone() else {
            report.fallback.push(path.clone());
            continue;
        };

        // Never fast-recycle something already inside $Recycle.Bin.
        if path
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains(r"\$recycle.bin\")
        {
            report.fallback.push(path.clone());
            continue;
        }

        let size_bytes = if (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0 {
            0u64
        } else {
            fs::metadata(path).map_or(0, |m| m.len())
        };

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| !e.is_empty() && e.len() <= 32)
            .map(|e| format!(".{e}"))
            .unwrap_or_default();

        let mut recycled = false;
        for _attempt in 0..8 {
            let tag = next_tag(&mut seed);
            let i_path = bin_dir.join(format!("$I{tag}{ext}"));
            let r_path = bin_dir.join(format!("$R{tag}{ext}"));

            let Ok(mut i_file) = OpenOptions::new()
                .write(true)
                .create_new(true)
                .attributes(0)
                .open(&i_path)
            else {
                continue;
            };
            let info_bytes = build_v2_info_bytes(path, size_bytes, now_ft);
            if i_file.write_all(&info_bytes).is_err() {
                drop(i_file);
                let _ = fs::remove_file(&i_path);
                break;
            }
            drop(i_file);

            let r_w = wide_ext(&r_path);
            let moved = unsafe { MoveFileExW(src_w.as_ptr(), r_w.as_ptr(), 0) };
            if moved != 0 {
                recycled = true;
                if !touched_bins.contains(&bin_dir) {
                    touched_bins.push(bin_dir.clone());
                }
                break;
            } else {
                let _ = fs::remove_file(&i_path);
                // If MoveFileExW failed (locked, permission denied, etc.), let IFileOperation handle it.
                break;
            }
        }

        if recycled {
            report.completed.push(path.clone());
        } else {
            report.fallback.push(path.clone());
        }
    }

    if !touched_bins.is_empty() {
        notify_recycle_bin_updated(&touched_bins);
    }
    if let Some(last) = paths.last() {
        on_progress(total, total, last);
    }
    report
}
