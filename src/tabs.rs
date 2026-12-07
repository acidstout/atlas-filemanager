//! Custom-drawn tab strip, one per pane. (The common tab control has no dark
//! theme.) Click switches; double-click, middle-click or × closes; + (always at
//! the right edge) or a double-click on empty space opens a new tab. Tabs are at
//! least 96 px wide; when they do not fit, ‹ › and the mouse wheel scroll them.

use std::ptr::null_mut;

use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::{app_now, app_ref, scale, theme, with_app, App};

pub const CLASS: windows_sys::core::PCWSTR = w!("HyasTabs");
const WM_MOUSELEAVE: u32 = 0x02A3;

pub fn register(instance: windows_sys::Win32::Foundation::HINSTANCE) {
    // SAFETY: plain class registration.
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW, // layout depends on the width: repaint all on resize
            lpfnWndProc: Some(proc_),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: CLASS,
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
    }
}

struct Layout {
    tabs: Vec<(RECT, RECT)>, // tab, close button (already scrolled)
    plus: RECT,
    /// Tabs are drawn and hit only left of this.
    clip: i32,
    /// ‹ and › when the tabs overflow.
    arrows: Option<(RECT, RECT)>,
    /// How far the strip can scroll, to grey out an arrow at its end.
    scroll: i32,
    max_scroll: i32,
}

fn layout(app: &App, pane: usize, hdc: HDC, width: i32, height: i32) -> Layout {
    let dpi = app.ctx.dpi;
    let p = &app.panes[pane];
    let pad = scale(10, dpi);
    let close = scale(16, dpi);
    let plus_w = scale(28, dpi);
    let gap = scale(2, dpi);
    let (min_w, max_w) = (scale(96, dpi), scale(220, dpi));
    let mut widths: Vec<i32> = p
        .tabs
        .iter()
        .map(|t| {
            let title: Vec<u16> = t.title().encode_utf16().collect();
            let mut size = windows_sys::Win32::Foundation::SIZE { cx: 0, cy: 0 };
            // SAFETY: valid DC and buffer.
            unsafe { GetTextExtentPoint32W(hdc, title.as_ptr(), title.len() as i32, &mut size) };
            (size.cx + 2 * pad + close).clamp(min_w, max_w)
        })
        .collect();
    let top = scale(4, dpi);
    let total = |widths: &[i32]| widths.iter().map(|w| w + gap).sum::<i32>();
    // Room for the tabs with + right after them; shrink long titles first, never below 96 px.
    let mut room = width - gap - plus_w - gap;
    if total(&widths) > room && !widths.is_empty() {
        let each = (room / widths.len() as i32 - gap).max(min_w);
        widths.iter_mut().for_each(|w| *w = (*w).min(each));
    }
    let overflow = total(&widths) > room;
    let arrow_w = scale(22, dpi);
    if overflow {
        room -= 2 * arrow_w; // ‹ › sit between the tabs and +
    }
    // Scroll: keep what the user scrolled to, but bring a newly active tab into view.
    let starts: Vec<i32> = widths.iter().scan(gap, |x, w| { let left = *x; *x += w + gap; Some(left) }).collect();
    let max_scroll = (total(&widths) + gap - room).max(0);
    let (mut scroll, fitted) = p.tab_scroll.get();
    if fitted != p.active {
        if let (Some(&left), Some(&w)) = (starts.get(p.active), widths.get(p.active)) {
            if left - gap < scroll {
                scroll = left - gap;
            } else if left + w + gap > scroll + room {
                scroll = left + w + gap - room;
            }
        }
    }
    let scroll = scroll.clamp(0, max_scroll);
    p.tab_scroll.set((scroll, p.active));
    let tabs = starts
        .iter()
        .zip(&widths)
        .map(|(&left, &w)| {
            let tab = RECT { left: left - scroll, top, right: left - scroll + w, bottom: height };
            let c = RECT { left: tab.right - pad / 2 - close, top: (top + height - close) / 2, right: tab.right - pad / 2, bottom: (top + height + close) / 2 };
            (tab, c)
        })
        .collect();
    // + always at the right edge: repeated clicks open tabs without moving the mouse.
    let plus = RECT { left: width - gap - plus_w, top, right: width - gap, bottom: height };
    let arrows = overflow.then(|| {
        let right = RECT { left: plus.left - arrow_w, top, right: plus.left, bottom: height };
        (RECT { left: right.left - arrow_w, top, right: right.left, bottom: height }, right)
    });
    let clip = room + gap;
    Layout { tabs, plus, clip, arrows, scroll, max_scroll }
}

