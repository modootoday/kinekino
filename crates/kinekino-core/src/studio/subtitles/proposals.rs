//! Studio subtitle correction proposal and accepted subtitle export DTOs (`Class::Contract`).
use super::convert::{SubtitleFormatKind, SubtitleLossItem};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrectionProposalRow {
    pub proposal_id: String,
    pub draft_revision: u64,
    pub draft_state: String,
    pub source_id: String,
    pub source_revision: u64,
    pub source_sha256: String,
    pub typed_item_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrectionProposalList {
    pub rows: Vec<CorrectionProposalRow>,
    pub has_next_page: bool,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrectionCueItem {
    pub cue_id: String,
    pub start_us: Option<u64>,
    pub end_us: Option<u64>,
    pub source_text: String,
    pub edited_text: String,
    pub is_document_ref: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalAcceptanceSummary {
    pub proposal_id: String,
    pub draft_revision: u64,
    pub source_id: String,
    pub source_revision: u64,
    pub source_sha256: String,
    pub output_revision: u64,
    pub automatic_application_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrectionProposalDetail {
    pub proposal_id: String,
    pub schema_version: String,
    pub draft_revision: u64,
    pub draft_state: String,
    pub is_cue_source: bool,
    pub source_id: String,
    pub source_revision: u64,
    pub source_sha256: String,
    pub generated_raw: String,
    pub import_error: Option<String>,
    pub items: Vec<CorrectionCueItem>,
    pub acceptance: Option<ProposalAcceptanceSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditProposalCuesRequest {
    pub proposal_id: String,
    pub expected_revision: u64,
    pub is_cue_source: bool,
    pub edits: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportAcceptedSubtitlesRequest {
    pub proposal_id: String,
    pub draft_revision: u64,
    pub source_id: String,
    pub source_revision: u64,
    pub source_sha256: String,
    pub output_revision: u64,
    pub output_path: String,
    pub output_format: SubtitleFormatKind,
    pub allow_loss: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportAcceptedSubtitlesReceipt {
    pub output_path: String,
    pub output_format: SubtitleFormatKind,
    pub output_sha256: String,
    pub output_bytes: u64,
    pub cue_count: usize,
    pub losses: Vec<SubtitleLossItem>,
    pub overwrite: bool,
}
