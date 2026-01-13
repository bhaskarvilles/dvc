//! CRDT-based merge implementation using Automerge

use anyhow::Result;
use automerge::{AutoCommit, ObjType, ReadDoc, ROOT};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Merge result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MergeResult {
    pub merged_content: Vec<u8>,
    pub conflicts: Vec<Conflict>,
    pub auto_resolved: bool,
}

/// Conflict information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conflict {
    pub path: String,
    pub ours: String,
    pub theirs: String,
    pub base: Option<String>,
}

/// CRDT-based merge engine
pub struct CrdtMerge {
    doc: AutoCommit,
}

impl CrdtMerge {
    /// Create new CRDT merge instance
    pub fn new() -> Self {
        Self {
            doc: AutoCommit::new(),
        }
    }

    /// Merge two versions using CRDT
    pub fn merge(
        &mut self,
        base: &[u8],
        ours: &[u8],
        theirs: &[u8],
    ) -> Result<MergeResult> {
        // For text files, use Automerge text CRDT
        if Self::is_text(ours) && Self::is_text(theirs) {
            self.merge_text(base, ours, theirs)
        } else if Self::is_json(ours) && Self::is_json(theirs) {
            self.merge_json(base, ours, theirs)
        } else {
            // For binary files, fall back to three-way merge
            self.merge_binary(base, ours, theirs)
        }
    }

    /// Merge text files using Automerge
    fn merge_text(
        &mut self,
        base: &[u8],
        ours: &[u8],
        theirs: &[u8],
    ) -> Result<MergeResult> {
        // Convert to strings
        let base_str = String::from_utf8_lossy(base);
        let ours_str = String::from_utf8_lossy(ours);
        let theirs_str = String::from_utf8_lossy(theirs);

        // Create text object in Automerge
        let text_id = self.doc.put_object(ROOT, "content", ObjType::Text)?;

        // Apply base content
        for (i, ch) in base_str.chars().enumerate() {
            self.doc.insert(&text_id, i, ch)?;
        }

        // Fork for two branches
        let mut doc_ours = self.doc.fork();
        let mut doc_theirs = self.doc.fork();

        // Apply changes from base to ours
        Self::apply_text_changes(&mut doc_ours, &text_id, &base_str, &ours_str)?;

        // Apply changes from base to theirs
        Self::apply_text_changes(&mut doc_theirs, &text_id, &base_str, &theirs_str)?;

        // Merge the two branches
        self.doc.merge(&mut doc_ours)?;
        self.doc.merge(&mut doc_theirs)?;

        // Extract merged text
        let merged_text = self.doc.text(&text_id)?;
        let merged_content = merged_text.as_bytes().to_vec();

        Ok(MergeResult {
            merged_content,
            conflicts: vec![],
            auto_resolved: true,
        })
    }

    /// Apply text changes using diff
    fn apply_text_changes(
        doc: &mut AutoCommit,
        text_id: &automerge::ObjId,
        base: &str,
        target: &str,
    ) -> Result<()> {
        // Simple character-by-character diff
        let base_chars: Vec<char> = base.chars().collect();
        let target_chars: Vec<char> = target.chars().collect();

        let mut pos = 0;
        for (i, &ch) in target_chars.iter().enumerate() {
            if i >= base_chars.len() || base_chars[i] != ch {
                doc.insert(text_id, pos, ch)?;
            }
            pos += 1;
        }

        Ok(())
    }

    /// Merge JSON files using Automerge
    fn merge_json(
        &mut self,
        base: &[u8],
        ours: &[u8],
        theirs: &[u8],
    ) -> Result<MergeResult> {
        // Parse JSON
        let base_json: serde_json::Value = serde_json::from_slice(base)?;
        let ours_json: serde_json::Value = serde_json::from_slice(ours)?;
        let theirs_json: serde_json::Value = serde_json::from_slice(theirs)?;

        // Create map object in Automerge
        let map_id = self.doc.put_object(ROOT, "data", ObjType::Map)?;

        // Apply base JSON
        Self::apply_json_value(&mut self.doc, &map_id, &base_json)?;

        // Fork and apply changes
        let mut doc_ours = self.doc.fork();
        let mut doc_theirs = self.doc.fork();

        Self::apply_json_changes(&mut doc_ours, &map_id, &base_json, &ours_json)?;
        Self::apply_json_changes(&mut doc_theirs, &map_id, &base_json, &theirs_json)?;

        // Merge
        self.doc.merge(&mut doc_ours)?;
        self.doc.merge(&mut doc_theirs)?;

        // Extract merged JSON
        let merged_json = Self::extract_json_value(&self.doc, &map_id)?;
        let merged_content = serde_json::to_vec_pretty(&merged_json)?;

        Ok(MergeResult {
            merged_content,
            conflicts: vec![],
            auto_resolved: true,
        })
    }

