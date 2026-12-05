//! Prop definitions and builder for Studio Short (`CLIP`).
use super::{
    STUDIO_SHORT_BATCH_ROWS, STUDIO_SHORT_PRESETS, STUDIO_SHORT_REC_ITEMS, STUDIO_SHORT_REC_ROWS,
};
use crate::source::studio::props::{notice_class, t, tab};
use crate::source::{Prop, View};
use kinekino_core::studio::ShortTab;
use std::collections::BTreeMap;

pub fn prop_types() -> String {
    let mut s = String::from(
        " studioShortClass: string; noStudioShort: boolean; noStudioShortInspector: boolean; studioShortTab: string; noStudioShortMedia: boolean; shortTabManualSel: string; shortTabRecSel: string; shortTabBatchSel: string; shortTabManualState: string; shortTabRecState: string; shortTabBatchState: string; studioShortManualClass: string; noStudioShortManual: boolean; studioShortManualTab: string; studioShortRecClass: string; noStudioShortRec: boolean; studioShortRecTab: string; studioShortBatchClass: string; noStudioShortBatch: boolean; studioShortBatchTab: string; shortProjIdValue: string; shortStartValue: string; shortEndValue: string; shortCropXValue: string; shortCropYValue: string; shortCropWValue: string; shortCropHValue: string; shortProjInspectDisabled: boolean; shortProjInspectTab: string; shortProjSaveDisabled: boolean; shortProjSaveTab: string; shortReviewOnly: boolean; shortRenderDisabled: boolean; shortRenderTab: string; shortManualNoticeClass: string; shortManualNotice: string; shortProjMeta: string; shortPresetSummary: string; shortRecNoticeClass: string; shortRecNotice: string; shortRecEmpty: boolean; shortRecItemsEmpty: boolean; shortHighlightTitleValue: string; shortRecSaveDisabled: boolean; shortRecSaveTab: string; shortRecAcceptDisabled: boolean; shortRecAcceptTab: string; shortRecApplyDisabled: boolean; shortRecApplyTab: string; shortRecReviewBadge: string; shortBatchIdValue: string; shortBatchInspectDisabled: boolean; shortBatchInspectTab: string; shortBatchMutateDisabled: boolean; shortBatchMutateTab: string; shortBatchSummary: string; shortBatchEmpty: boolean; shortBatchNoticeClass: string; shortBatchNotice: string; shortInspTitle: string; shortInspCapClip: string; shortInspCapRender: string; shortInspCapBatch: string;",
    );
    for i in 0..STUDIO_SHORT_PRESETS {
        s.push_str(&format!(
            " noShortPreset{i}: boolean; shortPresetSel{i}: boolean; shortPresetTab{i}: string; shortPresetLabel{i}: string;"
        ));
    }
    for i in 0..STUDIO_SHORT_REC_ROWS {
        s.push_str(&format!(
            " noShortRecRow{i}: boolean; shortRecRowSel{i}: string; shortRecRowTab{i}: string; shortRecRowTitle{i}: string; shortRecRowMeta{i}: string;"
        ));
    }
    for i in 0..STUDIO_SHORT_REC_ITEMS {
        s.push_str(&format!(
            " noShortRecItem{i}: boolean; shortRecItemSel{i}: string; shortRecItemTab{i}: string; shortRecItemTitle{i}: string; shortRecItemRange{i}: string; shortRecItemRefs{i}: string;"
        ));
    }
    for i in 0..STUDIO_SHORT_BATCH_ROWS {
        s.push_str(&format!(
            " noShortBatchRow{i}: boolean; shortBatchItemId{i}: string; shortBatchOp{i}: string; shortBatchState{i}: string; shortBatchErr{i}: string;"
        ));
    }
    s
}

