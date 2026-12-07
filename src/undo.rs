//! Hyas's own undo history ("Restore" button, Ctrl+Z) for the operations it
//! runs itself: rename, new folder, delete to the Recycle Bin, move, copy,
//! paste, files dropped on a pane, and Delete/Paste/Rename/New from the shell's
//! context menu. Not recorded: other shell-extension commands (they run inside
//! the extension), right-button drops (the shell's own menu) and drags out of
//! Hyas into other programs.

use std::path::{Path, PathBuf};

use crate::shellops::{self, Op};

const LIMIT: usize = 100;

pub enum Undo {
    Renamed { now: PathBuf, old_name: String },
    Created(PathBuf),
    /// Original path and the item's path inside the Recycle Bin (may be empty).
    Recycled(Vec<(PathBuf, PathBuf)>),
    /// Where each item came from and where it is now.
    Moved(Vec<(PathBuf, PathBuf)>),
    Copied(Vec<PathBuf>),
}

#[derive(Default)]
pub struct History(Vec<Undo>);

impl Undo {
    /// What undoing this does to the disk, as a file operation (for refreshing
    /// tree items and folder sizes afterwards).
    pub fn reverse(&self) -> shellops::FileOpDone {
        let (op, done) = match self {
            Undo::Renamed { now, old_name } => (Op::Move, vec![(now.clone(), now.with_file_name(old_name))]),
            Undo::Created(path) => (Op::Recycle, vec![(path.clone(), PathBuf::new())]),
            Undo::Copied(paths) => (Op::Recycle, paths.iter().map(|p| (p.clone(), PathBuf::new())).collect()),
            Undo::Moved(pairs) => (Op::Move, pairs.iter().map(|(from, now)| (now.clone(), from.clone())).collect()),
            // Restored from the bin: only the original folders change.
            Undo::Recycled(items) => (Op::Copy, items.iter().map(|(original, binned)| (binned.clone(), original.clone())).collect()),
        };
        shellops::FileOpDone { op, done, clear_clipboard: false, error: None }
    }
}

impl History {
    pub fn push(&mut self, undo: Undo) {
        let empty = match &undo {
            Undo::Recycled(v) | Undo::Moved(v) => v.is_empty(),
            Undo::Copied(v) => v.is_empty(),
            _ => false,
        };
        if !empty {
            if self.0.len() == LIMIT {
                self.0.remove(0);
            }
            self.0.push(undo);
        }
    }

    pub fn last(&self) -> Option<&Undo> {
        self.0.last()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What Ctrl+Z would undo, for the menu text.
    pub fn last_kind(&self) -> Option<crate::text::UndoKind> {
        use crate::text::UndoKind;
        self.0.last().map(|u| match u {
            Undo::Renamed { .. } => UndoKind::Rename,
            Undo::Created(_) => UndoKind::New,
            Undo::Recycled(_) => UndoKind::Delete,
            Undo::Moved(_) => UndoKind::Move,
            Undo::Copied(_) => UndoKind::Copy,
        })
    }

    /// Undo the most recent operation. Err carries a message for the user.
    pub fn undo(&mut self, hwnd: windows::Win32::Foundation::HWND) -> Result<(), String> {
        let Some(last) = self.0.pop() else { return Ok(()) };
        match last {
            Undo::Renamed { now, old_name } => shellops::rename(hwnd, &now, &old_name).map_err(|e| crate::tr::f("Could not rename {} back.\n\n{}", &[&now.display(), &e])),
            Undo::Created(path) => recycle(hwnd, vec![path]),
            Undo::Copied(paths) => recycle(hwnd, paths),
            Undo::Moved(pairs) => {
                let items: Vec<_> = pairs.into_iter().map(|(from, now)| (now, Some(from))).collect();
                shellops::file_op(hwnd, Op::Move, &items, false).map(drop).map_err(|e| e.to_string())
            }
            Undo::Recycled(items) => {
                let failed: Vec<String> = items.iter().filter_map(|(original, binned)| restore(original, binned).err()).collect();
                if failed.is_empty() { Ok(()) } else { Err(failed.join("\n")) }
            }
        }
    }
}

fn recycle(hwnd: windows::Win32::Foundation::HWND, paths: Vec<PathBuf>) -> Result<(), String> {
    let items: Vec<_> = paths.into_iter().map(|p| (p, None)).collect();
    shellops::file_op(hwnd, Op::Recycle, &items, false).map(drop).map_err(|e| e.to_string())
}

/// Put a recycled item back. `binned` is its `$R…` path when the shell told us;
/// otherwise the newest bin entry deleted from `original` is used.
#[allow(clippy::disallowed_methods)] // reason: a single same-volume rename (+ removing its $I file)
fn restore(original: &Path, binned: &Path) -> Result<(), String> {
    if original.exists() {
        return Err(crate::tr::f("{} already exists again.", &[&original.display()]));
    }
    let r_path = if binned.as_os_str().is_empty() || !binned.exists() {
        use crate::model::file_entry::{SortColumn, SortDir};
        crate::backend::fs::recycle_bin::read_recycle_bin(&SortColumn::Name, &SortDir::Asc)
            .into_iter()
            .filter_map(|e| e.recycle_info().filter(|i| i.original_path == original).map(|i| (i.deleted_at, e.path())))
            .max_by_key(|(at, _)| *at)
            .map(|(_, p)| p)
            .ok_or_else(|| crate::tr::f("{} is no longer in the Recycle Bin.", &[&original.display()]))?
    } else {
        binned.to_path_buf()
    };
    std::fs::rename(&r_path, original).map_err(|e| crate::tr::f("Could not restore {}.\n\n{}", &[&original.display(), &e]))?;
    // The bin's metadata file is the same name with $I instead of $R.
    if let Some(name) = r_path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("$R")) {
        let _ = std::fs::remove_file(r_path.with_file_name(format!("$I{name}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_operations_are_not_recorded_and_history_is_bounded() {
        let mut h = History::default();
        h.push(Undo::Copied(Vec::new()));
        assert!(h.is_empty());
        for i in 0..LIMIT + 5 {
            h.push(Undo::Created(PathBuf::from(format!("x{i}"))));
        }
        assert_eq!(h.0.len(), LIMIT);
        assert!(matches!(h.0.last(), Some(Undo::Created(p)) if p.as_os_str() == format!("x{}", LIMIT + 4).as_str()));
    }
}
