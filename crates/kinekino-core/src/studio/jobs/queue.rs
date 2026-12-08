//! Studio job queue status filters, summaries, and detail DTOs (`Class::Contract`).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatusFilter {
    #[default]
    All,
    Running,
    NeedsInput,
    Failed,
    Completed,
}

impl JobStatusFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Running,
        Self::NeedsInput,
        Self::Failed,
        Self::Completed,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Running => "running",
            Self::NeedsInput => "needs_input",
            Self::Failed => "failed",
            Self::Completed => "completed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "전체",
            Self::Running => "실행 중",
            Self::NeedsInput => "확인 필요",
            Self::Failed => "실패",
            Self::Completed => "완료",
        }
    }

    pub fn matches(self, state_key: &str) -> bool {
        match self {
            Self::All => true,
            Self::Running => matches!(state_key, "queued" | "running" | "cancelling" | "verifying"),
            Self::NeedsInput => state_key == "needs_input",
            Self::Failed => matches!(state_key, "failed" | "interrupted"),
            Self::Completed => state_key == "completed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobSummary {
    pub job_id: String,
    pub operation: String,
    pub source_label: String,
    pub state_key: String,
    pub state_label: String,
    pub revision: u64,
    pub attempt: u64,
    pub output_path: Option<String>,
    pub cancel_requested: bool,
    pub publication_started: bool,
}

impl JobSummary {
    pub fn can_cancel(&self, execution_available: bool) -> bool {
        execution_available
            && !self.publication_started
            && !matches!(
                self.state_key.as_str(),
                "completed" | "needs_input" | "failed" | "cancelled" | "interrupted"
            )
    }

    pub fn can_retry(&self, execution_available: bool) -> bool {
        execution_available
            && !self.publication_started
            && matches!(
                self.state_key.as_str(),
                "needs_input" | "failed" | "cancelled" | "interrupted"
            )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobDetail {
    pub summary: JobSummary,
    pub source_sha256: String,
    pub source_bytes: u64,
    pub parameters_pretty: String,
    pub output_sha256: Option<String>,
    pub output_bytes: Option<u64>,
    pub failure_message: Option<String>,
    pub failure_remediation: Option<String>,
    pub retryable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobListSnapshot {
    pub capability_read: bool,
    pub capability_exec: bool,
    pub jobs: Vec<JobSummary>,
    pub has_next_page: bool,
}
