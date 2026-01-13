//! Content-Addressable Storage implementation

use anyhow::{Context, Result};
use blake3::Hash;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Object identifier using BLAKE3 hash
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObjectId(Hash);

impl ObjectId {
    /// Create ObjectId from hash bytes
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(blake3::hash(bytes))
    }

    /// Get hash as bytes
    pub fn as_bytes(&self) -> &[u8; 32] {
        self.0.as_bytes()
    }

    /// Get hex representation
    pub fn to_hex(&self) -> String {
        self.0.to_hex().to_string()
    }

    /// Parse from hex string
    pub fn from_hex(hex: &str) -> Result<Self> {
        let bytes = hex::decode(hex).context("Invalid hex string")?;
        if bytes.len() != 32 {
            anyhow::bail!("Invalid hash length");
        }
        let mut array = [0u8; 32];
        array.copy_from_slice(&bytes);
        Ok(Self(Hash::from_bytes(array)))
    }
}

impl std::fmt::Display for ObjectId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

/// Type of stored object
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectType {
    /// File content
    Blob,
    /// Directory tree
    Tree,
    /// Commit snapshot
    Commit,
    /// Named reference
    Tag,
    /// Large file chunk
    Chunk,
}

/// Stored object with metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredObject {
    pub id: ObjectId,
    pub object_type: ObjectType,
    pub size: u64,
    pub data: Vec<u8>,
    pub compressed: bool,
}

/// Content-addressable storage system
pub struct ContentAddressableStorage {
    root: PathBuf,
    compression_threshold: u64,
}

impl ContentAddressableStorage {
    /// Create new CAS instance
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_path_buf(),
            compression_threshold: 1024, // 1KB
        }
    }

    /// Initialize storage directory structure
    pub async fn init(&self) -> Result<()> {
        fs::create_dir_all(&self.root).await?;
        
        // Create subdirectories for better filesystem performance
        for i in 0..256 {
            let subdir = self.root.join(format!("{:02x}", i));
            fs::create_dir_all(subdir).await?;
        }
        
        Ok(())
    }

    /// Store an object and return its ID
    pub async fn store(&self, object_type: ObjectType, data: &[u8]) -> Result<ObjectId> {
        let id = ObjectId::from_bytes(data);
        
        // Check if object already exists (deduplication)
        if self.exists(&id).await? {
            return Ok(id);
        }

        // Compress if above threshold
        let (compressed_data, compressed) = if data.len() as u64 > self.compression_threshold {
            (zstd::encode_all(data, 3)?, true)
        } else {
            (data.to_vec(), false)
        };

        let object = StoredObject {
            id,
            object_type,
            size: data.len() as u64,
            data: compressed_data,
            compressed,
        };

        // Serialize and write to disk
        let encoded = bincode::serialize(&object)?;
        let path = self.object_path(&id);
        
        fs::create_dir_all(path.parent().unwrap()).await?;
        let mut file = fs::File::create(&path).await?;
        file.write_all(&encoded).await?;
        file.sync_all().await?;

        Ok(id)
    }

    /// Retrieve an object by ID
    pub async fn retrieve(&self, id: &ObjectId) -> Result<StoredObject> {
        let path = self.object_path(id);
        let mut file = fs::File::open(&path)
            .await
            .context("Object not found")?;
        
        let mut encoded = Vec::new();
        file.read_to_end(&mut encoded).await?;
        
        let mut object: StoredObject = bincode::deserialize(&encoded)?;

        // Decompress if needed
        if object.compressed {
            object.data = zstd::decode_all(&object.data[..])?;
            object.compressed = false;
        }

        Ok(object)
    }

    /// Check if object exists
    pub async fn exists(&self, id: &ObjectId) -> Result<bool> {
        let path = self.object_path(id);
        Ok(path.exists())
    }

    /// Get path for an object
    fn object_path(&self, id: &ObjectId) -> PathBuf {
        let hex = id.to_hex();
        let (prefix, suffix) = hex.split_at(2);
        self.root.join(prefix).join(suffix)
    }

    /// List all objects (for garbage collection)
    pub async fn list_objects(&self) -> Result<Vec<ObjectId>> {
        let mut objects = Vec::new();
        
        for i in 0..256 {
            let subdir = self.root.join(format!("{:02x}", i));
            if !subdir.exists() {
                continue;
            }

            let mut entries = fs::read_dir(&subdir).await?;
            while let Some(entry) = entries.next_entry().await? {
                let filename = entry.file_name();
                let hex = format!("{:02x}{}", i, filename.to_string_lossy());
                if let Ok(id) = ObjectId::from_hex(&hex) {
                    objects.push(id);
                }
            }
        }

        Ok(objects)
    }

    /// Delete an object (for garbage collection)
    pub async fn delete(&self, id: &ObjectId) -> Result<()> {
        let path = self.object_path(id);
        fs::remove_file(path).await?;
        Ok(())
    }

    /// Get storage statistics
    pub async fn stats(&self) -> Result<StorageStats> {
        let objects = self.list_objects().await?;
        let mut total_size = 0u64;
        let mut total_compressed_size = 0u64;

        for id in &objects {
            let path = self.object_path(id);
            let metadata = fs::metadata(&path).await?;
            total_compressed_size += metadata.len();
            
            // Read actual size from object
            if let Ok(obj) = self.retrieve(id).await {
                total_size += obj.size;
            }
        }

        Ok(StorageStats {
            object_count: objects.len(),
            total_size,
            total_compressed_size,
            compression_ratio: if total_size > 0 {
                total_compressed_size as f64 / total_size as f64
            } else {
                1.0
            },
        })
    }
}

/// Storage statistics
#[derive(Debug, Clone)]
pub struct StorageStats {
    pub object_count: usize,
    pub total_size: u64,
    pub total_compressed_size: u64,
    pub compression_ratio: f64,
}
