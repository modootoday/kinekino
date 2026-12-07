//! Windows runtime-module observation, System32 discovery, and PE header validation.
use kinekino_core::platform::runtime_modules::{ModuleSnapshot, ObservedModule, RuntimeModules};
use std::{ffi::c_void, io, path::PathBuf};

#[repr(C)]
struct OsVersion {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    service_pack: [u16; 128],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "GetCurrentProcess"]
    fn current_process() -> *mut c_void;
    #[link_name = "K32EnumProcessModules"]
    fn enum_modules(
        process: *mut c_void,
        modules: *mut *mut c_void,
        bytes: u32,
        needed: *mut u32,
    ) -> i32;
    #[link_name = "GetModuleHandleW"]
    fn main_module(name: *const u16) -> *mut c_void;
    #[link_name = "GetModuleFileNameW"]
    fn module_path(module: *mut c_void, buffer: *mut u16, size: u32) -> u32;
    #[link_name = "GetModuleHandleExW"]
    fn retain_module(flags: u32, name: *const u16, module: *mut *mut c_void) -> i32;
    #[link_name = "FreeLibrary"]
    fn free_library(module: *mut c_void) -> i32;
    #[link_name = "GetSystemDirectoryW"]
    fn system_directory(buffer: *mut u16, size: u32) -> u32;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    #[link_name = "RtlGetVersion"]
    fn os_version(version: *mut OsVersion) -> i32;
}

/// Windows runtime-module adapter.
pub struct WindowsRuntimeModules;
/// Process-wide adapter instance.
pub static RUNTIME_MODULES: WindowsRuntimeModules = WindowsRuntimeModules;

struct ModuleReference {
    handle: *mut c_void,
    owned: bool,
}

impl Drop for ModuleReference {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: `self.handle` was retained via `GetModuleHandleExW` (flag 4) and is released once.
            unsafe {
                free_library(self.handle);
            }
        }
    }
}

impl RuntimeModules for WindowsRuntimeModules {
    fn check_os_baseline(&self, minimum_build: u32) -> io::Result<()> {
        if minimum_build == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Minimum OS build must be non-zero",
            ));
        }
        let mut version = OsVersion {
            size: std::mem::size_of::<OsVersion>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            service_pack: [0; 128],
        };
        // SAFETY: `version.size` is initialized to the struct size per `RtlGetVersion` contract.
        if unsafe { os_version(&mut version) } != 0 {
            return Err(io::Error::other(
                "Original Windows version observation failed",
            ));
        }
        if version.major != 10 || version.build < minimum_build {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Windows build is outside the independently configured native baseline",
            ));
        }
        Ok(())
    }

    fn system_library_roots(&self) -> io::Result<Vec<PathBuf>> {
        let mut buffer = vec![0u16; 32768];
        // SAFETY: valid writable UTF-16 buffer with matching length.
        let count = unsafe { system_directory(buffer.as_mut_ptr(), buffer.len() as u32) };
        if count == 0 {
            return Err(io::Error::last_os_error());
        }
        if count as usize >= buffer.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "System directory path truncated",
            ));
        }
        let path = String::from_utf16(&buffer[..count as usize]).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "System directory is not Unicode",
            )
        })?;
        Ok(vec![std::fs::canonicalize(path)?])
    }

    fn snapshot_loaded_modules(&self) -> io::Result<ModuleSnapshot> {
        let mut raw = vec![std::ptr::null_mut(); 512];
        let mut needed = 0u32;
        let bytes = (raw.len() * std::mem::size_of::<*mut c_void>()) as u32;
        // SAFETY: current process pseudo-handle with valid out-buffer and size.
        if unsafe { enum_modules(current_process(), raw.as_mut_ptr(), bytes, &mut needed) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if needed > bytes || !(needed as usize).is_multiple_of(std::mem::size_of::<*mut c_void>()) {
            return Err(io::Error::new(
                io::ErrorKind::OutOfMemory,
                "Actual module snapshot exceeds bound",
            ));
        }
        raw.truncate(needed as usize / std::mem::size_of::<*mut c_void>());
        // SAFETY: null requests the main executable module handle without incrementing refcount.
        let main = unsafe { main_module(std::ptr::null()) };
        if main.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut observed = Vec::with_capacity(raw.len());
        let mut references = Vec::with_capacity(raw.len());
        for module in raw {
            let mut retained = module;
            if module != main {
                // Retain the currently mapped module by address BEFORE reading its
                // path; never interpret a stale snapshot path as a held identity.
                // SAFETY: `GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS` (4) accepts a module address.
                if unsafe { retain_module(4, module.cast::<u16>(), &mut retained) } == 0 {
                    return Err(io::Error::last_os_error());
                }
                if retained != module {
                    let _release = ModuleReference {
                        handle: retained,
                        owned: true,
                    };
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Module identity changed during snapshot",
                    ));
                }
            }
            let reference = ModuleReference {
                handle: retained,
                owned: module != main,
            };
            let mut buffer = vec![0u16; 32768];
            // SAFETY: `retained` is held live by `reference` while reading its path.
            let count = unsafe { module_path(retained, buffer.as_mut_ptr(), buffer.len() as u32) };
            if count == 0 {
                return Err(io::Error::last_os_error());
            }
            if count as usize >= buffer.len() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Actual module path truncated",
                ));
            }
            let path = String::from_utf16(&buffer[..count as usize]).map_err(|_| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Actual module path is not Unicode",
                )
            })?;
            references.push(reference);
            observed.push(ObservedModule {
                path: PathBuf::from(path),
                is_main: module == main,
            });
        }
        Ok(ModuleSnapshot::new(observed, references))
    }

    fn validate_native_binary_header(&self, bytes: &[u8]) -> io::Result<()> {
        let offset = bytes
            .get(60..64)
            .and_then(|n| <[u8; 4]>::try_from(n).ok())
            .map(u32::from_le_bytes)
            .map(|n| n as usize)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "Native PE header missing")
            })?;
        let end = offset.checked_add(6).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Native PE offset overflow")
        })?;
        if bytes.get(..2) != Some(b"MZ".as_slice())
            || bytes.get(offset..end) != Some(b"PE\0\0\x64\x86".as_slice())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Native artifact is not the pinned x64 PE",
            ));
        }
        Ok(())
    }

    fn module_names_equal(&self, left: &str, right: &str) -> bool {
        left.eq_ignore_ascii_case(right)
    }
}
