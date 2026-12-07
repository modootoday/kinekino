//! Prop definitions and builder for Studio Subtitles (`SUB`) 4 tabs.
use super::super::{STUDIO_CORR_ITEMS, STUDIO_CORR_ROWS};
use crate::source::{Prop, View};
use kinekino_core::studio::{SpeakerPolicyKind, SubtitleFormatKind, SubtitleLossItem, SubtitleTab};
use std::collections::BTreeMap;

fn tab(visible: bool) -> Prop {
    Prop::Text(if visible { "0" } else { "-1" }.to_owned())
}

fn t(s: &str) -> Prop {
    Prop::Text(s.to_owned())
}

fn notice_class(kind: &str) -> &'static str {
    match kind {
        "warning" => "aw-notice aw-notice-warning",
        "danger" => "aw-notice aw-notice-danger",
        _ => "aw-notice aw-notice-info",
    }
}

fn format_losses(losses: &[SubtitleLossItem]) -> String {
    if losses.is_empty() {
        "손실 항목 없음".into()
    } else {
        losses
            .iter()
            .map(|l| format!("[{}] {}", l.code, l.message))
            .collect::<Vec<_>>()
            .join(" | ")
    }
}

fn char_diff_label(source: &str, edited: &str) -> String {
    if source == edited {
        "원문과 동일 (char delta: 0)".into()
    } else {
        let s_chars = source.chars().count();
        let e_chars = edited.chars().count();
        let delta = (e_chars as isize) - (s_chars as isize);
        format!("편집됨 (원문 {s_chars}자 -> 수정 {e_chars}자, delta {delta:+})")
    }
}

