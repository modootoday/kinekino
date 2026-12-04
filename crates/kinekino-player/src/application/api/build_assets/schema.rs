//! Schema and capabilities for direct `production.build_assets`.
use super::super::{ApiError, ErrorCode, Request};
use crate::application::asset_bundle::AssetBundleRequest;
use serde_json::{Value, json};

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type":"object","additionalProperties":false,"properties":properties,"required":required})
}

pub(super) fn schema(command: &str, request: &Request, available: bool) -> Result<Value, ApiError> {
    if request
        .payload
        .as_object()
        .is_none_or(|payload| payload.len() != 1)
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Build assets schema accepts command only",
        ));
    }
    let mut context = super::super::schema::context_schema();
    for field in ["expected_revision", "idempotency_key", "timeout_ms"] {
        context["properties"][field] = json!({"type":"null","description":"Unavailable for synchronous production.build_assets"});
    }
    let mut payload = AssetBundleRequest::schema();
    let outputs = object(
        json!({
            "rgba_png": {"type":"boolean"},
            "mask_png": {"type":"boolean"},
            "manifest_json": {"type":"boolean"}
        }),
        &["rgba_png", "mask_png", "manifest_json"],
    );
    payload["properties"]["outputs"] = outputs;
    payload["properties"]["acknowledge_unreviewed_masks"] = json!({"type":["boolean","null"]});

    let response_data = json!({
        "type": "object",
        "additionalProperties": false,
        "required": [
            "schema_version",
            "artifact_id",
            "output_dir",
            "manifest_sha256",
            "emitted_files",
            "manifest",
            "outputs",
            "quality_approved",
            "colorimetry_verified"
        ],
        "properties": {
            "schema_version": {"const":"asset-build-receipt/1"},
            "artifact_id": {"type":"string"},
            "output_dir": {"type":"string"},
            "manifest_sha256": {"type":["string","null"]},
            "emitted_files": {"type":"array"},
            "manifest": {"type":"object"},
            "outputs": {"type":"object"},
            "quality_approved": {"const":false},
            "colorimetry_verified": {"const":false}
        }
    });
    Ok(json!({
        "schema_version": "1",
        "command": command,
        "status": if available { "supported" } else { "unsupported" },
        "request": object(json!({"context":context,"command":{"const":command},"payload":payload}), &["context","command","payload"]),
        "response": object(json!({"api_version":{"const":"1"},"request_id":{"type":"string"},"ok":{"type":"boolean"},"data":{"anyOf":[response_data,{"type":"null"}]},"error":{"type":["object","null"]}}), &["api_version","request_id","ok","data","error"]),
        "error_codes": ErrorCode::ALL,
        "automatic_retry": false,
        "constraints": {
            "observed_video_supported": true,
            "reference_review_supported": true,
            "recomposition_verified": true,
            "quality_approved": false,
            "colorimetry_verified": false
        }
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
    value["asset_build"] = json!({
        "available": available,
        "order_bases": ["single_frame", "declared_frame_order", "source_video_clock"],
        "origins": ["static_png", "observed_video"],
        "review_modes": ["unreviewed_acknowledged", "reference"],
        "recomposition_verification": true,
        "selectable_outputs": ["rgba_png", "mask_png", "manifest_json"],
        "overwrite": false,
        "quality_approved": false,
        "colorimetry_verified": false
    });
}
