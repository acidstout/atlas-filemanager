//! Folder sizes for a whole drive (DriveInfo's job, inside the normal view).
//! Elevated on NTFS: the volume's MFT is streamed (sizes included, like
//! DriveInfo's journal scan but without a per-file size lookup). Otherwise a
//! parallel folder walk that reads each folder in 64 KiB batches with sizes
//! (adopted from the foldersize PoC). Junctions and folder symlinks are not
//! followed, so nothing is counted twice or loops; cloud placeholder folders are.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::SystemTime;

const NONE: u32 = u32::MAX;

/// One folder of a scan: its name, its links in the tree and its total bytes.
#[derive(Clone)]
struct Folder {
    name: Box<str>,
    parent: u32,
    first_child: u32,
    next_sibling: u32,
    total: u64,
}

/// Folder totals below `root` as a tree (like the foldersize PoC's): names
/// only, no full paths. Index 0 is `root` itself.
#[derive(Clone)]
pub struct Sizes {
    pub root: PathBuf,
    folders: Vec<Folder>,
    /// Folders no longer reachable from the root (replaced by recounts).
    detached: usize,
    pub files: u64,
    pub when: SystemTime,
    /// The MFT was read (elevated, NTFS) rather than walked.
    pub mft: bool,
}

fn key(path: &Path) -> String {
    path.to_string_lossy().trim_end_matches('\\').to_lowercase()
}

/// Windows names compare without case.
fn same_name(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.eq_ignore_ascii_case(b) || a.chars().flat_map(char::to_lowercase).eq(b.chars().flat_map(char::to_lowercase))
}

impl Sizes {
    /// A tree from folders listed parents first (`parent` < own index, root at 0).
    fn from_list(root: &Path, list: Vec<(Box<str>, u32, u64)>, files: u64, mft: bool) -> Sizes {
        let mut folders: Vec<Folder> = list.into_iter().map(|(name, parent, total)| Folder { name, parent, first_child: NONE, next_sibling: NONE, total }).collect();
        // Linked from the end, so siblings keep their listed order.
        for i in (1..folders.len()).rev() {
            let p = folders[i].parent as usize;
            folders[i].next_sibling = folders[p].first_child;
            folders[p].first_child = i as u32;
        }
        Sizes { root: root.to_path_buf(), folders, detached: 0, files, when: SystemTime::now(), mft }
    }

