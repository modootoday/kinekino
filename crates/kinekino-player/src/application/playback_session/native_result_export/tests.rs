use super::super::*;
use crate::application::api::{ApiError, ErrorCode};
struct LegacyOnly;
impl EpisodePlaybackEngine for LegacyOnly {
    fn observe_native_guard(&self) -> Result<NativeGuardObservation, ApiError> {
        panic!("v1 must not fall back to legacy observation")
    }
    fn submit_guarded_seek(&self, _: GuardedSeek) -> Result<GuardedSeekSubmission, ApiError> {
        panic!("export must not fall back to legacy admission")
    }
    fn open(
        &self,
        _: EpisodePlaybackSource,
        _: bool,
        _: f64,
    ) -> Result<OpenedEpisodePlayback, ApiError> {
        panic!("legacy open")
    }
    fn close(&self, _: CloseEpisodePlayback) -> Result<ClosedEpisodePlayback, ApiError> {
        panic!("legacy close")
    }
    fn observe(&self) -> Result<EpisodePlaybackObservation, ApiError> {
        panic!("legacy observe")
    }
    fn control(
        &self,
        _: ControlEpisodePlayback,
    ) -> Result<crate::application::playback_control::ControlReceipt, ApiError> {
        panic!("legacy control")
    }
}
#[test]
fn new_export_api_is_unsupported_before_legacy_admission() {
    let (seek, _) = guarded::test_inputs();
    let input = ExportGuardedSeek {
        seek,
        export: PreparedNativeResultExport {
            provenance: NativeResultProvenance {
                registry_generation: "generation-1".into(),
                session: "session-2".into(),
                pass: 3,
                segment: "segment-4".into(),
                expected_revision: 5,
            },
        },
    };
    assert_eq!(
        LegacyOnly
            .submit_exported_guarded_seek(input)
            .unwrap_err()
            .code,
        ErrorCode::Unsupported
    );
}
#[test]
fn ordinary_wrappers_keep_export_list_and_read_unsupported() {
    let reference = NativeResultReference {
        ticket: guarded::test_submission(
            crate::application::playback_control::ControlReceipt::enqueued(7),
        )
        .ticket,
        provenance: NativeResultProvenance {
            registry_generation: "g".into(),
            session: "s".into(),
            pass: 1,
            segment: "t".into(),
            expected_revision: 1,
        },
    };
    assert_eq!(
        LegacyOnly
            .exported_seek_references(reference.provenance())
            .unwrap_err()
            .code,
        ErrorCode::Unsupported
    );
    assert_eq!(
        LegacyOnly
            .exported_seek_result(NativeExportResultQuery {
                reference,
                consume_terminal: true
            })
            .unwrap_err()
            .code,
        ErrorCode::Unsupported
    );
}
struct NeverResults;
impl crate::application::episode_resolve::EpisodeResolutionResults for NeverResults {
    fn publish(
        &self,
        _: &crate::application::episode_resolve::StoredEpisodeResolution,
        _: &crate::application::catalog::CaptureMetadata,
    ) -> Result<crate::application::jobs::VerifiedJobOutput, ApiError> {
        panic!("export must not publish resolution")
    }
    fn read(
        &self,
        _: &str,
    ) -> Result<crate::application::episode_resolve::StoredEpisodeResolution, ApiError> {
        panic!("export must not reselect resolution")
    }
}
struct ExportEngine(std::sync::Arc<std::sync::atomic::AtomicUsize>);
impl EpisodePlaybackEngine for ExportEngine {
    fn native_export_issuer(&self) -> Result<v1::NativeExportIssuer, ApiError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(ApiError::new(ErrorCode::EngineFailed, "original v1 issuer"))
    }
    fn observe_native_guard_for_export(
        &self,
        _: &v1::NativeExportIssuer,
    ) -> Result<NativeGuardObservation, ApiError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(ApiError::new(
            ErrorCode::SourceExpired,
            "original v1 observation",
        ))
    }
    fn submit_exported_guarded_seek_v1(
        &self,
        _: v1::ExportGuardedSeekV1,
    ) -> Result<v1::ExportedGuardedSeekV1, ApiError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(ApiError::new(
            ErrorCode::EngineFailed,
            "original v1 submission",
        ))
    }
    fn submit_exported_guarded_seek(
        &self,
        _: ExportGuardedSeek,
    ) -> Result<ExportedGuardedSeekSubmission, ApiError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(ApiError::new(
            ErrorCode::EngineFailed,
            "original export submit",
        ))
    }
    fn exported_seek_references(
        &self,
        _: NativeResultProvenance,
    ) -> Result<Vec<NativeResultReference>, ApiError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(Vec::new())
    }
    fn exported_seek_result(
        &self,
        _: NativeExportResultQuery,
    ) -> Result<GuardedSeekResult, ApiError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(ApiError::new(
            ErrorCode::SourceExpired,
            "original export result",
        ))
    }
    fn open(
        &self,
        a: EpisodePlaybackSource,
        b: bool,
        c: f64,
    ) -> Result<OpenedEpisodePlayback, ApiError> {
        LegacyOnly.open(a, b, c)
    }
    fn close(&self, a: CloseEpisodePlayback) -> Result<ClosedEpisodePlayback, ApiError> {
        LegacyOnly.close(a)
    }
    fn observe(&self) -> Result<EpisodePlaybackObservation, ApiError> {
        LegacyOnly.observe()
    }
    fn control(
        &self,
        a: ControlEpisodePlayback,
    ) -> Result<crate::application::playback_control::ControlReceipt, ApiError> {
        LegacyOnly.control(a)
    }
}
#[test]
fn sessions_forward_export_only_to_original_engine_without_resolving_again() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let sessions = EpisodePlaybackSessions::new(
        Arc::new(NeverResults),
        Arc::new(ExportEngine(calls.clone())),
    );
    let provenance = NativeResultProvenance {
        registry_generation: "g".into(),
        session: "s".into(),
        pass: 1,
        segment: "t".into(),
        expected_revision: 1,
    };
    let (seek, _) = guarded::test_inputs();
    assert_eq!(
        sessions
            .submit_exported_guarded_seek(ExportGuardedSeek {
                seek,
                export: PreparedNativeResultExport {
                    provenance: provenance.clone()
                }
            })
            .unwrap_err()
            .code,
        ErrorCode::EngineFailed
    );
    assert!(
        sessions
            .exported_seek_references(provenance.clone())
            .unwrap()
            .is_empty()
    );
    let reference = NativeResultReference {
        provenance,
        ticket: guarded::test_submission(
            crate::application::playback_control::ControlReceipt::enqueued(7),
        )
        .ticket,
    };
    assert_eq!(
        sessions
            .exported_seek_result(NativeExportResultQuery {
                reference,
                consume_terminal: false
            })
            .unwrap_err()
            .code,
        ErrorCode::SourceExpired
    );
    assert_eq!(calls.load(Ordering::SeqCst), 3);
}
#[derive(Debug)]
struct V1Source {
    scope: v1::NativeIssuerScopeV1,
    calls: Arc<std::sync::atomic::AtomicUsize>,
}
impl NativeExportIssuerSourceV1 for V1Source {
    fn scope(&self) -> v1::NativeIssuerScopeV1 {
        self.scope
    }
    fn list(&self, _: &v1::NativeExportOriginV1) -> Result<v1::NativeExportListV1, ApiError> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        v1::NativeExportListV1::new(self.scope, Vec::new())
    }
    fn read(
        &self,
        _: v1::NativeResultRefV1,
        _: &v1::NativeExportOriginV1,
        _: bool,
    ) -> Result<v1::NativeExportResultV1, ApiError> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(ApiError::new(
            ErrorCode::SourceExpired,
            "original synthetic issuer expired",
        ))
    }
}
fn v1_issuer(calls: Arc<std::sync::atomic::AtomicUsize>) -> v1::NativeExportIssuer {
    v1::NativeExportIssuer::from_original_source(Arc::new(V1Source {
        scope: "nsi1.abcdefabcdefabcdefabcdefabcdefab".parse().unwrap(),
        calls,
    }))
}
fn v1_input() -> v1::ExportGuardedSeekV1 {
    let metadata = super::metadata::maximum_metadata();
    let (seek, _) = guarded::test_inputs();
    v1::ExportGuardedSeekV1 {
        seek,
        export: v1::PreparedNativeResultExportV1::new(
            metadata.origin().clone(),
            metadata.annotation(),
        ),
    }
}
#[test]
fn v1_defaults_are_unsupported_without_legacy_or_issuer_source_fallback() {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let issuer = v1_issuer(calls.clone());
    assert_eq!(
        LegacyOnly.native_export_issuer().unwrap_err().code,
        ErrorCode::Unsupported
    );
    assert_eq!(
        LegacyOnly
            .observe_native_guard_for_export(&issuer)
            .unwrap_err()
            .code,
        ErrorCode::Unsupported
    );
    assert_eq!(
        LegacyOnly
            .submit_exported_guarded_seek_v1(v1_input())
            .unwrap_err()
            .code,
        ErrorCode::Unsupported
    );
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
}
#[test]
fn fixed_issuer_rejects_foreign_reference_before_read_and_preserves_original_error() {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let issuer = v1_issuer(calls.clone());
    let metadata = super::metadata::maximum_metadata();
    let foreign = "nsr1.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.0000000000000001"
        .parse()
        .unwrap();
    assert_eq!(
        issuer.peek(foreign, metadata.origin()).unwrap_err().code,
        ErrorCode::RevisionConflict
    );
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
    let original = "nsr1.abcdefabcdefabcdefabcdefabcdefab.0000000000000001"
        .parse()
        .unwrap();
    assert!(issuer.list(metadata.origin()).unwrap().items().is_empty());
    assert_eq!(
        issuer.peek(original, metadata.origin()).unwrap_err().code,
        ErrorCode::SourceExpired
    );
    assert_eq!(
        issuer
            .consume(original, metadata.origin())
            .unwrap_err()
            .code,
        ErrorCode::SourceExpired
    );
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
}
#[test]
fn sessions_forward_v1_to_the_same_engine_without_resolution_or_legacy_calls() {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let sessions = EpisodePlaybackSessions::new(
        Arc::new(NeverResults),
        Arc::new(ExportEngine(calls.clone())),
    );
    let issuer = v1_issuer(Arc::new(std::sync::atomic::AtomicUsize::new(0)));
    assert_eq!(
        sessions.native_export_issuer().unwrap_err().code,
        ErrorCode::EngineFailed
    );
    assert_eq!(
        sessions
            .observe_native_guard_for_export(&issuer)
            .unwrap_err()
            .code,
        ErrorCode::SourceExpired
    );
    assert_eq!(
        sessions
            .submit_exported_guarded_seek_v1(v1_input())
            .unwrap_err()
            .code,
        ErrorCode::EngineFailed
    );
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
}
