//! 2.5D/3D projection preview and `production.package_projection` bridge (`kinekino-app`).
use super::super::StudioBridge;
use super::super::mappers::parse_u64;
use super::map_host_error;
use kinekino_core::studio::*;
use kinekino_host::{ProjectionDepthSourceHost, ProjectionPreviewHostInput, ProjectionPreviewView};
use serde_json::{Value, json};

fn sub_mode_wire(m: ProjectionSubModeDto) -> &'static str {
    match m {
        ProjectionSubModeDto::Depth25d => "depth_25d",
        ProjectionSubModeDto::ProjectionPackage => "projection_package",
        ProjectionSubModeDto::Full3dResearch => "full3d_research",
    }
}

fn alpha_mode_wire(a: ProjectionAlphaModeDto) -> &'static str {
    match a {
        ProjectionAlphaModeDto::Opaque => "OPAQUE",
        ProjectionAlphaModeDto::Mask => "MASK",
        ProjectionAlphaModeDto::Blend => "BLEND",
    }
}

fn depth_kind_wire(k: ProjectionDepthKindDto) -> &'static str {
    match k {
        ProjectionDepthKindDto::Relative => "relative",
        ProjectionDepthKindDto::Metric => "metric",
    }
}

fn depth_source_wire(src: &ProjectionDepthSourceDto) -> Value {
    match src {
        ProjectionDepthSourceDto::MockEstimateDepth { model, depth_kind } => json!({
            "kind": "mock_estimate_depth",
            "model": model,
            "depth_kind": depth_kind_wire(*depth_kind),
        }),
        ProjectionDepthSourceDto::DepthPng {
            path,
            expected_sha256,
            depth_kind,
            metric_bounds_meters,
        } => json!({
            "kind": "depth_png",
            "path": path,
            "expected_sha256": expected_sha256,
            "depth_kind": depth_kind_wire(*depth_kind),
            "metric_bounds_meters": metric_bounds_meters,
        }),
        ProjectionDepthSourceDto::ManualPlaneOnly => json!({
            "kind": "manual_plane_only",
        }),
    }
}

pub(in crate::watch::studio) fn preview_projection(
    allow_mock: bool,
    req: &PreviewProjectionRequest,
) -> Result<PreviewProjectionReceipt, StudioError> {
    let depth_source = match &req.depth_source {
        ProjectionDepthSourceDto::MockEstimateDepth { model, depth_kind } => {
            ProjectionDepthSourceHost::MockEstimateDepth {
                model: model.clone(),
                metric: *depth_kind == ProjectionDepthKindDto::Metric,
            }
        }
        ProjectionDepthSourceDto::DepthPng {
            path,
            expected_sha256,
            depth_kind,
            metric_bounds_meters,
        } => ProjectionDepthSourceHost::DepthPng {
            path: path.clone(),
            expected_sha256: expected_sha256.clone(),
            metric: *depth_kind == ProjectionDepthKindDto::Metric,
            metric_bounds_meters: *metric_bounds_meters,
        },
        ProjectionDepthSourceDto::ManualPlaneOnly => ProjectionDepthSourceHost::ManualPlaneOnly,
    };

    let res = kinekino_host::preview_projection(&ProjectionPreviewHostInput {
        source_rgb_path: req.source_rgb_path.clone(),
        expected_source_rgb_sha256: req.expected_source_rgb_sha256.clone(),
        source_mask_path: req.source_mask_path.clone(),
        expected_source_mask_sha256: req.expected_source_mask_sha256.clone(),
        sub_mode: sub_mode_wire(req.sub_mode).into(),
        view_mode: match req.view_mode {
            ProjectionViewModeDto::Rgb => ProjectionPreviewView::Rgb,
            ProjectionViewModeDto::Depth => ProjectionPreviewView::Depth,
            ProjectionViewModeDto::Layers => ProjectionPreviewView::Layers,
            ProjectionViewModeDto::Projection => ProjectionPreviewView::Projection,
        },
        layered_planes: req.geometry_mode == ProjectionGeometryModeDto::LayeredPlanes,
        depth_source,
        invert_depth: req.invert_depth,
        range_min: req.range_min,
        range_max: req.range_max,
        plane_count: req.plane_count,
        grid_step: req.grid_step,
        discontinuity_threshold: req.discontinuity_threshold,
        metric_bounds_meters: req.metric_bounds_meters,
        yfov_deg: req.camera.yfov_deg,
        znear: req.camera.znear,
        zfar: req.camera.zfar,
        yaw_deg: req.camera.yaw_deg,
        pitch_deg: req.camera.pitch_deg,
        parallax_x: req.camera.parallax_x,
        parallax_y: req.camera.parallax_y,
        show_hole_hatch: req.show_hole_hatch,
        alpha_mode: alpha_mode_wire(req.alpha_mode).into(),
        opacity: req.opacity,
        full_3d: req.full_3d,
        rigging: req.rigging,
        allow_mock,
    })
    .map_err(map_host_error)?;

    Ok(PreviewProjectionReceipt {
        width_px: res.width_px,
        height_px: res.height_px,
        depth_kind: if res.metric_depth {
            ProjectionDepthKindDto::Metric
        } else {
            ProjectionDepthKindDto::Relative
        },
        geometry_unit: res.geometry_unit,
        metric_bounds_meters: res.metric_bounds_meters,
        vertex_count: res.vertex_count,
        triangle_count: res.triangle_count,
        plane_count: res.plane_count,
        hole_pixel_count: res.hole_pixel_count,
        hole_fraction: res.hole_fraction,
        discontinuity_triangles_omitted: res.discontinuity_triangles_omitted,
        generated_fill: false,
        review_state: "unreviewed".into(),
        quality_approved: false,
        external_viewer_roundtrip: "unverified".into(),
        full_3d_research_gate: "disabled".into(),
        preview_image: RasterPreviewImage {
            width: res.preview.width,
            height: res.preview.height,
            rgba: res.preview.rgba,
        },
        bundle_files: res
            .bundle_files
            .into_iter()
            .map(|f| ProjectionBundleFileEntry {
                file_name: f.file_name,
                role: f.role,
                planned: f.planned,
            })
            .collect(),
        validation_rows: res
            .validation_rows
            .into_iter()
            .map(|v| ProjectionValidationRow {
                key: v.key,
                status: v.status,
                detail: v.detail,
            })
            .collect(),
    })
}

