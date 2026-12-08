use super::*;
use Enforcement::{Advisory, Enforced, Unsupported};
use SandboxGuarantee::{FileAccess, Network, SystemCalls};
use std::{collections::BTreeMap, io, path::PathBuf};

fn caps(file: Enforcement, net: Enforcement, sys: Enforcement) -> ProcessCapabilities {
    ProcessCapabilities {
        family_containment: Enforcement::Enforced,
        family_termination: Enforcement::Enforced,
        cleanup_on_owner_death: Enforcement::Enforced,
        memory_budget: Enforcement::Enforced,
        affinity_budget: Enforcement::Enforced,
        family_memory_peaks: Enforcement::Enforced,
        exact_family_count: true,
        sandbox_file_access: file,
        sandbox_network: net,
        sandbox_system_calls: sys,
    }
}

fn policy(network: SandboxNetwork) -> SandboxPolicy {
    SandboxPolicy {
        read_only: vec![PathBuf::from("/plugins/a")],
        scratch: None,
        network,
        environment: BTreeMap::new(),
    }
}

#[test]
fn network_is_required_only_when_forbidden() {
    assert_eq!(
        policy(SandboxNetwork::None).required(),
        [FileAccess, Network, SystemCalls]
    );
    assert_eq!(
        policy(SandboxNetwork::Any).required(),
        [FileAccess, SystemCalls]
    );
}

#[test]
fn only_enforced_counts() {
    let p = policy(SandboxNetwork::None);
    assert!(p.unmet(&caps(Enforced, Enforced, Enforced)).is_empty());
    assert_eq!(
        p.unmet(&caps(Advisory, Enforced, Unsupported)),
        [FileAccess, SystemCalls]
    );
    assert!(
        policy(SandboxNetwork::Any)
            .unmet(&caps(Enforced, Unsupported, Enforced))
            .is_empty()
    );
}

#[test]
fn gate_refuses_and_names_missing_guarantees() {
    let none = caps(Unsupported, Unsupported, Unsupported);
    assert!(refuse_unenforced_sandbox(None, &none).is_ok());
    let err = refuse_unenforced_sandbox(Some(&policy(SandboxNetwork::None)), &none)
        .expect_err("unsupported sandbox must be refused");
    assert_eq!(err.kind(), io::ErrorKind::Unsupported);
    let msg = err.to_string();
    for name in ["file access", "network", "system calls"] {
        assert!(msg.contains(name), "{msg}");
    }
    let all = caps(Enforced, Enforced, Enforced);
    assert!(refuse_unenforced_sandbox(Some(&policy(SandboxNetwork::None)), &all).is_ok());
}
