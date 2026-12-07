//! Sidebar tree: Quick access (configurable), This PC (drives), Network
//! (mapped drives and the computers Explorer discovers), and Linux (WSL). Every folder can be expanded; its subfolders are read on a worker
//! thread the first time. Sections are separated by an empty, unselectable row.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::{send, shell};

#[derive(Clone)]
pub struct Item {
    pub label: String,
    pub icon: i32,
    pub path: PathBuf,
}

/// What a worker found (display names and icons need disk access). Sections
/// arrive separately: quick + drives at once, the slow ones when they answer;
/// `None` leaves a section as it is.
#[derive(Default)]
pub struct Collected {
    pub quick: Option<Vec<Item>>,
    pub drives: Option<Vec<Item>>,
    pub network: Option<Vec<Item>>,
    pub wsl: Option<Vec<Item>>,
}

/// Subfolders of one expanded tree item, read on a worker thread.
pub struct Kids {
    pub generation: u64,
    pub item: HTREEITEM,
    pub path: PathBuf,
    pub names: Vec<String>,
    /// Per name: its own icon (desktop.ini), or -1 for the generic folder.
    pub icons: Vec<i32>,
    /// Re-read of an item that was already loaded (after a change on disk).
    pub refresh: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Section {
    Quick,
    Pc,
    Network,
    Linux,
}

#[derive(Clone, Debug)]
pub enum Node {
    Header(Section),
    Folder { path: PathBuf, section: Section, loaded: bool },
    Spacer,
}

pub struct Sidebar {
    pub tree: HWND,
    nodes: Vec<Node>,
    quick: Vec<Item>,
    drives: Vec<Item>,
    network: Vec<Item>,
    wsl: Vec<Item>,
    /// Bumped on every rebuild; stale subfolder results are ignored.
    generation: u64,
    /// Sections the user collapsed (kept across rebuilds).
    collapsed: HashSet<Section>,
    /// True while rebuild() itself expands headers.
    rebuilding: bool,
    /// Folders to expand again once they (or their parent) are listed.
    reexpand: HashSet<PathBuf>,
    /// Folders whose subfolders were asked for and have not arrived yet.
    waiting: HashSet<HTREEITEM>,
    /// Folder the tree should show selected (the active pane's), and whether
    /// it still has to be reached (subfolders on the way are loading).
    shown: PathBuf,
    revealing: bool,
}

/// Lower-cased for comparing Windows paths.
fn key(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().to_lowercase())
}

/// Collect sections off the UI thread and post them to `hwnd` as `msg`
/// (LPARAM = Box<Collected>, owned by the receiver).
pub fn collect_async(hwnd: HWND, msg: u32, quick: Vec<PathBuf>, with_slow: bool, empty_drives: bool) {
    let hwnd = hwnd as isize;
    worker("hyas-sidebar", move || {
        let quick = quick.into_iter().filter(|p| p.is_dir()).map(item).collect();
        let mut drives: Vec<PathBuf> = crate::backend::fs::mounts::local_drives(true);
        if empty_drives {
            drives.extend(crate::backend::fs::mounts::local_drives(false));
            drives.sort_by_key(|p| p.to_string_lossy().to_uppercase());
        }
        let drives = drives.into_iter().map(item).collect();
        post(hwnd, msg, Collected { quick: Some(quick), drives: Some(drives), ..Default::default() });
    });
    if !with_slow {
        return;
    }
    worker("hyas-sidebar-wsl", move || {
        // No shell lookup: it touches the (possibly stopped) distro. Icon -1 = folder icon.
        let wsl: Vec<Item> = crate::backend::fs::paths::list_wsl_roots()
            .into_iter()
            .map(|path| Item { label: distro_label(&path), icon: -1, path })
            .collect();
        post(hwnd, msg, Collected { wsl: Some(wsl), ..Default::default() });
    });
    worker("hyas-sidebar-net", move || {
        // Mapped drives at once; discovering computers takes Explorer's ~30 s.
        let mut items = mapped_drives();
        post(hwnd, msg, Collected { network: Some(items.clone()), ..Default::default() });
        items.extend(computers());
        post(hwnd, msg, Collected { network: Some(items), ..Default::default() });
    });
}

/// Run `f` on a named thread with COM initialised (the shell calls want it).
fn worker(name: &str, f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            // SAFETY: STA COM for this thread's shell calls.
            unsafe { windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 2) };
            f();
        })
        .ok();
}