fn fill(hdc: HDC, rc: &RECT, color: u32) {
    // SAFETY: temporary brush freed right away.
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(hdc, rc, brush);
        DeleteObject(brush);
    }
}

fn text(hdc: HDC, s: &str, rc: &mut RECT, color: u32, flags: u32) {
    let w: Vec<u16> = s.encode_utf16().collect();
    if w.is_empty() {
        return; // observed: DrawTextW with an empty buffer (len 0, dangling ptr) never returned
    }
    // SAFETY: valid DC, text and rect.
    unsafe {
        SetTextColor(hdc, color);
        DrawTextW(hdc, w.as_ptr(), w.len() as i32, rc, flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
    }
}

unsafe fn paint(hwnd: HWND, app: &App, pane: usize) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let screen = BeginPaint(hwnd, &mut ps);
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    // Double-buffered: draw into a memory bitmap, then one blit.
    let hdc = CreateCompatibleDC(screen);
    let bitmap = CreateCompatibleBitmap(screen, rc.right.max(1), rc.bottom.max(1));
    let old_bitmap = SelectObject(hdc, bitmap);
    let old_font = SelectObject(hdc, app.ctx.font);
    SetBkMode(hdc, TRANSPARENT as i32);

    let dark = app.ctx.dark;
    let (strip_bg, tab_bg, active_bg, fg, muted) = if dark {
        (theme::rgb(18, 18, 18), theme::rgb(32, 32, 32), theme::DARK.window, theme::DARK.text, theme::rgb(150, 150, 150))
    } else {
        (theme::rgb(232, 232, 232), theme::rgb(222, 222, 222), theme::LIGHT.window, theme::LIGHT.text, theme::rgb(100, 100, 100))
    };
    fill(hdc, &rc, strip_bg);
    let p = &app.panes[pane];
    let lay = layout(app, pane, hdc, rc.right, rc.bottom);
    let focused_pane = app.active_pane == pane;
    // Scrolled tabs never draw over the arrows and +.
    let saved = SaveDC(hdc);
    IntersectClipRect(hdc, 0, 0, lay.clip, rc.bottom);
    for (i, (tab, close)) in lay.tabs.iter().enumerate() {
        let active = i == p.active;
        fill(hdc, tab, if active { active_bg } else { tab_bg });
        if active && focused_pane {
            let accent = RECT { bottom: tab.top + scale(2, app.ctx.dpi), ..*tab };
            fill(hdc, &accent, theme::rgb(0, 120, 215));
        }
        let mut label = RECT { left: tab.left + scale(10, app.ctx.dpi), right: close.left - scale(4, app.ctx.dpi), ..*tab };
        text(hdc, &p.tabs[i].title(), &mut label, if active { fg } else { muted }, DT_END_ELLIPSIS);
        if p.tabs.len() > 1 || app.shown.len() > 1 {
            let mut c = *close;
            text(hdc, "\u{00D7}", &mut c, muted, DT_CENTER);
        }
    }
    RestoreDC(hdc, saved);
    if let Some((left, right)) = lay.arrows {
        let off = if dark { theme::rgb(80, 80, 80) } else { theme::rgb(170, 170, 170) };
        let (mut l, mut r) = (left, right);
        text(hdc, "\u{2039}", &mut l, if lay.scroll > 0 { fg } else { off }, DT_CENTER);
        text(hdc, "\u{203A}", &mut r, if lay.scroll < lay.max_scroll { fg } else { off }, DT_CENTER);
    }
    let mut plus = lay.plus;
    if p.plus_hover {
        // A gray square shows "+" is a button.
        let side = (plus.right - plus.left).min(plus.bottom - plus.top) - scale(4, app.ctx.dpi);
        let (cx, cy) = ((plus.left + plus.right) / 2, (plus.top + plus.bottom) / 2);
        let square = RECT { left: cx - side / 2, top: cy - side / 2, right: cx - side / 2 + side, bottom: cy - side / 2 + side };
        fill(hdc, &square, if dark { theme::rgb(60, 60, 60) } else { theme::rgb(205, 205, 205) });
    }
    text(hdc, "+", &mut plus, if p.plus_hover { fg } else { muted }, DT_CENTER);

    BitBlt(screen, 0, 0, rc.right, rc.bottom, hdc, 0, 0, SRCCOPY);
    SelectObject(hdc, old_font);
    SelectObject(hdc, old_bitmap);
    DeleteObject(bitmap);
    DeleteDC(hdc);
    EndPaint(hwnd, &ps);
}

enum Hit {
    Tab(usize),
    Close(usize),
    Plus,
    /// ‹ (-1) or › (+1).
    Scroll(i32),
    Empty,
}

