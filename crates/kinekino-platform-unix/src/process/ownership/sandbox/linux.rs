//! Linux Landlock filesystem/network ruleset preparation and child restriction.
use super::SandboxCapabilities;
use super::seccomp::{self, SockFilter};
use kinekino_core::platform::process::{Enforcement, SandboxNetwork, SandboxPolicy};
use std::ffi::CString;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

const SYS_LANDLOCK_CREATE_RULESET: libc::c_long = 444;
const SYS_LANDLOCK_ADD_RULE: libc::c_long = 445;
const SYS_LANDLOCK_RESTRICT_SELF: libc::c_long = 446;

const LANDLOCK_CREATE_RULESET_VERSION: u32 = 1 << 0;
const LANDLOCK_RULE_PATH_BENEATH: u32 = 1;

const FS_EXECUTE: u64 = 1 << 0;
const FS_WRITE_FILE: u64 = 1 << 1;
const FS_READ_FILE: u64 = 1 << 2;
const FS_READ_DIR: u64 = 1 << 3;
const FS_REMOVE_DIR: u64 = 1 << 4;
const FS_REMOVE_FILE: u64 = 1 << 5;
const FS_MAKE_DIR: u64 = 1 << 7;
const FS_MAKE_REG: u64 = 1 << 8;
const FS_MAKE_SOCK: u64 = 1 << 9;
const FS_MAKE_FIFO: u64 = 1 << 10;
const FS_MAKE_SYM: u64 = 1 << 12;
const FS_TRUNCATE: u64 = 1 << 14;

const NET_BIND_TCP: u64 = 1 << 0;
const NET_CONNECT_TCP: u64 = 1 << 1;

const SYSTEM_READ_ONLY_PATHS: [&str; 10] = [
    "/usr",
    "/lib",
    "/lib64",
    "/bin",
    "/sbin",
    "/etc/ld.so.cache",
    "/etc/ld.so.conf",
    "/etc/ld.so.conf.d",
    "/proc/self",
    "/dev/null",
];

const NETWORK_READ_ONLY_PATHS: [&str; 4] = [
    "/etc/resolv.conf",
    "/etc/hosts",
    "/etc/ssl",
    "/etc/ca-certificates",
];

#[repr(C)]
struct LandlockRulesetAttr {
    handled_access_fs: u64,
    handled_access_net: u64,
}

#[repr(C, packed)]
struct LandlockPathBeneathAttr {
    allowed_access: u64,
    parent_fd: i32,
}

pub struct PreparedSandbox {
    ruleset_fd: OwnedFd,
    filter: Vec<SockFilter>,
}

impl PreparedSandbox {
    pub fn ruleset_fd(&self) -> RawFd {
        self.ruleset_fd.as_raw_fd()
    }
    pub fn filter_ptr(&self) -> *const SockFilter {
        self.filter.as_ptr()
    }
    pub fn filter_len(&self) -> u16 {
        self.filter.len() as u16
    }
}

fn landlock_abi() -> Option<u32> {
    // SAFETY: querying the Landlock ABI version with NULL attr and size 0 is read-only.
    let abi = unsafe {
        libc::syscall(
            SYS_LANDLOCK_CREATE_RULESET,
            std::ptr::null::<u8>(),
            0usize,
            LANDLOCK_CREATE_RULESET_VERSION,
        )
    };
    (abi >= 1).then_some(abi as u32)
}

pub fn capabilities() -> SandboxCapabilities {
    let abi = landlock_abi();
    SandboxCapabilities {
        file_access: if abi.is_some() {
            Enforcement::Enforced
        } else {
            Enforcement::Unsupported
        },
        network: if abi.is_some_and(|v| v >= 4) {
            Enforcement::Enforced
        } else {
            Enforcement::Unsupported
        },
        system_calls: if seccomp::supported() {
            Enforcement::Enforced
        } else {
            Enforcement::Unsupported
        },
    }
}

fn handled_fs_rights(abi: u32) -> u64 {
    let mut rights = FS_EXECUTE
        | FS_WRITE_FILE
        | FS_READ_FILE
        | FS_READ_DIR
        | FS_REMOVE_DIR
        | FS_REMOVE_FILE
        | FS_MAKE_DIR
        | FS_MAKE_REG
        | FS_MAKE_SOCK
        | FS_MAKE_FIFO
        | FS_MAKE_SYM;
    if abi >= 3 {
        rights |= FS_TRUNCATE;
    }
    rights
}

