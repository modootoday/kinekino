//! Pure-Rust side-effect-free 2.5D/3D projection preview and validation helper.
use super::png_io::{decode_depth_png, decode_mask_alpha, read_verified_png};
use crate::{
    application::{
        api::{ApiError, ErrorCode},
        projection::{
            map_validation_error,
            mesh::{MeshBuildInput, PreparedProjectionMesh, build_projection_mesh},
        },
        segment_subject::map_inference_error,
    },
    domain::projection::{
        CameraInput, DepthEditOptions, GlTfAlphaMode, MAX_PROJECTION_VERTICES,
        PackageProjectionRequest, ProjectionDepthSource, ProjectionGeometryMode, ProjectionSubMode,
    },
    infrastructure::{
        segment_subject::refine::{PreviewRaster, downsample_rgba},
        snapshot_export,
    },
};
use kinekino_inference::{
    Consent, ConsentScope, CostGuard, DepthKind, DepthUnit,
    executor::{AiJob, DepthError, DepthFrame, estimate_depth},
    mock::MockBackend,
    settings::Budget,
};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionPreviewViewMode {
    Rgb,
    Depth,
    Layers,
    Projection,
}

pub fn depth_kind_relative() -> DepthKind {
    DepthKind::Relative
}

pub fn depth_kind_metric() -> DepthKind {
    DepthKind::Metric
}

