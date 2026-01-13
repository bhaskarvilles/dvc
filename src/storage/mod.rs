//! Content-addressable storage layer
//!
//! This module provides the foundation for storing and retrieving objects
//! using content-based addressing with BLAKE3 hashing.

mod cas;
mod chunker;
mod dedup;

pub use cas::{ContentAddressableStorage, ObjectId, ObjectType};
pub use chunker::{Chunker, ChunkingStrategy};
pub use dedup::DeduplicationEngine;
