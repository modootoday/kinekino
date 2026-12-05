//! Studio Cards (`CARD`) view model, TSX, and props.
pub mod props;
pub mod views;

use kinekino_core::studio::{
    CardDraftItem, CardProjectSummary, CardReviewPngReceipt, CardTemplateOption,
    CardsProposalDetail, CorrectionProposalRow, JobDetail,
};
use std::collections::BTreeMap;

pub const STUDIO_CARDS_PROP_ROWS: usize = 12;
pub const STUDIO_CARDS_ITEMS: usize = 12;

pub const BUTTONS: [&str; 15] = [
    "studioCardsPropRefresh",
    "studioCardsAdd",
    "studioCardsDuplicate",
    "studioCardsDelete",
    "studioCardsUndo",
    "studioCardsSaveProposal",
    "studioCardsAcceptProposal",
    "studioCardsProjInspect",
    "studioCardsProjSave",
    "studioCardsBrowseFrame",
    "studioCardsInspectFrame",
    "studioCardsBrowseOut",
    "studioCardsReviewOnly",
    "studioCardsExportPng",
    "studioCardsExportBundle",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioCardsView {
    pub loaded: bool,
    pub proposals: Vec<CorrectionProposalRow>,
    pub selected_proposal: Option<usize>,
    pub proposal_detail: Option<CardsProposalDetail>,
    pub project_id_input: String,
    pub project: Option<CardProjectSummary>,
    pub deck: Vec<CardDraftItem>,
    pub selected_card: Option<usize>,
    pub undo_stack: Vec<(Vec<CardDraftItem>, Option<usize>)>,
    pub front_input: String,
    pub back_input: String,
    pub frame_path_input: String,
    pub frame_sha256: String,
    pub inspected_frames: BTreeMap<String, String>,
    pub output_path_input: String,
    pub review_artifact_only: bool,
    pub templates: Vec<CardTemplateOption>,
    pub review_receipt: Option<CardReviewPngReceipt>,
    pub bundle_job: Option<JobDetail>,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for StudioCardsView {
    fn default() -> Self {
        Self {
            loaded: false,
            proposals: Vec::new(),
            selected_proposal: None,
            proposal_detail: None,
            project_id_input: String::new(),
            project: None,
            deck: Vec::new(),
            selected_card: None,
            undo_stack: Vec::new(),
            front_input: String::new(),
            back_input: String::new(),
            frame_path_input: String::new(),
            frame_sha256: String::new(),
            inspected_frames: BTreeMap::new(),
            output_path_input: String::new(),
            review_artifact_only: false,
            templates: Vec::new(),
            review_receipt: None,
            bundle_job: None,
            notice: "카드 제안이나 저장된 카드 프로젝트를 불러와 편집하세요 (Unreviewed 유지 · overwrite: false).".into(),
            notice_kind: "info",
        }
    }
}

pub fn prop_types() -> String {
    props::prop_types()
}

pub fn insert_props(
    view: &crate::source::View,
    active: bool,
    insp_active: bool,
    out: &mut BTreeMap<String, crate::source::Prop>,
) {
    props::insert_props(view, active, insp_active, out);
}

pub fn cards_workspace() -> String {
    views::cards_workspace()
}

pub fn cards_inspector() -> String {
    views::cards_inspector()
}
