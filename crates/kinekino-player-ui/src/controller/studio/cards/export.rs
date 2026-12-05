//! Studio Cards (`CARD`) deck edits, project CAS, frame inspection, and exports.
use super::super::worker::{StudioReply, StudioSlot};
use super::proposals::{merged_deck_with_inputs, sync_card_inputs};
use crate::controller::{Controller, Effect, Engine, StudioFilePick, StudioFilePickRequest};
use crate::source::studio::StudioCardsView;
use kinekino_core::studio::{
    CardDraftItem, CardProjectSummary, CardReviewPngReceipt, CardTemplateOption,
    ExportCardFrameSelection, ExportCardReviewPngRequest, ExportCardsJobRequest, JobDetail,
    PngSourceInfo, SaveCardProjectRequest, StudioError,
};
use std::path::Path;

pub(super) fn load_templates<E: Engine>(ctl: &mut Controller<E>) {
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::CardsTemplates, |port| {
        StudioReply::CardsTemplates(port.list_card_templates())
    });
    ctl.view.studio.busy = worker.is_busy();
}

fn push_undo(ca: &mut StudioCardsView) {
    let cards = merged_deck_with_inputs(ca);
    ca.deck = cards.clone();
    ca.undo_stack.push((cards, ca.selected_card));
}

fn reindex(deck: &mut [CardDraftItem]) {
    for (i, item) in deck.iter_mut().enumerate() {
        item.index = i;
    }
}

pub(super) fn add_card<E: Engine>(ctl: &mut Controller<E>) {
    let ca = &mut ctl.view.studio.cards;
    push_undo(ca);
    let idx = ca.deck.len();
    ca.deck.push(CardDraftItem {
        index: idx,
        card_id: format!("card-{}", idx + 1),
        role: if idx == 0 {
            "cover".into()
        } else {
            "content".into()
        },
        text_kind: "summary".into(),
        front: format!("새 카드 {}", idx + 1),
        back: String::new(),
        source_refs: Vec::new(),
        time_range_label: "수동".into(),
        alt_text_draft: String::new(),
        frame_artifact_id: None,
        frame_png_sha256: None,
    });
    ca.selected_card = Some(idx);
    sync_card_inputs(ca);
    ca.notice = format!("카드 {} 추가됨 (덱 {}장).", idx + 1, ca.deck.len());
    ca.notice_kind = "info";
}

pub(super) fn duplicate_card<E: Engine>(ctl: &mut Controller<E>) {
    let ca = &mut ctl.view.studio.cards;
    let Some(idx) = ca.selected_card.filter(|&i| i < ca.deck.len()) else {
        ca.notice = "복제할 카드를 선택하세요.".into();
        ca.notice_kind = "warning";
        return;
    };
    push_undo(ca);
    let mut copy = ca.deck[idx].clone();
    copy.card_id = format!("{}-copy", copy.card_id);
    ca.deck.insert(idx + 1, copy);
    reindex(&mut ca.deck);
    ca.selected_card = Some(idx + 1);
    sync_card_inputs(ca);
    ca.notice = format!("카드 복제 완료 (덱 {}장).", ca.deck.len());
    ca.notice_kind = "info";
}

pub(super) fn delete_card<E: Engine>(ctl: &mut Controller<E>) {
    let ca = &mut ctl.view.studio.cards;
    let Some(idx) = ca.selected_card.filter(|&i| i < ca.deck.len()) else {
        ca.notice = "삭제할 카드를 선택하세요.".into();
        ca.notice_kind = "warning";
        return;
    };
    push_undo(ca);
    ca.deck.remove(idx);
    reindex(&mut ca.deck);
    ca.selected_card = if ca.deck.is_empty() {
        None
    } else {
        Some(idx.min(ca.deck.len() - 1))
    };
    sync_card_inputs(ca);
    ca.notice = format!("카드 삭제 완료 (덱 {}장).", ca.deck.len());
    ca.notice_kind = "info";
}

pub(super) fn undo_card<E: Engine>(ctl: &mut Controller<E>) {
    let ca = &mut ctl.view.studio.cards;
    let Some((prev_deck, prev_sel)) = ca.undo_stack.pop() else {
        ca.notice = "되돌릴 카드 편집 이력이 없습니다.".into();
        ca.notice_kind = "info";
        return;
    };
    ca.deck = prev_deck;
    ca.selected_card = prev_sel;
    sync_card_inputs(ca);
    ca.notice = format!("카드 편집 되돌리기 완료 (덱 {}장).", ca.deck.len());
    ca.notice_kind = "info";
}

