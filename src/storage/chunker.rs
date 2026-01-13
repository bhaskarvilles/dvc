//! Content-defined chunking for large files
//!
//! Uses FastCDC (Fast Content-Defined Chunking) algorithm for variable-size
//! chunking optimized for deduplication.

use anyhow::Result;
use std::io::Read;

const MIN_CHUNK_SIZE: usize = 2 * 1024; // 2KB
const AVG_CHUNK_SIZE: usize = 8 * 1024; // 8KB
const MAX_CHUNK_SIZE: usize = 64 * 1024; // 64KB

/// Chunking strategy
#[derive(Debug, Clone, Copy)]
pub enum ChunkingStrategy {
    /// Fixed-size chunks
    Fixed(usize),
    /// Content-defined chunking (FastCDC)
    ContentDefined,
}

/// Chunker for splitting large files
pub struct Chunker {
    strategy: ChunkingStrategy,
}

impl Chunker {
    /// Create new chunker with strategy
    pub fn new(strategy: ChunkingStrategy) -> Self {
        Self { strategy }
    }

    /// Create default chunker (content-defined)
    pub fn default() -> Self {
        Self {
            strategy: ChunkingStrategy::ContentDefined,
        }
    }

    /// Chunk data from a reader
    pub fn chunk<R: Read>(&self, mut reader: R) -> Result<Vec<Vec<u8>>> {
        match self.strategy {
            ChunkingStrategy::Fixed(size) => self.chunk_fixed(reader, size),
            ChunkingStrategy::ContentDefined => self.chunk_fastcdc(reader),
        }
    }

    /// Fixed-size chunking
    fn chunk_fixed<R: Read>(&self, mut reader: R, size: usize) -> Result<Vec<Vec<u8>>> {
        let mut chunks = Vec::new();
        let mut buffer = vec![0u8; size];

        loop {
            let bytes_read = reader.read(&mut buffer)?;
            if bytes_read == 0 {
                break;
            }
            chunks.push(buffer[..bytes_read].to_vec());
        }

        Ok(chunks)
    }

    /// FastCDC chunking algorithm
    fn chunk_fastcdc<R: Read>(&self, mut reader: R) -> Result<Vec<Vec<u8>>> {
        let mut chunks = Vec::new();
        let mut current_chunk = Vec::new();
        let mut buffer = [0u8; 1024];
        let mut hash: u64 = 0;

        // Gear hash constants
        const GEAR_HASH_MASK: u64 = (1 << 13) - 1; // For ~8KB average

        loop {
            let bytes_read = reader.read(&mut buffer)?;
            if bytes_read == 0 {
                if !current_chunk.is_empty() {
                    chunks.push(current_chunk);
                }
                break;
            }

            for &byte in &buffer[..bytes_read] {
                current_chunk.push(byte);
                
                // Update rolling hash (simplified Gear hash)
                hash = (hash << 1).wrapping_add(GEAR_TABLE[byte as usize]);

                // Check for chunk boundary
                let should_split = current_chunk.len() >= MIN_CHUNK_SIZE
                    && ((hash & GEAR_HASH_MASK) == 0 || current_chunk.len() >= MAX_CHUNK_SIZE);

                if should_split {
                    chunks.push(current_chunk.clone());
                    current_chunk.clear();
                    hash = 0;
                }
            }
        }

        Ok(chunks)
    }
}

/// Gear hash lookup table (simplified version)
const GEAR_TABLE: [u64; 256] = generate_gear_table();

const fn generate_gear_table() -> [u64; 256] {
    let mut table = [0u64; 256];
    let mut i = 0;
    while i < 256 {
        // Simple pseudo-random values for demonstration
        table[i] = ((i as u64).wrapping_mul(0x9e3779b97f4a7c15)) ^ 0x123456789abcdef0;
        i += 1;
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_fixed_chunking() {
        let data = vec![0u8; 10000];
        let chunker = Chunker::new(ChunkingStrategy::Fixed(1024));
        let chunks = chunker.chunk(Cursor::new(data)).unwrap();
        
        assert_eq!(chunks.len(), 10);
        assert_eq!(chunks[0].len(), 1024);
    }

    #[test]
    fn test_content_defined_chunking() {
        let data = vec![0u8; 100000];
        let chunker = Chunker::default();
        let chunks = chunker.chunk(Cursor::new(data)).unwrap();
        
        assert!(chunks.len() > 1);
        for chunk in &chunks {
            assert!(chunk.len() >= MIN_CHUNK_SIZE || chunk == chunks.last().unwrap());
            assert!(chunk.len() <= MAX_CHUNK_SIZE);
        }
    }
}
