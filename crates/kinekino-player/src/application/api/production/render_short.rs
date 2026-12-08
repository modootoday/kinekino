//! Direct `production.render_short` wire preflight & schema; execution stays Jobs-only.
use super::super::{ApiError, ErrorCode, Request};
use crate::{
    application::clip_render::{ClipRenderRequest, RENDER_OPERATION},
    domain::identifiers::{valid_id, valid_sha256},
};
use serde_json::{Value, json};

pub(in crate::application::api) const COMMAND: &str = RENDER_OPERATION;

pub(in crate::application::api) fn execute(request: &Request) -> Result<Value, ApiError> {
    let input: ClipRenderRequest =
        serde_json::from_value(request.payload.clone()).map_err(|_| {
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Expected strict saved clip render request",
            )
        })?;
    if !valid_id(&input.project.document_id)
        || input.project.publication_revision.0 == 0
        || !valid_sha256(&input.project.publication_sha256)
        || !input.review_artifact_only
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Pinned review clip publication required",
        ));
    }
    if request.context.expected_revision.is_some()
        || request.context.idempotency_key.is_some()
        || request.context.timeout_ms.is_some()
    {
        return Err(ApiError::new(
            ErrorCode::Unsupported,
            "Direct clip render does not support revision, idempotency or timeout options",
        ));
    }
    Err(ApiError::new(
        ErrorCode::Unsupported,
        "Direct clip render is unavailable; submit production.render_short via jobs.submit",
    ))
}

pub(in crate::application::api) fn schema(request: &Request) -> Result<Value, ApiError> {
    if request
        .payload
        .as_object()
        .is_none_or(|payload| payload.len() != 1)
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Render short schema accepts command only",
        ));
    }
    let mut context = super::super::schema::context_schema();
    for field in ["expected_revision", "idempotency_key", "timeout_ms"] {
        context["properties"][field] = json!({
            "type": "null",
            "description": "Unavailable for direct production.render_short; submit via jobs.submit"
        });
    }
    Ok(json!({
        "schema_version": "1",
        "command": COMMAND,
        "status": "unsupported",
        "execution_mode": "jobs_only",
        "request": {
            "type": "object",
            "additionalProperties": false,
            "required": ["context", "command", "payload"],
            "properties": {
                "context": context,
                "command": { "const": COMMAND },
                "payload": ClipRenderRequest::schema()
            }
        },
        "response": {
            "type": "object",
            "additionalProperties": false,
            "required": ["api_version", "request_id", "ok", "data", "error"],
            "properties": {
                "api_version": { "const": "1" },
                "request_id": { "type": "string" },
                "ok": { "type": "boolean" },
                "data": {},
                "error": { "type": ["object", "null"] }
            }
        },
        "error_codes": ErrorCode::ALL,
        "automatic_retry": false
    }))
}
