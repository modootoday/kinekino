use super::{
    check,
    deployment::{FixedNativeDeployment, PinnedFile},
};
use crate::staged_files::immutable_storage_paths;
use kinekino_core::platform::runtime_modules::RuntimeModules;
use kinekino_media_contracts::errors::{ApiError, ErrorCode};
use kinekino_vad::{
    application::{AnalysisControl, ArtifactReader, read_verified_artifact},
    domain::{ArtifactPin, MAX_RUNTIME_BYTES, MAX_RUNTIME_NOTICE_BYTES},
};
use kinekino_vad_executor::application::{MAX_RELEASE_MANIFEST_BYTES, decode_release_manifest};
use std::{fs::File, io::Read, path::PathBuf};

pub(super) struct GuardedFile {
    pub canonical: PathBuf,
    pin: ArtifactPin,
    path: PathBuf,
    _file: File,
    _directories: Vec<File>,
}

impl ArtifactReader for GuardedFile {
    fn open(&self, pin: &ArtifactPin) -> Result<Box<dyn Read + '_>, ApiError> {
        if pin != &self.pin {
            return Err(ApiError::new(
                ErrorCode::SourceExpired,
                "Native file pin changed",
            ));
        }
        Ok(Box::new(File::open(&self.path).map_err(|e| {
            ApiError::new(ErrorCode::EngineFailed, e.to_string())
        })?))
    }
}

fn file(
    expected: &PinnedFile,
    max: u64,
    native_binary: bool,
    control: &dyn AnalysisControl,
    runtime: &dyn RuntimeModules,
) -> Result<(GuardedFile, Vec<u8>), ApiError> {
    check(control)?;
    let parent = expected
        .path
        .parent()
        .ok_or_else(|| ApiError::new(ErrorCode::InvalidArgument, "Native file parent missing"))?;
    let (_, directories) = immutable_storage_paths::root(parent)?;
    let original = immutable_storage_paths::file(&expected.path)?;
    let guard = GuardedFile {
        canonical: expected
            .path
            .canonicalize()
            .map_err(|e| ApiError::new(ErrorCode::EngineFailed, e.to_string()))?,
        pin: expected.pin.clone(),
        path: expected.path.clone(),
        _file: original,
        _directories: directories,
    };
    let bytes = read_verified_artifact(&guard, &expected.pin, max, control)?;
    if native_binary {
        runtime
            .validate_native_binary_header(&bytes)
            .map_err(|e| ApiError::new(ErrorCode::SourceExpired, e.to_string()))?;
    }
    Ok((guard, bytes))
}

pub(super) struct GuardedDeployment {
    pub worker: GuardedFile,
    pub modules: Vec<GuardedFile>,
    _manifest: GuardedFile,
    _notices: Vec<GuardedFile>,
}

