//! Core version control objects and repository management

mod objects;
mod refs;
mod repository;

pub use objects::{Blob, Commit, Tag, Tree, TreeEntry};
pub use refs::{RefManager, Reference};
pub use repository::{Repository, RepositoryConfig};
