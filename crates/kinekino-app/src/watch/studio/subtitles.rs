//! Subtitle, transcript, correction proposal, and conversion bridge methods (`kinekino-app`).
use super::StudioBridge;
use super::mappers::{map_losses, parse_format_kind, parse_opt_u64, parse_u64};
use kinekino_core::studio::*;
use serde_json::{Value, json};

pub(super) fn preview_subtitle_convert(
    req: &ConvertSubtitlesRequest,
) -> Result<ConvertSubtitlesPreview, StudioError> {
    let range = match (req.range_in_us, req.range_out_us) {
        (Some(in_us), Some(out_us)) => Some((in_us, out_us)),
        _ => None,
    };
    kinekino_host::preview_subtitle_convert(
        &req.input_path,
        req.input_format.as_str(),
        req.output_format.as_str(),
        req.speaker_policy.as_str(),
        range,
    )
    .map(|p| ConvertSubtitlesPreview {
        cue_count: p.cue_count,
        source_preview: p.source_preview,
        target_preview: p.target_preview,
        losses: p
            .losses
            .into_iter()
            .map(|l| SubtitleLossItem {
                code: l.code,
                message: l.message,
            })
            .collect(),
    })
    .map_err(|e| {
        let val = serde_json::to_value(&e).unwrap_or_default();
        StudioError {
            code: val["code"]
                .as_str()
                .unwrap_or("invalid_argument")
                .to_owned(),
            message: e.message,
            remediation: (!e.remediation.is_empty()).then_some(e.remediation),
            retryable: e.retryable,
            details: (!e.details.is_null() && e.details != json!({})).then_some(e.details),
        }
    })
}

pub(super) fn read_subtitle_preview(path: &str, max_bytes: usize) -> Result<String, StudioError> {
    kinekino_host::read_subtitle_preview(path, max_bytes).map_err(|e| {
        let val = serde_json::to_value(&e).unwrap_or_default();
        StudioError {
            code: val["code"]
                .as_str()
                .unwrap_or("invalid_argument")
                .to_owned(),
            message: e.message,
            remediation: (!e.remediation.is_empty()).then_some(e.remediation),
            retryable: e.retryable,
            details: (!e.details.is_null() && e.details != json!({})).then_some(e.details),
        }
    })
}

pub(super) fn convert_subtitles(
    bridge: &StudioBridge,
    req: &ConvertSubtitlesRequest,
) -> Result<ConvertSubtitlesReceipt, StudioError> {
    let (cmd, payload) = match (req.range_in_us, req.range_out_us) {
        (Some(in_us), Some(out_us)) => (
            "subtitles.export_range",
            json!({
                "input_path": req.input_path,
                "output_path": req.output_path,
                "input_format": req.input_format.as_str(),
                "output_format": req.output_format.as_str(),
                "range": { "in_us": in_us.to_string(), "out_us": out_us.to_string() },
                "allow_loss": req.allow_loss,
                "speaker_policy": req.speaker_policy.as_str(),
            }),
        ),
        _ => (
            "subtitles.convert",
            json!({
                "input_path": req.input_path,
                "output_path": req.output_path,
                "input_format": req.input_format.as_str(),
                "output_format": req.output_format.as_str(),
                "allow_loss": req.allow_loss,
                "speaker_policy": req.speaker_policy.as_str(),
            }),
        ),
    };
    let data = bridge.call(cmd, None, payload)?;
    Ok(ConvertSubtitlesReceipt {
        output_path: data["output_path"]
            .as_str()
            .unwrap_or(&req.output_path)
            .to_owned(),
        output_format: parse_format_kind(data["output_format"].as_str(), req.output_format),
        cue_count: data["cue_count"].as_u64().unwrap_or(0) as usize,
        output_bytes: parse_u64(&data["output_bytes"]),
        losses: map_losses(data["losses"].as_array()),
        encoding: data["encoding"].as_str().unwrap_or("utf-8").to_owned(),
        overwrite: data["overwrite"].as_bool().unwrap_or(false),
    })
}

