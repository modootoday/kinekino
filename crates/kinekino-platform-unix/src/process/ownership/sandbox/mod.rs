//! OS sandbox adapter for Unix child processes (ADR 20261109051610 decision 7).
//! On Linux uses Landlock + seccomp; on other Unix targets reports `Unsupported`.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod seccomp;

use kinekino_core::platform::process::Enforcement;

/// Runtime sandbox guarantees reported by this OS and kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SandboxCapabilities {
    pub file_access: Enforcement,
    pub network: Enforcement,
    pub system_calls: Enforcement,
}

#[cfg(target_os = "linux")]
pub(super) use linux::{apply_in_child, capabilities, prepare};

#[cfg(not(target_os = "linux"))]
mod non_linux {
    use super::*;
    use kinekino_core::platform::process::SandboxPolicy;
    use std::io;

    pub struct PreparedSandbox;

    pub fn capabilities() -> SandboxCapabilities {
        SandboxCapabilities {
            file_access: Enforcement::Unsupported,
            network: Enforcement::Unsupported,
            system_calls: Enforcement::Unsupported,
        }
    }

    pub fn prepare(_policy: &SandboxPolicy) -> io::Result<PreparedSandbox> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "sandbox is not supported on this OS",
        ))
    }
}

#[cfg(not(target_os = "linux"))]
pub(super) use non_linux::{capabilities, prepare};
