use super::*;
use crate::application::download::{
    MediaIdentity, PendingMediaVerification, TransferEvidence, VerificationLease,
};
use std::{
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Default)]
struct State {
    leases: usize,
    sealed: bool,
    published: bool,
    aborted: bool,
    dropped_with_lease: bool,
}
struct Lease(Arc<Mutex<State>>);
impl VerificationLease for Lease {
    fn path(&self) -> &Path {
        Path::new("owned-fixture.part")
    }
    fn check_current(&self) -> Result<(), ApiError> {
        assert!(self.0.lock().unwrap().sealed);
        Ok(())
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        self.0.lock().unwrap().leases -= 1;
    }
}
struct Partial(Arc<Mutex<State>>);
impl PartialOutput for Partial {
    fn verification_lease(&self) -> Result<Arc<dyn VerificationLease>, ApiError> {
        let mut state = self.0.lock().unwrap();
        assert!(state.sealed);
        state.leases += 1;
        Ok(Arc::new(Lease(self.0.clone())))
    }
    fn append(&mut self, _: &[u8]) -> Result<(), ApiError> {
        assert!(!self.0.lock().unwrap().sealed);
        Ok(())
    }
    fn seal(&mut self) -> Result<(), ApiError> {
        self.0.lock().unwrap().sealed = true;
        Ok(())
    }
    fn path(&self) -> &Path {
        Path::new("owned-fixture.part")
    }
    fn abort(self: Box<Self>) -> Result<(), ApiError> {
        let mut state = self.0.lock().unwrap();
        assert_eq!(state.leases, 0);
        state.aborted = true;
        Ok(())
    }
    fn publish(self: Box<Self>) -> Result<(), ApiError> {
        let mut state = self.0.lock().unwrap();
        assert_eq!(state.leases, 0);
        state.published = true;
        Ok(())
    }
}
impl Drop for Partial {
    fn drop(&mut self) {
        let mut state = self.0.lock().unwrap();
        state.dropped_with_lease = state.leases != 0;
    }
}
struct Output(Arc<Mutex<State>>);
impl DownloadOutput for Output {
    fn create(&self) -> Result<Box<dyn PartialOutput>, ApiError> {
        Ok(Box::new(Partial(self.0.clone())))
    }
    fn create_owned(&self) -> Result<Box<dyn PartialOutput + Send>, ApiError> {
        Ok(Box::new(Partial(self.0.clone())))
    }
}
struct Source {
    evidence: TransferEvidence,
    done: bool,
    alive: Arc<AtomicBool>,
}
impl DownloadSession for Source {
    fn evidence(&self) -> &TransferEvidence {
        &self.evidence
    }
    fn check_current(&self, _: &dyn ExecutionControl) -> Result<(), ApiError> {
        if self.alive.load(Ordering::Acquire) {
            Ok(())
        } else {
            Err(ApiError::new(
                ErrorCode::SourceExpired,
                "original source expired",
            ))
        }
    }
    fn read(&mut self, buffer: &mut [u8], _: &dyn ExecutionControl) -> Result<usize, ApiError> {
        if self.done {
            Ok(0)
        } else {
            self.done = true;
            buffer[0] = 7;
            Ok(1)
        }
    }
}
struct Control {
    cancel: AtomicBool,
    reserves: AtomicUsize,
    deadline: Instant,
}
impl ExecutionControl for Control {
    fn cancellation_requested(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
    fn deadline(&self) -> Instant {
        self.deadline
    }
    fn reserve_publication(&self) -> Result<(), ApiError> {
        assert!(!self.cancellation_requested());
        self.reserves.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }
    fn begin_verification(&self) -> Result<(), ApiError> {
        assert_eq!(self.reserves.load(Ordering::Acquire), 1);
        Ok(())
    }
}
#[derive(Default)]
struct ProbeState {
    closed: AtomicBool,
    cancels: AtomicUsize,
    cancel_error: AtomicBool,
    terminal_error: AtomicBool,
}
struct Probe {
    lease: Option<Arc<dyn VerificationLease>>,
    state: Arc<ProbeState>,
}
impl PendingMediaVerification for Probe {
    fn request_cancel(&mut self) -> Result<(), ApiError> {
        self.state.cancels.fetch_add(1, Ordering::AcqRel);
        if self.state.cancel_error.load(Ordering::Acquire) {
            Err(ApiError::new(
                ErrorCode::PermissionDenied,
                "probe cancel IO",
            ))
        } else {
            Ok(())
        }
    }
    fn first_error(&self) -> Option<&ApiError> {
        None
    }
    fn poll(&mut self, _: &dyn ExecutionControl) -> VerificationPoll {
        if !self.state.closed.load(Ordering::Acquire) {
            return VerificationPoll::Pending;
        }
        self.lease.take();
        VerificationPoll::Closed(if self.state.terminal_error.load(Ordering::Acquire) {
            Err(ApiError::new(ErrorCode::EngineFailed, "probe close error"))
        } else {
            Ok(())
        })
    }
}
struct Verifier(Arc<ProbeState>);
impl DownloadVerifier for Verifier {
    fn verify(
        &self,
        _: &Path,
        _: &MediaIdentity,
        _: &dyn ExecutionControl,
    ) -> Result<(), ApiError> {
        panic!("owned caller cannot use Path-only fallback")
    }
    fn begin_owned(
        &self,
        lease: Arc<dyn VerificationLease>,
        _: MediaIdentity,
        _: &dyn ExecutionControl,
    ) -> Result<OwnedVerification, ApiError> {
        Ok(OwnedVerification::Pending(Box::new(Probe {
            lease: Some(lease),
            state: self.0.clone(),
        })))
    }
}
struct Fixture {
    output: Arc<Mutex<State>>,
    probe: Arc<ProbeState>,
    control: Arc<Control>,
    alive: Arc<AtomicBool>,
}
impl Fixture {
    fn new() -> Self {
        Self {
            output: Arc::new(Mutex::new(State::default())),
            probe: Arc::new(ProbeState::default()),
            control: Arc::new(Control {
                cancel: AtomicBool::new(false),
                reserves: AtomicUsize::new(0),
                deadline: Instant::now() + Duration::from_secs(30),
            }),
            alive: Arc::new(AtomicBool::new(true)),
        }
    }
    fn start(&self) -> Box<PendingDownload> {
        let source = Source {
            evidence: TransferEvidence {
                identity: MediaIdentity {
                    media: "fixture".into(),
                    tracks: "video+audio".into(),
                },
                response_length: Some(1),
                trusted_sha256: None,
            },
            done: false,
            alive: self.alive.clone(),
        };
        match transfer_owned(
            Box::new(source),
            &Output(self.output.clone()),
            &Verifier(self.probe.clone()),
            self.control.clone(),
            8,
        )
        .unwrap()
        {
            OwnedDownload::Pending(pending) => pending,
            OwnedDownload::Complete(_) => panic!("fixture must retain original pending probe"),
        }
    }
}
#[test]
fn pending_probe_retains_partial_and_prevents_early_publication() {
    let fixture = Fixture::new();
    let mut pending = fixture.start();
    assert!(matches!(
        pending.poll(),
        DownloadPoll::Pending {
            cleanup_pending: false
        }
    ));
    assert_eq!(fixture.output.lock().unwrap().leases, 1);
    assert_eq!(fixture.control.reserves.load(Ordering::Acquire), 0);
    fixture.probe.closed.store(true, Ordering::Release);
    assert!(matches!(pending.poll(), DownloadPoll::Finished(Ok(_))));
    let state = fixture.output.lock().unwrap();
    assert!(state.published && !state.aborted && !state.dropped_with_lease);
}
#[test]
fn cancellation_is_pending_until_original_probe_close_then_aborts() {
    let fixture = Fixture::new();
    let mut pending = fixture.start();
    fixture.control.cancel.store(true, Ordering::Release);
    for _ in 0..2 {
        assert!(matches!(
            pending.poll(),
            DownloadPoll::Pending {
                cleanup_pending: true
            }
        ));
    }
    assert_eq!(fixture.probe.cancels.load(Ordering::Acquire), 1);
    assert!(!fixture.output.lock().unwrap().aborted);
    fixture.probe.closed.store(true, Ordering::Release);
    match pending.poll() {
        DownloadPoll::Finished(Err(error)) => assert_eq!(error.code, ErrorCode::Cancelled),
        _ => panic!("expected original cancellation"),
    }
    let state = fixture.output.lock().unwrap();
    assert!(state.aborted && !state.published && !state.dropped_with_lease);
}
#[test]
fn primary_cancel_and_both_cleanup_failures_are_preserved() {
    let fixture = Fixture::new();
    let mut pending = fixture.start();
    fixture.control.cancel.store(true, Ordering::Release);
    fixture.probe.cancel_error.store(true, Ordering::Release);
    assert!(matches!(
        pending.poll(),
        DownloadPoll::Pending {
            cleanup_pending: true
        }
    ));
    fixture.probe.terminal_error.store(true, Ordering::Release);
    fixture.probe.closed.store(true, Ordering::Release);
    match pending.poll() {
        DownloadPoll::Finished(Err(error)) => {
            assert_eq!(error.code, ErrorCode::Cancelled);
            assert_eq!(
                error.details["probe_cleanup_failure"]["code"],
                "permission_denied"
            );
            assert_eq!(
                error.details["primary_details"]["probe_terminal_failure"]["code"],
                "engine_failed"
            );
        }
        _ => panic!("expected retained errors"),
    }
}
#[test]
fn source_expiry_remains_first_error_when_cancel_arrives_later() {
    let fixture = Fixture::new();
    let mut pending = fixture.start();
    fixture.alive.store(false, Ordering::Release);
    assert!(matches!(
        pending.poll(),
        DownloadPoll::Pending {
            cleanup_pending: true
        }
    ));
    fixture.control.cancel.store(true, Ordering::Release);
    fixture.probe.closed.store(true, Ordering::Release);
    match pending.poll() {
        DownloadPoll::Finished(Err(error)) => assert_eq!(error.code, ErrorCode::SourceExpired),
        _ => panic!("source expiry must remain first"),
    }
    assert_eq!(fixture.control.reserves.load(Ordering::Acquire), 0);
}
