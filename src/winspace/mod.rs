#![allow(clippy::disallowed_methods)] // worker-thread code: sync std::fs is fine here

pub mod mft_space;
pub mod directory;
pub mod recycle;
