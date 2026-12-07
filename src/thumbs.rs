//! Shell thumbnails on a worker thread (`IShellItemImageFactory`: the same
//! images and providers Explorer uses, including video and PDF frames).
//! Results are posted back as `WM_THUMB` with a boxed `Thumb` in LPARAM.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};

use windows::core::HSTRING;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

/// A finished thumbnail. The receiver owns `bitmap` and must DeleteObject it.
pub struct Thumb {
    /// Caller-chosen routing value (preview generation, grid slot, ...).
    pub tag: u64,
    pub kind: u8,
    pub path: PathBuf,
    pub bitmap: windows_sys::Win32::Graphics::Gdi::HBITMAP,
}

pub struct Request {
    pub tag: u64,
    pub kind: u8,
    pub path: PathBuf,
    pub size: i32,
    /// Only real thumbnails (grid); otherwise an icon is acceptable (preview).
    pub thumb_only: bool,
}

/// Start the worker; returns the request sender. Requests are served newest
/// first so a fast scroll does not queue thumbnails nobody looks at anymore.
pub fn spawn(hwnd: HWND, msg: u32) -> Sender<Request> {
    let (tx, rx) = channel::<Request>();
    let hwnd = hwnd as isize;
    std::thread::Builder::new()
        .name("lite-thumbs".into())
        .spawn(move || {
            // SAFETY: STA for shell thumbnail providers on this thread.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let mut queue: Vec<Request> = Vec::new();
            loop {
                if queue.is_empty() {
                    match rx.recv() {
                        Ok(r) => queue.push(r),
                        Err(_) => return,
                    }
                }
                queue.extend(rx.try_iter());
                let Some(request) = queue.pop() else { continue };
                if let Some(bitmap) = render(&request.path, request.size, request.thumb_only) {
                    let thumb = Box::new(Thumb { tag: request.tag, kind: request.kind, path: request.path, bitmap: bitmap.0 });
                    let raw = Box::into_raw(thumb) as isize;
                    // SAFETY: on failure the box (and bitmap) is reclaimed here.
                    unsafe {
                        if PostMessageW(hwnd as HWND, msg, 0, raw) == 0 {
                            let thumb = Box::from_raw(raw as *mut Thumb);
                            windows_sys::Win32::Graphics::Gdi::DeleteObject(thumb.bitmap);
                        }
                    }
                }
            }
        })
        .ok();
    tx
}

fn render(path: &std::path::Path, size: i32, thumb_only: bool) -> Option<HBITMAP> {
    // SAFETY: plain COM calls; the bitmap is handed to the UI thread.
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
        let mut flags = SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK;
        if thumb_only {
            flags |= SIIGBF_THUMBNAILONLY;
        }
        factory.GetImage(SIZE { cx: size, cy: size }, flags).ok()
    }
}
