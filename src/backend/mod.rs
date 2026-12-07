#![allow(clippy::disallowed_methods)] // worker-thread code: sync std::fs is fine here
//! Filesystem work done off the UI thread: listing, watching, searching, the
//! Recycle Bin and paths.

pub mod fs;
pub mod search;
pub mod util;
