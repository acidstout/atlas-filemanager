//! Preview pane. Hosts the shell preview handler registered for the file type
//! (the ones Explorer's preview pane uses: PDF, Office, text, fonts, ...),
//! created out of process when the handler supports it so a crashing handler
//! cannot take the window down. Without a handler, a large shell thumbnail is
//! shown instead (images, videos).

use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows::core::{Interface, GUID, HSTRING, PWSTR};
use windows::Win32::Foundation::RECT as WRECT;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER};
use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithFile, IInitializeWithStream};
use windows::Win32::UI::Shell::{
    AssocQueryStringW, IInitializeWithItem, IPreviewHandler, IShellItem, SHCreateItemFromParsingName, SHCreateStreamOnFileEx,
    ASSOCF_INIT_DEFAULTTOSTAR, ASSOCSTR_SHELLEXTENSION,
};
use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::{app_ref, scale, theme, wh};

pub const CLASS: windows_sys::core::PCWSTR = w!("HyasPreview");
/// IID_IPreviewHandler, used as the "extra" key under the file type's ShellEx.
const PREVIEW_KEY: &str = "{8895b1c6-b41f-4c1c-a562-0d564250836f}";

pub struct Preview {
    pub host: HWND,
    pub on: bool,
    pub width: i32, // 96-dpi units
    pub path: Option<PathBuf>,
    handler: Option<IPreviewHandler>,
    /// Thumbnail shown when no handler exists; owned, freed on change.
    bitmap: HBITMAP,
    pub generation: u64,
    message: String,
}

pub fn register(instance: windows_sys::Win32::Foundation::HINSTANCE) {
    // SAFETY: plain class registration.
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc_),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: CLASS,
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
    }
}