unsafe fn hit(hwnd: HWND, app: &App, pane: usize, lp: LPARAM) -> Hit {
    let pt = POINT { x: i32::from(lp as u16 as i16), y: i32::from((lp >> 16) as u16 as i16) };
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    let hdc = GetDC(hwnd);
    let old = SelectObject(hdc, app.ctx.font);
    let lay = layout(app, pane, hdc, rc.right, rc.bottom);
    SelectObject(hdc, old);
    ReleaseDC(hwnd, hdc);
    let inside = |r: &RECT| pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom;
    if let Some((left, right)) = lay.arrows {
        if inside(&left) {
            return Hit::Scroll(-1);
        }
        if inside(&right) {
            return Hit::Scroll(1);
        }
    }
    for (i, (tab, close)) in lay.tabs.iter().enumerate().filter(|_| pt.x < lay.clip) {
        if inside(close) && (app.panes[pane].tabs.len() > 1 || app.shown.len() > 1) {
            return Hit::Close(i);
        }
        if inside(tab) {
            return Hit::Tab(i);
        }
    }
    if inside(&lay.plus) {
        Hit::Plus
    } else {
        Hit::Empty
    }
}

/// Folder of the tab under screen point `screen` (a drop onto a tab lands there).
pub unsafe fn folder_at(hwnd: HWND, app: &App, pane: usize, screen: POINT) -> Option<std::path::PathBuf> {
    let mut pt = screen;
    windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt);
    let lp = ((pt.y as u16 as isize) << 16) | (pt.x as u16 as isize);
    match hit(hwnd, app, pane, lp) {
        Hit::Tab(i) | Hit::Close(i) => app.panes[pane].tabs.get(i).map(|t| t.path.clone()),
        _ => None,
    }
}

/// Scroll the strip by about one tab; layout clamps it.
unsafe fn scroll_by(hwnd: HWND, app: &App, pane: usize, step: i32) {
    let p = &app.panes[pane];
    let (scroll, _) = p.tab_scroll.get();
    p.tab_scroll.set(((scroll + step * scale(120, app.ctx.dpi)).max(0), p.active));
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let pane = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as usize;
    let main = GetParent(hwnd);
    match msg {
        WM_PAINT => {
            if let Some(app) = app_ref(main) {
                paint(hwnd, app, pane);
                return 0;
            }
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let Some(app) = app_ref(main) else { return 0 }; // scroll offset is a Cell
            let delta = i32::from((wp >> 16) as u16 as i16);
            // Wheel up / tilt left scrolls towards the first tab.
            let towards_start = if msg == WM_MOUSEWHEEL { delta > 0 } else { delta < 0 };
            scroll_by(hwnd, app, pane, if towards_start { -1 } else { 1 });
            return 0;
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            // Hover is input: act now or not at all.
            let _ = app_now(main, |app| unsafe {
                let over = msg == WM_MOUSEMOVE && matches!(hit(hwnd, app, pane, lp), Hit::Plus);
                if app.panes[pane].plus_hover != over {
                    app.panes[pane].plus_hover = over;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            });
            if msg == WM_MOUSEMOVE {
                let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut tme);
            }
            return 0;
        }
        WM_LBUTTONDOWN | WM_MBUTTONUP | WM_LBUTTONDBLCLK => {
            with_app(main, move |app| unsafe { click(hwnd, app, pane, msg, lp) });
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe fn click(hwnd: HWND, app: &mut App, pane: usize, msg: u32, lp: LPARAM) {
    {
        {
            let target = hit(hwnd, app, pane, lp);
            app.activate_pane(pane);
            match (msg, target) {
                (WM_LBUTTONDOWN, Hit::Close(i)) | (WM_MBUTTONUP | WM_LBUTTONDBLCLK, Hit::Tab(i) | Hit::Close(i)) => {
                    app.close_tab(pane, i);
                }
                (WM_LBUTTONDOWN, Hit::Tab(i)) => {
                    let (p, ctx) = app.pane_ctx(pane);
                    p.switch_tab(ctx, i);
                }
                (WM_LBUTTONDOWN | WM_LBUTTONDBLCLK, Hit::Scroll(step)) => {
                    scroll_by(hwnd, app, pane, step);
                    return; // keeps focus where it was
                }
                // A quick second click on + arrives as a double-click: one more tab.
                (WM_LBUTTONDOWN | WM_LBUTTONDBLCLK, Hit::Plus) | (WM_LBUTTONDBLCLK, Hit::Empty) => app.new_tab(pane),
                _ => {}
            }
            SetFocus(app.panes[app.active_pane].list);
            app.after_change();
        }
    }
}
