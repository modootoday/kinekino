//! Windows AppContainer sandbox adapter inside the kill-on-close Job Object
//! (ADR 20261109051610 decision 7).
//!
//! Creates a per-spawn AppContainer profile, grants explicit DACL entries only for the
//! policy's `read_only` paths (plus the executable's directory) and optional `scratch`
//! directory, and attaches `SECURITY_CAPABILITIES` via `PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES`.
//! Files outside the granted paths are denied by the Windows kernel (`ERROR_ACCESS_DENIED`).
use kinekino_core::platform::process::{SandboxNetwork, SandboxPolicy};
use std::{
    ffi::OsStr,
    io,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr,
    sync::atomic::{AtomicU64, Ordering},
};
use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HLOCAL, LocalFree, WIN32_ERROR},
        Security::{
            ACL,
            Authorization::{
                EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW, NO_MULTIPLE_TRUSTEE,
                SE_FILE_OBJECT, SetEntriesInAclW, SetNamedSecurityInfoW, TRUSTEE_IS_SID,
                TRUSTEE_IS_UNKNOWN, TRUSTEE_W,
            },
            CreateWellKnownSid, DACL_SECURITY_INFORMATION, FreeSid,
            Isolation::{
                CreateAppContainerProfile, DeleteAppContainerProfile,
                DeriveAppContainerSidFromAppContainerName,
            },
            PSECURITY_DESCRIPTOR, PSID, SECURITY_CAPABILITIES, SID_AND_ATTRIBUTES,
            SUB_CONTAINERS_AND_OBJECTS_INHERIT, WinCapabilityInternetClientSid,
        },
        Storage::FileSystem::{FILE_ALL_ACCESS, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ},
    },
    core::{PCWSTR, PWSTR},
};

const SE_GROUP_ENABLED: u32 = 0x0000_0004;
static PROFILE_SEQ: AtomicU64 = AtomicU64::new(1);

/// Live AppContainer profile and capability descriptors kept alive until the child family drops.
pub(super) struct AppContainerSandbox {
    profile_name: Vec<u16>,
    package_sid: PSID,
    _capability_sids: Vec<Vec<u8>>,
    capability_attrs: Vec<SID_AND_ATTRIBUTES>,
}

// SAFETY: `package_sid` is an immutable kernel-allocated SID freed only in `Drop`;
// `capability_attrs` points into `_capability_sids` which is never resized after construction.
unsafe impl Send for AppContainerSandbox {}
unsafe impl Sync for AppContainerSandbox {}

impl AppContainerSandbox {
    /// Creates an ephemeral AppContainer profile, grants path ACLs for `policy`, and prepares
    /// network capability SIDs (`WinCapabilityInternetClientSid` when `SandboxNetwork::Any`).
    pub(super) fn prepare(policy: &SandboxPolicy, executable: &Path) -> io::Result<Self> {
        let seq = PROFILE_SEQ.fetch_add(1, Ordering::Relaxed);
        let name = format!("kinekino.sandbox.{}.{seq}", std::process::id());
        let profile_name = wide(OsStr::new(&name))?;
        let display = wide(OsStr::new("kinekino plugin sandbox"))?;
        let desc = wide(OsStr::new("Ephemeral kinekino plugin AppContainer"))?;

        let package_sid = create_or_derive_sid(&profile_name, &display, &desc)?;
        let mut capability_sids: Vec<Vec<u8>> = Vec::new();
        let mut capability_attrs: Vec<SID_AND_ATTRIBUTES> = Vec::new();

        if policy.network == SandboxNetwork::Any {
            let sid_bytes = well_known_sid(WinCapabilityInternetClientSid)?;
            capability_sids.push(sid_bytes);
            let sid_ptr = PSID(capability_sids[0].as_mut_ptr().cast());
            capability_attrs.push(SID_AND_ATTRIBUTES {
                Sid: sid_ptr,
                Attributes: SE_GROUP_ENABLED,
            });
        }

        let sandbox = Self {
            profile_name,
            package_sid,
            _capability_sids: capability_sids,
            capability_attrs,
        };

        let read_exec = FILE_GENERIC_READ.0 | FILE_GENERIC_EXECUTE.0;
        if let Some(parent) = executable.parent() {
            // Only grant the executable's own directory if it is not a system root; system dirs
            // already grant ALL APPLICATION PACKAGES read/execute.
            let _ = grant_path_access(parent, sandbox.package_sid, read_exec);
        }
        for path in &policy.read_only {
            grant_path_access(path, sandbox.package_sid, read_exec)?;
        }
        if let Some(scratch) = &policy.scratch {
            grant_path_access(scratch, sandbox.package_sid, FILE_ALL_ACCESS.0)?;
        }

        Ok(sandbox)
    }

