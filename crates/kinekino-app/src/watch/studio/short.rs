//! Short clip project, highlight proposal, and job batch bridge methods (`kinekino-app`).
use super::StudioBridge;
use super::mappers::{map_job_detail, map_proposal_list, parse_opt_u64, parse_u64};
use super::subtitles::map_acceptance_summary;
use kinekino_core::studio::*;
use serde_json::{Value, json};

fn format_us(us: u64) -> String {
    let secs = us / 1_000_000;
    let m = secs / 60;
    let s = secs % 60;
    format!("{m}:{s:02}")
}

pub(super) fn list_clip_presets(
    bridge: &StudioBridge,
) -> Result<Vec<ClipPresetOption>, StudioError> {
    let caps = bridge.call("capabilities", None, json!({}))?;
    let verified = caps["clip_presets"]["engine_availability_verified"]
        .as_bool()
        .unwrap_or(false);
    let presets = caps["clip_presets"]["presets"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|entry| {
                    let def = &entry["definition"];
                    let prof = &def["profile"];
                    let pin = &entry["preset"]["catalog"];
                    ClipPresetOption {
                        preset_id: def["preset_id"].as_str().unwrap_or("").to_owned(),
                        revision: parse_u64(&def["revision"]),
                        sha256: pin["sha256"].as_str().unwrap_or("").to_owned(),
                        label: def["label"].as_str().unwrap_or("").to_owned(),
                        width: prof["width"].as_u64().unwrap_or(1080) as u32,
                        height: prof["height"].as_u64().unwrap_or(1920) as u32,
                        max_duration_us: parse_u64(&def["max_duration_us"]),
                        has_audio: !prof["audio_codec"].is_null(),
                        engine_availability_verified: verified,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(presets)
}

fn map_clip_summary(data: &Value) -> ClipProjectSummary {
    let doc = &data["publication"]["document"];
    let seg = &doc["segments"][0];
    let crop = &seg["crop_keys"][0]["crop"];
    ClipProjectSummary {
        document_id: doc["document_id"].as_str().unwrap_or("").to_owned(),
        publication_revision: parse_u64(&data["latest_publication_revision"]),
        publication_sha256: data["publication_sha256"].as_str().unwrap_or("").to_owned(),
        edit_revision: parse_u64(&doc["revision"]),
        segment_count: doc["segments"].as_array().map_or(0, |a| a.len()),
        start_us: parse_u64(&seg["range"]["start_us"]),
        end_us: parse_u64(&seg["range"]["end_us"]),
        crop: ClipCropRect {
            left: crop["left"].as_u64().unwrap_or(0) as u32,
            top: crop["top"].as_u64().unwrap_or(0) as u32,
            width: crop["width"].as_u64().unwrap_or(600_000) as u32,
            height: crop["height"].as_u64().unwrap_or(1_000_000) as u32,
        },
        preset_id: doc["preset"]["catalog"]["artifact_id"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        cut_mode: doc["cut_mode"]
            .as_str()
            .unwrap_or("exact_reencode")
            .to_owned(),
    }
}

pub(super) fn inspect_clip_project(
    bridge: &StudioBridge,
    document_id: &str,
    revision: Option<u64>,
) -> Result<ClipProjectSummary, StudioError> {
    let data = bridge.call(
        "clip_projects.inspect",
        None,
        json!({
            "document_id": document_id,
            "publication_revision": revision.map(|r| r.to_string()),
        }),
    )?;
    Ok(map_clip_summary(&data))
}

pub(super) fn save_clip_project(
    bridge: &StudioBridge,
    req: &SaveClipProjectRequest,
) -> Result<ClipProjectSummary, StudioError> {
    let current = bridge.call(
        "clip_projects.inspect",
        None,
        json!({
            "document_id": req.document_id,
            "publication_revision": req.expected_publication_revision.to_string(),
        }),
    )?;
    let mut doc = current["publication"]["document"].clone();
    doc["revision"] = json!(req.next_edit_revision.to_string());
    if let Some(segs) = doc["segments"].as_array_mut()
        && let Some(seg) = segs.first_mut()
    {
        seg["range"] = json!({
            "start_us": req.start_us.to_string(),
            "end_us": req.end_us.to_string(),
        });
        if let Some(keys) = seg["crop_keys"].as_array_mut()
            && let Some(first) = keys.first_mut()
        {
            first["source_us"] = json!(req.start_us.to_string());
            first["crop"] = json!({
                "left": req.crop.left,
                "top": req.crop.top,
                "width": req.crop.width,
                "height": req.crop.height,
            });
        }
    }
    if !req.preset_id.trim().is_empty() {
        let caps = bridge.call("capabilities", None, json!({}))?;
        if let Some(preset) = caps["clip_presets"]["presets"].as_array().and_then(|arr| {
            arr.iter()
                .find(|p| p["definition"]["preset_id"].as_str() == Some(req.preset_id.as_str()))
        }) {
            doc["preset"] = preset["preset"].clone();
        }
    }
    let saved = bridge.call(
        "clip_projects.save_revision",
        Some(req.expected_publication_revision.to_string()),
        json!({ "document": doc }),
    )?;
    Ok(map_clip_summary(&saved))
}

pub(super) fn submit_render_short(
    bridge: &StudioBridge,
    req: &RenderShortRequest,
) -> Result<JobDetail, StudioError> {
    let data = bridge.call_job_host(
        "jobs.submit",
        None,
        Some(req.idempotency_key.clone()),
        json!({
            "operation": "production.render_short",
            "parameters": {
                "project": {
                    "document_id": req.document_id,
                    "publication_revision": req.publication_revision.to_string(),
                    "publication_sha256": req.publication_sha256,
                },
                "review_artifact_only": req.review_artifact_only,
            }
        }),
    )?;
    Ok(map_job_detail(&data))
}

pub(super) fn list_highlight_proposals(
    bridge: &StudioBridge,
) -> Result<CorrectionProposalList, StudioError> {
    let data = bridge.call(
        "proposals.list",
        None,
        json!({ "task": "highlights", "limit": 50 }),
    )?;
    Ok(map_proposal_list(&data))
}

fn map_highlight_detail(raw: &Value) -> HighlightProposalDetail {
    let doc = &raw["document"];
    let src = &doc["source"];
    let cues = src["cues"].as_array();
    let items = doc["draft"]["highlights"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|h| {
                    let source_refs: Vec<String> = h["source_refs"]
                        .as_array()
                        .map(|refs| {
                            refs.iter()
                                .filter_map(|v| v.as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default();
                    let mut start_us: Option<u64> = None;
                    let mut end_us: Option<u64> = None;
                    if let Some(cue_arr) = cues {
                        for cid in &source_refs {
                            if let Some(cue) = cue_arr
                                .iter()
                                .find(|c| c["cue_id"].as_str() == Some(cid.as_str()))
                            {
                                if let Some(s) = parse_opt_u64(&cue["start_us"]) {
                                    start_us = Some(start_us.map_or(s, |cur| cur.min(s)));
                                }
                                if let Some(e) = parse_opt_u64(&cue["end_us"]) {
                                    end_us = Some(end_us.map_or(e, |cur| cur.max(e)));
                                }
                            }
                        }
                    }
                    let time_range_label = match (start_us, end_us) {
                        (Some(s), Some(e)) => format!("{} - {}", format_us(s), format_us(e)),
                        _ => "시간 미지정 (cue 참조)".into(),
                    };
                    HighlightItem {
                        title: h["title"].as_str().unwrap_or("").to_owned(),
                        source_refs,
                        start_us,
                        end_us,
                        time_range_label,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let acc = &raw["acceptance"];
    HighlightProposalDetail {
        proposal_id: doc["proposal_id"].as_str().unwrap_or("").to_owned(),
        draft_revision: parse_u64(&doc["draft_revision"]),
        draft_state: doc["state"].as_str().unwrap_or("editable").to_owned(),
        source_id: src["source_id"].as_str().unwrap_or("").to_owned(),
        source_revision: parse_u64(&src["source_revision"]),
        source_sha256: src["source_sha256"].as_str().unwrap_or("").to_owned(),
        generated_raw: doc["generated"]["raw_text"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        items,
        acceptance: (!acc.is_null()).then(|| map_acceptance_summary(acc)),
    }
}

pub(super) fn inspect_highlight_proposal(
    bridge: &StudioBridge,
    proposal_id: &str,
) -> Result<HighlightProposalDetail, StudioError> {
    let raw = bridge.call(
        "proposals.inspect",
        None,
        json!({ "proposal_id": proposal_id }),
    )?;
    Ok(map_highlight_detail(&raw))
}

pub(super) fn edit_highlight_proposal(
    bridge: &StudioBridge,
    req: &EditHighlightsRequest,
) -> Result<HighlightProposalDetail, StudioError> {
    let highlights: Vec<Value> = req
        .highlights
        .iter()
        .map(|(title, refs)| json!({ "title": title, "source_refs": refs }))
        .collect();
    let _ = bridge.call(
        "proposals.edit",
        Some(req.expected_revision.to_string()),
        json!({
            "proposal_id": req.proposal_id,
            "draft": { "task": "highlights", "highlights": highlights },
        }),
    )?;
    inspect_highlight_proposal(bridge, &req.proposal_id)
}

fn map_batch_snapshot(data: &Value) -> JobBatchSnapshot {
    let receipt = if data["receipt"].is_object() {
        &data["receipt"]
    } else {
        data
    };
    let states_summary = receipt["states"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(k, v)| format!("{k}: {}", v.as_u64().unwrap_or(0)))
                .collect::<Vec<_>>()
                .join(" · ")
        })
        .unwrap_or_else(|| "—".into());
    let entries = data["entries"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|e| {
                    let progress = &e["progress"];
                    let state_label = progress["state"].as_str().unwrap_or("unknown").to_owned();
                    let error_message = progress["error"]["message"]
                        .as_str()
                        .or_else(|| progress["last_error"]["message"].as_str())
                        .map(str::to_owned);
                    JobBatchEntryView {
                        item_id: e["input"]["item_id"].as_str().unwrap_or("").to_owned(),
                        operation: e["input"]["request"]["operation"]
                            .as_str()
                            .unwrap_or("")
                            .to_owned(),
                        state_label,
                        error_message,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    JobBatchSnapshot {
        batch_id: receipt["batch_id"].as_str().unwrap_or("").to_owned(),
        revision: parse_u64(&receipt["revision"]),
        total: receipt["total"].as_u64().unwrap_or(0) as usize,
        states_summary,
        entries,
    }
}

pub(super) fn inspect_job_batch(
    bridge: &StudioBridge,
    batch_id: &str,
) -> Result<JobBatchSnapshot, StudioError> {
    let data = bridge.call_job_host(
        "job_batches.inspect",
        None,
        None,
        json!({ "batch_id": batch_id, "offset": 0, "limit": 8 }),
    )?;
    Ok(map_batch_snapshot(&data))
}

pub(super) fn mutate_job_batch(
    bridge: &StudioBridge,
    batch_id: &str,
    expected_revision: u64,
    action: JobBatchAction,
) -> Result<JobBatchSnapshot, StudioError> {
    let cmd = match action {
        JobBatchAction::Submit => "job_batches.submit",
        JobBatchAction::Refresh => "job_batches.refresh",
        JobBatchAction::RetryFailed => "job_batches.retry_failed",
    };
    let _ = bridge.call_job_host(
        cmd,
        Some(expected_revision.to_string()),
        None,
        json!({ "batch_id": batch_id }),
    )?;
    inspect_job_batch(bridge, batch_id)
}
