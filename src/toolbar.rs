//! Per-pane toolbar under the address bar: gray navigation arrows, then
//! coloured file-operation groups, icon-only with tooltips.

use std::cell::RefCell;
use std::ptr::{null, null_mut};

use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::{TOOLTIPS_CLASSW, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_NEWTOOLRECTW, TTTOOLINFOW, TTS_ALWAYSTIP, TTS_NOPREFIX};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::{app_now, app_ref, scale, theme, with_app};

pub const CLASS: windows_sys::core::PCWSTR = w!("HyasTools");
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Toolbar height in 96-dpi units for glyphs of `icon` px.
pub fn height(icon: i32) -> i32 {
    icon + 16
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Back,
    Forward,
    Up,
    Refresh,
    Cut,
    Copy,
    Paste,
    MoveTo,
    CopyTo,
    Restore,
    Delete,
    Sizes,
    Properties,
    Options,
    Split,
}

/// Button, Segoe MDL2 glyph, tooltip (English key for `tr::t`), colour (None = gray), group.
type Button = (Tool, char, &'static str, Option<(u8, u8, u8)>, u8);

pub const BUTTONS: [Button; 15] = [
    (Tool::Back, '\u{E72B}', "Back (Alt+Left)", None, 0),
    (Tool::Forward, '\u{E72A}', "Forward (Alt+Right)", None, 0),
    (Tool::Up, '\u{E74A}', "Up to parent folder (Alt+Up)", None, 0),
    (Tool::Refresh, '\u{E72C}', "Refresh (F5)", None, 0),
    (Tool::Cut, '\u{E8C6}', "Cut (Ctrl+X)", Some((230, 120, 20)), 1),
    (Tool::Copy, '\u{E8C8}', "Copy (Ctrl+C)", Some((30, 120, 220)), 1),
    (Tool::Paste, '\u{E77F}', "Paste (Ctrl+V)", Some((40, 150, 60)), 1),
    (Tool::MoveTo, '\u{E8DE}', "Move to...", Some((140, 80, 200)), 1),
    (Tool::CopyTo, '\u{F413}', "Copy to...", Some((0, 150, 150)), 1),
    (Tool::Restore, '\u{E7A7}', "Restore: undo last operation (Ctrl+Z)", Some((220, 160, 0)), 2),
    (Tool::Delete, '\u{E74D}', "Delete (Del; Shift+Del: permanently)", Some((210, 40, 40)), 2),
    (Tool::Sizes, '\u{EB05}', "Folder sizes: scan this drive (again: stop)", Some((200, 90, 150)), 3),
    (Tool::Properties, '\u{E946}', "Properties (Alt+Enter)", Some((90, 110, 140)), 3),
    (Tool::Options, '\u{E713}', "Options (Ctrl+,)", None, 3),
    (Tool::Split, '\u{E90D}', "Open another pane (Ctrl+Shift+S; close this pane: Ctrl+Shift+W)", None, 4),
];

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

/// Button rectangles for a toolbar of client size `w` x `h`. The last button
/// (Split) sits at the right end; buttons that would reach it are left out
/// (empty rect) in narrow panes.
fn rects(dpi: u32, icon: i32, w: i32, h: i32) -> [RECT; BUTTONS.len()] {
    let size = scale(icon + 12, dpi);
    let top = (h - size) / 2;
    let mut x = scale(2, dpi);
    let mut out = [RECT { left: 0, top: 0, right: 0, bottom: 0 }; BUTTONS.len()];
    let last = out.len() - 1;
    let split = (w - scale(2, dpi) - size).max(x);
    for (i, b) in BUTTONS.iter().enumerate().take(last) {
        if i > 0 && BUTTONS[i - 1].4 != b.4 {
            x += scale(17, dpi); // group gap (separator drawn in its middle)
        }
        if x + size + scale(17, dpi) > split {
            break;
        }
        out[i] = RECT { left: x, top, right: x + size, bottom: top + size };
        x += size + scale(2, dpi);
    }
    out[last] = RECT { left: split, top, right: split + size, bottom: top + size };
    out
}

/// Create the toolbar and its tooltips for pane `index`.
pub unsafe fn create(parent: HWND, instance: windows_sys::Win32::Foundation::HINSTANCE, index: usize) -> (HWND, HWND) {
    let tools = CreateWindowExW(0, CLASS, null(), WS_CHILD, 0, 0, 0, 0, parent, null_mut(), instance, null());
    SetWindowLongPtrW(tools, GWLP_USERDATA, index as isize);
    let tips = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, null(), WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX, 0, 0, 0, 0, tools, null_mut(), instance, null());
    for (i, b) in BUTTONS.iter().enumerate() {
        let text: Vec<u16> = crate::tr::t(b.2).encode_utf16().chain(Some(0)).collect();
        let mut info: TTTOOLINFOW = std::mem::zeroed();
        info.cbSize = size_of::<TTTOOLINFOW>() as u32;
        info.uFlags = TTF_SUBCLASS;
        info.hwnd = tools;
        info.uId = i;
        info.lpszText = text.as_ptr().cast_mut(); // copied by the control
        SendMessageW(tips, TTM_ADDTOOLW, 0, (&raw const info) as isize);
    }
    (tools, tips)
}

