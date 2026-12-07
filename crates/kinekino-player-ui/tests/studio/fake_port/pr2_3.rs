//! PR 2-3 `StudioPort` fake handlers (`capture_frame`, `snapshot`, `short`, `batch`, `cards`).
use super::FakeStudioState;
use kinekino_core::studio::*;

pub(super) fn capture_frame(
    st: &mut FakeStudioState,
    req: &CaptureFrameRequest,
) -> Result<CapturedFrameReceipt, StudioError> {
    if st.fail_capture_hdr {
        return Err(StudioError::unsupported(
            "HDR capture requires a verified tone-mapping adapter",
        ));
    }
    st.capture_calls.push(req.clone());
    Ok(CapturedFrameReceipt {
        output_path: req.output_path.clone(),
        requested_source_pts_us: req.source_pts_us,
        actual_source_pts_us: req.source_pts_us + 40_000,
        width: 1920,
        height: 1080,
        output_bytes: 8192,
        output_sha256: Some("f".repeat(64)),
        color_space: Some("bt709".into()),
        color_transfer: Some("bt709".into()),
        color_primaries: Some("bt709".into()),
        hdr_detected: false,
        hdr_format: None,
        tone_mapping_applied: false,
        tone_mapping_algorithm: None,
        subtitle_mode: "separate_tracks_excluded_burn_in_preserved".into(),
        limitations: vec!["subtitle_burn_in_preserved".into()],
    })
}

pub(super) fn inspect_png_source(
    st: &FakeStudioState,
    path: &str,
) -> Result<PngSourceInfo, StudioError> {
    if st.fail_inspect_png {
        return Err(StudioError {
            code: "invalid_argument".into(),
            message: "Bad PNG".into(),
            remediation: None,
            retryable: false,
            details: None,
        });
    }
    Ok(PngSourceInfo {
        path: path.to_owned(),
        sha256: "e".repeat(64),
        width: 1280,
        height: 720,
        bytes: 4096,
    })
}

pub(super) fn export_snapshot(
    st: &mut FakeStudioState,
    req: &ExportSnapshotRequest,
) -> Result<ExportSnapshotReceipt, StudioError> {
    if st.fail_snapshot_collision {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Output already exists; choose a new path".into(),
            remediation: None,
            retryable: false,
            details: None,
        });
    }
    st.snapshot_calls.push(req.clone());
    Ok(ExportSnapshotReceipt {
        output_path: req.output_path.clone(),
        source_sha256: req.expected_source_sha256.clone(),
        output_sha256: "d".repeat(64),
        source_width: 1920,
        source_height: 1080,
        x: req.x,
        y: req.y,
        width: req.width,
        height: req.height,
        output_bytes: 2048,
        metadata_preserved: false,
    })
}

pub(super) fn save_clip_project(
    st: &mut FakeStudioState,
    req: &SaveClipProjectRequest,
) -> Result<ClipProjectSummary, StudioError> {
    let p = st
        .clip_projects
        .iter_mut()
        .find(|p| p.document_id == req.document_id)
        .ok_or_else(|| StudioError {
            code: "not_found".into(),
            message: "Clip project not found".into(),
            remediation: None,
            retryable: false,
            details: None,
        })?;
    if p.publication_revision != req.expected_publication_revision {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Clip publication revision conflict".into(),
            remediation: None,
            retryable: true,
            details: None,
        });
    }
    p.publication_revision += 1;
    p.edit_revision = req.next_edit_revision;
    p.start_us = req.start_us;
    p.end_us = req.end_us;
    p.crop = req.crop.clone();
    p.preset_id = req.preset_id.clone();
    Ok(p.clone())
}

