//! Default plugin sandbox policy and per-plugin unsandboxed grant helpers
//! (ADR 20261109051610 decisions 2–4).
use kinekino_core::platform::process::{
    Enforcement, ProcessCapabilities, SandboxNetwork, SandboxPolicy,
};
use kinekino_process::infrastructure::os_policy::process;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Environment variable listing comma-separated plugin IDs granted an explicit unsandboxed run.
pub const ALLOW_UNSANDBOXED_ENV: &str = "KINEKINO_ALLOW_UNSANDBOXED_PLUGINS";

/// Whether a plugin spawns under the OS sandbox (default) or an explicit per-plugin grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PluginSandboxMode {
    #[default]
    Enforced,
    UnsandboxedGranted,
}

/// Builds the default [`SandboxPolicy`] for a plugin in `cwd` with the protocol's network rule.
pub fn build_policy(cwd: &Path, network: SandboxNetwork) -> SandboxPolicy {
    SandboxPolicy {
        read_only: vec![cwd.to_path_buf()],
        scratch: None,
        network,
        environment: BTreeMap::new(),
    }
}

/// Parses comma-separated plugin IDs explicitly granted unsandboxed execution.
pub fn parse_unsandboxed_grants(raw: Option<&str>) -> BTreeSet<String> {
    raw.unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Resolves the sandbox mode for `plugin_id` from an explicit grant set (never inferred from OS).
pub fn mode_for_plugin(plugin_id: &str, granted: &BTreeSet<String>) -> PluginSandboxMode {
    if granted.contains(plugin_id) {
        PluginSandboxMode::UnsandboxedGranted
    } else {
        PluginSandboxMode::Enforced
    }
}

/// Current host process/sandbox capabilities reported by the active OS adapter.
pub fn host_capabilities() -> ProcessCapabilities {
    process().capabilities()
}

/// Lowercase label for one [`Enforcement`] value.
pub fn enforcement_label(e: Enforcement) -> &'static str {
    match e {
        Enforcement::Enforced => "enforced",
        Enforcement::Advisory => "advisory",
        Enforcement::Unsupported => "unsupported",
    }
}

/// Reported sandbox status for `plugin_id` in `plugins list`.
pub fn sandbox_status(
    plugin_id: &str,
    network: SandboxNetwork,
    granted: &BTreeSet<String>,
    caps: &ProcessCapabilities,
) -> &'static str {
    if granted.contains(plugin_id) {
        return "unsandboxed_granted";
    }
    if build_policy(Path::new(""), network).unmet(caps).is_empty() {
        "enforced"
    } else {
        "unavailable"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(file: Enforcement, net: Enforcement, sys: Enforcement) -> ProcessCapabilities {
        ProcessCapabilities {
            family_containment: Enforcement::Enforced,
            family_termination: Enforcement::Enforced,
            cleanup_on_owner_death: Enforcement::Enforced,
            memory_budget: Enforcement::Unsupported,
            affinity_budget: Enforcement::Unsupported,
            family_memory_peaks: Enforcement::Unsupported,
            exact_family_count: false,
            sandbox_file_access: file,
            sandbox_network: net,
            sandbox_system_calls: sys,
        }
    }

    #[test]
    fn grants_are_explicit_per_plugin_and_never_inferred() {
        let grants = parse_unsandboxed_grants(Some(" com.example.a , , com.example.b "));
        assert_eq!(
            mode_for_plugin("com.example.a", &grants),
            PluginSandboxMode::UnsandboxedGranted
        );
        assert_eq!(
            mode_for_plugin("com.example.c", &grants),
            PluginSandboxMode::Enforced
        );

        let all_enforced = caps(
            Enforcement::Enforced,
            Enforcement::Enforced,
            Enforcement::Enforced,
        );
        let unsupported = caps(
            Enforcement::Unsupported,
            Enforcement::Unsupported,
            Enforcement::Unsupported,
        );
        assert_eq!(
            sandbox_status("com.example.a", SandboxNetwork::Any, &grants, &unsupported),
            "unsandboxed_granted"
        );
        assert_eq!(
            sandbox_status("com.example.c", SandboxNetwork::Any, &grants, &unsupported),
            "unavailable"
        );
        assert_eq!(
            sandbox_status("com.example.c", SandboxNetwork::Any, &grants, &all_enforced),
            "enforced"
        );
    }
}