/// Tooltip texts again, after the language changed.
pub fn retitle(tools: HWND, tips: HWND) {
    use windows_sys::Win32::UI::Controls::TTM_UPDATETIPTEXTW;
    for (i, b) in BUTTONS.iter().enumerate() {
        let text: Vec<u16> = crate::tr::t(b.2).encode_utf16().chain(Some(0)).collect();
        // SAFETY: TTTOOLINFOW is sized and lives for the call; the text is copied.
        unsafe {
            let mut info: TTTOOLINFOW = std::mem::zeroed();
            info.cbSize = size_of::<TTTOOLINFOW>() as u32;
            info.hwnd = tools;
            info.uId = i;
            info.lpszText = text.as_ptr().cast_mut();
            SendMessageW(tips, TTM_UPDATETIPTEXTW, 0, (&raw const info) as isize);
        }
    }
}

/// Tooltip areas follow the buttons after a layout / DPI change.
pub fn sync_tips(tools: HWND, tips: HWND, dpi: u32, icon: i32, w: i32, h: i32) {
    for (i, rc) in rects(dpi, icon, w, h).into_iter().enumerate() {
        // SAFETY: TTTOOLINFOW is sized and lives for the call.
        unsafe {
            let mut info: TTTOOLINFOW = std::mem::zeroed();
            info.cbSize = size_of::<TTTOOLINFOW>() as u32;
            info.hwnd = tools;
            info.uId = i;
            info.rect = rc;
            SendMessageW(tips, TTM_NEWTOOLRECTW, 0, (&raw const info) as isize);
        }
    }
}

/// Glyphs are drawn this many times larger, then averaged down to an alpha mask:
/// GDI's own small grayscale antialiasing looks thin and ragged.
const OVERSAMPLE: i32 = 8;
/// Edge contrast of the glyph masks (1 = plain box filter).
const SHARPEN: f32 = 1.4;

/// A glyph's coverage mask (0..=255) at a button size: glyph, w, h, mask.
type Mask = (char, i32, i32, Vec<u8>);

thread_local! {
    /// The glyph masks for one DPI.
    static MASKS: RefCell<(u32, Vec<Mask>)> = const { RefCell::new((0, Vec::new())) };
}

/// How far each stroke is widened per side, in oversampled pixels (a quarter pixel).
fn widen(dpi: u32) -> i32 {
    ((dpi as i32 * OVERSAMPLE / 4 + 48) / 96).max(1)
}

/// White glyph on black at OVERSAMPLE size, stamped around a small disc to
/// thicken the strokes, then box-filtered down to `w` x `h` coverage.
unsafe fn render_mask(ch: char, w: i32, h: i32, dpi: u32, icon: i32) -> Vec<u8> {
    let (bw, bh) = (w * OVERSAMPLE, h * OVERSAMPLE);
    let dc = CreateCompatibleDC(null_mut());
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = bw;
    info.bmiHeader.biHeight = -bh; // top-down
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits: *mut core::ffi::c_void = null_mut();
    let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let mut mask = vec![0u8; (w * h) as usize];
    if dib.is_null() || bits.is_null() {
        DeleteDC(dc);
        return mask;
    }
    let old_bitmap = SelectObject(dc, dib); // a new DIB section is all zero: black
    let font = CreateFontW(-scale(icon, dpi) * OVERSAMPLE, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, ANTIALIASED_QUALITY as u32, 0, w!("Segoe MDL2 Assets"));
    let old_font = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, 0x00FF_FFFF);
    let glyph: Vec<u16> = ch.encode_utf16(&mut [0; 2]).to_vec();
    let r = widen(dpi);
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                let mut rc = RECT { left: dx, top: dy, right: bw + dx, bottom: bh + dy };
                DrawTextW(dc, glyph.as_ptr(), glyph.len() as i32, &mut rc, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
            }
        }
    }
    GdiFlush();
    let px = std::slice::from_raw_parts(bits as *const u32, (bw * bh) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0u32;
            for sy in 0..OVERSAMPLE {
                let row = ((y * OVERSAMPLE + sy) * bw + x * OVERSAMPLE) as usize;
                sum += px[row..row + OVERSAMPLE as usize].iter().map(|p| (p >> 8) & 0xFF).sum::<u32>();
            }
            let coverage = (sum / (OVERSAMPLE * OVERSAMPLE) as u32) as f32;
            // Steeper around half coverage: narrower soft edges, same stroke weight.
            mask[(y * w + x) as usize] = ((coverage - 127.5) * SHARPEN + 127.5).clamp(0.0, 255.0) as u8;
        }
    }
    SelectObject(dc, old_font);
    DeleteObject(font);
    SelectObject(dc, old_bitmap);
    DeleteObject(dib);
    DeleteDC(dc);
    mask
}

