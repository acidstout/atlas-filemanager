//! Views (Explorer's eight) and the icon views' per-pane image list of square tiles.
//! Each file starts with its large system icon; shell thumbnails (photos,
//! videos, PDFs, ...) are requested only for visible items and swapped in as
//! they arrive. The cache is capped so huge folders cannot grow it unbounded.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use crate::model::file_entry::{FileEntry, FileKind};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Shell::SHGetImageList;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, DrawIconEx, DI_NORMAL};

use crate::thumbs;

/// Thumbnails kept per pane before the image list is rebuilt.
const MAX_THUMBS: usize = 1500;
const IID_IIMAGELIST: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x46eb5926_582e_4017_9fdf_e8998daa0950);

/// Explorer's eight views, in its menu order (also Ctrl+Shift+1..8).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    ExtraLarge,
    Large,
    Medium,
    Small,
    List,
    Details,
    Tiles,
    Content,
}

impl View {
    pub const ALL: [Self; 8] = [Self::ExtraLarge, Self::Large, Self::Medium, Self::Small, Self::List, Self::Details, Self::Tiles, Self::Content];

    /// Tile size (96 dpi) when the view draws from the grid's image list; None
    /// for the views that use the system's small icons.
    pub const fn tile(self) -> Option<i32> {
        match self {
            Self::ExtraLarge => Some(256),
            Self::Large => Some(96),
            Self::Medium | Self::Tiles | Self::Content => Some(48),
            Self::Small | Self::List | Self::Details => None,
        }
    }

    /// shell32 folder-menu command with Explorer's (localised) name, and an English fallback.
    pub const fn menu_text(self) -> (u32, &'static str) {
        match self {
            Self::ExtraLarge => (28749, "E&xtra large icons"),
            Self::Large => (28751, "&Large icons"),
            Self::Medium => (28750, "&Medium icons"),
            Self::Small => (28752, "&Small icons"),
            Self::List => (28753, "L&ist"),
            Self::Details => (28747, "&Details"),
            Self::Tiles => (28748, "&Tiles"),
            Self::Content => (28754, "Co&ntent"),
        }
    }

    pub fn code(self) -> u8 {
        Self::ALL.iter().position(|v| *v == self).unwrap_or(5) as u8
    }

    pub fn from_code(code: u8) -> Self {
        Self::ALL.get(usize::from(code)).copied().unwrap_or(Self::Details)
    }
}

pub struct Grid {
    pub view: View,
    pub list: HIMAGELIST,
    pub size: i32,
    /// System icon index -> tile index.
    icons: HashMap<i32, i32>,
    thumbs: HashMap<PathBuf, i32>,
    requested: HashSet<PathBuf>,
}

/// A size x size 32-bpp top-down DIB with transparent pixels, and its bits.
unsafe fn blank(size: i32) -> (HBITMAP, *mut u32) {
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = size;
    info.bmiHeader.biHeight = -size;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    (bitmap, bits.cast())
}

