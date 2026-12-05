//! OS-neutral Studio Subject & 2D Asset DTOs (`Class::Contract`).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RasterPreviewImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaskReviewStateDto {
    #[default]
    Unreviewed,
    NeedsReview,
    Confirmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PixelPointDto {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PixelBoundsDto {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubjectViewMode {
    #[default]
    Original,
    Mask,
    Composite,
}

impl SubjectViewMode {
    pub const ALL: [Self; 3] = [Self::Original, Self::Mask, Self::Composite];

    pub fn id(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Mask => "Mask",
            Self::Composite => "Composite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "원본",
            Self::Mask => "마스크",
            Self::Composite => "합성",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubjectStrokeTool {
    #[default]
    Pointer,
    IncludePoint,
    ExcludePoint,
    BrushAdd,
    Eraser,
}

impl SubjectStrokeTool {
    pub const ALL: [Self; 5] = [
        Self::Pointer,
        Self::IncludePoint,
        Self::ExcludePoint,
        Self::BrushAdd,
        Self::Eraser,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Pointer => "Pointer",
            Self::IncludePoint => "IncludePoint",
            Self::ExcludePoint => "ExcludePoint",
            Self::BrushAdd => "BrushAdd",
            Self::Eraser => "Eraser",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pointer => "선택",
            Self::IncludePoint => "포함 점",
            Self::ExcludePoint => "제외 점",
            Self::BrushAdd => "브러시 +",
            Self::Eraser => "지우개 -",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubjectMaskStroke {
    pub tool: SubjectStrokeTool,
    pub points: Vec<PixelPointDto>,
    pub radius_px: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SegmentSubjectRequestDto {
    pub source_path: String,
    pub expected_source_sha256: Option<String>,
    pub output_mask_path: String,
    pub model: String,
    pub source_pts_us: Option<u64>,
    pub confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubjectMaskSummary {
    pub track_id: String,
    pub polygon_px: Option<Vec<PixelPointDto>>,
    pub bounds_px: Option<PixelBoundsDto>,
    pub alpha_asset_id: Option<String>,
    pub alpha_asset_path: Option<String>,
    pub review_state: MaskReviewStateDto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SegmentSubjectReceiptDto {
    pub source_path: String,
    pub source_sha256: String,
    pub output_mask_path: String,
    pub output_mask_sha256: String,
    pub output_mask_bytes: u64,
    pub width_px: u32,
    pub height_px: u32,
    pub source_pts_us: u64,
    /// Factual foreground pixel fraction in `0.0..=1.0`, never confidence.
    pub coverage: f64,
    pub subject: SubjectMaskSummary,
    pub backend: String,
    pub model: String,
    pub cost_estimate_usd: f64,
    pub preview_rgba: Option<RasterPreviewImage>,
    pub preview_mask: Option<RasterPreviewImage>,
    pub preview_composite: Option<RasterPreviewImage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefineSubjectMaskRequest {
    pub source_path: String,
    pub expected_source_sha256: Option<String>,
    pub base_mask_path: Option<String>,
    pub output_mask_path: Option<String>,
    pub strokes: Vec<SubjectMaskStroke>,
    pub view_mode: SubjectViewMode,
    pub show_outline: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubjectMaskPreviewReceipt {
    pub source_path: String,
    pub source_sha256: String,
    pub width_px: u32,
    pub height_px: u32,
    /// Factual foreground pixel fraction in `0.0..=1.0`, never confidence.
    pub coverage: f64,
    pub polygon_px: Option<Vec<PixelPointDto>>,
    pub bounds_px: Option<PixelBoundsDto>,
    pub output_mask_path: Option<String>,
    pub output_mask_sha256: Option<String>,
    pub output_mask_bytes: Option<u64>,
    pub review_state: MaskReviewStateDto,
    pub preview_original: RasterPreviewImage,
    pub preview_mask: RasterPreviewImage,
    pub preview_composite: RasterPreviewImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Asset2dViewMode {
    Original,
    Alpha,
    #[default]
    Composite,
}

impl Asset2dViewMode {
    pub const ALL: [Self; 3] = [Self::Original, Self::Alpha, Self::Composite];

    pub fn id(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Alpha => "Alpha",
            Self::Composite => "Composite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "원본",
            Self::Alpha => "알파",
            Self::Composite => "합성",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetLayerKindDto {
    #[default]
    Foreground,
    Background,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetAlphaModeDto {
    #[default]
    Straight,
    Premultiplied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetPivotPresetDto {
    #[default]
    Center,
    Bottom,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetScaleDto {
    pub numerator: u32,
    pub denominator: u32,
}

impl Default for AssetScaleDto {
    fn default() -> Self {
        Self {
            numerator: 1,
            denominator: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssetLayerConfigDto {
    pub layer_id: String,
    pub kind: AssetLayerKindDto,
    pub visible: bool,
    pub locked: bool,
    pub trim: bool,
    pub mask_threshold: f64,
    pub feather_radius: u32,
    pub scale: AssetScaleDto,
    pub pivot_preset: AssetPivotPresetDto,
    pub pivot_x_norm: u32,
    pub pivot_y_norm: u32,
    pub alpha_mode: AssetAlphaModeDto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewAsset2dRequest {
    pub source_path: String,
    pub mask_path: String,
    pub layers: Vec<AssetLayerConfigDto>,
    pub view_mode: Asset2dViewMode,
    pub verify_recomposition: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asset2dLayerMetricsDto {
    pub layer_id: String,
    pub kind: AssetLayerKindDto,
    pub visible: bool,
    pub source_bounds: PixelBoundsDto,
    pub output_width: u32,
    pub output_height: u32,
    pub source_pivot_x_px: f64,
    pub source_pivot_y_px: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset2dRecompositionDto {
    pub mode: String,
    pub scale_is_identity: bool,
    pub bounds_verified: bool,
    pub max_rgb_diff: u8,
    pub max_alpha_diff: u8,
    pub mismatched_pixel_count: u64,
    pub passed: bool,
    pub failure_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewAsset2dReceipt {
    pub source_width: u32,
    pub source_height: u32,
    pub color_space: String,
    pub preview_image: RasterPreviewImage,
    pub layer_metrics: Vec<Asset2dLayerMetricsDto>,
    pub recomposition: Option<Asset2dRecompositionDto>,
    pub quality_approved: bool,
    pub colorimetry_verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetOrderBasisDto {
    #[default]
    SingleFrame,
    DeclaredFrameOrder,
    SourceVideoClock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetMissingFramePolicyDto {
    #[default]
    Fail,
    SkipWithManifest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetProjectFrameDto {
    pub frame_id: String,
    pub available: bool,
    pub pts: Option<String>,
    pub missing_reason: Option<String>,
    pub image_artifact_id: Option<String>,
    pub mask_artifact_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssetProjectSummary {
    pub document_id: String,
    pub publication_revision: u64,
    pub publication_sha256: String,
    pub edit_revision: u64,
    pub order_basis: AssetOrderBasisDto,
    pub frames: Vec<AssetProjectFrameDto>,
    pub layers: Vec<AssetLayerConfigDto>,
    pub quality_approved: bool,
    pub source_admitted: bool,
    pub review_admitted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveAssetProjectRequest {
    pub document_id: String,
    pub expected_publication_revision: u64,
    pub next_edit_revision: u64,
    pub layers: Vec<AssetLayerConfigDto>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetOutputSelectionDto {
    pub rgba_png: bool,
    pub mask_png: bool,
    pub manifest_json: bool,
}

impl Default for AssetOutputSelectionDto {
    fn default() -> Self {
        Self {
            rgba_png: true,
            mask_png: true,
            manifest_json: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildAssetsRequestDto {
    pub document_id: String,
    pub publication_revision: u64,
    pub publication_sha256: String,
    pub missing_frames: AssetMissingFramePolicyDto,
    pub review_artifact_only: bool,
    pub outputs: AssetOutputSelectionDto,
    pub acknowledge_unreviewed_masks: Option<bool>,
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetBuildEmittedFileDto {
    pub name: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildAssetsReceiptDto {
    pub schema_version: String,
    pub artifact_id: String,
    pub output_dir: String,
    pub manifest_sha256: Option<String>,
    pub emitted_files: Vec<AssetBuildEmittedFileDto>,
    pub recompositions: Vec<Asset2dRecompositionDto>,
    pub outputs: AssetOutputSelectionDto,
    pub quality_approved: bool,
    pub colorimetry_verified: bool,
}
