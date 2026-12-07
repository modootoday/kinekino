//! OS-neutral Studio DTOs, workspace identifiers, and status/error contracts (`Class::Contract`).
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioWorkspace {
    #[default]
    Overview,
    Subtitles,
    Subject,
    Short,
    Snapshot,
    Cards,
    Asset2d,
    Projection,
    Download,
    Models,
    Queue,
    Export,
}

impl StudioWorkspace {
    pub const ALL: [Self; 12] = [
        Self::Overview,
        Self::Subtitles,
        Self::Subject,
        Self::Short,
        Self::Snapshot,
        Self::Cards,
        Self::Asset2d,
        Self::Projection,
        Self::Download,
        Self::Models,
        Self::Queue,
        Self::Export,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Overview => "SEG",
            Self::Subtitles => "SUB",
            Self::Subject => "OBJ",
            Self::Short => "CLIP",
            Self::Snapshot => "FRAME",
            Self::Cards => "CARD",
            Self::Asset2d => "A2D",
            Self::Projection => "PROJ",
            Self::Download => "SAVE",
            Self::Models => "MODEL",
            Self::Queue => "JOB",
            Self::Export => "OUT",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "구간 감지",
            Self::Subtitles => "자막",
            Self::Subject => "피사체",
            Self::Short => "숏폼",
            Self::Snapshot => "스냅샷",
            Self::Cards => "카드뉴스",
            Self::Asset2d => "2D 에셋",
            Self::Projection => "3D 투영",
            Self::Download => "영상 저장",
            Self::Models => "모델 관리",
            Self::Queue => "작업 대기열",
            Self::Export => "내보내기",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|ws| ws.id() == id)
    }

    pub fn has_video_stage(self) -> bool {
        matches!(
            self,
            Self::Overview | Self::Subtitles | Self::Snapshot | Self::Short
        )
    }

    pub fn is_implemented(self) -> bool {
        matches!(
            self,
            Self::Overview
                | Self::Subtitles
                | Self::Subject
                | Self::Snapshot
                | Self::Short
                | Self::Cards
                | Self::Asset2d
                | Self::Projection
                | Self::Models
                | Self::Queue
                | Self::Export
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioError {
    pub code: String,
    pub message: String,
    pub remediation: Option<String>,
    pub retryable: bool,
    pub details: Option<Value>,
}

impl StudioError {
    pub fn unsupported(message: impl Into<String>) -> Self {
        Self {
            code: "unsupported".into(),
            message: message.into(),
            remediation: None,
            retryable: false,
            details: None,
        }
    }

    pub fn needs_input_losses(
        message: impl Into<String>,
        losses: &[super::subtitles_dto::SubtitleLossItem],
    ) -> Self {
        Self {
            code: "needs_input".into(),
            message: message.into(),
            remediation: None,
            retryable: false,
            details: Some(serde_json::json!({ "losses": losses })),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioCapabilities {
    pub jobs_read: bool,
    pub jobs_execution: bool,
    pub models_read: bool,
    pub models_verify: bool,
    pub models_install: bool,
    pub models_remove: bool,
    pub projects_read: bool,
    pub projects_export: bool,
    pub segment_detection: bool,
    pub subtitles_convert: bool,
    pub subtitles_ass_input: bool,
    pub subtitles_transcribe: bool,
    pub subtitles_ocr: bool,
    pub proposals_read: bool,
    pub proposals_list: bool,
    pub proposals_export_subtitles: bool,
    pub frame_capture: bool,
    #[serde(default)]
    pub frame_capture_hdr_tonemap: bool,
    pub snapshot_export: bool,
    pub clip_projects: bool,
    pub clip_sources_inspect: bool,
    pub render_short_job: bool,
    pub job_batches: bool,
    pub card_projects: bool,
    pub card_templates: bool,
    pub card_review_png: bool,
    pub export_cards_job: bool,
    pub highlight_recommend: bool,
    pub subject_segmentation: bool,
    pub subject_mask_refine: bool,
    pub asset_projects: bool,
    pub asset_build_direct: bool,
    pub asset_build_job: bool,
    pub asset2d_preview: bool,
    pub projection_packaging: bool,
    pub projection_mock_depth: bool,
    pub projection_full_3d_research: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedSegment {
    pub kind: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectSegmentsOutcome {
    pub segments: Vec<DetectedSegment>,
    pub notice: String,
}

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
