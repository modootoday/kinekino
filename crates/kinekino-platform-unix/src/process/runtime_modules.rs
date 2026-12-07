//! Unix runtime-module observation, library root discovery, and ELF64 header validation.
use kinekino_core::platform::runtime_modules::{ModuleSnapshot, RuntimeModules};
use std::{io, path::PathBuf};

/// Unix runtime-module adapter.
pub struct UnixRuntimeModules;
/// Process-wide adapter instance.
pub static RUNTIME_MODULES: UnixRuntimeModules = UnixRuntimeModules;

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use kinekino_core::platform::runtime_modules::ObservedModule;
    use std::collections::BTreeSet;
    use std::ffi::CStr;
    use std::path::Path;

    const SYSTEM_ROOT_CANDIDATES: &[&str] = &[
        "/lib",
        "/lib64",
        "/usr/lib",
        "/usr/lib64",
        "/usr/lib/x86_64-linux-gnu",
        "/lib/x86_64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
        "/lib/aarch64-linux-gnu",
    ];

    fn parse_kernel_version(release: &str) -> io::Result<u32> {
        let mut parts = release.split('.');
        let major: u32 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Unrecognized uname major")
        })?;
        let minor_raw = parts.next().unwrap_or("0");
        let minor_digits: String = minor_raw
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        let minor: u32 = minor_digits.parse().unwrap_or(0);
        Ok((major << 16) | minor.min(0xFFFF))
    }

    pub(super) fn check_os_baseline(minimum_build: u32) -> io::Result<()> {
        // SAFETY: zeroed `utsname` is valid for `libc::uname` output.
        let mut uts: libc::utsname = unsafe { std::mem::zeroed() };
        // SAFETY: `uts` is a valid writable `libc::utsname` buffer.
        if unsafe { libc::uname(&mut uts) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `uname` NUL-terminates `release` on success.
        let release = unsafe { CStr::from_ptr(uts.release.as_ptr()) }
            .to_str()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "uname release not UTF-8"))?;
        let actual = parse_kernel_version(release)?;
        if actual < minimum_build {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Linux kernel version is outside the configured native baseline",
            ));
        }
        Ok(())
    }

    pub(super) fn system_library_roots() -> io::Result<Vec<PathBuf>> {
        let mut roots = Vec::new();
        for candidate in SYSTEM_ROOT_CANDIDATES {
            if let Ok(canon) = std::fs::canonicalize(candidate)
                && canon.is_dir()
                && !roots.contains(&canon)
            {
                roots.push(canon);
            }
        }
        if roots.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "No canonical system library root observed",
            ));
        }
        Ok(roots)
    }

    fn maps_pathname(line: &str) -> Option<&str> {
        let mut rest = line.trim_start();
        for _ in 0..5 {
            let end = rest.find(char::is_whitespace)?;
            rest = rest[end..].trim_start();
        }
        if rest.is_empty() { None } else { Some(rest) }
    }

    pub(super) fn snapshot_loaded_modules() -> io::Result<ModuleSnapshot> {
        let main = std::fs::canonicalize("/proc/self/exe")?;
        let maps = std::fs::read_to_string("/proc/self/maps")?;
        let mut seen = BTreeSet::new();
        let mut modules = Vec::new();
        let mut main_seen = false;
        for line in maps.lines() {
            let Some(pathname) = maps_pathname(line) else {
                continue;
            };
            if !pathname.starts_with('/') {
                continue;
            }
            if pathname.ends_with(" (deleted)") {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Mapped native module was deleted on disk",
                ));
            }
            let Ok(canonical) = std::fs::canonicalize(Path::new(pathname)) else {
                continue;
            };
            if !canonical.is_file() || !seen.insert(canonical.clone()) {
                continue;
            }
            let is_main = canonical == main;
            if is_main {
                main_seen = true;
            }
            modules.push(ObservedModule {
                path: canonical,
                is_main,
            });
        }
        if !main_seen {
            modules.insert(
                0,
                ObservedModule {
                    path: main,
                    is_main: true,
                },
            );
        }
        Ok(ModuleSnapshot::new(modules, ()))
    }

    pub(super) fn validate_native_binary_header(bytes: &[u8]) -> io::Result<()> {
        if bytes.len() < 20
            || bytes.get(..4) != Some(b"\x7fELF".as_slice())
            || bytes.get(4) != Some(&2)
            || bytes.get(5) != Some(&1)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Native artifact is not an ELF64 little-endian binary",
            ));
        }
        let e_type = u16::from_le_bytes([bytes[16], bytes[17]]);
        if e_type != 2 && e_type != 3 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Native ELF artifact is neither ET_EXEC nor ET_DYN",
            ));
        }
        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
fn unsupported() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "Runtime module observation is only implemented on Linux",
    )
}

impl RuntimeModules for UnixRuntimeModules {
    fn check_os_baseline(&self, minimum_build: u32) -> io::Result<()> {
        if minimum_build == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Minimum OS build must be non-zero",
            ));
        }
        #[cfg(target_os = "linux")]
        {
            linux::check_os_baseline(minimum_build)
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(unsupported())
        }
    }

    fn system_library_roots(&self) -> io::Result<Vec<PathBuf>> {
        #[cfg(target_os = "linux")]
        {
            linux::system_library_roots()
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(unsupported())
        }
    }

    fn snapshot_loaded_modules(&self) -> io::Result<ModuleSnapshot> {
        #[cfg(target_os = "linux")]
        {
            linux::snapshot_loaded_modules()
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(unsupported())
        }
    }

    fn validate_native_binary_header(&self, bytes: &[u8]) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            linux::validate_native_binary_header(bytes)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = bytes;
            Err(unsupported())
        }
    }

    fn module_names_equal(&self, left: &str, right: &str) -> bool {
        left == right
    }
}