    fn children(&self, i: u32) -> impl Iterator<Item = u32> + '_ {
        std::iter::successors(Some(self.folders[i as usize].first_child).filter(|&c| c != NONE), move |&c| {
            Some(self.folders[c as usize].next_sibling).filter(|&n| n != NONE)
        })
    }

    /// The tree index of `dir`, if it is `root` or below it.
    fn find(&self, dir: &Path) -> Option<u32> {
        let (root, dir) = (key(&self.root), dir.to_string_lossy());
        let dir = dir.trim_end_matches('\\');
        let rest = match dir.get(..root.len()) {
            Some(head) if same_name(head, &root) => &dir[root.len()..],
            _ => return None,
        };
        if !(rest.is_empty() || rest.starts_with('\\')) {
            return None; // C:\ab is not below C:\a
        }
        let mut at = 0u32;
        for part in rest.split('\\').filter(|p| !p.is_empty()) {
            at = self.children(at).find(|&c| same_name(&self.folders[c as usize].name, part))?;
        }
        Some(at)
    }

    pub fn get(&self, dir: &Path) -> Option<u64> {
        self.find(dir).map(|i| self.folders[i as usize].total)
    }

    /// Totals of the subfolders of `dir`, keyed by lower-case name (one lookup per listing).
    pub fn subfolders(&self, dir: &Path) -> HashMap<String, u64> {
        let Some(at) = self.find(dir) else { return HashMap::new() };
        self.children(at).map(|c| (self.folders[c as usize].name.to_lowercase(), self.folders[c as usize].total)).collect()
    }

    /// Hang the tree `sub` (a walk of one subfolder) below `parent` as `name`.
    fn graft(&mut self, parent: u32, name: &str, sub: Sizes) -> u32 {
        let offset = self.folders.len() as u32;
        let shift = |i: u32| if i == NONE { NONE } else { i + offset };
        for (i, f) in sub.folders.into_iter().enumerate() {
            let parent = if i == 0 { parent } else { shift(f.parent) };
            let name = if i == 0 { name.into() } else { f.name };
            self.folders.push(Folder { name, parent, first_child: shift(f.first_child), next_sibling: shift(f.next_sibling), total: f.total });
        }
        offset
    }

    fn subtree_len(&self, i: u32) -> usize {
        let mut stack = vec![i];
        let mut n = 0;
        while let Some(at) = stack.pop() {
            n += 1;
            stack.extend(self.children(at));
        }
        n
    }

    /// Drop detached folders: copy what the root reaches, parents first.
    fn compact(&mut self) {
        let mut list: Vec<(Box<str>, u32, u64)> = Vec::with_capacity(self.folders.len() - self.detached);
        let mut queue = std::collections::VecDeque::from([(0u32, NONE)]);
        while let Some((at, parent)) = queue.pop_front() {
            let (name, total) = {
                let f = &mut self.folders[at as usize];
                (std::mem::take(&mut f.name), f.total)
            };
            let index = list.len() as u32;
            list.push((name, parent, total));
            queue.extend(self.children(at).map(|c| (c, index)));
        }
        *self = Sizes::from_list(&self.root, list, self.files, self.mft).with_when(self.when);
    }

    fn with_when(mut self, when: SystemTime) -> Self {
        self.when = when;
        self
    }

    /// Put in a folder's new total (from `recount`) and move its ancestors by the difference.
    pub fn apply(&mut self, update: Recount) {
        let Some(at) = self.find(&update.dir) else { return };
        // Re-link the subfolders that are still there; walked ones replace their old subtree.
        let old: Vec<u32> = self.children(at).collect();
        let mut walked = update.walked;
        let mut kids: Vec<u32> = Vec::with_capacity(update.subdirs.len());
        for dir in &update.subdirs {
            let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Some(k) = walked.iter().position(|(d, _)| d == dir) {
                let (_, sub) = walked.swap_remove(k);
                kids.push(self.graft(at, &name, sub));
            } else if let Some(&c) = old.iter().find(|&&c| same_name(&self.folders[c as usize].name, &name)) {
                kids.push(c);
            }
        }
        self.detached += old.iter().filter(|c| !kids.contains(c)).map(|&c| self.subtree_len(c)).sum::<usize>();
        let mut next = NONE;
        for &k in kids.iter().rev() {
            self.folders[k as usize].next_sibling = next;
            self.folders[k as usize].parent = at;
            next = k;
        }
        self.folders[at as usize].first_child = next;
        let new = update.own + kids.iter().map(|&k| self.folders[k as usize].total).sum::<u64>();
        let old_total = std::mem::replace(&mut self.folders[at as usize].total, new);
        let mut up = self.folders[at as usize].parent;
        while up != NONE {
            let f = &mut self.folders[up as usize];
            f.total = (f.total + new).saturating_sub(old_total);
            up = f.parent;
        }
        if self.detached > self.folders.len() / 2 {
            self.compact();
        }
    }

    /// Does this scan cover `path` (same drive)?
    pub fn covers(&self, path: &Path) -> bool {
        drive_root(path).is_some_and(|r| r == self.root)
    }
}

/// `C:\` for any path on drive C (None for UNC and virtual paths).
pub fn drive_root(path: &Path) -> Option<PathBuf> {
    let s = path.to_string_lossy();
    let b = s.as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':').then(|| PathBuf::from(format!("{}:\\", char::from(b[0].to_ascii_uppercase()))))
}

/// A folder's contents after a file operation: its own files' bytes, its
/// subfolders, and the full totals of the ones that had to be walked.
pub struct Recount {
    pub dir: PathBuf,
    own: u64,
    subdirs: Vec<PathBuf>,
    walked: Vec<(PathBuf, Sizes)>,
}

/// Re-add up `dir` (one directory read): known subfolders keep their totals,
/// new ones and the `fresh` results of the operation are walked (`all`: every
/// subfolder, to catch changes made outside Hyas). None if cancelled. Worker thread.
pub fn recount(dir: &Path, fresh: &[PathBuf], sizes: &Sizes, all: bool, cancel: &AtomicBool) -> Option<Recount> {
    let (own, subdirs, _) = read_folder(dir);
    let count = AtomicU64::new(0);
    let walked = subdirs
        .iter()
        .filter(|d| all || sizes.get(d).is_none() || fresh.iter().any(|f| key(f) == key(d)))
        .filter_map(|d| scan_walk(d, cancel, &count).ok().map(|s| (d.clone(), s)))
        .collect();
    (!cancel.load(Ordering::Relaxed)).then(|| Recount { dir: dir.to_path_buf(), own, subdirs, walked })
}

