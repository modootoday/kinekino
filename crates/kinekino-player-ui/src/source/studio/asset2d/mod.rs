//! Studio Asset2d (`A2D`) view model, TSX, and props.
pub mod props;
pub mod views;

use kinekino_core::studio::{
    Asset2dLayerMetricsDto, Asset2dRecompositionDto, Asset2dViewMode, AssetAlphaModeDto,
    AssetLayerConfigDto, AssetLayerKindDto, AssetMissingFramePolicyDto, AssetOutputSelectionDto,
    AssetPivotPresetDto, AssetProjectSummary, AssetScaleDto, BuildAssetsReceiptDto,
    RasterPreviewImage,
};
use std::collections::BTreeMap;

pub const STUDIO_ASSET2D_LAYERS: usize = 4;

pub const BUTTONS: [&str; 28] = [
    "studioAsset2dViewOriginal",
    "studioAsset2dViewAlpha",
    "studioAsset2dViewComposite",
    "studioAsset2dZoomOut",
    "studioAsset2dZoomReset",
    "studioAsset2dZoomIn",
    "studioAsset2dToolHand",
    "studioAsset2dBrowseSrc",
    "studioAsset2dBrowseMask",
    "studioAsset2dPreviewBtn",
    "studioAsset2dLayerUp",
    "studioAsset2dLayerDown",
    "studioAsset2dAlphaStraight",
    "studioAsset2dAlphaPremultiplied",
    "studioAsset2dPivotCenter",
    "studioAsset2dPivotBottom",
    "studioAsset2dPivotCustom",
    "studioAsset2dTrimToggle",
    "studioAsset2dOutRgba",
    "studioAsset2dOutMask",
    "studioAsset2dOutManifest",
    "studioAsset2dAckUnreviewed",
    "studioAsset2dMissingFail",
    "studioAsset2dMissingSkip",
    "studioAsset2dProjInspect",
    "studioAsset2dProjSave",
    "studioAsset2dBuildDirect",
    "studioAsset2dBuildJob",
];

#[derive(Debug, Clone, PartialEq)]
pub struct StudioAsset2dView {
    pub source_path: String,
    pub mask_path: String,
    pub view_mode: Asset2dViewMode,
    pub hand_tool: bool,
    pub zoom_pct: u32,
    pub pan_x: i32,
    pub pan_y: i32,
    pub pan_x_input: String,
    pub pan_y_input: String,
    pub layers: Vec<AssetLayerConfigDto>,
    pub selected_layer: usize,
    pub threshold_input: String,
    pub feather_input: String,
    pub pivot_x_input: String,
    pub pivot_y_input: String,
    pub outputs: AssetOutputSelectionDto,
    pub acknowledge_unreviewed: bool,
    pub missing_policy: AssetMissingFramePolicyDto,
    pub project_id_input: String,
    pub project: Option<AssetProjectSummary>,
    pub source_width: u32,
    pub source_height: u32,
    pub layer_metrics: Vec<Asset2dLayerMetricsDto>,
    pub recomposition: Option<Asset2dRecompositionDto>,
    pub build_receipt: Option<BuildAssetsReceiptDto>,
    pub preview_image: Option<RasterPreviewImage>,
    pub preview_revision: u64,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for StudioAsset2dView {
    fn default() -> Self {
        let initial_lock = false;
        let fg = AssetLayerConfigDto {
            layer_id: "fg".into(),
            kind: AssetLayerKindDto::Foreground,
            visible: true,
            locked: initial_lock,
            trim: true,
            mask_threshold: 0.0,
            feather_radius: 0,
            scale: AssetScaleDto::default(),
            pivot_preset: AssetPivotPresetDto::Center,
            pivot_x_norm: 500_000,
            pivot_y_norm: 500_000,
            alpha_mode: AssetAlphaModeDto::Straight,
        };
        let bg = AssetLayerConfigDto {
            layer_id: "bg".into(),
            kind: AssetLayerKindDto::Background,
            visible: true,
            locked: initial_lock,
            trim: false,
            mask_threshold: 0.0,
            feather_radius: 0,
            scale: AssetScaleDto::default(),
            pivot_preset: AssetPivotPresetDto::Center,
            pivot_x_norm: 500_000,
            pivot_y_norm: 500_000,
            alpha_mode: AssetAlphaModeDto::Straight,
        };
        Self {
            source_path: String::new(),
            mask_path: String::new(),
            view_mode: Asset2dViewMode::Composite,
            hand_tool: false,
            zoom_pct: 100,
            pan_x: 0,
            pan_y: 0,
            pan_x_input: "0".into(),
            pan_y_input: "0".into(),
            layers: vec![fg, bg],
            selected_layer: 0,
            threshold_input: "0".into(),
            feather_input: "0".into(),
            pivot_x_input: "500000".into(),
            pivot_y_input: "500000".into(),
            outputs: AssetOutputSelectionDto::default(),
            acknowledge_unreviewed: false,
            missing_policy: AssetMissingFramePolicyDto::Fail,
            project_id_input: String::new(),
            project: None,
            source_width: 0,
            source_height: 0,
            layer_metrics: Vec::new(),
            recomposition: None,
            build_receipt: None,
            preview_image: None,
            preview_revision: 0,
            notice: "원본 PNG와 마스크 PNG를 지정해 2D 레이어 알파 추출 및 재합성 검증을 미리보기하세요.".into(),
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

pub fn asset2d_workspace() -> String {
    views::asset2d_workspace()
}

pub fn asset2d_inspector() -> String {
    views::asset2d_inspector()
}
