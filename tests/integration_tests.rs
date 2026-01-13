//! Integration tests for Nexus DVCS

use nexus::core::Repository;
use tempfile::TempDir;

#[tokio::test]
async fn test_repository_init() {
    let temp_dir = TempDir::new().unwrap();
    let repo = Repository::init(temp_dir.path()).await.unwrap();
    
    assert!(temp_dir.path().join(".nexus").exists());
    assert!(temp_dir.path().join(".nexus/objects").exists());
    assert!(temp_dir.path().join(".nexus/refs").exists());
}

#[tokio::test]
async fn test_repository_open() {
    let temp_dir = TempDir::new().unwrap();
    
    // Initialize repository
    Repository::init(temp_dir.path()).await.unwrap();
    
    // Open existing repository
    let repo = Repository::open(temp_dir.path()).await.unwrap();
    assert_eq!(repo.config().default_branch, "main");
}

#[tokio::test]
async fn test_blob_storage() {
    let temp_dir = TempDir::new().unwrap();
    let repo = Repository::init(temp_dir.path()).await.unwrap();
    
    // Create and store blob
    let content = b"Hello, Nexus!";
    let blob = nexus::core::Blob::new(content.to_vec());
    let blob_id = repo.store_blob(&blob).await.unwrap();
    
    // Retrieve blob
    let retrieved = repo.retrieve_blob(&blob_id).await.unwrap();
    assert_eq!(retrieved.content, content);
}

#[tokio::test]
async fn test_commit_creation() {
    let temp_dir = TempDir::new().unwrap();
    let mut repo = Repository::init(temp_dir.path()).await.unwrap();
    
    // Create a tree
    let tree = nexus::core::Tree::new();
    let tree_id = repo.store_tree(&tree).await.unwrap();
    
    // Create commit
    let commit_id = repo.commit("Test commit", tree_id).await.unwrap();
    
    // Retrieve commit
    let commit = repo.retrieve_commit(&commit_id).await.unwrap();
    assert_eq!(commit.message, "Test commit");
}

#[tokio::test]
async fn test_branch_operations() {
    let temp_dir = TempDir::new().unwrap();
    let repo = Repository::init(temp_dir.path()).await.unwrap();
    
    // List branches
    let branches = repo.refs.list_branches().await.unwrap();
    assert!(branches.contains(&"main".to_string()));
    
    // Get current branch
    let current = repo.refs.current_branch().await.unwrap();
    assert_eq!(current, Some("main".to_string()));
}