pub(super) fn inspect_project<E: Engine>(ctl: &mut Controller<E>) {
    let id = ctl.view.studio.cards.project_id_input.trim().to_owned();
    if id.is_empty() {
        ctl.view.studio.cards.notice = "카드 프로젝트 ID를 입력하세요.".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    }
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.cards.notice = "카드 프로젝트 조회 중…".into();
    ctl.view.studio.cards.notice_kind = "info";
    worker.dispatch(StudioSlot::CardsProjInspect, move |port| {
        StudioReply::CardsProject(port.inspect_card_project(&id, None))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn save_project<E: Engine>(ctl: &mut Controller<E>) {
    let ca = &ctl.view.studio.cards;
    let Some(proj) = ca.project.as_ref() else {
        ctl.view.studio.cards.notice = "먼저 카드 프로젝트를 조회하세요.".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    };
    let req = SaveCardProjectRequest {
        document_id: proj.document_id.clone(),
        expected_publication_revision: proj.publication_revision,
        next_edit_revision: proj.edit_revision + 1,
        cards: merged_deck_with_inputs(ca),
        caption_draft: proj.caption_draft.clone(),
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.cards.notice = "카드 프로젝트 개정 저장 중…".into();
    ctl.view.studio.cards.notice_kind = "info";
    worker.dispatch(StudioSlot::CardsProjSave, move |port| {
        StudioReply::CardsProject(port.save_card_project(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn inspect_frame<E: Engine>(ctl: &mut Controller<E>) {
    let path = ctl.view.studio.cards.frame_path_input.trim().to_owned();
    if path.is_empty() {
        ctl.view.studio.cards.notice = "프레임 PNG 경로를 입력하세요.".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    }
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.cards.notice = "프레임 PNG 검사 중…".into();
    ctl.view.studio.cards.notice_kind = "info";
    worker.dispatch(StudioSlot::CardsInspectPng, move |port| {
        StudioReply::CardsPngInspected(port.inspect_png_source(&path))
    });
    ctl.view.studio.busy = worker.is_busy();
}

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

pub(super) fn export_review_png<E: Engine>(ctl: &mut Controller<E>) {
    let ca = &ctl.view.studio.cards;
    if !ca.review_artifact_only {
        ctl.view.studio.cards.notice = "review_artifact_only 확인을 먼저 선택하세요.".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    }
    let out_path = ca.output_path_input.trim().to_owned();
    if out_path.is_empty() || Path::new(&out_path).exists() {
        ctl.view.studio.cards.notice =
            "새 검토 PNG 출력 경로를 지정하세요 (overwrite: false).".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    }
    let frame_path = ca.frame_path_input.trim().to_owned();
    if frame_path.is_empty() || ca.frame_sha256.is_empty() {
        ctl.view.studio.cards.notice = "프레임 PNG 경로와 SHA256을 먼저 검사하세요.".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    }
    let (proposal_id, draft_revision, source_id, source_revision, source_sha256, output_revision) =
        if let Some(d) = ca.proposal_detail.as_ref() {
            (
                d.proposal_id.clone(),
                d.draft_revision,
                d.source_id.clone(),
                d.source_revision,
                d.source_sha256.clone(),
                d.draft_revision,
            )
        } else if let Some(p) = ca.project.as_ref() {
            (
                p.document_id.clone(),
                p.edit_revision,
                p.document_id.clone(),
                p.publication_revision,
                p.publication_sha256.clone(),
                p.publication_revision,
            )
        } else {
            ctl.view.studio.cards.notice = "먼저 카드 제안이나 카드 프로젝트를 불러오세요.".into();
            ctl.view.studio.cards.notice_kind = "warning";
            return;
        };
    let tpl = ca.templates.first();
    let req = ExportCardReviewPngRequest {
        proposal_id,
        draft_revision,
        source_id,
        source_revision,
        source_sha256,
        output_revision,
        position: ca.selected_card.unwrap_or(0) as u64,
        frame_path,
        frame_sha256: ca.frame_sha256.clone(),
        template_id: tpl.map(|t| t.template_id.clone()),
        template_version: tpl.map(|t| t.template_version.clone()),
        template_sha256: tpl.map(|t| t.template_sha256.clone()),
        output_path: out_path,
        review_artifact_only: true,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.cards.notice = "단일 카드 검토 PNG 생성 중…".into();
    ctl.view.studio.cards.notice_kind = "info";
    worker.dispatch(StudioSlot::CardsReviewPng, move |port| {
        StudioReply::CardsReviewPng(port.export_card_review_png(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn export_bundle_job<E: Engine>(ctl: &mut Controller<E>) {
    let ca = &ctl.view.studio.cards;
    if !ca.review_artifact_only {
        ctl.view.studio.cards.notice = "review_artifact_only 확인을 먼저 선택하세요.".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    }
    let Some(proj) = ca.project.as_ref() else {
        ctl.view.studio.cards.notice =
            "카드 번들 작업은 카드 프로젝트를 먼저 조회해야 합니다.".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    };
    let out_dir = ca.output_path_input.trim().to_owned();
    if out_dir.is_empty() {
        ctl.view.studio.cards.notice = "출력 디렉터리/경로를 입력하세요.".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    }
    let frame_required = ca
        .templates
        .iter()
        .find(|t| t.template_id == proj.template_id)
        .map_or_else(
            || proj.cards.iter().any(|c| c.frame_artifact_id.is_some()),
            |t| t.frame_required,
        );
    let mut frames = Vec::new();
    if frame_required {
        let mut seen_ids = std::collections::BTreeSet::new();
        for card in &proj.cards {
            let (Some(aid), Some(pin_sha)) = (&card.frame_artifact_id, &card.frame_png_sha256)
            else {
                continue;
            };
            if !seen_ids.insert(aid.clone()) {
                continue;
            }
            let resolved_path = ca.inspected_frames.get(pin_sha).cloned().or_else(|| {
                let trimmed = ca.frame_path_input.trim();
                (!trimmed.is_empty() && ca.frame_sha256 == *pin_sha).then(|| trimmed.to_owned())
            });
            let Some(path) = resolved_path else {
                ctl.view.studio.cards.notice =
                    format!("프레임 '{aid}'의 PNG 경로를 선택하고 SHA256 검사를 완료하세요.");
                ctl.view.studio.cards.notice_kind = "warning";
                return;
            };
            frames.push(ExportCardFrameSelection {
                artifact_id: aid.clone(),
                path,
                png_sha256: pin_sha.clone(),
            });
        }
    }
    let req = ExportCardsJobRequest {
        document_id: proj.document_id.clone(),
        publication_revision: proj.publication_revision,
        publication_sha256: proj.publication_sha256.clone(),
        frames,
        output_directory: out_dir,
        review_artifact_only: true,
        idempotency_key: format!(
            "export-cards-{}-{}",
            proj.document_id, proj.publication_revision
        ),
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.cards.notice = "카드 번들 작업 제출 중…".into();
    ctl.view.studio.cards.notice_kind = "info";
    worker.dispatch(StudioSlot::CardsExportJob, move |port| {
        StudioReply::CardsExportJob(port.submit_export_cards(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_project<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<CardProjectSummary, StudioError>,
) {
    match res {
        Ok(proj) => {
            let ca = &mut ctl.view.studio.cards;
            ca.deck = proj.cards.clone();
            ca.undo_stack.clear();
            sync_card_inputs(ca);
            ca.notice = format!(
                "카드 프로젝트 {} 로드/저장 완료 (pub_rev: {}).",
                proj.document_id, proj.publication_revision
            );
            ca.notice_kind = "info";
            ca.project = Some(proj);
        }
        Err(err) => {
            ctl.view.studio.cards.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.cards.notice_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_templates<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<Vec<CardTemplateOption>, StudioError>,
) {
    if let Ok(tpls) = res {
        ctl.view.studio.cards.templates = tpls;
    }
}

pub(super) fn handle_png_inspected<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<PngSourceInfo, StudioError>,
) {
    match res {
        Ok(info) => {
            let ca = &mut ctl.view.studio.cards;
            ca.inspected_frames
                .insert(info.sha256.clone(), info.path.clone());
            ca.frame_path_input = info.path;
            ca.frame_sha256 = info.sha256;
            ca.notice = format!("프레임 PNG 검사 완료 ({} × {}).", info.width, info.height);
            ca.notice_kind = "info";
        }
        Err(err) => {
            ctl.view.studio.cards.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.cards.notice_kind = "danger";
        }
    }
}

pub(super) fn handle_review_png<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<CardReviewPngReceipt, StudioError>,
) {
    match res {
        Ok(r) => {
            let ca = &mut ctl.view.studio.cards;
            ca.notice = format!(
                "검토 PNG 생성: {} (state: {}, quality_approved: {})",
                r.output_path, r.state, r.quality_approved
            );
            ca.notice_kind = "info";
            ca.review_receipt = Some(r);
        }
        Err(err) => {
            ctl.view.studio.cards.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.cards.notice_kind = "danger";
        }
    }
}

pub(super) fn handle_export_job<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<JobDetail, StudioError>,
) {
    match res {
        Ok(job) => {
            let ca = &mut ctl.view.studio.cards;
            ca.notice = format!(
                "카드 번들 작업 등록됨: {} ({})",
                job.summary.job_id, job.summary.state_label
            );
            ca.notice_kind = "info";
            ca.bundle_job = Some(job);
        }
        Err(err) => {
            ctl.view.studio.cards.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.cards.notice_kind = "danger";
        }
    }
}