impl GuardedDeployment {
    pub fn open(
        config: &FixedNativeDeployment,
        control: &dyn AnalysisControl,
        runtime: &dyn RuntimeModules,
    ) -> Result<Self, ApiError> {
        let (manifest, raw) = file(
            &config.manifest,
            MAX_RELEASE_MANIFEST_BYTES,
            false,
            control,
            runtime,
        )?;
        let release = decode_release_manifest(&raw, &config.manifest.pin)?;
        if release.profile() != &config.profile
            || release.artifacts().len() != 3 + config.native_modules.len() + config.notices.len()
        {
            return Err(ApiError::new(
                ErrorCode::SourceExpired,
                "Native deployment differs from original complete release",
            ));
        }
        for expected in config
            .native_modules
            .iter()
            .map(|m| &m.file)
            .chain(config.notices.iter())
        {
            if !release.artifacts().contains(&expected.pin) {
                return Err(ApiError::new(
                    ErrorCode::SourceExpired,
                    "Native file is outside the original manifest",
                ));
            }
        }
        let (worker, _) = file(&config.worker, MAX_RUNTIME_BYTES, true, control, runtime)?;
        let mut modules = Vec::new();
        for expected in &config.native_modules {
            modules.push(file(&expected.file, MAX_RUNTIME_BYTES, true, control, runtime)?.0);
        }
        let mut notices = Vec::new();
        for expected in &config.notices {
            notices.push(file(expected, MAX_RUNTIME_NOTICE_BYTES, false, control, runtime)?.0);
        }
        Ok(Self {
            worker,
            modules,
            _manifest: manifest,
            _notices: notices,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kinekino_core::platform::runtime_modules::ModuleSnapshot;
    use kinekino_media_contracts::api_values::DecimalU64;
    use sha2::{Digest, Sha256};
    use std::{
        fs, io,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };

    struct StubRuntime;
    impl RuntimeModules for StubRuntime {
        fn check_os_baseline(&self, _: u32) -> io::Result<()> {
            Ok(())
        }
        fn system_library_roots(&self) -> io::Result<Vec<PathBuf>> {
            Ok(Vec::new())
        }
        fn snapshot_loaded_modules(&self) -> io::Result<ModuleSnapshot> {
            Ok(ModuleSnapshot::new(Vec::new(), ()))
        }
        fn validate_native_binary_header(&self, bytes: &[u8]) -> io::Result<()> {
            if bytes.starts_with(b"NATIVE") {
                Ok(())
            } else {
                Err(io::Error::new(io::ErrorKind::InvalidData, "bad header"))
            }
        }
        fn module_names_equal(&self, left: &str, right: &str) -> bool {
            left == right
        }
    }

    struct Control {
        end: Instant,
        cancelled: bool,
    }
    impl AnalysisControl for Control {
        fn deadline(&self) -> Instant {
            self.end
        }
        fn cancellation_requested(&self) -> bool {
            self.cancelled
        }
    }
    fn control() -> Control {
        Control {
            end: Instant::now() + Duration::from_secs(5),
            cancelled: false,
        }
    }
    fn fixture(bytes: &[u8]) -> (PathBuf, PinnedFile) {
        let root = std::env::temp_dir().join(format!(
            "native-notice-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("notice.txt");
        fs::write(&path, bytes).unwrap();
        let pin = ArtifactPin::new(
            "native-notice".into(),
            kinekino_media_contracts::hex_lower(Sha256::digest(bytes)),
            DecimalU64(bytes.len() as u64),
        )
        .unwrap();
        (root, PinnedFile { path, pin })
    }

    #[test]
    fn full_notice_sized_file_keeps_original_guard_until_explicit_release() {
        let bytes = vec![b'n'; 338_088];
        let (root, expected) = fixture(&bytes);
        let (guard, actual) = file(
            &expected,
            MAX_RUNTIME_NOTICE_BYTES,
            false,
            &control(),
            &StubRuntime,
        )
        .unwrap();
        assert_eq!(actual, bytes);
        if !crate::infrastructure::os_policy::guarded_mutation(fs::remove_file(&expected.path)) {
            drop(guard);
            fs::remove_file(&expected.path).unwrap();
        } else {
            drop(guard);
        }
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn actual_notice_reader_accepts_exact_bound_and_rejects_oversized_pin() {
        let (root, expected) = fixture(&vec![b'n'; MAX_RUNTIME_NOTICE_BYTES as usize]);
        let (guard, actual) = file(
            &expected,
            MAX_RUNTIME_NOTICE_BYTES,
            false,
            &control(),
            &StubRuntime,
        )
        .unwrap();
        assert_eq!(actual.len() as u64, MAX_RUNTIME_NOTICE_BYTES);
        drop(guard);
        fs::remove_file(&expected.path).unwrap();
        fs::remove_dir(root).unwrap();

        let (root, mut expected) = fixture(b"n");
        expected.pin = ArtifactPin::new(
            "native-notice".into(),
            "a".repeat(64),
            DecimalU64(MAX_RUNTIME_NOTICE_BYTES + 1),
        )
        .unwrap();
        assert_eq!(
            file(
                &expected,
                MAX_RUNTIME_NOTICE_BYTES,
                false,
                &control(),
                &StubRuntime
            )
            .err()
            .unwrap()
            .code,
            ErrorCode::ResourceExhausted
        );
        fs::remove_file(&expected.path).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn changed_notice_hash_fails_and_releases_failed_read_guards() {
        let (root, expected) = fixture(b"original");
        fs::write(&expected.path, b"modified").unwrap();
        assert_eq!(
            file(
                &expected,
                MAX_RUNTIME_NOTICE_BYTES,
                false,
                &control(),
                &StubRuntime
            )
            .err()
            .unwrap()
            .code,
            ErrorCode::SourceExpired
        );
        fs::remove_file(&expected.path).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn original_cancellation_and_cutoff_precede_missing_notice_open() {
        let (root, expected) = fixture(b"n");
        fs::remove_file(&expected.path).unwrap();
        let cancelled = Control {
            end: Instant::now() + Duration::from_secs(5),
            cancelled: true,
        };
        assert_eq!(
            file(
                &expected,
                MAX_RUNTIME_NOTICE_BYTES,
                false,
                &cancelled,
                &StubRuntime
            )
            .err()
            .unwrap()
            .code,
            ErrorCode::Cancelled
        );
        let expired = Control {
            end: Instant::now(),
            cancelled: false,
        };
        assert_eq!(
            file(
                &expected,
                MAX_RUNTIME_NOTICE_BYTES,
                false,
                &expired,
                &StubRuntime
            )
            .err()
            .unwrap()
            .code,
            ErrorCode::Timeout
        );
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn invalid_native_binary_header_is_rejected_with_source_expired() {
        let (root, expected) = fixture(b"not-native-header");
        assert_eq!(
            file(&expected, MAX_RUNTIME_BYTES, true, &control(), &StubRuntime)
                .err()
                .unwrap()
                .code,
            ErrorCode::SourceExpired
        );
        fs::remove_file(&expected.path).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
