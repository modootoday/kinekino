//! Async dispatch & reply handlers for Studio Subject (`OBJ`).
use super::super::worker::{StudioReply, StudioSlot};
use super::push_stroke;
use crate::controller::{Controller, Effect, Engine, Media, StudioFilePick, StudioFilePickRequest};
use kinekino_core::studio::{
    CaptureFrameRequest, CapturedFrameReceipt, PngSourceInfo, RefineSubjectMaskRequest,
    SegmentSubjectReceiptDto, SegmentSubjectRequestDto, StudioError, SubjectMaskPreviewReceipt,
};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static CAPTURE_SEQ: AtomicU64 = AtomicU64::new(1);

pub(super) fn browse_png(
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

pub(super) fn set_mask_out<E: Engine>(ctl: &mut Controller<E>, path: String) {
    let trimmed = path.trim();
    ctl.view.studio.subject.collision = !trimmed.is_empty() && Path::new(trimmed).exists();
    ctl.view.studio.subject.output_mask_path = path;
}

pub(super) fn inspect_src<E: Engine>(ctl: &mut Controller<E>) {
    let path = ctl.view.studio.subject.source_path.trim().to_owned();
    if path.is_empty() {
        return;
    }
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::SubjectInspectPng, move |port| {
        StudioReply::SubjectPngInspected(port.inspect_png_source(&path))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn capture_current<E: Engine>(ctl: &mut Controller<E>) {
    let Some(idx) = ctl.view.current else {
        ctl.view.studio.subject.notice = "열린 로컬 미디어가 없습니다.".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    };
    let Some(Media::Local(media_path)) = ctl.files.get(idx) else {
        ctl.view.studio.subject.notice = "로컬 미디어 파일만 프레임 캡처를 지원합니다.".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    };
    let pts = (ctl.view.position.max(0.0) * 1_000_000.0).round() as u64;
    let seq = CAPTURE_SEQ.fetch_add(1, Ordering::Relaxed);
    let out_path = std::env::temp_dir()
        .join(format!(
            "kinekino-subj-{}-{pts}-{seq}.png",
            std::process::id()
        ))
        .to_string_lossy()
        .into_owned();
    let req = CaptureFrameRequest {
        source_path: media_path.to_string_lossy().into_owned(),
        source_pts_us: pts,
        output_path: out_path,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.subject.notice = "현재 프레임을 PNG로 캡처하는 중…".into();
    ctl.view.studio.subject.notice_kind = "info";
    worker.dispatch(StudioSlot::SubjectCaptureFrame, move |port| {
        StudioReply::SubjectFrameCaptured(port.capture_frame(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn add_point_from_inputs<E: Engine>(ctl: &mut Controller<E>) {
    let sb = &ctl.view.studio.subject;
    if sb.tool.as_stroke_tool().is_none() {
        ctl.view.studio.subject.notice =
            "좌표 적용 전 보정 도구(포함/제외/브러시)를 선택하세요.".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    }
    let (Ok(x), Ok(y)) = (
        sb.point_x_input.trim().parse::<i32>(),
        sb.point_y_input.trim().parse::<i32>(),
    ) else {
        ctl.view.studio.subject.notice = "좌표 X, Y는 정수로 입력하세요.".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    };
    if push_stroke(ctl, x, y) && !ctl.view.studio.subject.source_path.trim().is_empty() {
        refine_preview(ctl, None);
    }
}

pub(super) fn canvas_click<E: Engine>(ctl: &mut Controller<E>, x: i32, y: i32) {
    if push_stroke(ctl, x, y) && !ctl.view.studio.subject.source_path.trim().is_empty() {
        refine_preview(ctl, None);
    }
}

pub(super) fn refine_preview<E: Engine>(ctl: &mut Controller<E>, output_mask_path: Option<String>) {
    let sb = &ctl.view.studio.subject;
    if sb.source_path.trim().is_empty() {
        ctl.view.studio.subject.notice = "원본 PNG 경로를 먼저 지정하세요.".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    }
    if !ctl.studio.capabilities.subject_mask_refine {
        ctl.view.studio.subject.notice =
            "마스크 보정 미리보기가 연결되지 않았습니다 (unsupported).".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    }
    let base_mask = (!sb.output_mask_path.trim().is_empty()
        && Path::new(sb.output_mask_path.trim()).is_file())
    .then(|| sb.output_mask_path.trim().to_owned());
    let req = RefineSubjectMaskRequest {
        source_path: sb.source_path.trim().to_owned(),
        expected_source_sha256: (!sb.source_sha256.is_empty()).then(|| sb.source_sha256.clone()),
        base_mask_path: base_mask,
        output_mask_path,
        strokes: sb.strokes.clone(),
        view_mode: sb.view_mode,
        show_outline: sb.show_outline,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.subject.running = true;
    worker.dispatch(StudioSlot::SubjectRefine, move |port| {
        StudioReply::SubjectRefined(port.refine_subject_mask(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn save_refined_mask<E: Engine>(ctl: &mut Controller<E>) {
    let out = ctl.view.studio.subject.output_mask_path.trim().to_owned();
    if out.is_empty() || Path::new(&out).exists() {
        ctl.view.studio.subject.collision = !out.is_empty() && Path::new(&out).exists();
        ctl.view.studio.subject.notice =
            "새 출력 마스크 PNG 경로를 지정하세요 (overwrite: false).".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    }
    refine_preview(ctl, Some(out));
}

pub(super) fn run_segment<E: Engine>(ctl: &mut Controller<E>) {
    let sb = &ctl.view.studio.subject;
    if sb.source_path.trim().is_empty() {
        ctl.view.studio.subject.notice = "원본 PNG 경로를 먼저 지정하세요 (NeedsInput).".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    }
    let out = sb.output_mask_path.trim().to_owned();
    if out.is_empty() || Path::new(&out).exists() {
        ctl.view.studio.subject.collision = !out.is_empty() && Path::new(&out).exists();
        ctl.view.studio.subject.notice =
            "새 출력 마스크 PNG 경로를 지정하세요 (overwrite: false).".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    }
    if !sb.confirmed {
        ctl.view.studio.subject.notice =
            "실행 동의(confirmed) 확인이 필요합니다 (NeedsConfirm).".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    }
    if !ctl.studio.capabilities.subject_segmentation {
        ctl.view.studio.subject.notice =
            "피사체 분할 어댑터가 미연결 상태입니다 (--mock-inference 필요).".into();
        ctl.view.studio.subject.notice_kind = "warning";
        return;
    }
    let req = SegmentSubjectRequestDto {
        source_path: sb.source_path.trim().to_owned(),
        expected_source_sha256: (!sb.source_sha256.is_empty()).then(|| sb.source_sha256.clone()),
        output_mask_path: out,
        model: sb.model.trim().to_owned(),
        source_pts_us: sb.source_pts_us,
        confirmed: sb.confirmed,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.subject.running = true;
    ctl.view.studio.subject.notice = "피사체 분할 실행 중…".into();
    ctl.view.studio.subject.notice_kind = "info";
    worker.dispatch(StudioSlot::SubjectSegment, move |port| {
        StudioReply::SubjectSegmented(port.segment_subject(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_png_inspected<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<PngSourceInfo, StudioError>,
) {
    match res {
        Ok(info) => {
            let sb = &mut ctl.view.studio.subject;
            sb.source_path = info.path;
            sb.source_sha256 = info.sha256;
            sb.source_width = info.width;
            sb.source_height = info.height;
            sb.notice = format!("PNG 검사 완료 ({}×{}).", info.width, info.height);
            sb.notice_kind = "info";
            if ctl.studio.capabilities.subject_mask_refine {
                refine_preview(ctl, None);
            }
        }
        Err(err) => {
            let sb = &mut ctl.view.studio.subject;
            sb.source_sha256.clear();
            sb.source_width = 0;
            sb.source_height = 0;
            sb.notice = format!("[{}] {}", err.code, err.message);
            sb.notice_kind = "danger";
        }
    }
}

pub(super) fn handle_frame_captured<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<CapturedFrameReceipt, StudioError>,
) {
    match res {
        Ok(r) => {
            let sb = &mut ctl.view.studio.subject;
            sb.source_path = r.output_path;
            sb.source_sha256 = r.output_sha256.unwrap_or_default();
            sb.source_width = r.width;
            sb.source_height = r.height;
            sb.source_pts_us = Some(r.actual_source_pts_us);
            sb.notice = format!("현재 프레임 캡처 완료 ({}×{}).", r.width, r.height);
            sb.notice_kind = "info";
            if ctl.studio.capabilities.subject_mask_refine {
                refine_preview(ctl, None);
            }
        }
        Err(err) => {
            ctl.view.studio.subject.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.subject.notice_kind = "danger";
        }
    }
}

pub(super) fn handle_segmented<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<SegmentSubjectReceiptDto, StudioError>,
) {
    let sb = &mut ctl.view.studio.subject;
    sb.running = false;
    match res {
        Ok(r) => {
            sb.source_sha256 = r.source_sha256;
            sb.source_width = r.width_px;
            sb.source_height = r.height_px;
            sb.coverage = r.coverage;
            sb.track_id = r.subject.track_id;
            sb.polygon_count = r.subject.polygon_px.as_ref().map_or(0, Vec::len);
            sb.bounds_px = r.subject.bounds_px;
            sb.review_state = r.subject.review_state;
            sb.backend = r.backend;
            sb.model = r.model;
            sb.cost_estimate_usd = Some(r.cost_estimate_usd);
            sb.has_result = true;
            sb.preview_original = r.preview_rgba;
            sb.preview_mask = r.preview_mask;
            sb.preview_composite = r.preview_composite;
            sb.preview_revision += 1;
            sb.collision = Path::new(&r.output_mask_path).exists();
            sb.notice = format!(
                "피사체 분할 완료: 피복률 {:.1}% · Unreviewed",
                r.coverage * 100.0
            );
            sb.notice_kind = "info";
        }
        Err(err) => {
            sb.notice = format!("[{}] {}", err.code, err.message);
            sb.notice_kind = if matches!(
                err.code.as_str(),
                "needs_confirm" | "needs_input" | "unsupported"
            ) {
                "warning"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_refined<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<SubjectMaskPreviewReceipt, StudioError>,
) {
    let sb = &mut ctl.view.studio.subject;
    sb.running = false;
    match res {
        Ok(r) => {
            sb.source_sha256 = r.source_sha256;
            sb.source_width = r.width_px;
            sb.source_height = r.height_px;
            sb.coverage = r.coverage;
            sb.polygon_count = r.polygon_px.as_ref().map_or(0, Vec::len);
            sb.bounds_px = r.bounds_px;
            sb.review_state = r.review_state;
            sb.has_result = true;
            sb.preview_original = Some(r.preview_original);
            sb.preview_mask = Some(r.preview_mask);
            sb.preview_composite = Some(r.preview_composite);
            sb.preview_revision += 1;
            if let Some(p) = r.output_mask_path {
                sb.collision = Path::new(&p).exists();
                sb.notice = format!("보정 마스크 저장 완료: {p}");
            } else {
                sb.notice = format!(
                    "미리보기 갱신: 피복률 {:.1}% · Unreviewed",
                    r.coverage * 100.0
                );
            }
            sb.notice_kind = "info";
        }
        Err(err) => {
            sb.notice = format!("[{}] {}", err.code, err.message);
            sb.notice_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}
