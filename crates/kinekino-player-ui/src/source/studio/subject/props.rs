//! Typed Meari prop definitions and prop builder for Studio Subject (`OBJ`).
use super::SubjectUiTool;
use crate::source::{
    Prop, View,
    studio::props::{notice_class, t, tab},
};
use kinekino_core::studio::{MaskReviewStateDto, SubjectViewMode};
use std::collections::BTreeMap;

pub fn prop_types() -> String {
    " studioSubjectClass: string; noStudioSubject: boolean; noStudioSubjectInspector: boolean; studioSubjectTab: string; studioSubjectInspTab: string; subjViewOrig: boolean; subjViewMask: boolean; subjViewComp: boolean; subjOutlineOn: boolean; subjToolPointer: boolean; subjToolInclude: boolean; subjToolExclude: boolean; subjToolBrushAdd: boolean; subjToolEraser: boolean; subjToolPan: boolean; subjToolZoom: boolean; subjZoomText: string; subjHasCanvas: boolean; subjSrcValue: string; subjMaskOutValue: string; subjModelValue: string; subjPointXValue: string; subjPointYValue: string; subjBrushRadiusValue: string; subjCollision: boolean; subjCaptureDisabled: boolean; subjCaptureTab: string; subjConfirmPressed: boolean; subjRunDisabled: boolean; subjRunTab: string; subjCancelDisabled: boolean; subjCancelTab: string; subjSaveMaskDisabled: boolean; subjSaveMaskTab: string; subjUndoDisabled: boolean; subjUndoTab: string; subjTrackId: string; subjCoverageText: string; subjPolygonText: string; subjBoundsText: string; subjReviewBadge: string; subjBackendMeta: string; subjNoticeClass: string; subjNotice: string; subjCapSeg: string; subjCapRefine: string;".into()
}