/// Centre `src` (any 32-bpp bitmap up to size x size) on a transparent tile.
unsafe fn compose(size: i32, src: HBITMAP) -> Option<HBITMAP> {
    let mut bm: BITMAP = std::mem::zeroed();
    GetObjectW(src, size_of::<BITMAP>() as i32, (&raw mut bm).cast());
    let (w, h) = (bm.bmWidth.min(size), bm.bmHeight.min(size));
    if w <= 0 || h <= 0 {
        return None;
    }
    // Read the source pixels top-down.
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = bm.bmWidth;
    info.bmiHeader.biHeight = -bm.bmHeight;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut pixels = vec![0u32; (bm.bmWidth * bm.bmHeight) as usize];
    let dc = GetDC(null_mut());
    let lines = GetDIBits(dc, src, 0, bm.bmHeight as u32, pixels.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
    ReleaseDC(null_mut(), dc);
    if lines == 0 {
        return None;
    }
    // Photos often come back with an all-zero alpha channel: treat as opaque.
    if pixels.iter().all(|p| p >> 24 == 0) {
        pixels.iter_mut().for_each(|p| *p |= 0xFF00_0000);
    }
    let (tile, bits) = blank(size);
    if tile.is_null() {
        return None;
    }
    let (x0, y0) = ((size - w) / 2, (size - h) / 2);
    for y in 0..h {
        let src_row = &pixels[(y * bm.bmWidth) as usize..][..w as usize];
        let dst = bits.add(((y0 + y) * size + x0) as usize);
        std::ptr::copy_nonoverlapping(src_row.as_ptr(), dst, w as usize);
    }
    Some(tile)
}

impl Grid {
    pub fn new(size: i32) -> Self {
        // SAFETY: plain image list creation; destroyed in Drop.
        let list = unsafe { ImageList_Create(size, size, ILC_COLOR32, 64, 64) };
        Grid { view: View::Details, list, size, icons: HashMap::new(), thumbs: HashMap::new(), requested: HashSet::new() }
    }

    /// The view draws items from this image list (icon, tile and content views).
    pub const fn on(&self) -> bool {
        self.view.tile().is_some()
    }

    fn reset(&mut self) {
        unsafe { ImageList_Remove(self.list, -1) };
        self.icons.clear();
        self.thumbs.clear();
        self.requested.clear();
    }

    /// The large system icon for `system_index`, drawn onto a tile.
    pub fn icon_tile(&mut self, system_index: i32) -> i32 {
        if let Some(&i) = self.icons.get(&system_index) {
            return i;
        }
        // SAFETY: shell-owned image list; icon and bitmap freed below.
        let index = unsafe {
            let which = if self.size > 96 { 4 } else { 2 }; // SHIL_JUMBO / SHIL_EXTRALARGE
            let mut large: HIMAGELIST = 0;
            SHGetImageList(which, &IID_IIMAGELIST, (&raw mut large).cast());
            let icon_size = if which == 4 { 256.min(self.size) } else { 48 };
            let (tile, _) = blank(self.size);
            let dc = CreateCompatibleDC(null_mut());
            let old = SelectObject(dc, tile);
            let icon = ImageList_GetIcon(large, system_index, ILD_TRANSPARENT);
            let offset = (self.size - icon_size) / 2;
            DrawIconEx(dc, offset, offset, icon, icon_size, icon_size, 0, null_mut(), DI_NORMAL);
            DestroyIcon(icon);
            SelectObject(dc, old);
            DeleteDC(dc);
            let index = ImageList_Add(self.list, tile, null_mut());
            DeleteObject(tile);
            index
        };
        self.icons.insert(system_index, index);
        index
    }

    /// Tile for a visible entry; asks the worker for a thumbnail the first time.
    pub fn image_for(&mut self, entry: &FileEntry, dir: &Path, system_index: i32, pane: usize, worker: &std::sync::mpsc::Sender<thumbs::Request>) -> i32 {
        if entry.kind() != FileKind::Dir {
            let path = dir.join(entry.name.as_str());
            if let Some(&i) = self.thumbs.get(&path) {
                return i;
            }
            if self.requested.insert(path.clone()) {
                let _ = worker.send(thumbs::Request { tag: pane as u64, kind: 1, path, size: self.size, thumb_only: true });
            }
        }
        self.icon_tile(system_index)
    }

    /// A thumbnail arrived. Takes ownership of `bitmap`. True if the view should repaint.
    pub fn add_thumb(&mut self, path: PathBuf, bitmap: HBITMAP) -> bool {
        // SAFETY: bitmaps are freed after being copied into the image list.
        unsafe {
            let tile = compose(self.size, bitmap);
            DeleteObject(bitmap);
            let Some(tile) = tile else { return false };
            if self.thumbs.len() >= MAX_THUMBS {
                self.reset();
            }
            let index = ImageList_Add(self.list, tile, null_mut());
            DeleteObject(tile);
            if index < 0 {
                return false;
            }
            self.thumbs.insert(path, index);
            true
        }
    }

    /// New folder: forget which thumbnails were asked for (the cache stays).
    pub fn forget_requests(&mut self) {
        self.requested.retain(|p| self.thumbs.contains_key(p));
    }
}

impl Drop for Grid {
    fn drop(&mut self) {
        unsafe { ImageList_Destroy(self.list) };
    }
}
