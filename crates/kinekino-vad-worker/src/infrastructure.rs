#[cfg(feature = "native-ort")]
#[path = "infrastructure/ort_engine.rs"]
mod ort_engine;
#[path = "infrastructure/os_policy.rs"]
pub(crate) mod os_policy;
#[path = "infrastructure/runtime_admission.rs"]
mod runtime_admission;
#[cfg(feature = "native-ort")]
pub use ort_engine::OrtVadEngine;
pub use runtime_admission::LoadedRuntimeAdmission;
#[path = "infrastructure/loaded_runtime/mod.rs"]
mod loaded_runtime;
pub use loaded_runtime::{
    FixedNativeDeployment, ModulePhase, NativeModule, PinnedFile, PlatformLoadedRuntimeAdmission,
};