/// A local fixed drive on an SSD or NVMe disk (no seek penalty): cheap enough
/// to scan without being asked. Unknown counts as no.
pub fn is_ssd(root: &Path) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, GetDriveTypeW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::IO::DeviceIoControl;
    const DRIVE_FIXED: u32 = 3;
    const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
    #[repr(C)]
    struct Query {
        property_id: u32, // StorageDeviceSeekPenaltyProperty
        query_type: u32,  // PropertyStandardQuery
        extra: [u8; 4],
    }
    #[repr(C)]
    #[derive(Default)]
    struct SeekPenalty {
        version: u32,
        size: u32,
        incurs_seek_penalty: u8,
    }
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let s = root.to_string_lossy();
    let letter = s.trim_end_matches('\\');
    // SAFETY: NUL-terminated strings and caller-owned buffers that outlive the
    // calls; the handle (opened without data access) is closed.
    unsafe {
        if GetDriveTypeW(wide(&format!("{letter}\\")).as_ptr()) != DRIVE_FIXED {
            return false;
        }
        let h = CreateFileW(wide(&format!("\\\\.\\{letter}")).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
        if h == INVALID_HANDLE_VALUE {
            return false;
        }
        let query = Query { property_id: 7, query_type: 0, extra: [0; 4] };
        let mut out = SeekPenalty::default();
        let mut got = 0u32;
        let ok = DeviceIoControl(
            h,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&raw const query).cast(),
            size_of::<Query>() as u32,
            (&raw mut out).cast(),
            size_of::<SeekPenalty>() as u32,
            &mut got,
            std::ptr::null_mut(),
        ) != 0;
        CloseHandle(h);
        ok && got as usize >= size_of::<SeekPenalty>() - 3 && out.incurs_seek_penalty == 0
    }
}

/// Scan `root` (a drive root). `count` receives the number of items seen so far.
pub fn scan(root: &Path, cancel: &AtomicBool, count: &AtomicU64) -> std::io::Result<Sizes> {
    if is_elevated() && crate::winspace::mft_space::supported(root) {
        match scan_mft(root, cancel, count) {
            Ok(sizes) => return Ok(sizes),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => return Err(e),
            Err(_) => {} // unsupported layout: walk instead
        }
    }
    scan_walk(root, cancel, count)
}

fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    // SAFETY: token handle closed below; the out-struct is sized.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0;
        let ok = GetTokenInformation(token, TokenElevation, (&raw mut elevation).cast(), size_of::<TOKEN_ELEVATION>() as u32, &mut len) != 0;
        CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

fn scan_mft(root: &Path, cancel: &AtomicBool, count: &AtomicU64) -> std::io::Result<Sizes> {
    const ROOT_REF: u64 = 5; // the MFT's root directory record
    let index = crate::winspace::mft_space::scan(root, || !cancel.load(Ordering::Relaxed), |done, _| count.store(done, Ordering::Relaxed))?;
    let at: HashMap<u64, usize> = index.records.iter().enumerate().map(|(i, r)| (r.reference, i)).collect();
    // Every file's bytes go to each of its folders, up to the root.
    let mut totals: HashMap<u64, u64> = HashMap::new();
    let mut files = 0u64;
    for r in index.records.iter().filter(|r| !r.directory) {
        files += 1;
        let mut parent = r.parent;
        for _ in 0..512 {
            *totals.entry(parent).or_default() += r.bytes;
            if parent == ROOT_REF {
                break;
            }
            match at.get(&parent) {
                Some(&i) if index.records[i].parent != parent => parent = index.records[i].parent,
                _ => break,
            }
        }
    }
    // The folder tree, parents first: breadth-first from the root record.
    let mut kids: HashMap<u64, Vec<usize>> = HashMap::new();
    for (i, r) in index.records.iter().enumerate().filter(|(_, r)| r.directory && r.parent != r.reference) {
        kids.entry(r.parent).or_default().push(i);
    }
    let mut list: Vec<(Box<str>, u32, u64)> = vec![("".into(), NONE, totals.get(&ROOT_REF).copied().unwrap_or(0))];
    let mut queue = std::collections::VecDeque::from([(ROOT_REF, 0u32)]);
    while let Some((reference, at)) = queue.pop_front() {
        for &i in kids.get(&reference).into_iter().flatten() {
            let r = &index.records[i];
            queue.push_back((r.reference, list.len() as u32));
            list.push((r.name.as_str().into(), at, totals.get(&r.reference).copied().unwrap_or(0)));
        }
    }
    Ok(Sizes::from_list(root, list, files, true))
}