#[derive(Debug, Clone)]
pub struct ProjectionPreviewInput {
    pub source_rgb_path: String,
    pub expected_source_rgb_sha256: Option<String>,
    pub source_mask_path: Option<String>,
    pub expected_source_mask_sha256: Option<String>,
    pub sub_mode: ProjectionSubMode,
    pub view_mode: ProjectionPreviewViewMode,
    pub geometry_mode: ProjectionGeometryMode,
    pub depth_source: ProjectionDepthSource,
    pub depth_edit: DepthEditOptions,
    pub camera: CameraInput,
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub show_hole_hatch: bool,
    pub alpha_mode: GlTfAlphaMode,
    pub opacity: f64,
    pub full_3d: bool,
    pub rigging: bool,
    pub allow_mock: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectionBundleFile {
    pub file_name: String,
    pub role: String,
    pub planned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectionValidationEntry {
    pub key: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct ProjectionPreviewResult {
    pub width_px: u32,
    pub height_px: u32,
    pub depth_kind: DepthKind,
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
    pub preview: PreviewRaster,
    pub bundle_files: Vec<ProjectionBundleFile>,
    pub validation_rows: Vec<ProjectionValidationEntry>,
}

pub fn preview_projection(
    input: &ProjectionPreviewInput,
) -> Result<ProjectionPreviewResult, ApiError> {
    let synthetic_dir = Path::new(&input.source_rgb_path)
        .parent()
        .unwrap_or_else(|| Path::new("/"))
        .join("preview-unused")
        .to_string_lossy()
        .into_owned();
    let req = PackageProjectionRequest {
        source_rgb_path: input.source_rgb_path.clone(),
        expected_source_rgb_sha256: input.expected_source_rgb_sha256.clone(),
        source_mask_path: input.source_mask_path.clone(),
        expected_source_mask_sha256: input.expected_source_mask_sha256.clone(),
        output_dir: synthetic_dir,
        sub_mode: input.sub_mode,
        geometry_mode: input.geometry_mode,
        depth_source: input.depth_source.clone(),
        depth_edit: input.depth_edit,
        camera: input.camera,
        alpha_mode: Some(input.alpha_mode),
        opacity: Some(input.opacity),
        source_pts_us: None,
        source_rotation_deg: 0,
        confirmed: true,
        full_3d: input.full_3d,
        rigging: input.rigging,
        vertex_budget: None,
    };
    req.validate().map_err(map_validation_error)?;
    if matches!(
        input.depth_source,
        ProjectionDepthSource::MockEstimateDepth { .. }
    ) && !input.allow_mock
    {
        return Err(ApiError::new(
            ErrorCode::Unsupported,
            "Mock depth estimation requires --mock-inference",
        ));
    }

    let (rgb_bytes, _) = read_verified_png(
        &input.source_rgb_path,
        input.expected_source_rgb_sha256.as_deref(),
        "Source RGB PNG",
    )?;
    let (w, h) = snapshot_export::inspect_static_png_with_pixel_bytes(&rgb_bytes, 16)?;
    let rgb_img = image::load_from_memory_with_format(&rgb_bytes, image::ImageFormat::Png)
        .map_err(|e| ApiError::new(ErrorCode::InvalidArgument, format!("Decode RGB PNG: {e}")))?
        .to_rgba8();
    if rgb_img.dimensions() != (w, h) {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Decoded RGB dimensions mismatch",
        ));
    }
    let src_rgba = rgb_img.into_raw();

    let mask_alpha = match &input.source_mask_path {
        Some(mask_path) => {
            let (bytes, _) = read_verified_png(
                mask_path,
                input.expected_source_mask_sha256.as_deref(),
                "Source mask PNG",
            )?;
            Some(decode_mask_alpha(&bytes, w, h)?)
        }
        None => None,
    };

    let resolved = resolve_preview_depth(input, &rgb_bytes, w, h)?;
    let mesh = build_projection_mesh(&MeshBuildInput {
        width_px: w,
        height_px: h,
        normalized_depth: &resolved.normalized,
        mask_alpha: mask_alpha.as_deref(),
        edit: &input.depth_edit,
        geometry_mode: input.geometry_mode,
        vertex_budget: MAX_PROJECTION_VERTICES,
        metric_bounds_meters: resolved.metric_bounds,
    })?;

    let full_rgba = render_view(
        input,
        &src_rgba,
        mask_alpha.as_deref(),
        &resolved.normalized,
        &mesh,
        w,
        h,
    );

    let geometry_unit = match resolved.kind {
        DepthKind::Relative => "normalized_scene_units",
        DepthKind::Metric => "meters",
    }
    .to_owned();

    let bundle_files = vec![
        ProjectionBundleFile {
            file_name: "rgb.png".into(),
            role: "sRGB RGBA8 base texture".into(),
            planned: true,
        },
        ProjectionBundleFile {
            file_name: "mask.png".into(),
            role: "Gray8 alpha mask".into(),
            planned: mask_alpha.is_some(),
        },
        ProjectionBundleFile {
            file_name: "depth.png".into(),
            role: "Depth map PNG".into(),
            planned: resolved.has_depth_png,
        },
        ProjectionBundleFile {
            file_name: "hole_mask.png".into(),
            role: "Unobserved/disocclusion hole mask".into(),
            planned: true,
        },
        ProjectionBundleFile {
            file_name: "scene.glb".into(),
            role: "Constrained glTF 2.0 binary".into(),
            planned: true,
        },
        ProjectionBundleFile {
            file_name: "projection.json".into(),
            role: "ProjectionSpec metadata".into(),
            planned: true,
        },
    ];

    let validation_rows = vec![
        ProjectionValidationEntry {
            key: "axes_handedness".into(),
            status: "verified".into(),
            detail: "+Y up, -Z forward, +X right · column_major · right_handed".into(),
        },
        ProjectionValidationEntry {
            key: "depth_units".into(),
            status: "verified".into(),
            detail: match resolved.metric_bounds {
                Some([min_m, max_m]) => format!("metric ({min_m:.2}m .. {max_m:.2}m)"),
                None => "relative (normalized_scene_units, 단위 없음)".into(),
            },
        },
        ProjectionValidationEntry {
            key: "holes".into(),
            status: if mesh.holes.hole_pixel_count > 0 {
                "marked".into()
            } else {
                "none".into()
            },
            detail: format!(
                "{} px ({:.1}%), generated_fill=false",
                mesh.holes.hole_pixel_count,
                mesh.holes.hole_fraction * 100.0
            ),
        },
        ProjectionValidationEntry {
            key: "external_viewer_roundtrip".into(),
            status: "unverified".into(),
            detail: "미검증 (unverified)".into(),
        },
        ProjectionValidationEntry {
            key: "full_3d_research_gate".into(),
            status: "disabled".into(),
            detail: "완전 3D/리깅 연구 게이트 비활성 (disabled)".into(),
        },
    ];

    Ok(ProjectionPreviewResult {
        width_px: w,
        height_px: h,
        depth_kind: resolved.kind,
        geometry_unit,
        metric_bounds_meters: resolved.metric_bounds,
        vertex_count: mesh.total_vertices,
        triangle_count: mesh.total_triangles,
        plane_count: mesh.planes.len() as u32,
        hole_pixel_count: mesh.holes.hole_pixel_count,
        hole_fraction: mesh.holes.hole_fraction,
        discontinuity_triangles_omitted: mesh.holes.discontinuity_triangles_omitted,
        generated_fill: false,
        review_state: "unreviewed".into(),
        quality_approved: false,
        external_viewer_roundtrip: "unverified".into(),
        full_3d_research_gate: "disabled".into(),
        preview: downsample_rgba(&full_rgba, w, h),
        bundle_files,
        validation_rows,
    })
}

struct ResolvedPreviewDepth {
    normalized: Vec<f32>,
    kind: DepthKind,
    metric_bounds: Option<[f64; 2]>,
    has_depth_png: bool,
}

fn resolve_preview_depth(
    input: &ProjectionPreviewInput,
    rgb_bytes: &[u8],
    w: u32,
    h: u32,
) -> Result<ResolvedPreviewDepth, ApiError> {
    match &input.depth_source {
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
                confirmed: true,
            };
            let frame = DepthFrame {
                png: rgb_bytes,
                width_px: w,
                height_px: h,
                source_pts_us: 0,
                depth_kind: *depth_kind,
            };
            let out = estimate_depth(&mut backend, &mut guard, &consent, &job, &frame, &|| false)
                .map_err(|e| match e {
                DepthError::NeedsConfirm { reason } => ApiError::new(ErrorCode::NeedsInput, reason),
                DepthError::Failed(err) => map_inference_error(err),
            })?;
            let bounds = match out.unit {
                DepthUnit::Relative => None,
                DepthUnit::Metric {
                    min_meters,
                    max_meters,
                } => Some([min_meters, max_meters]),
            };
            Ok(ResolvedPreviewDepth {
                normalized: out.normalized_depth,
                kind: *depth_kind,
                metric_bounds: bounds,
                has_depth_png: true,
            })
        }
        ProjectionDepthSource::DepthPng {
            path,
            expected_sha256,
            depth_kind,
            metric_bounds_meters,
        } => {
            let (bytes, _) =
                read_verified_png(path, expected_sha256.as_deref(), "Input depth PNG")?;
            let normalized = decode_depth_png(&bytes, w, h)?;
            let bounds = (*depth_kind == DepthKind::Metric)
                .then(|| metric_bounds_meters.or(input.depth_edit.metric_bounds_meters))
                .flatten();
            Ok(ResolvedPreviewDepth {
                normalized,
                kind: *depth_kind,
                metric_bounds: bounds,
                has_depth_png: true,
            })
        }
        ProjectionDepthSource::ManualPlaneOnly => Ok(ResolvedPreviewDepth {
            normalized: vec![0.5_f32; (w as usize) * (h as usize)],
            kind: DepthKind::Relative,
            metric_bounds: None,
            has_depth_png: false,
        }),
    }
}

