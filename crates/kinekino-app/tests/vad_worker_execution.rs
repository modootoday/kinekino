use kinekino_jobs::application::owned_attempt::OwnerObservation;
use kinekino_media_contracts::{
    api_values::DecimalU64,
    errors::{ApiError, ErrorCode},
    hex_lower,
};
use kinekino_vad::{
    application::ProfileAdmission,
    domain::{ArtifactPin, MAX_RUNTIME_BYTES, VadProfile},
    protocol::{
        application::{MAX_OUTCOME_BYTES, decode_worker_outcome, decode_worker_request},
        domain::{ExpectedWorkerContext, WorkerResult},
    },
};
use kinekino_vad_executor::{
    Deadline,
    application::{
        CHILD_CONFIGURATION_FILE, ChildNativeDeployment, ChildNativeModule, ChildPinnedFile,
        ParentSelectedRelease, RunControl, SnapshotLease, WorkerTransport, WorkerTransportFactory,
    },
    infrastructure::{
        EvidenceRootGuard, ExecutableGuard, NativeTransportFactory, StagedWorkerInput,
        WorkerPayloadPreparation,
    },
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

fn pin(id: &str, bytes: &[u8]) -> ArtifactPin {
    ArtifactPin::new(
        id.into(),
        hex_lower(Sha256::digest(bytes)),
        DecimalU64(bytes.len() as u64),
    )
    .unwrap()
}

fn wire_pin(pin: &ArtifactPin) -> serde_json::Value {
    json!({"id": pin.id(), "sha256": pin.sha256(), "bytes": pin.bytes().to_string()})
}

struct TempDirGuard(PathBuf);
impl TempDirGuard {
    fn create(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "kk-vad-exec-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct WorkerExe {
    path: PathBuf,
    pin: ArtifactPin,
}
impl WorkerExe {
    fn load() -> Self {
        let path = PathBuf::from(env!("CARGO_BIN_EXE_kinekino-vad-worker"))
            .canonicalize()
            .unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(!bytes.is_empty() && bytes.len() as u64 <= MAX_RUNTIME_BYTES);
        let pin = pin("vad-worker-exe", &bytes);
        Self { path, pin }
    }
}
impl ExecutableGuard for WorkerExe {
    fn path(&self) -> &Path {
        &self.path
    }
    fn open_guarded(&self) -> Result<File, ApiError> {
        let mut options = OpenOptions::new();
        options.read(true);
        kinekino_core::platform::os()
            .apply_share_mode(&mut options, kinekino_core::platform::ShareMode::ReadOnly);
        kinekino_core::platform::os().apply_open_flags(
            &mut options,
            kinekino_core::platform::OpenFlags {
                no_follow: true,
                ..Default::default()
            },
        );
        options
            .open(&self.path)
            .map_err(|e| ApiError::new(ErrorCode::EngineFailed, e.to_string()))
    }
}

struct RootGuard(PathBuf);
impl EvidenceRootGuard for RootGuard {
    fn path(&self) -> &Path {
        &self.0
    }
}

struct FixedAdmission(VadProfile);
impl ProfileAdmission for FixedAdmission {
    fn authorize(&self, profile: &VadProfile) -> Result<(), ApiError> {
        if profile == &self.0 {
            Ok(())
        } else {
            Err(ApiError::new(
                ErrorCode::PermissionDenied,
                "Profile differs from test fixture",
            ))
        }
    }
}

struct Lease {
    _files: Vec<File>,
}
impl SnapshotLease for Lease {}

struct Stager {
    descriptor: Vec<u8>,
    manifest_pin: ArtifactPin,
    child_config: Option<(Vec<u8>, ArtifactPin)>,
}
impl WorkerPayloadPreparation for Stager {
    fn stage(
        &self,
        _request: &[u8],
        owned_root: &Path,
        _original: &dyn RunControl,
    ) -> Result<StagedWorkerInput, ApiError> {
        let descriptor_path = owned_root.join("descriptor.json");
        fs::write(&descriptor_path, &self.descriptor)
            .map_err(|e| ApiError::new(ErrorCode::EngineFailed, e.to_string()))?;
        let mut files = vec![
            File::open(&descriptor_path)
                .map_err(|e| ApiError::new(ErrorCode::EngineFailed, e.to_string()))?,
        ];
        let staged = if let Some((config_bytes, config_pin)) = &self.child_config {
            let config_path = owned_root.join(CHILD_CONFIGURATION_FILE);
            fs::write(&config_path, config_bytes)
                .map_err(|e| ApiError::new(ErrorCode::EngineFailed, e.to_string()))?;
            files.push(
                File::open(&config_path)
                    .map_err(|e| ApiError::new(ErrorCode::EngineFailed, e.to_string()))?,
            );
            StagedWorkerInput::new(self.manifest_pin.clone(), Arc::new(Lease { _files: files }))
                .with_child_configuration(config_pin.clone())?
        } else {
            StagedWorkerInput::new(self.manifest_pin.clone(), Arc::new(Lease { _files: files }))
        };
        Ok(staged)
    }
}

struct TestControl {
    deadline: Instant,
    cancelled: bool,
}
impl RunControl for TestControl {
    fn deadline(&self) -> Instant {
        self.deadline
    }
    fn cancellation_requested(&self) -> bool {
        self.cancelled
    }
}

struct Fixture {
    exe: Arc<WorkerExe>,
    profile: VadProfile,
    descriptor: Vec<u8>,
    request: Vec<u8>,
    expected: ExpectedWorkerContext,
    manifest_pin: ArtifactPin,
}
impl Fixture {
    fn build() -> Self {
        let exe = Arc::new(WorkerExe::load());
        let weights_pin = pin("weights", b"fixture-weights");
        let license_pin = pin("license", b"fixture-license");
        let profile = VadProfile::new(
            "execution-smoke".into(),
            "onnx-community/silero-vad".into(),
            "1".repeat(40),
            weights_pin,
            license_pin,
            exe.pin.clone(),
        )
        .unwrap();
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&(36_u32 + 1026).to_le_bytes());
        wav.extend_from_slice(
            b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\x3e\0\0\0\x7d\0\0\x02\0\x10\0data",
        );
        wav.extend_from_slice(&1026_u32.to_le_bytes());
        wav.resize(44 + 1026, 0);
        let pcm = vec![0u8; 1026];
        let wav_pin = pin("wav", &wav);
        let pcm_pin = pin("pcm", &pcm);
        let context = json!({
            "schema_version": "1",
            "profile": {
                "id": profile.id(),
                "repo": profile.repo(),
                "revision": profile.revision(),
                "precision": profile.precision(),
                "provider": profile.provider(),
                "intra_threads": profile.intra_threads(),
                "inter_threads": profile.inter_threads(),
                "license_id": profile.license_id(),
                "weights": wire_pin(profile.weights()),
                "license_document": wire_pin(profile.license_document()),
                "runtime": wire_pin(profile.runtime()),
            },
            "input": {
                "wav": wire_pin(&wav_pin),
                "pcm": wire_pin(&pcm_pin),
                "sample_rate": 16000,
                "channels": 1,
                "bits_per_sample": 16,
                "samples": "513",
                "start_sample": "0",
                "end_sample": "513",
            }
        });
        let descriptor = serde_json::to_vec(&context).unwrap();
        let descriptor_pin = pin("descriptor", &descriptor);
        let request = serde_json::to_vec(&json!({
            "schema_version": "1",
            "job_id": "vad-exec-smoke",
            "attempt": "1",
            "input_sha256": "a".repeat(64),
            "source_blob_sha256": "b".repeat(64),
            "submission_request_sha256": null,
            "descriptor_sha256": descriptor_pin.sha256(),
            "context": context,
        }))
        .unwrap();
        let expected = decode_worker_request(request.as_slice(), request.len() as u64, &descriptor)
            .unwrap()
            .expected()
            .clone();
        let manifest_pin = pin(
            "release-manifest",
            b"{\"schema_version\":\"vad.release/1\"}",
        );
        Self {
            exe,
            profile,
            descriptor,
            request,
            expected,
            manifest_pin,
        }
    }
}

fn worker_env() -> BTreeMap<String, OsString> {
    let mut env = BTreeMap::new();
    for key in ["SystemRoot", "PATH", "LD_LIBRARY_PATH"] {
        if let Some(val) = std::env::var_os(key) {
            env.insert(key.into(), val);
        }
    }
    env
}

fn assert_outcome(
    mut read: kinekino_vad_executor::application::WorkerRead,
    expected: &ExpectedWorkerContext,
    expected_code: ErrorCode,
) {
    let mut bytes = Vec::new();
    Read::by_ref(&mut read.stdout)
        .take(MAX_OUTCOME_BYTES + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    let outcome = decode_worker_outcome(bytes.as_slice(), read.declared_bytes, expected).unwrap();
    assert!(
        matches!(outcome.result(), WorkerResult::Failure { code, .. } if *code == expected_code),
        "unexpected worker outcome: {:?}",
        outcome.result()
    );
}

fn close_settled(transport: &mut dyn WorkerTransport, deadline: Instant) {
    loop {
        match transport.poll_close(deadline).unwrap() {
            OwnerObservation::Exited {
                family_empty,
                streams_eof,
                forced,
                ..
            } => {
                assert!(family_empty && streams_eof && !forced);
                return;
            }
            OwnerObservation::NotStarted => panic!("expected started child owner"),
            _ => {}
        }
        assert!(Instant::now() < deadline, "cleanup timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn sixteen_arg_launch_connects_parent_clock_and_settles_cleanly() {
    kinekino_platform::install();
    let dir = TempDirGuard::create("16arg");
    let fixture = Fixture::build();
    let start = Instant::now();
    let deadline = Deadline::new(start, Duration::from_secs(45), Duration::from_secs(10)).unwrap();
    let factory = NativeTransportFactory::new(
        fixture.exe.clone(),
        fixture.exe.pin.clone(),
        dir.path().to_path_buf(),
        Arc::new(RootGuard(dir.path().to_path_buf())),
        deadline,
        worker_env(),
    )
    .with_payload(
        fixture.manifest_pin.clone(),
        Arc::new(Stager {
            descriptor: fixture.descriptor.clone(),
            manifest_pin: fixture.manifest_pin.clone(),
            child_config: None,
        }),
    )
    .unwrap();

    let mut transport = factory.prepare().unwrap();
    let read = transport
        .launch_read(
            &fixture.request,
            &TestControl {
                deadline: start + Duration::from_secs(35),
                cancelled: false,
            },
        )
        .unwrap();
    assert_outcome(read, &fixture.expected, ErrorCode::Unsupported);
    close_settled(transport.as_mut(), start + Duration::from_secs(45));
}

#[test]
fn twenty_two_arg_configured_launch_verifies_parent_config_and_rejects_tampered_pin() {
    kinekino_platform::install();
    let dir = TempDirGuard::create("22arg");
    let fixture = Fixture::build();

    let selected = ParentSelectedRelease::authorize(
        fixture.profile.clone(),
        fixture.manifest_pin.clone(),
        &FixedAdmission(fixture.profile.clone()),
    )
    .unwrap()
    .with_native_deployment(ChildNativeDeployment {
        worker_path: fixture.exe.path.to_str().unwrap().into(),
        modules: vec![ChildNativeModule {
            file: ChildPinnedFile {
                path: dir
                    .path()
                    .join("libonnxruntime.so")
                    .to_str()
                    .unwrap()
                    .into(),
                pin: pin("ort", b"dummy-ort"),
            },
            required_at_startup: true,
        }],
        notices: vec![ChildPinnedFile {
            path: dir.path().join("notice.txt").to_str().unwrap().into(),
            pin: pin("notice", b"dummy-notice"),
        }],
        system_module_names: vec!["libstdc++.so.6".into()],
        minimum_os_build: 1,
    })
    .unwrap();

    let (config_bytes, config_pin) = selected
        .encode_for_attempt(
            fixture.expected.request(),
            &fixture.profile,
            &fixture.manifest_pin,
            fixture.profile.runtime(),
        )
        .unwrap();

    // Valid 22-arg configured launch -> Unsupported ("native-ort adapter is not enabled")
    let start = Instant::now();
    let deadline = Deadline::new(start, Duration::from_secs(45), Duration::from_secs(10)).unwrap();
    let factory = NativeTransportFactory::new(
        fixture.exe.clone(),
        fixture.exe.pin.clone(),
        dir.path().to_path_buf(),
        Arc::new(RootGuard(dir.path().to_path_buf())),
        deadline,
        worker_env(),
    )
    .with_payload(
        fixture.manifest_pin.clone(),
        Arc::new(Stager {
            descriptor: fixture.descriptor.clone(),
            manifest_pin: fixture.manifest_pin.clone(),
            child_config: Some((config_bytes.clone(), config_pin.clone())),
        }),
    )
    .unwrap();

    let mut transport = factory.prepare().unwrap();
    let read = transport
        .launch_read(
            &fixture.request,
            &TestControl {
                deadline: start + Duration::from_secs(35),
                cancelled: false,
            },
        )
        .unwrap();
    assert_outcome(read, &fixture.expected, ErrorCode::Unsupported);
    close_settled(transport.as_mut(), start + Duration::from_secs(45));

    // Tampered parent-release.v1.json pin -> SourceExpired
    let dir2 = TempDirGuard::create("22arg-tamper");
    let mut tampered = config_bytes;
    tampered[0] = b' ';
    let start2 = Instant::now();
    let deadline2 =
        Deadline::new(start2, Duration::from_secs(45), Duration::from_secs(10)).unwrap();
    let factory2 = NativeTransportFactory::new(
        fixture.exe.clone(),
        fixture.exe.pin.clone(),
        dir2.path().to_path_buf(),
        Arc::new(RootGuard(dir2.path().to_path_buf())),
        deadline2,
        worker_env(),
    )
    .with_payload(
        fixture.manifest_pin.clone(),
        Arc::new(Stager {
            descriptor: fixture.descriptor.clone(),
            manifest_pin: fixture.manifest_pin.clone(),
            child_config: Some((tampered, config_pin)),
        }),
    )
    .unwrap();

    let mut transport2 = factory2.prepare().unwrap();
    let read2 = transport2
        .launch_read(
            &fixture.request,
            &TestControl {
                deadline: start2 + Duration::from_secs(35),
                cancelled: false,
            },
        )
        .unwrap();
    assert_outcome(read2, &fixture.expected, ErrorCode::SourceExpired);
    close_settled(transport2.as_mut(), start2 + Duration::from_secs(45));

    // Pre-launch cancellation -> Cancelled and NotStarted
    let mut transport3 = factory2.prepare().unwrap();
    let err = transport3
        .launch_read(
            &fixture.request,
            &TestControl {
                deadline: start2 + Duration::from_secs(35),
                cancelled: true,
            },
        )
        .err()
        .unwrap();
    assert_eq!(err.code, ErrorCode::Cancelled);
    assert_eq!(
        transport3
            .poll_close(start2 + Duration::from_secs(45))
            .unwrap(),
        OwnerObservation::NotStarted
    );
}
