//! Local PNG projection packaging adapter (`MockBackend`, explicit `DepthPng`, `ManualPlaneOnly`).
use super::{
    glb,
    glb_validate::parse_and_validate_glb,
    png_io::{
        decode_depth_png, decode_mask_alpha, encode_gray8_png, ensure_new_output_dir,
        read_verified_png, transcode_to_rgba8_png,
    },
};
use crate::{
    application::{
        api::{ApiError, ErrorCode},
        projection::{
            ProjectionPackagePort, map_validation_error,
            mesh::{MeshBuildInput, build_projection_mesh},
        },
        segment_subject::map_inference_error,
    },
    domain::{
        api_values::DecimalU64,
        asset_generation::{AssetColor, SourceUv},
        frame_capture::MAX_FRAME_PNG_BYTES,
        projection::{
            AxesSpec, DepthSpec, GeometryUnitsSpec, GlTfAlphaMode, Handedness,
            MAX_PROJECTION_VERTICES, MaterialSpec, MatrixConvention, PackageProjectionReceipt,
            PackageProjectionRequest, ProjectionAssetRefs, ProjectionDepthSource, ProjectionSpec,
            SourceTransformsSpec, TargetValidationSpec, UvSpec,
        },
    },
    infrastructure::{content_digest, snapshot_export},
};
use kinekino_inference::{
    Consent, ConsentScope, CostGuard, DepthKind, DepthUnit,
    executor::{AiJob, DepthError, DepthFrame, estimate_depth},
    mock::MockBackend,
    settings::Budget,
};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Default)]
pub struct LocalProjectionPackager;

struct ResolvedDepth {
    normalized: Vec<f32>,
    depth_png: Option<Vec<u8>>,
    depth_sha256: Option<String>,
    kind: DepthKind,
    metric_bounds: Option<[f64; 2]>,
}

impl ProjectionPackagePort for LocalProjectionPackager {
    fn package(
        &self,
        request: &PackageProjectionRequest,
    ) -> Result<PackageProjectionReceipt, ApiError> {
        request.validate().map_err(map_validation_error)?;
        ensure_new_output_dir(&request.output_dir)?;

        let (rgb_raw_bytes, rgb_sha256) = read_verified_png(
            &request.source_rgb_path,
            request.expected_source_rgb_sha256.as_deref(),
            "Source RGB PNG",
        )?;
        let (width_px, height_px) =
            snapshot_export::inspect_static_png_with_pixel_bytes(&rgb_raw_bytes, 16)?;
        let rgba_png = transcode_to_rgba8_png(&rgb_raw_bytes, width_px, height_px)?;

        let (mask_alpha, mask_sha256, mask_png_bytes) = match &request.source_mask_path {
            Some(mask_path) => {
                let (bytes, sha) = read_verified_png(
                    mask_path,
                    request.expected_source_mask_sha256.as_deref(),
                    "Source mask PNG",
                )?;
                let alpha = decode_mask_alpha(&bytes, width_px, height_px)?;
                let mask_out = encode_gray8_png(&alpha, width_px, height_px)?;
                (Some(alpha), Some(sha), Some(mask_out))
            }
            None => (None, None, None),
        };

        let resolved_depth = resolve_depth(request, &rgb_raw_bytes, width_px, height_px)?;
        let mesh = build_projection_mesh(&MeshBuildInput {
            width_px,
            height_px,
            normalized_depth: &resolved_depth.normalized,
            mask_alpha: mask_alpha.as_deref(),
            edit: &request.depth_edit,
            geometry_mode: request.geometry_mode,
            vertex_budget: request.vertex_budget.unwrap_or(MAX_PROJECTION_VERTICES),
            metric_bounds_meters: resolved_depth.metric_bounds,
        })?;

        let hole_mask_png = encode_gray8_png(&mesh.hole_mask_gray8, width_px, height_px)?;
        let out_dir = PathBuf::from(&request.output_dir);
        let spec = build_spec(
            request,
            &resolved_depth,
            &mesh.holes,
            (width_px, height_px),
            (rgb_sha256, mask_sha256),
            &out_dir,
        );
        let glb_bytes = glb::encode_glb(&mesh, &spec, &rgba_png)?;
        parse_and_validate_glb(&glb_bytes).map_err(|e| {
            ApiError::new(ErrorCode::Internal, format!("GLB self-check failed: {e}"))
        })?;
        let proj_json = serde_json::to_vec_pretty(&spec).map_err(|_| {
            ApiError::new(ErrorCode::Internal, "Failed to serialize projection.json")
        })?;

        publish_bundle(
            &out_dir,
            &spec,
            &mesh,
            &rgba_png,
            mask_png_bytes.as_deref(),
            &hole_mask_png,
            resolved_depth.depth_png.as_deref(),
            &glb_bytes,
            &proj_json,
        )
    }
}

