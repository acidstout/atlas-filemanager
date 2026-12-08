//! The Options dialog (toolbar gear, Ctrl+Comma, window menu). Changes are only
//! returned (and then applied and saved) when it is closed with OK; Cancel,
//! Esc and the close box discard them.

use std::path::PathBuf;
use std::ptr::{null, null_mut};

use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::settings::{Folders, Language, Settings, Theme, ToolbarIcons};
use crate::tr::{self, t};
use crate::{scale, shell::wide, theme};

const CLASS: windows_sys::core::PCWSTR = w!("HyasOptions");
const ID_OK: usize = 1; // IDOK / IDCANCEL: Enter and Esc arrive as these
const ID_CANCEL: usize = 2;
const ID_BROWSE: usize = 10;
const ID_START: usize = 11;
const ID_OPEN_FOLDER: usize = 12;
const ID_HIDDEN: usize = 30;
const ID_LOG: usize = 31;
const ID_EMPTY_DRIVES: usize = 32;
const ID_AUTO_SIZES: usize = 33;
/// Label of a checkbox: + its checkbox id.
const LABEL: usize = 100;
// Static control styles (windows-sys keeps them behind another feature).
const SS_LEFT: u32 = 0;
const SS_NOTIFY: u32 = 0x100;
const SS_CENTERIMAGE: u32 = 0x200;

struct State {
    theme: HWND,
    language: HWND,
    icons: HWND,
    start: HWND,
    folder: HWND,
    browse: HWND,
    folders: HWND,
    hidden: HWND,
    empty_drives: HWND,
    auto_sizes: HWND,
    log: HWND,
    dark: bool,
    window_brush: HBRUSH,
    field_brush: HBRUSH,
    done: bool,
    ok: bool,
}

