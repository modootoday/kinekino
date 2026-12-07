//! Concrete identity/prerequisite checks over independently configured release.
mod deployment;
mod files;

use super::LoadedRuntimeAdmission;
pub use deployment::{FixedNativeDeployment, ModulePhase, NativeModule, PinnedFile};
use kinekino_core::platform::runtime_modules::{ModuleSnapshot, RuntimeModules};
use kinekino_media_contracts::errors::{ApiError, ErrorCode};
use kinekino_vad::{application::AnalysisControl, domain::VadProfile};
use std::{cell::RefCell, fs::File, io, rc::Rc, time::Instant};

fn check(control: &dyn AnalysisControl) -> Result<(), ApiError> {
    if control.checkpoint()? {
        return Err(ApiError::new(
            ErrorCode::Cancelled,
            "Original native admission cancelled",
        ));
    }
    if Instant::now() >= control.deadline() {
        return Err(ApiError::new(
            ErrorCode::Timeout,
            "Original native admission cutoff",
        ));
    }
    Ok(())
}

fn map_baseline_error(error: io::Error) -> ApiError {
    let code = match error.kind() {
        io::ErrorKind::Unsupported => ErrorCode::Unsupported,
        io::ErrorKind::InvalidInput => ErrorCode::NeedsInput,
        _ => ErrorCode::EngineFailed,
    };
    ApiError::new(code, error.to_string())
}

fn map_snapshot_error(error: io::Error) -> ApiError {
    let code = match error.kind() {
        io::ErrorKind::OutOfMemory => ErrorCode::ResourceExhausted,
        io::ErrorKind::InvalidData => ErrorCode::SourceExpired,
        io::ErrorKind::Unsupported => ErrorCode::Unsupported,
        _ => ErrorCode::EngineFailed,
    };
    ApiError::new(code, format!("Native module observation: {error}"))
}

pub struct NativeAdmissionGuard {
    _snapshot: ModuleSnapshot,
    _observed_files: Vec<File>,
    _observed_directories: Vec<File>,
    _files: Rc<files::GuardedDeployment>,
}

pub struct PlatformLoadedRuntimeAdmission<'a> {
    config: &'a FixedNativeDeployment,
    control: &'a dyn AnalysisControl,
    runtime: &'a dyn RuntimeModules,
    files: RefCell<Option<Rc<files::GuardedDeployment>>>,
}

impl<'a> PlatformLoadedRuntimeAdmission<'a> {
    pub fn new(
        config: &'a FixedNativeDeployment,
        control: &'a dyn AnalysisControl,
    ) -> Result<Self, ApiError> {
        Self::new_with_runtime(
            config,
            control,
            kinekino_core::platform::os().runtime_modules(),
        )
    }

    pub fn new_with_runtime(
        config: &'a FixedNativeDeployment,
        control: &'a dyn AnalysisControl,
        runtime: &'a dyn RuntimeModules,
    ) -> Result<Self, ApiError> {
        config.validate()?;
        check(control)?;
        Ok(Self {
            config,
            control,
            runtime,
            files: RefCell::new(None),
        })
    }