fn resolve_depth(
    request: &PackageProjectionRequest,
    rgb_bytes: &[u8],
    width_px: u32,
    height_px: u32,
) -> Result<ResolvedDepth, ApiError> {
    match &request.depth_source {
        ProjectionDepthSource::MockEstimateDepth { model, depth_kind } => {
            let mut backend = MockBackend::default();
            let mut guard = CostGuard::new(Budget::default());
            let mut consent = Consent::default();
            consent.grant(ConsentScope::Project, "local-projection", "estimate-depth");
            let job = AiJob {
                project: "local-projection",
                job: "estimate-depth",
                month: "local",
                model,
                confirmed: request.confirmed,
            };
            let frame = DepthFrame {
                png: rgb_bytes,
                width_px,
                height_px,
                source_pts_us: request.source_pts_us.unwrap_or(DecimalU64(0)).0,
                depth_kind: *depth_kind,
            };
            let out = estimate_depth(&mut backend, &mut guard, &consent, &job, &frame, &|| false)
                .map_err(|e| match e {
                DepthError::NeedsConfirm { reason } => ApiError::new(ErrorCode::NeedsInput, reason),
                DepthError::Failed(err) => map_inference_error(err),
            })?;
            let (_, sha) =
                content_digest::sha256(&mut Cursor::new(&out.depth_png), MAX_FRAME_PNG_BYTES)?;
            let bounds = match out.unit {
                DepthUnit::Relative => None,
                DepthUnit::Metric {
                    min_meters,
                    max_meters,
                } => {
                    if let Some(edit_bounds) = request.depth_edit.metric_bounds_meters
                        && edit_bounds != [min_meters, max_meters]
                    {
                        return Err(ApiError::new(
                            ErrorCode::InvalidArgument,
                            "depth_edit.metric_bounds_meters conflicts with estimated metric depth bounds",
                        ));
                    }
                    Some([min_meters, max_meters])
                }
            };
            Ok(ResolvedDepth {
                normalized: out.normalized_depth,
                depth_png: Some(out.depth_png),
                depth_sha256: Some(sha),
                kind: *depth_kind,
                metric_bounds: bounds,
            })
        }
        ProjectionDepthSource::DepthPng {
            path,
            expected_sha256,
            depth_kind,
            metric_bounds_meters,
        } => {
            let (bytes, sha) =
                read_verified_png(path, expected_sha256.as_deref(), "Input depth PNG")?;
            let normalized = decode_depth_png(&bytes, width_px, height_px)?;
            let bounds = if *depth_kind == DepthKind::Metric {
                Some(
                    metric_bounds_meters
                        .or(request.depth_edit.metric_bounds_meters)
                        .ok_or_else(|| {
                            ApiError::new(
                                ErrorCode::InvalidArgument,
                                "Metric depth PNG requires metric_bounds_meters",
                            )
                        })?,
                )
            } else {
                None
            };
            Ok(ResolvedDepth {
                normalized,
                depth_png: Some(bytes),
                depth_sha256: Some(sha),
                kind: *depth_kind,
                metric_bounds: bounds,
            })
        }
        ProjectionDepthSource::ManualPlaneOnly => Ok(ResolvedDepth {
            normalized: vec![0.5_f32; (width_px as usize) * (height_px as usize)],
            depth_png: None,
            depth_sha256: None,
            kind: DepthKind::Relative,
            metric_bounds: None,
        }),
    }
}

