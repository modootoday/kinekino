//! Studio card proposal, project, template, and review export DTOs (`Class::Contract`).
use crate::studio::subtitles::ProposalAcceptanceSummary;
use serde::{Deserialize, Serialize};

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