pub fn insert_props(
    view: &View,
    active: bool,
    insp_active: bool,
    out: &mut BTreeMap<String, Prop>,
) {
    let sh = &view.studio.short;
    let caps = &view.studio.capabilities;
    let man_on = active && sh.tab == ShortTab::Manual;
    let rec_on = active && sh.tab == ShortTab::Recommend;
    let bat_on = active && sh.tab == ShortTab::Batch;
    let cls = |on: bool, base: &str| {
        if on {
            base.to_owned()
        } else {
            format!("{base} kk-studio-off")
        }
    };

    out.insert(
        "studioShortClass".into(),
        t(&cls(active, "aw-workspace kk-studio-panel")),
    );
    out.insert("noStudioShort".into(), Prop::Bool(!active));
    out.insert("noStudioShortInspector".into(), Prop::Bool(!insp_active));
    out.insert("studioShortTab".into(), tab(active));
    out.insert(
        "noStudioShortMedia".into(),
        Prop::Bool(!(man_on || rec_on) || !view.has_media),
    );

    for (k, cand) in [
        ("Manual", ShortTab::Manual),
        ("Rec", ShortTab::Recommend),
        ("Batch", ShortTab::Batch),
    ] {
        let on = sh.tab == cand;
        out.insert(
            format!("shortTab{k}Sel"),
            t(if on { "true" } else { "false" }),
        );
        out.insert(
            format!("shortTab{k}State"),
            t(if on { "active" } else { "inactive" }),
        );
    }

    out.insert(
        "studioShortManualClass".into(),
        t(&cls(man_on, "kk-studio-subpanel kk-studio-panel")),
    );
    out.insert("noStudioShortManual".into(), Prop::Bool(!man_on));
    out.insert("studioShortManualTab".into(), tab(man_on));

    out.insert(
        "studioShortRecClass".into(),
        t(&cls(rec_on, "kk-studio-subpanel kk-studio-panel")),
    );
    out.insert("noStudioShortRec".into(), Prop::Bool(!rec_on));
    out.insert("studioShortRecTab".into(), tab(rec_on));

    out.insert(
        "studioShortBatchClass".into(),
        t(&cls(bat_on, "kk-studio-subpanel kk-studio-panel")),
    );
    out.insert("noStudioShortBatch".into(), Prop::Bool(!bat_on));
    out.insert("studioShortBatchTab".into(), tab(bat_on));

    insert_manual_props(view, man_on, out);
    insert_recommend_props(view, rec_on, out);
    insert_batch_props(view, bat_on, out);

    out.insert("shortInspTitle".into(), t(sh.tab.label()));
    out.insert(
        "shortInspCapClip".into(),
        t(if caps.clip_projects {
            "연결됨 (--clip-project-root)"
        } else {
            "미연결 (--clip-project-root)"
        }),
    );
    out.insert(
        "shortInspCapRender".into(),
        t(if caps.render_short_job {
            "Jobs 실행 가능 (review_artifact_only)"
        } else {
            "미지원 (실행 호스트 --job-endpoint 필요)"
        }),
    );
    out.insert(
        "shortInspCapBatch".into(),
        t(if caps.job_batches {
            "연결됨 (--job-endpoint)"
        } else {
            "미연결 (동일 루트 Jobs 호스트 필요)"
        }),
    );
}