pub fn prop_types() -> String {
    let mut s = String::from(
        " studioSubtitlesClass: string; noStudioSubtitles: boolean; noStudioSubInspector: boolean; studioSubtitlesTab: string; noStudioSubMedia: boolean; noStudioSubLiveCue: boolean; studioSubLiveCue: string; subTabSpeechSel: string; subTabOcrSel: string; subTabCorrSel: string; subTabConvSel: string; subTabSpeechState: string; subTabOcrState: string; subTabCorrState: string; subTabConvState: string; subInspTitle: string; subInspCapConvert: string; subInspCapAssIn: string; subInspCapAsr: string; subInspCapOcr: string; subInspCapProposals: string; studioSpeechClass: string; noStudioSpeech: boolean; studioSpeechTab: string; speechCycleDisabled: boolean; speechCycleTab: string; speechInputValue: string; speechOutputValue: string; speechMaxCharsValue: string; speechMinSecsValue: string; speechMaxSecsValue: string; speechFmtSrt: boolean; speechFmtVtt: boolean; speechFmtAss: boolean; speechAllowLoss: boolean; speechNoticeClass: string; speechNotice: string; speechLossesText: string; noSpeechLosses: boolean; speechReceiptText: string; studioOcrClass: string; noStudioOcr: boolean; studioOcrTab: string; ocrCatalogNotice: string; studioCorrClass: string; noStudioCorr: boolean; studioCorrTab: string; corrNoticeClass: string; corrNotice: string; corrEmpty: boolean; corrItemsEmpty: boolean; corrSrcText: string; corrDraftPreview: string; corrDiffSummary: string; corrDraftValue: string; corrExportPathValue: string; corrExportSrt: boolean; corrExportVtt: boolean; corrExportAss: boolean; corrAllowLoss: boolean; corrExportCollision: boolean; noCorrExportLosses: boolean; corrExportLosses: string; corrExportDisabled: boolean; corrExportTab: string; corrAcceptDisabled: boolean; corrAcceptTab: string; corrSaveDisabled: boolean; corrSaveTab: string; corrSelProposalMeta: string; corrReviewBadge: string; corrReceiptText: string; studioConvClass: string; noStudioConv: boolean; studioConvTab: string; convInputValue: string; convOutputValue: string; convRangeInValue: string; convRangeOutValue: string; convInSrt: boolean; convInVtt: boolean; convInAss: boolean; convInAssDisabled: boolean; convInAssTab: string; convOutSrt: boolean; convOutVtt: boolean; convOutAss: boolean; convSpeakerOmit: boolean; convSpeakerPrefix: boolean; convAllowLoss: boolean; convCollision: boolean; convRunDisabled: boolean; convRunTab: string; convHasLosses: boolean; convLossesText: string; convSourcePreview: string; convTargetPreview: string; convNoticeClass: string; convNotice: string;",
    );
    for i in 0..STUDIO_CORR_ROWS {
        s.push_str(&format!(
            " noCorrRow{i}: boolean; corrRowSel{i}: string; corrRowTab{i}: string; corrRowTitle{i}: string; corrRowMeta{i}: string;"
        ));
    }
    for i in 0..STUDIO_CORR_ITEMS {
        s.push_str(&format!(
            " noCorrItem{i}: boolean; corrItemSel{i}: string; corrItemTab{i}: string; corrItemId{i}: string; corrItemText{i}: string;"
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
    let sub = &view.studio.subtitles;
    let caps = &view.studio.capabilities;
    let panel_cls = |on: bool, base: &str| {
        if on {
            base.to_owned()
        } else {
            format!("{base} kk-studio-off")
        }
    };
    out.insert(
        "studioSubtitlesClass".into(),
        t(&panel_cls(active, "aw-workspace kk-studio-panel")),
    );
    out.insert("noStudioSubtitles".into(), Prop::Bool(!active));
    out.insert("noStudioSubInspector".into(), Prop::Bool(!insp_active));
    out.insert("studioSubtitlesTab".into(), tab(active));
    out.insert(
        "noStudioSubMedia".into(),
        Prop::Bool(!active || !view.has_media),
    );
    out.insert(
        "noStudioSubLiveCue".into(),
        Prop::Bool(!active || !view.has_media || sub.live_cue.is_empty()),
    );
    out.insert("studioSubLiveCue".into(), t(&sub.live_cue));

    for (key, candidate) in [
        ("Speech", SubtitleTab::Speech),
        ("Ocr", SubtitleTab::Ocr),
        ("Corr", SubtitleTab::Correction),
        ("Conv", SubtitleTab::Convert),
    ] {
        let on = sub.tab == candidate;
        out.insert(
            format!("subTab{key}Sel"),
            t(if on { "true" } else { "false" }),
        );
        out.insert(
            format!("subTab{key}State"),
            t(if on { "active" } else { "inactive" }),
        );
    }

    out.insert("subInspTitle".into(), t(sub.tab.label()));
    out.insert(
        "subInspCapConvert".into(),
        t(if caps.subtitles_convert {
            "지원 (create-only)"
        } else {
            "미연결"
        }),
    );
    out.insert(
        "subInspCapAssIn".into(),
        t(if caps.subtitles_ass_input {
            "지원 (loss 확인)"
        } else {
            "output_only (capabilities)"
        }),
    );
    out.insert(
        "subInspCapAsr".into(),
        t(if caps.subtitles_transcribe {
            "지원"
        } else {
            "미지원 (unsupported)"
        }),
    );
    out.insert(
        "subInspCapOcr".into(),
        t(if caps.subtitles_ocr {
            "지원"
        } else {
            "미지원 (unsupported)"
        }),
    );
    out.insert(
        "subInspCapProposals".into(),
        t(if caps.proposals_read {
            "연결됨 (수동 수락)"
        } else {
            "미연결 (--proposal-root)"
        }),
    );

    insert_speech(view, active && sub.tab == SubtitleTab::Speech, out);
    insert_ocr(active && sub.tab == SubtitleTab::Ocr, view, out);
    insert_correction(active && sub.tab == SubtitleTab::Correction, view, out);
    insert_convert(active && sub.tab == SubtitleTab::Convert, view, out);
}

fn insert_speech(view: &View, on: bool, out: &mut BTreeMap<String, Prop>) {
    let sp = &view.studio.subtitles.speech;
    let can_cycle = on && view.has_media;
    out.insert(
        "studioSpeechClass".into(),
        t(if on {
            "kk-studio-subpanel kk-studio-panel"
        } else {
            "kk-studio-subpanel kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioSpeech".into(), Prop::Bool(!on));
    out.insert("studioSpeechTab".into(), tab(on));
    out.insert("speechCycleDisabled".into(), Prop::Bool(!can_cycle));
    out.insert("speechCycleTab".into(), tab(can_cycle));
    out.insert("speechInputValue".into(), t(&sp.input_path));
    out.insert("speechOutputValue".into(), t(&sp.output_path));
    out.insert("speechMaxCharsValue".into(), t(&sp.max_chars));
    out.insert("speechMinSecsValue".into(), t(&sp.min_secs));
    out.insert("speechMaxSecsValue".into(), t(&sp.max_secs));
    out.insert(
        "speechFmtSrt".into(),
        Prop::Bool(sp.output_format == SubtitleFormatKind::Srt),
    );
    out.insert(
        "speechFmtVtt".into(),
        Prop::Bool(sp.output_format == SubtitleFormatKind::Vtt),
    );
    out.insert(
        "speechFmtAss".into(),
        Prop::Bool(sp.output_format == SubtitleFormatKind::Ass),
    );
    out.insert("speechAllowLoss".into(), Prop::Bool(sp.allow_loss));
    out.insert("speechNoticeClass".into(), t(notice_class(sp.notice_kind)));
    out.insert("speechNotice".into(), t(&sp.notice));
    out.insert("noSpeechLosses".into(), Prop::Bool(sp.losses.is_empty()));
    out.insert("speechLossesText".into(), t(&format_losses(&sp.losses)));
    out.insert(
        "speechReceiptText".into(),
        t(&sp.receipt.as_ref().map_or_else(
            || "생성된 자막 없음".into(),
            |r| {
                format!(
                    "{} ({} cues, {} B, overwrite: {})",
                    r.output_path, r.cue_count, r.output_bytes, r.overwrite
                )
            },
        )),
    );
}

fn insert_ocr(on: bool, view: &View, out: &mut BTreeMap<String, Prop>) {
    let ocr = &view.studio.subtitles.ocr;
    out.insert(
        "studioOcrClass".into(),
        t(if on {
            "kk-studio-subpanel kk-studio-panel"
        } else {
            "kk-studio-subpanel kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioOcr".into(), Prop::Bool(!on));
    out.insert("studioOcrTab".into(), tab(on));
    out.insert("ocrCatalogNotice".into(), t(&ocr.catalog_notice));
}

fn insert_correction(on: bool, view: &View, out: &mut BTreeMap<String, Prop>) {
    let corr = &view.studio.subtitles.correction;
    let detail = corr.detail.as_ref();
    let sel_item = corr
        .selected_item
        .and_then(|i| detail.and_then(|d| d.items.get(i)));
    let src_text = sel_item.map_or("", |i| i.source_text.as_str());
    let edited_text = sel_item.map_or("", |i| i.edited_text.as_str());
    let has_detail = detail.is_some();
    let is_accepted = detail.is_some_and(|d| d.acceptance.is_some());
    let can_save = has_detail && corr.selected_item.is_some();
    let can_accept = detail.is_some_and(|d| d.draft_state == "editable");
    let can_export = detail.is_some_and(|d| d.acceptance.is_some() && d.is_cue_source)
        && !corr.export_path.trim().is_empty()
        && !corr.export_collision;

    out.insert(
        "studioCorrClass".into(),
        t(if on {
            "kk-studio-subpanel kk-studio-panel"
        } else {
            "kk-studio-subpanel kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioCorr".into(), Prop::Bool(!on));
    out.insert("studioCorrTab".into(), tab(on));
    out.insert("corrNoticeClass".into(), t(notice_class(corr.notice_kind)));
    out.insert("corrNotice".into(), t(&corr.notice));
    out.insert("corrEmpty".into(), Prop::Bool(corr.rows.is_empty()));
    out.insert(
        "corrItemsEmpty".into(),
        Prop::Bool(detail.is_none_or(|d| d.items.is_empty())),
    );
    out.insert("corrSrcText".into(), t(src_text));
    out.insert("corrDraftPreview".into(), t(edited_text));
    out.insert(
        "corrDiffSummary".into(),
        t(&char_diff_label(src_text, edited_text)),
    );
    out.insert("corrDraftValue".into(), t(&corr.draft_input));
    out.insert("corrExportPathValue".into(), t(&corr.export_path));
    out.insert(
        "corrExportSrt".into(),
        Prop::Bool(corr.export_format == SubtitleFormatKind::Srt),
    );
    out.insert(
        "corrExportVtt".into(),
        Prop::Bool(corr.export_format == SubtitleFormatKind::Vtt),
    );
    out.insert(
        "corrExportAss".into(),
        Prop::Bool(corr.export_format == SubtitleFormatKind::Ass),
    );
    out.insert("corrAllowLoss".into(), Prop::Bool(corr.export_allow_loss));
    out.insert(
        "corrExportCollision".into(),
        Prop::Bool(corr.export_collision),
    );
    out.insert(
        "noCorrExportLosses".into(),
        Prop::Bool(corr.export_losses.is_empty()),
    );
    out.insert(
        "corrExportLosses".into(),
        t(&format_losses(&corr.export_losses)),
    );
    out.insert("corrExportDisabled".into(), Prop::Bool(!can_export));
    out.insert("corrExportTab".into(), tab(on && can_export));
    out.insert("corrAcceptDisabled".into(), Prop::Bool(!can_accept));
    out.insert("corrAcceptTab".into(), tab(on && can_accept));
    out.insert("corrSaveDisabled".into(), Prop::Bool(!can_save));
    out.insert("corrSaveTab".into(), tab(on && can_save));
    out.insert(
        "corrSelProposalMeta".into(),
        t(&detail.map_or_else(
            || "없음".into(),
            |d| format!("{} (rev {})", d.proposal_id, d.draft_revision),
        )),
    );
    out.insert(
        "corrReviewBadge".into(),
        t(if is_accepted {
            "수락됨 · Unreviewed (출력 검토 분리)"
        } else {
            "Unreviewed"
        }),
    );
    out.insert(
        "corrReceiptText".into(),
        t(&corr.export_receipt.as_ref().map_or_else(
            || "내보내기 영수증 없음".into(),
            |r| {
                format!(
                    "{} ({} cues, sha256: {}, overwrite: {})",
                    r.output_path, r.cue_count, r.output_sha256, r.overwrite
                )
            },
        )),
    );

    for i in 0..STUDIO_CORR_ROWS {
        let row = corr.rows.get(i);
        let sel = corr.selected_row == Some(i);
        out.insert(format!("noCorrRow{i}"), Prop::Bool(row.is_none()));
        out.insert(
            format!("corrRowSel{i}"),
            t(if sel { "true" } else { "false" }),
        );
        out.insert(format!("corrRowTab{i}"), tab(on && row.is_some()));
        out.insert(
            format!("corrRowTitle{i}"),
            t(row.map_or("", |r| r.proposal_id.as_str())),
        );
        out.insert(
            format!("corrRowMeta{i}"),
            t(&row.map_or_else(String::new, |r| {
                format!(
                    "rev {} · {} · {} items · Unreviewed",
                    r.draft_revision, r.draft_state, r.typed_item_count
                )
            })),
        );
    }

    for i in 0..STUDIO_CORR_ITEMS {
        let item = detail.and_then(|d| d.items.get(i));
        let sel = corr.selected_item == Some(i);
        out.insert(format!("noCorrItem{i}"), Prop::Bool(item.is_none()));
        out.insert(
            format!("corrItemSel{i}"),
            t(if sel { "true" } else { "false" }),
        );
        out.insert(format!("corrItemTab{i}"), tab(on && item.is_some()));
        out.insert(
            format!("corrItemId{i}"),
            t(item.map_or("", |x| x.cue_id.as_str())),
        );
        out.insert(
            format!("corrItemText{i}"),
            t(item.map_or("", |x| x.edited_text.as_str())),
        );
    }
}

fn insert_convert(on: bool, view: &View, out: &mut BTreeMap<String, Prop>) {
    let conv = &view.studio.subtitles.convert;
    let ass_in_ok = view.studio.capabilities.subtitles_ass_input;
    let can_run = !conv.input_path.trim().is_empty()
        && !conv.output_path.trim().is_empty()
        && !conv.collision;

    out.insert(
        "studioConvClass".into(),
        t(if on {
            "kk-studio-subpanel kk-studio-panel"
        } else {
            "kk-studio-subpanel kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioConv".into(), Prop::Bool(!on));
    out.insert("studioConvTab".into(), tab(on));
    out.insert("convInputValue".into(), t(&conv.input_path));
    out.insert("convOutputValue".into(), t(&conv.output_path));
    out.insert("convRangeInValue".into(), t(&conv.range_in));
    out.insert("convRangeOutValue".into(), t(&conv.range_out));
    out.insert(
        "convInSrt".into(),
        Prop::Bool(conv.input_format == SubtitleFormatKind::Srt),
    );
    out.insert(
        "convInVtt".into(),
        Prop::Bool(conv.input_format == SubtitleFormatKind::Vtt),
    );
    out.insert(
        "convInAss".into(),
        Prop::Bool(conv.input_format == SubtitleFormatKind::Ass),
    );
    out.insert("convInAssDisabled".into(), Prop::Bool(!ass_in_ok));
    out.insert("convInAssTab".into(), tab(on && ass_in_ok));
    out.insert(
        "convOutSrt".into(),
        Prop::Bool(conv.output_format == SubtitleFormatKind::Srt),
    );
    out.insert(
        "convOutVtt".into(),
        Prop::Bool(conv.output_format == SubtitleFormatKind::Vtt),
    );
    out.insert(
        "convOutAss".into(),
        Prop::Bool(conv.output_format == SubtitleFormatKind::Ass),
    );
    out.insert(
        "convSpeakerOmit".into(),
        Prop::Bool(conv.speaker_policy == SpeakerPolicyKind::Omit),
    );
    out.insert(
        "convSpeakerPrefix".into(),
        Prop::Bool(conv.speaker_policy == SpeakerPolicyKind::Prefix),
    );
    out.insert("convAllowLoss".into(), Prop::Bool(conv.allow_loss));
    out.insert("convCollision".into(), Prop::Bool(conv.collision));
    out.insert("convRunDisabled".into(), Prop::Bool(!can_run));
    out.insert("convRunTab".into(), tab(on && can_run));
    out.insert("convHasLosses".into(), Prop::Bool(!conv.losses.is_empty()));
    out.insert("convLossesText".into(), t(&format_losses(&conv.losses)));
    out.insert(
        "convSourcePreview".into(),
        t(conv.preview.as_ref().map_or(
            "미리보기를 실행하면 UTF-8 원본이 표시됩니다.",
            |p| p.source_preview.as_str(),
        )),
    );
    out.insert(
        "convTargetPreview".into(),
        t(conv.preview.as_ref().map_or(
            "미리보기를 실행하면 변환 결과가 표시됩니다.",
            |p| p.target_preview.as_str(),
        )),
    );
    out.insert("convNoticeClass".into(), t(notice_class(conv.notice_kind)));
    out.insert("convNotice".into(), t(&conv.notice));
}
