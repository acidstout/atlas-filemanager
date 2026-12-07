use crate::model::file_entry::FileEntry;
use std::path::{Path, PathBuf};

const SEARCH_LIMIT: usize = 500;

pub async fn search_names_recursive(
    root: PathBuf,
    query: String,
    show_hidden: bool,
) -> anyhow::Result<Vec<FileEntry>> {
    let needle = query.to_lowercase();
    let needle2 = needle.clone();
    let root_for_walk = root.clone();
    let paths = tokio::task::spawn_blocking(move || {
        collect_matching_paths(&root_for_walk, &needle2, show_hidden)
    })
    .await?;

    let mut entries = Vec::with_capacity(paths.len());
    for path in paths {
        if let Some(mut entry) = crate::backend::fs::list::entry_for_path(&path).await {
            if let Ok(relative) = entry.path().strip_prefix(&root) {
                let label = relative.to_string_lossy().into_owned();
                if !label.is_empty() {
                    entry.set_display_name(label.into());
                }
            }
            entries.push(entry);
        }
    }

    entries.sort_by(|a, b| {
        let a_score = fuzzy_score(&needle, &a.name_lower()).unwrap_or_default();
        let b_score = fuzzy_score(&needle, &b.name_lower()).unwrap_or_default();
        b_score.cmp(&a_score).then_with(|| a.path().cmp(&b.path()))
    });
    Ok(entries)
}

fn collect_matching_paths(root: &Path, needle: &str, show_hidden: bool) -> Vec<PathBuf> {
    if needle.trim().is_empty() {
        return Vec::new();
    }

    // Breadth-first, so shallow matches are found before the limit cuts in.
    // Links are not followed (a link to a folder is a symlink, not a dir, here).
    let mut scored = Vec::<(PathBuf, i64)>::new();
    let mut queue = std::collections::VecDeque::from([root.to_path_buf()]);
    'walk: while let Some(dir) = queue.pop_front() {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        for entry in read.flatten() {
            let path = entry.path();
            if !show_hidden && is_hidden(&entry) {
                continue;
            }
            if entry.file_type().is_ok_and(|t| t.is_dir())
                && !crate::backend::fs::scan_policy::is_scan_excluded(&path)
                && !crate::backend::fs::is_cloud_placeholder(&path)
            {
                queue.push_back(path.clone());
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if let Some(score) = fuzzy_score(needle, &name) {
                scored.push((path, score));
                if scored.len() >= SEARCH_LIMIT * 4 {
                    break 'walk;
                }
            }
        }
    }

    scored.sort_by(|(ap, ascore), (bp, bscore)| {
        bscore
            .cmp(ascore)
            .then_with(|| ap.components().count().cmp(&bp.components().count()))
            .then_with(|| ap.cmp(bp))
    });
    scored.truncate(SEARCH_LIMIT);
    scored.into_iter().map(|(path, _)| path).collect()
}

/// Hidden like Explorer: the hidden attribute, or a dot name.
fn is_hidden(entry: &std::fs::DirEntry) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        if entry.metadata().is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0) {
            return true;
        }
    }
    entry.file_name().to_string_lossy().starts_with('.')
}

fn fuzzy_score(query: &str, candidate: &str) -> Option<i64> {
    if query.is_empty() {
        return Some(0);
    }

    let mut score = 0_i64;
    let mut last_match: Option<usize> = None;
    let mut search_from = 0;

    for q in query.chars().filter(|c| !c.is_whitespace()) {
        let hay = &candidate[search_from..];
        let offset = hay.find(q)?;
        let pos = search_from + offset;
        if pos == 0 {
            score += 24;
        }
        if candidate[..pos].ends_with(['-', '_', '.', ' ', '/', '\\']) {
            score += 12;
        }
        if let Some(prev) = last_match {
            let gap = pos.saturating_sub(prev + 1);
            score += 20_i64.saturating_sub(i64::try_from(gap).unwrap_or(20));
        }
        score += 4;
        last_match = Some(pos);
        search_from = pos + q.len_utf8();
    }

    if candidate.starts_with(query) {
        score += 60;
    } else if candidate.contains(query) {
        score += 30;
    }

    score -= i64::try_from(candidate.len()).unwrap_or(i64::MAX / 2) / 8;
    Some(score)
}

#[cfg(test)]
mod tests {
    #[test]
    fn walks_subfolders_skips_hidden_and_ranks_prefix_first() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("a/b")).unwrap();
        std::fs::create_dir_all(dir.path().join(".hid")).unwrap();
        std::fs::write(dir.path().join("a/b/report.txt"), b"").unwrap();
        std::fs::write(dir.path().join("a/old-report.txt"), b"").unwrap();
        std::fs::write(dir.path().join(".hid/report.txt"), b"").unwrap();
        let found = super::collect_matching_paths(dir.path(), "report", false);
        let names: Vec<_> = found.iter().map(|p| p.strip_prefix(dir.path()).unwrap().to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(names, ["a/b/report.txt", "a/old-report.txt"]);
    }
}