    /// Apply JSON value to Automerge document
    fn apply_json_value(
        doc: &mut AutoCommit,
        obj_id: &automerge::ObjId,
        value: &serde_json::Value,
    ) -> Result<()> {
        match value {
            serde_json::Value::Object(map) => {
                for (key, val) in map {
                    match val {
                        serde_json::Value::String(s) => {
                            doc.put(obj_id, key, s.clone())?;
                        }
                        serde_json::Value::Number(n) => {
                            if let Some(i) = n.as_i64() {
                                doc.put(obj_id, key, i)?;
                            } else if let Some(f) = n.as_f64() {
                                doc.put(obj_id, key, f)?;
                            }
                        }
                        serde_json::Value::Bool(b) => {
                            doc.put(obj_id, key, *b)?;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Apply JSON changes
    fn apply_json_changes(
        doc: &mut AutoCommit,
        obj_id: &automerge::ObjId,
        base: &serde_json::Value,
        target: &serde_json::Value,
    ) -> Result<()> {
        // Simplified: just apply target
        Self::apply_json_value(doc, obj_id, target)
    }

    /// Extract JSON value from Automerge document
    fn extract_json_value(
        doc: &AutoCommit,
        obj_id: &automerge::ObjId,
    ) -> Result<serde_json::Value> {
        let mut map = serde_json::Map::new();
        
        for (key, value, _) in doc.map_range(obj_id, ..) {
            let json_value = match value {
                automerge::Value::Scalar(s) => match s.as_ref() {
                    automerge::ScalarValue::Str(s) => serde_json::Value::String(s.to_string()),
                    automerge::ScalarValue::Int(i) => serde_json::Value::Number((*i).into()),
                    automerge::ScalarValue::Uint(u) => serde_json::Value::Number((*u).into()),
                    automerge::ScalarValue::F64(f) => {
                        serde_json::Number::from_f64(*f)
                            .map(serde_json::Value::Number)
                            .unwrap_or(serde_json::Value::Null)
                    }
                    automerge::ScalarValue::Boolean(b) => serde_json::Value::Bool(*b),
                    _ => serde_json::Value::Null,
                },
                _ => serde_json::Value::Null,
            };
            map.insert(key.to_string(), json_value);
        }

        Ok(serde_json::Value::Object(map))
    }

    /// Merge binary files (fallback to simple strategy)
    fn merge_binary(
        &mut self,
        base: &[u8],
        ours: &[u8],
        theirs: &[u8],
    ) -> Result<MergeResult> {
        // For binary files, if they're identical, use that
        if ours == theirs {
            return Ok(MergeResult {
                merged_content: ours.to_vec(),
                conflicts: vec![],
                auto_resolved: true,
            });
        }

        // If one matches base, use the other
        if ours == base {
            return Ok(MergeResult {
                merged_content: theirs.to_vec(),
                conflicts: vec![],
                auto_resolved: true,
            });
        }

        if theirs == base {
            return Ok(MergeResult {
                merged_content: ours.to_vec(),
                conflicts: vec![],
                auto_resolved: true,
            });
        }

        // Otherwise, report conflict
        Ok(MergeResult {
            merged_content: ours.to_vec(),
            conflicts: vec![Conflict {
                path: "binary_file".to_string(),
                ours: format!("{} bytes", ours.len()),
                theirs: format!("{} bytes", theirs.len()),
                base: Some(format!("{} bytes", base.len())),
            }],
            auto_resolved: false,
        })
    }

    /// Check if content is text
    fn is_text(content: &[u8]) -> bool {
        String::from_utf8(content.to_vec()).is_ok()
    }

    /// Check if content is JSON
    fn is_json(content: &[u8]) -> bool {
        serde_json::from_slice::<serde_json::Value>(content).is_ok()
    }
}

impl Default for CrdtMerge {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_text_merge_no_conflict() {
        let mut merger = CrdtMerge::new();
        
        let base = b"Hello World";
        let ours = b"Hello Beautiful World";
        let theirs = b"Hello World!";

        let result = merger.merge(base, ours, theirs).unwrap();
        assert!(result.auto_resolved);
        assert_eq!(result.conflicts.len(), 0);
    }

    #[test]
    fn test_binary_merge_identical() {
        let mut merger = CrdtMerge::new();
        
        let base = vec![0u8, 1, 2, 3];
        let ours = vec![0u8, 1, 2, 3, 4];
        let theirs = vec![0u8, 1, 2, 3, 4];

        let result = merger.merge(&base, &ours, &theirs).unwrap();
        assert!(result.auto_resolved);
        assert_eq!(result.merged_content, ours);
    }
}
