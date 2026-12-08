use super::*;
#[test]
fn same_bytes_at_another_target_cannot_verify_original_published_handle() {
    // Process entry for this test: the OS policy backs the file guards.
    kinekino_platform::install();
    use crate::application::{
        download::{DownloadReceipt, MediaIdentity},
        jobs::ExecutionControl,
    };
    use sha2::{Digest, Sha256};
    struct Control(std::time::Instant);
    impl ExecutionControl for Control {
        fn cancellation_requested(&self) -> bool {
            false
        }
        fn deadline(&self) -> std::time::Instant {
            self.0
        }
        fn reserve_publication(&self) -> Result<(), ApiError> {
            panic!("Adapter test cannot reserve publication")
        }
        fn begin_verification(&self) -> Result<(), ApiError> {
            panic!("Adapter test cannot change job state")
        }
    }
    let fixture = Fixture::new();
    let output = fixture.output();
    let mut partial = output.create_staged().unwrap();
    let data = b"same bytes are not file identity";
    partial.append(data).unwrap();
    partial.seal().unwrap();
    partial.publish_owned().unwrap();
    let original_target = partial.target.clone();
    let unrelated = fixture.0.join("unrelated.media");
    std::fs::write(&unrelated, data).unwrap();
    partial.target = unrelated.clone();
    let receipt = DownloadReceipt {
        identity: MediaIdentity {
            media: "fixture".into(),
            tracks: "fixture".into(),
        },
        bytes: data.len() as u64,
        sha256: Sha256::digest(data).into(),
    };
    assert_eq!(
        partial
            .verify_published(
                &receipt,
                &Control(std::time::Instant::now() + std::time::Duration::from_secs(10))
            )
            .unwrap_err()
            .code,
        ErrorCode::SourceExpired
    );
    assert_eq!(std::fs::read(&original_target).unwrap(), data);
    assert_eq!(std::fs::read(&unrelated).unwrap(), data);
}
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "download-verification-lease-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn output(&self) -> StagedDownloadOutput {
        StagedDownloadOutput::new(&self.0, "episode.mp4").unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn sealed_lease_never_authorizes_appending() {
    // Process entry for this test: the OS policy backs the file guards.
    kinekino_platform::install();
    let fixture = Fixture::new();
    let output = fixture.output();
    let mut partial = output.create_owned().unwrap();
    assert_eq!(
        partial.verification_lease().err().unwrap().code,
        ErrorCode::RevisionConflict
    );
    partial.append(b"fixture").unwrap();
    partial.seal().unwrap();
    let lease = partial.verification_lease().unwrap();
    lease.check_current().unwrap();
    assert_eq!(
        partial.append(b"later").unwrap_err().code,
        ErrorCode::RevisionConflict
    );
    drop(lease);
    partial.abort().unwrap();
}
#[test]
fn retained_original_lease_denies_write_rename_and_delete() {
    // Process entry for this test: the OS policy backs the file guards.
    kinekino_platform::install();
    let fixture = Fixture::new();
    let output = fixture.output();
    let mut partial = output.create_owned().unwrap();
    partial.append(b"fixture").unwrap();
    partial.seal().unwrap();
    let lease = partial.verification_lease().unwrap();
    let path = lease.path().to_owned();
    assert_eq!(
        OpenOptions::new()
            .write(true)
            .share_mode(7)
            .open(&path)
            .unwrap_err()
            .raw_os_error(),
        Some(32)
    );
    assert_eq!(
        std::fs::rename(&path, fixture.0.join("moved.part"))
            .unwrap_err()
            .raw_os_error(),
        Some(32)
    );
    assert_eq!(
        std::fs::remove_file(&path).unwrap_err().raw_os_error(),
        Some(32)
    );
    lease.check_current().unwrap();
    drop(lease);
    partial.abort().unwrap();
    assert!(!path.exists());
}
#[test]
fn premature_abort_retains_guard_and_reports_pending_cleanup() {
    // Process entry for this test: the OS policy backs the file guards.
    kinekino_platform::install();
    let fixture = Fixture::new();
    let output = fixture.output();
    let mut partial = output.create_owned().unwrap();
    partial.append(b"fixture").unwrap();
    partial.seal().unwrap();
    let lease = partial.verification_lease().unwrap();
    let path = lease.path().to_owned();
    assert_eq!(partial.abort().unwrap_err().code, ErrorCode::NeedsInput);
    assert_eq!(
        lease.check_current().unwrap_err().code,
        ErrorCode::Cancelled
    );
    assert_eq!(
        OpenOptions::new()
            .write(true)
            .share_mode(7)
            .open(&path)
            .unwrap_err()
            .raw_os_error(),
        Some(32)
    );
    drop(lease);
    std::fs::remove_file(&path).unwrap();
}
#[test]
fn premature_publish_preserves_partial_and_creates_no_final_file() {
    // Process entry for this test: the OS policy backs the file guards.
    kinekino_platform::install();
    let fixture = Fixture::new();
    let output = fixture.output();
    let mut partial = output.create_owned().unwrap();
    partial.append(b"fixture").unwrap();
    partial.seal().unwrap();
    let lease = partial.verification_lease().unwrap();
    let path = lease.path().to_owned();
    assert_eq!(partial.publish().unwrap_err().code, ErrorCode::NeedsInput);
    assert!(!fixture.0.join("episode.mp4").exists());
    assert!(path.exists());
    assert_eq!(
        std::fs::remove_file(&path).unwrap_err().raw_os_error(),
        Some(32)
    );
    drop(lease);
    std::fs::remove_file(&path).unwrap();
}
