//! Local-pack execution port (`r-port` compliant).
use kinekino_inference::InferenceError;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackExecSpec {
    pub label: String,
    pub program: PathBuf,
    pub model: PathBuf,
    pub args: Vec<OsString>,
    pub timeout: Duration,
}

pub trait PackRunner {
    fn run_in(
        &self,
        dir: &Path,
        spec: &PackExecSpec,
        cancel: &dyn Fn() -> bool,
    ) -> Result<(), InferenceError>;
}
