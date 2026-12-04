//! Schema and capabilities for `production.package_projection`.
use super::super::{ApiError, ErrorCode, Request};
use crate::domain::{
    frame_capture::{MAX_FRAME_PIXELS, MAX_FRAME_PNG_BYTES},
    projection::MAX_PROJECTION_VERTICES,
};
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
            "Package projection schema accepts command only",
        ));
    }
    let mut context = super::super::schema::context_schema();
    for field in ["expected_revision", "idempotency_key", "timeout_ms"] {
        context["properties"][field] = json!({
            "type": "null",
            "description": "Unavailable for synchronous production.package_projection"
        });
    }
    let path = json!({
        "type": "string",
        "minLength": 1,
        "description": "Absolute local path; no URLs, UNC, or relative paths"
    });
    let payload = object(
        json!({
            "source_rgb_path": path,
            "expected_source_rgb_sha256": {"type": ["string", "null"]},
            "source_mask_path": {"type": ["string", "null"]},
            "expected_source_mask_sha256": {"type": ["string", "null"]},
            "output_dir": path,
            "sub_mode": {"type": "string", "enum": ["depth_25d", "projection_package"]},
            "geometry_mode": {"type": "string", "enum": ["layered_planes", "constrained_depth_mesh"]},
            "depth_source": {"type": "object"},
            "depth_edit": {"type": "object"},
            "camera": {"type": "object"},
            "alpha_mode": {"type": ["string", "null"], "enum": ["OPAQUE", "MASK", "BLEND", null]},
            "opacity": {"type": ["number", "null"], "minimum": 0.0, "maximum": 1.0},
            "source_pts_us": {"type": ["string", "null"], "pattern": "^[0-9]+$"},
            "source_rotation_deg": {"type": "integer", "enum": [0, 90, 180, 270]},
            "confirmed": {"type": "boolean", "default": false},
            "full_3d": {"type": "boolean", "const": false},
            "rigging": {"type": "boolean", "const": false},
            "vertex_budget": {"type": ["integer", "null"], "minimum": 1, "maximum": MAX_PROJECTION_VERTICES}
        }),
        &["source_rgb_path", "output_dir", "depth_source"],
    );
    let response_data = object(
        json!({
            "schema_version": {"const": "projection-package-receipt/1"},
            "output_dir": path,
            "scene_glb_path": path,
            "scene_glb_sha256": {"type": "string"},
            "scene_glb_bytes": {"type": "integer", "minimum": 1},
            "projection_json_path": path,
            "projection_json_sha256": {"type": "string"},
            "hole_mask_path": path,
            "hole_mask_sha256": {"type": "string"},
            "emitted_files": {"type": "array", "items": {"type": "string"}},
            "vertex_count": {"type": "integer", "minimum": 1, "maximum": MAX_PROJECTION_VERTICES},
            "triangle_count": {"type": "integer", "minimum": 1},
            "plane_count": {"type": "integer", "minimum": 1},
            "review_state": {"const": "unreviewed"},
            "quality_approved": {"const": false},
            "external_viewer_roundtrip": {"const": "unverified"},
            "full_3d_research_gate": {"const": "disabled"},
            "spec": {"type": "object"}
        }),
        &[
            "schema_version",
            "output_dir",
            "scene_glb_path",
            "scene_glb_sha256",
            "scene_glb_bytes",
            "projection_json_path",
            "projection_json_sha256",
            "hole_mask_path",
            "hole_mask_sha256",
            "emitted_files",
            "vertex_count",
            "triangle_count",
            "plane_count",
            "review_state",
            "quality_approved",
            "external_viewer_roundtrip",
            "full_3d_research_gate",
            "spec",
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
        "constraints": {
            "full_3d_mesh_generation": false,
            "rigging_generation": false,
            "unseen_region_hallucination": false,
            "quality_approved": false,
            "external_viewer_roundtrip": "unverified",
            "max_projection_vertices": MAX_PROJECTION_VERTICES,
            "max_pixels": MAX_FRAME_PIXELS,
            "max_png_bytes": MAX_FRAME_PNG_BYTES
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
    value["projection_packaging"] = json!({
        "available": available,
        "formats": ["glb", "json", "png"],
        "depth_kinds": ["relative", "metric"],
        "manual_plane_fallback": true,
        "hole_marking": true,
        "unseen_region_hallucination": false,
        "full_3d_research_gate": "disabled",
        "full_3d_mesh_generation": false,
        "rigging_generation": false,
        "review_state": "unreviewed",
        "quality_approved": false,
        "external_viewer_roundtrip": "unverified",
        "max_projection_vertices": MAX_PROJECTION_VERTICES,
        "overwrite": false
    });
}
