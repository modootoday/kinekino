//! Runtime-module observation and native-binary baseline port.
use std::{any::Any, io, path::PathBuf};

/// One currently mapped native executable or shared library in this process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedModule {
    pub path: PathBuf,
    pub is_main: bool,
}

/// Snapshot of loaded modules plus an opaque OS retention guard.
pub struct ModuleSnapshot {
    pub modules: Vec<ObservedModule>,
    _guard: Box<dyn Any>,
}

impl ModuleSnapshot {
    /// Creates a snapshot holding an opaque OS retention guard alongside `modules`.
    pub fn new(modules: Vec<ObservedModule>, guard: impl Any + 'static) -> Self {
        Self {
            modules,
            _guard: Box::new(guard),
        }
    }
}

/// OS runtime-module observation, system library root discovery, and binary header validation.
pub trait RuntimeModules: Send + Sync {
    /// Verifies that the running OS meets `minimum_build` (must be non-zero).
    fn check_os_baseline(&self, minimum_build: u32) -> io::Result<()>;
    /// Canonicalized system library directories trusted for configured `system_module_names`.
    fn system_library_roots(&self) -> io::Result<Vec<PathBuf>>;
    /// Snapshots all modules currently mapped into this process while retaining OS guards.
    fn snapshot_loaded_modules(&self) -> io::Result<ModuleSnapshot>;
    /// Verifies that `bytes` begins with a valid native executable/library header for this OS.
    fn validate_native_binary_header(&self, bytes: &[u8]) -> io::Result<()>;
    /// Compares two module filenames using this OS's module-name casing rules.
    fn module_names_equal(&self, left: &str, right: &str) -> bool;
}
