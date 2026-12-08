//! Light/dark appearance for classic Win32 controls.
//!
//! Windows 10 has no public dark-mode API for Win32. What verifiably works on
//! 19045: uxtheme ordinals 135/133/104/136, DWM attribute 20 plus
//! `SetWindowCompositionAttribute(WCA_USEDARKMODECOLORS)` for the caption, and a
//! WM_NCACTIVATE pair so the caption repaints immediately.

use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::core::{w, BOOL, PCWSTR};
use windows_sys::Win32::Foundation::{COLORREF, HWND};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
use windows_sys::Win32::UI::Controls::SetWindowTheme;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_NCACTIVATE};

#[derive(Clone, Copy)]
pub struct Palette {
    pub window: COLORREF,
    pub field: COLORREF,
    pub text: COLORREF,
}

pub const LIGHT: Palette = Palette { window: rgb(255, 255, 255), field: rgb(255, 255, 255), text: rgb(0, 0, 0) };
/// Text a notch below white: full white on near-black glares.
pub const DARK: Palette = Palette { window: rgb(25, 25, 25), field: rgb(43, 43, 43), text: rgb(222, 222, 222) };
/// Frame of fields (edits, combo boxes) in dark mode; Windows draws them light.
pub const DARK_FRAME: COLORREF = rgb(78, 78, 78);

static DARK_NOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The app's current mode, for controls that draw their own frame.
pub fn set_dark_now(dark: bool) {
    DARK_NOW.store(dark, std::sync::atomic::Ordering::Relaxed);
}

/// Paint `hwnd`'s border (edit, combo box, push button) dark while dark mode is on; light
/// mode keeps Windows' own frame. Re-drawn on every theme switch.
pub fn dark_frame(hwnd: HWND) {
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    // SAFETY: subclass of our own control; the proc keeps no state.
    unsafe { SetWindowSubclass(hwnd, Some(frame_proc), 0x46524D, 0) };
}

unsafe extern "system" fn frame_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize, _: usize, _: usize) -> isize {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FrameRect, GetWindowDC, ReleaseDC};
    use windows_sys::Win32::UI::Shell::DefSubclassProc;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, WM_NCPAINT, WM_PAINT};
    let result = DefSubclassProc(hwnd, msg, wp, lp);
    if (msg == WM_NCPAINT || msg == WM_PAINT) && DARK_NOW.load(std::sync::atomic::Ordering::Relaxed) {
        let mut rc: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut rc);
        let rc = RECT { left: 0, top: 0, right: rc.right - rc.left, bottom: rc.bottom - rc.top };
        let dc = GetWindowDC(hwnd);
        // Outer line in the frame colour; a 3D edge's inner line takes the field colour.
        let (outer, inner) = (CreateSolidBrush(DARK_FRAME), CreateSolidBrush(DARK.field));
        FrameRect(dc, &rc, outer);
        let inset = RECT { left: 1, top: 1, right: rc.right - 1, bottom: rc.bottom - 1 };
        FrameRect(dc, &inset, inner);
        DeleteObject(outer);
        DeleteObject(inner);
        ReleaseDC(hwnd, dc);
    }
    result
}

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

/// `AppsUseLightTheme == 0` in the user's personalisation settings.
pub fn system_prefers_dark() -> bool {
    let mut value: u32 = 1;
    let mut size = 4u32;
    // SAFETY: valid key/value names and a 4-byte output buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    status == 0 && value == 0
}

/// Windows 11 (build 22000 or later), read once from the registry.
pub fn is_windows_11() -> bool {
    static WIN11: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WIN11.get_or_init(|| {
        let mut buf = [0u16; 16];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: valid key/value names and an output buffer of `size` bytes.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("Software\\Microsoft\\Windows NT\\CurrentVersion"),
                w!("CurrentBuildNumber"),
                RRF_RT_REG_SZ,
                null_mut(),
                buf.as_mut_ptr().cast(),
                &mut size,
            )
        };
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        status == 0 && String::from_utf16_lossy(&buf[..len]).parse::<u32>().is_ok_and(|build| build >= 22000)
    })
}

unsafe fn uxtheme(ordinal: usize) -> Option<unsafe extern "system" fn() -> isize> {
    let module = LoadLibraryExW(w!("uxtheme.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
    if module.is_null() {
        return None;
    }
    GetProcAddress(module, ordinal as *const u8)
}

/// Process-wide preference; call once before creating windows.
pub fn init_app(dark: bool) {
    // SAFETY: ordinals 135/104/136 exist since Windows 10 1809 and take these signatures.
    unsafe {
        if let Some(f) = uxtheme(135) {
            let set_preferred_app_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            set_preferred_app_mode(if dark { 2 } else { 3 }); // ForceDark / ForceLight
        }
        if let Some(f) = uxtheme(104) {
            let refresh: unsafe extern "system" fn() = std::mem::transmute(f);
            refresh();
        }
        if let Some(f) = uxtheme(136) {
            let flush_menu_themes: unsafe extern "system" fn() = std::mem::transmute(f);
            flush_menu_themes();
        }
    }
}

/// Opt one window (and its theme parts) into dark rendering.
pub fn allow_dark(hwnd: HWND, dark: bool) {
    // SAFETY: ordinal 133 is AllowDarkModeForWindow(HWND, BOOL) -> BOOL.
    unsafe {
        if let Some(f) = uxtheme(133) {
            let allow: unsafe extern "system" fn(HWND, BOOL) -> BOOL = std::mem::transmute(f);
            allow(hwnd, BOOL::from(dark));
        }
    }
}

#[repr(C)]
struct CompositionData {
    attrib: u32,
    data: *mut c_void,
    size: usize,
}

/// Dark or light caption for a top-level window.
pub fn caption(hwnd: HWND, dark: bool) {
    allow_dark(hwnd, dark);
    let mut on: BOOL = BOOL::from(dark);
    // SAFETY: attribute 20 takes a BOOL; user32's SetWindowCompositionAttribute
    // takes the WINDOWCOMPOSITIONATTRIBDATA layout declared above.
    unsafe {
        DwmSetWindowAttribute(hwnd, 20, (&raw const on).cast(), 4);
        let user32 = LoadLibraryExW(w!("user32.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if let Some(f) = GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr().cast()) {
            let set: unsafe extern "system" fn(HWND, *mut CompositionData) -> BOOL = std::mem::transmute(f);
            let mut data = CompositionData { attrib: 26, data: (&raw mut on).cast(), size: 4 };
            set(hwnd, &mut data);
        }
        // The caption only repaints on an activation change.
        let active = GetActiveWindow() == hwnd;
        SendMessageW(hwnd, WM_NCACTIVATE, usize::from(!active), 0);
        SendMessageW(hwnd, WM_NCACTIVATE, usize::from(active), 0);
    }
}

pub fn set_theme(hwnd: HWND, dark: bool, dark_name: PCWSTR, light_name: PCWSTR) {
    allow_dark(hwnd, dark);
    // SAFETY: plain call with static wide strings.
    unsafe {
        SetWindowTheme(hwnd, if dark { dark_name } else { light_name }, std::ptr::null());
    }
}
