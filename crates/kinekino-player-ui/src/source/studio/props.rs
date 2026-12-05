//! Typed Meari prop definitions and prop builder for Studio views.
use super::{STUDIO_JOB_ROWS, STUDIO_MODEL_FILE_ROWS, STUDIO_MODEL_ROWS};
use crate::source::{Prop, View};
use kinekino_core::studio::{JobStatusFilter, StudioWorkspace};
use std::collections::BTreeMap;

fn tab(visible: bool) -> Prop {
    Prop::Text(if visible { "0" } else { "-1" }.to_owned())
}

fn t(s: &str) -> Prop {
    Prop::Text(s.to_owned())
}

pub fn prop_types() -> String {
    let mut s = String::from(
        " studioOpen: boolean; noStudio: boolean; studioRootClass: string; studioLayoutClass: string; studioTab: string; studioContext: string; studioInspectorClass: string; noStudioInspector: boolean; noStudioInspectorClose: boolean; noStudioInspectorToggle: boolean; studioInspectorToggleTab: string; studioInspectorTab: string; studioInspectorTitle: string; studioQueueFooterOpen: boolean; studioQueueFooterSummary: string; studioQueueFooterDetail: string; studioOverviewClass: string; noStudioOverview: boolean; noStudioOverviewMedia: boolean; noStudioOverviewInspector: boolean; studioOverviewTab: string; studioOverviewInspectorTab: string; studioOverviewSkipSummary: string; studioSkipStartValue: string; studioSkipEndValue: string; studioSkipClock: string; studioSkipInRangeText: string; studioSkipNotice: string; studioSkipMediaDisabled: boolean; studioSkipMediaTab: string; studioSkipApplyDisabled: boolean; studioSkipApplyTab: string; studioOverviewNotice: string; studioOverviewCapDetect: string; studioOverviewCapJobs: string; studioOverviewCapModels: string; studioOverviewCapExport: string; noStudioQueue: boolean; noStudioQueueInspector: boolean; studioQueueTab: string; jobFilterAll: boolean; jobFilterRunning: boolean; jobFilterNeedsInput: boolean; jobFilterFailed: boolean; jobFilterCompleted: boolean; studioQueueNoticeClass: string; studioQueueNotice: string; studioQueueEmpty: boolean; jobSelOp: string; jobSelId: string; jobDiagClass: string; jobSelState: string; jobDiagDetail: string; jobSelRevision: string; jobSelAttempt: string; jobSelSrcSha: string; jobSelOutPath: string; jobSelParams: string; jobRetryDisabled: boolean; jobCancelDisabled: boolean; jobRetryTab: string; jobCancelTab: string; jobCapHint: string; studioModelsClass: string; noStudioModels: boolean; noStudioModelsInspector: boolean; studioModelsTab: string; modelTaskAll: boolean; modelTaskAsr: boolean; modelTaskOcr: boolean; modelTaskSubject: boolean; modelTaskDepth: boolean; studioModelsNoticeClass: string; studioModelsNotice: string; modelCatalogSha: string; modelRuntimeAdmitted: string; modelLicensePerm: string; studioModelsEmpty: boolean; modelSelId: string; modelSelRepo: string; modelSelRev: string; modelSelFormat: string; modelSelLicense: string; modelSelIntegrity: string; modelVerifyDisabled: boolean; modelVerifyTab: string; studioExportClass: string; noStudioExport: boolean; noStudioExportInspector: boolean; studioExportTab: string; exportProjTitle: string; exportProjRev: string; exportProjSha: string; exportProjProposals: string; exportHasCollision: boolean; exportCollisionNotice: string; exportStatusClass: string; exportStatusNotice: string; exportReceiptText: string; exportProjId: string; exportPathPreview: string; studioExportPathValue: string; exportRunDisabled: boolean; exportRunTab: string; noStudioPlaceholder: boolean; noStudioPlaceholderInspector: boolean; studioPlaceholderTitle: string;",
    );
    for ws in StudioWorkspace::ALL {
        let wid = ws.id();
        if wid != "VIEW" {
            s.push_str(&format!(" studioNav{wid}Current: string;"));
        }
    }
    for i in 0..STUDIO_JOB_ROWS {
        s.push_str(&format!(
            " noJobRow{i}: boolean; jobRowSel{i}: string; jobRowTab{i}: string; jobRowOp{i}: string; jobRowId{i}: string; jobRowSrc{i}: string; jobRowBadge{i}: string; jobRowState{i}: string; jobRowOut{i}: string;"
        ));
    }
    for i in 0..STUDIO_MODEL_ROWS {
        s.push_str(&format!(
            " noModelRow{i}: boolean; modelRowSel{i}: string; modelRowTab{i}: string; modelRowId{i}: string; modelRowRepo{i}: string; modelRowRev{i}: string; modelRowTask{i}: string; modelRowFmt{i}: string;"
        ));
    }
    for i in 0..STUDIO_MODEL_FILE_ROWS {
        s.push_str(&format!(
            " noModelFile{i}: boolean; modelFilePath{i}: string; modelFileState{i}: string;"
        ));
    }
    s
}

