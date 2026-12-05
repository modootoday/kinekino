//! Studio Subject (`OBJ`) coordinator routing commands, file picks, and worker replies.
mod ops;

use super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Effect, Engine, StudioFilePick};
use crate::session::StudioSubjectCommand;
use crate::source::studio::SubjectUiTool;
use kinekino_core::studio::{PixelPointDto, SubjectMaskStroke};
use std::path::Path;

pub(super) fn on_open<E: Engine>(ctl: &mut Controller<E>) {
    if !ctl.studio.capabilities.subject_segmentation {
        ctl.view.studio.subject.notice =
            "피사체 분할 어댑터 미연결 (--mock-inference 필요 · 보정 미리보기만 가능).".into();
        ctl.view.studio.subject.notice_kind = "warning";
    }
}

pub(super) fn apply<E: Engine>(
    ctl: &mut Controller<E>,
    cmd: &StudioSubjectCommand,
) -> Option<Effect> {
    match cmd {
        StudioSubjectCommand::SelectTool(tool) => {
            ctl.view.studio.subject.tool = *tool;
        }
        StudioSubjectCommand::ViewMode(mode) => {
            ctl.view.studio.subject.view_mode = *mode;
            ctl.view.studio.subject.preview_revision += 1;
            if !ctl.view.studio.subject.source_path.trim().is_empty() {
                ops::refine_preview(ctl, None);
            }
        }
        StudioSubjectCommand::ToggleOutline => {
            ctl.view.studio.subject.show_outline = !ctl.view.studio.subject.show_outline;
            if !ctl.view.studio.subject.source_path.trim().is_empty() {
                ops::refine_preview(ctl, None);
            }
        }
        StudioSubjectCommand::SrcPathChanged(p) => {
            let sb = &mut ctl.view.studio.subject;
            sb.source_path = p.clone();
            sb.source_sha256.clear();
            sb.source_width = 0;
            sb.source_height = 0;
            sb.has_result = false;
        }
        StudioSubjectCommand::BrowseSrc => {
            return Some(ops::browse_png(
                StudioFilePick::SubjectSourceIn,
                &ctl.view.studio.subject.source_path,
                "source.png",
                false,
            ));
        }
        StudioSubjectCommand::InspectSrc => ops::inspect_src(ctl),
        StudioSubjectCommand::CaptureCurrentFrame => ops::capture_current(ctl),
        StudioSubjectCommand::MaskOutChanged(p) => ops::set_mask_out(ctl, p.clone()),
        StudioSubjectCommand::BrowseMaskOut => {
            return Some(ops::browse_png(
                StudioFilePick::SubjectMaskOut,
                &ctl.view.studio.subject.output_mask_path,
                "subject_mask.png",
                true,
            ));
        }
        StudioSubjectCommand::ModelChanged(m) => {
            ctl.view.studio.subject.model = m.clone();
        }
        StudioSubjectCommand::ToggleConfirmed => {
            ctl.view.studio.subject.confirmed = !ctl.view.studio.subject.confirmed;
        }
        StudioSubjectCommand::PointXChanged(x) => {
            ctl.view.studio.subject.point_x_input = x.clone();
        }
        StudioSubjectCommand::PointYChanged(y) => {
            ctl.view.studio.subject.point_y_input = y.clone();
        }
        StudioSubjectCommand::BrushRadiusChanged(r) => {
            ctl.view.studio.subject.brush_radius_input = r.clone();
        }
        StudioSubjectCommand::AddPointAtInputs => ops::add_point_from_inputs(ctl),
        StudioSubjectCommand::CanvasClick { x, y } => ops::canvas_click(ctl, *x, *y),
        StudioSubjectCommand::CanvasStrokeMove { x, y } => {
            if matches!(
                ctl.view.studio.subject.tool,
                SubjectUiTool::BrushAdd | SubjectUiTool::Eraser
            ) && let Some(last) = ctl.view.studio.subject.strokes.last_mut()
            {
                last.points.push(PixelPointDto { x: *x, y: *y });
            }
        }
        StudioSubjectCommand::CanvasStrokeEnd => {
            if !ctl.view.studio.subject.source_path.trim().is_empty()
                && !ctl.view.studio.subject.strokes.is_empty()
            {
                ops::refine_preview(ctl, None);
            }
        }
        StudioSubjectCommand::PanBy { dx, dy } => {
            let sb = &mut ctl.view.studio.subject;
            sb.pan_x = (sb.pan_x + dx).clamp(-1024, 1024);
            sb.pan_y = (sb.pan_y + dy).clamp(-1024, 1024);
            sb.preview_revision += 1;
        }
        StudioSubjectCommand::ZoomDelta(delta) => {
            let sb = &mut ctl.view.studio.subject;
            sb.zoom_pct = (sb.zoom_pct as i32 + delta).clamp(25, 400) as u32;
            sb.preview_revision += 1;
        }
        StudioSubjectCommand::ZoomReset => {
            let sb = &mut ctl.view.studio.subject;
            sb.zoom_pct = 100;
            sb.pan_x = 0;
            sb.pan_y = 0;
            sb.preview_revision += 1;
        }
        StudioSubjectCommand::UndoStroke => {
            if ctl.view.studio.subject.strokes.pop().is_some()
                && !ctl.view.studio.subject.source_path.trim().is_empty()
            {
                ops::refine_preview(ctl, None);
            }
        }
        StudioSubjectCommand::ClearStrokes => {
            ctl.view.studio.subject.strokes.clear();
            if !ctl.view.studio.subject.source_path.trim().is_empty() {
                ops::refine_preview(ctl, None);
            }
        }
        StudioSubjectCommand::RecomputePreview => ops::refine_preview(ctl, None),
        StudioSubjectCommand::SaveRefinedMask => ops::save_refined_mask(ctl),
        StudioSubjectCommand::RunSegment => ops::run_segment(ctl),
        StudioSubjectCommand::CancelSegment => {
            if let Some(worker) = ctl.studio.worker.as_mut() {
                worker.cancel_slot(StudioSlot::SubjectSegment);
                worker.cancel_slot(StudioSlot::SubjectRefine);
                ctl.view.studio.busy = worker.is_busy();
            }
            ctl.view.studio.subject.running = false;
            ctl.view.studio.subject.notice =
                "진행 중인 피사체 분할/보정 작업을 취소했습니다.".into();
            ctl.view.studio.subject.notice_kind = "info";
        }
    }
    None
}

