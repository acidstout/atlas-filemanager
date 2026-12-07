pub mod list;
pub mod mounts;
pub mod paths;
pub mod scan_policy;
pub mod recycle_bin;
pub mod watcher;

/// Cloud-only placeholder (`OneDrive` etc.): never read or walk it implicitly.
pub fn is_cloud_placeholder(path: &std::path::Path) -> bool {
    crate::winspace::directory::is_cloud_placeholder(path)
}
