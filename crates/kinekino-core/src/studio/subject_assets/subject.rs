//! Studio subject segmentation and mask refinement DTOs (`Class::Contract`).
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