/// Blend glyph `ch` in `color` (COLORREF) centred into `r`.
unsafe fn draw_glyph(hdc: HDC, ch: char, r: &RECT, color: u32, dpi: u32, icon: i32) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let mask = MASKS.with(|m| {
        let mut m = m.borrow_mut();
        if m.0 != dpi {
            *m = (dpi, Vec::new());
        }
        if let Some((_, _, _, mask)) = m.1.iter().find(|(c, mw, mh, _)| *c == ch && *mw == w && *mh == h) {
            return mask.clone();
        }
        let mask = render_mask(ch, w, h, dpi, icon);
        m.1.push((ch, w, h, mask.clone()));
        mask
    });
    let dc = CreateCompatibleDC(hdc);
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits: *mut core::ffi::c_void = null_mut();
    let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if !dib.is_null() && !bits.is_null() {
        let (red, green, blue) = (color & 0xFF, (color >> 8) & 0xFF, (color >> 16) & 0xFF);
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        for (p, &a) in px.iter_mut().zip(&mask) {
            let a = u32::from(a);
            // Premultiplied BGRA, as AlphaBlend with AC_SRC_ALPHA expects.
            *p = (a << 24) | ((red * a / 255) << 16) | ((green * a / 255) << 8) | (blue * a / 255);
        }
        let old = SelectObject(dc, dib);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        AlphaBlend(hdc, r.left, r.top, w, h, dc, 0, 0, w, h, blend);
        SelectObject(dc, old);
        DeleteObject(dib);
    }
    DeleteDC(dc);
}

unsafe fn fill(hdc: HDC, rc: &RECT, color: u32) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, rc, brush);
    DeleteObject(brush);
}

