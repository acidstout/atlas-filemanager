use std::path::PathBuf;

/// Local drive roots (`C:\`), sorted; network drives are listed elsewhere.
/// `with_media`: drives that have a volume (true) or the empty ones, such as
/// card readers and optical drives without a disc (false).
pub fn local_drives(with_media: bool) -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
    const DRIVE_NO_ROOT_DIR: u32 = 1;
    const DRIVE_REMOTE: u32 = 4;
    // SAFETY: plain queries on NUL-terminated roots; no buffers are requested.
    unsafe {
        let mask = GetLogicalDrives();
        (0..26u8)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| format!("{}:\\", char::from(b'A' + i)))
            .filter(|root| {
                let wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
                let kind = GetDriveTypeW(wide.as_ptr());
                use std::ptr::null_mut;
                let has_media = GetVolumeInformationW(wide.as_ptr(), null_mut(), 0, null_mut(), null_mut(), null_mut(), null_mut(), 0) != 0;
                kind != DRIVE_REMOTE && kind != DRIVE_NO_ROOT_DIR && has_media == with_media
            })
            .map(PathBuf::from)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn system_drive_has_media_and_lists_are_disjoint() {
        let (with, without) = (super::local_drives(true), super::local_drives(false));
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
        assert!(with.iter().any(|d| d.as_os_str().eq_ignore_ascii_case(&system)), "{with:?}");
        assert!(with.iter().all(|d| !without.contains(d)));
    }
}