fn insert_manual_props(view: &View, man_on: bool, out: &mut BTreeMap<String, Prop>) {
    let sh = &view.studio.short;
    let m = &sh.manual;
    let caps = &view.studio.capabilities;
    out.insert("shortProjIdValue".into(), t(&m.project_id_input));
    out.insert("shortStartValue".into(), t(&m.start_input));
    out.insert("shortEndValue".into(), t(&m.end_input));
    out.insert("shortCropXValue".into(), t(&m.crop_x_input));
    out.insert("shortCropYValue".into(), t(&m.crop_y_input));
    out.insert("shortCropWValue".into(), t(&m.crop_w_input));
    out.insert("shortCropHValue".into(), t(&m.crop_h_input));

    let can_inspect = man_on && caps.clip_projects && !m.project_id_input.trim().is_empty();
    let can_save = man_on && caps.clip_projects && m.project.is_some();
    let can_render = man_on && caps.render_short_job && m.project.is_some() && m.render_review_only;
    out.insert("shortProjInspectDisabled".into(), Prop::Bool(!can_inspect));
    out.insert("shortProjInspectTab".into(), tab(can_inspect));
    out.insert("shortProjSaveDisabled".into(), Prop::Bool(!can_save));
    out.insert("shortProjSaveTab".into(), tab(can_save));
    out.insert("shortReviewOnly".into(), Prop::Bool(m.render_review_only));
    out.insert("shortRenderDisabled".into(), Prop::Bool(!can_render));
    out.insert("shortRenderTab".into(), tab(can_render));
    out.insert(
        "shortManualNoticeClass".into(),
        t(notice_class(m.notice_kind)),
    );
    out.insert("shortManualNotice".into(), t(&m.notice));
    out.insert(
        "shortProjMeta".into(),
        t(&m.project.as_ref().map_or_else(
            || "로드된 숏폼 프로젝트 없음".into(),
            |p| {
                format!(
                    "{} · pub_rev: {} · edit_rev: {} · {}..{} µs",
                    p.document_id, p.publication_revision, p.edit_revision, p.start_us, p.end_us
                )
            },
        )),
    );
    out.insert(
        "shortPresetSummary".into(),
        t(&sh
            .presets
            .iter()
            .find(|p| p.preset_id == m.selected_preset_id)
            .map_or_else(
                || "내장 프리셋 조회 전".into(),
                |p| {
                    format!(
                        "{} ({}×{} · engine_verified: {})",
                        p.preset_id, p.width, p.height, p.engine_availability_verified
                    )
                },
            )),
    );
    for i in 0..STUDIO_SHORT_PRESETS {
        let p = sh.presets.get(i);
        let sel = p.is_some_and(|x| x.preset_id == m.selected_preset_id);
        out.insert(format!("noShortPreset{i}"), Prop::Bool(p.is_none()));
        out.insert(format!("shortPresetSel{i}"), Prop::Bool(sel));
        out.insert(format!("shortPresetTab{i}"), tab(man_on && p.is_some()));
        out.insert(
            format!("shortPresetLabel{i}"),
            t(p.map_or("", |x| x.label.as_str())),
        );
    }
}

fn insert_recommend_props(view: &View, rec_on: bool, out: &mut BTreeMap<String, Prop>) {
    let r = &view.studio.short.recommend;
    out.insert("shortRecNoticeClass".into(), t(notice_class(r.notice_kind)));
    out.insert("shortRecNotice".into(), t(&r.notice));
    out.insert("shortRecEmpty".into(), Prop::Bool(r.rows.is_empty()));
    let items = r.detail.as_ref().map_or(&[][..], |d| d.items.as_slice());
    out.insert("shortRecItemsEmpty".into(), Prop::Bool(items.is_empty()));
    out.insert("shortHighlightTitleValue".into(), t(&r.title_input));

    let can_save = rec_on && r.detail.is_some() && r.selected_item.is_some();
    let can_accept = rec_on
        && r.detail
            .as_ref()
            .is_some_and(|d| d.draft_state == "editable");
    let can_apply = rec_on
        && r.selected_item
            .and_then(|idx| items.get(idx))
            .is_some_and(|item| item.start_us.is_some() && item.end_us.is_some());
    out.insert("shortRecSaveDisabled".into(), Prop::Bool(!can_save));
    out.insert("shortRecSaveTab".into(), tab(can_save));
    out.insert("shortRecAcceptDisabled".into(), Prop::Bool(!can_accept));
    out.insert("shortRecAcceptTab".into(), tab(can_accept));
    out.insert("shortRecApplyDisabled".into(), Prop::Bool(!can_apply));
    out.insert("shortRecApplyTab".into(), tab(can_apply));
    out.insert(
        "shortRecReviewBadge".into(),
        t(
            if r.detail
                .as_ref()
                .and_then(|d| d.acceptance.as_ref())
                .is_some()
            {
                "수락됨 (automatic_application: false)"
            } else {
                "Unreviewed"
            },
        ),
    );
    for i in 0..STUDIO_SHORT_REC_ROWS {
        let row = r.rows.get(i);
        let sel = r.selected_row == Some(i);
        out.insert(format!("noShortRecRow{i}"), Prop::Bool(row.is_none()));
        out.insert(
            format!("shortRecRowSel{i}"),
            t(if sel { "true" } else { "false" }),
        );
        out.insert(format!("shortRecRowTab{i}"), tab(rec_on && row.is_some()));
        out.insert(
            format!("shortRecRowTitle{i}"),
            t(row.map_or("", |x| x.proposal_id.as_str())),
        );
        out.insert(
            format!("shortRecRowMeta{i}"),
            t(&row.map_or_else(String::new, |x| {
                format!("rev {} · {}건", x.draft_revision, x.typed_item_count)
            })),
        );
    }
    for i in 0..STUDIO_SHORT_REC_ITEMS {
        let item = items.get(i);
        let sel = r.selected_item == Some(i);
        out.insert(format!("noShortRecItem{i}"), Prop::Bool(item.is_none()));
        out.insert(
            format!("shortRecItemSel{i}"),
            t(if sel { "true" } else { "false" }),
        );
        out.insert(format!("shortRecItemTab{i}"), tab(rec_on && item.is_some()));
        out.insert(
            format!("shortRecItemTitle{i}"),
            t(item.map_or("", |x| x.title.as_str())),
        );
        out.insert(
            format!("shortRecItemRange{i}"),
            t(item.map_or("", |x| x.time_range_label.as_str())),
        );
        out.insert(
            format!("shortRecItemRefs{i}"),
            t(&item.map_or_else(String::new, |x| x.source_refs.join(", "))),
        );
    }
}

