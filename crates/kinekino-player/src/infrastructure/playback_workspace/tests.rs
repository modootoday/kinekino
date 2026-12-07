use super::{PlaybackWorkspaceConfiguration, PlaybackWorkspaceHost};
use crate::application::api::ErrorCode;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Fixture {
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "player-workspace-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir(&root).unwrap();
        let executable = root.join(format!("mpv{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&executable, b"Synthetic trusted identity").unwrap();
        Self { root }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn guarded_workspace_rejects_any_parent_before_sha_files_or_provider_work() {
    use kinekino_core::port::{
        ErrorCode as PortErrorCode, PortError, PortResult,
        browser_protocol::{BrowserSessionFactory, BrowserSessionPort},
    };
    struct UnusedFactory;
    impl BrowserSessionFactory for UnusedFactory {
        fn launch(&self, _: &std::path::Path) -> PortResult<Box<dyn BrowserSessionPort>> {
            Err(PortError::new(PortErrorCode::Unsupported, "unused"))
        }
    }
    let fixture = Fixture::new();
    let absent = fixture.root.join("uncreated-workspace");
    let executable = fixture
        .root
        .join(format!("mpv{}", std::env::consts::EXE_SUFFIX));
    for parent in [Some(0), Some(1)] {
        let error = PlaybackWorkspaceHost::start_trusted_standalone_with_factory(
            PlaybackWorkspaceConfiguration {
                job_root: &absent,
                catalog_root: &absent,
                profile_root: &absent,
                mpv_executable: &executable,
                mpv_sha256: &"0".repeat(64),
                parent,
            },
            std::sync::Arc::new(UnusedFactory),
        )
        .err()
        .expect("Any parent must fail before digest or provider access");
        assert_eq!(error.code, ErrorCode::InvalidArgument);
        assert!(error.message.contains("cannot have a native parent"));
        assert!(!absent.exists());
    }
}

#[test]
fn guarded_workspace_verifies_sha_before_opening_catalog_or_provider() {
    use kinekino_core::port::{
        ErrorCode as PortErrorCode, PortError, PortResult,
        browser_protocol::{BrowserSessionFactory, BrowserSessionPort},
    };
    struct UnusedFactory;
    impl BrowserSessionFactory for UnusedFactory {
        fn launch(&self, _: &std::path::Path) -> PortResult<Box<dyn BrowserSessionPort>> {
            Err(PortError::new(PortErrorCode::Unsupported, "unused"))
        }
    }
    let fixture = Fixture::new();
    let absent = fixture.root.join("uncreated-workspace");
    let executable = fixture
        .root
        .join(format!("mpv{}", std::env::consts::EXE_SUFFIX));
    let error = PlaybackWorkspaceHost::start_trusted_standalone_with_factory(
        PlaybackWorkspaceConfiguration {
            job_root: &absent,
            catalog_root: &absent,
            profile_root: &absent,
            mpv_executable: &executable,
            mpv_sha256: &"0".repeat(64),
            parent: None,
        },
        std::sync::Arc::new(UnusedFactory),
    )
    .err()
    .expect("Mismatched hash must precede missing catalog or provider root");
    assert_eq!(error.code, ErrorCode::SourceExpired);
    assert!(!absent.exists());
}

#[test]
fn playback_workspace_protocol_mode_wires_jobs_catalog_sessions_and_shutdown() {
    use kinekino_core::port::{
        PortResult,
        browser_protocol::{
            BrowserProtocolEvent, BrowserProtocolSession, BrowserSessionFactory, BrowserSessionPort,
        },
    };
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    struct FakeSession;
    impl BrowserProtocolSession for FakeSession {
        fn call(&mut self, _: Option<&str>, _: &str, _: Value) -> PortResult<Value> {
            Ok(
                json!({ "frameTree": { "frame": { "id": "root", "loaderId": "l1", "url": "about:blank" } } }),
            )
        }
        fn drain_protocol_events(&mut self) -> Vec<BrowserProtocolEvent> {
            Vec::new()
        }
        fn set_auto_attach(&mut self, _: bool) -> PortResult<()> {
            Ok(())
        }
    }
    impl BrowserSessionPort for FakeSession {
        fn navigate(&mut self, _: &str) -> PortResult<()> {
            Ok(())
        }
        fn eval_json(&mut self, _: &str) -> PortResult<Value> {
            Ok(json!({ "url": "about:blank", "html": "<html></html>" }))
        }
        fn engine_version(&self) -> String {
            "fake-cdp/1".into()
        }
        fn close(self: Box<Self>) -> PortResult<()> {
            Ok(())
        }
    }
    struct FakeFactory;
    impl BrowserSessionFactory for FakeFactory {
        fn launch(&self, _: &std::path::Path) -> PortResult<Box<dyn BrowserSessionPort>> {
            Ok(Box::new(FakeSession))
        }
    }

    let fixture = Fixture::new();
    let job_root = fixture.root.join("jobs");
    let catalog_root = fixture.root.join("catalog");
    let profile_root = fixture.root.join("profile");
    std::fs::create_dir_all(&job_root).unwrap();
    std::fs::create_dir_all(&catalog_root).unwrap();
    std::fs::create_dir_all(&profile_root).unwrap();
    let executable = fixture
        .root
        .join(format!("mpv{}", std::env::consts::EXE_SUFFIX));
    let bytes = b"Synthetic trusted identity";
    std::fs::write(&executable, bytes).unwrap();
    let sha = kinekino_media_contracts::hex_lower(Sha256::digest(bytes));

    let host =
        super::RetainingPlaybackWorkspaceHost::start_retaining_trusted_standalone_with_factory(
            PlaybackWorkspaceConfiguration {
                job_root: &job_root,
                catalog_root: &catalog_root,
                profile_root: &profile_root,
                mpv_executable: &executable,
                mpv_sha256: &sha,
                parent: None,
            },
            Arc::new(FakeFactory),
        )
        .unwrap_or_else(|e| panic!("workspace start failed: {:?}", e.error()));

    assert!(host.jobs().is_ok());
    assert!(host.catalog().is_ok());
    let _sessions = host.sessions();
    assert!(host.transition_service().is_ok());

    let deadline = Instant::now() + Duration::from_secs(15);
    let mut pending = host.begin_shutdown(deadline);
    let complete = loop {
        match pending.poll(deadline) {
            super::WorkspaceShutdownOutcome::Complete(done) => break done,
            super::WorkspaceShutdownOutcome::Pending(next) => {
                pending = next;
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    };
    assert!(complete.errors.first().is_none());
    assert!(complete.receipt.provider.unwrap().browser_worker_exited);
}
