//! Windows drive capabilities, safe USB/media ejection, and native Format dialog.
#![allow(unsafe_code)]

use std::ffi::OsStr;
use std::mem::{size_of, zeroed};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::Duration;

use windows_sys::Win32::Foundation::{GetLastError, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDriveTypeW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Ioctl::{
    PropertyStandardQuery, StorageDeviceProperty, FSCTL_DISMOUNT_VOLUME, FSCTL_LOCK_VOLUME,
    IOCTL_STORAGE_EJECT_MEDIA, IOCTL_STORAGE_MEDIA_REMOVAL, IOCTL_STORAGE_QUERY_PROPERTY,
    PREVENT_MEDIA_REMOVAL, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_REMOTE: u32 = 4;
const DRIVE_CDROM: u32 = 5;
const BUS_TYPE_USB: i32 = 7;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const SHFMT_ID_DEFAULT: u32 = 0xFFFF;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DriveCapabilities {
    pub drive_letter: Option<char>,
    pub is_removable: bool,
    pub is_usb: bool,
    pub is_optical: bool,
    pub is_remote: bool,
    pub is_system: bool,
    pub can_eject: bool,
    pub can_format: bool,
}

fn drive_letter_from_root(root: &Path) -> Option<char> {
    let s = root.to_string_lossy();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
    let b = s.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        Some((b[0] as char).to_ascii_uppercase())
    } else {
        None
    }
}

fn is_system_drive(letter: char) -> bool {
    std::env::var("SystemDrive")
        .ok()
        .and_then(|v| v.chars().next())
        .is_some_and(|sys| sys.eq_ignore_ascii_case(&letter))
}

fn query_is_usb_bus(letter: char) -> bool {
    let device = super::wide(OsStr::new(&format!(r"\\.\{letter}:")));
    let handle = unsafe {
        CreateFileW(
            device.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            0,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return false;
    }
    let handle = super::Handle(handle);
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut desc: STORAGE_DEVICE_DESCRIPTOR = unsafe { zeroed() };
    let mut returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&raw const query).cast(),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            (&raw mut desc).cast(),
            size_of::<STORAGE_DEVICE_DESCRIPTOR>() as u32,
            &mut returned,
            null_mut(),
        )
    };
    ok != 0 && returned as usize >= size_of::<STORAGE_DEVICE_DESCRIPTOR>() && desc.BusType == BUS_TYPE_USB
}

/// Inspect a Windows drive root (e.g. `E:\`) and report whether it supports
/// Eject and Format actions.
pub fn drive_capabilities(root: &Path) -> DriveCapabilities {
    let Some(letter) = drive_letter_from_root(root) else {
        return DriveCapabilities::default();
    };
    let root_str = format!("{letter}:\\");
    let root_w = super::wide(OsStr::new(&root_str));
    let dtype = unsafe { GetDriveTypeW(root_w.as_ptr()) };
    let is_removable = dtype == DRIVE_REMOVABLE;
    let is_optical = dtype == DRIVE_CDROM;
    let is_remote = dtype == DRIVE_REMOTE;
    let is_system = is_system_drive(letter);
    let is_usb = !is_remote && !is_optical && query_is_usb_bus(letter);
    let can_eject = !is_system && (is_removable || is_usb || is_optical);
    let can_format = !is_system && !is_optical && !is_remote;

    DriveCapabilities {
        drive_letter: Some(letter),
        is_removable,
        is_usb,
        is_optical,
        is_remote,
        is_system,
        can_eject,
        can_format,
    }
}

/// Safely lock, dismount, and eject a removable or USB volume.
pub fn eject_drive(root: &Path) -> Result<(), String> {
    let letter = drive_letter_from_root(root)
        .ok_or_else(|| "Not a valid drive letter.".to_string())?;
    if is_system_drive(letter) {
        return Err("Cannot eject the Windows system drive.".to_string());
    }

    let device = super::wide(OsStr::new(&format!(r"\\.\{letter}:")));
    let handle = unsafe {
        CreateFileW(
            device.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            0,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        let err = unsafe { GetLastError() };
        return Err(format!("Could not open drive {letter}: (Win32 error {err})."));
    }
    let handle = super::Handle(handle);

    // Retry volume lock briefly in case Atlas's own directory watcher just closed.
    let mut locked = false;
    let mut returned = 0u32;
    for _ in 0..5 {
        let ok = unsafe {
            DeviceIoControl(
                handle.0,
                FSCTL_LOCK_VOLUME,
                null(),
                0,
                null_mut(),
                0,
                &mut returned,
                null_mut(),
            )
        };
        if ok != 0 {
            locked = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    if !locked {
        return Err(format!(
            "Drive {letter}: is currently in use by another program. Close open files and try again."
        ));
    }

    let dismounted = unsafe {
        DeviceIoControl(
            handle.0,
            FSCTL_DISMOUNT_VOLUME,
            null(),
            0,
            null_mut(),
            0,
            &mut returned,
            null_mut(),
        )
    };
    if dismounted == 0 {
        let err = unsafe { GetLastError() };
        return Err(format!("Failed to dismount drive {letter}: (Win32 error {err})."));
    }

    let allow_removal = PREVENT_MEDIA_REMOVAL {
        PreventMediaRemoval: 0,
    };
    let _ = unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_STORAGE_MEDIA_REMOVAL,
            (&raw const allow_removal).cast(),
            size_of::<PREVENT_MEDIA_REMOVAL>() as u32,
            null_mut(),
            0,
            &mut returned,
            null_mut(),
        )
    };

    let ejected = unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_STORAGE_EJECT_MEDIA,
            null(),
            0,
            null_mut(),
            0,
            &mut returned,
            null_mut(),
        )
    };
    if ejected == 0 {
        // Volume is already locked and cleanly dismounted (safe to unplug on many USB bridges).
        // Still try Shell "eject" verb as secondary trigger for external USB enclosures.
        let _ = invoke_shell_eject_verb(letter);
    }
    Ok(())
}

fn invoke_shell_eject_verb(letter: char) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb = super::wide(OsStr::new("eject"));
    let target = super::wide(OsStr::new(&format!("{letter}:\\")));
    let res = unsafe {
        ShellExecuteW(
            0,
            verb.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    res > 32
}

/// Open the native Windows Format Drive dialog (`SHFormatDrive`) for `root` on
/// a background thread so the modal dialog never blocks the UI loop.
pub fn format_drive(owner_hwnd: isize, root: &Path) -> Result<(), String> {
    let letter = drive_letter_from_root(root)
        .ok_or_else(|| "Not a valid drive letter.".to_string())?;
    if is_system_drive(letter) {
        return Err("Cannot format the Windows system drive.".to_string());
    }
    let drive_index = (letter as u8 - b'A') as u32;
    std::thread::Builder::new()
        .name(format!("atlas-format-{letter}"))
        .spawn(move || {
            let shell32 = super::wide(OsStr::new("shell32.dll"));
            let module = unsafe { LoadLibraryW(shell32.as_ptr()) };
            if module == 0 {
                return;
            }
            if let Some(proc) = unsafe { GetProcAddress(module, c"SHFormatDrive".as_ptr().cast()) } {
                let func: unsafe extern "system" fn(isize, u32, u32, u32) -> u32 =
                    unsafe { std::mem::transmute(proc) };
                let _ = unsafe { func(owner_hwnd, drive_index, SHFMT_ID_DEFAULT, 0) };
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}
