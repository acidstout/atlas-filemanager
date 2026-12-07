use crate::model::file_entry::{FileEntry, FileKind, SortColumn, SortDir};
use crate::model::pane::FolderOrder;
use std::path::Path;
use unicode_casefold::UnicodeCaseFold;

fn cached_attributes(metadata: Option<&std::fs::Metadata>) -> u32 {
    {
        use std::os::windows::fs::MetadataExt;
        metadata.map_or(0, MetadataExt::file_attributes)
    }
}

/// Unicode default case folding with unsigned natural numeric ordering. Runs
/// larger than u64 remain correctly ordered without overflowing or allocating.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    natural_cmp_chars(a.case_fold(), b.case_fold())
}

/// [`natural_cmp`] over characters that are already case-folded.
fn natural_cmp_chars<A, B>(a: A, b: B) -> std::cmp::Ordering
where
    A: Iterator<Item = char> + Clone,
    B: Iterator<Item = char> + Clone,
{
    use std::cmp::Ordering;
    let mut a = a.peekable();
    let mut b = b.peekable();
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut az = 0;
                let mut bz = 0;
                while a.peek() == Some(&'0') {
                    a.next();
                    az += 1;
                }
                while b.peek() == Some(&'0') {
                    b.next();
                    bz += 1;
                }
                // Clones re-read the digit run after it was measured; they only call next().
                #[allow(clippy::unused_peekable)]
                let ac = a.clone();
                #[allow(clippy::unused_peekable)]
                let bc = b.clone();
                let (mut an, mut bn) = (0usize, 0usize);
                let (mut av, mut bv) = (Some(0u64), Some(0u64));
                while let Some(c) = a.peek().copied().filter(char::is_ascii_digit) {
                    an += 1;
                    av = av.and_then(|v| v.checked_mul(10)?.checked_add(u64::from(c as u8 - b'0')));
                    a.next();
                }
                while let Some(c) = b.peek().copied().filter(char::is_ascii_digit) {
                    bn += 1;
                    bv = bv.and_then(|v| v.checked_mul(10)?.checked_add(u64::from(c as u8 - b'0')));
                    b.next();
                }
                let ord = match (av, bv) {
                    (Some(av), Some(bv)) => av.cmp(&bv),
                    _ => an.cmp(&bn).then_with(|| ac.take(an).cmp(bc.take(bn))),
                }
                .then_with(|| az.cmp(&bz));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                let ord = x.cmp(&y);
                if ord != Ordering::Equal {
                    return ord;
                }
                a.next();
                b.next();
            }
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
        }
    }
}

pub async fn list_dir_with_preview(
    path: &Path,
    show_hidden: bool,
    sort_col: SortColumn,
    sort_dir: SortDir,
    folder_order: impl Into<FolderOrder>,
    preview: impl FnOnce(Vec<FileEntry>) + Send + 'static,
) -> anyhow::Result<Vec<FileEntry>> {
    let folder_order = folder_order.into();
    let dir = crate::backend::fs::paths::normalize_wsl_unc_path(path.to_path_buf());
    // Native Windows queries return a 64 KiB page of cached metadata per syscall.
    // Other platforms and unsupported providers retain the portable enumerator.
    let entries = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<FileEntry>> {
        crate::backend::fs::paths::ensure_wsl_ready(&dir)?;
        {
            let directory = crate::model::file_entry::EntryDirectory::new(dir.clone());
            let mut entries = Vec::new();
            let mut preview = Some(preview);
            // Unsupported filesystems/providers transparently retain read_dir.
            let native = crate::winspace::directory::enumerate(&dir, |raw| {
                let hidden = raw.attributes & (0x2 | 0x4) != 0
                    || raw.name.to_string_lossy().starts_with('.');
                if !show_hidden && hidden {
                    return;
                }
                let path = dir.join(&raw.name);
                let name = raw.name.to_string_lossy().into_owned();
                let is_dir = raw.attributes & 0x10 != 0;
                let symlink = matches!(raw.reparse_tag, 0xA000_000C | 0xA000_0003);
                let modified =
                    raw.modified
                        .checked_sub(116_444_736_000_000_000)
                        .and_then(|ticks| {
                            let magnitude = ticks.unsigned_abs();
                            let duration = std::time::Duration::new(
                                magnitude / 10_000_000,
                                ((magnitude % 10_000_000) * 100) as u32,
                            );
                            if ticks >= 0 {
                                std::time::UNIX_EPOCH.checked_add(duration)
                            } else {
                                std::time::UNIX_EPOCH.checked_sub(duration)
                            }
                        });

                entries.push(
                    FileEntry::in_directory(
                        crate::model::file_entry::FileEntryData {
                            name: name.into(),
                            path,
                            // A directory symlink or junction is browsed like a folder.
                            kind: if is_dir {
                                FileKind::Dir
                            } else if symlink {
                                FileKind::Symlink
                            } else {
                                FileKind::File
                            },
                            size: (!is_dir && !symlink).then_some(raw.size),
                            modified,
                            is_hidden: hidden,
                            is_symlink: symlink,
                            recycle_info: None,
                        },
                        directory.clone(),
                    )
                    .with_native_reparse_metadata(
                        raw.attributes,
                        u128::from_le_bytes(raw.file_id),
                        raw.reparse_tag,
                    ),
                );
                if entries.len() == 256 {
                    let mut first = entries.clone();
                    sort_entries(&mut first, &sort_col, &sort_dir, folder_order);
                    if let Some(preview) = preview.take() {
                        preview(first);
                    }
                }
            });
            if native.is_ok() {
                sort_entries(&mut entries, &sort_col, &sort_dir, folder_order);
                return Ok(entries);
            }
            list_dir_portable(
                &dir,
                show_hidden,
                &sort_col,
                &sort_dir,
                folder_order,
                preview,
            )
        }
    })
    .await??;
    Ok(entries)
}

