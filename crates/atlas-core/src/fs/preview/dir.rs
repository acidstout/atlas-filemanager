use std::path::Path;

use atlas_model::preview_cache::{DirPreviewEntry, PreviewResult, DIR_PREVIEW_LIMIT};

/// Maximum number of raw directory entries materialized for preview sorting.
/// Beyond this cap we still count `total_count` and sum `total_size` in O(1)
/// memory without spawning per-file metadata syscalls or sorting 100k items.
const PREVIEW_SAMPLE_CAP: usize = DIR_PREVIEW_LIMIT * 4;

pub(super) async fn preview_dir(path: &Path) -> PreviewResult {
    #[cfg(windows)]
    {
        let dir = path.to_path_buf();
        let res = tokio::task::spawn_blocking(move || -> std::io::Result<PreviewResult> {
            let mut dirs: Vec<DirPreviewEntry> = Vec::new();
            let mut files: Vec<DirPreviewEntry> = Vec::new();
            let mut total_size = 0u64;
            let mut total_count = 0usize;

            atlas_win_space::directory::enumerate(&dir, |raw| {
                total_count += 1;
                let is_dir = raw.attributes & 0x10 != 0;
                if !is_dir {
                    total_size = total_size.saturating_add(raw.size);
                }
                let bucket = if is_dir { &mut dirs } else { &mut files };
                if bucket.len() < PREVIEW_SAMPLE_CAP {
                    let name = raw.name.to_string_lossy().into_owned();
                    let entry_path = dir.join(&name);
                    let extension = if is_dir {
                        None
                    } else {
                        Path::new(&name)
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(str::to_lowercase)
                    };
                    bucket.push(DirPreviewEntry {
                        name,
                        path: entry_path,
                        is_dir,
                        size: (!is_dir).then_some(raw.size),
                        extension,
                    });
                }
            })?;

            dirs.sort_by_key(|a| a.name.to_lowercase());
            files.sort_by_key(|a| a.name.to_lowercase());
            let mut entries: Vec<DirPreviewEntry> = dirs;
            entries.extend(files);
            entries.truncate(DIR_PREVIEW_LIMIT);

            Ok(PreviewResult::Dir {
                entries,
                total_count,
                total_size,
            })
        })
        .await;
        if let Ok(Ok(preview)) = res {
            return preview;
        }
    }

    let mut rd = match tokio::fs::read_dir(path).await {
        Ok(r) => r,
        Err(e) => return PreviewResult::Error(e.to_string()),
    };

    let mut dirs: Vec<DirPreviewEntry> = Vec::new();
    let mut files: Vec<DirPreviewEntry> = Vec::new();
    let mut total_size = 0u64;
    let mut total_count = 0usize;

    while let Ok(Some(entry)) = rd.next_entry().await {
        total_count += 1;
        if dirs.len() + files.len() >= PREVIEW_SAMPLE_CAP * 2 {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let Ok(meta) = entry.metadata().await else {
            continue;
        };
        let is_dir = meta.is_dir();
        let size = if is_dir { None } else { Some(meta.len()) };
        if let Some(s) = size {
            total_size += s;
        }
        let extension = if is_dir {
            None
        } else {
            std::path::Path::new(&name)
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_lowercase)
        };
        let e = DirPreviewEntry {
            name,
            path,
            is_dir,
            size,
            extension,
        };
        if is_dir {
            dirs.push(e);
        } else {
            files.push(e);
        }
    }

    dirs.sort_by_key(|a| a.name.to_lowercase());
    files.sort_by_key(|a| a.name.to_lowercase());

    let mut entries: Vec<DirPreviewEntry> = dirs;
    entries.extend(files);
    entries.truncate(DIR_PREVIEW_LIMIT);

    PreviewResult::Dir {
        entries,
        total_count,
        total_size,
    }
}