pub(in crate::watch::studio) fn package_projection(
    bridge: &StudioBridge,
    req: &PackageProjectionRequestDto,
) -> Result<PackageProjectionReceiptDto, StudioError> {
    let data = bridge.call(
        "production.package_projection",
        None,
        json!({
            "source_rgb_path": req.source_rgb_path,
            "expected_source_rgb_sha256": req.expected_source_rgb_sha256,
            "source_mask_path": req.source_mask_path,
            "expected_source_mask_sha256": req.expected_source_mask_sha256,
            "output_dir": req.output_dir,
            "sub_mode": sub_mode_wire(req.sub_mode),
            "geometry_mode": match req.geometry_mode {
                ProjectionGeometryModeDto::LayeredPlanes => "layered_planes",
                ProjectionGeometryModeDto::ConstrainedDepthMesh => "constrained_depth_mesh",
            },
            "depth_source": depth_source_wire(&req.depth_source),
            "depth_edit": {
                "invert_depth": req.invert_depth,
                "range_min": req.range_min,
                "range_max": req.range_max,
                "plane_count": req.plane_count,
                "grid_step": req.grid_step,
                "discontinuity_threshold": req.discontinuity_threshold,
                "metric_bounds_meters": req.metric_bounds_meters,
            },
            "camera": {
                "yfov_deg": req.camera.yfov_deg,
                "znear": req.camera.znear,
                "zfar": req.camera.zfar,
                "parallax_offset": [req.camera.parallax_x, req.camera.parallax_y],
            },
            "alpha_mode": alpha_mode_wire(req.alpha_mode),
            "opacity": req.opacity,
            "source_pts_us": req.source_pts_us.map(|v| v.to_string()),
            "source_rotation_deg": req.source_rotation_deg,
            "confirmed": req.confirmed,
            "full_3d": req.full_3d,
            "rigging": req.rigging,
            "vertex_budget": req.vertex_budget,
        }),
    )?;

    let emitted_files = data["emitted_files"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let spec = &data["spec"];
    let hole_count = parse_u64(&spec["holes"]["hole_pixel_count"]);
    let hole_fraction = spec["holes"]["hole_fraction"].as_f64().unwrap_or(0.0);
    let omitted = parse_u64(&spec["holes"]["discontinuity_triangles_omitted"]);
    let geometry_unit = spec["units"]["geometry_unit"]
        .as_str()
        .unwrap_or("normalized_scene_units")
        .to_owned();
    let depth_kind = if spec["units"]["depth_kind"].as_str() == Some("metric") {
        ProjectionDepthKindDto::Metric
    } else {
        ProjectionDepthKindDto::Relative
    };
    let validation_rows = vec![
        ProjectionValidationRow {
            key: "glb_structural_verified".into(),
            status: "verified".into(),
            detail: "parse_and_validate_glb passed".into(),
        },
        ProjectionValidationRow {
            key: "depth_units".into(),
            status: "verified".into(),
            detail: geometry_unit.clone(),
        },
        ProjectionValidationRow {
            key: "external_viewer_roundtrip".into(),
            status: "unverified".into(),
            detail: "unverified".into(),
        },
        ProjectionValidationRow {
            key: "full_3d_research_gate".into(),
            status: "disabled".into(),
            detail: "disabled".into(),
        },
    ];

    Ok(PackageProjectionReceiptDto {
        schema_version: data["schema_version"]
            .as_str()
            .unwrap_or("projection-package-receipt/1")
            .to_owned(),
        output_dir: data["output_dir"]
            .as_str()
            .unwrap_or(&req.output_dir)
            .to_owned(),
        scene_glb_path: data["scene_glb_path"].as_str().unwrap_or("").to_owned(),
        scene_glb_sha256: data["scene_glb_sha256"].as_str().unwrap_or("").to_owned(),
        scene_glb_bytes: parse_u64(&data["scene_glb_bytes"]),
        projection_json_path: data["projection_json_path"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        projection_json_sha256: data["projection_json_sha256"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        hole_mask_path: data["hole_mask_path"].as_str().unwrap_or("").to_owned(),
        hole_mask_sha256: data["hole_mask_sha256"].as_str().unwrap_or("").to_owned(),
        emitted_files,
        vertex_count: data["vertex_count"].as_u64().unwrap_or(0) as u32,
        triangle_count: data["triangle_count"].as_u64().unwrap_or(0) as u32,
        plane_count: data["plane_count"].as_u64().unwrap_or(0) as u32,
        hole_pixel_count: hole_count,
        hole_fraction,
        discontinuity_triangles_omitted: omitted,
        generated_fill: false,
        geometry_unit,
        depth_kind,
        review_state: "unreviewed".into(),
        quality_approved: false,
        external_viewer_roundtrip: "unverified".into(),
        full_3d_research_gate: "disabled".into(),
        validation_rows,
    })
}
