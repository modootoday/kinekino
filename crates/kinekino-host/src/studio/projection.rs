//! Host Studio projection preview wrapper and non-mock projection packager.
use super::subject::PreviewRasterHost;
use kinekino_player::{
    application::{
        api::{ApiError, ErrorCode},
        projection::ProjectionPackagePort,
    },
    domain::projection::{
        CameraInput, DepthEditOptions, GlTfAlphaMode, PackageProjectionReceipt,
        PackageProjectionRequest, ProjectionDepthSource, ProjectionGeometryMode, ProjectionSubMode,
    },
    infrastructure::projection::{
        LocalProjectionPackager,
        preview::{self, ProjectionPreviewInput, ProjectionPreviewViewMode},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionPreviewView {
    Rgb,
    Depth,
    Layers,
    Projection,
}

#[derive(Debug, Clone)]
pub enum ProjectionDepthSourceHost {
    MockEstimateDepth {
        model: String,
        metric: bool,
    },
    DepthPng {
        path: String,
        expected_sha256: Option<String>,
        metric: bool,
        metric_bounds_meters: Option<[f64; 2]>,
    },
    ManualPlaneOnly,
}

#[derive(Debug, Clone)]
pub struct ProjectionPreviewHostInput {
    pub source_rgb_path: String,
    pub expected_source_rgb_sha256: Option<String>,
    pub source_mask_path: Option<String>,
    pub expected_source_mask_sha256: Option<String>,
    pub sub_mode: String,
    pub view_mode: ProjectionPreviewView,
    pub layered_planes: bool,
    pub depth_source: ProjectionDepthSourceHost,
    pub invert_depth: bool,
    pub range_min: f64,
    pub range_max: f64,
    pub plane_count: u32,
    pub grid_step: u32,
    pub discontinuity_threshold: f64,
    pub metric_bounds_meters: Option<[f64; 2]>,
    pub yfov_deg: f64,
    pub znear: f64,
    pub zfar: f64,
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub parallax_x: f64,
    pub parallax_y: f64,
    pub show_hole_hatch: bool,
    pub alpha_mode: String,
    pub opacity: f64,
    pub full_3d: bool,
    pub rigging: bool,
    pub allow_mock: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectionBundleFileHost {
    pub file_name: String,
    pub role: String,
    pub planned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectionValidationHostEntry {
    pub key: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct ProjectionPreviewHostResult {
    pub width_px: u32,
    pub height_px: u32,
    pub metric_depth: bool,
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
    pub preview: PreviewRasterHost,
    pub bundle_files: Vec<ProjectionBundleFileHost>,
    pub validation_rows: Vec<ProjectionValidationHostEntry>,
}

/// Allows `ManualPlaneOnly` and `DepthPng` locally while rejecting `MockEstimateDepth` without `--mock-inference`.
#[derive(Debug, Clone, Default)]
pub struct StudioProjectionNoMockPackager;

impl ProjectionPackagePort for StudioProjectionNoMockPackager {
    fn package(
        &self,
        request: &PackageProjectionRequest,
    ) -> Result<PackageProjectionReceipt, ApiError> {
        if matches!(
            request.depth_source,
            ProjectionDepthSource::MockEstimateDepth { .. }
        ) {
            return Err(ApiError::new(
                ErrorCode::Unsupported,
                "Mock depth estimation requires --mock-inference",
            ));
        }
        LocalProjectionPackager.package(request)
    }
}

pub fn preview_projection(
    input: &ProjectionPreviewHostInput,
) -> Result<ProjectionPreviewHostResult, ApiError> {
    let kind_from_bool = |metric: bool| {
        if metric {
            kinekino_player::infrastructure::projection::preview::depth_kind_metric()
        } else {
            kinekino_player::infrastructure::projection::preview::depth_kind_relative()
        }
    };
    let sub_mode = match input.sub_mode.as_str() {
        "depth_25d" => ProjectionSubMode::Depth25d,
        "full3d_research" => ProjectionSubMode::Full3dResearch,
        _ => ProjectionSubMode::ProjectionPackage,
    };
    let alpha_mode = match input.alpha_mode.as_str() {
        "OPAQUE" => GlTfAlphaMode::Opaque,
        "MASK" => GlTfAlphaMode::Mask,
        _ => GlTfAlphaMode::Blend,
    };
    let depth_source = match &input.depth_source {
        ProjectionDepthSourceHost::MockEstimateDepth { model, metric } => {
            ProjectionDepthSource::MockEstimateDepth {
                model: model.clone(),
                depth_kind: kind_from_bool(*metric),
            }
        }
        ProjectionDepthSourceHost::DepthPng {
            path,
            expected_sha256,
            metric,
            metric_bounds_meters,
        } => ProjectionDepthSource::DepthPng {
            path: path.clone(),
            expected_sha256: expected_sha256.clone(),
            depth_kind: kind_from_bool(*metric),
            metric_bounds_meters: *metric_bounds_meters,
        },
        ProjectionDepthSourceHost::ManualPlaneOnly => ProjectionDepthSource::ManualPlaneOnly,
    };
    let res = preview::preview_projection(&ProjectionPreviewInput {
        source_rgb_path: input.source_rgb_path.clone(),
        expected_source_rgb_sha256: input.expected_source_rgb_sha256.clone(),
        source_mask_path: input.source_mask_path.clone(),
        expected_source_mask_sha256: input.expected_source_mask_sha256.clone(),
        sub_mode,
        view_mode: match input.view_mode {
            ProjectionPreviewView::Rgb => ProjectionPreviewViewMode::Rgb,
            ProjectionPreviewView::Depth => ProjectionPreviewViewMode::Depth,
            ProjectionPreviewView::Layers => ProjectionPreviewViewMode::Layers,
            ProjectionPreviewView::Projection => ProjectionPreviewViewMode::Projection,
        },
        geometry_mode: if input.layered_planes {
            ProjectionGeometryMode::LayeredPlanes
        } else {
            ProjectionGeometryMode::ConstrainedDepthMesh
        },
        depth_source,
        depth_edit: DepthEditOptions {
            invert_depth: input.invert_depth,
            range_min: input.range_min,
            range_max: input.range_max,
            plane_count: input.plane_count,
            grid_step: input.grid_step,
            discontinuity_threshold: input.discontinuity_threshold,
            metric_bounds_meters: input.metric_bounds_meters,
        },
        camera: CameraInput {
            yfov_deg: input.yfov_deg,
            znear: input.znear,
            zfar: input.zfar,
            parallax_offset: [input.parallax_x, input.parallax_y],
            ..CameraInput::default()
        },
        yaw_deg: input.yaw_deg,
        pitch_deg: input.pitch_deg,
        show_hole_hatch: input.show_hole_hatch,
        alpha_mode,
        opacity: input.opacity,
        full_3d: input.full_3d,
        rigging: input.rigging,
        allow_mock: input.allow_mock,
    })?;

    Ok(ProjectionPreviewHostResult {
        width_px: res.width_px,
        height_px: res.height_px,
        metric_depth: res.geometry_unit == "meters",
        geometry_unit: res.geometry_unit,
        metric_bounds_meters: res.metric_bounds_meters,
        vertex_count: res.vertex_count,
        triangle_count: res.triangle_count,
        plane_count: res.plane_count,
        hole_pixel_count: res.hole_pixel_count,
        hole_fraction: res.hole_fraction,
        discontinuity_triangles_omitted: res.discontinuity_triangles_omitted,
        generated_fill: res.generated_fill,
        review_state: res.review_state,
        quality_approved: res.quality_approved,
        external_viewer_roundtrip: res.external_viewer_roundtrip,
        full_3d_research_gate: res.full_3d_research_gate,
        preview: res.preview.into(),
        bundle_files: res
            .bundle_files
            .into_iter()
            .map(|f| ProjectionBundleFileHost {
                file_name: f.file_name,
                role: f.role,
                planned: f.planned,
            })
            .collect(),
        validation_rows: res
            .validation_rows
            .into_iter()
            .map(|v| ProjectionValidationHostEntry {
                key: v.key,
                status: v.status,
                detail: v.detail,
            })
            .collect(),
    })
}
