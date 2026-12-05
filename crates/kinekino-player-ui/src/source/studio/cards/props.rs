//! Prop definitions and builder for Studio Cards (`CARD`).
use super::{STUDIO_CARDS_ITEMS, STUDIO_CARDS_PROP_ROWS};
use crate::source::studio::props::{notice_class, t, tab};
use crate::source::{Prop, View};
use std::collections::BTreeMap;

pub fn prop_types() -> String {
    let mut s = String::from(
        " studioCardsClass: string; noStudioCards: boolean; noStudioCardsInspector: boolean; studioCardsTab: string; cardsPropEmpty: boolean; cardsDeckEmpty: boolean; cardsCounter: string; cardsPreviewFront: string; cardsPreviewBack: string; cardsPreviewRefs: string; cardsReviewBadge: string; cardsFrontValue: string; cardsBackValue: string; cardsProjIdValue: string; cardsFramePathValue: string; cardsOutPathValue: string; cardsFrameMeta: string; cardsReviewOnly: boolean; cardsAddDisabled: boolean; cardsAddTab: string; cardsEditDisabled: boolean; cardsEditTab: string; cardsUndoDisabled: boolean; cardsUndoTab: string; cardsPropSaveDisabled: boolean; cardsPropSaveTab: string; cardsPropAcceptDisabled: boolean; cardsPropAcceptTab: string; cardsProjInspectDisabled: boolean; cardsProjInspectTab: string; cardsProjSaveDisabled: boolean; cardsProjSaveTab: string; cardsExportPngDisabled: boolean; cardsExportPngTab: string; cardsExportBundleDisabled: boolean; cardsExportBundleTab: string; cardsNoticeClass: string; cardsNotice: string; cardsReceiptText: string; cardsCapProj: string; cardsCapReviewPng: string; cardsCapBundle: string;",
    );
    for i in 0..STUDIO_CARDS_PROP_ROWS {
        s.push_str(&format!(
            " noCardsPropRow{i}: boolean; cardsPropRowSel{i}: string; cardsPropRowTab{i}: string; cardsPropRowTitle{i}: string; cardsPropRowMeta{i}: string;"
        ));
    }
    for i in 0..STUDIO_CARDS_ITEMS {
        s.push_str(&format!(
            " noCardsItem{i}: boolean; cardsItemSel{i}: string; cardsItemTab{i}: string; cardsItemTitle{i}: string; cardsItemRole{i}: string;"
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
    let ca = &view.studio.cards;
    let caps = &view.studio.capabilities;
    out.insert(
        "studioCardsClass".into(),
        t(if active {
            "aw-workspace kk-studio-panel"
        } else {
            "aw-workspace kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioCards".into(), Prop::Bool(!active));
    out.insert("noStudioCardsInspector".into(), Prop::Bool(!insp_active));
    out.insert("studioCardsTab".into(), tab(active));
    out.insert("cardsPropEmpty".into(), Prop::Bool(ca.proposals.is_empty()));
    out.insert("cardsDeckEmpty".into(), Prop::Bool(ca.deck.is_empty()));

    let total = ca.deck.len();
    let cur = ca.selected_card.map_or(0, |i| i + 1);
    out.insert("cardsCounter".into(), t(&format!("{cur} / {total}")));

    let sel_card = ca.selected_card.and_then(|i| ca.deck.get(i));
    out.insert(
        "cardsPreviewFront".into(),
        t(if ca.front_input.is_empty() {
            "선택된 카드가 없습니다"
        } else {
            &ca.front_input
        }),
    );
    out.insert(
        "cardsPreviewBack".into(),
        t(if ca.back_input.is_empty() {
            "카드 제안이나 저장된 카드 프로젝트를 불러오세요."
        } else {
            &ca.back_input
        }),
    );
    out.insert(
        "cardsPreviewRefs".into(),
        t(&sel_card.map_or_else(
            || "근거 큐 없음".into(),
            |c| {
                if c.source_refs.is_empty() {
                    "수동 카드".into()
                } else {
                    format!(
                        "근거: {} ({})",
                        c.source_refs.join(", "),
                        c.time_range_label
                    )
                }
            },
        )),
    );
    let accepted = ca
        .proposal_detail
        .as_ref()
        .and_then(|d| d.acceptance.as_ref())
        .is_some();
    out.insert(
        "cardsReviewBadge".into(),
        t(if accepted {
            "수락됨 (quality_approved: false)"
        } else {
            "Unreviewed"
        }),
    );

    out.insert("cardsFrontValue".into(), t(&ca.front_input));
    out.insert("cardsBackValue".into(), t(&ca.back_input));
    out.insert("cardsProjIdValue".into(), t(&ca.project_id_input));
    out.insert("cardsFramePathValue".into(), t(&ca.frame_path_input));
    out.insert("cardsOutPathValue".into(), t(&ca.output_path_input));
    out.insert(
        "cardsFrameMeta".into(),
        t(&if ca.frame_sha256.is_empty() {
            "프레임 SHA256 미검사".into()
        } else {
            format!(
                "SHA256: {}…",
                ca.frame_sha256.get(..16).unwrap_or(&ca.frame_sha256)
            )
        }),
    );
    out.insert(
        "cardsReviewOnly".into(),
        Prop::Bool(ca.review_artifact_only),
    );

    let has_sel = active && sel_card.is_some();
    let has_undo = active && !ca.undo_stack.is_empty();
    let can_prop_save = active && ca.proposal_detail.is_some() && !ca.deck.is_empty();
    let can_prop_accept = active
        && ca
            .proposal_detail
            .as_ref()
            .is_some_and(|d| d.draft_state == "editable");
    let can_proj_inspect = active && caps.card_projects && !ca.project_id_input.trim().is_empty();
    let can_proj_save = active && caps.card_projects && ca.project.is_some();
    let can_export_png = active
        && caps.card_review_png
        && accepted
        && !ca.frame_sha256.is_empty()
        && !ca.output_path_input.trim().is_empty();
    let can_export_bundle = active && caps.export_cards_job && ca.project.is_some();

    out.insert("cardsAddDisabled".into(), Prop::Bool(!active));
    out.insert("cardsAddTab".into(), tab(active));
    out.insert("cardsEditDisabled".into(), Prop::Bool(!has_sel));
    out.insert("cardsEditTab".into(), tab(has_sel));
    out.insert("cardsUndoDisabled".into(), Prop::Bool(!has_undo));
    out.insert("cardsUndoTab".into(), tab(has_undo));
    out.insert("cardsPropSaveDisabled".into(), Prop::Bool(!can_prop_save));
    out.insert("cardsPropSaveTab".into(), tab(can_prop_save));
    out.insert(
        "cardsPropAcceptDisabled".into(),
        Prop::Bool(!can_prop_accept),
    );
    out.insert("cardsPropAcceptTab".into(), tab(can_prop_accept));
    out.insert(
        "cardsProjInspectDisabled".into(),
        Prop::Bool(!can_proj_inspect),
    );
    out.insert("cardsProjInspectTab".into(), tab(can_proj_inspect));
    out.insert("cardsProjSaveDisabled".into(), Prop::Bool(!can_proj_save));
    out.insert("cardsProjSaveTab".into(), tab(can_proj_save));
    out.insert("cardsExportPngDisabled".into(), Prop::Bool(!can_export_png));
    out.insert("cardsExportPngTab".into(), tab(can_export_png));
    out.insert(
        "cardsExportBundleDisabled".into(),
        Prop::Bool(!can_export_bundle),
    );
    out.insert("cardsExportBundleTab".into(), tab(can_export_bundle));

    out.insert("cardsNoticeClass".into(), t(notice_class(ca.notice_kind)));
    out.insert("cardsNotice".into(), t(&ca.notice));
    out.insert(
        "cardsReceiptText".into(),
        t(&ca.review_receipt.as_ref().map_or_else(
            || "생성된 검토 PNG 없음".into(),
            |r| {
                format!(
                    "{} · state: {} · quality_approved: {} · overwrite: {}",
                    r.output_path, r.state, r.quality_approved, r.overwrite
                )
            },
        )),
    );
    out.insert(
        "cardsCapProj".into(),
        t(if caps.card_projects {
            "연결됨 (--card-project-root)"
        } else {
            "미연결 (--card-project-root)"
        }),
    );
    out.insert(
        "cardsCapReviewPng".into(),
        t(if caps.card_review_png {
            "지원 (Windows card-review-export)"
        } else {
            "미지원 (Windows card-review-export 필요)"
        }),
    );
    out.insert(
        "cardsCapBundle".into(),
        t(if caps.export_cards_job {
            "Jobs 실행 가능"
        } else {
            "미지원 (--job-endpoint 필요)"
        }),
    );

    for i in 0..STUDIO_CARDS_PROP_ROWS {
        let row = ca.proposals.get(i);
        let sel = ca.selected_proposal == Some(i);
        out.insert(format!("noCardsPropRow{i}"), Prop::Bool(row.is_none()));
        out.insert(
            format!("cardsPropRowSel{i}"),
            t(if sel { "true" } else { "false" }),
        );
        out.insert(format!("cardsPropRowTab{i}"), tab(active && row.is_some()));
        out.insert(
            format!("cardsPropRowTitle{i}"),
            t(row.map_or("", |r| r.proposal_id.as_str())),
        );
        out.insert(
            format!("cardsPropRowMeta{i}"),
            t(&row.map_or_else(String::new, |r| {
                format!("rev {} · {}장", r.draft_revision, r.typed_item_count)
            })),
        );
    }
    for i in 0..STUDIO_CARDS_ITEMS {
        let card = ca.deck.get(i);
        let sel = ca.selected_card == Some(i);
        out.insert(format!("noCardsItem{i}"), Prop::Bool(card.is_none()));
        out.insert(
            format!("cardsItemSel{i}"),
            t(if sel { "true" } else { "false" }),
        );
        out.insert(format!("cardsItemTab{i}"), tab(active && card.is_some()));
        out.insert(
            format!("cardsItemTitle{i}"),
            t(card.map_or("", |c| c.front.as_str())),
        );
        out.insert(
            format!("cardsItemRole{i}"),
            t(card.map_or("", |c| c.role.as_str())),
        );
    }
}
