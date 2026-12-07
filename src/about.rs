//! About box (F1, or "About Hyas" in the window's system menu), and the
//! window menu's Options entry.

use windows_sys::core::{w, HRESULT, PCWSTR};
use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{AppendMenuW, GetSystemMenu, ModifyMenuW, MF_BYCOMMAND, MF_SEPARATOR, MF_STRING, SW_SHOWNORMAL};

/// Icon resource id (see build.rs).
pub const ICON: PCWSTR = 1 as PCWSTR;
/// System-menu commands; must have the low 4 bits clear.
pub const SC_ABOUT: usize = 0x0010;
pub const SC_OPTIONS: usize = 0x0020;

const ENTRIES: [(usize, &str); 2] = [(SC_OPTIONS, "Options..."), (SC_ABOUT, "About Hyas...")];

pub fn add_to_system_menu(hwnd: HWND) {
    // SAFETY: the system menu belongs to our window.
    unsafe {
        let menu = GetSystemMenu(hwnd, 0);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        for (id, text) in ENTRIES {
            AppendMenuW(menu, MF_STRING, id, crate::shell::wide(crate::tr::t(text)).as_ptr());
        }
    }
}

/// The entries above in the current language.
pub fn relabel_system_menu(hwnd: HWND) {
    // SAFETY: the system menu belongs to our window.
    unsafe {
        let menu = GetSystemMenu(hwnd, 0);
        for (id, text) in ENTRIES {
            ModifyMenuW(menu, id as u32, MF_BYCOMMAND | MF_STRING, id, crate::shell::wide(crate::tr::t(text)).as_ptr());
        }
    }
}

/// Body text with `<a>` links (TaskDialog hyperlinks).
fn content() -> String {
    format!(
        "{}\n\
         <a href=\"https://github.com/acidstout/atlas-filemanager\">github.com/acidstout/atlas-filemanager</a>\n\
         {} <a href=\"https://github.com/neondeex/atlas-filemanager\">github.com/neondeex/atlas-filemanager</a>",
        crate::tr::f(
            "Version {}\n\nA fast native Win32 file manager over the Atlas core.\n\nLicensed under the GNU AGPL v3 or later.",
            &[&env!("CARGO_PKG_VERSION")]
        ),
        crate::tr::t("Based on Atlas by neondeex:")
    )
}

unsafe extern "system" fn callback(hwnd: HWND, msg: u32, _: WPARAM, lp: LPARAM, _: isize) -> HRESULT {
    if msg == TDN_HYPERLINK_CLICKED as u32 {
        // Only the two links above can arrive here.
        ShellExecuteW(hwnd, w!("open"), lp as PCWSTR, std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
    0
}

pub fn show(owner: HWND) {
    let text: Vec<u16> = content().encode_utf16().chain(Some(0)).collect();
    // SAFETY: the config and strings outlive the modal call.
    unsafe {
        let mut config: TASKDIALOGCONFIG = std::mem::zeroed();
        config.cbSize = size_of::<TASKDIALOGCONFIG>() as u32;
        config.hwndParent = owner;
        config.hInstance = GetModuleHandleW(std::ptr::null());
        config.dwFlags = TDF_ENABLE_HYPERLINKS | TDF_POSITION_RELATIVE_TO_WINDOW | TDF_ALLOW_DIALOG_CANCELLATION;
        config.dwCommonButtons = TDCBF_OK_BUTTON;
        let title = crate::shell::wide(crate::tr::t("About Hyas"));
        config.pszWindowTitle = title.as_ptr();
        config.Anonymous1.pszMainIcon = ICON;
        config.pszMainInstruction = w!("Hyas");
        config.pszContent = text.as_ptr();
        config.pfCallback = Some(callback);
        TaskDialogIndirect(&config, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn about_text_names_version_and_license() {
        let text = super::content();
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
        assert!(text.contains("AGPL"));
        assert_eq!(text.matches("<a href=").count(), text.matches("</a>").count());
    }
}