/// "Ubuntu-20.04" for `\\wsl.localhost\Ubuntu-20.04` (a share root has no file_name()).
fn distro_label(path: &Path) -> String {
    let s = path.to_string_lossy();
    s.trim_end_matches('\\').rsplit('\\').next().unwrap_or(&s).to_owned()
}

/// Mapped network drives.
fn mapped_drives() -> Vec<Item> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const DRIVE_REMOTE: u32 = 4;
    // SAFETY: plain query.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", char::from(b'A' + i))))
        .filter(|p| unsafe { GetDriveTypeW(shell::wide_path(p).as_ptr()) } == DRIVE_REMOTE)
        .map(item)
        .collect()
}

/// Computers in Explorer's Network folder (network discovery must be on).
fn computers() -> Vec<Item> {
    crate::shellops::network_computers()
        .into_iter()
        .filter(|(parsing, _)| is_server_root(Path::new(parsing)))
        .map(|(parsing, label)| {
            let path = PathBuf::from(parsing);
            Item { icon: shell::display(&path).1, label, path }
        })
        .collect()
}

/// `\\server` alone (no share): its shares are enumerated, it is not a folder.
pub fn is_server_root(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.strip_prefix(r"\\").is_some_and(|rest| !rest.is_empty() && !rest.trim_end_matches('\\').contains('\\'))
}

fn post<T>(hwnd: isize, msg: u32, value: T) {
    let raw = Box::into_raw(Box::new(value)) as isize;
    // SAFETY: on failure the box is reclaimed here instead of leaking.
    unsafe {
        if PostMessageW(hwnd as HWND, msg, 0, raw) == 0 {
            drop(Box::from_raw(raw as *mut T));
        }
    }
}

fn item(path: PathBuf) -> Item {
    let (label, icon) = shell::display(&path);
    Item { label, icon, path }
}

/// Default Quick access: the user's known folders.
pub fn default_quick() -> Vec<PathBuf> {
    [dirs::home_dir(), dirs::desktop_dir(), dirs::document_dir(), dirs::download_dir(), dirs::picture_dir(), dirs::audio_dir(), dirs::video_dir()]
        .into_iter()
        .flatten()
        .collect()
}