pub fn insert_props(view: &View, out: &mut BTreeMap<String, Prop>) {
    let st = &view.studio;
    let open = st.open;
    let ws = st.workspace;
    let insp_open = open && st.inspector_open;
    let is_ov = open && ws == StudioWorkspace::Overview;
    let is_sub = open && ws == StudioWorkspace::Subtitles;
    let is_q = open && ws == StudioWorkspace::Queue;
    let is_m = open && ws == StudioWorkspace::Models;
    let is_ex = open && ws == StudioWorkspace::Export;
    let is_ph = open && !ws.is_implemented();

    out.insert("studioOpen".into(), Prop::Bool(open));
    out.insert("noStudio".into(), Prop::Bool(!open));
    out.insert(
        "studioRootClass".into(),
        t(if open {
            "kk-studio-root"
        } else {
            "kk-studio-root kk-studio-off"
        }),
    );
    out.insert(
        "studioLayoutClass".into(),
        t(if insp_open {
            "aw-studio-layout"
        } else {
            "aw-studio-layout kk-studio-inspector-off"
        }),
    );
    out.insert("studioTab".into(), tab(open));
    out.insert(
        "studioContext".into(),
        t(if view.title.is_empty() {
            ws.label()
        } else {
            &view.title
        }),
    );
    out.insert(
        "studioInspectorClass".into(),
        t(if insp_open {
            "aw-inspector-dock"
        } else {
            "aw-inspector-dock kk-studio-off"
        }),
    );
    out.insert("noStudioInspector".into(), Prop::Bool(!insp_open));
    out.insert("noStudioInspectorClose".into(), Prop::Bool(!insp_open));
    out.insert(
        "noStudioInspectorToggle".into(),
        Prop::Bool(!open || insp_open),
    );
    out.insert("studioInspectorToggleTab".into(), tab(open && !insp_open));
    out.insert("studioInspectorTab".into(), tab(insp_open));
    out.insert("studioInspectorTitle".into(), t(ws.label()));
    out.insert(
        "studioQueueFooterOpen".into(),
        Prop::Bool(open && st.queue_footer_open),
    );
    let q_count = st.queue.rows.len();
    out.insert(
        "studioQueueFooterSummary".into(),
        t(&if st.queue.loaded {
            format!("{q_count}개 작업")
        } else {
            "대기열 조회 전".into()
        }),
    );
    out.insert("studioQueueFooterDetail".into(), t(&st.queue.notice));
    for w in StudioWorkspace::ALL {
        let wid = w.id();
        out.insert(
            format!("studioNav{wid}Current"),
            t(if open && ws == w { "true" } else { "false" }),
        );
    }

    insert_overview(
        view,
        is_ov,
        insp_open && ws == StudioWorkspace::Overview,
        out,
    );
    super::subtitles::insert_props(
        view,
        is_sub,
        insp_open && ws == StudioWorkspace::Subtitles,
        out,
    );
    insert_queue(view, is_q, insp_open && ws == StudioWorkspace::Queue, out);
    insert_models(view, is_m, insp_open && ws == StudioWorkspace::Models, out);
    insert_export(view, is_ex, insp_open && ws == StudioWorkspace::Export, out);

    out.insert("noStudioPlaceholder".into(), Prop::Bool(!is_ph));
    out.insert(
        "noStudioPlaceholderInspector".into(),
        Prop::Bool(!(insp_open && !ws.is_implemented())),
    );
    out.insert("studioPlaceholderTitle".into(), t(ws.label()));
}