fn insert_batch_props(view: &View, bat_on: bool, out: &mut BTreeMap<String, Prop>) {
    let b = &view.studio.short.batch;
    let caps = &view.studio.capabilities;
    out.insert("shortBatchIdValue".into(), t(&b.batch_id_input));
    let can_inspect = bat_on && caps.job_batches && !b.batch_id_input.trim().is_empty();
    let can_mutate = bat_on && caps.job_batches && b.snapshot.is_some();
    out.insert("shortBatchInspectDisabled".into(), Prop::Bool(!can_inspect));
    out.insert("shortBatchInspectTab".into(), tab(can_inspect));
    out.insert("shortBatchMutateDisabled".into(), Prop::Bool(!can_mutate));
    out.insert("shortBatchMutateTab".into(), tab(can_mutate));
    out.insert(
        "shortBatchSummary".into(),
        t(&b.snapshot.as_ref().map_or_else(
            || "일괄 작업이 로드되지 않았습니다.".into(),
            |s| {
                format!(
                    "{} · rev {} · {}건 · {}",
                    s.batch_id, s.revision, s.total, s.states_summary
                )
            },
        )),
    );
    let entries = b
        .snapshot
        .as_ref()
        .map_or(&[][..], |s| s.entries.as_slice());
    out.insert("shortBatchEmpty".into(), Prop::Bool(entries.is_empty()));
    out.insert(
        "shortBatchNoticeClass".into(),
        t(notice_class(b.notice_kind)),
    );
    out.insert("shortBatchNotice".into(), t(&b.notice));
    for i in 0..STUDIO_SHORT_BATCH_ROWS {
        let e = entries.get(i);
        out.insert(format!("noShortBatchRow{i}"), Prop::Bool(e.is_none()));
        out.insert(
            format!("shortBatchItemId{i}"),
            t(e.map_or("", |x| x.item_id.as_str())),
        );
        out.insert(
            format!("shortBatchOp{i}"),
            t(e.map_or("", |x| x.operation.as_str())),
        );
        out.insert(
            format!("shortBatchState{i}"),
            t(e.map_or("", |x| x.state_label.as_str())),
        );
        out.insert(
            format!("shortBatchErr{i}"),
            t(e.and_then(|x| x.error_message.as_deref()).unwrap_or("—")),
        );
    }
}
