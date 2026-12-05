//! Typed Meari prop definitions and prop builder for Studio views.
use super::props_catalog::{insert_export, insert_models, insert_queue};
use super::{STUDIO_JOB_ROWS, STUDIO_MODEL_FILE_ROWS, STUDIO_MODEL_ROWS};
use crate::source::{Prop, View};
use kinekino_core::studio::StudioWorkspace;
use std::collections::BTreeMap;

pub(super) fn tab(visible: bool) -> Prop {
    Prop::Text(if visible { "0" } else { "-1" }.to_owned())
}

pub(super) fn t(s: &str) -> Prop {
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
    let is_subj = open && ws == StudioWorkspace::Subject;
    let is_frame = open && ws == StudioWorkspace::Snapshot;
    let is_short = open && ws == StudioWorkspace::Short;
    let is_cards = open && ws == StudioWorkspace::Cards;
    let is_a2d = open && ws == StudioWorkspace::Asset2d;
    let is_proj = open && ws == StudioWorkspace::Projection;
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
    super::subject::insert_props(
        view,
        is_subj,
        insp_open && ws == StudioWorkspace::Subject,
        out,
    );
    super::frame::insert_props(
        view,
        is_frame,
        insp_open && ws == StudioWorkspace::Snapshot,
        out,
    );
    super::short::insert_props(
        view,
        is_short,
        insp_open && ws == StudioWorkspace::Short,
        out,
    );
    super::cards::insert_props(
        view,
        is_cards,
        insp_open && ws == StudioWorkspace::Cards,
        out,
    );
    super::asset2d::insert_props(
        view,
        is_a2d,
        insp_open && ws == StudioWorkspace::Asset2d,
        out,
    );
    super::projection::insert_props(
        view,
        is_proj,
        insp_open && ws == StudioWorkspace::Projection,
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

pub(super) fn badge_class(state_key: &str) -> &'static str {
    match state_key {
        "needs_input" => "aw-badge aw-badge-warning",
        "failed" | "interrupted" => "aw-badge aw-badge-danger",
        "running" | "verifying" | "cancelling" => "aw-badge aw-badge-info",
        _ => "aw-badge",
    }
}

pub(super) fn notice_class(kind: &str) -> &'static str {
    match kind {
        "warning" => "aw-notice aw-notice-warning",
        "danger" => "aw-notice aw-notice-danger",
        _ => "aw-notice aw-notice-info",
    }
}
