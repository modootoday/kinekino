use super::*;
use std::sync::{OnceLock, atomic::AtomicUsize};
/// Absolute on every host; never opened by the inert fixtures.
fn fixture(name: &str) -> &'static Path {
    static ROOT: OnceLock<[PathBuf; 3]> = OnceLock::new();
    let [root, worker, evidence] = ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join("fixture");
        [root.clone(), root.join("worker.exe"), root.join("evidence")]
    });
    match name {
        "worker.exe" => worker,
        "evidence" => evidence,
        _ => root,
    }
}
struct Guard(AtomicUsize);
impl ExecutableGuard for Guard {
    fn path(&self) -> &Path {
        fixture("worker.exe")
    }
    fn open_guarded(&self) -> Result<File, ApiError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(ApiError::new(
            ErrorCode::Internal,
            "No OS access in inert fixture",
        ))
    }
}
impl EvidenceRootGuard for Guard {
    fn path(&self) -> &Path {
        fixture("evidence")
    }
}
struct PayloadOwner(Arc<AtomicUsize>);
impl Drop for PayloadOwner {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}
impl SnapshotLease for PayloadOwner {}
struct NeverStage {
    _owner: Arc<PayloadOwner>,
    calls: Arc<AtomicUsize>,
}
impl WorkerPayloadPreparation for NeverStage {
    fn stage(&self, _: &[u8], _: &Path, _: &dyn RunControl) -> Result<StagedWorkerInput, ApiError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        panic!("Payload staging must not run during inert prepare/close");
    }
}
fn payload_factory(guard: Arc<Guard>) -> NativeTransportFactory {
    kinekino_platform::install();
    NativeTransportFactory::new(
        guard.clone(),
        ArtifactPin::new(
            "worker".into(),
            "a".repeat(64),
            kinekino_media_contracts::api_values::DecimalU64(1),
        )
        .unwrap(),
        fixture("").into(),
        guard,
        Deadline::new(
            Instant::now(),
            Duration::from_secs(5),
            Duration::from_secs(1),
        )
        .unwrap(),
        BTreeMap::new(),
    )
}
#[test]
fn preparation_view_preserves_original_operation_cutoff_and_cancellation() {
    struct Caller {
        end: Instant,
        cancel: std::sync::atomic::AtomicBool,
    }
    impl RunControl for Caller {
        fn deadline(&self) -> Instant {
            self.end
        }
        fn cancellation_requested(&self) -> bool {
            self.cancel.load(Ordering::SeqCst)
        }
    }
    let start = Instant::now();
    let original = Deadline::new(start, Duration::from_secs(5), Duration::from_secs(1)).unwrap();
    let caller = Caller {
        end: start + Duration::from_secs(10),
        cancel: false.into(),
    };
    let view = PreparationControl::new(&caller, original).unwrap();
    assert_eq!(view.deadline(), start + Duration::from_secs(4));
    caller.cancel.store(true, Ordering::SeqCst);
    assert!(view.cancellation_requested());
    assert_eq!(view.deadline(), start + Duration::from_secs(4));
    assert_eq!(
        payload_control(&view).unwrap_err().code,
        ErrorCode::Cancelled
    );
    let caller = Caller {
        end: start + Duration::from_secs(2),
        cancel: false.into(),
    };
    assert_eq!(
        PreparationControl::new(&caller, original)
            .unwrap()
            .deadline(),
        caller.end
    );
}
#[test]
fn inert_payload_session_retains_original_source_after_factory_drop_without_staging() {
    let guard = Arc::new(Guard(AtomicUsize::new(0)));
    let released = Arc::new(AtomicUsize::new(0));
    let calls = Arc::new(AtomicUsize::new(0));
    let owner = Arc::new(PayloadOwner(released.clone()));
    let producer = Arc::new(NeverStage {
        _owner: owner.clone(),
        calls: calls.clone(),
    });
    let manifest = ArtifactPin::new(
        "release".into(),
        "b".repeat(64),
        kinekino_media_contracts::api_values::DecimalU64(1),
    )
    .unwrap();
    let factory = payload_factory(guard.clone())
        .with_payload(manifest, producer)
        .unwrap();
    let mut session = factory.prepare().unwrap();
    drop(factory);
    drop(owner);
    assert_eq!(
        session.poll_close(Instant::now()).unwrap(),
        OwnerObservation::NotStarted
    );
    assert_eq!(guard.0.load(Ordering::SeqCst), 0);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(released.load(Ordering::SeqCst), 0);
    drop(session);
    assert_eq!(released.load(Ordering::SeqCst), 1);
}
#[test]
fn oversized_payload_manifest_rejects_before_any_source_or_executable_access() {
    let guard = Arc::new(Guard(AtomicUsize::new(0)));
    let released = Arc::new(AtomicUsize::new(0));
    let calls = Arc::new(AtomicUsize::new(0));
    let producer = Arc::new(NeverStage {
        _owner: Arc::new(PayloadOwner(released.clone())),
        calls: calls.clone(),
    });
    let manifest = ArtifactPin::new(
        "release".into(),
        "b".repeat(64),
        kinekino_media_contracts::api_values::DecimalU64(MAX_RELEASE_MANIFEST_BYTES + 1),
    )
    .unwrap();
    let error = payload_factory(guard.clone())
        .with_payload(manifest, producer)
        .err()
        .unwrap();
    assert_eq!(error.code, ErrorCode::ResourceExhausted);
    assert_eq!(guard.0.load(Ordering::SeqCst), 0);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(released.load(Ordering::SeqCst), 1);
}
#[test]
fn native_factory_prepares_send_session_without_opening_or_launching() {
    fn send<T: Send>() {}
    kinekino_platform::install();
    send::<NativeTransport>();
    let guard = Arc::new(Guard(AtomicUsize::new(0)));
    let pin = ArtifactPin::new(
        "worker".into(),
        "a".repeat(64),
        kinekino_media_contracts::api_values::DecimalU64(1),
    )
    .unwrap();
    let factory = NativeTransportFactory::new(
        guard.clone(),
        pin,
        fixture("").into(),
        guard.clone(),
        Deadline::new(
            Instant::now(),
            Duration::from_secs(5),
            Duration::from_secs(1),
        )
        .unwrap(),
        BTreeMap::new(),
    );
    let mut session = factory.prepare().unwrap();
    assert_eq!(guard.0.load(Ordering::SeqCst), 0);
    assert_eq!(
        session.poll_close(Instant::now()).unwrap(),
        OwnerObservation::NotStarted
    );
    drop(session);
}
#[test]
fn secondary_native_errors_reuse_common_bounded_capture_without_replacing_first() {
    let mut errors = Vec::new();
    let mut overflow = false;
    for i in 0..12 {
        remember_secondary(
            &mut errors,
            &mut overflow,
            ApiError::new(
                ErrorCode::EngineFailed,
                format!("secondary {i}: {}", "x".repeat(5000)),
            ),
        );
    }
    assert_eq!(errors.len(), 8);
    assert!(overflow);
    assert!(errors[0].message().starts_with("secondary 0:"));
    assert!(errors.iter().all(|e| e.message().len() <= 4096));
}
