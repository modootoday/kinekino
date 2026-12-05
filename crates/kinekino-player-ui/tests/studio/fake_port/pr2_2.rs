//! PR 2-2 `StudioPort` fake handlers (`accept_proposal`, `export_accepted_subtitles`).
use super::{FakeStudioState, pr2_3};
use kinekino_core::studio::*;

pub(super) fn accept_proposal(
    st: &mut FakeStudioState,
    proposal_id: &str,
    target_source_revision: u64,
    expected_revision: u64,
) -> Result<ProposalAcceptanceSummary, StudioError> {
    if let Some(res) =
        pr2_3::accept_any_proposal(st, proposal_id, target_source_revision, expected_revision)
    {
        return res;
    }
    let p = st
        .proposals
        .iter_mut()
        .find(|p| p.proposal_id == proposal_id)
        .unwrap();
    if p.draft_revision != expected_revision {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Proposal revision changed; inspect before editing or accepting".into(),
            remediation: None,
            retryable: true,
            details: None,
        });
    }
    let output_revision = p.draft_revision + 1;
    let acc = ProposalAcceptanceSummary {
        proposal_id: p.proposal_id.clone(),
        draft_revision: p.draft_revision,
        source_id: p.source_id.clone(),
        source_revision: target_source_revision,
        source_sha256: p.source_sha256.clone(),
        output_revision,
        automatic_application_enabled: false,
    };
    p.draft_revision = output_revision;
    p.acceptance = Some(acc.clone());
    Ok(acc)
}

pub(super) fn export_accepted_subtitles(
    st: &mut FakeStudioState,
    req: &ExportAcceptedSubtitlesRequest,
) -> Result<ExportAcceptedSubtitlesReceipt, StudioError> {
    let has_sub_ms = st
        .proposals
        .iter()
        .find(|p| p.proposal_id == req.proposal_id)
        .is_some_and(|p| {
            p.items.iter().any(|i| {
                i.start_us.is_some_and(|u| u % 1000 != 0) || i.end_us.is_some_and(|u| u % 1000 != 0)
            })
        });
    let losses = if has_sub_ms && req.output_format != SubtitleFormatKind::Ass {
        vec![SubtitleLossItem {
            code: "timestamp_precision_reduced".into(),
            message: "SRT/VTT timestamps truncate microseconds to milliseconds".into(),
        }]
    } else {
        vec![]
    };
    if !losses.is_empty() && !req.allow_loss {
        return Err(StudioError::needs_input_losses("Review losses", &losses));
    }
    st.export_subtitles_calls.push(req.clone());
    Ok(ExportAcceptedSubtitlesReceipt {
        output_path: req.output_path.clone(),
        output_format: req.output_format,
        output_sha256: "6".repeat(64),
        output_bytes: 42,
        cue_count: 1,
        losses,
        overwrite: false,
    })
}
