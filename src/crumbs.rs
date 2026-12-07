//! Breadcrumb address bar, drawn over the pane's address edit. Clicking a
//! folder name navigates there; clicking anywhere else switches to the edit
//! field (full path selected). Long paths drop leading segments into "…".

use std::path::{Component, Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::{app_now, app_ref, scale, theme, with_app};

pub const CLASS: windows_sys::core::PCWSTR = w!("HyasCrumbs");
const WM_MOUSELEAVE: u32 = 0x02A3;

pub fn register(instance: windows_sys::Win32::Foundation::HINSTANCE) {
    // SAFETY: plain class registration.
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW, // layout depends on the width: repaint all on resize
            lpfnWndProc: Some(proc_),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: CLASS,
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
    }
}

/// `(label, target)` per folder in `path`, root first.
pub fn segments(path: &Path) -> Vec<(String, PathBuf)> {
    if crate::bin::is_bin(path) {
        return vec![(crate::bin::name(), path.to_path_buf())];
    }
    let mut out = Vec::new();
    let mut acc = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => {
                acc.push(p.as_os_str());
                out.push((p.as_os_str().to_string_lossy().trim_end_matches('\\').to_owned(), acc.clone()));
            }
            Component::RootDir => {
                acc.push("\\");
                if let Some(last) = out.last_mut() {
                    last.1 = acc.clone(); // "C:" navigates to "C:\"
                }
            }
            Component::Normal(name) => {
                acc.push(name);
                out.push((name.to_string_lossy().into_owned(), acc.clone()));
            }
            _ => {}
        }
    }
    out
}

/// Laid-out segments: `(rect, label, target)`, plus the separator positions.
struct Layout {
    items: Vec<(RECT, String, PathBuf)>,
    separators: Vec<RECT>,
}

fn text_width(hdc: HDC, s: &str) -> i32 {
    let w: Vec<u16> = s.encode_utf16().collect();
    let mut size = windows_sys::Win32::Foundation::SIZE { cx: 0, cy: 0 };
    // SAFETY: valid DC and buffer.
    unsafe { GetTextExtentPoint32W(hdc, w.as_ptr(), w.len() as i32, &mut size) };
    size.cx
}

fn layout(hdc: HDC, path: &Path, rc: &RECT, dpi: u32) -> Layout {
    let pad = scale(6, dpi);
    let sep_w = text_width(hdc, "\u{203A}") + 2 * scale(3, dpi);
    let segs = segments(path);
    let widths: Vec<i32> = segs.iter().map(|(l, _)| text_width(hdc, l) + 2 * pad).collect();
    // Keep room on the right so there is always empty space to click into editing.
    let room = rc.right - rc.left - scale(48, dpi);
    let mut first = 0;
    let total = |from: usize| -> i32 { widths[from..].iter().sum::<i32>() + sep_w * (widths.len() - from) as i32 };
    let ellipsis_w = text_width(hdc, "\u{2026}") + 2 * pad;
    while first + 1 < segs.len() && total(first) + if first > 0 { ellipsis_w } else { 0 } > room {
        first += 1;
    }
    let mut items = Vec::new();
    let mut separators = Vec::new();
    let mut x = rc.left + scale(2, dpi);
    let (top, bottom) = (rc.top + scale(3, dpi), rc.bottom - scale(3, dpi));
    if first > 0 {
        // "…" stands for the hidden leading folders and opens the nearest one.
        items.push((RECT { left: x, top, right: x + ellipsis_w, bottom }, "\u{2026}".to_owned(), segs[first - 1].1.clone()));
        x += ellipsis_w;
        separators.push(RECT { left: x, top, right: x + sep_w, bottom });
        x += sep_w;
    }
    for (i, (label, target)) in segs.iter().enumerate().skip(first) {
        items.push((RECT { left: x, top, right: x + widths[i], bottom }, label.clone(), target.clone()));
        x += widths[i];
        if i + 1 < segs.len() {
            separators.push(RECT { left: x, top, right: x + sep_w, bottom });
            x += sep_w;
        }
    }
    Layout { items, separators }
}

