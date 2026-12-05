//! JSON-to-DTO mappers for `StudioBridge` (`kinekino-app` composition).
use kinekino_core::studio::*;
use serde_json::Value;

pub(super) fn parse_u64(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
        .unwrap_or(0)
}

pub(super) fn parse_opt_u64(v: &Value) -> Option<u64> {
    if v.is_null() {
        None
    } else {
        v.as_u64()
            .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
    }
}

pub(super) fn job_state_label(key: &str) -> &'static str {
    match key {
        "queued" => "대기",
        "running" => "실행 중",
        "cancelling" => "취소 중",
        "verifying" => "검증 중",
        "completed" => "완료",
        "needs_input" => "확인 필요",
        "failed" => "실패",
        "cancelled" => "취소됨",
        "interrupted" => "중단됨",
        _ => "알 수 없음",
    }
}

pub(super) fn task_label(task: &str) -> &'static str {
    match task {
        "asr" => "음성 인식",
        "text" => "텍스트",
        "ocr" => "화면 OCR",
        "subject" => "피사체 분할",
        "depth" => "깊이 추정",
        "speaker_segmentation" => "화자 분리",
        "speaker_embedding" => "화자 임베딩",
        "vad" => "음성 구간",
        "alignment" => "자막 정렬",
        _ => "기타",
    }
}

pub(super) fn map_job_summary(raw: &Value) -> JobSummary {
    let state_key = raw["state"].as_str().unwrap_or("unknown").to_owned();
    let sha = raw["input"]["source"]["sha256"].as_str().unwrap_or("");
    let short_sha = sha.get(..8).unwrap_or(sha);
    let src_bytes = parse_u64(&raw["input"]["source"]["bytes"]);
    let source_label = if short_sha.is_empty() {
        format!("{src_bytes} B")
    } else {
        format!("{short_sha} ({src_bytes} B)")
    };
    JobSummary {
        job_id: raw["job_id"].as_str().unwrap_or("").to_owned(),
        operation: raw["input"]["operation"].as_str().unwrap_or("").to_owned(),
        source_label,
        state_label: job_state_label(&state_key).to_owned(),
        state_key,
        revision: parse_u64(&raw["revision"]),
        attempt: parse_u64(&raw["attempt"]),
        output_path: raw["output"]["path"].as_str().map(str::to_owned),
        cancel_requested: raw["cancel_requested"].as_bool().unwrap_or(false),
        publication_started: raw["publication_started"].as_bool().unwrap_or(false),
    }
}

pub(super) fn map_job_detail(raw: &Value) -> JobDetail {
    let params = &raw["input"]["parameters"];
    let parameters_pretty =
        serde_json::to_string_pretty(params).unwrap_or_else(|_| "{}".to_owned());
    let failure = &raw["failure"];
    JobDetail {
        summary: map_job_summary(raw),
        source_sha256: raw["input"]["source"]["sha256"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        source_bytes: parse_u64(&raw["input"]["source"]["bytes"]),
        parameters_pretty,
        output_sha256: raw["output"]["sha256"].as_str().map(str::to_owned),
        output_bytes: parse_opt_u64(&raw["output"]["bytes"]),
        failure_message: failure["message"].as_str().map(str::to_owned),
        failure_remediation: failure["remediation"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        retryable: failure["retryable"].as_bool().unwrap_or(false),
    }
}

pub(super) fn map_model_summary(raw: &Value, file_count_override: Option<usize>) -> ModelSummary {
    let task = raw["task"].as_str().unwrap_or("").to_owned();
    ModelSummary {
        model_id: raw["model_id"].as_str().unwrap_or("").to_owned(),
        task_label: task_label(&task).to_owned(),
        task,
        repo_id: raw["repo_id"].as_str().unwrap_or("").to_owned(),
        revision: raw["revision"].as_str().unwrap_or("").to_owned(),
        format: raw["format"].as_str().unwrap_or("").to_owned(),
        quantization: raw["quantization"].as_str().unwrap_or("").to_owned(),
        license: raw["license"]["identifier"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        license_reference: raw["license"]["reference"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        runtime: raw["runtime"].as_str().unwrap_or("").to_owned(),
        min_runtime_version: raw["min_runtime_version"].as_str().unwrap_or("").to_owned(),
        file_count: file_count_override
            .unwrap_or_else(|| raw["file_count"].as_u64().unwrap_or(0) as usize),
    }
}

pub(super) fn map_losses(arr: Option<&Vec<Value>>) -> Vec<SubtitleLossItem> {
    arr.map(|items| {
        items
            .iter()
            .map(|l| SubtitleLossItem {
                code: l["code"].as_str().unwrap_or("").to_owned(),
                message: l["message"].as_str().unwrap_or("").to_owned(),
            })
            .collect()
    })
    .unwrap_or_default()
}

pub(super) fn parse_format_kind(
    raw: Option<&str>,
    fallback: SubtitleFormatKind,
) -> SubtitleFormatKind {
    match raw {
        Some("srt") => SubtitleFormatKind::Srt,
        Some("vtt") => SubtitleFormatKind::Vtt,
        Some("ass") => SubtitleFormatKind::Ass,
        _ => fallback,
    }
}

pub(super) fn serialize_err_to_studio(
    val: Value,
    message: String,
    remediation: String,
    retryable: bool,
    details: Value,
) -> StudioError {
    StudioError {
        code: val["code"]
            .as_str()
            .unwrap_or("invalid_argument")
            .to_owned(),
        message,
        remediation: (!remediation.is_empty()).then_some(remediation),
        retryable,
        details: (!details.is_null() && details != serde_json::json!({})).then_some(details),
    }
}

pub(super) fn map_proposal_list(data: &Value) -> CorrectionProposalList {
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
    CorrectionProposalList {
        rows,
        has_next_page: next_cursor.is_some(),
        next_cursor,
    }
}