pub(super) fn edit_highlight_proposal(
    st: &mut FakeStudioState,
    req: &EditHighlightsRequest,
) -> Result<HighlightProposalDetail, StudioError> {
    if st.fail_edit_conflict {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Proposal revision conflict".into(),
            remediation: None,
            retryable: true,
            details: None,
        });
    }
    let p = st
        .highlight_proposals
        .iter_mut()
        .find(|p| p.proposal_id == req.proposal_id)
        .ok_or_else(|| StudioError::unsupported("missing"))?;
    if p.draft_revision != req.expected_revision {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Proposal revision conflict".into(),
            remediation: None,
            retryable: true,
            details: None,
        });
    }
    p.draft_revision += 1;
    p.acceptance = None;
    for (i, (title, refs)) in req.highlights.iter().enumerate() {
        if let Some(item) = p.items.get_mut(i) {
            item.title = title.clone();
            item.source_refs = refs.clone();
        }
    }
    Ok(p.clone())
}

pub(super) fn accept_any_proposal(
    st: &mut FakeStudioState,
    proposal_id: &str,
    target_source_revision: u64,
    expected_revision: u64,
) -> Option<Result<ProposalAcceptanceSummary, StudioError>> {
    if let Some(p) = st
        .highlight_proposals
        .iter_mut()
        .find(|p| p.proposal_id == proposal_id)
    {
        if p.draft_revision != expected_revision {
            return Some(Err(StudioError {
                code: "revision_conflict".into(),
                message: "Revision conflict".into(),
                remediation: None,
                retryable: true,
                details: None,
            }));
        }
        let next = p.draft_revision + 1;
        let acc = ProposalAcceptanceSummary {
            proposal_id: p.proposal_id.clone(),
            draft_revision: p.draft_revision,
            source_id: p.source_id.clone(),
            source_revision: target_source_revision,
            source_sha256: p.source_sha256.clone(),
            output_revision: next,
            automatic_application_enabled: false,
        };
        p.draft_revision = next;
        p.acceptance = Some(acc.clone());
        return Some(Ok(acc));
    }
    if let Some(p) = st
        .card_proposals
        .iter_mut()
        .find(|p| p.proposal_id == proposal_id)
    {
        if p.draft_revision != expected_revision {
            return Some(Err(StudioError {
                code: "revision_conflict".into(),
                message: "Revision conflict".into(),
                remediation: None,
                retryable: true,
                details: None,
            }));
        }
        let next = p.draft_revision + 1;
        let acc = ProposalAcceptanceSummary {
            proposal_id: p.proposal_id.clone(),
            draft_revision: p.draft_revision,
            source_id: p.source_id.clone(),
            source_revision: target_source_revision,
            source_sha256: p.source_sha256.clone(),
            output_revision: next,
            automatic_application_enabled: false,
        };
        p.draft_revision = next;
        p.acceptance = Some(acc.clone());
        return Some(Ok(acc));
    }
    None
}

pub(super) fn edit_cards_proposal(
    st: &mut FakeStudioState,
    req: &EditCardsProposalRequest,
) -> Result<CardsProposalDetail, StudioError> {
    if st.fail_edit_conflict {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Cards proposal revision conflict".into(),
            remediation: None,
            retryable: true,
            details: None,
        });
    }
    let p = st
        .card_proposals
        .iter_mut()
        .find(|p| p.proposal_id == req.proposal_id)
        .ok_or_else(|| StudioError::unsupported("missing"))?;
    if p.draft_revision != req.expected_revision {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Cards proposal revision conflict".into(),
            remediation: None,
            retryable: true,
            details: None,
        });
    }
    p.draft_revision += 1;
    p.acceptance = None;
    p.items = req.cards.clone();
    Ok(p.clone())
}