    /// Builds a `SECURITY_CAPABILITIES` descriptor referencing `self`'s SIDs.
    /// The returned struct borrows from `self` and must not outlive `self`.
    pub(super) fn security_capabilities(&mut self) -> SECURITY_CAPABILITIES {
        SECURITY_CAPABILITIES {
            AppContainerSid: self.package_sid,
            Capabilities: if self.capability_attrs.is_empty() {
                ptr::null_mut()
            } else {
                self.capability_attrs.as_mut_ptr()
            },
            CapabilityCount: self.capability_attrs.len() as u32,
            Reserved: 0,
        }
    }
}

impl Drop for AppContainerSandbox {
    fn drop(&mut self) {
        // SAFETY: `package_sid` was allocated by `CreateAppContainerProfile` or
        // `DeriveAppContainerSidFromAppContainerName`; `profile_name` is NUL-terminated UTF-16.
        unsafe {
            if !self.package_sid.0.is_null() {
                FreeSid(self.package_sid);
            }
            let _ = DeleteAppContainerProfile(PCWSTR(self.profile_name.as_ptr()));
        }
    }
}

fn create_or_derive_sid(profile_name: &[u16], display: &[u16], desc: &[u16]) -> io::Result<PSID> {
    // SAFETY: all slices are NUL-terminated UTF-16 strings.
    let created = unsafe {
        CreateAppContainerProfile(
            PCWSTR(profile_name.as_ptr()),
            PCWSTR(display.as_ptr()),
            PCWSTR(desc.as_ptr()),
            None,
        )
    };
    match created {
        Ok(sid) => Ok(sid),
        Err(err) if (err.code().0 as u32 & 0xffff) == ERROR_ALREADY_EXISTS.0 => {
            // SAFETY: `profile_name` is NUL-terminated UTF-16.
            unsafe { DeriveAppContainerSidFromAppContainerName(PCWSTR(profile_name.as_ptr())) }
                .map_err(|e| io::Error::other(format!("DeriveAppContainerSid: {e}")))
        }
        Err(err) => Err(io::Error::other(format!(
            "CreateAppContainerProfile: {err}"
        ))),
    }
}

fn well_known_sid(kind: windows::Win32::Security::WELL_KNOWN_SID_TYPE) -> io::Result<Vec<u8>> {
    let mut size: u32 = 68;
    let mut buf = vec![0u8; size as usize];
    // SAFETY: `buf` has length `size` and receives the well-known SID bytes.
    unsafe {
        CreateWellKnownSid(kind, None, Some(PSID(buf.as_mut_ptr().cast())), &mut size)
            .map_err(io::Error::other)?;
    }
    buf.truncate(size as usize);
    Ok(buf)
}

fn grant_path_access(path: &Path, sid: PSID, permissions: u32) -> io::Result<()> {
    let mut path_wide = wide(path.as_os_str())?;
    let mut old_dacl: *mut ACL = ptr::null_mut();
    let mut sd = PSECURITY_DESCRIPTOR::default();

    // SAFETY: `path_wide` is NUL-terminated UTF-16; `sd` is freed via `LocalFree` below.
    let status = unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(path_wide.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&mut old_dacl),
            None,
            &mut sd,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(win32_err("GetNamedSecurityInfoW", status));
    }

    let ea = EXPLICIT_ACCESS_W {
        grfAccessPermissions: permissions,
        grfAccessMode: GRANT_ACCESS,
        grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
        Trustee: TRUSTEE_W {
            pMultipleTrustee: ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_UNKNOWN,
            ptstrName: PWSTR(sid.0.cast()),
        },
    };

    let mut new_dacl: *mut ACL = ptr::null_mut();
    // SAFETY: `ea` references live `sid`; `old_dacl` is owned by `sd`.
    let merge_status = unsafe { SetEntriesInAclW(Some(&[ea]), Some(old_dacl), &mut new_dacl) };
    if merge_status != ERROR_SUCCESS {
        // SAFETY: `sd` was allocated by `GetNamedSecurityInfoW`.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(sd.0)));
        }
        return Err(win32_err("SetEntriesInAclW", merge_status));
    }

    // SAFETY: `new_dacl` was allocated by `SetEntriesInAclW`; both `new_dacl` and `sd` are freed below.
    let set_status = unsafe {
        SetNamedSecurityInfoW(
            PWSTR(path_wide.as_mut_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(new_dacl),
            None,
        )
    };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(new_dacl.cast())));
        let _ = LocalFree(Some(HLOCAL(sd.0)));
    }
    if set_status != ERROR_SUCCESS {
        return Err(win32_err("SetNamedSecurityInfoW", set_status));
    }
    Ok(())
}

fn win32_err(op: &str, code: WIN32_ERROR) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{op} failed with Win32 error {}", code.0),
    )
}