    fn observe(
        &self,
        files: Rc<files::GuardedDeployment>,
        inference: bool,
    ) -> Result<NativeAdmissionGuard, ApiError> {
        use crate::staged_files::immutable_storage_paths;
        check(self.control)?;
        self.runtime
            .check_os_baseline(self.config.minimum_os_build)
            .map_err(map_baseline_error)?;
        let system_roots = self
            .runtime
            .system_library_roots()
            .map_err(map_snapshot_error)?;
        let snapshot = self
            .runtime
            .snapshot_loaded_modules()
            .map_err(map_snapshot_error)?;
        let mut seen = vec![false; self.config.native_modules.len()];
        let mut main = false;
        let mut observed_files = Vec::new();
        let mut directories = Vec::new();
        for module in &snapshot.modules {
            check(self.control)?;
            let parent = module.path.parent().ok_or_else(|| {
                ApiError::new(ErrorCode::SourceExpired, "Observed module parent absent")
            })?;
            directories.extend(immutable_storage_paths::root(parent)?.1);
            observed_files.push(immutable_storage_paths::file(&module.path)?);
            let actual = module
                .path
                .canonicalize()
                .map_err(|e| ApiError::new(ErrorCode::EngineFailed, e.to_string()))?;
            if module.is_main {
                if main || actual != files.worker.canonical {
                    return Err(ApiError::new(
                        ErrorCode::SourceExpired,
                        "Actual worker image differs from pinned deployment",
                    ));
                }
                main = true;
                continue;
            }
            let name = module
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| {
                    ApiError::new(ErrorCode::SourceExpired, "Native module filename invalid")
                })?;
            if let Some(index) = self.config.native_modules.iter().position(|m| {
                m.file
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|expected| self.runtime.module_names_equal(name, expected))
            }) {
                if seen[index] || actual != files.modules[index].canonical {
                    return Err(ApiError::new(
                        ErrorCode::SourceExpired,
                        "Actual native module path/identity differs",
                    ));
                }
                seen[index] = true;
            } else if !actual
                .parent()
                .is_some_and(|p| system_roots.iter().any(|root| p == root.as_path()))
                || !self
                    .config
                    .system_module_names
                    .iter()
                    .any(|expected| self.runtime.module_names_equal(name, expected))
            {
                return Err(ApiError::new(
                    ErrorCode::SourceExpired,
                    "Unconfigured loaded module observed",
                ));
            }
        }
        if !main
            || seen.iter().enumerate().any(|(index, seen)| {
                !*seen
                    && (inference
                        || self.config.native_modules[index].phase == ModulePhase::Startup)
            })
        {
            return Err(ApiError::new(
                ErrorCode::SourceExpired,
                "Required original native module is not loaded",
            ));
        }
        check(self.control)?;
        Ok(NativeAdmissionGuard {
            _snapshot: snapshot,
            _observed_files: observed_files,
            _observed_directories: directories,
            _files: files,
        })
    }

    fn profile(&self, profile: &VadProfile) -> Result<(), ApiError> {
        if profile == &self.config.profile {
            Ok(())
        } else {
            Err(ApiError::new(
                ErrorCode::PermissionDenied,
                "Native profile is not the independently configured release",
            ))
        }
    }
}

