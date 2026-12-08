//! Studio short-form clip presets, projects, render requests, and highlight DTOs (`Class::Contract`).
use crate::studio::subtitles::ProposalAcceptanceSummary;
use serde::{Deserialize, Serialize};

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
