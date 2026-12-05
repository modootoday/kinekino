//! Studio Cards (`CARD`) proposals list/inspect/edit/accept controller.
use super::super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Engine};
use crate::source::studio::StudioCardsView;
use kinekino_core::studio::{
    CardDraftItem, CardsProposalDetail, CorrectionProposalList, EditCardsProposalRequest,
    ProposalAcceptanceSummary, StudioError,
};

pub(super) fn sync_card_inputs(ca: &mut StudioCardsView) {
    let sel = ca
        .selected_card
        .filter(|&i| i < ca.deck.len())
        .or_else(|| (!ca.deck.is_empty()).then_some(0));
    ca.selected_card = sel;
    if let Some(card) = sel.and_then(|i| ca.deck.get(i)) {
        ca.front_input = card.front.clone();
        ca.back_input = card.back.clone();
    } else {
        ca.front_input.clear();
        ca.back_input.clear();
    }
}

pub(super) fn merged_deck_with_inputs(ca: &StudioCardsView) -> Vec<CardDraftItem> {
    let mut cards = ca.deck.clone();
    if let Some(idx) = ca.selected_card
        && let Some(card) = cards.get_mut(idx)
    {
        card.front = ca.front_input.clone();
        card.back = ca.back_input.clone();
    }
    cards
}

pub(super) fn refresh<E: Engine>(ctl: &mut Controller<E>) {
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.cards.loaded = true;
    ctl.view.studio.cards.notice = "카드 제안 목록 조회 중…".into();
    ctl.view.studio.cards.notice_kind = "info";
    worker.dispatch(StudioSlot::CardsList, |port| {
        StudioReply::CardsList(port.list_card_proposals())
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn select_row<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let Some(row) = ctl.view.studio.cards.proposals.get(idx).cloned() else {
        return;
    };
    ctl.view.studio.cards.selected_proposal = Some(idx);
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::CardsInspect, move |port| {
        StudioReply::CardsDetail(port.inspect_cards_proposal(&row.proposal_id))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn select_item<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let ca = &mut ctl.view.studio.cards;
    if idx >= ca.deck.len() {
        return;
    }
    if let Some(prev) = ca.selected_card
        && let Some(card) = ca.deck.get_mut(prev)
    {
        card.front = ca.front_input.clone();
        card.back = ca.back_input.clone();
    }
    ca.selected_card = Some(idx);
    sync_card_inputs(ca);
}

pub(super) fn save_proposal<E: Engine>(ctl: &mut Controller<E>) {
    let ca = &ctl.view.studio.cards;
    let Some(detail) = ca.proposal_detail.as_ref() else {
        ctl.view.studio.cards.notice = "먼저 카드 제안을 선택하세요.".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    };
    let cards = merged_deck_with_inputs(ca);
    let req = EditCardsProposalRequest {
        proposal_id: detail.proposal_id.clone(),
        expected_revision: detail.draft_revision,
        cards,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.cards.notice = "카드 제안 초안 저장 중…".into();
    ctl.view.studio.cards.notice_kind = "info";
    worker.dispatch(StudioSlot::CardsMutate, move |port| {
        StudioReply::CardsDetail(port.edit_cards_proposal(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn accept_proposal<E: Engine>(ctl: &mut Controller<E>) {
    let Some(detail) = ctl.view.studio.cards.proposal_detail.as_ref() else {
        ctl.view.studio.cards.notice = "먼저 카드 제안을 선택하세요.".into();
        ctl.view.studio.cards.notice_kind = "warning";
        return;
    };
    let id = detail.proposal_id.clone();
    let src_rev = detail.source_revision;
    let expected = detail.draft_revision;
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.cards.notice = "카드 제안 수락 중…".into();
    ctl.view.studio.cards.notice_kind = "info";
    worker.dispatch(StudioSlot::CardsMutate, move |port| {
        StudioReply::CardsAccepted(port.accept_proposal(&id, src_rev, expected))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_list<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<CorrectionProposalList, StudioError>,
) {
    ctl.view.studio.cards.loaded = true;
    match res {
        Ok(list) => {
            ctl.view.studio.cards.proposals = list.rows;
            if ctl.view.studio.cards.proposals.is_empty() {
                ctl.view.studio.cards.notice =
                    "카드 제안이 없습니다 (카드 프로젝트를 직접 불러와 편집할 수 있습니다).".into();
                ctl.view.studio.cards.notice_kind = "info";
            } else if ctl.view.studio.cards.selected_proposal.is_none() {
                select_row(ctl, 0);
            }
        }
        Err(err) => {
            ctl.view.studio.cards.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.cards.notice_kind = if err.code == "unsupported" {
                "info"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_detail<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<CardsProposalDetail, StudioError>,
) {
    match res {
        Ok(detail) => {
            let ca = &mut ctl.view.studio.cards;
            ca.deck = detail.items.clone();
            ca.undo_stack.clear();
            sync_card_inputs(ca);
            if let Some(row) = ca
                .proposals
                .iter_mut()
                .find(|r| r.proposal_id == detail.proposal_id)
            {
                row.draft_revision = detail.draft_revision;
            }
            ca.notice = format!(
                "카드 제안 {} (rev {} · {})",
                detail.proposal_id,
                detail.draft_revision,
                if detail.acceptance.is_some() {
                    "수락됨 (quality_approved: false)"
                } else {
                    "Unreviewed"
                }
            );
            ca.notice_kind = "info";
            ca.proposal_detail = Some(detail);
        }
        Err(err) => {
            // Preserve front_input/back_input/deck on revision_conflict!
            ctl.view.studio.cards.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.cards.notice_kind = if err.code == "revision_conflict" {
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
            let ca = &mut ctl.view.studio.cards;
            if let Some(detail) = ca.proposal_detail.as_mut()
                && detail.proposal_id == acc.proposal_id
            {
                detail.draft_revision = acc.output_revision;
                detail.acceptance = Some(acc.clone());
            }
            if let Some(row) = ca
                .proposals
                .iter_mut()
                .find(|r| r.proposal_id == acc.proposal_id)
            {
                row.draft_revision = acc.output_revision;
            }
            ca.notice = format!(
                "카드 제안 수락 완료 (output_revision: {}, automatic_application_enabled: {})",
                acc.output_revision, acc.automatic_application_enabled
            );
            ca.notice_kind = "info";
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
