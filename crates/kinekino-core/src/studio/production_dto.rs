//! OS-neutral Studio Frame, Snapshot, Short, Batch, and Cards DTOs (`Class::Contract`).
use super::subtitles_dto::ProposalAcceptanceSummary;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotTab {
    #[default]
    RawFrame,
    Crop,
}

impl SnapshotTab {
    pub const ALL: [Self; 2] = [Self::RawFrame, Self::Crop];

    pub fn id(self) -> &'static str {
        match self {
            Self::RawFrame => "Raw",
            Self::Crop => "Crop",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::RawFrame => "원본 프레임",
            Self::Crop => "크롭 내보내기",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortTab {
    #[default]
    Manual,
    Recommend,
    Batch,
}

impl ShortTab {
    pub const ALL: [Self; 3] = [Self::Manual, Self::Recommend, Self::Batch];

    pub fn id(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Recommend => "Recommend",
            Self::Batch => "Batch",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "수동",
            Self::Recommend => "AI 추천",
            Self::Batch => "일괄",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureFrameRequest {
    pub source_path: String,
    pub source_pts_us: u64,
    pub output_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapturedFrameReceipt {
    pub output_path: String,
    pub requested_source_pts_us: u64,
    pub actual_source_pts_us: u64,
    pub width: u32,
    pub height: u32,
    pub output_bytes: u64,
    pub output_sha256: Option<String>,
    pub color_space: Option<String>,
    pub color_transfer: Option<String>,
    #[serde(default)]
    pub color_primaries: Option<String>,
    #[serde(default)]
    pub hdr_detected: bool,
    #[serde(default)]
    pub hdr_format: Option<String>,
    #[serde(default)]
    pub tone_mapping_applied: bool,
    #[serde(default)]
    pub tone_mapping_algorithm: Option<String>,
    pub subtitle_mode: String,
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PngSourceInfo {
    pub path: String,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportSnapshotRequest {
    pub source_path: String,
    pub expected_source_sha256: String,
    pub output_path: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportSnapshotReceipt {
    pub output_path: String,
    pub source_sha256: String,
    pub output_sha256: String,
    pub source_width: u32,
    pub source_height: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub output_bytes: u64,
    pub metadata_preserved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipPresetOption {
    pub preset_id: String,
    pub revision: u64,
    pub sha256: String,
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub max_duration_us: u64,
    pub has_audio: bool,
    pub engine_availability_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipCropRect {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

impl Default for ClipCropRect {
    fn default() -> Self {
        Self {
            left: 200_000,
            top: 0,
            width: 600_000,
            height: 1_000_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipProjectSummary {
    pub document_id: String,
    pub publication_revision: u64,
    pub publication_sha256: String,
    pub edit_revision: u64,
    pub segment_count: usize,
    pub start_us: u64,
    pub end_us: u64,
    pub crop: ClipCropRect,
    pub preset_id: String,
    pub cut_mode: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveClipProjectRequest {
    pub document_id: String,
    pub expected_publication_revision: u64,
    pub next_edit_revision: u64,
    pub start_us: u64,
    pub end_us: u64,
    pub crop: ClipCropRect,
    pub preset_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderShortRequest {
    pub document_id: String,
    pub publication_revision: u64,
    pub publication_sha256: String,
    pub review_artifact_only: bool,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightItem {
    pub title: String,
    pub source_refs: Vec<String>,
    pub start_us: Option<u64>,
    pub end_us: Option<u64>,
    pub time_range_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightProposalDetail {
    pub proposal_id: String,
    pub draft_revision: u64,
    pub draft_state: String,
    pub source_id: String,
    pub source_revision: u64,
    pub source_sha256: String,
    pub generated_raw: String,
    pub items: Vec<HighlightItem>,
    pub acceptance: Option<ProposalAcceptanceSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditHighlightsRequest {
    pub proposal_id: String,
    pub expected_revision: u64,
    pub highlights: Vec<(String, Vec<String>)>,
}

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardDraftItem {
    pub index: usize,
    pub card_id: String,
    pub role: String,
    pub text_kind: String,
    pub front: String,
    pub back: String,
    pub source_refs: Vec<String>,
    pub time_range_label: String,
    pub alt_text_draft: String,
    pub frame_artifact_id: Option<String>,
    pub frame_png_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardsProposalDetail {
    pub proposal_id: String,
    pub draft_revision: u64,
    pub draft_state: String,
    pub source_id: String,
    pub source_revision: u64,
    pub source_sha256: String,
    pub generated_raw: String,
    pub items: Vec<CardDraftItem>,
    pub acceptance: Option<ProposalAcceptanceSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditCardsProposalRequest {
    pub proposal_id: String,
    pub expected_revision: u64,
    pub cards: Vec<CardDraftItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardTemplateOption {
    pub template_id: String,
    pub template_version: String,
    pub template_sha256: String,
    pub width: u32,
    pub height: u32,
    pub label: String,
    pub frame_required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardProjectSummary {
    pub document_id: String,
    pub publication_revision: u64,
    pub publication_sha256: String,
    pub edit_revision: u64,
    pub caption_draft: String,
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub template_id: String,
    pub cards: Vec<CardDraftItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveCardProjectRequest {
    pub document_id: String,
    pub expected_publication_revision: u64,
    pub next_edit_revision: u64,
    pub cards: Vec<CardDraftItem>,
    pub caption_draft: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportCardReviewPngRequest {
    pub proposal_id: String,
    pub draft_revision: u64,
    pub source_id: String,
    pub source_revision: u64,
    pub source_sha256: String,
    pub output_revision: u64,
    pub position: u64,
    pub frame_path: String,
    pub frame_sha256: String,
    pub template_id: Option<String>,
    pub template_version: Option<String>,
    pub template_sha256: Option<String>,
    pub output_path: String,
    pub review_artifact_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardReviewPngReceipt {
    pub output_path: String,
    pub output_sha256: String,
    pub output_bytes: u64,
    pub state: String,
    pub quality_approved: bool,
    pub template_approved: bool,
    pub overwrite: bool,
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportCardFrameSelection {
    pub artifact_id: String,
    pub path: String,
    pub png_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportCardsJobRequest {
    pub document_id: String,
    pub publication_revision: u64,
    pub publication_sha256: String,
    pub frames: Vec<ExportCardFrameSelection>,
    pub output_directory: String,
    pub review_artifact_only: bool,
    pub idempotency_key: String,
}
