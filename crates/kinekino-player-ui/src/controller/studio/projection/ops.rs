//! Async dispatch & validation for Studio Projection (`PROJ`).
use super::super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Effect, Engine, StudioFilePick, StudioFilePickRequest};
use crate::source::studio::{ProjectionDepthSourceKind, StudioProjectionView};
use kinekino_core::studio::{
    PackageProjectionReceiptDto, PackageProjectionRequestDto, PreviewProjectionReceipt,
    PreviewProjectionRequest, ProjectionCameraDto, ProjectionDepthKindDto,
    ProjectionDepthSourceDto, ProjectionSubModeDto, StudioError,
};
use std::path::Path;

pub(super) fn browse_path(
    purpose: StudioFilePick,
    cur: &str,
    fallback_name: &str,
    save: bool,
) -> Effect {
    let cur = cur.trim();
    let p = Path::new(cur);
    let default_dir = (!cur.is_empty())
        .then(|| p.parent().map(|d| d.to_string_lossy().into_owned()))
        .flatten();
    let default_name = (!cur.is_empty())
        .then(|| p.file_name().map(|f| f.to_string_lossy().into_owned()))
        .flatten()
        .unwrap_or_else(|| fallback_name.into());
    Effect::PickStudioFile(StudioFilePickRequest {
        purpose,
        default_dir,
        default_name,
        save,
    })
}

pub(super) fn set_out_dir<E: Engine>(ctl: &mut Controller<E>, path: String) {
    let trimmed = path.trim();
    ctl.view.studio.projection.dir_collision = !trimmed.is_empty() && Path::new(trimmed).exists();
    ctl.view.studio.projection.output_dir = path;
}

pub(super) fn refresh_if_ready<E: Engine>(ctl: &mut Controller<E>) {
    if !ctl.view.studio.projection.source_rgb_path.trim().is_empty()
        && ctl.studio.capabilities.projection_packaging
    {
        preview_projection(ctl);
    }
}

struct ParsedParams {
    depth_source: ProjectionDepthSourceDto,
    metric_bounds: Option<[f64; 2]>,
    range_min: f64,
    range_max: f64,
    plane_count: u32,
    grid_step: u32,
    discontinuity: f64,
    opacity: f64,
    camera: ProjectionCameraDto,
}

