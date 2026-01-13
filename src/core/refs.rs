//! Reference management (branches, tags, HEAD)

use crate::storage::ObjectId;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Reference type
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Reference {
    /// Direct reference to a commit
    Direct(ObjectId),
    /// Symbolic reference to another ref
    Symbolic(String),
}

/// Reference manager
pub struct RefManager {
    refs_dir: PathBuf,
    cache: HashMap<String, Reference>,
}

impl RefManager {
    /// Create new reference manager
    pub fn new(repo_path: impl AsRef<Path>) -> Self {
        Self {
            refs_dir: repo_path.as_ref().join(".nexus").join("refs"),
            cache: HashMap::new(),
        }
    }

    /// Initialize refs directory
    pub async fn init(&self) -> Result<()> {
        fs::create_dir_all(self.refs_dir.join("heads")).await?;
        fs::create_dir_all(self.refs_dir.join("tags")).await?;
        fs::create_dir_all(self.refs_dir.join("remotes")).await?;
        Ok(())
    }

    /// Get HEAD reference
    pub async fn get_head(&self) -> Result<Reference> {
        self.get_ref("HEAD").await
    }

    /// Set HEAD reference
    pub async fn set_head(&mut self, reference: Reference) -> Result<()> {
        self.set_ref("HEAD", reference).await
    }

    /// Get a reference by name
    pub async fn get_ref(&self, name: &str) -> Result<Reference> {
        // Check cache first
        if let Some(reference) = self.cache.get(name) {
            return Ok(reference.clone());
        }

        let path = self.ref_path(name);
        let mut file = fs::File::open(&path)
            .await
            .context(format!("Reference '{}' not found", name))?;

        let mut content = String::new();
        file.read_to_string(&mut content).await?;
        let content = content.trim();

        let reference = if content.starts_with("ref:") {
            // Symbolic reference
            let target = content.strip_prefix("ref: ").unwrap().trim();
            Reference::Symbolic(target.to_string())
        } else {
            // Direct reference
            let id = ObjectId::from_hex(content)?;
            Reference::Direct(id)
        };

        Ok(reference)
    }

    /// Set a reference
    pub async fn set_ref(&mut self, name: &str, reference: Reference) -> Result<()> {
        let path = self.ref_path(name);
        
        // Create parent directories
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await?;
        }

        let content = match &reference {
            Reference::Direct(id) => id.to_hex(),
            Reference::Symbolic(target) => format!("ref: {}", target),
        };

        let mut file = fs::File::create(&path).await?;
        file.write_all(content.as_bytes()).await?;
        file.sync_all().await?;

        // Update cache
        self.cache.insert(name.to_string(), reference);

        Ok(())
    }

    /// Delete a reference
    pub async fn delete_ref(&mut self, name: &str) -> Result<()> {
        let path = self.ref_path(name);
        fs::remove_file(&path).await?;
        self.cache.remove(name);
        Ok(())
    }

    /// List all references with a prefix
    pub async fn list_refs(&self, prefix: &str) -> Result<Vec<String>> {
        let prefix_path = self.refs_dir.join(prefix);
        let mut refs = Vec::new();

        if !prefix_path.exists() {
            return Ok(refs);
        }

        self.collect_refs(&prefix_path, prefix, &mut refs).await?;
        Ok(refs)
    }

    /// Recursively collect references
    async fn collect_refs(
        &self,
        dir: &Path,
        prefix: &str,
        refs: &mut Vec<String>,
    ) -> Result<()> {
        let mut entries = fs::read_dir(dir).await?;

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            let name = entry.file_name();

            if path.is_dir() {
                let new_prefix = if prefix.is_empty() {
                    name.to_string_lossy().to_string()
                } else {
                    format!("{}/{}", prefix, name.to_string_lossy())
                };
                self.collect_refs(&path, &new_prefix, refs).await?;
            } else {
                let ref_name = if prefix.is_empty() {
                    name.to_string_lossy().to_string()
                } else {
                    format!("{}/{}", prefix, name.to_string_lossy())
                };
                refs.push(ref_name);
            }
        }

        Ok(())
    }

    /// Resolve a reference to a commit ID
    pub async fn resolve(&self, name: &str) -> Result<ObjectId> {
        let mut current = name.to_string();
        let mut depth = 0;
        const MAX_DEPTH: usize = 10;

        loop {
            if depth > MAX_DEPTH {
                anyhow::bail!("Reference chain too deep");
            }

            let reference = self.get_ref(&current).await?;
            match reference {
                Reference::Direct(id) => return Ok(id),
                Reference::Symbolic(target) => {
                    current = target;
                    depth += 1;
                }
            }
        }
    }

    /// Get path for a reference
    fn ref_path(&self, name: &str) -> PathBuf {
        if name == "HEAD" {
            self.refs_dir.parent().unwrap().join("HEAD")
        } else {
            self.refs_dir.join(name)
        }
    }

    /// Create a new branch
    pub async fn create_branch(&mut self, name: &str, commit: ObjectId) -> Result<()> {
        let ref_name = format!("heads/{}", name);
        self.set_ref(&ref_name, Reference::Direct(commit)).await
    }

    /// Delete a branch
    pub async fn delete_branch(&mut self, name: &str) -> Result<()> {
        let ref_name = format!("heads/{}", name);
        self.delete_ref(&ref_name).await
    }

    /// List all branches
    pub async fn list_branches(&self) -> Result<Vec<String>> {
        let refs = self.list_refs("heads").await?;
        Ok(refs
            .into_iter()
            .filter_map(|r| r.strip_prefix("heads/").map(|s| s.to_string()))
            .collect())
    }

    /// Get current branch name
    pub async fn current_branch(&self) -> Result<Option<String>> {
        let head = self.get_head().await?;
        match head {
            Reference::Symbolic(target) => {
                if let Some(branch) = target.strip_prefix("refs/heads/") {
                    Ok(Some(branch.to_string()))
                } else {
                    Ok(None)
                }
            }
            Reference::Direct(_) => Ok(None), // Detached HEAD
        }
    }
}
