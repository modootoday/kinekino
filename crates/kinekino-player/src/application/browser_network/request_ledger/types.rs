use super::stream_expired;
use crate::application::api::{ApiError, ErrorCode};
use crate::application::browser_network::{
    NetworkResponse, ProtocolDocumentScope, RequestHeaderEvidence,
    request_headers::HeaderAssociation,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponsePurpose {
    PlayerScript,
    PlayerBootstrap,
    ManifestCandidate,
    MediaProbe,
}

/// A one-use capture capability derived from a matched request/response/finished observation.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct ResponseCapture {
    pub(super) request_headers: Option<RequestHeaderEvidence>,
    pub(super) request_method: String,
    pub(super) resource_type: Option<String>,
    pub(super) request_id: String,
    pub(super) attempt: u64,
    pub(super) scope: ProtocolDocumentScope,
    pub(super) response: NetworkResponse,
    pub(super) purpose: ResponsePurpose,
    pub(super) referer: Option<String>,
    pub(super) finished_encoded_bytes: u64,
}
impl ResponseCapture {
    pub fn request_headers(&self) -> Option<&RequestHeaderEvidence> {
        self.request_headers.as_ref()
    }
    pub fn request_method(&self) -> &str {
        &self.request_method
    }
    pub fn resource_type(&self) -> Option<&str> {
        self.resource_type.as_deref()
    }
    pub fn request_id(&self) -> &str {
        &self.request_id
    }
    pub fn scope(&self) -> &ProtocolDocumentScope {
        &self.scope
    }
    pub fn response(&self) -> &NetworkResponse {
        &self.response
    }
    pub fn purpose(&self) -> &ResponsePurpose {
        &self.purpose
    }
    pub fn referer(&self) -> Option<&str> {
        self.referer.as_deref()
    }
    pub fn attempt(&self) -> u64 {
        self.attempt
    }
    pub fn finished_encoded_bytes(&self) -> u64 {
        self.finished_encoded_bytes
    }
}
#[derive(Clone)]
pub struct ObservedResponseBody {
    pub capture: ResponseCapture,
    pub bytes: Arc<[u8]>,
}
#[derive(Clone, Serialize)]
pub struct RequestRecord {
    #[serde(skip)]
    pub(super) stream_lease: Option<Arc<MediaStreamBinding>>,
    pub(super) request_headers: Option<RequestHeaderEvidence>,
    pub(super) header_association: HeaderAssociation,
    pub(super) terminal: RequestTerminal,
    pub(super) request_id: String,
    pub(super) attempt: u64,
    pub(super) scope: ProtocolDocumentScope,
    pub(super) url: String,
    pub(super) method: String,
    pub(super) resource_type: Option<String>,
    pub(super) referer: Option<String>,
    pub(super) response: Option<NetworkResponse>,
    pub(super) finished_bytes: Option<u64>,
    pub(super) retired: bool,
    pub(super) capture_issued: bool,
    pub(super) body_consumed: bool,
}

pub(super) struct MediaStreamBinding {
    pub(super) replay_attempted: AtomicBool,
    pub(super) replay_consumed: AtomicBool,
    pub(super) scope: ProtocolDocumentScope,
    pub(super) request_id: String,
    pub(super) attempt: u64,
    pub(super) response: NetworkResponse,
    pub(super) headers: RequestHeaderEvidence,
}
/// Original live request/response admission; never serializable or constructible
/// from persisted resolution JSON. It does not assert that remote bytes are media.
pub struct MediaStreamAdmission {
    pub(super) binding: Arc<MediaStreamBinding>,
}
impl MediaStreamAdmission {
    pub(crate) fn reserve_replay(&self) -> Result<(), ApiError> {
        self.binding
            .replay_attempted
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| ())
            .map_err(|_| {
                ApiError::new(
                    ErrorCode::RevisionConflict,
                    "Original replay issuance was already attempted",
                )
            })
    }
    pub(crate) fn consume_replay(&self) -> Result<(), ApiError> {
        if !self.binding.replay_attempted.load(Ordering::Acquire) {
            return Err(stream_expired());
        }
        self.binding
            .replay_consumed
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| ())
            .map_err(|_| {
                ApiError::new(
                    ErrorCode::RevisionConflict,
                    "Original replay was already consumed",
                )
            })
    }
    pub(crate) fn scope(&self) -> &ProtocolDocumentScope {
        &self.binding.scope
    }
    #[allow(
        dead_code,
        reason = "Staged metadata getter; production replay consumer is not admitted"
    )]
    pub(crate) fn response(&self) -> &NetworkResponse {
        &self.binding.response
    }
    #[allow(
        dead_code,
        reason = "Staged metadata getter; production replay consumer is not admitted"
    )]
    pub(crate) fn headers(&self) -> &RequestHeaderEvidence {
        &self.binding.headers
    }
}
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RequestTerminal {
    Pending,
    Finished,
    Failed { cancelled: Option<bool> },
    Redirected,
}
