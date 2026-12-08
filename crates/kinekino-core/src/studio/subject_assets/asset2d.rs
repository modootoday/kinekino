//! Studio 2D layer asset pipeline and build DTOs (`Class::Contract`).
use super::subject::{PixelBoundsDto, RasterPreviewImage};
use serde::{Deserialize, Serialize};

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