fn insert_overview(view: &View, active: bool, insp_active: bool, out: &mut BTreeMap<String, Prop>) {
    let st = &view.studio;
    let caps = &st.capabilities;
    let yn = |b: bool, label: &'static str| if b { label } else { "미지원 / 미연결" };
    let media_ok = active && view.has_media;
    let apply_ok = media_ok && st.overview.skip_in_range;
    out.insert(
        "studioOverviewClass".into(),
        t(if active {
            "aw-workspace kk-studio-panel"
        } else {
            "aw-workspace kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioOverview".into(), Prop::Bool(!active));
    out.insert(
        "noStudioOverviewMedia".into(),
        Prop::Bool(!active || !view.has_media),
    );
    out.insert("noStudioOverviewInspector".into(), Prop::Bool(!insp_active));
    out.insert("studioOverviewTab".into(), tab(active));
    out.insert("studioOverviewInspectorTab".into(), tab(insp_active));
    out.insert(
        "studioOverviewSkipSummary".into(),
        t(&st.overview.skip_summary),
    );
    out.insert(
        "studioSkipStartValue".into(),
        t(&st.overview.skip_start_input),
    );
    out.insert("studioSkipEndValue".into(), t(&st.overview.skip_end_input));
    out.insert("studioSkipClock".into(), t(&st.overview.skip_clock));
    out.insert(
        "studioSkipInRangeText".into(),
        t(if st.overview.skip_in_range {
            "현재 구간 내부 (건너뛰기 활성)"
        } else {
            "구간 외부"
        }),
    );
    out.insert("studioSkipNotice".into(), t(&st.overview.skip_notice));
    out.insert("studioSkipMediaDisabled".into(), Prop::Bool(!media_ok));
    out.insert("studioSkipMediaTab".into(), tab(media_ok));
    out.insert("studioSkipApplyDisabled".into(), Prop::Bool(!apply_ok));
    out.insert("studioSkipApplyTab".into(), tab(apply_ok));
    out.insert("studioOverviewNotice".into(), t(&st.overview.detect_notice));
    out.insert(
        "studioOverviewCapDetect".into(),
        t(yn(caps.segment_detection, "지원")),
    );
    out.insert(
        "studioOverviewCapJobs".into(),
        t(if caps.jobs_execution {
            "읽기 + 실행"
        } else if caps.jobs_read {
            "읽기 전용"
        } else {
            "미연결"
        }),
    );
    out.insert(
        "studioOverviewCapModels".into(),
        t(if caps.models_read {
            "읽기 + 검증"
        } else {
            "미연결"
        }),
    );
    out.insert(
        "studioOverviewCapExport".into(),
        t(yn(caps.projects_export, "새 파일 내보내기")),
    );
}

fn badge_class(state_key: &str) -> &'static str {
    match state_key {
        "needs_input" => "aw-badge aw-badge-warning",
        "failed" | "interrupted" => "aw-badge aw-badge-danger",
        "running" | "verifying" | "cancelling" => "aw-badge aw-badge-info",
        _ => "aw-badge",
    }
}

fn notice_class(kind: &str) -> &'static str {
    match kind {
        "warning" => "aw-notice aw-notice-warning",
        "danger" => "aw-notice aw-notice-danger",
        _ => "aw-notice aw-notice-info",
    }
}

