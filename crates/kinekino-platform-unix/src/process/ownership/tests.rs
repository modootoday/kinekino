use super::*;
use kinekino_core::platform::process::{
    Deadline, Enforcement, FamilyObservation, OwnedFamily, ProcessOwnership, SpawnRequest,
};
use std::{
    fs::File,
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn request<'a>(script: &str, root: &Path) -> SpawnRequest<'a> {
    let deadline = Deadline::new(
        Instant::now(),
        Duration::from_secs(20),
        Duration::from_secs(5),
    )
    .unwrap();
    SpawnRequest {
        executable: "/bin/sh".into(),
        cwd: root.to_path_buf(),
        arguments: vec!["-c".into(), script.into()],
        environment: None,
        stdin: None,
        stdout: File::create(root.join("out")).unwrap(),
        stderr: File::create(root.join("err")).unwrap(),
        deadline,
        source: None,
        fault: None,
        sandbox: None,
    }
}
fn root(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("unix-owner-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir(&root).unwrap();
    root
}
fn wait_empty(family: &mut dyn OwnedFamily) -> FamilyObservation {
    let start = Instant::now();
    loop {
        let observed = family.poll_family().unwrap();
        if observed == FamilyObservation::Empty || start.elapsed() > Duration::from_secs(10) {
            return observed;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn capability_table_is_honest_for_this_os() {
    let caps = UnixOwnership.capabilities();
    assert_eq!(caps.family_termination, Enforcement::Advisory);
    assert!(!caps.exact_family_count);
    let expected = if cfg!(target_os = "linux") {
        Enforcement::Advisory
    } else {
        Enforcement::Unsupported
    };
    assert_eq!(caps.cleanup_on_owner_death, expected);
    if !cfg!(target_os = "linux") {
        assert_eq!(caps.sandbox_file_access, Enforcement::Unsupported);
        assert_eq!(caps.sandbox_network, Enforcement::Unsupported);
        assert_eq!(caps.sandbox_system_calls, Enforcement::Unsupported);
    } else {
        let probed = super::sandbox::capabilities();
        assert_eq!(caps.sandbox_file_access, probed.file_access);
        assert_eq!(caps.sandbox_network, probed.network);
        assert_eq!(caps.sandbox_system_calls, probed.system_calls);
    }
}

#[test]
fn sandboxed_spawn_enforces_policy_or_refuses_without_fallback() {
    use kinekino_core::platform::process::{SandboxNetwork, SandboxPolicy};
    let caps = UnixOwnership.capabilities();
    let root = root("sandbox");
    let allowed = root.join("allowed");
    let scratch = root.join("scratch");
    let forbidden = root.join("forbidden");
    std::fs::create_dir_all(&allowed).unwrap();
    std::fs::create_dir_all(&scratch).unwrap();
    std::fs::create_dir_all(&forbidden).unwrap();
    std::fs::write(allowed.join("ok.txt"), "allowed-ok").unwrap();
    std::fs::write(forbidden.join("secret.txt"), "top-secret").unwrap();

    let mut environment = std::collections::BTreeMap::new();
    environment.insert("PATH".into(), "/usr/bin:/bin".into());
    let policy = SandboxPolicy {
        read_only: vec![allowed.clone()],
        scratch: Some(scratch.clone()),
        network: SandboxNetwork::Any,
        environment,
    };

    if caps.sandbox_file_access != Enforcement::Enforced
        || caps.sandbox_system_calls != Enforcement::Enforced
    {
        let marker = scratch.join("ran");
        let mut req = request(&format!("touch '{}'", marker.display()), &allowed);
        req.sandbox = Some(policy);
        let failure = match UnixOwnership.spawn(req, None) {
            Ok(_) => panic!("an unenforced sandbox must not spawn"),
            Err(f) => f,
        };
        assert_eq!(failure.stage, "sandbox");
        assert_eq!(failure.error.kind(), std::io::ErrorKind::Unsupported);
        assert!(failure.owner.is_none());
        thread::sleep(Duration::from_millis(100));
        assert!(!marker.exists(), "the child must not have run");
    } else {
        // Kernel supports Landlock + seccomp: verify allowed read/write succeeds and
        // reading outside the policy is denied by the kernel.
        let script = format!(
            "cat '{a}' > '{s}/copied.txt' && (cat '{f}' >/dev/null 2>&1 && echo LEAKED || echo DENIED)",
            a = allowed.join("ok.txt").display(),
            s = scratch.display(),
            f = forbidden.join("secret.txt").display(),
        );
        let mut req = request(&script, &allowed);
        req.sandbox = Some(policy);
        let mut family = UnixOwnership
            .spawn(req, None)
            .map_err(|f| format!("{}: {}", f.stage, f.error))
            .unwrap();
        assert_eq!(wait_empty(family.as_mut()), FamilyObservation::Empty);
        let copied = std::fs::read_to_string(scratch.join("copied.txt")).unwrap();
        assert_eq!(copied, "allowed-ok");
        let stdout = std::fs::read_to_string(allowed.join("out")).unwrap();
        assert_eq!(
            stdout.trim(),
            "DENIED",
            "sandboxed child read forbidden file"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn terminating_the_owner_ends_descendants_in_the_group() {
    let root = root("group");
    let mut family = UnixOwnership
        .spawn(request("sleep 30 & sleep 30; wait", &root), None)
        .map_err(|failure| failure.error)
        .unwrap();
    thread::sleep(Duration::from_millis(100));
    assert!(matches!(
        family.poll_family().unwrap(),
        FamilyObservation::Active(_)
    ));
    family.terminate_owned_family().unwrap();
    assert_eq!(wait_empty(family.as_mut()), FamilyObservation::Empty);
    assert_eq!(
        family.poll_child().unwrap(),
        Some(128 + libc::SIGTERM as u32)
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn exit_code_and_probe_agree() {
    let root = root("exit");
    let mut family = UnixOwnership
        .spawn(request("exit 7", &root), None)
        .map_err(|failure| failure.error)
        .unwrap();
    let probe = family.exit_probe().unwrap();
    assert_eq!(wait_empty(family.as_mut()), FamilyObservation::Empty);
    assert_eq!(probe.poll().unwrap(), Some(7));
    assert!(family.memory_peaks().unwrap().job_peak_memory_bytes > 0);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn injected_post_create_fault_returns_the_owner_terminated() {
    let root = root("fault");
    let mut req = request("sleep 30", &root);
    req.fault = Some(kinekino_core::platform::process::FaultPoint::AfterCreate);
    let failure = UnixOwnership.spawn(req, None).err().unwrap();
    assert!(failure.termination_error.is_none());
    let mut owner = failure.owner.unwrap();
    assert_eq!(wait_empty(owner.as_mut()), FamilyObservation::Empty);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn budget_is_validated_and_read_back() {
    let budget = kinekino_core::platform::process::FamilyBudget {
        max_committed_bytes: 1 << 30,
        affinity_mask: 1,
    };
    let prepared = UnixOwnership.reserve_family(budget).unwrap();
    assert_eq!(prepared.budget(), budget);
    let zero = kinekino_core::platform::process::FamilyBudget {
        max_committed_bytes: 0,
        ..budget
    };
    assert!(UnixOwnership.reserve_family(zero).is_err());
}

#[test]
fn source_socket_pair_round_trips_and_reports_eof() {
    let made = UnixOwnership.source_pipe_pair(64).unwrap();
    assert!(!made.needs_connect);
    made.parent.verify_peer().unwrap();
    assert!(!made.parent.is_inheritable().unwrap());
    let child = made.child;
    let child_fd = {
        use std::os::fd::AsRawFd;
        child
            .as_any()
            .downcast_ref::<pipe::ChildSocket>()
            .unwrap()
            .0
            .as_raw_fd()
    };
    let mut write = made.parent.clone().write(b"ping").unwrap();
    let written = loop {
        if let Some(result) = write.poll() {
            break result.unwrap();
        }
    };
    assert_eq!(written.count, 4);
    let mut buffer = [0u8; 4];
    let count = unsafe { libc::read(child_fd, buffer.as_mut_ptr().cast(), 4) };
    assert_eq!((count, &buffer), (4, b"ping"));
    drop(child);
    let mut read = made.parent.clone().read(64).unwrap();
    let done = loop {
        if let Some(result) = read.poll() {
            break result.unwrap();
        }
        thread::sleep(Duration::from_millis(5));
    };
    assert!(done.eof);
}

#[test]
fn handle_program_runs_the_verified_file_after_its_path_is_replaced() {
    use std::os::unix::fs::PermissionsExt;
    if !crate::fs::has_handle_execution() {
        return;
    }
    let root = root("pinned");
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
    let native = |name: &str| {
        ["/bin", "/usr/bin"]
            .iter()
            .map(|dir| Path::new(dir).join(name))
            .find(|path| path.is_file())
            .unwrap()
    };
    let tool = root.join("tool");
    std::fs::copy(native("true"), &tool).unwrap();
    let verified = File::open(&tool).unwrap();
    let program = crate::fs::pinned_program(&verified, &tool).unwrap();
    let swapped = root.join("swapped");
    std::fs::copy(native("false"), &swapped).unwrap();
    std::fs::rename(&swapped, &tool).unwrap();
    let mut req = request("", &root);
    req.executable = program;
    req.arguments = Vec::new();
    let mut family = UnixOwnership
        .spawn(req, None)
        .map_err(|failure| failure.error)
        .unwrap();
    assert_eq!(wait_empty(family.as_mut()), FamilyObservation::Empty);
    // `true` exits 0; the replacement `false` would exit 1.
    assert_eq!(family.poll_child().unwrap(), Some(0));
    drop(verified);
    let _ = std::fs::remove_dir_all(root);
}