/// One folder of the walk: its parent (index), its name and the bytes of its own files.
struct Node {
    parent: usize,
    name: String,
    own: u64,
}

/// Folders still to read (a stack: depth-first keeps it small) and how many
/// workers are reading one right now.
struct Queue {
    jobs: Vec<(usize, Vec<u16>)>,
    active: usize,
}

/// Parallel walk below `root`: each folder is read in 64 KiB batches through
/// one directory handle (sizes included, no file is opened); idle workers
/// sleep on a condvar until there is work or the walk is done.
fn scan_walk(root: &Path, cancel: &AtomicBool, count: &AtomicU64) -> std::io::Result<Sizes> {
    let start = verbatim(root);
    drop(open_dir(&start)?); // the root itself must be readable
    let nodes = Mutex::new(vec![Node { parent: usize::MAX, name: String::new(), own: 0 }]);
    let queue = Mutex::new(Queue { jobs: vec![(0, start)], active: 0 });
    let wake = Condvar::new();
    let files = AtomicU64::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(4, 16);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let mut buf = vec![0u64; DIR_BUF / 8]; // 8-byte aligned, as the call requires
                loop {
                    let (index, path) = {
                        let Ok(mut q) = queue.lock() else { return };
                        loop {
                            if let Some(job) = q.jobs.pop() {
                                q.active += 1;
                                break job;
                            }
                            if q.active == 0 {
                                return; // nothing queued and nobody can add more
                            }
                            let Ok(next) = wake.wait(q) else { return };
                            q = next;
                        }
                    };
                    // Cancelled: finish the queue without reading anything.
                    let listing = if cancel.load(Ordering::Relaxed) { Listing::default() } else { list_dir(&path, &mut buf) };
                    count.fetch_add(listing.seen, Ordering::Relaxed);
                    files.fetch_add(listing.files, Ordering::Relaxed);
                    let names: Vec<String> = listing.subdirs.iter().map(|n| String::from_utf16_lossy(n)).collect();
                    let first = {
                        let Ok(mut n) = nodes.lock() else { return };
                        n[index].own = listing.bytes;
                        let first = n.len();
                        n.extend(names.into_iter().map(|name| Node { parent: index, name, own: 0 }));
                        first
                    };
                    let jobs: Vec<(usize, Vec<u16>)> = listing.subdirs.into_iter().enumerate().map(|(k, name)| (first + k, child_path(&path, &name))).collect();
                    let Ok(mut q) = queue.lock() else { return };
                    let pushed = jobs.len();
                    q.jobs.extend(jobs);
                    q.active -= 1;
                    if q.active == 0 && q.jobs.is_empty() {
                        wake.notify_all(); // done: let everyone exit
                    } else {
                        for _ in 0..pushed {
                            wake.notify_one();
                        }
                    }
                }
            });
        }
    });
    if cancel.load(Ordering::Relaxed) {
        return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "cancelled"));
    }
    let nodes = nodes.into_inner().unwrap_or_default();
    // Children always come after their parent: add totals from the end.
    let mut totals: Vec<u64> = nodes.iter().map(|n| n.own).collect();
    for i in (1..nodes.len()).rev() {
        totals[nodes[i].parent] += totals[i];
    }
    let list = nodes.into_iter().zip(totals).map(|(n, total)| (n.name.into_boxed_str(), n.parent as u32, total)).collect();
    Ok(Sizes::from_list(root, list, files.into_inner(), false))
}

const DIR_BUF: usize = 64 * 1024;