fn validate_params(p: &StudioProjectionView) -> Result<ParsedParams, String> {
    if p.source_rgb_path.trim().is_empty() {
        return Err("RGB PNG 경로를 먼저 지정하세요 (NeedsInput).".into());
    }
    if p.depth_source_kind == ProjectionDepthSourceKind::ManualPlaneOnly
        && p.depth_kind == ProjectionDepthKindDto::Metric
    {
        return Err("수동 평면(ManualPlaneOnly)은 미터 깊이(Metric)를 지원하지 않습니다.".into());
    }
    let metric_bounds = if p.depth_kind == ProjectionDepthKindDto::Metric
        && p.depth_source_kind == ProjectionDepthSourceKind::DepthPng
    {
        let (Ok(min_m), Ok(max_m)) = (
            p.metric_min_input.trim().parse::<f64>(),
            p.metric_max_input.trim().parse::<f64>(),
        ) else {
            return Err("미터 깊이는 유한한 양수 [min, max]를 입력해야 합니다.".into());
        };
        if !min_m.is_finite()
            || !max_m.is_finite()
            || min_m <= 0.0
            || min_m > max_m
            || !(min_m as f32).is_finite()
            || !(max_m as f32).is_finite()
            || (min_m as f32) <= 0.0
        {
            return Err("미터 깊이 범위는 0 < min <= max 이어야 합니다.".into());
        }
        Some([min_m, max_m])
    } else {
        None
    };
    let depth_source = match p.depth_source_kind {
        ProjectionDepthSourceKind::MockEstimateDepth => {
            ProjectionDepthSourceDto::MockEstimateDepth {
                model: p.depth_model.trim().to_owned(),
                depth_kind: p.depth_kind,
            }
        }
        ProjectionDepthSourceKind::DepthPng => {
            if p.depth_png_path.trim().is_empty() {
                return Err("Depth PNG 경로를 지정하세요.".into());
            }
            ProjectionDepthSourceDto::DepthPng {
                path: p.depth_png_path.trim().to_owned(),
                expected_sha256: None,
                depth_kind: p.depth_kind,
                metric_bounds_meters: metric_bounds,
            }
        }
        ProjectionDepthSourceKind::ManualPlaneOnly => ProjectionDepthSourceDto::ManualPlaneOnly,
    };
    let (Ok(range_min), Ok(range_max)) = (
        p.range_min_input.trim().parse::<f64>(),
        p.range_max_input.trim().parse::<f64>(),
    ) else {
        return Err("깊이 범위는 0.0..=1.0 숫자로 입력하세요.".into());
    };
    if !range_min.is_finite()
        || !range_max.is_finite()
        || range_min < 0.0
        || range_max > 1.0
        || range_min >= range_max
    {
        return Err("깊이 범위는 0.0 <= min < max <= 1.0 이어야 합니다.".into());
    }
    let plane_count = p
        .plane_count_input
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|&v| (1..=16).contains(&v))
        .ok_or_else(|| "평면 수는 1..=16 정수여야 합니다.".to_owned())?;
    let grid_step = p
        .grid_step_input
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|&v| (1..=256).contains(&v))
        .ok_or_else(|| "격자 간격은 1..=256 정수여야 합니다.".to_owned())?;
    let discontinuity = p
        .discontinuity_input
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|&v| v.is_finite() && v > 0.0 && v <= 1.0)
        .ok_or_else(|| "불연속 임계값은 0.0 < v <= 1.0 이어야 합니다.".to_owned())?;
    let opacity = p
        .opacity_input
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|&v| v.is_finite() && (0.0..=1.0).contains(&v))
        .ok_or_else(|| "불투명도는 0.0..=1.0 이어야 합니다.".to_owned())?;

    let yaw = p.yaw_deg.clamp(-30.0, 30.0);
    let pitch = p.pitch_deg.clamp(-20.0, 20.0);
    let camera = ProjectionCameraDto {
        yaw_deg: yaw,
        pitch_deg: pitch,
        parallax_x: yaw / 30.0,
        parallax_y: pitch / 20.0,
        ..ProjectionCameraDto::default()
    };
    Ok(ParsedParams {
        depth_source,
        metric_bounds,
        range_min,
        range_max,
        plane_count,
        grid_step,
        discontinuity,
        opacity,
        camera,
    })
}