pub(super) fn push_stroke<E: Engine>(ctl: &mut Controller<E>, x: i32, y: i32) -> bool {
    let sb = &mut ctl.view.studio.subject;
    let Some(tool) = sb.tool.as_stroke_tool() else {
        match sb.tool {
            SubjectUiTool::Pointer => {
                sb.point_x_input = x.to_string();
                sb.point_y_input = y.to_string();
            }
            SubjectUiTool::Zoom => {
                sb.zoom_pct = (sb.zoom_pct + 25).min(400);
                sb.preview_revision += 1;
            }
            _ => {}
        }
        return false;
    };
    let radius = sb
        .brush_radius_input
        .trim()
        .parse::<u32>()
        .unwrap_or(12)
        .clamp(1, 64);
    sb.strokes.push(SubjectMaskStroke {
        tool,
        points: vec![PixelPointDto { x, y }],
        radius_px: radius,
    });
    sb.point_x_input = x.to_string();
    sb.point_y_input = y.to_string();
    true
}

pub(super) fn file_picked<E: Engine>(
    ctl: &mut Controller<E>,
    purpose: StudioFilePick,
    path: &Path,
) -> bool {
    let s = path.to_string_lossy().into_owned();
    match purpose {
        StudioFilePick::SubjectSourceIn => {
            let sb = &mut ctl.view.studio.subject;
            sb.source_path = s;
            sb.source_sha256.clear();
            sb.source_width = 0;
            sb.source_height = 0;
            ops::inspect_src(ctl);
            true
        }
        StudioFilePick::SubjectMaskOut => {
            ops::set_mask_out(ctl, s);
            true
        }
        _ => false,
    }
}

pub(super) fn handle_reply<E: Engine>(
    ctl: &mut Controller<E>,
    reply: StudioReply,
) -> Option<StudioReply> {
    match reply {
        StudioReply::SubjectPngInspected(res) => {
            ops::handle_png_inspected(ctl, res);
            None
        }
        StudioReply::SubjectFrameCaptured(res) => {
            ops::handle_frame_captured(ctl, res);
            None
        }
        StudioReply::SubjectSegmented(res) => {
            ops::handle_segmented(ctl, res);
            None
        }
        StudioReply::SubjectRefined(res) => {
            ops::handle_refined(ctl, res);
            None
        }
        other => Some(other),
    }
}