fn render_view(
    input: &ProjectionPreviewInput,
    src_rgba: &[u8],
    mask_alpha: Option<&[u8]>,
    raw_depth: &[f32],
    mesh: &PreparedProjectionMesh,
    w: u32,
    h: u32,
) -> Vec<u8> {
    let total = (w as usize) * (h as usize);
    let mut out = vec![0u8; total * 4];
    let min_d = input.depth_edit.range_min as f32;
    let span = (input.depth_edit.range_max - input.depth_edit.range_min).max(1e-6) as f32;
    let clamped_depth = |idx: usize| -> f32 {
        let d = if input.depth_edit.invert_depth {
            1.0 - raw_depth[idx]
        } else {
            raw_depth[idx]
        };
        d.clamp(min_d, input.depth_edit.range_max as f32)
    };

    match input.view_mode {
        ProjectionPreviewViewMode::Rgb => {
            for idx in 0..total {
                let p = &src_rgba[idx * 4..idx * 4 + 4];
                let a = mask_alpha.map_or(p[3], |m| m[idx]);
                let af = u32::from(a);
                let inv = 255 - af;
                out[idx * 4] = ((u32::from(p[0]) * af + 24 * inv) / 255) as u8;
                out[idx * 4 + 1] = ((u32::from(p[1]) * af + 28 * inv) / 255) as u8;
                out[idx * 4 + 2] = ((u32::from(p[2]) * af + 36 * inv) / 255) as u8;
                out[idx * 4 + 3] = 255;
            }
        }
        ProjectionPreviewViewMode::Depth => {
            for idx in 0..total {
                let t = ((clamped_depth(idx) - min_d) / span).clamp(0.0, 1.0);
                out[idx * 4] = (40.0 + 205.0 * t) as u8;
                out[idx * 4 + 1] = (110.0 + 90.0 * (1.0 - (t - 0.5).abs() * 2.0)) as u8;
                out[idx * 4 + 2] = (230.0 - 180.0 * t) as u8;
                out[idx * 4 + 3] = 255;
            }
        }
        ProjectionPreviewViewMode::Layers => {
            let n = input.depth_edit.plane_count.max(1) as f32;
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let idx = y * (w as usize) + x;
                    let t = ((clamped_depth(idx) - min_d) / span).clamp(0.0, 1.0);
                    let stratum = (t * n).floor().min(n - 1.0) as u32;
                    let tint = ((stratum + 1) * 200 / input.depth_edit.plane_count.max(1)) as u8;
                    let p = &src_rgba[idx * 4..idx * 4 + 4];
                    out[idx * 4] = ((u16::from(p[0]) + u16::from(tint)) / 2) as u8;
                    out[idx * 4 + 1] = ((u16::from(p[1]) + 140) / 2) as u8;
                    out[idx * 4 + 2] = ((u16::from(p[2]) + u16::from(240 - tint)) / 2) as u8;
                    out[idx * 4 + 3] = 255;
                }
            }
        }
        ProjectionPreviewViewMode::Projection => {
            for px in out.as_chunks_mut::<4>().0 {
                px.copy_from_slice(&[24, 28, 36, 255]);
            }
            let yaw = input.yaw_deg.clamp(-30.0, 30.0) as f32;
            let pitch = input.pitch_deg.clamp(-20.0, 20.0) as f32;
            let px_off = input.camera.parallax_offset[0].clamp(-0.5, 0.5) as f32;
            let py_off = input.camera.parallax_offset[1].clamp(-0.5, 0.5) as f32;
            let shift_x = (yaw / 30.0) * 0.14 + px_off * 0.10;
            let shift_y = (pitch / 20.0) * 0.14 + py_off * 0.10;
            let mut order: Vec<usize> = (0..total).collect();
            order.sort_by(|&a, &b| clamped_depth(a).total_cmp(&clamped_depth(b)));
            for idx in order {
                if mask_alpha.is_some_and(|m| m[idx] == 0) {
                    continue;
                }
                let sx = (idx % (w as usize)) as f32;
                let sy = (idx / (w as usize)) as f32;
                let d = clamped_depth(idx) - 0.5;
                let ox = (sx + d * shift_x * (w as f32)).round() as i32;
                let oy = (sy + d * shift_y * (h as f32)).round() as i32;
                if ox >= 0 && ox < w as i32 && oy >= 0 && oy < h as i32 {
                    let dst = ((oy as usize) * (w as usize) + (ox as usize)) * 4;
                    let p = &src_rgba[idx * 4..idx * 4 + 4];
                    out[dst] = p[0];
                    out[dst + 1] = p[1];
                    out[dst + 2] = p[2];
                    out[dst + 3] = 255;
                }
            }
        }
    }

    if input.show_hole_hatch {
        for y in 0..h as usize {
            for x in 0..w as usize {
                let idx = y * (w as usize) + x;
                if mesh.hole_mask_gray8[idx] > 0 && ((x + y) % 6) < 2 {
                    out[idx * 4] = 245;
                    out[idx * 4 + 1] = 158;
                    out[idx * 4 + 2] = 11;
                    out[idx * 4 + 3] = 255;
                }
            }
        }
    }
    out
}
