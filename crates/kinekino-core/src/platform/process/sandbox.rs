//! Process sandbox policy and spawn-time enforcement gate (ADR 20261109051610).
use super::ownership::{Enforcement, ProcessCapabilities};
use std::{collections::BTreeMap, ffi::OsString, io, path::PathBuf};

/// Network rule of a [`SandboxPolicy`] (ADR 20261109051610: no per-host rules in stage 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxNetwork {
    /// No network access.
    None,
    /// Unrestricted network access.
    Any,
}

/// What a sandboxed child may do, independent of how an OS enforces it
/// (ADR 20261109051610). The adapter adds the read-only system paths an executable needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxPolicy {
    /// Paths the child may read (the plugin directory).
    pub read_only: Vec<PathBuf>,
    /// The one private writable directory, owned by the host.
    pub scratch: Option<PathBuf>,
    pub network: SandboxNetwork,
    /// The child's whole environment; nothing is inherited.
    pub environment: BTreeMap<String, OsString>,
}

/// One guarantee a [`SandboxPolicy`] can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxGuarantee {
    FileAccess,
    Network,
    SystemCalls,
}

impl SandboxGuarantee {
    pub fn name(self) -> &'static str {
        match self {
            Self::FileAccess => "file access",
            Self::Network => "network",
            Self::SystemCalls => "system calls",
        }
    }
}

impl SandboxPolicy {
    /// Guarantees this policy needs: file access and system calls always, network only
    /// when the policy forbids it.
    pub fn required(&self) -> Vec<SandboxGuarantee> {
        let mut v = vec![SandboxGuarantee::FileAccess, SandboxGuarantee::SystemCalls];
        if self.network == SandboxNetwork::None {
            v.insert(1, SandboxGuarantee::Network);
        }
        v
    }

    /// Required guarantees that `caps` does not report as [`Enforcement::Enforced`].
    pub fn unmet(&self, caps: &ProcessCapabilities) -> Vec<SandboxGuarantee> {
        self.required()
            .into_iter()
            .filter(|g| {
                let e = match g {
                    SandboxGuarantee::FileAccess => caps.sandbox_file_access,
                    SandboxGuarantee::Network => caps.sandbox_network,
                    SandboxGuarantee::SystemCalls => caps.sandbox_system_calls,
                };
                e != Enforcement::Enforced
            })
            .collect()
    }
}

/// Spawn-time gate every adapter runs before creating anything: a sandboxed request whose
/// guarantees are not all enforced fails with `Unsupported`, naming them. There is no silent
/// unsandboxed fallback; an unsandboxed run is a request without a policy.
pub fn refuse_unenforced_sandbox(
    policy: Option<&SandboxPolicy>,
    caps: &ProcessCapabilities,
) -> io::Result<()> {
    let Some(policy) = policy else {
        return Ok(());
    };
    let unmet = policy.unmet(caps);
    if unmet.is_empty() {
        return Ok(());
    }
    let names: Vec<&str> = unmet.iter().map(|g| g.name()).collect();
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("sandbox not enforced on this machine: {}", names.join(", ")),
    ))
}
