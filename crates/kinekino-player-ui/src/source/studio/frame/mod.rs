//! Studio Snapshot (`FRAME`: `RawFrame` + `Crop`) view model, TSX, and props.
pub mod props;
pub mod views;

use kinekino_core::studio::{CapturedFrameReceipt, ExportSnapshotReceipt, SnapshotTab};
use std::collections::BTreeMap;

pub const STUDIO_FRAME_CAP_ROWS: usize = 6;

pub const BUTTONS: [&str; 17] = [
    "studioFrameTabRaw",
    "studioFrameTabCrop",
    "studioFrameStepBack",
    "studioFrameStepFwd",
    "studioFrameUseNowPts",
    "studioFrameBrowseOut",
    "studioFrameCaptureRun",
    "studioFrameLockBtn",
    "studioFrameSubInclude",
    "studioFrameSendToCrop",
    "studioSnapBrowseSrc",
    "studioSnapInspectSrc",
    "studioSnapBrowseOut",
    "studioSnapPresetFull",
    "studioSnapPreset16x9",
    "studioSnapPreset9x16",
    "studioSnapExportRun",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawFrameState {
    pub pts_input: String,
    pub output_path: String,
    pub collision: bool,
    pub locked: Option<CapturedFrameReceipt>,
    pub captures: Vec<CapturedFrameReceipt>,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for RawFrameState {
    fn default() -> Self {
        Self {
            pts_input: "0".into(),
            output_path: String::new(),
            collision: false,
            locked: None,
            captures: Vec::new(),
            notice: "현재 재생 위치 또는 PTS(µs)를 지정해 새 PNG 파일로 프레임을 캡처하세요 (HDR 미지원 · overwrite: false).".into(),
            notice_kind: "info",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotCropState {
    pub source_path: String,
    pub source_sha256: String,
    pub source_width: u32,
    pub source_height: u32,
    pub source_bytes: u64,
    pub output_path: String,
    pub x_input: String,
    pub y_input: String,
    pub w_input: String,
    pub h_input: String,
    pub collision: bool,
    pub receipt: Option<ExportSnapshotReceipt>,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for SnapshotCropState {
    fn default() -> Self {
        Self {
            source_path: String::new(),
            source_sha256: String::new(),
            source_width: 0,
            source_height: 0,
            source_bytes: 0,
            output_path: String::new(),
            x_input: "0".into(),
            y_input: "0".into(),
            w_input: String::new(),
            h_input: String::new(),
            collision: false,
            receipt: None,
            notice: "원본 PNG(SHA256 고정)와 픽셀 크롭 좌표를 지정해 새 PNG로 저장하세요 (텍스트/레이어/JPG 미지원).".into(),
            notice_kind: "info",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StudioFrameView {
    pub tab: SnapshotTab,
    pub raw: RawFrameState,
    pub crop: SnapshotCropState,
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

pub fn frame_workspace() -> String {
    views::frame_workspace()
}

pub fn frame_inspector() -> String {
    views::frame_inspector()
}