fn insert_queue(view: &View, active: bool, insp_active: bool, out: &mut BTreeMap<String, Prop>) {
    let q = &view.studio.queue;
    let exec = view.studio.capabilities.jobs_execution;
    out.insert("noStudioQueue".into(), Prop::Bool(!active));
    out.insert("noStudioQueueInspector".into(), Prop::Bool(!insp_active));
    out.insert("studioQueueTab".into(), tab(active));
    out.insert(
        "jobFilterAll".into(),
        Prop::Bool(q.filter == JobStatusFilter::All),
    );
    out.insert(
        "jobFilterRunning".into(),
        Prop::Bool(q.filter == JobStatusFilter::Running),
    );
    out.insert(
        "jobFilterNeedsInput".into(),
        Prop::Bool(q.filter == JobStatusFilter::NeedsInput),
    );
    out.insert(
        "jobFilterFailed".into(),
        Prop::Bool(q.filter == JobStatusFilter::Failed),
    );
    out.insert(
        "jobFilterCompleted".into(),
        Prop::Bool(q.filter == JobStatusFilter::Completed),
    );
    out.insert(
        "studioQueueNoticeClass".into(),
        t(notice_class(q.notice_kind)),
    );
    out.insert("studioQueueNotice".into(), t(&q.notice));
    out.insert("studioQueueEmpty".into(), Prop::Bool(q.rows.is_empty()));

    for i in 0..STUDIO_JOB_ROWS {
        let row = q.rows.get(i);
        let sel = q.selected_index == Some(i);
        out.insert(format!("noJobRow{i}"), Prop::Bool(row.is_none()));
        out.insert(
            format!("jobRowSel{i}"),
            t(if sel { "true" } else { "false" }),
        );
        out.insert(format!("jobRowTab{i}"), tab(active && row.is_some()));
        out.insert(
            format!("jobRowOp{i}"),
            t(row.map_or("", |r| r.operation.as_str())),
        );
        out.insert(
            format!("jobRowId{i}"),
            t(row.map_or("", |r| r.job_id.as_str())),
        );
        out.insert(
            format!("jobRowSrc{i}"),
            t(row.map_or("", |r| r.source_label.as_str())),
        );
        out.insert(
            format!("jobRowBadge{i}"),
            t(row.map_or("aw-badge", |r| badge_class(&r.state_key))),
        );
        out.insert(
            format!("jobRowState{i}"),
            t(row.map_or("", |r| r.state_label.as_str())),
        );
        out.insert(
            format!("jobRowOut{i}"),
            t(row.and_then(|r| r.output_path.as_deref()).unwrap_or("—")),
        );
    }

    let detail = q.selected_detail.as_ref();
    let diag_class = match detail.map(|d| d.summary.state_key.as_str()) {
        Some("needs_input") => "aw-notice aw-notice-warning",
        Some("failed" | "interrupted") => "aw-notice aw-notice-danger",
        _ => "aw-notice aw-notice-info",
    };
    let can_retry = detail.is_some_and(|d| d.summary.can_retry(exec));
    let can_cancel = detail.is_some_and(|d| d.summary.can_cancel(exec));
    out.insert(
        "jobSelOp".into(),
        t(detail.map_or("선택된 작업 없음", |d| d.summary.operation.as_str())),
    );
    out.insert(
        "jobSelId".into(),
        t(detail.map_or("—", |d| d.summary.job_id.as_str())),
    );
    out.insert("jobDiagClass".into(), t(diag_class));
    out.insert(
        "jobSelState".into(),
        t(detail.map_or("—", |d| d.summary.state_label.as_str())),
    );
    out.insert(
        "jobDiagDetail".into(),
        t(detail
            .and_then(|d| d.failure_message.as_deref())
            .unwrap_or("실행 상태 기록을 확인하세요.")),
    );
    out.insert(
        "jobSelRevision".into(),
        t(&detail.map_or_else(|| "—".into(), |d| d.summary.revision.to_string())),
    );
    out.insert(
        "jobSelAttempt".into(),
        t(&detail.map_or_else(|| "—".into(), |d| d.summary.attempt.to_string())),
    );
    out.insert(
        "jobSelSrcSha".into(),
        t(detail.map_or("—", |d| d.source_sha256.as_str())),
    );
    out.insert(
        "jobSelOutPath".into(),
        t(detail
            .and_then(|d| d.summary.output_path.as_deref())
            .unwrap_or("—")),
    );
    out.insert(
        "jobSelParams".into(),
        t(detail.map_or("{}", |d| d.parameters_pretty.as_str())),
    );
    out.insert("jobRetryDisabled".into(), Prop::Bool(!can_retry));
    out.insert("jobCancelDisabled".into(), Prop::Bool(!can_cancel));
    out.insert("jobRetryTab".into(), tab(insp_active && can_retry));
    out.insert("jobCancelTab".into(), tab(insp_active && can_cancel));
    out.insert(
        "jobCapHint".into(),
        t(if exec {
            "재시도/취소는 CAS 리비전·시도 번호를 검증합니다."
        } else {
            "읽기 전용 작업 저장소입니다 (실행 호스트 미연결)."
        }),
    );
}