/// One folder's own files and its subfolders (junctions and folder symlinks left out).
#[derive(Default)]
struct Listing {
    bytes: u64,
    files: u64,
    /// Files and folders seen (progress).
    seen: u64,
    subdirs: Vec<Vec<u16>>,
}

/// `\\?\` form of a path (no 260-character limit), UTF-16 without NUL.
fn verbatim(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let s = path.as_os_str();
    let p: Vec<u16> = s.encode_wide().collect();
    let starts = |pre: &str| pre.encode_utf16().enumerate().all(|(i, c)| p.get(i) == Some(&c));
    if starts("\\\\?\\") || starts("\\\\.\\") {
        return p;
    }
    let (prefix, rest) = if starts("\\\\") { ("\\\\?\\UNC\\", &p[2..]) } else { ("\\\\?\\", &p[..]) };
    prefix.encode_utf16().chain(rest.iter().copied()).collect()
}

fn child_path(parent: &[u16], name: &[u16]) -> Vec<u16> {
    let mut p = Vec::with_capacity(parent.len() + 1 + name.len());
    p.extend_from_slice(parent);
    if p.last() != Some(&(b'\\' as u16)) {
        p.push(b'\\' as u16);
    }
    p.extend_from_slice(name);
    p
}

/// A directory handle for listing (closed on drop).
struct Dir(windows_sys::Win32::Foundation::HANDLE);

impl Drop for Dir {
    fn drop(&mut self) {
        // SAFETY: a handle we opened and own.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

fn open_dir(path: &[u16]) -> std::io::Result<Dir> {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    let z: Vec<u16> = path.iter().copied().chain(Some(0)).collect();
    // SAFETY: NUL-terminated path; the handle is owned by the returned Dir.
    let h = unsafe {
        CreateFileW(
            z.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS, // needed to open a folder
            std::ptr::null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(Dir(h))
    }
}

/// Read one folder in FILE_FULL_DIR_INFO batches. Unreadable folders count as empty.
fn list_dir(path: &[u16], buf: &mut [u64]) -> Listing {
    use windows_sys::Win32::Storage::FileSystem::{FileFullDirectoryInfo, GetFileInformationByHandleEx, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT};
    // FILE_FULL_DIR_INFO field offsets.
    const NEXT: usize = 0;
    const END_OF_FILE: usize = 40;
    const ATTRIBUTES: usize = 56;
    const NAME_LEN: usize = 60;
    const EA_SIZE: usize = 64; // the reparse tag, for reparse points
    const NAME: usize = 68;
    const NAME_SURROGATE: u32 = 0x2000_0000; // junctions, symlinks (not cloud placeholders)
    let rd32 = |b: &[u8], o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let mut out = Listing::default();
    let Ok(dir) = open_dir(path) else { return out };
    loop {
        // SAFETY: the buffer is DIR_BUF bytes, 8-byte aligned, and outlives the call.
        let ok = unsafe { GetFileInformationByHandleEx(dir.0, FileFullDirectoryInfo, buf.as_mut_ptr().cast(), DIR_BUF as u32) };
        if ok == 0 {
            return out; // no more entries (or an error: keep what was read)
        }
        // SAFETY: the same buffer, viewed as bytes.
        let b: &[u8] = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast(), DIR_BUF) };
        let mut off = 0usize;
        while off + NAME <= DIR_BUF {
            let next = rd32(b, off + NEXT) as usize;
            let attributes = rd32(b, off + ATTRIBUTES);
            let end = off + NAME + rd32(b, off + NAME_LEN) as usize;
            if end > DIR_BUF {
                break;
            }
            let name = &b[off + NAME..end];
            if name != b".\0" && name != b".\0.\0" {
                out.seen += 1;
                if attributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
                    let link = attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 && rd32(b, off + EA_SIZE) & NAME_SURROGATE != 0;
                    if !link {
                        out.subdirs.push(name.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect());
                    }
                } else {
                    out.bytes += u64::from_le_bytes(b[off + END_OF_FILE..off + END_OF_FILE + 8].try_into().unwrap_or_default());
                    out.files += 1;
                }
            }
            if next == 0 {
                break;
            }
            off += next;
        }
    }
}