pub(super) fn preview_projection<E: Engine>(ctl: &mut Controller<E>) {
    let p = &ctl.view.studio.projection;
    let parsed = match validate_params(p) {
        Ok(ok) => ok,
        Err(msg) => {
            ctl.view.studio.projection.notice = msg;
            ctl.view.studio.projection.notice_kind = "warning";
            return;
        }
    };
    let mask = (!p.source_mask_path.trim().is_empty()).then(|| p.source_mask_path.trim().into());
    let sub_mode = if p.sub_mode == ProjectionSubModeDto::Full3dResearch {
        ProjectionSubModeDto::ProjectionPackage
    } else {
        p.sub_mode
    };
    let req = PreviewProjectionRequest {
        source_rgb_path: p.source_rgb_path.trim().into(),
        expected_source_rgb_sha256: None,
        source_mask_path: mask,
        expected_source_mask_sha256: None,
        sub_mode,
        view_mode: p.view_mode,
        geometry_mode: p.geometry_mode,
        depth_source: parsed.depth_source,
        invert_depth: p.invert_depth,
        range_min: parsed.range_min,
        range_max: parsed.range_max,
        plane_count: parsed.plane_count,
        grid_step: parsed.grid_step,
        discontinuity_threshold: parsed.discontinuity,
        metric_bounds_meters: parsed.metric_bounds,
        camera: parsed.camera,
        show_hole_hatch: p.show_hole_hatch,
        alpha_mode: p.alpha_mode,
        opacity: parsed.opacity,
        full_3d: false,
        rigging: false,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::ProjPreview, move |port| {
        StudioReply::ProjPreviewed(port.preview_projection(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn export_package<E: Engine>(ctl: &mut Controller<E>) {
    let p = &ctl.view.studio.projection;
    let out_dir = p.output_dir.trim().to_owned();
    if out_dir.is_empty() || Path::new(&out_dir).exists() {
        ctl.view.studio.projection.dir_collision =
            !out_dir.is_empty() && Path::new(&out_dir).exists();
        ctl.view.studio.projection.notice =
            "새 출력 폴더 경로를 지정하세요 (overwrite: false).".into();
        ctl.view.studio.projection.notice_kind = "warning";
        return;
    }
    if !p.confirmed {
        ctl.view.studio.projection.notice =
            "내보내기 동의(confirmed) 확인이 필요합니다 (NeedsConfirm).".into();
        ctl.view.studio.projection.notice_kind = "warning";
        return;
    }
    let parsed = match validate_params(p) {
        Ok(ok) => ok,
        Err(msg) => {
            ctl.view.studio.projection.notice = msg;
            ctl.view.studio.projection.notice_kind = "warning";
            return;
        }
    };
    let mask = (!p.source_mask_path.trim().is_empty()).then(|| p.source_mask_path.trim().into());
    let sub_mode = if p.sub_mode == ProjectionSubModeDto::Full3dResearch {
        ProjectionSubModeDto::ProjectionPackage
    } else {
        p.sub_mode
    };
    let req = PackageProjectionRequestDto {
        source_rgb_path: p.source_rgb_path.trim().into(),
        expected_source_rgb_sha256: None,
        source_mask_path: mask,
        expected_source_mask_sha256: None,
        output_dir: out_dir,
        sub_mode,
        geometry_mode: p.geometry_mode,
        depth_source: parsed.depth_source,
        invert_depth: p.invert_depth,
        range_min: parsed.range_min,
        range_max: parsed.range_max,
        plane_count: parsed.plane_count,
        grid_step: parsed.grid_step,
        discontinuity_threshold: parsed.discontinuity,
        metric_bounds_meters: parsed.metric_bounds,
        camera: parsed.camera,
        alpha_mode: p.alpha_mode,
        opacity: parsed.opacity,
        source_pts_us: None,
        source_rotation_deg: 0,
        confirmed: p.confirmed,
        full_3d: false,
        rigging: false,
        vertex_budget: None,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.projection.notice = "3D 투영 GLB 패키지 생성 중…".into();
    ctl.view.studio.projection.notice_kind = "info";
    worker.dispatch(StudioSlot::ProjPackage, move |port| {
        StudioReply::ProjPackaged(port.package_projection(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_previewed<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<PreviewProjectionReceipt, StudioError>,
) {
    let p = &mut ctl.view.studio.projection;
    match res {
        Ok(r) => {
            p.preview_image = Some(r.preview_image.clone());
            p.preview_revision += 1;
            p.notice = format!(
                "투영 미리보기 완료: {}×{} · {} · 홀 {}px (generated_fill: {})",
                r.width_px, r.height_px, r.geometry_unit, r.hole_pixel_count, r.generated_fill
            );
            p.notice_kind = "info";
            p.preview_receipt = Some(r);
        }
        Err(err) => {
            p.notice = format!("[{}] {}", err.code, err.message);
            p.notice_kind = if matches!(err.code.as_str(), "unsupported" | "invalid_argument") {
                "warning"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_packaged<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<PackageProjectionReceiptDto, StudioError>,
) {
    let p = &mut ctl.view.studio.projection;
    match res {
        Ok(r) => {
            p.dir_collision = Path::new(&r.output_dir).exists();
            p.notice = format!(
                "GLB + projection.json 내보내기 완료: {} ({}개 파일 · external_viewer_roundtrip: {})",
                r.output_dir,
                r.emitted_files.len(),
                r.external_viewer_roundtrip
            );
            p.notice_kind = "info";
            p.package_receipt = Some(r);
        }
        Err(err) => {
            p.notice = format!("[{}] {}", err.code, err.message);
            p.notice_kind = if matches!(
                err.code.as_str(),
                "needs_confirm" | "unsupported" | "revision_conflict"
            ) {
                "warning"
            } else {
                "danger"
            };
        }
    }
}
