//! Traditional three-way merge algorithm

use super::crdt::{Conflict, MergeResult};
use anyhow::Result;

/// Three-way merge implementation
pub struct ThreeWayMerge;

impl ThreeWayMerge {
    /// Perform three-way merge
    pub fn merge(base: &[u8], ours: &[u8], theirs: &[u8]) -> Result<MergeResult> {
        // If all three are identical, no merge needed
        if base == ours && ours == theirs {
            return Ok(MergeResult {
                merged_content: ours.to_vec(),
                conflicts: vec![],
                auto_resolved: true,
            });
        }

        // If ours matches base, take theirs
        if ours == base {
            return Ok(MergeResult {
                merged_content: theirs.to_vec(),
                conflicts: vec![],
                auto_resolved: true,
            });
        }

        // If theirs matches base, take ours
        if theirs == base {
            return Ok(MergeResult {
                merged_content: ours.to_vec(),
                conflicts: vec![],
                auto_resolved: true,
            });
        }

        // If ours and theirs are identical (but different from base), use them
        if ours == theirs {
            return Ok(MergeResult {
                merged_content: ours.to_vec(),
                conflicts: vec![],
                auto_resolved: true,
            });
        }

        // Otherwise, we have a conflict
        Ok(MergeResult {
            merged_content: ours.to_vec(),
            conflicts: vec![Conflict {
                path: "file".to_string(),
                ours: String::from_utf8_lossy(ours).to_string(),
                theirs: String::from_utf8_lossy(theirs).to_string(),
                base: Some(String::from_utf8_lossy(base).to_string()),
            }],
            auto_resolved: false,
        })
    }
}
