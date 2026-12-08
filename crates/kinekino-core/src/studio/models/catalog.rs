//! Studio model catalog summary and file verification DTOs (`Class::Contract`).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelSummary {
    pub model_id: String,
    pub task: String,
    pub task_label: String,
    pub repo_id: String,
    pub revision: String,
    pub format: String,
    pub quantization: String,
    pub license: String,
    pub license_reference: String,
    pub runtime: String,
    pub min_runtime_version: String,
    pub file_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCatalogSnapshot {
    pub catalog_sha256: String,
    pub verification_available: bool,
    pub runtime_admitted: bool,
    pub quality_approved: bool,
    pub license_permission: String,
    pub models: Vec<ModelSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelFileStatus {
    pub path: String,
    pub state: String,
    pub expected_bytes: Option<u64>,
    pub observed_bytes: Option<u64>,
    pub expected_sha256: Option<String>,
    pub observed_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDetail {
    pub summary: ModelSummary,
    pub catalog_sha256: String,
    pub supported_languages: Vec<String>,
    pub total_declared_bytes: u64,
    pub declared_ram_bytes: Option<u64>,
    pub declared_vram_bytes: Option<u64>,
    pub files: Vec<ModelFileStatus>,
    pub integrity_status: String,
    pub runtime_admitted: bool,
    pub quality_approved: bool,
    pub license_permission: String,
}