pub fn insert_props(
    view: &View,
    active: bool,
    insp_active: bool,
    out: &mut BTreeMap<String, Prop>,
) {
    let st = &view.studio;
    let sb = &st.subject;
    let caps = &st.capabilities;
    out.insert(
        "studioSubjectClass".into(),
        t(if active {
            "aw-workspace kk-studio-panel"
        } else {
            "aw-workspace kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioSubject".into(), Prop::Bool(!active));
    out.insert("noStudioSubjectInspector".into(), Prop::Bool(!insp_active));
    out.insert("studioSubjectTab".into(), tab(active));
    out.insert("studioSubjectInspTab".into(), tab(insp_active));

    out.insert(
        "subjViewOrig".into(),
        Prop::Bool(sb.view_mode == SubjectViewMode::Original),
    );
    out.insert(
        "subjViewMask".into(),
        Prop::Bool(sb.view_mode == SubjectViewMode::Mask),
    );
    out.insert(
        "subjViewComp".into(),
        Prop::Bool(sb.view_mode == SubjectViewMode::Composite),
    );
    out.insert("subjOutlineOn".into(), Prop::Bool(sb.show_outline));

    out.insert(
        "subjToolPointer".into(),
        Prop::Bool(sb.tool == SubjectUiTool::Pointer),
    );
    out.insert(
        "subjToolInclude".into(),
        Prop::Bool(sb.tool == SubjectUiTool::IncludePoint),
    );
    out.insert(
        "subjToolExclude".into(),
        Prop::Bool(sb.tool == SubjectUiTool::ExcludePoint),
    );
    out.insert(
        "subjToolBrushAdd".into(),
        Prop::Bool(sb.tool == SubjectUiTool::BrushAdd),
    );
    out.insert(
        "subjToolEraser".into(),
        Prop::Bool(sb.tool == SubjectUiTool::Eraser),
    );
    out.insert(
        "subjToolPan".into(),
        Prop::Bool(sb.tool == SubjectUiTool::Pan),
    );
    out.insert(
        "subjToolZoom".into(),
        Prop::Bool(sb.tool == SubjectUiTool::Zoom),
    );
    out.insert("subjZoomText".into(), t(&format!("{}%", sb.zoom_pct)));
    out.insert(
        "subjHasCanvas".into(),
        Prop::Bool(active && sb.active_preview_image().is_some()),
    );

    out.insert("subjSrcValue".into(), t(&sb.source_path));
    out.insert("subjMaskOutValue".into(), t(&sb.output_mask_path));
    out.insert("subjModelValue".into(), t(&sb.model));
    out.insert("subjPointXValue".into(), t(&sb.point_x_input));
    out.insert("subjPointYValue".into(), t(&sb.point_y_input));
    out.insert("subjBrushRadiusValue".into(), t(&sb.brush_radius_input));
    out.insert("subjCollision".into(), Prop::Bool(sb.collision));

    let cap_ok = active && view.has_media && caps.frame_capture;
    out.insert("subjCaptureDisabled".into(), Prop::Bool(!cap_ok));
    out.insert("subjCaptureTab".into(), tab(cap_ok));

    out.insert("subjConfirmPressed".into(), Prop::Bool(sb.confirmed));
    let run_ok = insp_active && caps.subject_segmentation && !sb.collision;
    out.insert("subjRunDisabled".into(), Prop::Bool(!run_ok));
    out.insert("subjRunTab".into(), tab(run_ok));

    let cancel_ok = insp_active && sb.running;
    out.insert("subjCancelDisabled".into(), Prop::Bool(!cancel_ok));
    out.insert("subjCancelTab".into(), tab(cancel_ok));

    let save_ok = insp_active
        && caps.subject_mask_refine
        && !sb.source_path.trim().is_empty()
        && !sb.output_mask_path.trim().is_empty()
        && !sb.collision;
    out.insert("subjSaveMaskDisabled".into(), Prop::Bool(!save_ok));
    out.insert("subjSaveMaskTab".into(), tab(save_ok));

    let undo_ok = active && !sb.strokes.is_empty();
    out.insert("subjUndoDisabled".into(), Prop::Bool(!undo_ok));
    out.insert("subjUndoTab".into(), tab(undo_ok));

    out.insert(
        "subjTrackId".into(),
        t(if sb.track_id.is_empty() {
            "—"
        } else {
            &sb.track_id
        }),
    );
    out.insert(
        "subjCoverageText".into(),
        t(&if sb.has_result {
            format!("피복률 {:.1}% (coverage)", sb.coverage * 100.0)
        } else {
            "—".into()
        }),
    );
    out.insert(
        "subjPolygonText".into(),
        t(&if sb.has_result {
            format!("{} 꼭짓점", sb.polygon_count)
        } else {
            "—".into()
        }),
    );
    out.insert(
        "subjBoundsText".into(),
        t(&sb.bounds_px.map_or_else(
            || "—".into(),
            |b| format!("({}, {}) {}×{}", b.x, b.y, b.width, b.height),
        )),
    );
    out.insert(
        "subjReviewBadge".into(),
        t(match sb.review_state {
            MaskReviewStateDto::Unreviewed => "Unreviewed (미검토)",
            MaskReviewStateDto::NeedsReview => "NeedsReview",
            MaskReviewStateDto::Confirmed => "Confirmed",
        }),
    );
    out.insert(
        "subjBackendMeta".into(),
        t(&if sb.backend.is_empty() {
            "미실행".into()
        } else {
            format!(
                "{} / {} (${:.4})",
                sb.backend,
                sb.model,
                sb.cost_estimate_usd.unwrap_or(0.0)
            )
        }),
    );
    out.insert("subjNoticeClass".into(), t(notice_class(sb.notice_kind)));
    out.insert("subjNotice".into(), t(&sb.notice));
    out.insert(
        "subjCapSeg".into(),
        t(if caps.subject_segmentation {
            "지원 (동의·비용가드)"
        } else {
            "미연결 (--mock-inference)"
        }),
    );
    out.insert(
        "subjCapRefine".into(),
        t(if caps.subject_mask_refine {
            "지원"
        } else {
            "미연결"
        }),
    );
}
