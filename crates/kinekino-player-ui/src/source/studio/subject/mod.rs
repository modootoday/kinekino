//! Studio Subject (`OBJ`) view model, tool enum, TSX, and props.
pub mod props;
pub mod views;

use kinekino_core::studio::{
    MaskReviewStateDto, PixelBoundsDto, RasterPreviewImage, SubjectMaskStroke, SubjectStrokeTool,
    SubjectViewMode,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SubjectUiTool {
    #[default]
    Pointer,
    IncludePoint,
    ExcludePoint,
    BrushAdd,
    Eraser,
    Pan,
    Zoom,
}

impl SubjectUiTool {
    pub fn as_stroke_tool(self) -> Option<SubjectStrokeTool> {
        match self {
            Self::Pointer => Some(SubjectStrokeTool::Pointer),
            Self::IncludePoint => Some(SubjectStrokeTool::IncludePoint),
            Self::ExcludePoint => Some(SubjectStrokeTool::ExcludePoint),
            Self::BrushAdd => Some(SubjectStrokeTool::BrushAdd),
            Self::Eraser => Some(SubjectStrokeTool::Eraser),
            Self::Pan | Self::Zoom => None,
        }
    }
}

pub const BUTTONS: [&str; 24] = [
    "studioSubjectViewOriginal",
    "studioSubjectViewMask",
    "studioSubjectViewComposite",
    "studioSubjectOutlineToggle",
    "studioSubjectRecompute",
    "studioSubjectToolPointer",
    "studioSubjectToolInclude",
    "studioSubjectToolExclude",
    "studioSubjectToolBrushAdd",
    "studioSubjectToolEraser",
    "studioSubjectToolPan",
    "studioSubjectToolZoom",
    "studioSubjectZoomReset",
    "studioSubjectBrowseSrc",
    "studioSubjectInspectSrc",
    "studioSubjectCaptureCurrent",
    "studioSubjectBrowseMaskOut",
    "studioSubjectAddPoint",
    "studioSubjectUndo",
    "studioSubjectClearStrokes",
    "studioSubjectConfirm",
    "studioSubjectSaveMask",
    "studioSubjectRun",
    "studioSubjectCancel",
];

#[derive(Debug, Clone, PartialEq)]
pub struct StudioSubjectView {
    pub source_path: String,
    pub source_sha256: String,
    pub source_width: u32,
    pub source_height: u32,
    pub source_pts_us: Option<u64>,
    pub output_mask_path: String,
    pub collision: bool,
    pub model: String,
    pub confirmed: bool,
    pub tool: SubjectUiTool,
    pub view_mode: SubjectViewMode,
    pub show_outline: bool,
    pub point_x_input: String,
    pub point_y_input: String,
    pub brush_radius_input: String,
    pub zoom_pct: u32,
    pub pan_x: i32,
    pub pan_y: i32,
    pub strokes: Vec<SubjectMaskStroke>,
    pub track_id: String,
    pub coverage: f64,
    pub polygon_count: usize,
    pub bounds_px: Option<PixelBoundsDto>,
    pub review_state: MaskReviewStateDto,
    pub backend: String,
    pub cost_estimate_usd: Option<f64>,
    pub has_result: bool,
    pub running: bool,
    pub preview_original: Option<RasterPreviewImage>,
    pub preview_mask: Option<RasterPreviewImage>,
    pub preview_composite: Option<RasterPreviewImage>,
    pub preview_revision: u64,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for StudioSubjectView {
    fn default() -> Self {
        Self {
            source_path: String::new(),
            source_sha256: String::new(),
            source_width: 0,
            source_height: 0,
            source_pts_us: None,
            output_mask_path: String::new(),
            collision: false,
            model: "mock/segment".into(),
            confirmed: false,
            tool: SubjectUiTool::Pointer,
            view_mode: SubjectViewMode::Composite,
            show_outline: true,
            point_x_input: "0".into(),
            point_y_input: "0".into(),
            brush_radius_input: "12".into(),
            zoom_pct: 100,
            pan_x: 0,
            pan_y: 0,
            strokes: Vec::new(),
            track_id: String::new(),
            coverage: 0.0,
            polygon_count: 0,
            bounds_px: None,
            review_state: MaskReviewStateDto::Unreviewed,
            backend: String::new(),
            cost_estimate_usd: None,
            has_result: false,
            running: false,
            preview_original: None,
            preview_mask: None,
            preview_composite: None,
            preview_revision: 0,
            notice: "원본 PNG(또는 열린 영상의 현재 프레임)를 선택하고 동의 후 피사체 분할을 실행하세요.".into(),
            notice_kind: "info",
        }
    }
}

impl StudioSubjectView {
    pub fn active_preview_image(&self) -> Option<&RasterPreviewImage> {
        match self.view_mode {
            SubjectViewMode::Original => self
                .preview_original
                .as_ref()
                .or(self.preview_composite.as_ref())
                .or(self.preview_mask.as_ref()),
            SubjectViewMode::Mask => self
                .preview_mask
                .as_ref()
                .or(self.preview_composite.as_ref())
                .or(self.preview_original.as_ref()),
            SubjectViewMode::Composite => self
                .preview_composite
                .as_ref()
                .or(self.preview_mask.as_ref())
                .or(self.preview_original.as_ref()),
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

pub fn subject_workspace() -> String {
    views::subject_workspace()
}

pub fn subject_inspector() -> String {
    views::subject_inspector()
}
