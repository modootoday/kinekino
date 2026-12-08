//! Project inspection and export DTOs (`Class::Contract`).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectExportSummary {
    pub project_id: String,
    pub title: String,
    pub revision: u64,
    pub revision_sha256: String,
    pub proposal_count: usize,
    pub watching_label: Option<String>,
    pub watching_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportProjectRequest {
    pub project_id: String,
    pub revision: u64,
    pub output_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportProjectReceipt {
    pub project_id: String,
    pub revision: u64,
    pub revision_sha256: String,
    pub output_path: String,
    pub output_sha256: String,
    pub output_bytes: u64,
    pub collision_policy: String,
    pub overwrite: bool,
}
