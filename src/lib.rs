//! Nexus - Next-Generation Distributed Version Control System
//!
//! A modern DVCS designed for monorepos, massive binaries, and AI model versioning.
//!
//! # Features
//!
//! - Content-addressable storage with chunk-level deduplication
//! - CRDT-based conflict-free merging
//! - Partial clones with semantic filtering
//! - Native support for large binaries and AI models
//! - Real-time collaboration (optional feature)

pub mod core;
pub mod merge;
pub mod partial;
pub mod storage;

#[cfg(feature = "collab")]
pub mod collab;

pub use core::{Commit, Repository, Tree};
pub use storage::{ContentAddressableStorage, ObjectId};

/// Result type alias using anyhow::Error
pub type Result<T> = anyhow::Result<T>;

/// Version information
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