fn add_path_rule(
    ruleset_fd: RawFd,
    path: &Path,
    dir_rights: u64,
    file_rights: u64,
) -> io::Result<()> {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let allowed_access = if meta.is_dir() {
        dir_rights
    } else {
        file_rights
    };
    let cpath = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL"))?;
    // SAFETY: opening a path with O_PATH | O_CLOEXEC for landlock_add_rule.
    let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_PATH | libc::O_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: fd is a freshly opened descriptor owned here.
    let owned = unsafe { OwnedFd::from_raw_fd(fd) };
    let attr = LandlockPathBeneathAttr {
        allowed_access,
        parent_fd: owned.as_raw_fd(),
    };
    // SAFETY: attr points to a valid packed LandlockPathBeneathAttr for this syscall.
    let rc = unsafe {
        libc::syscall(
            SYS_LANDLOCK_ADD_RULE,
            ruleset_fd,
            LANDLOCK_RULE_PATH_BENEATH,
            &attr as *const LandlockPathBeneathAttr,
            0u32,
        )
    };
    if rc < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn prepare(policy: &SandboxPolicy) -> io::Result<PreparedSandbox> {
    let abi = landlock_abi()
        .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "landlock unavailable"))?;
    let handled_fs = handled_fs_rights(abi);
    let handled_net = if policy.network == SandboxNetwork::None && abi >= 4 {
        NET_BIND_TCP | NET_CONNECT_TCP
    } else {
        0
    };
    let attr = LandlockRulesetAttr {
        handled_access_fs: handled_fs,
        handled_access_net: handled_net,
    };
    let attr_size = if abi >= 4 {
        size_of::<LandlockRulesetAttr>()
    } else {
        size_of::<u64>()
    };
    // SAFETY: attr is valid for attr_size bytes; returns a new CLOEXEC ruleset FD.
    let fd = unsafe {
        libc::syscall(
            SYS_LANDLOCK_CREATE_RULESET,
            &attr as *const LandlockRulesetAttr,
            attr_size,
            0u32,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: fd is a freshly created Landlock ruleset descriptor.
    let ruleset_fd = unsafe { OwnedFd::from_raw_fd(fd as RawFd) };
    let ro_dir = FS_EXECUTE | FS_READ_FILE | FS_READ_DIR;
    let ro_file = FS_EXECUTE | FS_READ_FILE;
    for sys_path in SYSTEM_READ_ONLY_PATHS {
        add_path_rule(ruleset_fd.as_raw_fd(), Path::new(sys_path), ro_dir, ro_file)?;
    }
    if policy.network == SandboxNetwork::Any {
        for net_path in NETWORK_READ_ONLY_PATHS {
            add_path_rule(ruleset_fd.as_raw_fd(), Path::new(net_path), ro_dir, ro_file)?;
        }
    }
    for path in &policy.read_only {
        add_path_rule(ruleset_fd.as_raw_fd(), path, ro_dir, ro_file)?;
    }
    if let Some(scratch) = &policy.scratch {
        let rw_file = if abi >= 3 {
            FS_EXECUTE | FS_READ_FILE | FS_WRITE_FILE | FS_TRUNCATE
        } else {
            FS_EXECUTE | FS_READ_FILE | FS_WRITE_FILE
        };
        add_path_rule(ruleset_fd.as_raw_fd(), scratch, handled_fs, rw_file)?;
    }
    let filter = seccomp::build_filter()?;
    Ok(PreparedSandbox { ruleset_fd, filter })
}

/// Applies Landlock and seccomp inside `pre_exec`. Uses only async-signal-safe syscalls.
///
/// # Safety
/// `filter_ptr` must point to `filter_len` valid `SockFilter` entries that outlive this call.
pub unsafe fn apply_in_child(
    ruleset_fd: RawFd,
    filter_ptr: *const SockFilter,
    filter_len: u16,
) -> io::Result<()> {
    if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } < 0 {
        return Err(io::Error::last_os_error());
    }
    if unsafe { libc::syscall(SYS_LANDLOCK_RESTRICT_SELF, ruleset_fd, 0u32) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: caller guarantees filter_ptr/filter_len validity.
    unsafe { seccomp::apply(filter_ptr, filter_len) }
}
