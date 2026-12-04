//! Subject segmentation wire projection; decoding, inference and publication remain behind the application port.
mod schema;
use super::{ApiError, ErrorCode, Request};
use crate::{
    application::segment_subject::SubjectSegmentationPort,
    domain::segment_subject::SegmentSubjectRequest,
};
use serde_json::Value;

pub(super) const COMMAND: &str = "production.segment_subject";
pub(super) type SegmentPort = dyn SubjectSegmentationPort + Send + Sync;

pub(super) fn execute(request: &Request, port: Option<&SegmentPort>) -> Result<Value, ApiError> {
    let input: SegmentSubjectRequest =
        serde_json::from_value(request.payload.clone()).map_err(|_| {
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Expected absolute local source_path, output_mask_path and model",
            )
        })?;
    input
        .validate()
        .map_err(|message| ApiError::new(ErrorCode::InvalidArgument, message))?;
    if request.context.expected_revision.is_some()
        || request.context.idempotency_key.is_some()
        || request.context.timeout_ms.is_some()
    {
        return Err(ApiError::new(
            ErrorCode::Unsupported,
            "Subject segmentation does not support revision, idempotency or timeout options",
        ));
    }
    let port = port.ok_or_else(|| {
        ApiError::new(
            ErrorCode::Unsupported,
            "No subject segmentation adapter configured",
        )
    })?;
    serde_json::to_value(crate::application::segment_subject::segment(port, &input)?)
        .map_err(|_| ApiError::new(ErrorCode::Internal, "Invalid subject segmentation receipt"))
}

pub(super) fn schema(request: &Request, available: bool) -> Result<Value, ApiError> {
    schema::schema(COMMAND, request, available)
}

pub(super) fn capabilities(value: &mut Value, available: bool) {
    schema::capabilities(COMMAND, value, available);
}
