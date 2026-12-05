//! Studio Short (`CLIP`) Manual project, preset, and render job controller.
use super::super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Engine};
use kinekino_core::studio::{
    ClipCropRect, ClipPresetOption, ClipProjectSummary, JobDetail, RenderShortRequest,
    SaveClipProjectRequest, StudioError,
};

pub(super) fn load_presets<E: Engine>(ctl: &mut Controller<E>) {
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::ShortPresets, |port| {
        StudioReply::ShortPresets(port.list_clip_presets())
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn select_preset<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    if let Some(p) = ctl.view.studio.short.presets.get(idx) {
        ctl.view.studio.short.manual.selected_preset_id = p.preset_id.clone();
    }
}

pub(super) fn inspect_project<E: Engine>(ctl: &mut Controller<E>) {
    let id = ctl
        .view
        .studio
        .short
        .manual
        .project_id_input
        .trim()
        .to_owned();
    if id.is_empty() {
        return;
    }
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.short.manual.notice = "클립 프로젝트 조회 중…".into();
    ctl.view.studio.short.manual.notice_kind = "info";
    worker.dispatch(StudioSlot::ShortClipInspect, move |port| {
        StudioReply::ShortClipProject(port.inspect_clip_project(&id, None))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn save_project<E: Engine>(ctl: &mut Controller<E>) {
    let m = &ctl.view.studio.short.manual;
    let Some(proj) = m.project.as_ref() else {
        return;
    };
    let parse = |s: &str| s.trim().parse::<u64>().ok();
    let parse_u32 = |s: &str| s.trim().parse::<u32>().ok();
    let (Some(start_us), Some(end_us), Some(left), Some(top), Some(width), Some(height)) = (
        parse(&m.start_input),
        parse(&m.end_input),
        parse_u32(&m.crop_x_input),
        parse_u32(&m.crop_y_input),
        parse_u32(&m.crop_w_input),
        parse_u32(&m.crop_h_input),
    ) else {
        ctl.view.studio.short.manual.notice = "구간/크롭 값은 0 이상 정수로 입력하세요.".into();
        ctl.view.studio.short.manual.notice_kind = "warning";
        return;
    };
    let req = SaveClipProjectRequest {
        document_id: proj.document_id.clone(),
        expected_publication_revision: proj.publication_revision,
        next_edit_revision: proj.edit_revision + 1,
        start_us,
        end_us,
        crop: ClipCropRect {
            left,
            top,
            width,
            height,
        },
        preset_id: m.selected_preset_id.clone(),
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.short.manual.notice = "클립 개정 저장 중…".into();
    ctl.view.studio.short.manual.notice_kind = "info";
    worker.dispatch(StudioSlot::ShortClipSave, move |port| {
        StudioReply::ShortClipProject(port.save_clip_project(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn render_short<E: Engine>(ctl: &mut Controller<E>) {
    let m = &ctl.view.studio.short.manual;
    let Some(proj) = m.project.as_ref() else {
        return;
    };
    if !m.render_review_only {
        ctl.view.studio.short.manual.notice = "review_artifact_only 확인을 먼저 선택하세요.".into();
        ctl.view.studio.short.manual.notice_kind = "warning";
        return;
    }
    let req = RenderShortRequest {
        document_id: proj.document_id.clone(),
        publication_revision: proj.publication_revision,
        publication_sha256: proj.publication_sha256.clone(),
        review_artifact_only: true,
        idempotency_key: format!(
            "render-short-{}-{}",
            proj.document_id, proj.publication_revision
        ),
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.short.manual.notice = "숏폼 렌더 작업 제출 중…".into();
    ctl.view.studio.short.manual.notice_kind = "info";
    worker.dispatch(StudioSlot::ShortRenderJob, move |port| {
        StudioReply::ShortRendered(port.submit_render_short(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_presets<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<Vec<ClipPresetOption>, StudioError>,
) {
    ctl.view.studio.short.presets_loaded = true;
    if let Ok(presets) = res {
        if let Some(first) = presets.first()
            && !presets
                .iter()
                .any(|p| p.preset_id == ctl.view.studio.short.manual.selected_preset_id)
        {
            ctl.view.studio.short.manual.selected_preset_id = first.preset_id.clone();
        }
        ctl.view.studio.short.presets = presets;
    }
}

pub(super) fn handle_project<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ClipProjectSummary, StudioError>,
) {
    match res {
        Ok(proj) => {
            let m = &mut ctl.view.studio.short.manual;
            m.start_input = proj.start_us.to_string();
            m.end_input = proj.end_us.to_string();
            m.crop_x_input = proj.crop.left.to_string();
            m.crop_y_input = proj.crop.top.to_string();
            m.crop_w_input = proj.crop.width.to_string();
            m.crop_h_input = proj.crop.height.to_string();
            if !proj.preset_id.is_empty() {
                m.selected_preset_id = proj.preset_id.clone();
            }
            m.notice = format!(
                "프로젝트 {} 로드/저장 완료 (pub_rev: {}).",
                proj.document_id, proj.publication_revision
            );
            m.notice_kind = "info";
            m.project = Some(proj);
        }
        Err(err) => {
            ctl.view.studio.short.manual.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.short.manual.notice_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_rendered<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<JobDetail, StudioError>,
) {
    match res {
        Ok(job) => {
            ctl.view.studio.short.manual.notice = format!(
                "숏폼 작업 등록됨: {} ({})",
                job.summary.job_id, job.summary.state_label
            );
            ctl.view.studio.short.manual.notice_kind = "info";
            ctl.view.studio.short.manual.rendered_job = Some(job);
        }
        Err(err) => {
            ctl.view.studio.short.manual.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.short.manual.notice_kind = "danger";
        }
    }
}