/// Read the subfolders of `path` (hidden/system ones skipped, like Explorer).
pub fn load_kids_async(hwnd: HWND, msg: u32, generation: u64, item: HTREEITEM, path: PathBuf, refresh: bool) {
    let hwnd = hwnd as isize;
    std::thread::Builder::new()
        .name("hyas-tree".into())
        .spawn(move || {
            use std::os::windows::fs::MetadataExt;
            // SAFETY: plain STA init for this worker's shell icon lookups.
            unsafe { windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 2) };
            if is_server_root(&path) {
                // A computer's shares (read_dir cannot list `\\server`).
                let mut names = crate::shellops::server_shares(&path);
                names.sort_by(|a, b| crate::backend::fs::list::natural_cmp(a, b));
                let icons = vec![-1; names.len()];
                post(hwnd, msg, Kids { generation, item, path, names, icons, refresh });
                return;
            }
            #[allow(clippy::disallowed_methods)] // reason: runs on the sidebar worker thread
            let mut found: Vec<(String, i32)> = std::fs::read_dir(&path)
                .map(|dir| {
                    dir.flatten()
                        // Folders, plus symlinks and junctions that point at one.
                        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir() || (t.is_symlink() && e.path().is_dir())))
                        .filter_map(|e| {
                            let attributes = e.metadata().ok()?.file_attributes();
                            (attributes & 0x6 == 0).then(|| {
                                // Read-only folders may carry a desktop.ini icon.
                                let icon = if attributes & 1 != 0 { crate::shell::custom_folder_icon(&e.path()) } else { -1 };
                                (e.file_name().to_string_lossy().into_owned(), icon)
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            found.sort_by(|a, b| crate::backend::fs::list::natural_cmp(&a.0, &b.0));
            let (names, icons) = found.into_iter().unzip();
            post(hwnd, msg, Kids { generation, item, path, names, icons, refresh });
        })
        .ok();
}

impl Sidebar {
    pub fn new(tree: HWND) -> Self {
        Sidebar {
            tree,
            nodes: Vec::new(),
            quick: Vec::new(),
            drives: Vec::new(),
            network: Vec::new(),
            wsl: Vec::new(),
            generation: 0,
            collapsed: HashSet::new(),
            rebuilding: false,
            reexpand: HashSet::new(),
            waiting: HashSet::new(),
            shown: PathBuf::new(),
            revealing: false,
        }
    }

    /// Start reading the subfolders of folder `item` (once). Called for the
    /// expand notification and for our own expands, whose notifications the
    /// app skips while it is busy.
    pub fn load(&mut self, item: HTREEITEM) {
        if let Some((generation, item, path)) = self.expanding(item) {
            self.waiting.insert(item);
            // SAFETY: plain window query.
            let owner = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetParent(self.tree) };
            load_kids_async(owner, crate::WM_TREEKIDS, generation, item, path, false);
        }
    }

    /// Expand folder `item`, loading its subfolders first if needed.
    fn open(&mut self, item: HTREEITEM) {
        self.load(item);
        send(self.tree, TVM_EXPAND, TVE_EXPAND as usize, item);
    }

    fn children(&self, item: HTREEITEM) -> Vec<HTREEITEM> {
        let mut out = Vec::new();
        let mut child = send(self.tree, TVM_GETNEXTITEM, TVGN_CHILD as usize, item);
        while child != 0 {
            out.push(child);
            child = send(self.tree, TVM_GETNEXTITEM, TVGN_NEXT as usize, child);
        }
        out
    }

    fn folder_path(&self, item: HTREEITEM) -> Option<PathBuf> {
        match self.node(item) {
            Some(Node::Folder { path, .. }) => Some(key(path)),
            _ => None,
        }
    }

    fn select(&self, item: HTREEITEM) {
        send(self.tree, TVM_SELECTITEM, TVGN_CARET as usize, item);
        if item != 0 {
            send(self.tree, TVM_ENSUREVISIBLE, 0, item);
        }
    }

    /// Show `path` selected in the tree, expanding the drive (or share) down
    /// to it like Explorer. A Quick access entry wins when it is that folder.
    pub fn reveal(&mut self, path: &Path) {
        if self.shown == path && !self.revealing {
            return;
        }
        self.shown = path.to_path_buf();
        self.revealing = true;
        self.continue_reveal();
    }

    /// One step further towards `shown`; add_kids calls it again when the
    /// subfolders it waits for arrive.
    fn continue_reveal(&mut self) {
        if !self.revealing {
            return;
        }
        let target = key(&self.shown);
        // Already selected (e.g. the user clicked it): leave it.
        let selected = send(self.tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
        if selected != 0 && self.folder_path(selected).as_ref() == Some(&target) {
            self.revealing = false;
            return;
        }
        let mut best: Option<(HTREEITEM, usize)> = None;
        for header in self.children(TVI_ROOT) {
            let quick = matches!(self.node(header), Some(Node::Header(Section::Quick)));
            for item in self.children(header) {
                let Some(path) = self.folder_path(item) else { continue };
                if quick && path == target {
                    self.revealing = false;
                    return self.select(item);
                }
                let depth = path.components().count();
                if !quick && target.starts_with(&path) && best.is_none_or(|(_, d)| depth > d) {
                    best = Some((item, depth));
                }
            }
        }
        let Some((mut item, _)) = best else {
            // Not in the tree (Recycle Bin, a search, an unknown root).
            self.revealing = false;
            return self.select(0);
        };
        loop {
            if self.folder_path(item).as_ref() == Some(&target) {
                self.revealing = false;
                return self.select(item);
            }
            if self.waiting.contains(&item) {
                return; // subfolders still loading
            }
            let kids = self.children(item);
            if kids.is_empty() && matches!(self.node(item), Some(Node::Folder { loaded: false, .. })) {
                self.open(item);
                if self.waiting.contains(&item) {
                    return;
                }
                continue;
            }
            match kids.into_iter().find(|&k| self.folder_path(k).is_some_and(|p| target.starts_with(p))) {
                Some(kid) => {
                    send(self.tree, TVM_EXPAND, TVE_EXPAND as usize, item);
                    item = kid;
                }
                None => {
                    // A hidden folder (not listed): the nearest one.
                    self.revealing = false;
                    return self.select(item);
                }
            }
        }
    }

    pub fn node(&self, item: HTREEITEM) -> Option<&Node> {
        let mut tv: TVITEMW = unsafe { std::mem::zeroed() };
        tv.mask = TVIF_PARAM;
        tv.hItem = item;
        send(self.tree, TVM_GETITEMW, 0, (&raw mut tv) as isize);
        usize::try_from(tv.lParam - 1).ok().and_then(|i| self.nodes.get(i))
    }

    fn node_index(&self, item: HTREEITEM) -> Option<usize> {
        let mut tv: TVITEMW = unsafe { std::mem::zeroed() };
        tv.mask = TVIF_PARAM;
        tv.hItem = item;
        send(self.tree, TVM_GETITEMW, 0, (&raw mut tv) as isize);
        usize::try_from(tv.lParam - 1).ok().filter(|&i| i < self.nodes.len())
    }

    pub fn apply(&mut self, collected: Collected, folder_icon: i32) {
        for (from, to) in [(collected.quick, &mut self.quick), (collected.drives, &mut self.drives), (collected.network, &mut self.network), (collected.wsl, &mut self.wsl)] {
            if let Some(items) = from {
                *to = items;
            }
        }
        self.rebuild(folder_icon);
    }

    fn insert(&mut self, parent: HTREEITEM, text: &str, icon: i32, node: Node, children: bool) -> HTREEITEM {
        self.insert_after(parent, TVI_LAST, text, icon, node, children)
    }

    fn insert_after(&mut self, parent: HTREEITEM, after: HTREEITEM, text: &str, icon: i32, node: Node, children: bool) -> HTREEITEM {
        self.nodes.push(node.clone());
        let text: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        // SAFETY: the struct and text live for the duration of the send.
        unsafe {
            let mut ins: TVINSERTSTRUCTW = std::mem::zeroed();
            ins.hParent = parent;
            ins.hInsertAfter = after;
            let item = &mut ins.Anonymous.item;
            item.mask = TVIF_TEXT | TVIF_IMAGE | TVIF_SELECTEDIMAGE | TVIF_PARAM | TVIF_STATE | TVIF_CHILDREN;
            item.pszText = text.as_ptr().cast_mut();
            item.iImage = icon;
            item.iSelectedImage = icon;
            item.lParam = self.nodes.len() as isize;
            item.cChildren = i32::from(children);
            if matches!(node, Node::Header(_)) {
                item.state = TVIS_BOLD;
                item.stateMask = TVIS_BOLD;
            }
            send(self.tree, TVM_INSERTITEMW, 0, (&raw mut ins) as isize)
        }
    }

    /// Remember which folders are open so a rebuild can open them again.
    fn remember_expanded(&mut self, item: HTREEITEM) {
        let mut child = send(self.tree, TVM_GETNEXTITEM, TVGN_CHILD as usize, item);
        while child != 0 {
            let state = send(self.tree, TVM_GETITEMSTATE, child as usize, TVIS_EXPANDED as isize) as u32;
            if state & TVIS_EXPANDED != 0 {
                if let Some(Node::Folder { path, .. }) = self.node(child).cloned() {
                    self.reexpand.insert(path);
                }
                self.remember_expanded(child);
            }
            child = send(self.tree, TVM_GETNEXTITEM, TVGN_NEXT as usize, child);
        }
    }

    pub fn rebuild(&mut self, folder_icon: i32) {
        self.remember_expanded(TVI_ROOT);
        self.generation += 1;
        self.waiting.clear();
        self.rebuilding = true;
        send(self.tree, WM_SETREDRAW_, 0, 0);
        send(self.tree, TVM_DELETEITEM, 0, TVI_ROOT);
        self.nodes.clear();
        let sections: Vec<(Section, &'static str, Vec<Item>)> = [
            (Section::Quick, crate::tr::t("Quick access"), self.quick.clone()),
            (Section::Pc, crate::tr::t("This PC"), self.drives.clone()),
            (Section::Network, crate::tr::t("Network"), self.network.clone()),
            (Section::Linux, crate::tr::t("Linux"), self.wsl.clone()),
        ]
        .into_iter()
        .filter(|(s, _, items)| !items.is_empty() || *s == Section::Quick)
        .collect();
        let mut first = true;
        let mut open: Vec<HTREEITEM> = Vec::new();
        for (section, title, items) in sections {
            if !first {
                self.insert(TVI_ROOT, "", I_IMAGENONE, Node::Spacer, false);
            }
            first = false;
            let header = self.insert(TVI_ROOT, title, I_IMAGENONE, Node::Header(section), !items.is_empty());
            for it in items {
                let icon = if it.icon < 0 { folder_icon } else { it.icon };
                let item = self.insert(header, &it.label, icon, Node::Folder { path: it.path.clone(), section, loaded: false }, true);
                if self.reexpand.contains(&it.path) {
                    open.push(item);
                }
            }
            if !self.collapsed.contains(&section) {
                send(self.tree, TVM_EXPAND, TVE_EXPAND as usize, header);
            }
        }
        self.rebuilding = false;
        send(self.tree, WM_SETREDRAW_, 1, 0);
        // Re-open folders that were open (their subfolders load asynchronously).
        for item in open {
            self.open(item);
        }
        self.revealing = !self.shown.as_os_str().is_empty();
        self.continue_reveal();
    }

    /// A folder's subfolder request to start, once.
    fn expanding(&mut self, item: HTREEITEM) -> Option<(u64, HTREEITEM, PathBuf)> {
        let i = self.node_index(item)?;
        match &mut self.nodes[i] {
            Node::Folder { path, loaded, .. } if !*loaded => {
                *loaded = true;
                Some((self.generation, item, path.clone()))
            }
            _ => None,
        }
    }

    /// Subfolders arrived: insert them and open any that should be open.
    pub fn add_kids(&mut self, kids: Kids, folder_icon: i32) {
        if kids.generation != self.generation {
            return;
        }
        self.waiting.remove(&kids.item);
        self.insert_kids(kids, folder_icon);
        self.continue_reveal();
    }

    /// Insert the subfolders that arrived; on a refresh, also drop the ones
    /// that are gone (open, unchanged folders keep their state).
    fn insert_kids(&mut self, kids: Kids, folder_icon: i32) {
        let Some(Node::Folder { path, section, .. }) = self.node(kids.item).cloned() else { return };
        if path != kids.path {
            return;
        }
        let mut existing: Vec<(String, HTREEITEM)> = Vec::new();
        for child in self.children(kids.item) {
            match self.node(child) {
                Some(Node::Folder { path, .. }) if kids.names.iter().any(|n| path.file_name().is_some_and(|f| f.to_string_lossy() == *n)) => {
                    existing.push((path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(), child));
                }
                _ => {
                    send(self.tree, TVM_DELETEITEM, 0, child);
                }
            }
        }
        let mut tv: TVITEMW = unsafe { std::mem::zeroed() };
        tv.mask = TVIF_CHILDREN;
        tv.hItem = kids.item;
        tv.cChildren = i32::from(!kids.names.is_empty()); // no subfolders: no expand button
        send(self.tree, TVM_SETITEMW, 0, (&raw mut tv) as isize);
        if kids.names.is_empty() {
            return;
        }
        let mut open = Vec::new();
        let mut after = TVI_FIRST;
        for (name, icon) in kids.names.into_iter().zip(kids.icons) {
            let icon = if icon < 0 { folder_icon } else { icon };
            if let Some(&(_, child)) = existing.iter().find(|(n, _)| *n == name) {
                // desktop.ini may have changed since it was inserted.
                let mut tv: TVITEMW = unsafe { std::mem::zeroed() };
                tv.mask = TVIF_IMAGE | TVIF_SELECTEDIMAGE;
                tv.hItem = child;
                (tv.iImage, tv.iSelectedImage) = (icon, icon);
                send(self.tree, TVM_SETITEMW, 0, (&raw mut tv) as isize);
                after = child;
                continue;
            }
            let child_path = kids.path.join(&name);
            let child = self.insert_after(kids.item, after, &name, icon,Node::Folder { path: child_path.clone(), section, loaded: false }, true);
            after = child;
            if !kids.refresh && self.reexpand.contains(&child_path) {
                open.push(child);
            }
        }
        if !kids.refresh {
            send(self.tree, TVM_EXPAND, TVE_EXPAND as usize, kids.item);
        }
        for child in open {
            self.open(child);
        }
    }

    /// Folder `dir` changed on disk: re-read the subfolders of every tree
    /// item showing it whose subfolders were already loaded.
    pub fn refresh(&mut self, dir: &Path) {
        let target = key(dir);
        let mut found = Vec::new();
        self.loaded_items(TVI_ROOT, &target, &mut found);
        // SAFETY: plain window query.
        let owner = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetParent(self.tree) };
        for (item, path) in found {
            if !self.waiting.contains(&item) {
                self.waiting.insert(item);
                load_kids_async(owner, crate::WM_TREEKIDS, self.generation, item, path, true);
            }
        }
    }

    /// Loaded folder items under `parent` whose path key is `target`.
    fn loaded_items(&self, parent: HTREEITEM, target: &Path, out: &mut Vec<(HTREEITEM, PathBuf)>) {
        for child in self.children(parent) {
            match self.node(child) {
                Some(Node::Folder { path, loaded: true, .. }) => {
                    if key(path) == target {
                        out.push((child, path.clone()));
                    }
                    if target.starts_with(key(path)) {
                        self.loaded_items(child, target, out);
                    }
                }
                Some(Node::Header(_)) => self.loaded_items(child, target, out),
                _ => {}
            }
        }
    }

    /// The folder a tree item stands for, if it may be renamed in place:
    /// subfolders only (not drives, shares or Quick access entries).
    pub fn renamable(&self, item: HTREEITEM) -> Option<PathBuf> {
        let parent = send(self.tree, TVM_GETNEXTITEM, TVGN_PARENT as usize, item);
        match (self.node(item), self.node(parent)) {
            (Some(Node::Folder { path, .. }), Some(Node::Folder { .. })) => Some(path.clone()),
            _ => None,
        }
    }

    /// The folder item under screen point `pt` (drops), or 0.
    pub fn folder_at(&self, pt: windows_sys::Win32::Foundation::POINT) -> (HTREEITEM, Option<PathBuf>) {
        let mut hit: TVHITTESTINFO = unsafe { std::mem::zeroed() };
        hit.pt = pt;
        // SAFETY: plain window call with a local point.
        unsafe { windows_sys::Win32::Graphics::Gdi::ScreenToClient(self.tree, &mut hit.pt) };
        let item = send(self.tree, TVM_HITTEST, 0, (&raw mut hit) as isize);
        match self.node(item) {
            Some(Node::Folder { path, .. }) if hit.flags & TVHT_ONITEM != 0 && !is_server_root(path) => (item, Some(path.clone())),
            _ => (0, None),
        }
    }

    /// The user opened or closed a section header.
    pub fn header_toggled(&mut self, item: HTREEITEM, collapse: bool) {
        if self.rebuilding {
            return;
        }
        if let Some(Node::Header(section)) = self.node(item).cloned() {
            if collapse {
                self.collapsed.insert(section);
            } else {
                self.collapsed.remove(&section);
            }
        }
    }

    /// Forget re-expansion wishes once the user collapses a folder.
    pub fn collapsed_folder(&mut self, item: HTREEITEM) {
        if let Some(Node::Folder { path, .. }) = self.node(item).cloned() {
            self.reexpand.retain(|p| !p.starts_with(&path));
        }
    }

    /// Item under the cursor and whether the click was on its expand button.
    pub fn hit_at_cursor(&self) -> (HTREEITEM, bool) {
        let mut hit: TVHITTESTINFO = unsafe { std::mem::zeroed() };
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut hit.pt);
            windows_sys::Win32::Graphics::Gdi::ScreenToClient(self.tree, &mut hit.pt);
        }
        let item = send(self.tree, TVM_HITTEST, 0, (&raw mut hit) as isize);
        (item, hit.flags & TVHT_ONITEMBUTTON != 0)
    }
}

/// `WM_SETREDRAW` (not exported under this name by windows-sys' Controls module).
const WM_SETREDRAW_: u32 = 0x000B;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_roots_are_unc_without_a_share() {
        for yes in [r"\\nas", r"\\nas\"] {
            assert!(is_server_root(Path::new(yes)), "{yes}");
        }
        for no in [r"\\nas\share", r"\\nas\share\dir", r"C:\", r"\\", r"\\wsl.localhost\Ubuntu"] {
            assert!(!is_server_root(Path::new(no)), "{no}");
        }
        assert_eq!(distro_label(Path::new(r"\\wsl.localhost\Ubuntu-20.04")), "Ubuntu-20.04");
        assert_eq!(distro_label(Path::new(r"\\wsl.localhost\Debian\")), "Debian");
    }
}