pub(super) fn subtitles_from_transcript(
    bridge: &StudioBridge,
    req: &TranscriptToSubtitlesRequest,
) -> Result<TranscriptToSubtitlesReceipt, StudioError> {
    let data = bridge.call(
        "subtitles.from_transcript",
        None,
        json!({
            "input_path": req.input_path,
            "output_path": req.output_path,
            "output_format": req.output_format.as_str(),
            "layout": {
                "max_chars": req.max_chars,
                "max_secs": req.max_secs,
                "min_secs": req.min_secs,
                "max_gap_secs": req.max_gap_secs,
            },
            "allow_loss": req.allow_loss,
        }),
    )?;
    Ok(TranscriptToSubtitlesReceipt {
        output_path: data["output_path"]
            .as_str()
            .unwrap_or(&req.output_path)
            .to_owned(),
        output_format: parse_format_kind(data["output_format"].as_str(), req.output_format),
        cue_count: data["cue_count"].as_u64().unwrap_or(0) as usize,
        source_chunks: data["source_chunks"].as_u64().unwrap_or(0) as usize,
        output_bytes: parse_u64(&data["output_bytes"]),
        losses: map_losses(data["losses"].as_array()),
        encoding: data["encoding"].as_str().unwrap_or("utf-8").to_owned(),
        overwrite: data["overwrite"].as_bool().unwrap_or(false),
    })
}

pub(super) fn list_correction_proposals(
    bridge: &StudioBridge,
) -> Result<CorrectionProposalList, StudioError> {
    let data = bridge.call(
        "proposals.list",
        None,
        json!({ "task": "correction", "limit": 50 }),
    )?;
    let rows = data["rows"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|r| CorrectionProposalRow {
                    proposal_id: r["proposal_id"].as_str().unwrap_or("").to_owned(),
                    draft_revision: parse_u64(&r["draft_revision"]),
                    draft_state: r["draft_state"].as_str().unwrap_or("editable").to_owned(),
                    source_id: r["source_id"].as_str().unwrap_or("").to_owned(),
                    source_revision: parse_u64(&r["source_revision"]),
                    source_sha256: r["source_sha256"].as_str().unwrap_or("").to_owned(),
                    typed_item_count: r["typed_item_count"].as_u64().unwrap_or(0) as u32,
                })
                .collect()
        })
        .unwrap_or_default();
    let next_cursor = data["next_cursor"].as_str().map(str::to_owned);
    Ok(CorrectionProposalList {
        rows,
        has_next_page: next_cursor.is_some(),
        next_cursor,
    })
}

