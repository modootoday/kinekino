//! Studio job batch execution DTOs (`Class::Contract`).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobBatchAction {
    Submit,
    Refresh,
    RetryFailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobBatchEntryView {
    pub item_id: String,
    pub operation: String,
    pub state_label: String,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobBatchSnapshot {
    pub batch_id: String,
    pub revision: u64,
    pub total: usize,
    pub states_summary: String,
    pub entries: Vec<JobBatchEntryView>,
}
