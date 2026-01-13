//! Smart filtering for partial clones

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Filter criteria for partial clones
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FilterCriteria {
    /// Filter by file path patterns (glob)
    PathPattern(Vec<String>),
    
    /// Filter by file size (max size in bytes)
    MaxSize(u64),
    
    /// Filter by file extension
    Extension(Vec<String>),
    
    /// Semantic filter (e.g., "only checkpoints", "only final models")
    Semantic(SemanticFilter),
    
    /// Combine multiple filters
    And(Vec<FilterCriteria>),
    Or(Vec<FilterCriteria>),
}

/// Semantic filter types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SemanticFilter {
    /// Only model checkpoints
    Checkpoints,
    
    /// Only final/best models
    FinalModels,
    
    /// Only models with specific metrics threshold
    MetricThreshold { metric: String, min_value: f64 },
    
    /// Only specific experiment IDs
    Experiments(Vec<String>),
}

/// Clone filter manager
pub struct CloneFilter {
    criteria: Vec<FilterCriteria>,
}

impl CloneFilter {
    /// Create new clone filter
    pub fn new(criteria: Vec<FilterCriteria>) -> Self {
        Self { criteria }
    }

    /// Create filter from patterns
    pub fn from_patterns(patterns: &[String]) -> Self {
        Self {
            criteria: vec![FilterCriteria::PathPattern(patterns.to_vec())],
        }
    }

    /// Check if a file should be included
    pub fn should_include(&self, path: &Path, size: u64, metadata: Option<&FileMetadata>) -> bool {
        if self.criteria.is_empty() {
            return true; // No filter = include everything
        }

        self.criteria.iter().all(|criterion| {
            self.matches_criterion(criterion, path, size, metadata)
        })
    }

    /// Check if file matches a criterion
    fn matches_criterion(
        &self,
        criterion: &FilterCriteria,
        path: &Path,
        size: u64,
        metadata: Option<&FileMetadata>,
    ) -> bool {
        match criterion {
            FilterCriteria::PathPattern(patterns) => {
                patterns.iter().any(|pattern| {
                    Self::matches_glob(path, pattern)
                })
            }
            FilterCriteria::MaxSize(max_size) => size <= *max_size,
            FilterCriteria::Extension(exts) => {
                if let Some(ext) = path.extension() {
                    exts.iter().any(|e| e == ext.to_string_lossy().as_ref())
                } else {
                    false
                }
            }
            FilterCriteria::Semantic(semantic) => {
                if let Some(meta) = metadata {
                    self.matches_semantic(semantic, meta)
                } else {
                    false
                }
            }
            FilterCriteria::And(criteria) => {
                criteria.iter().all(|c| self.matches_criterion(c, path, size, metadata))
            }
            FilterCriteria::Or(criteria) => {
                criteria.iter().any(|c| self.matches_criterion(c, path, size, metadata))
            }
        }
    }

    /// Simple glob matching
    fn matches_glob(path: &Path, pattern: &str) -> bool {
        let path_str = path.to_string_lossy();
        
        // Simple wildcard matching
        if pattern.contains('*') {
            let parts: Vec<&str> = pattern.split('*').collect();
            if parts.len() == 2 {
                path_str.starts_with(parts[0]) && path_str.ends_with(parts[1])
            } else {
                false
            }
        } else {
            path_str.contains(pattern)
        }
    }

    /// Check semantic filter
    fn matches_semantic(&self, filter: &SemanticFilter, metadata: &FileMetadata) -> bool {
        match filter {
            SemanticFilter::Checkpoints => metadata.is_checkpoint,
            SemanticFilter::FinalModels => metadata.is_final,
            SemanticFilter::MetricThreshold { metric, min_value } => {
                if let Some(value) = metadata.metrics.get(metric) {
                    value >= min_value
                } else {
                    false
                }
            }
            SemanticFilter::Experiments(exp_ids) => {
                if let Some(exp_id) = &metadata.experiment_id {
                    exp_ids.contains(exp_id)
                } else {
                    false
                }
            }
        }
    }

    /// Estimate download size based on filter
    pub fn estimate_size(&self, total_size: u64, total_files: usize) -> EstimateResult {
        // Simplified estimation
        let ratio = match self.criteria.first() {
            Some(FilterCriteria::PathPattern(_)) => 0.3, // ~30% of files
            Some(FilterCriteria::MaxSize(_)) => 0.5,     // ~50% of files
            Some(FilterCriteria::Semantic(_)) => 0.1,    // ~10% of files
            _ => 1.0,
        };

        EstimateResult {
            estimated_size: (total_size as f64 * ratio) as u64,
            estimated_files: (total_files as f64 * ratio) as usize,
            reduction_ratio: ratio,
        }
    }
}

/// File metadata for filtering
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMetadata {
    pub is_checkpoint: bool,
    pub is_final: bool,
    pub experiment_id: Option<String>,
    pub metrics: std::collections::HashMap<String, f64>,
}

/// Size estimation result
#[derive(Debug, Clone)]
pub struct EstimateResult {
    pub estimated_size: u64,
    pub estimated_files: usize,
    pub reduction_ratio: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_path_filter() {
        let filter = CloneFilter::from_patterns(&["*.py".to_string()]);
        
        assert!(filter.should_include(&PathBuf::from("test.py"), 100, None));
        assert!(!filter.should_include(&PathBuf::from("test.txt"), 100, None));
    }

    #[test]
    fn test_size_filter() {
        let filter = CloneFilter::new(vec![FilterCriteria::MaxSize(1000)]);
        
        assert!(filter.should_include(&PathBuf::from("small.bin"), 500, None));
        assert!(!filter.should_include(&PathBuf::from("large.bin"), 2000, None));
    }
}