pub(super) fn map_proposal_detail(raw: &Value) -> CorrectionProposalDetail {
    let doc = &raw["document"];
    let src = &doc["source"];
    let draft_edits = doc["draft"]["edits"].as_array();
    let is_cue_source = src["cues"].is_array();
    let items = if let Some(cues) = src["cues"].as_array() {
        cues.iter()
            .map(|c| {
                let cue_id = c["cue_id"].as_str().unwrap_or("").to_owned();
                let source_text = c["text"].as_str().unwrap_or("").to_owned();
                let edited_text = draft_edits
                    .and_then(|arr| {
                        arr.iter()
                            .find(|e| e["cue_id"].as_str() == Some(cue_id.as_str()))
                            .and_then(|e| e["text"].as_str())
                    })
                    .unwrap_or(source_text.as_str())
                    .to_owned();
                CorrectionCueItem {
                    cue_id,
                    start_us: parse_opt_u64(&c["start_us"]),
                    end_us: parse_opt_u64(&c["end_us"]),
                    source_text,
                    edited_text,
                    is_document_ref: false,
                }
            })
            .collect()
    } else if let Some(texts) = src["texts"].as_array() {
        texts
            .iter()
            .map(|t| {
                let ptr = t["inner_pointer"].as_str().unwrap_or("").to_owned();
                let source_text = t["text"].as_str().unwrap_or("").to_owned();
                let edited_text = draft_edits
                    .and_then(|arr| {
                        arr.iter()
                            .find(|e| {
                                e["source_ref"]["inner_pointer"].as_str() == Some(ptr.as_str())
                            })
                            .and_then(|e| e["text"].as_str())
                    })
                    .unwrap_or(source_text.as_str())
                    .to_owned();
                CorrectionCueItem {
                    cue_id: ptr,
                    start_us: None,
                    end_us: None,
                    source_text,
                    edited_text,
                    is_document_ref: true,
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let acc = &raw["acceptance"];
    let acceptance = (!acc.is_null()).then(|| map_acceptance_summary(acc));
    CorrectionProposalDetail {
        proposal_id: doc["proposal_id"].as_str().unwrap_or("").to_owned(),
        schema_version: doc["schema_version"].as_str().unwrap_or("1").to_owned(),
        draft_revision: parse_u64(&doc["draft_revision"]),
        draft_state: doc["state"].as_str().unwrap_or("editable").to_owned(),
        is_cue_source,
        source_id: src["source_id"].as_str().unwrap_or("").to_owned(),
        source_revision: parse_u64(&src["source_revision"]),
        source_sha256: src["source_sha256"].as_str().unwrap_or("").to_owned(),
        generated_raw: doc["generated"]["raw_text"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        import_error: doc["import_error"].as_str().map(str::to_owned),
        items,
        acceptance,
    }
}

pub(super) fn map_acceptance_summary(acc: &Value) -> ProposalAcceptanceSummary {
    ProposalAcceptanceSummary {
        proposal_id: acc["proposal_id"].as_str().unwrap_or("").to_owned(),
        draft_revision: parse_u64(&acc["draft_revision"]),
        source_id: acc["source_id"].as_str().unwrap_or("").to_owned(),
        source_revision: parse_u64(&acc["source_revision"]),
        source_sha256: acc["source_sha256"].as_str().unwrap_or("").to_owned(),
        output_revision: parse_u64(&acc["output_revision"]),
        automatic_application_enabled: acc["automatic_application_enabled"]
            .as_bool()
            .unwrap_or(false),
    }
}

pub(super) fn inspect_proposal(
    bridge: &StudioBridge,
    proposal_id: &str,
) -> Result<CorrectionProposalDetail, StudioError> {
    let raw = bridge.call(
        "proposals.inspect",
        None,
        json!({ "proposal_id": proposal_id }),
    )?;
    Ok(map_proposal_detail(&raw))
}

pub(super) fn edit_proposal_cues(
    bridge: &StudioBridge,
    req: &EditProposalCuesRequest,
) -> Result<CorrectionProposalDetail, StudioError> {
    if req.is_cue_source {
        let edits: Vec<Value> = req
            .edits
            .iter()
            .map(|(cue_id, text)| json!({ "cue_id": cue_id, "text": text }))
            .collect();
        let _ = bridge.call(
            "subtitles.edit_cues",
            Some(req.expected_revision.to_string()),
            json!({ "proposal_id": req.proposal_id, "edits": edits }),
        )?;
    } else {
        let raw = bridge.call(
            "proposals.inspect",
            None,
            json!({ "proposal_id": req.proposal_id }),
        )?;
        let src = &raw["document"]["source"];
        let sha = src["source_sha256"].as_str().unwrap_or("");
        let outer = src["selector"]["outer_pointer"]
            .as_str()
            .unwrap_or("/messages/0/content");
        let extraction = src["selector"]["extraction"]
            .as_str()
            .unwrap_or("asr_request_after_no_think_lf_v1");
        let edits: Vec<Value> = req
            .edits
            .iter()
            .map(|(ptr, text)| {
                json!({
                    "source_ref": {
                        "source_asset_sha256": sha,
                        "outer_pointer": outer,
                        "extraction": extraction,
                        "inner_pointer": ptr,
                    },
                    "text": text,
                })
            })
            .collect();
        let _ = bridge.call(
            "proposals.edit",
            Some(req.expected_revision.to_string()),
            json!({
                "proposal_id": req.proposal_id,
                "draft": { "task": "document_correction", "edits": edits },
            }),
        )?;
    }
    inspect_proposal(bridge, &req.proposal_id)
}

pub(super) fn accept_proposal(
    bridge: &StudioBridge,
    proposal_id: &str,
    target_source_revision: u64,
    expected_revision: u64,
) -> Result<ProposalAcceptanceSummary, StudioError> {
    let data = bridge.call(
        "proposals.accept",
        Some(expected_revision.to_string()),
        json!({
            "proposal_id": proposal_id,
            "target_source_revision": target_source_revision.to_string(),
        }),
    )?;
    Ok(map_acceptance_summary(&data))
}

pub(super) fn export_accepted_subtitles(
    bridge: &StudioBridge,
    req: &ExportAcceptedSubtitlesRequest,
) -> Result<ExportAcceptedSubtitlesReceipt, StudioError> {
    let inspected = bridge.call(
        "proposals.inspect_output_review_target",
        None,
        json!({ "proposal_id": req.proposal_id }),
    )?;
    let target = inspected["target"].clone();
    let data = bridge.call(
        "proposals.export_subtitles",
        None,
        json!({
            "target": target,
            "output_path": req.output_path,
            "output_format": req.output_format.as_str(),
            "allow_loss": req.allow_loss,
        }),
    )?;
    Ok(ExportAcceptedSubtitlesReceipt {
        output_path: data["output_path"]
            .as_str()
            .unwrap_or(&req.output_path)
            .to_owned(),
        output_format: parse_format_kind(data["output_format"].as_str(), req.output_format),
        output_sha256: data["output_sha256"].as_str().unwrap_or("").to_owned(),
        output_bytes: parse_u64(&data["output_bytes"]),
        cue_count: data["cue_count"].as_u64().unwrap_or(0) as usize,
        losses: map_losses(data["losses"].as_array()),
        overwrite: data["overwrite"].as_bool().unwrap_or(false),
    })
}
