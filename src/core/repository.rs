//! Repository management and operations

use super::objects::{Blob, Commit, Signature, Tree, TreeEntry};
use super::refs::{RefManager, Reference};
use crate::storage::{ContentAddressableStorage, ObjectId, ObjectType};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::fs;

/// Repository configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryConfig {
    pub user_name: String,
    pub user_email: String,
    pub default_branch: String,
}

impl Default for RepositoryConfig {
    fn default() -> Self {
        Self {
            user_name: "Nexus User".to_string(),
            user_email: "user@example.com".to_string(),
            default_branch: "main".to_string(),
        }
    }
}

/// Repository instance
pub struct Repository {
    root: PathBuf,
    nexus_dir: PathBuf,
    cas: ContentAddressableStorage,
    refs: RefManager,
    config: RepositoryConfig,
}

impl Repository {
    /// Initialize a new repository
    pub async fn init(path: impl AsRef<Path>) -> Result<Self> {
        let root = path.as_ref().to_path_buf();
        let nexus_dir = root.join(".nexus");

        // Create directory structure
        fs::create_dir_all(&nexus_dir).await?;
        fs::create_dir_all(nexus_dir.join("objects")).await?;
        fs::create_dir_all(nexus_dir.join("refs")).await?;

        // Initialize CAS
        let cas = ContentAddressableStorage::new(nexus_dir.join("objects"));
        cas.init().await?;

        // Initialize refs
        let refs = RefManager::new(&root);
        refs.init().await?;

        // Create default config
        let config = RepositoryConfig::default();
        let config_path = nexus_dir.join("config.json");
        let config_json = serde_json::to_string_pretty(&config)?;
        fs::write(&config_path, config_json).await?;

        // Create initial empty tree and commit
        let mut repo = Self {
            root,
            nexus_dir,
            cas,
            refs,
            config: config.clone(),
        };

        // Create initial commit
        let empty_tree = Tree::new();
        let tree_id = repo.store_tree(&empty_tree).await?;
        
        let signature = Signature::new(config.user_name.clone(), config.user_email.clone());
        let initial_commit = Commit::new(
            tree_id,
            vec![],
            signature,
            "Initial commit".to_string(),
        );
        
        let commit_id = repo.store_commit(&initial_commit).await?;

        // Set up main branch and HEAD
        repo.refs
            .create_branch(&config.default_branch, commit_id)
            .await?;
        repo.refs
            .set_head(Reference::Symbolic(format!(
                "refs/heads/{}",
                config.default_branch
            )))
            .await?;

        Ok(repo)
    }

    /// Open an existing repository
    pub async fn open(path: impl AsRef<Path>) -> Result<Self> {
        let root = path.as_ref().to_path_buf();
        let nexus_dir = root.join(".nexus");

        if !nexus_dir.exists() {
            anyhow::bail!("Not a nexus repository");
        }

        let cas = ContentAddressableStorage::new(nexus_dir.join("objects"));
        let refs = RefManager::new(&root);

        // Load config
        let config_path = nexus_dir.join("config.json");
        let config_json = fs::read_to_string(&config_path).await?;
        let config: RepositoryConfig = serde_json::from_str(&config_json)?;

        Ok(Self {
            root,
            nexus_dir,
            cas,
            refs,
            config,
        })
    }

    /// Store a blob
    pub async fn store_blob(&self, blob: &Blob) -> Result<ObjectId> {
        let data = bincode::serialize(blob)?;
        self.cas.store(ObjectType::Blob, &data).await
    }

    /// Retrieve a blob
    pub async fn retrieve_blob(&self, id: &ObjectId) -> Result<Blob> {
        let obj = self.cas.retrieve(id).await?;
        Ok(bincode::deserialize(&obj.data)?)
    }

    /// Store a tree
    pub async fn store_tree(&self, tree: &Tree) -> Result<ObjectId> {
        let data = bincode::serialize(tree)?;
        self.cas.store(ObjectType::Tree, &data).await
    }

    /// Retrieve a tree
    pub async fn retrieve_tree(&self, id: &ObjectId) -> Result<Tree> {
        let obj = self.cas.retrieve(id).await?;
        Ok(bincode::deserialize(&obj.data)?)
    }

    /// Store a commit
    pub async fn store_commit(&self, commit: &Commit) -> Result<ObjectId> {
        let data = bincode::serialize(commit)?;
        self.cas.store(ObjectType::Commit, &data).await
    }

    /// Retrieve a commit
    pub async fn retrieve_commit(&self, id: &ObjectId) -> Result<Commit> {
        let obj = self.cas.retrieve(id).await?;
        Ok(bincode::deserialize(&obj.data)?)
    }

    /// Get current HEAD commit
    pub async fn get_head_commit(&self) -> Result<Commit> {
        let commit_id = self.refs.resolve("HEAD").await?;
        self.retrieve_commit(&commit_id).await
    }

    /// Create a new commit
    pub async fn commit(&mut self, message: &str, tree_id: ObjectId) -> Result<ObjectId> {
        let parent_id = self.refs.resolve("HEAD").await?;
        let signature = Signature::new(
            self.config.user_name.clone(),
            self.config.user_email.clone(),
        );

        let commit = Commit::new(tree_id, vec![parent_id], signature, message.to_string());
        let commit_id = self.store_commit(&commit).await?;

        // Update HEAD
        if let Ok(Some(branch)) = self.refs.current_branch().await {
            self.refs
                .create_branch(&branch, commit_id)
                .await?;
        }

        Ok(commit_id)
    }

    /// Get repository root path
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Get .nexus directory path
    pub fn nexus_dir(&self) -> &Path {
        &self.nexus_dir
    }

    /// Get repository configuration
    pub fn config(&self) -> &RepositoryConfig {
        &self.config
    }

    /// Update repository configuration
    pub async fn update_config(&mut self, config: RepositoryConfig) -> Result<()> {
        let config_path = self.nexus_dir.join("config.json");
        let config_json = serde_json::to_string_pretty(&config)?;
        fs::write(&config_path, config_json).await?;
        self.config = config;
        Ok(())
    }
}
