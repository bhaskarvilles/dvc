//! Deduplication engine for chunk-level storage optimization

use super::cas::{ContentAddressableStorage, ObjectId, ObjectType};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Reference count for an object
#[derive(Debug, Clone, Serialize, Deserialize)]
struct RefCount {
    count: usize,
}

/// Deduplication engine
pub struct DeduplicationEngine {
    cas: ContentAddressableStorage,
    ref_counts: HashMap<ObjectId, RefCount>,
}

impl DeduplicationEngine {
    /// Create new deduplication engine
    pub fn new(cas: ContentAddressableStorage) -> Self {
        Self {
            cas,
            ref_counts: HashMap::new(),
        }
    }

    /// Store chunks with deduplication
    pub async fn store_chunks(&mut self, chunks: &[Vec<u8>]) -> Result<Vec<ObjectId>> {
        let mut chunk_ids = Vec::new();

        for chunk in chunks {
            let id = self.cas.store(ObjectType::Chunk, chunk).await?;
            
            // Update reference count
            self.ref_counts
                .entry(id)
                .and_modify(|rc| rc.count += 1)
                .or_insert(RefCount { count: 1 });

            chunk_ids.push(id);
        }

        Ok(chunk_ids)
    }

    /// Retrieve chunks
    pub async fn retrieve_chunks(&self, chunk_ids: &[ObjectId]) -> Result<Vec<Vec<u8>>> {
        let mut chunks = Vec::new();

        for id in chunk_ids {
            let obj = self.cas.retrieve(id).await?;
            chunks.push(obj.data);
        }

        Ok(chunks)
    }

    /// Decrease reference count and potentially delete
    pub async fn release_chunks(&mut self, chunk_ids: &[ObjectId]) -> Result<()> {
        for id in chunk_ids {
            if let Some(rc) = self.ref_counts.get_mut(id) {
                rc.count -= 1;
                if rc.count == 0 {
                    self.ref_counts.remove(id);
                    self.cas.delete(id).await?;
                }
            }
        }

        Ok(())
    }

    /// Get deduplication statistics
    pub fn stats(&self) -> DedupStats {
        let total_refs: usize = self.ref_counts.values().map(|rc| rc.count).sum();
        let unique_chunks = self.ref_counts.len();

        DedupStats {
            unique_chunks,
            total_references: total_refs,
            dedup_ratio: if unique_chunks > 0 {
                total_refs as f64 / unique_chunks as f64
            } else {
                1.0
            },
        }
    }
}

/// Deduplication statistics
#[derive(Debug, Clone)]
pub struct DedupStats {
    pub unique_chunks: usize,
    pub total_references: usize,
    pub dedup_ratio: f64,
}
