use super::super::{ApiError, ErrorCode, Request};
use crate::domain::frame_capture::{MAX_FRAME_PIXELS, MAX_FRAME_PNG_BYTES};
use serde_json::{Value, json};

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type":"object","additionalProperties":false,"properties":properties,"required":required})
}

fn sha() -> Value {
    json!({"type":"string","pattern":"^[a-f0-9]{64}$"})
}

pub(super) fn schema(command: &str, request: &Request, available: bool) -> Result<Value, ApiError> {
    if request
        .payload
        .as_object()
        .is_none_or(|payload| payload.len() != 1)
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Segment subject schema accepts command only",
        ));
    }
    let mut context = super::super::schema::context_schema();
    for field in ["expected_revision", "idempotency_key", "timeout_ms"] {
        context["properties"][field] =
            json!({"type":"null","description":"Unavailable for synchronous subject segmentation"});
    }
    let path = json!({"type":"string","minLength":1,"description":"Absolute local .png path; no URLs, UNC or relative paths"});
    let payload = object(
        json!({
            "source_path": path,
            "expected_source_sha256": {"anyOf": [sha(), {"type":"null"}]},
            "output_mask_path": path,
            "model": {"type":"string","minLength":1},
            "source_pts_us": {"type":["string","null"],"pattern":"^[0-9]+$"},
            "confirmed": {"type":"boolean","default":false}
        }),
        &["source_path", "output_mask_path", "model"],
    );
    let point = object(
        json!({"x":{"type":"integer"},"y":{"type":"integer"}}),
        &["x", "y"],
    );
    let asset = object(
        json!({"asset_id":{"type":"string"},"path":path}),
        &["asset_id", "path"],
    );
    let subject = object(
        json!({
            "track_id": {"type":"string"},
            "polygon_px": {"anyOf": [{"type":"array","items":point}, {"type":"null"}]},
            "alpha_asset": {"anyOf": [asset, {"type":"null"}]},
            "review_state": {"const":"unreviewed"}
        }),
        &["track_id", "polygon_px", "alpha_asset", "review_state"],
    );
    let response_data = object(
        json!({
            "source_path": path,
            "source_sha256": sha(),
            "output_mask_path": path,
            "output_mask_sha256": sha(),
            "output_mask_bytes": {"type":"integer","minimum":1,"maximum":MAX_FRAME_PNG_BYTES},
            "width_px": {"type":"integer","minimum":1,"maximum":u32::MAX},
            "height_px": {"type":"integer","minimum":1,"maximum":u32::MAX},
            "source_pts_us": {"type":"string","pattern":"^[0-9]+$"},
            "coverage": {"type":"number","minimum":0.0,"maximum":1.0,"description":"Factual foreground pixel fraction, never confidence"},
            "subject": subject,
            "backend": {"type":"string"},
            "model": {"type":"string"},
            "cost_estimate_usd": {"type":"number","minimum":0.0}
        }),
        &[
            "source_path",
            "source_sha256",
            "output_mask_path",
            "output_mask_sha256",
            "output_mask_bytes",
            "width_px",
            "height_px",
            "source_pts_us",
            "coverage",
            "subject",
            "backend",
            "model",
            "cost_estimate_usd",
        ],
    );
    Ok(json!({
        "schema_version": "1",
        "command": command,
        "status": if available { "supported" } else { "unsupported" },
        "request": object(json!({"context":context,"command":{"const":command},"payload":payload}), &["context","command","payload"]),
        "response": object(json!({"api_version":{"const":"1"},"request_id":{"type":"string"},"ok":{"type":"boolean"},"data":{"anyOf":[response_data,{"type":"null"}]},"error":{"type":["object","null"]}}), &["api_version","request_id","ok","data","error"]),
        "error_codes": ErrorCode::ALL,
        "automatic_retry": false,
        "example": {"context": super::super::RequestContext::default(), "command": command, "payload": {"source_path":"D:/frames/source.png","expected_source_sha256":"a".repeat(64),"output_mask_path":"D:/masks/mask.png","model":"mock/segment","source_pts_us":"0"}}
    }))
}

pub(super) fn capabilities(command: &str, value: &mut Value, available: bool) {
    if let Some(commands) = value["commands"].as_array_mut() {
        for row in commands {
            if row["command"] == command {
                row["status"] = json!(if available {
                    "supported"
                } else {
                    "unsupported"
                });
            }
        }
    }
    value["subject_segmentation"] = json!({
        "available": available,
        "formats": ["png"],
        "animated_png": false,
        "network": false,
        "overwrite": false,
        "polarity": "larger_is_subject",
        "review_state": "unreviewed",
        "max_input_output_bytes": MAX_FRAME_PNG_BYTES,
        "max_pixels": MAX_FRAME_PIXELS,
        "ffmpeg_required": false,
        "automatic_retry": false,
        "timeout_supported": false
    });
}