fn build_spec(
    request: &PackageProjectionRequest,
    depth: &ResolvedDepth,
    holes: &crate::domain::projection::HoleReport,
    dims: (u32, u32),
    shas: (String, Option<String>),
    out_dir: &Path,
) -> ProjectionSpec {
    let (w, h) = dims;
    let alpha_mode = request.alpha_mode.unwrap_or(GlTfAlphaMode::Blend);
    let geometry_unit = match depth.kind {
        DepthKind::Relative => "normalized_scene_units",
        DepthKind::Metric => "meters",
    };
    ProjectionSpec {
        schema_version: "kinekino-projection/1".into(),
        sub_mode: request.sub_mode,
        geometry_mode: request.geometry_mode,
        matrix_convention: MatrixConvention::ColumnMajor,
        handedness: Handedness::RightHanded,
        axes: AxesSpec::default(),
        units: GeometryUnitsSpec {
            geometry_unit: geometry_unit.into(),
            depth_kind: depth.kind,
        },
        camera: request.camera.to_spec(w, h),
        uv: UvSpec {
            origin: "top_left".into(),
            u_range: [0.0, 1.0],
            v_range: [0.0, 1.0],
            preserve_aspect: true,
            source_uv: SourceUv {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
                denominator_x: w,
                denominator_y: h,
            },
        },
        material: MaterialSpec {
            alpha_mode,
            alpha_cutoff: (alpha_mode == GlTfAlphaMode::Mask).then_some(0.5),
            base_color_space: AssetColor::Srgb,
            opacity: request.opacity.unwrap_or(1.0),
        },
        depth: DepthSpec {
            kind: depth.kind,
            invert_depth: request.depth_edit.invert_depth,
            range_min: request.depth_edit.range_min,
            range_max: request.depth_edit.range_max,
            plane_count: request.depth_edit.plane_count,
            grid_step: request.depth_edit.grid_step,
            discontinuity_threshold: request.depth_edit.discontinuity_threshold,
            metric_bounds_meters: depth.metric_bounds,
        },
        source_transforms: SourceTransformsSpec {
            source_pts_us: request.source_pts_us.unwrap_or(DecimalU64(0)),
            source_rotation_deg: request.source_rotation_deg,
            width_px: w,
            height_px: h,
            source_sha256: shas.0,
            mask_sha256: shas.1.clone(),
            depth_sha256: depth.depth_sha256.clone(),
            review_state: "unreviewed".into(),
        },
        holes: holes.clone(),
        target_validation: TargetValidationSpec {
            glb_structural_verified: true,
            external_viewer_roundtrip: "unverified".into(),
            quality_approved: false,
            full_3d_research_gate: "disabled".into(),
        },
        assets: ProjectionAssetRefs {
            rgb_png: out_dir.join("rgb.png").to_string_lossy().into_owned(),
            mask_png: shas
                .1
                .as_ref()
                .map(|_| out_dir.join("mask.png").to_string_lossy().into_owned()),
            depth_png: depth
                .depth_png
                .as_ref()
                .map(|_| out_dir.join("depth.png").to_string_lossy().into_owned()),
            hole_mask_png: out_dir.join("hole_mask.png").to_string_lossy().into_owned(),
            scene_glb: out_dir.join("scene.glb").to_string_lossy().into_owned(),
            projection_json: out_dir
                .join("projection.json")
                .to_string_lossy()
                .into_owned(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn publish_bundle(
    out_dir: &Path,
    spec: &ProjectionSpec,
    mesh: &crate::application::projection::mesh::PreparedProjectionMesh,
    rgba_png: &[u8],
    mask_png: Option<&[u8]>,
    hole_mask_png: &[u8],
    depth_png: Option<&[u8]>,
    glb_bytes: &[u8],
    proj_json: &[u8],
) -> Result<PackageProjectionReceipt, ApiError> {
    std::fs::create_dir(out_dir).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            ApiError::new(
                ErrorCode::RevisionConflict,
                "Output directory already exists; choose a new directory",
            )
        } else {
            kinekino_core::file_publication::io_error(e)
        }
    })?;

    kinekino_core::file_publication::publish(&spec.assets.rgb_png, rgba_png)?;
    kinekino_core::file_publication::publish(&spec.assets.hole_mask_png, hole_mask_png)?;
    let mut emitted_files = vec![
        spec.assets.rgb_png.clone(),
        spec.assets.hole_mask_png.clone(),
    ];
    if let (Some(path), Some(bytes)) = (&spec.assets.mask_png, mask_png) {
        kinekino_core::file_publication::publish(path, bytes)?;
        emitted_files.push(path.clone());
    }
    if let (Some(path), Some(bytes)) = (&spec.assets.depth_png, depth_png) {
        kinekino_core::file_publication::publish(path, bytes)?;
        emitted_files.push(path.clone());
    }
    kinekino_core::file_publication::publish(&spec.assets.scene_glb, glb_bytes)?;
    kinekino_core::file_publication::publish(&spec.assets.projection_json, proj_json)?;
    emitted_files.push(spec.assets.scene_glb.clone());
    emitted_files.push(spec.assets.projection_json.clone());

    let (scene_glb_bytes, scene_glb_sha256) =
        content_digest::sha256(&mut Cursor::new(glb_bytes), MAX_FRAME_PNG_BYTES)?;
    let (_, projection_json_sha256) =
        content_digest::sha256(&mut Cursor::new(proj_json), MAX_FRAME_PNG_BYTES)?;
    let (_, hole_mask_sha256) =
        content_digest::sha256(&mut Cursor::new(hole_mask_png), MAX_FRAME_PNG_BYTES)?;

    Ok(PackageProjectionReceipt {
        schema_version: "projection-package-receipt/1".into(),
        output_dir: out_dir.to_string_lossy().into_owned(),
        scene_glb_path: spec.assets.scene_glb.clone(),
        scene_glb_sha256,
        scene_glb_bytes,
        projection_json_path: spec.assets.projection_json.clone(),
        projection_json_sha256,
        hole_mask_path: spec.assets.hole_mask_png.clone(),
        hole_mask_sha256,
        emitted_files,
        vertex_count: mesh.total_vertices,
        triangle_count: mesh.total_triangles,
        plane_count: mesh.planes.len() as u32,
        review_state: "unreviewed".into(),
        quality_approved: false,
        external_viewer_roundtrip: "unverified".into(),
        full_3d_research_gate: "disabled".into(),
        spec: spec.clone(),
    })
}
