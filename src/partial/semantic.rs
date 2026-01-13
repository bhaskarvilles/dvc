//! Semantic history for AI model versioning

use crate::storage::ObjectId;
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// AI Model metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelMetadata {
    /// Model name/identifier
    pub name: String,
    
    /// Model architecture (e.g., "transformer", "cnn", "resnet50")
    pub architecture: String,
    
    /// Framework (e.g., "pytorch", "tensorflow", "jax")
    pub framework: String,
    
    /// Hyperparameters
    pub hyperparameters: HashMap<String, serde_json::Value>,
    
    /// Training metrics
    pub metrics: HashMap<String, f64>,
    
    /// Dataset information
    pub dataset: DatasetInfo,
    
    /// Experiment ID
    pub experiment_id: String,
    
    /// Checkpoint number (if applicable)
    pub checkpoint: Option<u32>,
    
    /// Is this a final/best model?
    pub is_final: bool,
    
    /// Parent model (for fine-tuning lineage)
    pub parent_model: Option<ObjectId>,
    
    /// Timestamp
    pub timestamp: DateTime<Utc>,
    
    /// Additional tags
    pub tags: Vec<String>,
}

impl ModelMetadata {
    /// Create new model metadata
    pub fn new(name: String, architecture: String, framework: String) -> Self {
        Self {
            name,
            architecture,
            framework,
            hyperparameters: HashMap::new(),
            metrics: HashMap::new(),
            dataset: DatasetInfo::default(),
            experiment_id: uuid::Uuid::new_v4().to_string(),
            checkpoint: None,
            is_final: false,
            parent_model: None,
            timestamp: Utc::now(),
            tags: Vec::new(),
        }
    }

    /// Add hyperparameter
    pub fn with_hyperparam(mut self, key: String, value: serde_json::Value) -> Self {
        self.hyperparameters.insert(key, value);
        self
    }

    /// Add metric
    pub fn with_metric(mut self, key: String, value: f64) -> Self {
        self.metrics.insert(key, value);
        self
    }

    /// Set as checkpoint
    pub fn as_checkpoint(mut self, num: u32) -> Self {
        self.checkpoint = Some(num);
        self
    }

    /// Set as final model
    pub fn as_final(mut self) -> Self {
        self.is_final = true;
        self
    }

    /// Add tag
    pub fn with_tag(mut self, tag: String) -> Self {
        self.tags.push(tag);
        self
    }
}

/// Dataset information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetInfo {
    pub name: String,
    pub version: String,
    pub size: Option<usize>,
    pub split: Option<String>, // e.g., "train", "val", "test"
}

impl Default for DatasetInfo {
    fn default() -> Self {
        Self {
            name: "unknown".to_string(),
            version: "1.0".to_string(),
            size: None,
            split: None,
        }
    }
}

/// Semantic history manager
pub struct SemanticHistory {
    models: HashMap<ObjectId, ModelMetadata>,
}

impl SemanticHistory {
    /// Create new semantic history
    pub fn new() -> Self {
        Self {
            models: HashMap::new(),
        }
    }

    /// Register a model
    pub fn register_model(&mut self, id: ObjectId, metadata: ModelMetadata) {
        self.models.insert(id, metadata);
    }

    /// Get model metadata
    pub fn get_model(&self, id: &ObjectId) -> Option<&ModelMetadata> {
        self.models.get(id)
    }

    /// Find models by experiment ID
    pub fn find_by_experiment(&self, experiment_id: &str) -> Vec<(&ObjectId, &ModelMetadata)> {
        self.models
            .iter()
            .filter(|(_, meta)| meta.experiment_id == experiment_id)
            .collect()
    }

    /// Find final models
    pub fn find_final_models(&self) -> Vec<(&ObjectId, &ModelMetadata)> {
        self.models
            .iter()
            .filter(|(_, meta)| meta.is_final)
            .collect()
    }

    /// Find checkpoints for a model
    pub fn find_checkpoints(&self, model_name: &str) -> Vec<(&ObjectId, &ModelMetadata)> {
        self.models
            .iter()
            .filter(|(_, meta)| meta.name == model_name && meta.checkpoint.is_some())
            .collect()
    }

    /// Find models by metric threshold
    pub fn find_by_metric(
        &self,
        metric_name: &str,
        min_value: f64,
    ) -> Vec<(&ObjectId, &ModelMetadata)> {
        self.models
            .iter()
            .filter(|(_, meta)| {
                meta.metrics
                    .get(metric_name)
                    .map(|&v| v >= min_value)
                    .unwrap_or(false)
            })
            .collect()
    }

    /// Get model lineage (parent chain)
    pub fn get_lineage(&self, id: &ObjectId) -> Vec<ObjectId> {
        let mut lineage = vec![*id];
        let mut current = id;

        while let Some(meta) = self.models.get(current) {
            if let Some(parent) = meta.parent_model {
                lineage.push(parent);
                current = &parent;
            } else {
                break;
            }
        }

        lineage
    }

    /// Compare two models
    pub fn compare_models(&self, id1: &ObjectId, id2: &ObjectId) -> Option<ModelComparison> {
        let meta1 = self.models.get(id1)?;
        let meta2 = self.models.get(id2)?;

        let mut metric_diffs = HashMap::new();
        for (key, &val1) in &meta1.metrics {
            if let Some(&val2) = meta2.metrics.get(key) {
                metric_diffs.insert(key.clone(), val2 - val1);
            }
        }

        Some(ModelComparison {
            model1: *id1,
            model2: *id2,
            metric_differences: metric_diffs,
            same_architecture: meta1.architecture == meta2.architecture,
            same_dataset: meta1.dataset.name == meta2.dataset.name,
        })
    }
}

impl Default for SemanticHistory {
    fn default() -> Self {
        Self::new()
    }
}

/// Model comparison result
#[derive(Debug, Clone)]
pub struct ModelComparison {
    pub model1: ObjectId,
    pub model2: ObjectId,
    pub metric_differences: HashMap<String, f64>,
    pub same_architecture: bool,
    pub same_dataset: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_model_metadata_creation() {
        let metadata = ModelMetadata::new(
            "my_model".to_string(),
            "transformer".to_string(),
            "pytorch".to_string(),
        )
        .with_metric("accuracy".to_string(), 0.95)
        .with_hyperparam("learning_rate".to_string(), serde_json::json!(0.001))
        .as_checkpoint(10);

        assert_eq!(metadata.name, "my_model");
        assert_eq!(metadata.checkpoint, Some(10));
        assert_eq!(metadata.metrics.get("accuracy"), Some(&0.95));
    }

    #[test]
    fn test_semantic_history() {
        let mut history = SemanticHistory::new();
        
        let id = ObjectId::from_bytes(b"test");
        let metadata = ModelMetadata::new(
            "test_model".to_string(),
            "cnn".to_string(),
            "tensorflow".to_string(),
        )
        .with_metric("loss".to_string(), 0.1);

        history.register_model(id, metadata);
        
        let found = history.find_by_metric("loss", 0.05);
        assert_eq!(found.len(), 1);
    }
}