impl LoadedRuntimeAdmission for PlatformLoadedRuntimeAdmission<'_> {
    type PrerequisiteGuard = NativeAdmissionGuard;
    type ModuleGuard = NativeAdmissionGuard;

    fn before_session(&self, profile: &VadProfile) -> Result<NativeAdmissionGuard, ApiError> {
        self.profile(profile)?;
        let files = Rc::new(files::GuardedDeployment::open(
            self.config,
            self.control,
            self.runtime,
        )?);
        let guard = self.observe(files.clone(), false)?;
        *self.files.borrow_mut() = Some(files);
        Ok(guard)
    }

    fn before_inference(&self, profile: &VadProfile) -> Result<NativeAdmissionGuard, ApiError> {
        self.profile(profile)?;
        let files = self.files.borrow().as_ref().cloned().ok_or_else(|| {
            ApiError::new(
                ErrorCode::RevisionConflict,
                "Original prerequisite guard has not been established",
            )
        })?;
        self.observe(files, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kinekino_core::platform::runtime_modules::ObservedModule;
    use kinekino_media_contracts::api_values::DecimalU64;
    use kinekino_vad::domain::ArtifactPin;
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        path::PathBuf,
        sync::Mutex,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    struct Control {
        end: Instant,
    }
    impl AnalysisControl for Control {
        fn deadline(&self) -> Instant {
            self.end
        }
        fn cancellation_requested(&self) -> bool {
            false
        }
    }

    struct MockRuntime {
        system_roots: Vec<PathBuf>,
        modules: Mutex<Vec<ObservedModule>>,
        reject_header: bool,
    }
    impl RuntimeModules for MockRuntime {
        fn check_os_baseline(&self, minimum_build: u32) -> io::Result<()> {
            if minimum_build == 0 {
                Err(io::Error::new(io::ErrorKind::InvalidInput, "zero baseline"))
            } else {
                Ok(())
            }
        }
        fn system_library_roots(&self) -> io::Result<Vec<PathBuf>> {
            Ok(self.system_roots.clone())
        }
        fn snapshot_loaded_modules(&self) -> io::Result<ModuleSnapshot> {
            Ok(ModuleSnapshot::new(
                self.modules.lock().unwrap().clone(),
                (),
            ))
        }
        fn validate_native_binary_header(&self, bytes: &[u8]) -> io::Result<()> {
            if self.reject_header || !bytes.starts_with(b"NATIVE") {
                Err(io::Error::new(io::ErrorKind::InvalidData, "bad header"))
            } else {
                Ok(())
            }
        }
        fn module_names_equal(&self, left: &str, right: &str) -> bool {
            left == right
        }
    }

    fn pin(id: &str, bytes: &[u8]) -> ArtifactPin {
        ArtifactPin::new(
            id.into(),
            kinekino_media_contracts::hex_lower(Sha256::digest(bytes)),
            DecimalU64(bytes.len() as u64),
        )
        .unwrap()
    }

    fn wire_pin(pin: &ArtifactPin) -> serde_json::Value {
        json!({"id": pin.id(), "sha256": pin.sha256(), "bytes": pin.bytes().to_string()})
    }

    struct Bundle {
        root: PathBuf,
        sys_dir: PathBuf,
        sys_lib: PathBuf,
        rogue_lib: PathBuf,
        worker: PathBuf,
        startup_mod: PathBuf,
        deferred_mod: PathBuf,
        deployment: FixedNativeDeployment,
    }
    impl Bundle {
        fn create() -> Self {
            kinekino_platform::install();
            let base = std::env::temp_dir().join(format!(
                "kk-loaded-rt-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let app_dir = base.join("app");
            let sys_dir = base.join("sys");
            let rogue_dir = base.join("rogue");
            fs::create_dir_all(&app_dir).unwrap();
            fs::create_dir_all(&sys_dir).unwrap();
            fs::create_dir_all(&rogue_dir).unwrap();
            let app_dir = app_dir.canonicalize().unwrap();
            let sys_dir = sys_dir.canonicalize().unwrap();
            let rogue_dir = rogue_dir.canonicalize().unwrap();

            let worker = app_dir.join("worker");
            let startup_mod = app_dir.join("libstartup.so");
            let deferred_mod = app_dir.join("libdeferred.so");
            let notice = app_dir.join("notice.txt");
            let manifest = app_dir.join("release.manifest.json");
            let sys_lib = sys_dir.join("libstdc++.so.6");
            let rogue_lib = rogue_dir.join("libstdc++.so.6");

            let worker_bytes = b"NATIVE-worker";
            let startup_bytes = b"NATIVE-startup";
            let deferred_bytes = b"NATIVE-deferred";
            let notice_bytes = b"notice";
            fs::write(&worker, worker_bytes).unwrap();
            fs::write(&startup_mod, startup_bytes).unwrap();
            fs::write(&deferred_mod, deferred_bytes).unwrap();
            fs::write(&notice, notice_bytes).unwrap();
            fs::write(&sys_lib, b"NATIVE-sys").unwrap();
            fs::write(&rogue_lib, b"NATIVE-rogue").unwrap();

            let worker_pin = pin("worker", worker_bytes);
            let startup_pin = pin("startup", startup_bytes);
            let deferred_pin = pin("deferred", deferred_bytes);
            let notice_pin = pin("notice", notice_bytes);
            let profile =
                VadProfile::cached_silero(pin("license", b"lic"), worker_pin.clone()).unwrap();

            let manifest_bytes = serde_json::to_vec(&json!({
                "schema_version": "vad.release/1",
                "task": "audio.vad",
                "profile_id": profile.id(),
                "repo_id": profile.repo(),
                "immutable_revision": profile.revision(),
                "format": "onnx",
                "quantization": profile.precision(),
                "license_id": profile.license_id(),
                "files": {
                    "weights": wire_pin(profile.weights()),
                    "license_document": wire_pin(profile.license_document()),
                    "runtime": wire_pin(profile.runtime()),
                    "runtime_dependencies": [wire_pin(&startup_pin), wire_pin(&deferred_pin)],
                    "runtime_notices": [wire_pin(&notice_pin)],
                },
                "runtime": {
                    "minimum_version": "1.0",
                    "provider": profile.provider(),
                    "intra_threads": profile.intra_threads(),
                    "inter_threads": profile.inter_threads(),
                },
                "provenance": {
                    "source_model": "silero",
                    "source_revision": "1".repeat(40),
                    "conversion_recipe": "test",
                    "conversion_version": "1",
                },
                "evaluation_id": null,
                "measured_memory_bytes": null
            }))
            .unwrap();
            fs::write(&manifest, &manifest_bytes).unwrap();
            let manifest_pin = pin("manifest", &manifest_bytes);

            let deployment = FixedNativeDeployment {
                profile,
                manifest: PinnedFile {
                    path: manifest,
                    pin: manifest_pin,
                },
                worker: PinnedFile {
                    path: worker.clone(),
                    pin: worker_pin,
                },
                native_modules: vec![
                    NativeModule {
                        file: PinnedFile {
                            path: startup_mod.clone(),
                            pin: startup_pin,
                        },
                        phase: ModulePhase::Startup,
                    },
                    NativeModule {
                        file: PinnedFile {
                            path: deferred_mod.clone(),
                            pin: deferred_pin,
                        },
                        phase: ModulePhase::BeforeInference,
                    },
                ],
                notices: vec![PinnedFile {
                    path: notice,
                    pin: notice_pin,
                }],
                system_module_names: vec!["libstdc++.so.6".into()],
                minimum_os_build: 1,
            };

            Self {
                root: base,
                sys_dir,
                sys_lib,
                rogue_lib,
                worker,
                startup_mod,
                deferred_mod,
                deployment,
            }
        }
    }
    impl Drop for Bundle {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn admission_enforces_phases_system_roots_headers_hashes_and_ordering() {
        let bundle = Bundle::create();
        let control = Control {
            end: Instant::now() + Duration::from_secs(10),
        };
        let rt = MockRuntime {
            system_roots: vec![bundle.sys_dir.clone()],
            modules: Mutex::new(vec![
                ObservedModule {
                    path: bundle.worker.clone(),
                    is_main: true,
                },
                ObservedModule {
                    path: bundle.startup_mod.clone(),
                    is_main: false,
                },
                ObservedModule {
                    path: bundle.sys_lib.clone(),
                    is_main: false,
                },
            ]),
            reject_header: false,
        };

        let admission =
            PlatformLoadedRuntimeAdmission::new_with_runtime(&bundle.deployment, &control, &rt)
                .unwrap();

        // before_inference before before_session -> RevisionConflict
        assert_eq!(
            admission
                .before_inference(&bundle.deployment.profile)
                .err()
                .unwrap()
                .code,
            ErrorCode::RevisionConflict
        );

        // Deferred module not yet loaded: before_session succeeds
        let pre = admission
            .before_session(&bundle.deployment.profile)
            .unwrap();
        // Deferred module still absent at inference -> SourceExpired
        assert_eq!(
            admission
                .before_inference(&bundle.deployment.profile)
                .err()
                .unwrap()
                .code,
            ErrorCode::SourceExpired
        );
        // Load deferred module -> before_inference succeeds
        rt.modules.lock().unwrap().push(ObservedModule {
            path: bundle.deferred_mod.clone(),
            is_main: false,
        });
        let inf = admission
            .before_inference(&bundle.deployment.profile)
            .unwrap();
        drop((pre, inf));

        // Missing Startup module -> SourceExpired
        rt.modules
            .lock()
            .unwrap()
            .retain(|m| m.path != bundle.startup_mod);
        assert_eq!(
            admission
                .before_session(&bundle.deployment.profile)
                .err()
                .unwrap()
                .code,
            ErrorCode::SourceExpired
        );

        // Unconfigured module outside system_library_roots -> SourceExpired
        *rt.modules.lock().unwrap() = vec![
            ObservedModule {
                path: bundle.worker.clone(),
                is_main: true,
            },
            ObservedModule {
                path: bundle.startup_mod.clone(),
                is_main: false,
            },
            ObservedModule {
                path: bundle.rogue_lib.clone(),
                is_main: false,
            },
        ];
        assert_eq!(
            admission
                .before_session(&bundle.deployment.profile)
                .err()
                .unwrap()
                .code,
            ErrorCode::SourceExpired
        );

        // Wrong native binary header -> SourceExpired
        let bad_header_rt = MockRuntime {
            system_roots: vec![bundle.sys_dir.clone()],
            modules: Mutex::new(Vec::new()),
            reject_header: true,
        };
        let bad_admission = PlatformLoadedRuntimeAdmission::new_with_runtime(
            &bundle.deployment,
            &control,
            &bad_header_rt,
        )
        .unwrap();
        assert_eq!(
            bad_admission
                .before_session(&bundle.deployment.profile)
                .err()
                .unwrap()
                .code,
            ErrorCode::SourceExpired
        );

        // Tampered manifest hash -> SourceExpired (drop `admission` first so Windows ShareMode::ReadOnly releases)
        drop(admission);
        let admission2 =
            PlatformLoadedRuntimeAdmission::new_with_runtime(&bundle.deployment, &control, &rt)
                .unwrap();
        fs::write(&bundle.deployment.manifest.path, b"{}").unwrap();
        assert_eq!(
            admission2
                .before_session(&bundle.deployment.profile)
                .err()
                .unwrap()
                .code,
            ErrorCode::SourceExpired
        );
    }
}
