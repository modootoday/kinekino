//! Studio Short (`CLIP`) Highlight proposals controller (`proposals.*`).
use super::super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Engine};
use kinekino_core::studio::{
    CorrectionProposalList, EditHighlightsRequest, HighlightProposalDetail,
    ProposalAcceptanceSummary, ShortTab, StudioError,
};

pub(super) fn refresh<E: Engine>(ctl: &mut Controller<E>) {
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.short.recommend.notice = "하이라이트 제안 목록 조회 중…".into();
    ctl.view.studio.short.recommend.notice_kind = "info";
    worker.dispatch(StudioSlot::ShortRecList, |port| {
        StudioReply::ShortRecList(port.list_highlight_proposals())
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn select_row<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let Some(row) = ctl.view.studio.short.recommend.rows.get(idx).cloned() else {
        return;
    };
    ctl.view.studio.short.recommend.selected_row = Some(idx);
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::ShortRecInspect, move |port| {
        StudioReply::ShortRecDetail(port.inspect_highlight_proposal(&row.proposal_id))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn select_item<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let rec = &mut ctl.view.studio.short.recommend;
    let Some(item) = rec.detail.as_ref().and_then(|d| d.items.get(idx)) else {
        return;
    };
    rec.selected_item = Some(idx);
    rec.title_input = item.title.clone();
}

pub(super) fn save_draft<E: Engine>(ctl: &mut Controller<E>) {
    let rec = &ctl.view.studio.short.recommend;
    let (Some(detail), Some(item_idx)) = (rec.detail.as_ref(), rec.selected_item) else {
        return;
    };
    let highlights: Vec<(String, Vec<String>)> = detail
        .items
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let title = if i == item_idx {
                rec.title_input.clone()
            } else {
                h.title.clone()
            };
            (title, h.source_refs.clone())
        })
        .collect();
    let req = EditHighlightsRequest {
        proposal_id: detail.proposal_id.clone(),
        expected_revision: detail.draft_revision,
        highlights,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.short.recommend.notice = "하이라이트 초안 저장 중…".into();
    ctl.view.studio.short.recommend.notice_kind = "info";
    worker.dispatch(StudioSlot::ShortRecMutate, move |port| {
        StudioReply::ShortRecDetail(port.edit_highlight_proposal(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn accept<E: Engine>(ctl: &mut Controller<E>) {
    let Some(detail) = ctl.view.studio.short.recommend.detail.as_ref() else {
        return;
    };
    let id = detail.proposal_id.clone();
    let src_rev = detail.source_revision;
    let expected = detail.draft_revision;
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::ShortRecMutate, move |port| {
        StudioReply::ShortRecAccepted(port.accept_proposal(&id, src_rev, expected))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn apply_to_manual<E: Engine>(ctl: &mut Controller<E>) {
    let rec = &ctl.view.studio.short.recommend;
    let Some(item) = rec
        .detail
        .as_ref()
        .and_then(|d| rec.selected_item.and_then(|i| d.items.get(i)))
        .cloned()
    else {
        return;
    };
    let (Some(s), Some(e)) = (item.start_us, item.end_us) else {
        ctl.view.studio.short.recommend.notice =
            "선택된 후보의 근거 큐에 시작/끝 시간이 없습니다.".into();
        ctl.view.studio.short.recommend.notice_kind = "warning";
        return;
    };
    let m = &mut ctl.view.studio.short.manual;
    m.start_input = s.to_string();
    m.end_input = e.to_string();
    m.notice = format!(
        "추천 후보 '{}' 구간({s}..{e} µs)을 수동 편집으로 복사했습니다.",
        item.title
    );
    m.notice_kind = "info";
    ctl.view.studio.short.tab = ShortTab::Manual;
}

pub(super) fn handle_list<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<CorrectionProposalList, StudioError>,
) {
    ctl.view.studio.short.recommend.loaded = true;
    match res {
        Ok(list) => {
            ctl.view.studio.short.recommend.rows = list.rows;
            if ctl.view.studio.short.recommend.rows.is_empty() {
                ctl.view.studio.short.recommend.notice = "하이라이트 제안이 없습니다.".into();
                ctl.view.studio.short.recommend.notice_kind = "info";
            } else if ctl.view.studio.short.recommend.selected_row.is_none() {
                select_row(ctl, 0);
            }
        }
        Err(err) => {
            ctl.view.studio.short.recommend.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.short.recommend.notice_kind = if err.code == "unsupported" {
                "info"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_detail<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<HighlightProposalDetail, StudioError>,
) {
    match res {
        Ok(detail) => {
            let rec = &mut ctl.view.studio.short.recommend;
            let sel = rec
                .selected_item
                .filter(|&i| i < detail.items.len())
                .or_else(|| detail.items.first().map(|_| 0));
            rec.selected_item = sel;
            rec.title_input = sel
                .and_then(|i| detail.items.get(i))
                .map(|h| h.title.clone())
                .unwrap_or_default();
            if let Some(row) = rec
                .rows
                .iter_mut()
                .find(|r| r.proposal_id == detail.proposal_id)
            {
                row.draft_revision = detail.draft_revision;
            }
            rec.notice = format!(
                "하이라이트 제안 {} (rev {} · {})",
                detail.proposal_id,
                detail.draft_revision,
                if detail.acceptance.is_some() {
                    "수락됨 (automatic_application_enabled: false)"
                } else {
                    "Unreviewed"
                }
            );
            rec.notice_kind = "info";
            rec.detail = Some(detail);
        }
        Err(err) => {
            // Preserve title_input on revision_conflict!
            ctl.view.studio.short.recommend.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.short.recommend.notice_kind = if err.code == "revision_conflict" {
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
            let rec = &mut ctl.view.studio.short.recommend;
            if let Some(detail) = rec.detail.as_mut()
                && detail.proposal_id == acc.proposal_id
            {
                detail.draft_revision = acc.output_revision;
                detail.acceptance = Some(acc.clone());
            }
            if let Some(row) = rec
                .rows
                .iter_mut()
                .find(|r| r.proposal_id == acc.proposal_id)
            {
                row.draft_revision = acc.output_revision;
            }
            rec.notice = format!(
                "제안 수락 완료 (output_revision: {}, automatic_application_enabled: {})",
                acc.output_revision, acc.automatic_application_enabled
            );
            rec.notice_kind = "info";
        }
        Err(err) => {
            ctl.view.studio.short.recommend.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.short.recommend.notice_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}