fn get_text(h: HWND) -> String {
    // SAFETY: the buffer is sized from the control's own length.
    unsafe {
        let len = GetWindowTextLengthW(h);
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

fn selected(combo: HWND) -> usize {
    // SAFETY: plain message.
    unsafe { SendMessageW(combo, CB_GETCURSEL, 0, 0).max(0) as usize }
}

fn checked(button: HWND) -> bool {
    // SAFETY: plain message.
    unsafe { SendMessageW(button, BM_GETCHECK, 0, 0) == 1 }
}

impl State {
    fn sync_start(&self) {
        let on = selected(self.start) == 1;
        // SAFETY: our own child windows.
        unsafe {
            EnableWindow(self.folder, i32::from(on));
            EnableWindow(self.browse, i32::from(on));
        }
    }

    fn read(&self) -> Settings {
        let folder = get_text(self.folder);
        Settings {
            theme: [Theme::System, Theme::Light, Theme::Dark][selected(self.theme).min(2)],
            language: [Language::System, Language::English, Language::German][selected(self.language).min(2)],
            toolbar_icons: [ToolbarIcons::Small, ToolbarIcons::Medium, ToolbarIcons::Large][selected(self.icons).min(2)],
            start_folder: (selected(self.start) == 1 && !folder.trim().is_empty()).then(|| PathBuf::from(folder.trim())),
            folders: [Folders::First, Folders::Last, Folders::Mixed][selected(self.folders).min(2)],
            show_hidden: checked(self.hidden),
            show_empty_drives: checked(self.empty_drives),
            auto_sizes: checked(self.auto_sizes),
            log: checked(self.log),
        }
    }
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
    let Some(state) = state.as_mut() else { return DefWindowProcW(hwnd, msg, wp, lp) };
    let palette = if state.dark { theme::DARK } else { theme::LIGHT };
    match msg {
        WM_COMMAND => {
            let (id, code) = (wp & 0xFFFF, (wp >> 16) as u32);
            match id {
                ID_OK | ID_CANCEL => {
                    state.ok = id == ID_OK;
                    state.done = true;
                }
                ID_START if code == CBN_SELCHANGE => state.sync_start(),
                ID_BROWSE => {
                    let start = PathBuf::from(get_text(state.folder));
                    let start = if start.is_dir() { start } else { std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default() };
                    if let Some(dir) = crate::shellops::pick_folder(crate::wh(hwnd), t("Start folder"), &start) {
                        SetWindowTextW(state.folder, wide(&dir.to_string_lossy()).as_ptr());
                    }
                }
                ID_OPEN_FOLDER => {
                    let dir = crate::settings::folder();
                    #[allow(clippy::disallowed_methods)] // reason: creates the settings folder once, if missing
                    let _ = std::fs::create_dir_all(&dir);
                    windows_sys::Win32::UI::Shell::ShellExecuteW(hwnd, w!("open"), wide(&dir.to_string_lossy()).as_ptr(), null(), null(), SW_SHOWNORMAL);
                }
                // Clicking a checkbox's label toggles it.
                id if id >= LABEL && code == STN_CLICKED => {
                    let check = GetDlgItem(hwnd, (id - LABEL) as i32);
                    SendMessageW(check, BM_SETCHECK, usize::from(!checked(check)), 0);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            state.done = true;
            0
        }
        WM_ERASEBKGND => {
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            FillRect(wp as HDC, &rc, state.window_brush);
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            SetTextColor(wp as HDC, palette.text);
            SetBkColor(wp as HDC, palette.window);
            state.window_brush as LRESULT
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            SetTextColor(wp as HDC, palette.text);
            SetBkColor(wp as HDC, palette.field);
            state.field_brush as LRESULT
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Show the dialog; `Some` with the new settings when closed with OK.
pub fn show(owner: HWND, current: &Settings, font: HFONT, dpi: u32, dark: bool) -> Option<Settings> {
    // SAFETY: a modal window owned by `owner`; the owner is re-enabled before return.
    unsafe {
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc_),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: CLASS,
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc); // fails harmlessly when already registered
        let s = |v: i32| scale(v, dpi);
        let (pad, row, label_w) = (s(14), s(30), s(150));
        let width = s(560);
        // Rows: 2 headers + 3 + 1 header + 4 (start, folder, folders, hidden) + header + 2 + buttons.
        let height = pad * 2 + row * 16 + s(24);
        let mut frame = RECT { left: 0, top: 0, right: width, bottom: height };
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        AdjustWindowRectEx(&mut frame, style, 0, WS_EX_DLGMODALFRAME);
        let (fw, fh) = (frame.right - frame.left, frame.bottom - frame.top);
        let mut owner_rc: RECT = std::mem::zeroed();
        GetWindowRect(owner, &mut owner_rc);
        let (x, y) = (owner_rc.left + (owner_rc.right - owner_rc.left - fw) / 2, owner_rc.top + (owner_rc.bottom - owner_rc.top - fh) / 2);
        let dialog = CreateWindowExW(WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT, CLASS, wide(t("Options")).as_ptr(), style, x, y, fw, fh, owner, null_mut(), instance, null());
        if dialog.is_null() {
            return None;
        }
        theme::caption(dialog, dark);
        let palette = if dark { theme::DARK } else { theme::LIGHT };
        let mut y = pad;
        let control_x = pad + label_w;
        let control_w = width - control_x - pad;
        let make = |class: windows_sys::core::PCWSTR, text: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: usize| {
            let h = CreateWindowExW(0, class, wide(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, x, y, w, h, dialog, id as _, instance, null());
            SendMessageW(h, WM_SETFONT, font as usize, 1);
            h
        };
        let combo = |y: i32, items: &[String], sel: usize, id: usize| {
            let c = make(w!("COMBOBOX"), "", CBS_DROPDOWNLIST as u32 | WS_VSCROLL | WS_TABSTOP, control_x, y, control_w, s(200), id);
            for item in items {
                SendMessageW(c, CB_ADDSTRING, 0, wide(item).as_ptr() as isize);
            }
            SendMessageW(c, CB_SETCURSEL, sel, 0);
            theme::set_theme(c, dark, w!("DarkMode_CFD"), w!("Explorer"));
            theme::dark_frame(c);
            c
        };
        let label = |y: i32, text: &str| make(w!("STATIC"), text, SS_LEFT | SS_CENTERIMAGE, pad, y, label_w, s(24), 0);
        let header = |y: i32, text: &str| make(w!("STATIC"), text, SS_LEFT, pad, y + s(4), width - 2 * pad, s(20), 0);
        let check = |y: i32, text: &str, on: bool, id: usize| {
            let b = make(w!("BUTTON"), "", BS_AUTOCHECKBOX as u32 | WS_TABSTOP, control_x, y + s(4), s(18), s(18), id);
            SendMessageW(b, BM_SETCHECK, usize::from(on), 0);
            theme::set_theme(b, dark, w!("DarkMode_Explorer"), w!("Explorer"));
            // A separate label: checkbox text ignores the dark colours.
            make(w!("STATIC"), text, SS_LEFT | SS_NOTIFY | SS_CENTERIMAGE, control_x + s(24), y, control_w - s(24), s(26), LABEL + id);
            b
        };
        let words = |keys: &[&'static str]| keys.iter().map(|k| t(k).to_owned()).collect::<Vec<_>>();

        header(y, t("Appearance"));
        y += row;
        label(y, t("Design:"));
        let theme_combo = combo(y, &words(&["Like Windows", "Light", "Dark"]), current.theme as usize, 0);
        y += row + s(4);
        label(y, t("Language:"));
        let system_name = if tr::system() == tr::Lang::German { "Deutsch" } else { "English" };
        let languages = [format!("{} ({system_name})", t("Like Windows")), "English".to_owned(), "Deutsch".to_owned()];
        let language_combo = combo(y, &languages, current.language as usize, 0);
        y += row + s(4);
        label(y, t("Toolbar icons:"));
        let icons_combo = combo(y, &words(&["Small", "Medium", "Large"]), current.toolbar_icons as usize, 0);
        y += row + s(10);

        header(y, t("Folders"));
        y += row;
        label(y, t("On start:"));
        let start_combo = combo(y, &words(&["Restore the last session", "Open this folder:"]), usize::from(current.start_folder.is_some()), ID_START);
        y += row + s(4);
        let browse_w = s(36);
        let folder_text = current.start_folder.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let folder_edit = make(w!("EDIT"), &folder_text, ES_AUTOHSCROLL as u32 | WS_BORDER | WS_TABSTOP, control_x, y, control_w - browse_w - s(6), s(24), 0);
        theme::set_theme(folder_edit, dark, w!("DarkMode_CFD"), w!("Explorer"));
        theme::dark_frame(folder_edit);
        let browse = make(w!("BUTTON"), "...", BS_PUSHBUTTON as u32 | WS_TABSTOP, control_x + control_w - browse_w, y - s(1), browse_w, s(26), ID_BROWSE);
        theme::set_theme(browse, dark, w!("DarkMode_Explorer"), w!("Explorer"));
        theme::dark_frame(browse);
        y += row + s(4);
        label(y, t("Folders in lists:"));
        let folders_combo = combo(y, &words(&["First", "Last", "Mixed with files"]), current.folders as usize, 0);
        y += row + s(4);
        let hidden = check(y, t("Show hidden files"), current.show_hidden, ID_HIDDEN);
        y += row;
        let empty_drives = check(y, t("Show empty drives (no disc or card)"), current.show_empty_drives, ID_EMPTY_DRIVES);
        y += row;
        let auto_sizes = check(y, t("Calculate folder sizes automatically (SSD and NVMe drives)"), current.auto_sizes, ID_AUTO_SIZES);
        y += row + s(10);

        header(y, t("Diagnostics"));
        y += row;
        let log = check(y, t("Write a diagnostic log (hyas.log in the settings folder)"), current.log, ID_LOG);
        y += row + s(4);
        let open = make(w!("BUTTON"), t("Open settings folder"), BS_PUSHBUTTON as u32 | WS_TABSTOP, control_x, y, s(220), s(28), ID_OPEN_FOLDER);
        theme::set_theme(open, dark, w!("DarkMode_Explorer"), w!("Explorer"));
        theme::dark_frame(open);

        let (bw, bh) = (s(100), s(30));
        let ok = make(w!("BUTTON"), t("OK"), BS_DEFPUSHBUTTON as u32 | WS_TABSTOP, width - pad - 2 * bw - s(8), height - pad - bh, bw, bh, ID_OK);
        let cancel = make(w!("BUTTON"), t("Cancel"), BS_PUSHBUTTON as u32 | WS_TABSTOP, width - pad - bw, height - pad - bh, bw, bh, ID_CANCEL);
        for b in [ok, cancel] {
            theme::set_theme(b, dark, w!("DarkMode_Explorer"), w!("Explorer"));
            theme::dark_frame(b);
        }

        let mut state = State {
            theme: theme_combo,
            language: language_combo,
            icons: icons_combo,
            start: start_combo,
            folder: folder_edit,
            browse,
            folders: folders_combo,
            hidden,
            empty_drives,
            auto_sizes,
            log,
            dark,
            window_brush: CreateSolidBrush(palette.window),
            field_brush: CreateSolidBrush(palette.field),
            done: false,
            ok: false,
        };
        state.sync_start();
        SetWindowLongPtrW(dialog, GWLP_USERDATA, (&raw mut state) as isize);
        EnableWindow(owner, 0);
        ShowWindow(dialog, SW_SHOW);
        SetFocus(theme_combo);
        let mut msg: MSG = std::mem::zeroed();
        while !state.done && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            // Tab between controls; Enter = OK, Esc = Cancel.
            if IsDialogMessageW(dialog, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let result = state.ok.then(|| state.read());
        EnableWindow(owner, 1);
        SetWindowLongPtrW(dialog, GWLP_USERDATA, 0);
        DestroyWindow(dialog);
        DeleteObject(state.window_brush);
        DeleteObject(state.field_brush);
        SetForegroundWindow(owner);
        result
    }
}