fn insert_models(view: &View, active: bool, insp_active: bool, out: &mut BTreeMap<String, Prop>) {
    let m = &view.studio.models;
    out.insert(
        "studioModelsClass".into(),
        t(if active {
            "aw-workspace kk-studio-panel"
        } else {
            "aw-workspace kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioModels".into(), Prop::Bool(!active));
    out.insert("noStudioModelsInspector".into(), Prop::Bool(!insp_active));
    out.insert("studioModelsTab".into(), tab(active));
    out.insert("modelTaskAll".into(), Prop::Bool(m.task_filter == "all"));
    out.insert("modelTaskAsr".into(), Prop::Bool(m.task_filter == "asr"));
    out.insert("modelTaskOcr".into(), Prop::Bool(m.task_filter == "ocr"));
    out.insert(
        "modelTaskSubject".into(),
        Prop::Bool(m.task_filter == "subject"),
    );
    out.insert(
        "modelTaskDepth".into(),
        Prop::Bool(m.task_filter == "depth"),
    );
    out.insert(
        "studioModelsNoticeClass".into(),
        t(notice_class(m.notice_kind)),
    );
    out.insert("studioModelsNotice".into(), t(&m.notice));
    out.insert(
        "modelCatalogSha".into(),
        t(if m.catalog_sha256.is_empty() {
            "—"
        } else {
            &m.catalog_sha256
        }),
    );
    out.insert(
        "modelRuntimeAdmitted".into(),
        t(if m.runtime_admitted { "true" } else { "false" }),
    );
    out.insert("modelLicensePerm".into(), t(&m.license_permission));
    out.insert("studioModelsEmpty".into(), Prop::Bool(m.rows.is_empty()));

    for i in 0..STUDIO_MODEL_ROWS {
        let row = m.rows.get(i);
        let sel = m.selected_index == Some(i);
        out.insert(format!("noModelRow{i}"), Prop::Bool(row.is_none()));
        out.insert(
            format!("modelRowSel{i}"),
            t(if sel { "true" } else { "false" }),
        );
        out.insert(format!("modelRowTab{i}"), tab(active && row.is_some()));
        out.insert(
            format!("modelRowId{i}"),
            t(row.map_or("", |r| r.model_id.as_str())),
        );
        out.insert(
            format!("modelRowRepo{i}"),
            t(row.map_or("", |r| r.repo_id.as_str())),
        );
        out.insert(
            format!("modelRowRev{i}"),
            t(row.map_or("", |r| r.revision.as_str())),
        );
        out.insert(
            format!("modelRowTask{i}"),
            t(row.map_or("", |r| r.task_label.as_str())),
        );
        out.insert(
            format!("modelRowFmt{i}"),
            t(row.map_or("", |r| r.format.as_str())),
        );
    }

    let detail = m.selected_detail.as_ref();
    let can_verify = detail.is_some() && view.studio.capabilities.models_verify;
    out.insert(
        "modelSelId".into(),
        t(detail.map_or("선택된 모델 없음", |d| d.summary.model_id.as_str())),
    );
    out.insert(
        "modelSelRepo".into(),
        t(detail.map_or("—", |d| d.summary.repo_id.as_str())),
    );
    out.insert(
        "modelSelRev".into(),
        t(detail.map_or("—", |d| d.summary.revision.as_str())),
    );
    out.insert(
        "modelSelFormat".into(),
        t(&detail.map_or_else(
            || "—".into(),
            |d| format!("{} / {}", d.summary.format, d.summary.quantization),
        )),
    );
    out.insert(
        "modelSelLicense".into(),
        t(&detail.map_or_else(
            || "—".into(),
            |d| format!("{} ({})", d.summary.license, d.summary.license_reference),
        )),
    );
    out.insert(
        "modelSelIntegrity".into(),
        t(detail.map_or("not_verified", |d| d.integrity_status.as_str())),
    );
    out.insert("modelVerifyDisabled".into(), Prop::Bool(!can_verify));
    out.insert("modelVerifyTab".into(), tab(insp_active && can_verify));

    for i in 0..STUDIO_MODEL_FILE_ROWS {
        let f = detail.and_then(|d| d.files.get(i));
        out.insert(format!("noModelFile{i}"), Prop::Bool(f.is_none()));
        out.insert(
            format!("modelFilePath{i}"),
            t(f.map_or("", |x| x.path.as_str())),
        );
        out.insert(
            format!("modelFileState{i}"),
            t(f.map_or("", |x| x.state.as_str())),
        );
    }
}

fn insert_export(view: &View, active: bool, insp_active: bool, out: &mut BTreeMap<String, Prop>) {
    let ex = &view.studio.export;
    let can_run = ex.summary.is_some() && !ex.output_path.trim().is_empty() && !ex.collision;
    out.insert(
        "studioExportClass".into(),
        t(if active {
            "aw-workspace kk-studio-panel"
        } else {
            "aw-workspace kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioExport".into(), Prop::Bool(!active));
    out.insert("noStudioExportInspector".into(), Prop::Bool(!insp_active));
    out.insert("studioExportTab".into(), tab(active));
    out.insert(
        "exportProjTitle".into(),
        t(ex.summary.as_ref().map_or("—", |s| s.title.as_str())),
    );
    out.insert(
        "exportProjRev".into(),
        t(&ex
            .summary
            .as_ref()
            .map_or_else(|| "—".into(), |s| s.revision.to_string())),
    );
    out.insert(
        "exportProjSha".into(),
        t(ex.summary
            .as_ref()
            .map_or("—", |s| s.revision_sha256.as_str())),
    );
    out.insert(
        "exportProjProposals".into(),
        t(&ex
            .summary
            .as_ref()
            .map_or_else(|| "—".into(), |s| s.proposal_count.to_string())),
    );
    out.insert("exportHasCollision".into(), Prop::Bool(ex.collision));
    out.insert("exportCollisionNotice".into(), t(&ex.collision_notice));
    out.insert("exportStatusClass".into(), t(notice_class(ex.status_kind)));
    out.insert("exportStatusNotice".into(), t(&ex.status_notice));
    out.insert(
        "exportReceiptText".into(),
        t(&ex.receipt.as_ref().map_or_else(
            || "내보내기 영수증 없음".into(),
            |r| {
                format!(
                    "경로: {} · SHA256: {} · {} bytes · collision_policy: {}",
                    r.output_path, r.output_sha256, r.output_bytes, r.collision_policy
                )
            },
        )),
    );
    out.insert(
        "exportProjId".into(),
        t(ex.summary.as_ref().map_or("—", |s| s.project_id.as_str())),
    );
    out.insert(
        "exportPathPreview".into(),
        t(if ex.output_path.is_empty() {
            "—"
        } else {
            &ex.output_path
        }),
    );
    out.insert("studioExportPathValue".into(), t(&ex.output_path));
    out.insert("exportRunDisabled".into(), Prop::Bool(!can_run));
    out.insert("exportRunTab".into(), tab(insp_active && can_run));
}