fn handler_clsid(path: &Path) -> Option<GUID> {
    let ext = path.extension()?.to_string_lossy();
    let mut buf = [0u16; 64];
    let mut len = buf.len() as u32;
    // SAFETY: output buffer and length passed.
    let hr = unsafe {
        AssocQueryStringW(
            ASSOCF_INIT_DEFAULTTOSTAR,
            ASSOCSTR_SHELLEXTENSION,
            &HSTRING::from(format!(".{ext}")),
            &HSTRING::from(PREVIEW_KEY),
            Some(PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
    };
    if hr.is_err() {
        return None;
    }
    let text = String::from_utf16_lossy(&buf[..len.saturating_sub(1) as usize]);
    GUID::try_from(text.trim_matches(['{', '}'])).ok()
}

fn create_handler(clsid: &GUID, path: &Path) -> windows::core::Result<IPreviewHandler> {
    // SAFETY: plain COM creation and initialization.
    unsafe {
        // Out of process first (prevhost.exe surrogate), in process as fallback.
        let handler: IPreviewHandler = CoCreateInstance(clsid, None, CLSCTX_LOCAL_SERVER)
            .or_else(|_| CoCreateInstance(clsid, None, CLSCTX_INPROC_SERVER))?;
        let file = HSTRING::from(path.as_os_str());
        if let Ok(init) = handler.cast::<IInitializeWithFile>() {
            init.Initialize(&file, 0)?; // STGM_READ
        } else if let Ok(init) = handler.cast::<IInitializeWithItem>() {
            let item: IShellItem = SHCreateItemFromParsingName(&file, None)?;
            init.Initialize(&item, 0)?;
        } else {
            let init = handler.cast::<IInitializeWithStream>()?;
            let stream = SHCreateStreamOnFileEx(&file, 0x20, 0, false, None)?; // STGM_READ | STGM_SHARE_DENY_WRITE
            init.Initialize(&stream, 0)?;
        }
        Ok(handler)
    }
}

impl Preview {
    pub fn new(host: HWND) -> Self {
        Preview { host, on: false, width: 320, path: None, handler: None, bitmap: null_mut(), generation: 0, message: String::new() }
    }

    fn host_rect(&self) -> WRECT {
        let mut rc: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(self.host, &mut rc) };
        WRECT { left: rc.left, top: rc.top, right: rc.right, bottom: rc.bottom }
    }

    pub fn clear(&mut self) {
        if let Some(handler) = self.handler.take() {
            // SAFETY: releases the handler's window and file.
            unsafe {
                let _ = handler.Unload();
            }
        }
        if !self.bitmap.is_null() {
            unsafe { DeleteObject(self.bitmap) };
            self.bitmap = null_mut();
        }
        self.message.clear();
        self.path = None;
        unsafe { InvalidateRect(self.host, std::ptr::null(), 1) };
    }

    /// Show `path`. Returns true when a thumbnail should be requested instead.
    pub fn show(&mut self, path: Option<PathBuf>, is_dir: bool) -> bool {
        if path == self.path {
            return false;
        }
        self.clear();
        self.generation += 1;
        let Some(path) = path else { return false };
        self.message = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.path = Some(path.clone());
        if is_dir {
            return false;
        }
        if let Some(clsid) = handler_clsid(&path) {
            if let Ok(handler) = create_handler(&clsid, &path) {
                let rc = self.host_rect();
                // SAFETY: the handler draws into our host window.
                let ok = unsafe { handler.SetWindow(wh(self.host), &rc).and_then(|()| handler.DoPreview()) };
                if ok.is_ok() {
                    self.handler = Some(handler);
                    return false;
                }
                unsafe {
                    let _ = handler.Unload();
                }
            }
        }
        true // no usable handler: show a thumbnail
    }

    pub fn set_thumbnail(&mut self, generation: u64, bitmap: HBITMAP) -> bool {
        if generation != self.generation || self.handler.is_some() {
            return false;
        }
        if !self.bitmap.is_null() {
            unsafe { DeleteObject(self.bitmap) };
        }
        self.bitmap = bitmap;
        unsafe { InvalidateRect(self.host, std::ptr::null(), 1) };
        true
    }

    pub fn resized(&self) {
        if let Some(handler) = &self.handler {
            let rc = self.host_rect();
            // SAFETY: plain COM call.
            unsafe {
                let _ = handler.SetRect(&rc);
            }
        }
    }

    unsafe fn paint(&self, dark: bool, font: HFONT, dpi: u32) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(self.host, &mut ps);
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(self.host, &mut rc);
        let (bg, fg) = if dark { (theme::DARK.window, theme::rgb(170, 170, 170)) } else { (theme::LIGHT.window, theme::rgb(90, 90, 90)) };
        let brush = CreateSolidBrush(bg);
        FillRect(hdc, &rc, brush);
        DeleteObject(brush);
        let pad = scale(12, dpi);
        let mut text_top = rc.top + pad;
        if !self.bitmap.is_null() {
            let mut bm: BITMAP = std::mem::zeroed();
            GetObjectW(self.bitmap, size_of::<BITMAP>() as i32, (&raw mut bm).cast());
            let (max_w, max_h) = ((rc.right - 2 * pad).max(1), (rc.bottom - 4 * pad).max(1));
            let s = (max_w as f32 / bm.bmWidth.max(1) as f32).min(max_h as f32 / bm.bmHeight.max(1) as f32).min(1.0);
            let (w, h) = ((bm.bmWidth as f32 * s) as i32, (bm.bmHeight as f32 * s) as i32);
            let (x, y) = ((rc.right - w) / 2, pad);
            let src = CreateCompatibleDC(hdc);
            let old = SelectObject(src, self.bitmap);
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            SetStretchBltMode(hdc, HALFTONE);
            AlphaBlend(hdc, x, y, w, h, src, 0, 0, bm.bmWidth, bm.bmHeight, blend);
            SelectObject(src, old);
            DeleteDC(src);
            text_top = y + h + pad;
        }
        if !self.message.is_empty() {
            let text: Vec<u16> = self.message.encode_utf16().collect();
            let old = SelectObject(hdc, font);
            SetBkMode(hdc, TRANSPARENT as i32);
            SetTextColor(hdc, fg);
            let mut r = RECT { left: rc.left + pad, top: text_top, right: rc.right - pad, bottom: rc.bottom - pad };
            DrawTextW(hdc, text.as_ptr(), text.len() as i32, &mut r, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS);
            SelectObject(hdc, old);
        }
        EndPaint(self.host, &ps);
    }
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            if let Some(app) = app_ref(GetParent(hwnd)) {
                app.preview.paint(app.ctx.dark, app.ctx.font, app.ctx.dpi);
                return 0;
            }
        }
        WM_ERASEBKGND => return 1,
        WM_SIZE => {
            if let Some(app) = app_ref(GetParent(hwnd)) {
                app.preview.resized();
                InvalidateRect(hwnd, std::ptr::null(), 1);
            }
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