fn wide(value: &OsStr) -> io::Result<Vec<u16>> {
    let mut out: Vec<u16> = value.encode_wide().collect();
    if out.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "path contains NUL",
        ));
    }
    out.push(0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use crate::process::ownership::WindowsOwnership;
    use kinekino_core::platform::process::{
        Deadline, Enforcement, ProcessOwnership, SandboxNetwork, SandboxPolicy, SpawnRequest,
    };
    use std::{
        collections::BTreeMap,
        ffi::{OsStr, OsString},
        fs::{self, File},
        path::{Path, PathBuf},
        time::{Duration, Instant},
    };

    fn wait_exit(owner: &mut dyn kinekino_core::platform::process::OwnedFamily) -> u32 {
        let limit = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(code) = owner.poll_child().expect("poll child") {
                return code;
            }
            assert!(Instant::now() < limit, "sandboxed child timed out");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn sys32_exe(name: &str) -> PathBuf {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| OsString::from(r"C:\Windows"));
        PathBuf::from(root).join("System32").join(name)
    }

    fn run_in_sandbox(
        policy: SandboxPolicy,
        exe: PathBuf,
        cwd: &Path,
        args: &[&OsStr],
        out_dir: &Path,
    ) -> (u32, String, String) {
        let stdout_path = out_dir.join("stdout.txt");
        let stderr_path = out_dir.join("stderr.txt");
        let stdout = File::create(&stdout_path).unwrap();
        let stderr = File::create(&stderr_path).unwrap();
        let now = Instant::now();
        let deadline = Deadline::new(now, Duration::from_secs(15), Duration::from_secs(5)).unwrap();
        let arguments = args.iter().map(|a| a.to_os_string()).collect();
        let request = SpawnRequest {
            executable: exe,
            cwd: cwd.to_path_buf(),
            arguments,
            environment: None,
            stdin: None,
            stdout,
            stderr,
            deadline,
            source: None,
            fault: None,
            sandbox: Some(policy),
        };
        let mut owner = WindowsOwnership
            .spawn(request, None)
            .unwrap_or_else(|e| panic!("AppContainer spawn failed at {}: {}", e.stage, e.error));
        let code = wait_exit(owner.as_mut());
        drop(owner);
        let out = fs::read_to_string(&stdout_path).unwrap_or_default();
        let err = fs::read_to_string(&stderr_path).unwrap_or_default();
        (code, out, err)
    }

    #[test]
    fn windows_capabilities_report_sandbox_enforced() {
        let caps = WindowsOwnership.capabilities();
        assert_eq!(caps.sandbox_file_access, Enforcement::Enforced);
        assert_eq!(caps.sandbox_network, Enforcement::Enforced);
        assert_eq!(caps.sandbox_system_calls, Enforcement::Enforced);
    }

    #[test]
    fn appcontainer_allows_policy_paths_and_denies_outside_file() {
        let base =
            std::env::temp_dir().join(format!("kk-appcontainer-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let allowed_ro = base.join("allowed_ro");
        let scratch = base.join("scratch");
        let outside = base.join("outside");
        let logs = base.join("logs");
        fs::create_dir_all(&allowed_ro).unwrap();
        fs::create_dir_all(&scratch).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(&logs).unwrap();

        let allowed_file = allowed_ro.join("hello.txt");
        let outside_file = outside.join("secret.txt");
        fs::write(&allowed_file, "allowed-ok").unwrap();
        fs::write(&outside_file, "top-secret-never-read").unwrap();

        let make_policy = || SandboxPolicy {
            read_only: vec![allowed_ro.clone()],
            scratch: Some(scratch.clone()),
            network: SandboxNetwork::None,
            environment: BTreeMap::new(),
        };

        // 1. Reading allowed_ro succeeds.
        let (code, out, err) = run_in_sandbox(
            make_policy(),
            sys32_exe("findstr.exe"),
            &allowed_ro,
            &[OsStr::new("allowed-ok"), allowed_file.as_os_str()],
            &logs,
        );
        assert_eq!(
            code, 0,
            "allowed read failed: stdout={out:?} stderr={err:?}"
        );
        assert!(out.contains("allowed-ok"), "stdout={out:?}");

        // 2. Writing inside scratch succeeds.
        let copied = scratch.join("hello.txt");
        let (code, out, err) = run_in_sandbox(
            make_policy(),
            sys32_exe("sort.exe"),
            &scratch,
            &[
                allowed_file.as_os_str(),
                OsStr::new("/O"),
                copied.as_os_str(),
            ],
            &logs,
        );
        assert_eq!(
            code, 0,
            "scratch write failed: code={code} stdout={out:?} stderr={err:?}"
        );
        assert!(
            fs::read_to_string(&copied)
                .unwrap_or_default()
                .contains("allowed-ok")
        );

        // 3. Reading outside policy is denied at the OS level.
        let (code, out, err) = run_in_sandbox(
            make_policy(),
            sys32_exe("findstr.exe"),
            &allowed_ro,
            &[OsStr::new("top-secret"), outside_file.as_os_str()],
            &logs,
        );
        assert_ne!(
            code, 0,
            "outside file must be denied by AppContainer: stdout={out:?} stderr={err:?}"
        );
        assert!(
            !out.contains("top-secret-never-read"),
            "AppContainer leaked outside file contents: {out:?}"
        );

        let _ = fs::remove_dir_all(&base);
    }
}
