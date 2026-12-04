mod ports;
use crate::{
    application::api::{ApiError, ErrorCode},
    domain::segment_subject::{SegmentSubjectReceipt, SegmentSubjectRequest},
};
use kinekino_inference::{InferenceError, executor::SegmentError};
pub use ports::SubjectSegmentationPort;

pub fn segment(
    port: &(impl SubjectSegmentationPort + ?Sized),
    request: &SegmentSubjectRequest,
) -> Result<SegmentSubjectReceipt, ApiError> {
    request
        .validate()
        .map_err(|message| ApiError::new(ErrorCode::InvalidArgument, message))?;
    port.segment(request)
}

pub fn map_segment_error(error: SegmentError) -> ApiError {
    match error {
        SegmentError::NeedsConfirm { reason } => ApiError::new(ErrorCode::NeedsInput, reason),
        SegmentError::Failed(err) => map_inference_error(err),
    }
}

pub fn map_inference_error(error: InferenceError) -> ApiError {
    match error {
        InferenceError::InvalidInput(msg) => ApiError::new(ErrorCode::InvalidArgument, msg),
        InferenceError::Unsupported(msg) => ApiError::new(ErrorCode::Unsupported, msg),
        InferenceError::ConsentRequired(msg) => ApiError::new(ErrorCode::NeedsInput, msg),
        InferenceError::Auth(msg) => ApiError::new(ErrorCode::PermissionDenied, msg),
        InferenceError::Budget(msg) => ApiError::new(ErrorCode::ResourceExhausted, msg),
        InferenceError::RateLimited(msg) => {
            let mut api = ApiError::new(ErrorCode::ResourceExhausted, msg);
            api.retryable = true;
            api
        }
        InferenceError::Unavailable(msg) => {
            let mut api = ApiError::new(ErrorCode::EngineFailed, msg);
            api.retryable = true;
            api
        }
        InferenceError::Timeout(msg) => {
            let mut api = ApiError::new(ErrorCode::Timeout, msg);
            api.retryable = true;
            api
        }
        InferenceError::Cancelled => ApiError::new(ErrorCode::Cancelled, "Segmentation cancelled"),
        InferenceError::Protocol(msg) => ApiError::new(ErrorCode::Internal, msg),
    }
}