pub(super) fn save_card_project(
    st: &mut FakeStudioState,
    req: &SaveCardProjectRequest,
) -> Result<CardProjectSummary, StudioError> {
    let p = st
        .card_projects
        .iter_mut()
        .find(|p| p.document_id == req.document_id)
        .ok_or_else(|| StudioError {
            code: "not_found".into(),
            message: "Card project not found".into(),
            remediation: None,
            retryable: false,
            details: None,
        })?;
    if p.publication_revision != req.expected_publication_revision {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Card publication revision conflict".into(),
            remediation: None,
            retryable: true,
            details: None,
        });
    }
    if req
        .cards
        .iter()
        .any(|c| c.text_kind == "quotation" && c.back != "원본 대사")
    {
        return Err(StudioError {
            code: "invalid_argument".into(),
            message: "Quotation card back must match joined source cues".into(),
            remediation: None,
            retryable: false,
            details: None,
        });
    }
    p.publication_revision += 1;
    p.edit_revision = req.next_edit_revision;
    p.cards = req.cards.clone();
    p.caption_draft = req.caption_draft.clone();
    Ok(p.clone())
}

pub(super) fn export_card_review_png(
    st: &mut FakeStudioState,
    req: &ExportCardReviewPngRequest,
) -> Result<CardReviewPngReceipt, StudioError> {
    if !st.caps.card_review_png {
        return Err(StudioError::unsupported(
            "카드 검토 PNG 내보내기는 Windows card-review-export 빌드가 필요합니다.",
        ));
    }
    if !req.review_artifact_only {
        return Err(StudioError {
            code: "needs_input".into(),
            message: "review_artifact_only acknowledgement required".into(),
            remediation: None,
            retryable: false,
            details: None,
        });
    }
    st.card_review_calls.push(req.clone());
    Ok(CardReviewPngReceipt {
        output_path: req.output_path.clone(),
        output_sha256: "c".repeat(64),
        output_bytes: 16_384,
        state: "review_artifact".into(),
        quality_approved: false,
        template_approved: false,
        overwrite: false,
        limitations: vec!["glyph_coverage_unmeasured".into()],
    })
}

pub(super) fn list_highlight_proposals(
    st: &FakeStudioState,
) -> Result<CorrectionProposalList, StudioError> {
    let rows = st
        .highlight_proposals
        .iter()
        .map(|p| CorrectionProposalRow {
            proposal_id: p.proposal_id.clone(),
            draft_revision: p.draft_revision,
            draft_state: p.draft_state.clone(),
            source_id: p.source_id.clone(),
            source_revision: p.source_revision,
            source_sha256: p.source_sha256.clone(),
            typed_item_count: p.items.len() as u32,
        })
        .collect();
    Ok(CorrectionProposalList {
        rows,
        has_next_page: false,
        next_cursor: None,
    })
}

pub(super) fn list_card_proposals(
    st: &FakeStudioState,
) -> Result<CorrectionProposalList, StudioError> {
    let rows = st
        .card_proposals
        .iter()
        .map(|p| CorrectionProposalRow {
            proposal_id: p.proposal_id.clone(),
            draft_revision: p.draft_revision,
            draft_state: p.draft_state.clone(),
            source_id: p.source_id.clone(),
            source_revision: p.source_revision,
            source_sha256: p.source_sha256.clone(),
            typed_item_count: p.items.len() as u32,
        })
        .collect();
    Ok(CorrectionProposalList {
        rows,
        has_next_page: false,
        next_cursor: None,
    })
}

pub(super) fn mutate_job_batch(
    st: &mut FakeStudioState,
    batch_id: &str,
    expected_revision: u64,
) -> Result<JobBatchSnapshot, StudioError> {
    if !st.caps.job_batches {
        return Err(StudioError::unsupported("job_batches requires job host"));
    }
    let b = st
        .job_batches
        .iter_mut()
        .find(|b| b.batch_id == batch_id)
        .ok_or_else(|| StudioError::unsupported("missing"))?;
    if b.revision != expected_revision {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Batch revision conflict".into(),
            remediation: None,
            retryable: true,
            details: None,
        });
    }
    b.revision += 1;
    b.states_summary = "submitted: 1".into();
    Ok(b.clone())
}
