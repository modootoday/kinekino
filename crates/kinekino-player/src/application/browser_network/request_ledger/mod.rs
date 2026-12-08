use super::request_headers::{HeaderAssociation, RequestHeaders};
use super::{DocumentScopes, NetworkEvent, ProtocolSession};
use crate::application::api::{ApiError, ErrorCode};
use crate::domain::api_values::DecimalU64;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

fn stream_expired() -> ApiError {
    ApiError::new(
        ErrorCode::SourceExpired,
        "Original media request or response is no longer current",
    )
}

mod types;
use types::MediaStreamBinding;
pub use types::{
    MediaStreamAdmission, ObservedResponseBody, RequestRecord, RequestTerminal, ResponseCapture,
    ResponsePurpose,
};
#[derive(Clone, Default)]
pub struct RequestLedger {
    headers: RequestHeaders,
    session: ProtocolSession,
    records: Vec<RequestRecord>,
    next_attempt: u64,
    closed: bool,
}
impl RequestLedger {
    pub(crate) fn admit_stream(
        &mut self,
        scopes: &DocumentScopes,
        request_id: &str,
    ) -> Result<MediaStreamAdmission, ApiError> {
        if self.closed {
            return Err(stream_expired());
        }
        let record = self
            .current_mut(scopes, request_id)
            .ok_or_else(stream_expired)?;
        if record.stream_lease.is_some() {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Original media stream was already admitted",
            ));
        }
        if !matches!(
            record.terminal,
            RequestTerminal::Pending | RequestTerminal::Finished
        ) || record.method != "GET"
            || !matches!(
                record.resource_type.as_deref(),
                Some("Media" | "XHR" | "Fetch")
            )
            || !matches!(record.header_association, HeaderAssociation::UniqueRequest)
        {
            return Err(stream_expired());
        }
        let response = record.response.as_ref().ok_or_else(stream_expired)?;
        // Whole-response transfer only. Range/partial admission is a separate resume contract.
        if response.status != 200 {
            return Err(ApiError::new(
                ErrorCode::NeedsInput,
                "A current complete media response is required",
            ));
        }
        let mime = response
            .mime_type
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        // Plain-text HLS manifests are already observed by this provider. MIME is
        // candidate metadata, never a substitute for downstream byte/media validation.
        if mime.contains("html") {
            return Err(ApiError::new(
                ErrorCode::Unsupported,
                "Observed response is not a media candidate",
            ));
        }
        let headers = record.request_headers.clone().ok_or_else(stream_expired)?;
        if !headers.referer.allowed() {
            return Err(stream_expired());
        }
        let binding = Arc::new(MediaStreamBinding {
            replay_attempted: AtomicBool::new(false),
            replay_consumed: AtomicBool::new(false),
            scope: record.scope.clone(),
            request_id: record.request_id.clone(),
            attempt: record.attempt,
            response: response.clone(),
            headers,
        });
        record.stream_lease = Some(binding.clone());
        Ok(MediaStreamAdmission { binding })
    }
    pub(crate) fn check_stream(
        &self,
        scopes: &DocumentScopes,
        admission: &MediaStreamAdmission,
    ) -> Result<(), ApiError> {
        let bound = &admission.binding;
        if self.closed || !scopes.is_current(&bound.scope) {
            return Err(stream_expired());
        }
        let record = self
            .records
            .iter()
            .rfind(|record| record.request_id == bound.request_id)
            .ok_or_else(stream_expired)?;
        if record.retired
            || record.scope != bound.scope
            || record.attempt != bound.attempt
            || !matches!(
                record.terminal,
                RequestTerminal::Pending | RequestTerminal::Finished
            )
            || !matches!(record.header_association, HeaderAssociation::UniqueRequest)
            || record.response.as_ref() != Some(&bound.response)
            || record.request_headers.as_ref() != Some(&bound.headers)
            || !record
                .stream_lease
                .as_ref()
                .is_some_and(|original| Arc::ptr_eq(original, bound))
        {
            return Err(stream_expired());
        }
        Ok(())
    }
    pub fn for_session(session: ProtocolSession) -> Self {
        Self {
            session,
            ..Self::default()
        }
    }
    pub fn session(&self) -> &ProtocolSession {
        &self.session
    }
    pub fn close(&mut self) {
        self.closed = true;
    }
    pub fn records(&self) -> &[RequestRecord] {
        &self.records
    }
    fn refresh_headers(&mut self, id: &str) {
        let evidence = self.headers.observed(id).cloned();
        let association = self.headers.association(id);
        for record in self
            .records
            .iter_mut()
            .filter(|record| record.request_id == id)
        {
            record.request_headers = evidence.clone();
            record.header_association = association;
        }
    }
    pub fn evidence_capture(
        &self,
        scopes: &DocumentScopes,
        capture: &ResponseCapture,
    ) -> Option<ResponseCapture> {
        if self.closed {
            return None;
        }
        let record = self
            .records
            .iter()
            .rfind(|record| record.request_id == capture.request_id)?;
        if record.retired
            || !scopes.is_current(&record.scope)
            || record.scope != capture.scope
            || record.attempt != capture.attempt
            || record.response.as_ref() != Some(&capture.response)
            || record.method != capture.request_method
            || record.resource_type != capture.resource_type
        {
            return None;
        }
        let mut updated = capture.clone();
        updated.request_headers = record.request_headers.clone();
        Some(updated)
    }
    pub fn issued_count(&self) -> usize {
        self.records
            .iter()
            .filter(|record| record.capture_issued)
            .count()
    }
    pub fn reject_body(&mut self, scopes: &DocumentScopes, capture: &ResponseCapture) -> bool {
        if !self.can_accept_body(scopes, capture) {
            return false;
        }
        let Some(record) = self.current_mut(scopes, &capture.request_id) else {
            return false;
        };
        if record.attempt != capture.attempt
            || record.scope != capture.scope
            || !record.capture_issued
            || record.body_consumed
        {
            return false;
        }
        record.body_consumed = true;
        true
    }
    pub fn can_accept_body(&self, scopes: &DocumentScopes, capture: &ResponseCapture) -> bool {
        !self.closed
            && self
                .records
                .iter()
                .rfind(|record| record.request_id == capture.request_id)
                .is_some_and(|record| {
                    !record.retired
                        && scopes.is_current(&record.scope)
                        && record.attempt == capture.attempt
                        && record.method == capture.request_method
                        && record.resource_type == capture.resource_type
                        && record.scope == capture.scope
                        && record.response.as_ref() == Some(&capture.response)
                        && record.referer == capture.referer
                        && record.finished_bytes == Some(capture.finished_encoded_bytes)
                        && record.capture_issued
                        && !record.body_consumed
                })
    }
    pub fn observe(
        &mut self,
        scopes: &DocumentScopes,
        event: &NetworkEvent,
    ) -> Result<bool, ApiError> {
        self.observe_at(scopes, event, None)
    }
    pub fn observe_at(
        &mut self,
        scopes: &DocumentScopes,
        event: &NetworkEvent,
        received_unix_ms: Option<DecimalU64>,
    ) -> Result<bool, ApiError> {
        if self.closed {
            return Ok(false);
        }
        match event {
            NetworkEvent::Request {
                request_id,
                redirect,
                ..
            } => {
                self.headers.request(request_id, redirect.is_some());
                self.refresh_headers(request_id);
            }
            NetworkEvent::RequestExtraInfo {
                request_id,
                referer,
                credentials,
            } => {
                self.headers.extra_with_credentials(
                    request_id,
                    referer.clone(),
                    received_unix_ms,
                    *credentials,
                );
                self.refresh_headers(request_id);
                return Ok(true);
            }
            _ => {}
        }
        match event {
            NetworkEvent::Request {
                request_id,
                frame_id: Some(frame_id),
                loader_id,
                url,
                method,
                resource_type,
                referer,
                redirect,
                ..
            } => {
                let Some(scope) = scopes.current_in_session(&self.session, frame_id, loader_id)
                else {
                    return Ok(false);
                };
                if !crate::domain::navigation::media_transport_allowed(url) {
                    return Ok(false);
                }
                let previous = self
                    .records
                    .iter()
                    .rposition(|record| record.request_id == *request_id);
                if let Some(index) = previous {
                    let record = &self.records[index];
                    if scopes.is_current(&record.scope)
                        && redirect.as_ref().is_none_or(|response| {
                            !(300..400).contains(&response.status) || response.url != record.url
                        })
                    {
                        return Err(invalid(
                            "Request identity repeated without its observed redirect",
                        ));
                    }
                }
                if self.records.len() >= 64 {
                    return Err(limit());
                }
                self.next_attempt = self.next_attempt.checked_add(1).ok_or_else(limit)?;
                if let Some(index) = previous {
                    self.records[index].retired = true;
                    self.records[index].terminal = RequestTerminal::Redirected;
                    self.records[index].response = redirect.clone();
                }
                self.records.push(RequestRecord {
                    stream_lease: None,
                    request_headers: self.headers.observed(request_id).cloned(),
                    header_association: self.headers.association(request_id),
                    terminal: RequestTerminal::Pending,
                    request_id: request_id.clone(),
                    attempt: self.next_attempt,
                    scope,
                    url: url.clone(),
                    method: method.clone(),
                    resource_type: resource_type.clone(),
                    referer: referer.clone(),
                    response: None,
                    finished_bytes: None,
                    retired: false,
                    capture_issued: false,
                    body_consumed: false,
                });
                Ok(true)
            }
            NetworkEvent::Response {
                request_id,
                frame_id,
                loader_id,
                response,
                ..
            } => {
                let Some(record) = self.current_mut(scopes, request_id) else {
                    return Ok(false);
                };
                if record.scope.loader_id != *loader_id
                    || frame_id
                        .as_ref()
                        .is_some_and(|id| *id != record.scope.frame_id)
                    || record.url != response.url
                {
                    return Ok(false);
                }
                if let Some(original) = &record.response {
                    if original != response {
                        // The same current response identity is now ambiguous.
                        // Preserve the first observation, but revoke its lease.
                        record.retired = true;
                        return Ok(true);
                    }
                    return Ok(false);
                }
                record.response = Some(response.clone());
                Ok(true)
            }
            NetworkEvent::Finished {
                request_id,
                encoded_bytes,
            } => {
                let Some(record) = self.current_mut(scopes, request_id) else {
                    return Ok(false);
                };
                if record.finished_bytes.is_some() {
                    return Ok(false);
                }
                record.finished_bytes = Some(*encoded_bytes);
                record.terminal = RequestTerminal::Finished;
                Ok(true)
            }
            NetworkEvent::Failed {
                request_id,
                cancelled,
            } => {
                let Some(record) = self.current_mut(scopes, request_id) else {
                    return Ok(false);
                };
                record.retired = true;
                record.terminal = RequestTerminal::Failed {
                    cancelled: *cancelled,
                };
                Ok(true)
            }
            _ => Ok(false),
        }
    }
    fn current_mut(&mut self, scopes: &DocumentScopes, id: &str) -> Option<&mut RequestRecord> {
        self.records
            .iter_mut()
            .rfind(|record| record.request_id == id)
            .filter(|record| !record.retired && scopes.is_current(&record.scope))
    }
    pub fn take_body(&mut self, scopes: &DocumentScopes) -> Option<ResponseCapture> {
        if self.closed {
            return None;
        }
        for record in &mut self.records {
            if record.retired
                || record.capture_issued
                || !scopes.is_current(&record.scope)
                || record
                    .finished_bytes
                    .is_none_or(|bytes| bytes > MAX_RESPONSE_BYTES as u64)
            {
                continue;
            }
            let Some(response) = &record.response else {
                continue;
            };
            if !(100..=599).contains(&response.status) {
                continue;
            }
            let Some(purpose) = super::response_purpose::classify(
                &record.method,
                record.resource_type.as_deref(),
                &record.url,
                response,
            ) else {
                continue;
            };
            record.capture_issued = true;
            return Some(ResponseCapture {
                request_headers: record.request_headers.clone(),
                request_method: record.method.clone(),
                resource_type: record.resource_type.clone(),
                request_id: record.request_id.clone(),
                attempt: record.attempt,
                scope: record.scope.clone(),
                response: response.clone(),
                purpose,
                referer: record.referer.clone(),
                finished_encoded_bytes: record.finished_bytes?,
            });
        }
        None
    }
    pub fn accept_body(
        &mut self,
        scopes: &DocumentScopes,
        capture: &ResponseCapture,
        bytes: &[u8],
    ) -> Result<Option<ObservedResponseBody>, ApiError> {
        if !self.can_accept_body(scopes, capture) {
            return Ok(None);
        }
        let Some(record) = self.current_mut(scopes, &capture.request_id) else {
            return Ok(None);
        };
        if record.attempt != capture.attempt
            || record.scope != capture.scope
            || record.response.as_ref() != Some(&capture.response)
            || !record.capture_issued
            || record.body_consumed
        {
            return Ok(None);
        }
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(limit());
        }
        record.body_consumed = true;
        Ok(Some(ObservedResponseBody {
            capture: capture.clone(),
            bytes: Arc::from(bytes),
        }))
    }
}
fn invalid(message: &'static str) -> ApiError {
    ApiError::new(ErrorCode::InvalidArgument, message)
}
fn limit() -> ApiError {
    ApiError::new(
        ErrorCode::ResourceExhausted,
        "Owned network capture limit exceeded",
    )
}

#[cfg(test)]
mod tests;
