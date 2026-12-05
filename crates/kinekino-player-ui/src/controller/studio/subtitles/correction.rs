//! Studio Subtitles (`SUB`) Correction proposal controller (`proposals.*` + `subtitles.edit_cues`).
use super::super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Effect, Engine, StudioFilePick, StudioFilePickRequest};
use kinekino_core::studio::{
    CorrectionProposalDetail, CorrectionProposalList, EditProposalCuesRequest,
    ExportAcceptedSubtitlesReceipt, ExportAcceptedSubtitlesRequest, ProposalAcceptanceSummary,
    StudioError, SubtitleFormatKind, SubtitleLossItem,
};
use std::path::Path;

pub(super) fn refresh<E: Engine>(ctl: &mut Controller<E>) {
    let Some(worker) = ctl.studio.worker.as_mut() else {
        ctl.view.studio.subtitles.correction.notice =
            "제안 저장소가 연결되지 않았습니다 (--proposal-root / KINEKINO_PROPOSAL_ROOT).".into();
        ctl.view.studio.subtitles.correction.notice_kind = "info";
        return;
    };
    ctl.view.studio.subtitles.correction.notice = "교정 제안 목록 조회 중…".into();
    ctl.view.studio.subtitles.correction.notice_kind = "info";
    worker.dispatch(StudioSlot::CorrList, |port| {
        StudioReply::CorrList(port.list_correction_proposals())
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn select_row<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let Some(row) = ctl.view.studio.subtitles.correction.rows.get(idx).cloned() else {
        return;
    };
    let corr = &mut ctl.view.studio.subtitles.correction;
    corr.selected_row = Some(idx);
    corr.export_allow_loss = false;
    corr.export_losses.clear();
    corr.export_receipt = None;
    inspect_id(ctl, row.proposal_id);
}

fn inspect_id<E: Engine>(ctl: &mut Controller<E>, proposal_id: String) {
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::CorrInspect, move |port| {
        StudioReply::CorrDetail(port.inspect_proposal(&proposal_id))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn select_item<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let corr = &mut ctl.view.studio.subtitles.correction;
    let Some(detail) = corr.detail.as_ref() else {
        return;
    };
    let Some(item) = detail.items.get(idx) else {
        return;
    };
    corr.selected_item = Some(idx);
    corr.draft_input = item.edited_text.clone();
}

pub(super) fn revert_item<E: Engine>(ctl: &mut Controller<E>) {
    let corr = &mut ctl.view.studio.subtitles.correction;
    let Some(idx) = corr.selected_item else {
        return;
    };
    let Some(src) = corr
        .detail
        .as_ref()
        .and_then(|d| d.items.get(idx))
        .map(|i| i.source_text.clone())
    else {
        return;
    };
    corr.draft_input = src;
}

pub(super) fn save_draft<E: Engine>(ctl: &mut Controller<E>) {
    let corr = &ctl.view.studio.subtitles.correction;
    let Some(detail) = corr.detail.as_ref() else {
        ctl.view.studio.subtitles.correction.notice = "먼저 교정 제안을 선택하세요.".into();
        ctl.view.studio.subtitles.correction.notice_kind = "warning";
        return;
    };
    let Some(item_idx) = corr.selected_item else {
        ctl.view.studio.subtitles.correction.notice = "편집할 큐 항목을 선택하세요.".into();
        ctl.view.studio.subtitles.correction.notice_kind = "warning";
        return;
    };
    let mut edits = Vec::new();
    for (i, item) in detail.items.iter().enumerate() {
        let text = if i == item_idx {
            corr.draft_input.clone()
        } else {
            item.edited_text.clone()
        };
        if text != item.source_text {
            edits.push((item.cue_id.clone(), text));
        }
    }
    if edits.is_empty()
        && let Some(item) = detail.items.get(item_idx)
    {
        edits.push((item.cue_id.clone(), corr.draft_input.clone()));
    }
    let req = EditProposalCuesRequest {
        proposal_id: detail.proposal_id.clone(),
        expected_revision: detail.draft_revision,
        is_cue_source: detail.is_cue_source,
        edits,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.subtitles.correction.notice = "초안 개정 저장 중…".into();
    ctl.view.studio.subtitles.correction.notice_kind = "info";
    worker.dispatch(StudioSlot::CorrMutate, move |port| {
        StudioReply::CorrDetail(port.edit_proposal_cues(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn accept<E: Engine>(ctl: &mut Controller<E>) {
    let Some(detail) = ctl.view.studio.subtitles.correction.detail.as_ref() else {
        return;
    };
    let id = detail.proposal_id.clone();
    let src_rev = detail.source_revision;
    let expected = detail.draft_revision;
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.subtitles.correction.notice = "제안 수락 기록 중…".into();
    ctl.view.studio.subtitles.correction.notice_kind = "info";
    worker.dispatch(StudioSlot::CorrMutate, move |port| {
        StudioReply::CorrAccepted(port.accept_proposal(&id, src_rev, expected))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn set_export_path<E: Engine>(ctl: &mut Controller<E>, path: String) {
    let trimmed = path.trim();
    let corr = &mut ctl.view.studio.subtitles.correction;
    corr.export_collision = !trimmed.is_empty() && Path::new(trimmed).exists();
    corr.export_path = path;
    corr.export_allow_loss = false;
    corr.export_losses.clear();
    corr.export_receipt = None;
}

pub(super) fn browse_export<E: Engine>(ctl: &Controller<E>) -> Effect {
    let corr = &ctl.view.studio.subtitles.correction;
    let cur = corr.export_path.trim();
    let p = Path::new(cur);
    let default_dir = (!cur.is_empty())
        .then(|| p.parent().map(|d| d.to_string_lossy().into_owned()))
        .flatten();
    let default_name = (!cur.is_empty())
        .then(|| p.file_name().map(|f| f.to_string_lossy().into_owned()))
        .flatten()
        .unwrap_or_else(|| format!("accepted.{}", corr.export_format.as_str()));
    Effect::PickStudioFile(StudioFilePickRequest {
        purpose: StudioFilePick::CorrectionExportOut,
        default_dir,
        default_name,
        save: true,
    })
}

pub(super) fn export_run<E: Engine>(ctl: &mut Controller<E>) {
    let corr = &ctl.view.studio.subtitles.correction;
    let Some(detail) = corr.detail.as_ref() else {
        return;
    };
    let Some(acc) = detail.acceptance.as_ref() else {
        ctl.view.studio.subtitles.correction.notice =
            "먼저 제안을 명시적으로 수락한 뒤 내보내세요.".into();
        ctl.view.studio.subtitles.correction.notice_kind = "warning";
        return;
    };
    if !detail.is_cue_source {
        ctl.view.studio.subtitles.correction.notice =
            "시간 정보가 없는 문서형 제안은 자막 내보내기를 지원하지 않습니다.".into();
        ctl.view.studio.subtitles.correction.notice_kind = "warning";
        return;
    }
    let out_path = corr.export_path.trim().to_owned();
    if out_path.is_empty() || Path::new(&out_path).exists() {
        ctl.view.studio.subtitles.correction.export_collision =
            !out_path.is_empty() && Path::new(&out_path).exists();
        ctl.view.studio.subtitles.correction.notice =
            "새 출력 파일 경로를 지정하세요 (기존 파일 덮어쓰기 불가).".into();
        ctl.view.studio.subtitles.correction.notice_kind = "warning";
        return;
    }
    let req = ExportAcceptedSubtitlesRequest {
        proposal_id: detail.proposal_id.clone(),
        draft_revision: acc.draft_revision,
        source_id: acc.source_id.clone(),
        source_revision: acc.source_revision,
        source_sha256: acc.source_sha256.clone(),
        output_revision: acc.output_revision,
        output_path: out_path,
        output_format: corr.export_format,
        allow_loss: corr.export_allow_loss,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::CorrExport, move |port| {
        StudioReply::CorrExported(port.export_accepted_subtitles(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_list<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<CorrectionProposalList, StudioError>,
) {
    ctl.view.studio.subtitles.correction.loaded = true;
    match res {
        Ok(list) => {
            ctl.view.studio.subtitles.correction.rows = list.rows;
            if ctl.view.studio.subtitles.correction.rows.is_empty() {
                ctl.view.studio.subtitles.correction.selected_row = None;
                ctl.view.studio.subtitles.correction.detail = None;
                ctl.view.studio.subtitles.correction.notice = "교정 제안이 없습니다.".into();
                ctl.view.studio.subtitles.correction.notice_kind = "info";
            } else {
                ctl.view.studio.subtitles.correction.notice = format!(
                    "교정 제안 {}건 로드됨 (모든 제안은 Unreviewed 상태로 유지됩니다).",
                    ctl.view.studio.subtitles.correction.rows.len()
                );
                ctl.view.studio.subtitles.correction.notice_kind = "info";
                if ctl.view.studio.subtitles.correction.selected_row.is_none() {
                    select_row(ctl, 0);
                }
            }
        }
        Err(err) => {
            ctl.view.studio.subtitles.correction.notice = if err.code == "unsupported" {
                "제안 저장소가 연결되지 않았습니다 (--proposal-root / KINEKINO_PROPOSAL_ROOT)."
                    .into()
            } else {
                format!("[{}] {}", err.code, err.message)
            };
            ctl.view.studio.subtitles.correction.notice_kind = if err.code == "unsupported" {
                "info"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_detail<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<CorrectionProposalDetail, StudioError>,
) {
    match res {
        Ok(detail) => {
            let corr = &mut ctl.view.studio.subtitles.correction;
            let prev_cue_id = corr.detail.as_ref().and_then(|prev| {
                (prev.proposal_id == detail.proposal_id)
                    .then(|| corr.selected_item.and_then(|idx| prev.items.get(idx)))
                    .flatten()
                    .map(|item| item.cue_id.clone())
            });
            let sel = prev_cue_id
                .as_deref()
                .and_then(|id| detail.items.iter().position(|item| item.cue_id == id))
                .or_else(|| detail.items.first().map(|_| 0));
            let draft_text = sel
                .and_then(|idx| detail.items.get(idx))
                .map(|item| item.edited_text.clone())
                .unwrap_or_default();
            corr.selected_item = sel;
            corr.draft_input = draft_text;
            if let Some(row) = corr
                .rows
                .iter_mut()
                .find(|r| r.proposal_id == detail.proposal_id)
            {
                row.draft_revision = detail.draft_revision;
            }
            corr.notice = format!(
                "제안 {} (draft_revision: {} · {})",
                detail.proposal_id,
                detail.draft_revision,
                if detail.acceptance.is_some() {
                    "수락됨 (automatic_application_enabled: false)"
                } else {
                    "Unreviewed"
                }
            );
            corr.notice_kind = "info";
            corr.detail = Some(detail);
        }
        Err(err) => {
            let corr = &mut ctl.view.studio.subtitles.correction;
            // Preserve user's draft_input on revision_conflict!
            corr.notice = format!("[{}] {}", err.code, err.message);
            corr.notice_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_accepted<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ProposalAcceptanceSummary, StudioError>,
) {
    match res {
        Ok(acc) => {
            let id = acc.proposal_id.clone();
            let corr = &mut ctl.view.studio.subtitles.correction;
            if let Some(detail) = corr.detail.as_mut()
                && detail.proposal_id == id
            {
                detail.draft_revision = acc.output_revision;
                detail.acceptance = Some(acc.clone());
            }
            if let Some(row) = corr.rows.iter_mut().find(|r| r.proposal_id == id) {
                row.draft_revision = acc.output_revision;
            }
            corr.notice = format!(
                "제안 수락 완료 (output_revision: {}, automatic_application_enabled: {})",
                acc.output_revision, acc.automatic_application_enabled
            );
            corr.notice_kind = "info";
        }
        Err(err) => {
            ctl.view.studio.subtitles.correction.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.subtitles.correction.notice_kind =
                if matches!(err.code.as_str(), "revision_conflict" | "needs_input") {
                    "warning"
                } else {
                    "danger"
                };
        }
    }
}

pub(super) fn handle_exported<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ExportAcceptedSubtitlesReceipt, StudioError>,
) {
    match res {
        Ok(receipt) => {
            ctl.view.studio.subtitles.correction.export_losses = receipt.losses.clone();
            ctl.view.studio.subtitles.correction.notice = format!(
                "수락 자막 내보내기 완료: {} ({}개 큐 · overwrite: false)",
                receipt.output_path, receipt.cue_count
            );
            ctl.view.studio.subtitles.correction.notice_kind = "info";
            ctl.view.studio.subtitles.correction.export_receipt = Some(receipt);
        }
        Err(err) => {
            if err.code == "needs_input" {
                ctl.view.studio.subtitles.correction.export_losses = err
                    .details
                    .as_ref()
                    .and_then(|d| d["losses"].as_array())
                    .map(|arr| {
                        arr.iter()
                            .map(|l| SubtitleLossItem {
                                code: l["code"].as_str().unwrap_or("").to_owned(),
                                message: l["message"].as_str().unwrap_or("").to_owned(),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ctl.view.studio.subtitles.correction.notice =
                    "손실 확인이 필요합니다 (allow_loss 토글 후 다시 내보내세요).".into();
                ctl.view.studio.subtitles.correction.notice_kind = "warning";
            } else {
                ctl.view.studio.subtitles.correction.notice =
                    format!("[{}] {}", err.code, err.message);
                ctl.view.studio.subtitles.correction.notice_kind = "danger";
            }
        }
    }
}

pub(super) fn set_export_format<E: Engine>(ctl: &mut Controller<E>, fmt: SubtitleFormatKind) {
    ctl.view.studio.subtitles.correction.export_format = fmt;
    ctl.view.studio.subtitles.correction.export_allow_loss = false;
    ctl.view.studio.subtitles.correction.export_losses.clear();
}
