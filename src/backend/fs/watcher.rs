use std::path::Path;

/// Keeps a folder watched until dropped.
pub struct WatcherHandle {
    _native: crate::winspace::directory::DirectoryWatcher,
}

/// Watch `path` (not its subfolders); every batch of changes sends one `()` to
/// `tx`. The app refreshes the folder on it, so no per-change details are needed.
pub fn watch_path(path: &Path, tx: flume::Sender<()>) -> anyhow::Result<WatcherHandle> {
    anyhow::ensure!(
        !super::scan_policy::is_scan_excluded(path),
        "Background watching is disabled for this system directory"
    );
    anyhow::ensure!(
        !super::is_cloud_placeholder(path),
        "Background watching is disabled for an offline cloud directory"
    );
    let native = crate::winspace::directory::DirectoryWatcher::watch_with_subtree(path, false, move |events| {
        // A disabled watcher (folder gone, handle lost) also asks for a refresh.
        if !events.is_empty() {
            let _ = tx.send(());
        }
    })?;
    Ok(WatcherHandle { _native: native })
}

#[cfg(test)]
mod tests {
    #[test]
    fn create_modify_rename_remove_each_signal() {
        let root = tempfile::tempdir().unwrap();
        let (tx, rx) = flume::unbounded();
        let _watcher = super::watch_path(root.path(), tx).unwrap();
        let (a, b) = (root.path().join("a.txt"), root.path().join("b.txt"));
        let wait = || {
            rx.recv_timeout(std::time::Duration::from_secs(5)).expect("no change signal");
            while rx.recv_timeout(std::time::Duration::from_millis(100)).is_ok() {}
        };
        std::fs::write(&a, b"first").unwrap();
        wait();
        std::fs::write(&a, b"modified data").unwrap();
        wait();
        std::fs::rename(&a, &b).unwrap();
        wait();
        std::fs::remove_file(&b).unwrap();
        wait();
    }
}
