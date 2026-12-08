mod admission;
mod observations;
#[cfg(test)]
mod tests;
mod wire_export;

use super::{issuer::ObservationReply, scope::HostScope};
use crate::application::api::{ApiError, ErrorCode};
use crate::application::playback_session::GuardedSeekState;
use crate::application::playback_status::PlaybackStatus;
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicU8, Ordering};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, Weak},
    time::Instant,
};
pub(super) const CAPACITY: usize = 64;
pub(super) const ROW_PAYLOAD_BYTES: usize = 8192;
const PREFIX_BYTES: usize = ROW_PAYLOAD_BYTES - 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::infrastructure::mpv) struct Identity {
    pub engine: u64,
    pub resolution: [u8; 32],
    pub connection: u64,
    pub lifecycle: u64,
    pub entry: Option<i64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::infrastructure::mpv) enum FailureStage {
    BeforeWrite,
    Write,
    Acknowledgement,
    Connection,
    Deadline,
}
/// No native error/JSON object is retained. UTF-8 storage is bounded before insertion.
#[derive(Clone, Debug)]
pub(in crate::infrastructure::mpv) struct Failure {
    pub code: ErrorCode,
    pub stage: FailureStage,
    pub kind: Option<std::io::ErrorKind>,
    pub raw_os_code: Option<i32>,
    prefix: String,
    pub original_bytes: usize,
    pub sha256: [u8; 32],
    pub truncated: bool,
}
impl Failure {
    pub fn prefix(&self) -> &str {
        &self.prefix
    }
    pub fn text(stage: FailureStage, text: &str) -> Self {
        let mut end = text.len().min(PREFIX_BYTES);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        Self {
            code: if stage == FailureStage::BeforeWrite {
                ErrorCode::NeedsInput
            } else {
                ErrorCode::EngineFailed
            },
            stage,
            kind: None,
            raw_os_code: None,
            prefix: text[..end].into(),
            original_bytes: text.len(),
            sha256: Sha256::digest(text.as_bytes()).into(),
            truncated: end != text.len(),
        }
    }
    pub fn io(stage: FailureStage, error: &std::io::Error) -> Self {
        // OS errors use a bounded message; custom Error payloads are never formatted/cloned.
        let message = match error.raw_os_error() {
            Some(code) => format!("OS error {code}"),
            None => format!("I/O error {:?}", error.kind()),
        };
        let mut failure = Self::text(stage, &message);
        failure.kind = Some(error.kind());
        failure.raw_os_code = error.raw_os_error();
        failure
    }
    pub fn api(stage: FailureStage, error: &ApiError) -> Self {
        let mut failure = Self::text(stage, &error.message);
        failure.code = error.code;
        failure
    }
}
#[derive(Clone, Debug)]
pub(in crate::infrastructure::mpv) struct Snapshot {
    export: Option<super::exports::ExportRecord>,
    sample_revision: Option<u64>,
    fence_generation: Option<u64>,
    deadline: Option<Instant>,
    pub identity: Identity,
    pub state: GuardedSeekState,
    pub committed: bool,
    pub failure: Option<Failure>,
}
#[derive(Clone)]
pub(in crate::infrastructure::mpv) struct Ticket {
    host: Option<Weak<HostScope>>,
    owner: Weak<Mutex<Rows>>,
    id: u64,
    identity: Identity,
}
impl std::fmt::Debug for Ticket {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NativeReadTicket")
            .field("id", &self.id)
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}
impl Ticket {
    fn check_host(&self) -> Result<(), ApiError> {
        if self
            .host
            .as_ref()
            .is_some_and(|host| host.upgrade().is_none())
        {
            return Err(super::issuer::expired());
        }
        Ok(())
    }
    pub(super) fn identity(&self) -> &Identity {
        &self.identity
    }
    pub fn submission(
        &self,
        receipt: crate::application::playback_control::ControlReceipt,
    ) -> Result<crate::application::playback_session::GuardedSeekSubmission, ApiError> {
        crate::application::playback_session::native_seek_submission(
            receipt,
            Arc::new(self.clone()),
        )
    }
}
impl crate::application::playback_session::NativeSeekResultSource for Ticket {
    fn matches_issuer(&self, issuer: &dyn std::any::Any) -> bool {
        self.host.as_ref().is_some_and(|host| {
            issuer
                .downcast_ref::<Weak<HostScope>>()
                .is_some_and(|expected| Weak::ptr_eq(host, expected))
        })
    }
    fn identity(&self) -> (crate::domain::api_values::DecimalU64, String) {
        (
            crate::domain::api_values::DecimalU64(self.identity.engine),
            self.identity
                .resolution
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        )
    }
    fn read(
        &self,
        consume: bool,
    ) -> Result<crate::application::playback_session::NativeSeekResultParts, ApiError> {
        use crate::application::playback_session::{
            GuardedSeekFailureStage as Stage, NativeSeekResultParts,
        };
        self.check_host()?;
        let owner = self.owner.upgrade().ok_or_else(|| {
            ApiError::new(
                ErrorCode::SourceExpired,
                "Original native result host expired",
            )
        })?;
        let snapshot = Registry(owner).read(self, consume)?;
        let failure=snapshot.failure.map(|failure| {
            let stage=match failure.stage {FailureStage::BeforeWrite=>Stage::BeforeWrite,FailureStage::Write=>Stage::Write,FailureStage::Acknowledgement=>Stage::Acknowledgement,FailureStage::Connection=>Stage::Connection,FailureStage::Deadline=>Stage::Deadline};
            // JSON escaping can expand bytes sixfold. A 1KiB display prefix plus fixed
            // metadata stays below the 8KiB response payload budget as well.
            let mut end=failure.prefix.len().min(1024);while !failure.prefix.is_char_boundary(end){end-=1;}
            let mut error=ApiError::new(failure.code,&failure.prefix[..end]);
            let hash:String=failure.sha256.iter().map(|byte|format!("{byte:02x}")).collect();
            error.details=serde_json::json!({"raw_os_code":failure.raw_os_code,"kind":failure.kind.map(|kind|format!("{kind:?}")),"original_bytes":failure.original_bytes,"sha256":hash,"truncated":failure.truncated || end<failure.prefix.len()});
            (stage,error)
        });
        Ok(NativeSeekResultParts {
            state: snapshot.state,
            committed: snapshot.committed,
            failure,
        })
    }
}
#[derive(Default)]
struct Rows {
    #[cfg(feature = "validation-export-delivery-loss")]
    validation: ValidationCounters,
    revision: u64,
    exhausted: bool,
    next: u64,
    rows: BTreeMap<u64, Snapshot>,
    grants: BTreeMap<u64, ObservationGrant>,
}
#[cfg(feature = "validation-export-delivery-loss")]
#[derive(Default)]
struct ValidationCounters {
    attempts: u64,
    enqueued: u64,
    overflowed: bool,
}
#[cfg(feature = "validation-export-delivery-loss")]
impl ValidationCounters {
    fn increment(value: &mut u64, overflowed: &mut bool) {
        match value.checked_add(1) {
            Some(next) => *value = next,
            None => *overflowed = true,
        }
    }
    fn snapshot(&self) -> Result<(u64, u64), ApiError> {
        if self.overflowed {
            Err(ApiError::new(
                ErrorCode::ResourceExhausted,
                "Validation admission counters overflowed",
            ))
        } else {
            Ok((self.attempts, self.enqueued))
        }
    }
}
const LIVE: u8 = 0;
const ABANDONED: u8 = 1;
const STALE: u8 = 2;
const EXPIRED: u8 = 3;
const CLOSED: u8 = 4;
const CONSUMED: u8 = 5;
#[derive(Clone)]
pub(in crate::infrastructure::mpv) struct GrantKey {
    owner: Weak<Mutex<Rows>>,
    host: Weak<HostScope>,
    id: u64,
    state: Arc<AtomicU8>,
}
impl GrantKey {
    pub fn is_live(&self) -> bool {
        self.state.load(Ordering::Acquire) == LIVE
    }
    pub fn abandon(&self) {
        let _ = self
            .state
            .compare_exchange(LIVE, ABANDONED, Ordering::AcqRel, Ordering::Acquire);
    }
    pub fn expire(&self) {
        let _ = self
            .state
            .compare_exchange(LIVE, EXPIRED, Ordering::AcqRel, Ordering::Acquire);
    }
    fn error(&self) -> Option<ApiError> {
        match self.state.load(Ordering::Acquire) {
            LIVE => None,
            STALE => Some(ApiError::new(
                ErrorCode::RevisionConflict,
                "Original native sample changed",
            )),
            EXPIRED => Some(ApiError::new(
                ErrorCode::NeedsInput,
                "Native observation deadline elapsed",
            )),
            CONSUMED => Some(ApiError::new(
                ErrorCode::RevisionConflict,
                "Native observation already consumed",
            )),
            _ => Some(ApiError::new(
                ErrorCode::Cancelled,
                "Native observation abandoned or closed",
            )),
        }
    }
}
#[derive(Clone)]
pub(in crate::infrastructure::mpv) struct FrozenObservation {
    pub identity: Identity,
    pub generation: u64,
    pub deadline: Instant,
    pub playback: PlaybackStatus,
    pub revision: u64,
}
struct ObservationGrant {
    key: GrantKey,
    identity: Identity,
    generation: u64,
    deadline: Instant,
    reply: Arc<ObservationReply>,
    frozen: Option<FrozenObservation>,
}
#[derive(Clone, Default)]
pub(in crate::infrastructure::mpv) struct Registry(Arc<Mutex<Rows>>);
struct AdmissionOutput {
    submission: crate::application::playback_session::GuardedSeekSubmission,
    reference: Option<crate::application::playback_session::NativeResultReference>,
    wire: Option<crate::application::playback_session::v1::ExportedGuardedSeekV1>,
}
pub(super) struct WireSubmitInput {
    pub export: crate::application::playback_session::v1::PreparedNativeResultExportV1,
    pub target: crate::domain::api_values::DecimalU64,
    pub read_owner: Option<crate::application::playback_session::PreparedNativeExportReadOwner>,
}
fn poisoned() -> ApiError {
    ApiError::new(ErrorCode::Internal, "Native result registry poisoned")
}
fn bound_export_failure(exported: bool, mut failure: Failure) -> Failure {
    if exported {
        let mut end = failure
            .prefix
            .len()
            .min(super::exports::EXPORT_FAILURE_PREFIX_BYTES);
        while !failure.prefix.is_char_boundary(end) {
            end -= 1;
        }
        failure.truncated |= end < failure.prefix.len();
        // Release the old oversized allocation rather than retaining its capacity.
        failure.prefix = failure.prefix[..end].into();
    }
    failure
}
fn missing() -> ApiError {
    ApiError::new(ErrorCode::NotFound, "Native result consumed or absent")
}