fn hit(lay: &Layout, x: i32, y: i32) -> Option<usize> {
    lay.items.iter().position(|(r, _, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

unsafe fn fill(hdc: HDC, rc: &RECT, color: u32) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, rc, brush);
    DeleteObject(brush);
}

unsafe fn paint(hwnd: HWND, pane: usize) {
    let main = GetParent(hwnd);
    let Some(app) = app_ref(main) else { return };
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let screen = BeginPaint(hwnd, &mut ps);
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    let hdc = CreateCompatibleDC(screen);
    let bitmap = CreateCompatibleBitmap(screen, rc.right.max(1), rc.bottom.max(1));
    let old_bitmap = SelectObject(hdc, bitmap);
    let old_font = SelectObject(hdc, app.ctx.font);
    SetBkMode(hdc, TRANSPARENT as i32);
    let dark = app.ctx.dark;
    let palette = if dark { theme::DARK } else { theme::LIGHT };
    let (border, hover_bg, sep_color) = if dark { (theme::rgb(60, 60, 60), theme::rgb(62, 62, 62), theme::rgb(150, 150, 150)) } else { (theme::rgb(130, 135, 144), theme::rgb(229, 243, 255), theme::rgb(110, 110, 110)) };
    fill(hdc, &rc, palette.field);
    if !dark {
        // Same frame the edit control draws (WS_EX_CLIENTEDGE look).
        let brush = CreateSolidBrush(border);
        FrameRect(hdc, &rc, brush);
        DeleteObject(brush);
    }
    let p = &app.panes[pane];
    let lay = layout(hdc, p.path(), &rc, app.ctx.dpi);
    for (i, (r, label, _)) in lay.items.iter().enumerate() {
        if p.crumb_hover == Some(i) {
            fill(hdc, r, hover_bg);
        }
        let mut text_rc = *r;
        let w: Vec<u16> = label.encode_utf16().collect();
        if !w.is_empty() {
            SetTextColor(hdc, palette.text);
            DrawTextW(hdc, w.as_ptr(), w.len() as i32, &mut text_rc, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        }
    }
    let sep: Vec<u16> = "\u{203A}".encode_utf16().collect();
    SetTextColor(hdc, sep_color);
    for r in &lay.separators {
        let mut text_rc = *r;
        DrawTextW(hdc, sep.as_ptr(), sep.len() as i32, &mut text_rc, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
    }
    BitBlt(screen, 0, 0, rc.right, rc.bottom, hdc, 0, 0, SRCCOPY);
    SelectObject(hdc, old_font);
    SelectObject(hdc, old_bitmap);
    DeleteObject(bitmap);
    DeleteDC(hdc);
    EndPaint(hwnd, &ps);
}

/// The segment under client point (x, y), if any.
unsafe fn segment_at(hwnd: HWND, pane: usize, x: i32, y: i32) -> Option<(usize, PathBuf)> {
    let app = app_ref(GetParent(hwnd))?;
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    let hdc = GetDC(hwnd);
    let old = SelectObject(hdc, app.ctx.font);
    let lay = layout(hdc, app.panes[pane].path(), &rc, app.ctx.dpi);
    SelectObject(hdc, old);
    ReleaseDC(hwnd, hdc);
    hit(&lay, x, y).map(|i| (i, lay.items[i].2.clone()))
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let pane = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as usize;
    let pt = POINT { x: i32::from(lp as u16 as i16), y: i32::from((lp >> 16) as u16 as i16) };
    match msg {
        WM_PAINT => {
            paint(hwnd, pane);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE => {
            let hover = segment_at(hwnd, pane, pt.x, pt.y).map(|(i, _)| i);
            // Hover is input: act now or not at all.
            let _ = app_now(GetParent(hwnd), |app| {
                if app.panes[pane].crumb_hover != hover {
                    app.panes[pane].crumb_hover = hover;
                    unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
                }
            });
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            return 0;
        }
        WM_MOUSELEAVE => {
            let _ = app_now(GetParent(hwnd), |app| app.panes[pane].crumb_hover = None);
            InvalidateRect(hwnd, std::ptr::null(), 0);
            return 0;
        }
        WM_LBUTTONDOWN => {
            let target = segment_at(hwnd, pane, pt.x, pt.y);
            with_app(GetParent(hwnd), move |app| {
                app.activate_pane(pane);
                match target {
                    Some((_, path)) => {
                        let (p, ctx) = app.pane_ctx(pane);
                        if path != p.path() {
                            p.navigate(ctx, path, crate::pane::Nav::Push, None);
                        }
                        unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(p.list) };
                    }
                    None => app.panes[pane].begin_edit(),
                }
                app.after_change();
            });
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_cover_drives_and_folders() {
        let s = segments(Path::new(r"C:\Windows\System32"));
        assert_eq!(s.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(), ["C:", "Windows", "System32"]);
        assert_eq!(s[0].1, PathBuf::from(r"C:\"));
        assert_eq!(s[2].1, PathBuf::from(r"C:\Windows\System32"));
        let unc = segments(Path::new(r"\\server\share\docs"));
        assert_eq!(unc.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(), [r"\\server\share", "docs"]);
    }
}
