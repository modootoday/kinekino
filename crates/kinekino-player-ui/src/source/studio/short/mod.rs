//! Studio Short (`CLIP`: `Manual`, `Recommend`, `Batch`) view model, TSX, and props.
pub mod props;
pub mod views_manual;
pub mod views_rec_batch;

use kinekino_core::studio::{
    ClipPresetOption, ClipProjectSummary, CorrectionProposalRow, HighlightProposalDetail,
    JobBatchSnapshot, JobDetail, ShortTab,
};
use std::collections::BTreeMap;

pub const STUDIO_SHORT_PRESETS: usize = 4;
pub const STUDIO_SHORT_REC_ROWS: usize = 12;
pub const STUDIO_SHORT_REC_ITEMS: usize = 12;
pub const STUDIO_SHORT_BATCH_ROWS: usize = 8;

pub const BUTTONS: [&str; 17] = [
    "studioShortTabManual",
    "studioShortTabRecommend",
    "studioShortTabBatch",
    "studioShortProjInspect",
    "studioShortProjSave",
    "studioShortReviewOnly",
    "studioShortRenderRun",
    "studioShortTrackDisabled",
    "studioShortRecRefresh",
    "studioShortRecSaveDraft",
    "studioShortRecAccept",
    "studioShortRecApply",
    "studioShortRecRegenDisabled",
    "studioShortBatchInspect",
    "studioShortBatchSubmit",
    "studioShortBatchRefresh",
    "studioShortBatchRetry",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortManualState {
    pub project_id_input: String,
    pub start_input: String,
    pub end_input: String,
    pub crop_x_input: String,
    pub crop_y_input: String,
    pub crop_w_input: String,
    pub crop_h_input: String,
    pub selected_preset_id: String,
    pub project: Option<ClipProjectSummary>,
    pub render_review_only: bool,
    pub rendered_job: Option<JobDetail>,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for ShortManualState {
    fn default() -> Self {
        Self {
            project_id_input: String::new(),
            start_input: "0".into(),
            end_input: "10000000".into(),
            crop_x_input: "200000".into(),
            crop_y_input: "0".into(),
            crop_w_input: "600000".into(),
            crop_h_input: "1000000".into(),
            selected_preset_id: "clip.portrait-1080p30-aac".into(),
            project: None,
            render_review_only: false,
            rendered_job: None,
            notice: "숏폼 프로젝트 ID를 조회해 구간·크롭·프리셋을 편집하세요 (피사체 추적 미지원 · 60초 이하 단일 구간).".into(),
            notice_kind: "info",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortRecommendState {
    pub loaded: bool,
    pub rows: Vec<CorrectionProposalRow>,
    pub selected_row: Option<usize>,
    pub detail: Option<HighlightProposalDetail>,
    pub selected_item: Option<usize>,
    pub title_input: String,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for ShortRecommendState {
    fn default() -> Self {
        Self {
            loaded: false,
            rows: Vec::new(),
            selected_row: None,
            detail: None,
            selected_item: None,
            title_input: String::new(),
            notice: "하이라이트 제안 목록을 조회해 근거 큐와 제목 초안을 검토하세요 (AI 자동 생성 미지원 · Unreviewed 유지).".into(),
            notice_kind: "info",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortBatchState {
    pub batch_id_input: String,
    pub snapshot: Option<JobBatchSnapshot>,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for ShortBatchState {
    fn default() -> Self {
        Self {
            batch_id_input: String::new(),
            snapshot: None,
            notice: "일괄 작업 ID를 조회하세요 (실행 호스트 --job-endpoint 연결 시 제출/새로고침/실패 재시도 가능).".into(),
            notice_kind: "info",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StudioShortView {
    pub tab: ShortTab,
    pub presets: Vec<ClipPresetOption>,
    pub presets_loaded: bool,
    pub manual: ShortManualState,
    pub recommend: ShortRecommendState,
    pub batch: ShortBatchState,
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

pub fn short_workspace() -> String {
    views_manual::short_workspace()
}

pub fn short_inspector() -> String {
    views_manual::short_inspector()
}
