use super::*;
#[cfg(feature = "validation-export-delivery-loss")]
#[test]
fn validation_probe_is_weak_and_expiry_is_not_a_zero_counter() {
    let probe = {
        let fixture = Fixture::new(true, None);
        let probe = fixture.engine().validation_export_counter_probe();
        assert_eq!(probe().unwrap(), (0, 0));
        probe
    };
    assert_eq!(probe().unwrap_err().code, ErrorCode::SourceExpired);
}
use sha2::{Digest, Sha256};
struct Fixture {
    engine: Option<NativeEpisodeEngine>,
    root: std::path::PathBuf,
}
impl Fixture {
    fn new(trusted: bool, parent: Option<u32>) -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "player-standalone-export-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join(format!("mpv{}", std::env::consts::EXE_SUFFIX));
        let bytes = b"Synthetic verified identity; never executed";
        std::fs::write(&path, bytes).unwrap();
        let executable = TrustedMpvExecutable::open(
            &path,
            &kinekino_media_contracts::hex_lower(Sha256::digest(bytes)),
        )
        .unwrap();
        let catalog = root.join("catalog");
        std::fs::create_dir(&catalog).unwrap();
        let store = Arc::new(crate::infrastructure::catalog::CatalogFiles::open(&catalog).unwrap());
        let engine = if trusted {
            NativeEpisodeEngine::new_trusted_standalone(executable, store)
        } else {
            NativeEpisodeEngine::new(executable, parent, store)
        }
        .unwrap();
        Self {
            engine: Some(engine),
            root,
        }
    }
    fn engine(&self) -> &NativeEpisodeEngine {
        self.engine.as_ref().unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        drop(self.engine.take());
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}
fn provenance() -> crate::application::playback_session::NativeResultProvenance {
    crate::application::playback_session::NativeResultProvenance {
        registry_generation: "g".into(),
        session: "s".into(),
        pass: 1,
        segment: "t".into(),
        expected_revision: 1,
    }
}
#[test]
fn verified_standalone_explicitly_enables_metadata_reads_without_active_media() {
    let fixture = Fixture::new(true, None);
    let engine = fixture.engine();
    assert!(engine.active.lock().unwrap().is_none());
    assert!(
        engine
            .exported_seek_references(provenance())
            .unwrap()
            .is_empty()
    );
    engine.shutdown().unwrap();
    assert!(
        engine
            .exported_seek_references(provenance())
            .unwrap()
            .is_empty()
    );
}
fn wire_origin(revision: u64) -> crate::application::playback_session::v1::NativeExportOriginV1 {
    use crate::application::playback_session::v1::*;
    NativeExportOriginV1::try_from(NativeExportOriginInputV1 {
        registry_generation: "g".into(),
        session: "s".into(),
        pass: DecimalU64(1),
        segment: "t".into(),
        request_revision: DecimalU64(revision),
        engine_instance_id: DecimalU64(7),
        resolution_artifact_id: "03".repeat(32),
    })
    .unwrap()
}
fn seed_wire(engine: &NativeEpisodeEngine) {
    engine.scope.set_issuer_for_test(Ok(
        crate::application::playback_session::v1::NativeIssuerScopeV1::from_original_nonce([3; 16])
            .unwrap(),
    ));
}
#[test]
fn foreign_wire_issuer_is_rejected_before_active_observation() {
    let a = Fixture::new(true, None);
    let b = Fixture::new(true, None);
    seed_wire(a.engine());
    seed_wire(b.engine());
    let issuer = a.engine().native_export_issuer().unwrap();
    let _locked = b.engine().active.lock().unwrap();
    assert_eq!(
        b.engine()
            .observe_native_guard_for_export(&issuer)
            .unwrap_err()
            .code,
        ErrorCode::RevisionConflict
    );
}
#[test]
fn failed_wire_identity_is_cached_before_observation() {
    let fixture = Fixture::new(true, None);
    let engine = fixture.engine();
    engine.scope.set_issuer_for_test(Err(()));
    let _locked = engine.active.lock().unwrap();
    for _ in 0..2 {
        assert_eq!(
            engine.native_export_issuer().unwrap_err().code,
            ErrorCode::EngineFailed
        );
    }
}
#[test]
fn routed_expected_issuer_observe_is_enabled_without_general_standalone_capture() {
    let mut fixture = Fixture::new(false, Some(1));
    fixture.engine.as_mut().unwrap().scope = super::super::guarded_command::HostScope::testing();
    let engine = fixture.engine();
    seed_wire(engine);
    assert_eq!(
        engine.native_export_issuer().unwrap_err().code,
        ErrorCode::Unsupported
    );
    let issuer = engine.scope.export_issuer().unwrap();
    let foreign = Fixture::new(true, None);
    seed_wire(foreign.engine());
    let foreign_issuer = foreign.engine().native_export_issuer().unwrap();
    let _locked = engine.active.lock().unwrap();
    assert_eq!(
        engine
            .observe_native_guard_for_export(&foreign_issuer)
            .unwrap_err()
            .code,
        ErrorCode::RevisionConflict
    );
    assert_eq!(
        engine
            .observe_native_guard_for_export(&issuer)
            .unwrap_err()
            .code,
        ErrorCode::NeedsInput
    );
}
#[test]
fn wire_target_origin_pending_and_terminal_consume_preserve_original_row() {
    use crate::application::playback_session::{GuardedSeek, v1::*};
    let fixture = Fixture::new(true, None);
    let engine = fixture.engine();
    seed_wire(engine);
    let issuer = engine.native_export_issuer().unwrap();
    let (guard, _link, mut receiver) =
        super::super::guarded_command::standalone_export_guard_for_test(&engine.scope);
    let mut annotation = NativeExportAnnotationInputV1 {
        annotation_revision: DecimalU64(4),
        verified_revision: DecimalU64(4),
        timebase: crate::domain::skip_segments::SegmentTimebase::EnginePlayback,
    };
    let output = engine
        .submit_exported_guarded_seek_v1(ExportGuardedSeekV1 {
            seek: GuardedSeek {
                guard,
                position_us: DecimalU64(8_000_000),
            },
            export: PreparedNativeResultExportV1::new(
                wire_origin(1),
                NativeExportAnnotationV1::try_from(annotation).unwrap(),
            ),
        })
        .unwrap();
    annotation.annotation_revision = DecimalU64(9);
    annotation.verified_revision = DecimalU64(9);
    assert_eq!(
        NativeExportAnnotationV1::try_from(annotation)
            .unwrap()
            .annotation_revision(),
        DecimalU64(9)
    );
    assert!(receiver.try_recv().is_ok());
    assert_eq!(output.metadata().actual_target_us(), DecimalU64(8_000_000));
    assert_eq!(
        output.metadata().annotation().annotation_revision(),
        DecimalU64(4)
    );
    let reference = output.reference();
    let listed = issuer.list(&wire_origin(1)).unwrap();
    assert_eq!(listed.items().len(), 1);
    assert_eq!(listed.items()[0].reference(), reference);
    assert_eq!(
        issuer.consume(reference, &wire_origin(2)).unwrap_err().code,
        ErrorCode::RevisionConflict
    );
    assert_eq!(
        issuer.consume(reference, &wire_origin(1)).unwrap_err().code,
        ErrorCode::NeedsInput
    );
    issuer.peek(reference, &wire_origin(1)).unwrap();
    engine.shutdown().unwrap();
    issuer.peek(reference, &wire_origin(1)).unwrap();
    let first = issuer.clone();
    let second = issuer.clone();
    let outcomes = std::thread::scope(|scope| {
        let a = scope.spawn(move || first.consume(reference, &wire_origin(1)));
        let b = scope.spawn(move || second.consume(reference, &wire_origin(1)));
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(outcomes.iter().filter(|value| value.is_ok()).count(), 1);
    assert!(
        outcomes
            .iter()
            .filter_map(|value| value.as_ref().err())
            .all(|error| error.code == ErrorCode::NotFound)
    );
    assert!(issuer.list(&wire_origin(1)).unwrap().items().is_empty());
}
#[test]
fn legacy_parented_and_unparented_engines_keep_export_unsupported() {
    for parent in [None, Some(1)] {
        let fixture = Fixture::new(false, parent);
        assert_eq!(
            fixture
                .engine()
                .exported_seek_references(provenance())
                .unwrap_err()
                .code,
            ErrorCode::Unsupported
        );
    }
}
#[test]
fn original_engine_export_read_uses_issuer_and_survives_close_without_active_reselection() {
    use crate::application::playback_session::{
        ExportGuardedSeek, GuardedSeek, NativeExportResultQuery, PreparedNativeResultExport,
    };
    let fixture = Fixture::new(true, None);
    let engine = fixture.engine();
    let (guard, _link, mut receiver) =
        super::super::guarded_command::standalone_export_guard_for_test(&engine.scope);
    let output = engine
        .submit_exported_guarded_seek(ExportGuardedSeek {
            seek: GuardedSeek {
                guard,
                position_us: DecimalU64(8_000_000),
            },
            export: PreparedNativeResultExport {
                provenance: provenance(),
            },
        })
        .unwrap();
    assert!(receiver.try_recv().is_ok());
    assert!(engine.active.lock().unwrap().is_none());
    let references = engine.exported_seek_references(provenance()).unwrap();
    assert!(references[0].same_request(&output.reference));
    let foreign = Fixture::new(true, None);
    assert_eq!(
        foreign
            .engine()
            .exported_seek_result(NativeExportResultQuery {
                reference: output.reference.clone(),
                consume_terminal: false
            })
            .unwrap_err()
            .code,
        ErrorCode::RevisionConflict
    );
    assert_eq!(
        engine
            .exported_seek_result(NativeExportResultQuery {
                reference: output.reference.clone(),
                consume_terminal: true
            })
            .unwrap_err()
            .code,
        ErrorCode::NeedsInput
    );
    engine.shutdown().unwrap();
    assert!(
        engine
            .exported_seek_result(NativeExportResultQuery {
                reference: output.reference.clone(),
                consume_terminal: true
            })
            .unwrap()
            .state()
            .is_terminal()
    );
    assert_eq!(
        engine
            .exported_seek_result(NativeExportResultQuery {
                reference: output.reference,
                consume_terminal: false
            })
            .unwrap_err()
            .code,
        ErrorCode::NotFound
    );
}