unsafe fn paint(hwnd: HWND, pane: usize) {
    let Some(app) = app_ref(GetParent(hwnd)) else { return };
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let screen = BeginPaint(hwnd, &mut ps);
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    let hdc = CreateCompatibleDC(screen);
    let bitmap = CreateCompatibleBitmap(screen, rc.right.max(1), rc.bottom.max(1));
    let old_bitmap = SelectObject(hdc, bitmap);
    let dpi = app.ctx.dpi;
    let dark = app.ctx.dark;
    let palette = if dark { theme::DARK } else { theme::LIGHT };
    fill(hdc, &rc, palette.window);
    let p = &app.panes[pane];
    let state = p.tool_state;
    let (hover_bg, down_bg, disabled, gray, line) = if dark {
        (theme::rgb(55, 55, 55), theme::rgb(72, 72, 72), theme::rgb(80, 80, 80), theme::rgb(185, 185, 185), theme::rgb(60, 60, 60))
    } else {
        (theme::rgb(229, 229, 229), theme::rgb(204, 204, 204), theme::rgb(200, 200, 200), theme::rgb(100, 100, 100), theme::rgb(215, 215, 215))
    };
    let icon = app.ctx.settings.toolbar_icons.px();
    let rects = rects(dpi, icon, rc.right, rc.bottom);
    for (i, (b, r)) in BUTTONS.iter().zip(rects.iter()).enumerate() {
        if r.right == r.left {
            continue; // no room in this pane
        }
        let enabled = state & (1 << i) != 0;
        if enabled && (p.tool_hover == Some(i) || p.tool_down == Some(i)) {
            let bg = if p.tool_down == Some(i) && p.tool_hover == Some(i) { down_bg } else { hover_bg };
            let brush = CreateSolidBrush(bg);
            let pen = SelectObject(hdc, GetStockObject(NULL_PEN));
            let old = SelectObject(hdc, brush);
            let round = scale(6, dpi);
            RoundRect(hdc, r.left, r.top, r.right + 1, r.bottom + 1, round, round);
            SelectObject(hdc, old);
            SelectObject(hdc, pen);
            DeleteObject(brush);
        }
        let color = match (enabled, b.3) {
            (false, _) => disabled,
            (true, None) => gray,
            // Lift the colours a little on the dark background.
            (true, Some((r, g, bl))) if dark => theme::rgb(r.saturating_add(40), g.saturating_add(40), bl.saturating_add(40)),
            (true, Some((r, g, bl))) => theme::rgb(r, g, bl),
        };
        draw_glyph(hdc, b.1, r, color, dpi, icon);
        // Separators only between shown groups; Split at the far end has none.
        if i + 2 < BUTTONS.len() && BUTTONS[i + 1].4 != b.4 && rects[i + 1].right > rects[i + 1].left {
            let x = (r.right + rects[i + 1].left) / 2;
            fill(hdc, &RECT { left: x, top: r.top + scale(4, dpi), right: x + 1, bottom: r.bottom - scale(4, dpi) }, line);
        }
    }
    BitBlt(screen, 0, 0, rc.right, rc.bottom, hdc, 0, 0, SRCCOPY);
    SelectObject(hdc, old_bitmap);
    DeleteObject(bitmap);
    DeleteDC(hdc);
    EndPaint(hwnd, &ps);
}

unsafe fn button_at(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    let app = app_ref(GetParent(hwnd))?;
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    rects(app.ctx.dpi, app.ctx.settings.toolbar_icons.px(), rc.right, rc.bottom).iter().position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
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
            let hover = button_at(hwnd, pt.x, pt.y);
            // Hover and press are input: act now or not at all.
            let _ = app_now(GetParent(hwnd), |app| {
                if app.panes[pane].tool_hover != hover {
                    app.panes[pane].tool_hover = hover;
                    unsafe { InvalidateRect(hwnd, null(), 0) };
                }
            });
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            return 0;
        }
        WM_MOUSELEAVE => {
            let _ = app_now(GetParent(hwnd), |app| app.panes[pane].tool_hover = None);
            InvalidateRect(hwnd, null(), 0);
            return 0;
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let down = button_at(hwnd, pt.x, pt.y);
            if app_now(GetParent(hwnd), |app| app.panes[pane].tool_down = down).is_some() {
                SetCapture(hwnd);
            }
            InvalidateRect(hwnd, null(), 0);
            return 0;
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            let at = button_at(hwnd, pt.x, pt.y);
            InvalidateRect(hwnd, null(), 0);
            with_app(GetParent(hwnd), move |app| {
                let down = app.panes[pane].tool_down.take();
                if let Some(i) = down.filter(|&i| Some(i) == at && app.panes[pane].tool_state & (1 << i) != 0) {
                    app.tool_click(pane, BUTTONS[i].0);
                }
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
    fn groups_are_separated_and_buttons_do_not_overlap() {
        let r = rects(96, 16, 1000, 32);
        for i in 1..r.len() - 1 {
            let gap = r[i].left - r[i - 1].right;
            let expected = if BUTTONS[i].4 != BUTTONS[i - 1].4 { 2 + 17 } else { 2 };
            assert_eq!(gap, expected, "between button {} and {}", i - 1, i);
        }
        let last = BUTTONS.len() - 1;
        assert_eq!(r[last].right, 1000 - 2, "Split sits at the right end");
        // Narrow pane: Split stays, buttons that would reach it are dropped.
        let n = rects(96, 16, 200, 32);
        assert_eq!(n[last].right, 198);
        let shown: Vec<_> = n[..last].iter().filter(|r| r.right > r.left).collect();
        assert!(!shown.is_empty() && shown.len() < last);
        assert!(shown.iter().all(|r| r.right + 17 <= n[last].left));
        assert_eq!(BUTTONS.iter().map(|b| b.4).collect::<Vec<_>>(), [0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 3, 3, 3, 4]);
        assert_eq!(BUTTONS[Tool::Split as usize].0, Tool::Split); // after_change sets its bit by discriminant
    }
}