fn list_dir_portable(
    dir: &Path,
    show_hidden: bool,
    sort_col: &SortColumn,
    sort_dir: &SortDir,
    folder_order: FolderOrder,
    mut preview: Option<impl FnOnce(Vec<FileEntry>)>,
) -> anyhow::Result<Vec<FileEntry>> {
    let directory = crate::model::file_entry::EntryDirectory::new(dir.to_path_buf());
    let mut entries = Vec::new();
    for raw in std::fs::read_dir(dir)? {
        let Ok(de) = raw else { continue };
        let path = de.path();
        if !show_hidden && crate::backend::util::display::is_hidden(&path) {
            continue;
        }
        let Ok(ft) = de.file_type() else { continue };
        let is_symlink = ft.is_symlink();
        // A directory symlink or junction is browsed like a folder.
        let kind = if ft.is_dir() || (is_symlink && path.is_dir()) {
            FileKind::Dir
        } else if is_symlink {
            FileKind::Symlink
        } else {
            FileKind::File
        };
        let meta = de.metadata().ok();
        let size = ft
            .is_file()
            .then(|| meta.as_ref().map(std::fs::Metadata::len))
            .flatten();
        let modified = meta.as_ref().and_then(|m| m.modified().ok());
        let name = path.file_name().map_or_else(
            || path.to_string_lossy().to_string(),
            |n| n.to_string_lossy().to_string(),
        );

        let is_hidden = crate::backend::util::display::is_hidden(&path) || {
            {
                use std::os::windows::fs::MetadataExt;
                meta.as_ref()
                    .is_some_and(|meta| meta.file_attributes() & (0x2 | 0x4) != 0)
            }
        };
        if !show_hidden && is_hidden {
            continue;
        }
        entries.push(
            FileEntry::in_directory(
                crate::model::file_entry::FileEntryData {
                    name: name.into(),
                    path,
                    kind,
                    size,
                    modified,
                    is_hidden,
                    is_symlink,
                    recycle_info: None,
                },
                directory.clone(),
            )
            .with_native_metadata(cached_attributes(meta.as_ref()), 0),
        );
        if entries.len() == 256 {
            let mut first = entries.clone();
            sort_entries(&mut first, sort_col, sort_dir, folder_order);
            if let Some(preview) = preview.take() {
                preview(first);
            }
        }
    }
    sort_entries(&mut entries, sort_col, sort_dir, folder_order);
    Ok(entries)
}

/// Stat a single path and build its [`FileEntry`]. Returns `None` if it can't be read.
/// Mirrors the per-entry logic of [`list_dir`]: metadata is read without following
/// symlinks; a symlink to a folder is a `Dir` (flagged `is_symlink`).
pub async fn entry_for_path(path: &Path) -> Option<FileEntry> {
    let meta = tokio::fs::symlink_metadata(path).await.ok()?;
    let is_symlink = meta.file_type().is_symlink();

    let name = path.file_name().map_or_else(
        || path.to_string_lossy().to_string(),
        |n| n.to_string_lossy().to_string(),
    );

    let kind = if meta.is_dir() || (is_symlink && path.is_dir()) {
        FileKind::Dir
    } else if is_symlink {
        FileKind::Symlink
    } else {
        FileKind::File
    };

    let size = meta.is_file().then_some(meta.len());
    let modified = meta.modified().ok();

    // Watcher deltas must never invoke shell extensions or hydrate placeholders.

    Some(
        FileEntry::from(crate::model::file_entry::FileEntryData {
            name: name.into(),
            path: path.to_path_buf(),
            kind,
            size,
            modified,
            is_hidden: {
                {
                    use std::os::windows::fs::MetadataExt;
                    meta.file_attributes() & (0x2 | 0x4) != 0
                        || crate::backend::util::display::is_hidden(path)
                }
            },
            is_symlink,
            recycle_info: None,
        })
        .with_native_metadata(cached_attributes(Some(&meta)), 0),
    )
}

