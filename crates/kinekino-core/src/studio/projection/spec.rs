//! OS-neutral Studio 2.5D/3D Projection DTOs (`Class::Contract`).
use crate::studio::subject_assets::RasterPreviewImage;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionTab {
    #[default]
    Create,
    Package,
}

impl ProjectionTab {
    pub const ALL: [Self; 2] = [Self::Create, Self::Package];

    pub fn id(self) -> &'static str {
        match self {
            Self::Create => "Create",
            Self::Package => "Package",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Create => "투영",
            Self::Package => "패키지",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionSubModeDto {
    Depth25d,
    #[default]
    ProjectionPackage,
    Full3dResearch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionViewModeDto {
    Rgb,
    Depth,
    Layers,
    #[default]
    Projection,
}

impl ProjectionViewModeDto {
    pub const ALL: [Self; 4] = [Self::Rgb, Self::Depth, Self::Layers, Self::Projection];

    pub fn id(self) -> &'static str {
        match self {
            Self::Rgb => "Rgb",
            Self::Depth => "Depth",
            Self::Layers => "Layers",
            Self::Projection => "Projection",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rgb => "RGB",
            Self::Depth => "깊이",
            Self::Layers => "레이어",
            Self::Projection => "투영",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionGeometryModeDto {
    LayeredPlanes,
    #[default]
    ConstrainedDepthMesh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionDepthKindDto {
    #[default]
    Relative,
    Metric,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProjectionAlphaModeDto {
    #[serde(rename = "OPAQUE")]
    Opaque,
    #[serde(rename = "MASK")]
    Mask,
    #[default]
    #[serde(rename = "BLEND")]
    Blend,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProjectionDepthSourceDto {
    MockEstimateDepth {
        model: String,
        depth_kind: ProjectionDepthKindDto,
    },
    DepthPng {
        path: String,
        expected_sha256: Option<String>,
        depth_kind: ProjectionDepthKindDto,
        metric_bounds_meters: Option<[f64; 2]>,
    },
    ManualPlaneOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ProjectionCameraDto {
    pub yfov_deg: f64,
    pub znear: f64,
    pub zfar: f64,
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub parallax_x: f64,
    pub parallax_y: f64,
}

impl Default for ProjectionCameraDto {
    fn default() -> Self {
        Self {
            yfov_deg: 45.0,
            znear: 0.1,
            zfar: 100.0,
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            parallax_x: 0.0,
            parallax_y: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewProjectionRequest {
    pub source_rgb_path: String,
    pub expected_source_rgb_sha256: Option<String>,
    pub source_mask_path: Option<String>,
    pub expected_source_mask_sha256: Option<String>,
    pub sub_mode: ProjectionSubModeDto,
    pub view_mode: ProjectionViewModeDto,
    pub geometry_mode: ProjectionGeometryModeDto,
    pub depth_source: ProjectionDepthSourceDto,
    pub invert_depth: bool,
    pub range_min: f64,
    pub range_max: f64,
    pub plane_count: u32,
    pub grid_step: u32,
    pub discontinuity_threshold: f64,
    pub metric_bounds_meters: Option<[f64; 2]>,
    pub camera: ProjectionCameraDto,
    pub show_hole_hatch: bool,
    pub alpha_mode: ProjectionAlphaModeDto,
    pub opacity: f64,
    pub full_3d: bool,
    pub rigging: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectionBundleFileEntry {
    pub file_name: String,
    pub role: String,
    pub planned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectionValidationRow {
    pub key: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewProjectionReceipt {
    pub width_px: u32,
    pub height_px: u32,
    pub depth_kind: ProjectionDepthKindDto,
    pub geometry_unit: String,
    pub metric_bounds_meters: Option<[f64; 2]>,
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub plane_count: u32,
    pub hole_pixel_count: u64,
    pub hole_fraction: f64,
    pub discontinuity_triangles_omitted: u64,
    pub generated_fill: bool,
    pub review_state: String,
    pub quality_approved: bool,
    pub external_viewer_roundtrip: String,
    pub full_3d_research_gate: String,
    pub preview_image: RasterPreviewImage,
    pub bundle_files: Vec<ProjectionBundleFileEntry>,
    pub validation_rows: Vec<ProjectionValidationRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageProjectionRequestDto {
    pub source_rgb_path: String,
    pub expected_source_rgb_sha256: Option<String>,
    pub source_mask_path: Option<String>,
    pub expected_source_mask_sha256: Option<String>,
    pub output_dir: String,
    pub sub_mode: ProjectionSubModeDto,
    pub geometry_mode: ProjectionGeometryModeDto,
    pub depth_source: ProjectionDepthSourceDto,
    pub invert_depth: bool,
    pub range_min: f64,
    pub range_max: f64,
    pub plane_count: u32,
    pub grid_step: u32,
    pub discontinuity_threshold: f64,
    pub metric_bounds_meters: Option<[f64; 2]>,
    pub camera: ProjectionCameraDto,
    pub alpha_mode: ProjectionAlphaModeDto,
    pub opacity: f64,
    pub source_pts_us: Option<u64>,
    pub source_rotation_deg: u16,
    pub confirmed: bool,
    pub full_3d: bool,
    pub rigging: bool,
    pub vertex_budget: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageProjectionReceiptDto {
    pub schema_version: String,
    pub output_dir: String,
    pub scene_glb_path: String,
    pub scene_glb_sha256: String,
    pub scene_glb_bytes: u64,
    pub projection_json_path: String,
    pub projection_json_sha256: String,
    pub hole_mask_path: String,
    pub hole_mask_sha256: String,
    pub emitted_files: Vec<String>,
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub plane_count: u32,
    pub hole_pixel_count: u64,
    pub hole_fraction: f64,
    pub discontinuity_triangles_omitted: u64,
    pub generated_fill: bool,
    pub geometry_unit: String,
    pub depth_kind: ProjectionDepthKindDto,
    pub review_state: String,
    pub quality_approved: bool,
    pub external_viewer_roundtrip: String,
    pub full_3d_research_gate: String,
    pub validation_rows: Vec<ProjectionValidationRow>,
}
