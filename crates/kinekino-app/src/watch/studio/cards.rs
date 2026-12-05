//! Card proposal, card project, template catalog, and card review PNG bridge (`kinekino-app`).
use super::StudioBridge;
use super::mappers::{map_job_detail, map_proposal_list, parse_opt_u64, parse_u64};
use super::subtitles::map_acceptance_summary;
use kinekino_core::studio::*;
use serde_json::{Value, json};

fn format_us(us: u64) -> String {
    let secs = us / 1_000_000;
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub(super) fn list_card_proposals(
    bridge: &StudioBridge,
) -> Result<CorrectionProposalList, StudioError> {
    let data = bridge.call(
        "proposals.list",
        None,
        json!({ "task": "cards", "limit": 50 }),
    )?;
    Ok(map_proposal_list(&data))
}

fn cue_range_label(cues: Option<&Vec<Value>>, source_refs: &[String]) -> String {
    let Some(cue_arr) = cues else {
        return "—".into();
    };
    let mut start: Option<u64> = None;
    let mut end: Option<u64> = None;
    for cid in source_refs {
        if let Some(c) = cue_arr
            .iter()
            .find(|c| c["cue_id"].as_str() == Some(cid.as_str()))
        {
            if let Some(s) = parse_opt_u64(&c["start_us"]) {
                start = Some(start.map_or(s, |cur| cur.min(s)));
            }
            if let Some(e) = parse_opt_u64(&c["end_us"]) {
                end = Some(end.map_or(e, |cur| cur.max(e)));
            }
        }
    }
    match (start, end) {
        (Some(s), Some(e)) => format!("{} - {}", format_us(s), format_us(e)),
        _ => "cue 참조".into(),
    }
}

fn map_cards_detail(raw: &Value) -> CardsProposalDetail {
    let doc = &raw["document"];
    let src = &doc["source"];
    let cues = src["cues"].as_array();
    let items = doc["draft"]["cards"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(index, c)| {
                    let source_refs: Vec<String> = c["source_refs"]
                        .as_array()
                        .map(|r| {
                            r.iter()
                                .filter_map(|v| v.as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default();
                    let time_range_label = cue_range_label(cues, &source_refs);
                    CardDraftItem {
                        index,
                        card_id: format!("card-{}", index + 1),
                        role: if index == 0 { "cover" } else { "body" }.into(),
                        text_kind: "manual".into(),
                        front: c["front"].as_str().unwrap_or("").to_owned(),
                        back: c["back"].as_str().unwrap_or("").to_owned(),
                        source_refs,
                        time_range_label,
                        alt_text_draft: String::new(),
                        frame_artifact_id: None,
                        frame_png_sha256: None,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let acc = &raw["acceptance"];
    CardsProposalDetail {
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

pub(super) fn inspect_cards_proposal(
    bridge: &StudioBridge,
    proposal_id: &str,
) -> Result<CardsProposalDetail, StudioError> {
    let raw = bridge.call(
        "proposals.inspect",
        None,
        json!({ "proposal_id": proposal_id }),
    )?;
    Ok(map_cards_detail(&raw))
}

pub(super) fn edit_cards_proposal(
    bridge: &StudioBridge,
    req: &EditCardsProposalRequest,
) -> Result<CardsProposalDetail, StudioError> {
    let cards: Vec<Value> = req
        .cards
        .iter()
        .map(|c| {
            json!({
                "front": c.front,
                "back": c.back,
                "source_refs": c.source_refs,
            })
        })
        .collect();
    let _ = bridge.call(
        "proposals.edit",
        Some(req.expected_revision.to_string()),
        json!({
            "proposal_id": req.proposal_id,
            "draft": { "task": "cards", "cards": cards },
        }),
    )?;
    inspect_cards_proposal(bridge, &req.proposal_id)
}

fn map_card_project_summary(data: &Value) -> CardProjectSummary {
    let doc = &data["publication"]["document"];
    let cues = doc["source"]["cues"].as_array();
    let canvas = &doc["layout"]["canvas"];
    let cards = doc["layout"]["cards"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(index, c)| {
                    let source_refs: Vec<String> = c["content"]["source_refs"]
                        .as_array()
                        .map(|r| {
                            r.iter()
                                .filter_map(|v| v.as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default();
                    let time_range_label = cue_range_label(cues, &source_refs);
                    CardDraftItem {
                        index,
                        card_id: c["card_id"].as_str().unwrap_or("").to_owned(),
                        role: c["role"].as_str().unwrap_or("body").to_owned(),
                        text_kind: c["text_kind"].as_str().unwrap_or("manual").to_owned(),
                        front: c["content"]["front"].as_str().unwrap_or("").to_owned(),
                        back: c["content"]["back"].as_str().unwrap_or("").to_owned(),
                        source_refs,
                        time_range_label,
                        alt_text_draft: c["alt_text_draft"].as_str().unwrap_or("").to_owned(),
                        frame_artifact_id: c["frame"]["artifact_id"].as_str().map(str::to_owned),
                        frame_png_sha256: c["frame"]["png_sha256"].as_str().map(str::to_owned),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    CardProjectSummary {
        document_id: doc["document_id"].as_str().unwrap_or("").to_owned(),
        publication_revision: parse_u64(&data["latest_publication_revision"]),
        publication_sha256: data["publication_sha256"].as_str().unwrap_or("").to_owned(),
        edit_revision: parse_u64(&doc["revision"]),
        caption_draft: doc["layout"]["caption_draft"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        canvas_width: canvas["width"].as_u64().unwrap_or(1080) as u32,
        canvas_height: canvas["height"].as_u64().unwrap_or(1350) as u32,
        template_id: canvas["template_id"].as_str().unwrap_or("").to_owned(),
        cards,
    }
}

pub(super) fn inspect_card_project(
    bridge: &StudioBridge,
    document_id: &str,
    revision: Option<u64>,
) -> Result<CardProjectSummary, StudioError> {
    let data = bridge.call(
        "card_projects.inspect",
        None,
        json!({
            "document_id": document_id,
            "publication_revision": revision.map(|r| r.to_string()),
        }),
    )?;
    Ok(map_card_project_summary(&data))
}

pub(super) fn save_card_project(
    bridge: &StudioBridge,
    req: &SaveCardProjectRequest,
) -> Result<CardProjectSummary, StudioError> {
    let current = bridge.call(
        "card_projects.inspect",
        None,
        json!({
            "document_id": req.document_id,
            "publication_revision": req.expected_publication_revision.to_string(),
        }),
    )?;
    let mut doc = current["publication"]["document"].clone();
    let existing_cards = doc["layout"]["cards"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    doc["revision"] = json!(req.next_edit_revision.to_string());
    doc["layout"]["caption_draft"] = json!(req.caption_draft);
    let next_cards: Vec<Value> = req
        .cards
        .iter()
        .map(|c| {
            let prev_frame = existing_cards
                .iter()
                .find(|ec| ec["card_id"].as_str() == Some(c.card_id.as_str()))
                .and_then(|ec| (!ec["frame"].is_null()).then(|| ec["frame"].clone()));
            json!({
                "card_id": c.card_id,
                "role": c.role,
                "text_kind": c.text_kind,
                "content": {
                    "front": c.front,
                    "back": c.back,
                    "source_refs": c.source_refs,
                },
                "frame": prev_frame,
                "alt_text_draft": c.alt_text_draft,
            })
        })
        .collect();
    doc["layout"]["cards"] = json!(next_cards);
    let saved = bridge.call(
        "card_projects.save_revision",
        Some(req.expected_publication_revision.to_string()),
        json!({ "document": doc }),
    )?;
    Ok(map_card_project_summary(&saved))
}

pub(super) fn list_card_templates(
    bridge: &StudioBridge,
) -> Result<Vec<CardTemplateOption>, StudioError> {
    let caps = bridge.call("capabilities", None, json!({}))?;
    if caps["card_templates"]["backend_available"].as_bool() != Some(true) {
        return Err(StudioError::unsupported(
            "카드 템플릿 카탈로그는 Windows card-review-export 빌드가 필요합니다.",
        ));
    }
    let out = caps["card_templates"]["templates"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|t| {
                    let c = &t["canvas"];
                    let tid = c["template_id"].as_str().unwrap_or("").to_owned();
                    let w = c["width"].as_u64().unwrap_or(1080) as u32;
                    let h = c["height"].as_u64().unwrap_or(1350) as u32;
                    CardTemplateOption {
                        label: format!("{tid} ({w}x{h})"),
                        template_id: tid,
                        template_version: c["template_version"].as_str().unwrap_or("").to_owned(),
                        template_sha256: c["template_sha256"].as_str().unwrap_or("").to_owned(),
                        width: w,
                        height: h,
                        frame_required: t["frame_required"].as_bool().unwrap_or(true),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(out)
}

pub(super) fn export_card_review_png(
    bridge: &StudioBridge,
    req: &ExportCardReviewPngRequest,
) -> Result<CardReviewPngReceipt, StudioError> {
    let inspected = bridge.call(
        "proposals.inspect_output_review_target",
        None,
        json!({ "proposal_id": req.proposal_id }),
    )?;
    let target = inspected["target"].clone();
    let template = match (
        &req.template_id,
        &req.template_version,
        &req.template_sha256,
    ) {
        (Some(id), Some(ver), Some(sha)) => json!({
            "id": id,
            "version": ver,
            "declaration_sha256": sha,
        }),
        _ => {
            let templates = list_card_templates(bridge)?;
            let first = templates
                .first()
                .ok_or_else(|| StudioError::unsupported("사용 가능한 카드 템플릿이 없습니다."))?;
            json!({
                "id": first.template_id,
                "version": first.template_version,
                "declaration_sha256": first.template_sha256,
            })
        }
    };
    let data = bridge.call(
        "production.export_card_review_png",
        None,
        json!({
            "target": target,
            "position": req.position.to_string(),
            "frame_path": req.frame_path,
            "frame_sha256": req.frame_sha256,
            "template": template,
            "output_path": req.output_path,
            "review_artifact_only": req.review_artifact_only,
        }),
    )?;
    Ok(CardReviewPngReceipt {
        output_path: data["output_path"]
            .as_str()
            .unwrap_or(&req.output_path)
            .to_owned(),
        output_sha256: data["output_sha256"].as_str().unwrap_or("").to_owned(),
        output_bytes: parse_u64(&data["output_bytes"]),
        state: data["state"]
            .as_str()
            .unwrap_or("review_artifact")
            .to_owned(),
        quality_approved: data["quality_approved"].as_bool().unwrap_or(false),
        template_approved: data["template_approved"].as_bool().unwrap_or(false),
        overwrite: data["overwrite"].as_bool().unwrap_or(false),
        limitations: data["limitations"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
    })
}

pub(super) fn export_cards_job_parameters(req: &ExportCardsJobRequest) -> Value {
    let frames: Vec<Value> = req
        .frames
        .iter()
        .map(|f| {
            json!({
                "artifact_id": f.artifact_id,
                "path": f.path,
                "png_sha256": f.png_sha256,
            })
        })
        .collect();
    json!({
        "project": {
            "document_id": req.document_id,
            "publication_revision": req.publication_revision.to_string(),
            "publication_sha256": req.publication_sha256,
        },
        "frames": frames,
        "output_directory": req.output_directory,
        "review_artifact_only": req.review_artifact_only,
    })
}

pub(super) fn submit_export_cards(
    bridge: &StudioBridge,
    req: &ExportCardsJobRequest,
) -> Result<JobDetail, StudioError> {
    let data = bridge.call_job_host(
        "jobs.submit",
        None,
        Some(req.idempotency_key.clone()),
        json!({
            "operation": "production.export_cards",
            "parameters": export_cards_job_parameters(req),
        }),
    )?;
    Ok(map_job_detail(&data))
}