/// Bytes of a folder's own files, its subfolders (not junctions or symlinks), and how many items it has.
fn read_folder(dir: &Path) -> (u64, Vec<PathBuf>, u64) {
    let mut buf = vec![0u64; DIR_BUF / 8];
    let listing = list_dir(&verbatim(dir), &mut buf);
    let subdirs = listing.subdirs.iter().map(|n| dir.join(String::from_utf16_lossy(n))).collect();
    (listing.bytes, subdirs, listing.seen)
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // reason: tests set up and remove temp files
mod tests {
    use super::*;

    #[test]
    fn walk_sums_nested_folders_and_skips_nothing() {
        let root = std::env::temp_dir().join(format!("hyas-sizes-{}", std::process::id()));
        let deep = root.join("a").join("b");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(root.join("top.bin"), vec![0u8; 100]).unwrap();
        std::fs::write(root.join("a").join("mid.bin"), vec![0u8; 20]).unwrap();
        std::fs::write(deep.join("low.bin"), vec![0u8; 3]).unwrap();
        let (cancel, count) = (AtomicBool::new(false), AtomicU64::new(0));
        let sizes = scan_walk(&root, &cancel, &count).unwrap();
        assert_eq!(sizes.get(&root), Some(123));
        assert_eq!(sizes.get(&root.join("a")), Some(23));
        assert_eq!(sizes.get(&root.join("A").join("B")), Some(3), "keys ignore case");
        assert_eq!(sizes.files, 3);

        // Move a/b up to the root: a shrinks, the root stays, b is walked anew.
        let mut sizes = sizes;
        std::fs::rename(&deep, root.join("b")).unwrap();
        for dir in [root.clone(), root.join("a")] {
            let update = recount(&dir, &[root.join("b")], &sizes, false, &cancel).unwrap();
            sizes.apply(update);
        }
        assert_eq!(sizes.get(&root.join("a")), Some(20));
        assert_eq!(sizes.get(&root.join("b")), Some(3));
        assert_eq!(sizes.get(&root), Some(123));
        assert_eq!(sizes.get(&root.join("a").join("b")), None, "the old place is forgotten");

        // Changed outside Hyas: only a walk of every subfolder sees it.
        std::fs::write(root.join("b").join("new.bin"), vec![0u8; 7]).unwrap();
        let update = recount(&root, &[], &sizes, false, &cancel).unwrap();
        sizes.apply(update);
        assert_eq!(sizes.get(&root), Some(123), "known subfolders keep their totals");
        let update = recount(&root, &[], &sizes, true, &cancel).unwrap();
        sizes.apply(update);
        assert_eq!(sizes.get(&root.join("b")), Some(10));
        assert_eq!(sizes.get(&root), Some(130));

        // Navigation recounts the same folder again and again: detached
        // subtrees are compacted away and lookups stay right.
        for _ in 0..10 {
            let update = recount(&root, &[], &sizes, true, &cancel).unwrap();
            sizes.apply(update);
        }
        assert!(sizes.folders.len() <= 2 * 3, "compacted: {} folders", sizes.folders.len());
        assert_eq!(sizes.get(&root), Some(130));
        assert_eq!(sizes.get(&root.join("a")), Some(20));
        assert_eq!(sizes.subfolders(&root).get("b"), Some(&10));
        // Lookups: case, a trailing backslash, siblings with a shared prefix, outside the root.
        assert_eq!(sizes.get(Path::new(&format!("{}\\B\\", root.display()).to_uppercase())), Some(10));
        assert_eq!(sizes.get(Path::new(&format!("{}x", root.display()))), None);
        assert_eq!(sizes.get(&root.join("a").join("nope")), None);
        cancel.store(true, Ordering::Relaxed);
        assert!(recount(&root, &[], &sizes, true, &cancel).is_none());
        assert_eq!(count.load(Ordering::Relaxed), 5);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(drive_root(Path::new(r"c:\x\y")), Some(PathBuf::from(r"C:\")));
        assert_eq!(drive_root(Path::new(r"\\server\share")), None);
        // Not a drive: never "SSD". Real drives depend on the machine (printed).
        assert!(!is_ssd(Path::new(r"?:\")));
        for letter in 'A'..='Z' {
            let root = PathBuf::from(format!(r"{letter}:\"));
            if root.exists() {
                eprintln!("{letter}: ssd={}", is_ssd(&root));
            }
        }
    }
}
