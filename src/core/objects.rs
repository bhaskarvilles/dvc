//! Core version control objects (Blob, Tree, Commit, Tag)

use crate::storage::ObjectId;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// File content blob
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Blob {
    pub content: Vec<u8>,
}

impl Blob {
    pub fn new(content: Vec<u8>) -> Self {
        Self { content }
    }

    pub fn size(&self) -> usize {
        self.content.len()
    }
}

/// Tree entry (file or directory)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeEntry {
    pub name: String,
    pub mode: FileMode,
    pub object_id: ObjectId,
}

/// File mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileMode {
    /// Regular file
    File,
    /// Executable file
    Executable,
    /// Symbolic link
    Symlink,
    /// Directory (tree)
    Tree,
}

impl FileMode {
    pub fn to_octal(&self) -> u32 {
        match self {
            FileMode::File => 0o100644,
            FileMode::Executable => 0o100755,
            FileMode::Symlink => 0o120000,
            FileMode::Tree => 0o040000,
        }
    }
}

/// Directory tree
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tree {
    pub entries: BTreeMap<String, TreeEntry>,
}

impl Tree {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn add_entry(&mut self, entry: TreeEntry) {
        self.entries.insert(entry.name.clone(), entry);
    }

    pub fn get_entry(&self, name: &str) -> Option<&TreeEntry> {
        self.entries.get(name)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Default for Tree {
    fn default() -> Self {
        Self::new()
    }
}

/// Commit author/committer information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Signature {
    pub name: String,
    pub email: String,
    pub timestamp: DateTime<Utc>,
}

impl Signature {
    pub fn new(name: String, email: String) -> Self {
        Self {
            name,
            email,
            timestamp: Utc::now(),
        }
    }
}

/// Commit object
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Commit {
    /// Root tree of this commit
    pub tree: ObjectId,
    
    /// Parent commit(s)
    pub parents: Vec<ObjectId>,
    
    /// Author of the changes
    pub author: Signature,
    
    /// Committer (who created the commit)
    pub committer: Signature,
    
    /// Commit message
    pub message: String,
    
    /// Additional metadata (for AI models, experiments, etc.)
    pub metadata: BTreeMap<String, String>,
}

impl Commit {
    pub fn new(
        tree: ObjectId,
        parents: Vec<ObjectId>,
        author: Signature,
        message: String,
    ) -> Self {
        Self {
            tree,
            parents,
            author: author.clone(),
            committer: author,
            message,
            metadata: BTreeMap::new(),
        }
    }

    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }

    pub fn is_merge(&self) -> bool {
        self.parents.len() > 1
    }

    pub fn is_root(&self) -> bool {
        self.parents.is_empty()
    }
}

/// Tag object (named reference to a commit)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub name: String,
    pub target: ObjectId,
    pub tagger: Signature,
    pub message: String,
}

impl Tag {
    pub fn new(name: String, target: ObjectId, tagger: Signature, message: String) -> Self {
        Self {
            name,
            target,
            tagger,
            message,
        }
    }
}