pub fn sort_entries(
    entries: &mut [FileEntry],
    col: &SortColumn,
    dir: &SortDir,
    folder_order: impl Into<FolderOrder>,
) {
    let folder_order = folder_order.into();
    // Case-fold every name once instead of twice per comparison (O(n) vs O(n log n) folds).
    let folded: Vec<String> = entries
        .iter()
        .map(|e| e.name.case_fold().collect())
        .collect();
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|&i, &j| {
        let (a, b) = (&entries[i], &entries[j]);
        let natural = || natural_cmp_chars(folded[i].chars(), folded[j].chars());
        if folder_order != FolderOrder::Mixed {
            let kind_ord = match (&a.kind(), &b.kind()) {
                (FileKind::Dir, FileKind::Dir) => std::cmp::Ordering::Equal,
                (FileKind::Dir, _) => std::cmp::Ordering::Less,
                (_, FileKind::Dir) => std::cmp::Ordering::Greater,
                _ => std::cmp::Ordering::Equal,
            };
            let kind_ord = if folder_order == FolderOrder::FoldersLast {
                kind_ord.reverse()
            } else {
                kind_ord
            };
            if kind_ord != std::cmp::Ordering::Equal {
                return kind_ord;
            }
        }

        let ord = match col {
            SortColumn::Name | SortColumn::Kind => natural(),
            SortColumn::Size => a.size().cmp(&b.size()),
            SortColumn::Modified => a.modified.cmp(&b.modified),
            SortColumn::Extension => a.extension().cmp(&b.extension()),
        }
        .then_with(natural)
        .then_with(|| a.name.cmp(&b.name));

        if *dir == SortDir::Desc {
            ord.reverse()
        } else {
            ord
        }
    });
    // Apply the permutation in place: slot k receives the entry at order[k].
    for start in 0..order.len() {
        let mut cur = start;
        while order[cur] != start {
            let next = order[cur];
            order[cur] = cur;
            entries.swap(cur, next);
            cur = next;
        }
        order[cur] = cur;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn native_listing_applies_folder_order_to_preview_and_final_batches() {
        let fixture = tempfile::tempdir().unwrap();
        std::fs::create_dir(fixture.path().join("z-folder")).unwrap();
        for index in 0..260 {
            std::fs::write(fixture.path().join(format!("file-{index:03}")), []).unwrap();
        }
        for order in FolderOrder::ALL {
            let preview = std::sync::Arc::new(std::sync::Mutex::new(None));
            let output = preview.clone();
            let final_batch = list_dir_with_preview(
                fixture.path(),
                true,
                SortColumn::Name,
                SortDir::Asc,
                order,
                move |batch| *output.lock().unwrap() = Some(batch),
            )
            .await
            .unwrap();
            let first_batch = preview.lock().unwrap().take().unwrap();
            assert_eq!(first_batch.len(), 256);
            assert_eq!(final_batch.len(), 261);
            for batch in [&first_batch, &final_batch] {
                let mut sorted = batch.clone();
                sort_entries(&mut sorted, &SortColumn::Name, &SortDir::Asc, order);
                assert_eq!(
                    batch
                        .iter()
                        .map(crate::model::file_entry::FileEntry::path)
                        .collect::<Vec<_>>(),
                    sorted
                        .iter()
                        .map(crate::model::file_entry::FileEntry::path)
                        .collect::<Vec<_>>()
                );
            }
            assert_eq!(
                final_batch
                    .iter()
                    .position(|entry| entry.kind() == FileKind::Dir),
                Some(if order == FolderOrder::FoldersFirst {
                    0
                } else {
                    260
                })
            );
        }
    }

    #[test]
    fn natural_order_handles_u64_overflow_zeros_and_unicode_casefold() {
        use std::cmp::Ordering::{Equal, Less};
        assert_eq!(natural_cmp("file2.txt", "file10.txt"), Less);
        assert_eq!(natural_cmp("file2", "file02"), Less);
        assert_eq!(
            natural_cmp("x18446744073709551615", "x18446744073709551616"),
            Less
        );
        assert_eq!(
            natural_cmp("x9999999999999999999999", "x10000000000000000000000"),
            Less
        );
        assert_eq!(natural_cmp("Straße2", "STRASSE2"), Equal);
        assert_eq!(natural_cmp("Σ1", "ς1"), Equal);
    }

    #[tokio::test]
    async fn large_directory_emits_preview_before_full_listing() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..300 {
            std::fs::File::create(dir.path().join(format!("{i:03}.txt"))).unwrap();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let entries = list_dir_with_preview(
            dir.path(),
            true,
            SortColumn::Name,
            SortDir::Asc,
            true,
            move |preview| tx.send(preview.len()).unwrap(),
        )
        .await
        .unwrap();

        assert_eq!(rx.recv().unwrap(), 256);
        assert_eq!(entries.len(), 300);
    }

}
