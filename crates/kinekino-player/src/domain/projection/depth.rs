//! Request, depth edit options, receipt, and strict local-path/research-gate validation.
use super::spec::{
    CameraInput, GlTfAlphaMode, MAX_GRID_STEP, MAX_PLANE_COUNT, MAX_PROJECTION_VERTICES,
    ProjectionGeometryMode, ProjectionSpec, ProjectionSubMode,
};
use crate::domain::{
    api_values::DecimalU64, frame_capture::is_absolute_local_path, identifiers::valid_sha256,
};
use kinekino_inference::DepthKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProjectionDepthSource {
    MockEstimateDepth {
        model: String,
        depth_kind: DepthKind,
    },
    DepthPng {
        path: String,
        #[serde(default)]
        expected_sha256: Option<String>,
        depth_kind: DepthKind,
        #[serde(default)]
        metric_bounds_meters: Option<[f64; 2]>,
    },
    /// PROJ-15: manual plane-only fallback when depth model is unavailable.
    ManualPlaneOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepthEditOptions {
    #[serde(default)]
    pub invert_depth: bool,
    #[serde(default)]
    pub range_min: f64,
    #[serde(default = "default_range_max")]
    pub range_max: f64,
    #[serde(default = "default_plane_count")]
    pub plane_count: u32,
    #[serde(default = "default_grid_step")]
    pub grid_step: u32,
    #[serde(default = "default_discontinuity_threshold")]
    pub discontinuity_threshold: f64,
    #[serde(default)]
    pub metric_bounds_meters: Option<[f64; 2]>,
}

fn default_range_max() -> f64 {
    1.0
}
fn default_plane_count() -> u32 {
    1
}
fn default_grid_step() -> u32 {
    1
}
fn default_discontinuity_threshold() -> f64 {
    0.15
}

impl Default for DepthEditOptions {
    fn default() -> Self {
        Self {
            invert_depth: false,
            range_min: 0.0,
            range_max: default_range_max(),
            plane_count: default_plane_count(),
            grid_step: default_grid_step(),
            discontinuity_threshold: default_discontinuity_threshold(),
            metric_bounds_meters: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionValidationError {
    InvalidArgument(&'static str),
    Unsupported(&'static str),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageProjectionRequest {
    pub source_rgb_path: String,
    #[serde(default)]
    pub expected_source_rgb_sha256: Option<String>,
    #[serde(default)]
    pub source_mask_path: Option<String>,
    #[serde(default)]
    pub expected_source_mask_sha256: Option<String>,
    pub output_dir: String,
    #[serde(default)]
    pub sub_mode: ProjectionSubMode,
    #[serde(default)]
    pub geometry_mode: ProjectionGeometryMode,
    pub depth_source: ProjectionDepthSource,
    #[serde(default)]
    pub depth_edit: DepthEditOptions,
    #[serde(default)]
    pub camera: CameraInput,
    #[serde(default)]
    pub alpha_mode: Option<GlTfAlphaMode>,
    #[serde(default)]
    pub opacity: Option<f64>,
    #[serde(default)]
    pub source_pts_us: Option<DecimalU64>,
    #[serde(default)]
    pub source_rotation_deg: u16,
    #[serde(default)]
    pub confirmed: bool,
    #[serde(default)]
    pub full_3d: bool,
    #[serde(default)]
    pub rigging: bool,
    #[serde(default)]
    pub vertex_budget: Option<u32>,
}

impl PackageProjectionRequest {
    pub fn validate(&self) -> Result<(), ProjectionValidationError> {
        use ProjectionValidationError::{InvalidArgument, Unsupported};
        validate_png_path(&self.source_rgb_path).map_err(InvalidArgument)?;
        if let Some(mask) = &self.source_mask_path {
            validate_png_path(mask).map_err(InvalidArgument)?;
        }
        if !is_absolute_local_path(&self.output_dir) {
            return Err(InvalidArgument(
                "Output directory must be an absolute local path",
            ));
        }
        for sha in [
            self.expected_source_rgb_sha256.as_deref(),
            self.expected_source_mask_sha256.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            if !valid_sha256(sha) {
                return Err(InvalidArgument(
                    "Expected SHA256 must be canonical lowercase hexadecimal",
                ));
            }
        }
        if !matches!(self.source_rotation_deg, 0 | 90 | 180 | 270) {
            return Err(InvalidArgument(
                "source_rotation_deg must be one of 0, 90, 180, 270",
            ));
        }
        self.camera.validate().map_err(InvalidArgument)?;
        validate_depth_edit(&self.depth_edit).map_err(InvalidArgument)?;
        validate_depth_source(&self.depth_source, &self.depth_edit).map_err(InvalidArgument)?;
        if let Some(opacity) = self.opacity
            && (!opacity.is_finite() || !(0.0..=1.0).contains(&opacity))
        {
            return Err(InvalidArgument("Opacity must be finite within 0..=1"));
        }
        if let Some(budget) = self.vertex_budget
            && (budget == 0 || budget > MAX_PROJECTION_VERTICES)
        {
            return Err(InvalidArgument(
                "vertex_budget must lie within 1..=MAX_PROJECTION_VERTICES",
            ));
        }
        if self.sub_mode == ProjectionSubMode::Full3dResearch || self.full_3d || self.rigging {
            return Err(Unsupported(
                "Full 3D mesh and rigging generation remain disabled behind the research gate",
            ));
        }
        Ok(())
    }
}

fn validate_png_path(path: &str) -> Result<(), &'static str> {
    if !is_absolute_local_path(path) || !path.to_ascii_lowercase().ends_with(".png") {
        return Err("Source and depth/mask inputs must be absolute local .png paths");
    }
    Ok(())
}

fn validate_bounds_pair(bounds: [f64; 2]) -> Result<(), &'static str> {
    if !bounds[0].is_finite()
        || !bounds[1].is_finite()
        || bounds[0] <= 0.0
        || bounds[0] > bounds[1]
        || !(bounds[0] as f32).is_finite()
        || !(bounds[1] as f32).is_finite()
        || (bounds[0] as f32) <= 0.0
    {
        return Err(
            "Metric depth bounds must be finite positive f32-representable values with min_meters <= max_meters",
        );
    }
    Ok(())
}

fn validate_depth_edit(edit: &DepthEditOptions) -> Result<(), &'static str> {
    if !edit.range_min.is_finite()
        || !edit.range_max.is_finite()
        || edit.range_min < 0.0
        || edit.range_min >= edit.range_max
        || edit.range_max > 1.0
    {
        return Err("Depth range must satisfy 0.0 <= range_min < range_max <= 1.0");
    }
    if edit.plane_count == 0 || edit.plane_count > MAX_PLANE_COUNT {
        return Err("plane_count must lie within 1..=16");
    }
    if edit.grid_step == 0 || edit.grid_step > MAX_GRID_STEP {
        return Err("grid_step must lie within 1..=256");
    }
    if !edit.discontinuity_threshold.is_finite()
        || edit.discontinuity_threshold <= 0.0
        || edit.discontinuity_threshold > 1.0
    {
        return Err("discontinuity_threshold must be finite within (0.0, 1.0]");
    }
    if let Some(bounds) = edit.metric_bounds_meters {
        validate_bounds_pair(bounds)?;
    }
    Ok(())
}

fn validate_depth_source(
    source: &ProjectionDepthSource,
    edit: &DepthEditOptions,
) -> Result<(), &'static str> {
    match source {
        ProjectionDepthSource::MockEstimateDepth { model, depth_kind } => {
            if model.trim().is_empty() || model.chars().any(char::is_whitespace) {
                return Err("Depth model identifier must be non-empty without whitespace");
            }
            if *depth_kind == DepthKind::Relative && edit.metric_bounds_meters.is_some() {
                return Err("Relative depth must not carry metric bounds in meters");
            }
        }
        ProjectionDepthSource::DepthPng {
            path,
            expected_sha256,
            depth_kind,
            metric_bounds_meters,
        } => {
            validate_png_path(path)?;
            if let Some(sha) = expected_sha256
                && !valid_sha256(sha)
            {
                return Err("Expected depth SHA256 must be canonical lowercase hexadecimal");
            }
            if let Some(bounds) = metric_bounds_meters {
                validate_bounds_pair(*bounds)?;
            }
            if *depth_kind == DepthKind::Relative
                && (metric_bounds_meters.is_some() || edit.metric_bounds_meters.is_some())
            {
                return Err("Relative depth must not carry metric bounds in meters");
            }
            if *depth_kind == DepthKind::Metric {
                if metric_bounds_meters.is_none() && edit.metric_bounds_meters.is_none() {
                    return Err("Metric depth PNG requires metric_bounds_meters");
                }
                if let (Some(src), Some(edit_bounds)) =
                    (*metric_bounds_meters, edit.metric_bounds_meters)
                    && src != edit_bounds
                {
                    return Err(
                        "Conflicting metric_bounds_meters between depth_source and depth_edit",
                    );
                }
            }
        }
        ProjectionDepthSource::ManualPlaneOnly => {
            if edit.metric_bounds_meters.is_some() {
                return Err("ManualPlaneOnly fallback does not carry metric bounds in meters");
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageProjectionReceipt {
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
    pub review_state: String,
    pub quality_approved: bool,
    pub external_viewer_roundtrip: String,
    pub full_3d_research_gate: String,
    pub spec: ProjectionSpec,
}
