//! Direct `production.export_cards` wire preflight & schema; execution stays Jobs-only.
use super::super::{ApiError, ErrorCode, Request};
use crate::{
    application::card_bundle::{CardBundleRequest, EXPORT_OPERATION},
    domain::identifiers::{valid_id, valid_sha256},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(in crate::application::api) const COMMAND: &str = EXPORT_OPERATION;

pub(in crate::application::api) fn execute(request: &Request) -> Result<Value, ApiError> {
    let input: CardBundleRequest =
        serde_json::from_value(request.payload.clone()).map_err(|_| {
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Expected strict card bundle request",
            )
        })?;
    if !valid_id(&input.project.document_id)
        || input.project.publication_revision.0 == 0
        || !valid_sha256(&input.project.publication_sha256)
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Exact saved card publication identity is required",
        ));
    }
    let mut seen = BTreeSet::new();
    for frame in &input.frames {
        if !valid_id(&frame.artifact_id)
            || !valid_sha256(&frame.png_sha256)
            || !seen.insert(frame.artifact_id.as_str())
        {
            return Err(ApiError::new(
                ErrorCode::InvalidArgument,
                "Frame selections must have unique valid identities and SHA256",
            ));
        }
    }
    if request.context.expected_revision.is_some()
        || request.context.idempotency_key.is_some()
        || request.context.timeout_ms.is_some()
    {
        return Err(ApiError::new(
            ErrorCode::Unsupported,
            "Direct card export does not support revision, idempotency or timeout options",
        ));
    }
    Err(ApiError::new(
        ErrorCode::Unsupported,
        "Direct card export is unavailable; submit production.export_cards via jobs.submit",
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
            "Export cards schema accepts command only",
        ));
    }
    let mut context = super::super::schema::context_schema();
    for field in ["expected_revision", "idempotency_key", "timeout_ms"] {
        context["properties"][field] = json!({
            "type": "null",
            "description": "Unavailable for direct production.export_cards; submit via jobs.submit"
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
                "payload": CardBundleRequest::schema()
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
