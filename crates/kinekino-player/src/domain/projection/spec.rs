//! Domain value objects and metadata specification (`ProjectionSpec`) for 2.5D/3D projection packaging.
use crate::domain::{
    api_values::DecimalU64,
    asset_generation::{AssetColor, SourceUv},
};
use kinekino_inference::DepthKind;
use serde::{Deserialize, Serialize};

pub const MAX_PROJECTION_VERTICES: u32 = 65_536;
pub const MAX_GRID_STEP: u32 = 256;
pub const MAX_PLANE_COUNT: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionSubMode {
    Depth25d,
    #[default]
    ProjectionPackage,
    Full3dResearch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionGeometryMode {
    LayeredPlanes,
    #[default]
    ConstrainedDepthMesh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatrixConvention {
    ColumnMajor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Handedness {
    RightHanded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AxesSpec {
    pub up: String,
    pub forward: String,
    pub right: String,
}

impl Default for AxesSpec {
    fn default() -> Self {
        Self {
            up: "+Y".into(),
            forward: "-Z".into(),
            right: "+X".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryUnitsSpec {
    pub geometry_unit: String,
    pub depth_kind: DepthKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraInput {
    #[serde(default = "default_yfov_deg")]
    pub yfov_deg: f64,
    #[serde(default = "default_znear")]
    pub znear: f64,
    #[serde(default = "default_zfar")]
    pub zfar: f64,
    #[serde(default = "default_translation")]
    pub pose_translation: [f64; 3],
    #[serde(default = "default_rotation")]
    pub pose_rotation_xyzw: [f64; 4],
    #[serde(default)]
    pub parallax_offset: [f64; 2],
}

fn default_yfov_deg() -> f64 {
    45.0
}
fn default_znear() -> f64 {
    0.1
}
fn default_zfar() -> f64 {
    100.0
}
fn default_translation() -> [f64; 3] {
    [0.0, 0.0, 2.0]
}
fn default_rotation() -> [f64; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

impl Default for CameraInput {
    fn default() -> Self {
        Self {
            yfov_deg: default_yfov_deg(),
            znear: default_znear(),
            zfar: default_zfar(),
            pose_translation: default_translation(),
            pose_rotation_xyzw: default_rotation(),
            parallax_offset: [0.0, 0.0],
        }
    }
}

impl CameraInput {
    pub fn validate(&self) -> Result<(), &'static str> {
        let all_finite = self.yfov_deg.is_finite()
            && self.znear.is_finite()
            && self.zfar.is_finite()
            && self.pose_translation.iter().all(|v| v.is_finite())
            && self.pose_rotation_xyzw.iter().all(|v| v.is_finite())
            && self.parallax_offset.iter().all(|v| v.is_finite());
        if !all_finite {
            return Err("Camera parameters must be finite numbers");
        }
        if self.yfov_deg <= 0.0 || self.yfov_deg >= 180.0 {
            return Err("Camera yfov_deg must lie strictly within (0, 180)");
        }
        if self.znear <= 0.0 || self.znear >= self.zfar {
            return Err("Camera requires 0 < znear < zfar");
        }
        let norm_sq: f64 = self.pose_rotation_xyzw.iter().map(|v| v * v).sum();
        if norm_sq <= 1e-12 {
            return Err("Camera pose_rotation_xyzw must be non-zero");
        }
        Ok(())
    }

    pub fn to_spec(&self, width_px: u32, height_px: u32) -> CameraSpec {
        let norm = self
            .pose_rotation_xyzw
            .iter()
            .map(|v| v * v)
            .sum::<f64>()
            .sqrt();
        let rot = self.pose_rotation_xyzw.map(|v| v / norm);
        CameraSpec {
            yfov_rad: self.yfov_deg.to_radians(),
            aspect_ratio: f64::from(width_px) / f64::from(height_px.max(1)),
            znear: self.znear,
            zfar: self.zfar,
            pose_translation: self.pose_translation,
            pose_rotation_xyzw: rot,
            parallax_offset: self.parallax_offset,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraSpec {
    pub yfov_rad: f64,
    pub aspect_ratio: f64,
    pub znear: f64,
    pub zfar: f64,
    pub pose_translation: [f64; 3],
    pub pose_rotation_xyzw: [f64; 4],
    pub parallax_offset: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UvSpec {
    pub origin: String,
    pub u_range: [f64; 2],
    pub v_range: [f64; 2],
    pub preserve_aspect: bool,
    pub source_uv: SourceUv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GlTfAlphaMode {
    #[serde(rename = "OPAQUE")]
    Opaque,
    #[serde(rename = "MASK")]
    Mask,
    #[default]
    #[serde(rename = "BLEND")]
    Blend,
}

impl GlTfAlphaMode {
    pub fn as_gltf_str(self) -> &'static str {
        match self {
            Self::Opaque => "OPAQUE",
            Self::Mask => "MASK",
            Self::Blend => "BLEND",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialSpec {
    pub alpha_mode: GlTfAlphaMode,
    pub alpha_cutoff: Option<f64>,
    pub base_color_space: AssetColor,
    pub opacity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepthSpec {
    pub kind: DepthKind,
    pub invert_depth: bool,
    pub range_min: f64,
    pub range_max: f64,
    pub plane_count: u32,
    pub grid_step: u32,
    pub discontinuity_threshold: f64,
    pub metric_bounds_meters: Option<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceTransformsSpec {
    pub source_pts_us: DecimalU64,
    pub source_rotation_deg: u16,
    pub width_px: u32,
    pub height_px: u32,
    pub source_sha256: String,
    pub mask_sha256: Option<String>,
    pub depth_sha256: Option<String>,
    pub review_state: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoleReport {
    pub hole_pixel_count: u64,
    pub hole_fraction: f64,
    pub discontinuity_triangles_omitted: u64,
    pub origin: String,
    pub generated_fill: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetValidationSpec {
    pub glb_structural_verified: bool,
    pub external_viewer_roundtrip: String,
    pub quality_approved: bool,
    pub full_3d_research_gate: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectionAssetRefs {
    pub rgb_png: String,
    pub mask_png: Option<String>,
    pub depth_png: Option<String>,
    pub hole_mask_png: String,
    pub scene_glb: String,
    pub projection_json: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectionSpec {
    pub schema_version: String,
    pub sub_mode: ProjectionSubMode,
    pub geometry_mode: ProjectionGeometryMode,
    pub matrix_convention: MatrixConvention,
    pub handedness: Handedness,
    pub axes: AxesSpec,
    pub units: GeometryUnitsSpec,
    pub camera: CameraSpec,
    pub uv: UvSpec,
    pub material: MaterialSpec,
    pub depth: DepthSpec,
    pub source_transforms: SourceTransformsSpec,
    pub holes: HoleReport,
    pub target_validation: TargetValidationSpec,
    pub assets: ProjectionAssetRefs,
}
