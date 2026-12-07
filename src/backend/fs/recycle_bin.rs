use crate::model::file_entry::{FileEntry, FileKind, RecycleBinInfo, SortColumn, SortDir};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub fn read_recycle_bin(sort_col: &SortColumn, sort_dir: &SortDir) -> Vec<FileEntry> {
    list_sync(sort_col, sort_dir)
}

fn list_sync(sort_col: &SortColumn, sort_dir: &SortDir) -> Vec<FileEntry> {
    let shell_metadata = crate::winspace::recycle::metadata().unwrap_or_default();
    let mut entries = Vec::new();
    for rb_dir in accessible_bin_dirs() {
        {
            let Ok(rd) = std::fs::read_dir(&rb_dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let i_path = entry.path();
                let fname = i_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if !fname.starts_with("$I") {
                    continue;
                }
                let r_path = rb_dir.join(format!("$R{}", &fname[2..]));
                if !r_path.exists() {
                    continue;
                }
                let Ok(bytes) = std::fs::read(&i_path) else {
                    continue;
                };
                let Some(mut meta) = parse_i_file(&bytes) else {
                    continue;
                };
                if let Some(native) = shell_metadata.get(&r_path) {
                    if let Some(name) = meta.original_path.file_name() {
                        meta.original_path = native.deleted_from.join(name);
                    }
                    meta.deleted_at = native.deleted_at;
                }
                let original_name = meta
                    .original_path
                    .file_name()
                    .map_or_else(|| fname.clone(), |n| n.to_string_lossy().to_string());
                let kind = if r_path.is_dir() {
                    FileKind::Dir
                } else {
                    FileKind::File
                };
                entries.push(FileEntry::from(crate::model::file_entry::FileEntryData {
                    name: original_name.into(),
                    path: r_path,
                    kind,
                    size: Some(meta.original_size),
                    modified: Some(meta.deleted_at),
                    is_hidden: false,
                    is_symlink: false,
                    recycle_info: Some(RecycleBinInfo {
                        original_path: meta.original_path,
                        deleted_at: meta.deleted_at,
                        i_file: i_path,
                    }),
                }));
            }
        }
    }
    crate::backend::fs::list::sort_entries(&mut entries, sort_col, sort_dir, true);
    entries
}

struct Meta {
    original_path: PathBuf,
    original_size: u64,
    deleted_at: SystemTime,
}

/// Parse a Windows `$I` recycle bin metadata file.
/// Layout (Vista+, version 1): [8B version][8B original size][8B FILETIME][UTF-16LE path, NUL-term]
/// Version 2 adds a 4-byte path-length prefix before the path (path starts at offset 28).
fn parse_i_file(data: &[u8]) -> Option<Meta> {
    if data.len() < 24 {
        return None;
    }
    let version = u64::from_le_bytes(data[0..8].try_into().ok()?);
    if version != 1 && version != 2 {
        return None;
    }
    let original_size = u64::from_le_bytes(data[8..16].try_into().ok()?);
    let filetime = u64::from_le_bytes(data[16..24].try_into().ok()?);
    let deleted_at = filetime_to_system_time(filetime);

    let path_start: usize = if version == 2 { 28 } else { 24 };
    if data.len() <= path_start {
        return None;
    }
    let utf16: Vec<u16> = data[path_start..]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&c| c != 0)
        .collect();
    let original_path = PathBuf::from(String::from_utf16_lossy(&utf16));

    Some(Meta {
        original_path,
        original_size,
        deleted_at,
    })
}

fn filetime_to_system_time(ft: u64) -> SystemTime {
    if ft == 0 {
        return SystemTime::now();
    }
    // FILETIME: 100-ns ticks since 1601-01-01; UNIX_EPOCH: 1970-01-01
    let unix_secs = (ft / 10_000_000).saturating_sub(11_644_473_600);
    UNIX_EPOCH + Duration::from_secs(unix_secs)
}

/// The `$Recycle.Bin\<SID>` folders of every drive this user can read.
fn accessible_bin_dirs() -> Vec<PathBuf> {
    let mut result = Vec::new();
    for letter in b'A'..=b'Z' {
        let rb = PathBuf::from(format!("{}:\\$Recycle.Bin", letter as char));
        let Ok(rd) = std::fs::read_dir(&rb) else {
            continue;
        };
        for entry in rd.flatten() {
            let dir = entry.path();
            if dir.is_dir() && std::fs::read_dir(&dir).is_ok() {
                result.push(dir);
            }
        }
    }
    result
}
