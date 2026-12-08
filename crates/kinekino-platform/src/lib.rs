//! Platform facade: the only place that selects an OS adapter with `cfg`.
pub use kinekino_core::platform::{
    CloseFailure, FileIdentity, FileIdentity128, OpenFlags, OsFamily, PlatformHost, ShareMode,
};

#[cfg(not(windows))]
use kinekino_platform_unix as adapter;
#[cfg(windows)]
use kinekino_platform_windows as adapter;

/// Returns the adapter for the OS this binary was built for.
pub fn current() -> impl PlatformHost {
    HOST
}

#[cfg(windows)]
const HOST: adapter::WindowsHost = adapter::WindowsHost;
#[cfg(not(windows))]
const HOST: adapter::UnixHost = adapter::UnixHost;
#[cfg(windows)]
static PROCESS: adapter::process::ownership::WindowsOwnership =
    adapter::process::ownership::WindowsOwnership;
#[cfg(not(windows))]
static PROCESS: adapter::process::ownership::UnixOwnership =
    adapter::process::ownership::UnixOwnership;

#[cfg(windows)]
static IPC: adapter::ipc::WindowsIpc = adapter::ipc::WindowsIpc;
#[cfg(not(windows))]
static IPC: adapter::ipc::UnixIpc = adapter::ipc::UnixIpc { runtime_dir: None };
#[cfg(windows)]
static WINDOW: adapter::window::WindowsWindows = adapter::window::WindowsWindows;
// X11 adapter pending (ADR 0009); Unix reports `has_native_desktop_window() == false`.
#[cfg(not(windows))]
static WINDOW: kinekino_core::platform::window::UnsupportedWindows =
    kinekino_core::platform::window::UnsupportedWindows;

/// File-open policy port.
pub mod fs {
    pub use super::adapter::fs::{
        apply_open_flags, apply_share_mode, file_identity, is_reparse_point, is_sharing_violation,
        open_reserved_read, pinned_program, symlink_dir, symlink_file,
    };
}

/// Child-process policy port.
pub mod process {
    pub use super::adapter::process::hide_console_window;
}

/// Raw-handle ownership port.
pub mod io {
    pub use super::adapter::io::close_original;
}

/// Session port: target platform detection and the credential store.
pub mod session {
    pub use super::adapter::session::{SessionCredentialStore, target};
}

/// OS credential adapters beyond the in-process session store.
pub mod credential {
    #[cfg(windows)]
    pub use super::adapter::credential::WindowsCredentialStore;
    #[cfg(all(not(windows), target_os = "linux"))]
    pub use super::adapter::secret_service::SecretServiceCredentialStore;
    use kinekino_core::port::PortResult;
    use kinekino_core::port::credential::CredentialStore;

    /// Opens this build's OS credential store. `Unavailable` when the store cannot be
    /// reached (no unlocked Secret Service collection or unavailable Windows Credential Manager)
    /// or this OS has no adapter yet.
    pub fn open_os_store() -> PortResult<Box<dyn CredentialStore>> {
        #[cfg(all(not(windows), target_os = "linux"))]
        {
            SecretServiceCredentialStore::try_open()
                .map(|s| Box::new(s) as Box<dyn CredentialStore>)
        }
        #[cfg(windows)]
        {
            WindowsCredentialStore::try_open().map(|s| Box::new(s) as Box<dyn CredentialStore>)
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            Err(kinekino_core::port::PortError::new(
                kinekino_core::port::ErrorCode::Unavailable,
                "no OS credential store adapter for this platform",
            ))
        }
    }
}

/// [`kinekino_core::platform::OsPolicy`] backed by this build's OS adapter.
#[derive(Debug, Default, Clone, Copy)]
pub struct CurrentOs;

impl kinekino_core::platform::OsPolicy for CurrentOs {
    fn apply_share_mode(&self, options: &mut std::fs::OpenOptions, mode: ShareMode) {
        adapter::fs::apply_share_mode(options, mode);
    }
    fn apply_open_flags(&self, options: &mut std::fs::OpenOptions, flags: OpenFlags) {
        adapter::fs::apply_open_flags(options, flags);
    }
    fn open_reserved_read(&self, path: &std::path::Path) -> std::io::Result<std::fs::File> {
        adapter::fs::open_reserved_read(path)
    }
    fn is_reparse_point(&self, metadata: &std::fs::Metadata) -> bool {
        adapter::fs::is_reparse_point(metadata)
    }
    fn is_sharing_violation(&self, error: &std::io::Error) -> bool {
        adapter::fs::is_sharing_violation(error)
    }
    fn file_identity(&self, file: &std::fs::File) -> std::io::Result<FileIdentity> {
        adapter::fs::file_identity(file)
    }
    fn hide_console_window(&self, command: &mut std::process::Command) {
        adapter::process::hide_console_window(command);
    }
    fn close_original(&self, file: std::fs::File) -> Result<(), CloseFailure> {
        adapter::io::close_original(file)
    }
    fn file_identity_128(&self, file: &std::fs::File) -> std::io::Result<FileIdentity128> {
        adapter::fs::file_identity_128(file)
    }
    fn is_local_fixed_path(&self, path: &std::path::Path) -> bool {
        adapter::fs::is_local_fixed_path(path)
    }
    fn normalize_local_path(&self, path: &std::path::Path) -> Option<std::path::PathBuf> {
        adapter::fs::normalize_local_path(path)
    }
    fn try_lock_exclusive(&self, file: &std::fs::File) -> std::io::Result<()> {
        adapter::fs::try_lock_exclusive(file)
    }
    fn try_lock_shared(&self, file: &std::fs::File) -> std::io::Result<()> {
        adapter::fs::try_lock_shared(file)
    }
    fn fresh_guid(&self) -> std::io::Result<[u8; 16]> {
        adapter::id::fresh_guid()
    }
    fn create_publication_stage(
        &self,
        path: &std::path::Path,
        readable: bool,
    ) -> std::io::Result<std::fs::File> {
        adapter::publication::create_stage(path, readable)
    }
    fn rename_no_replace(
        &self,
        file: &std::fs::File,
        staged: &std::path::Path,
        target: &std::path::Path,
    ) -> std::io::Result<()> {
        adapter::publication::rename_no_replace(file, staged, target)
    }
    fn create_transient_lock(&self, path: &std::path::Path) -> std::io::Result<std::fs::File> {
        adapter::publication::create_transient_lock(path)
    }
    fn pinned_program(
        &self,
        verified: &std::fs::File,
        path: &std::path::Path,
    ) -> std::io::Result<std::path::PathBuf> {
        adapter::fs::pinned_program(verified, path)
    }
    fn host(&self) -> &dyn PlatformHost {
        &HOST
    }
    fn process(&self) -> &dyn kinekino_core::platform::process::ProcessOwnership {
        &PROCESS
    }
    fn ipc(&self) -> &dyn kinekino_core::platform::ipc::IpcTransport {
        &IPC
    }
    fn counter(&self) -> &dyn kinekino_core::platform::clock::ParentCounter {
        &adapter::process::clock::COUNTER
    }
    fn window(&self) -> &dyn kinekino_core::platform::window::WindowPort {
        &WINDOW
    }
    fn runtime_modules(&self) -> &dyn kinekino_core::platform::runtime_modules::RuntimeModules {
        &adapter::process::runtime_modules::RUNTIME_MODULES
    }
    fn open_null_sink(&self) -> std::io::Result<std::fs::File> {
        adapter::io::open_null_sink()
    }
    fn file_from_pipe_reader(&self, reader: std::io::PipeReader) -> std::fs::File {
        adapter::io::file_from_pipe_reader(reader)
    }
    fn file_from_pipe_writer(&self, writer: std::io::PipeWriter) -> std::fs::File {
        adapter::io::file_from_pipe_writer(writer)
    }
}

/// Installs [`CurrentOs`] as the process-wide OS policy. Idempotent; call from every entry.
pub fn install() {
    kinekino_core::platform::install(&CurrentOs);
}

#[cfg(test)]
mod install_tests {
    #[test]
    fn install_registers_current_os() {
        super::install();
        assert!(kinekino_core::platform::is_installed());
        let file = std::fs::File::open(std::env::current_exe().unwrap()).unwrap();
        let os = kinekino_core::platform::os();
        assert_eq!(
            os.file_identity(&file).unwrap(),
            super::fs::file_identity(&file).unwrap()
        );
    }

    #[test]
    fn runtime_modules_snapshot_observes_current_exe_and_system_roots() {
        super::install();
        let os = kinekino_core::platform::os();
        let runtime = os.runtime_modules();

        #[cfg(not(any(windows, target_os = "linux")))]
        {
            assert_eq!(
                runtime.check_os_baseline(1).unwrap_err().kind(),
                std::io::ErrorKind::Unsupported
            );
            assert_eq!(
                runtime.snapshot_loaded_modules().unwrap_err().kind(),
                std::io::ErrorKind::Unsupported
            );
            return;
        }

        #[cfg(any(windows, target_os = "linux"))]
        {
            use std::io::Read;
            assert!(runtime.check_os_baseline(1).is_ok());
            assert!(runtime.check_os_baseline(0).is_err());

            let roots = runtime.system_library_roots().unwrap();
            assert!(!roots.is_empty());
            assert!(roots.iter().all(|root| root.is_absolute()));

            let snapshot = runtime.snapshot_loaded_modules().unwrap();
            let mains: Vec<_> = snapshot.modules.iter().filter(|m| m.is_main).collect();
            assert_eq!(mains.len(), 1);
            assert_eq!(
                mains[0].path.canonicalize().unwrap(),
                std::env::current_exe().unwrap().canonicalize().unwrap()
            );

            let mut exe = std::fs::File::open(std::env::current_exe().unwrap()).unwrap();
            let mut header = vec![0u8; 4096];
            let n = exe.read(&mut header).unwrap();
            header.truncate(n);
            assert!(runtime.validate_native_binary_header(&header).is_ok());
            assert!(
                runtime
                    .validate_native_binary_header(b"not-a-native-binary")
                    .is_err()
            );

            if os.host().os_family() == kinekino_core::platform::OsFamily::Windows {
                let elf = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x03\0\x3e\0";
                assert!(runtime.validate_native_binary_header(elf).is_err());
                assert!(runtime.module_names_equal("NTDLL.DLL", "ntdll.dll"));
            } else {
                let mut pe = vec![0u8; 128];
                pe[0..2].copy_from_slice(b"MZ");
                pe[60..64].copy_from_slice(&64u32.to_le_bytes());
                pe[64..70].copy_from_slice(b"PE\0\0\x64\x86");
                assert!(runtime.validate_native_binary_header(&pe).is_err());
                assert!(!runtime.module_names_equal("libc.so.6", "LIBC.SO.6"));
                assert!(runtime.module_names_equal("libc.so.6", "libc.so.6"));
            }
        }
    }

    #[test]
    fn stdio_pipe_conversion_null_sink_and_host_tool_metadata_work() {
        use std::io::{Read, Write};
        super::install();
        let os = kinekino_core::platform::os();
        let mut sink = os.open_null_sink().unwrap();
        sink.write_all(b"discarded").unwrap();
        let (reader, writer) = std::io::pipe().unwrap();
        let mut writer_file = os.file_from_pipe_writer(writer);
        writer_file.write_all(b"pipe-ok").unwrap();
        drop(writer_file);
        let mut reader_file = os.file_from_pipe_reader(reader);
        let mut out = String::new();
        reader_file.read_to_string(&mut out).unwrap();
        assert_eq!(out, "pipe-ok");

        let host = os.host();
        if host.os_family() == kinekino_core::platform::OsFamily::Windows {
            assert!(host.has_cooperative_process_cancel());
            assert_eq!(host.executable_suffix(), ".exe");
            assert!(!host.extra_ffmpeg_search_dirs().is_empty());
        } else {
            assert!(!host.has_cooperative_process_cancel());
            assert_eq!(host.executable_suffix(), "");
            assert!(host.extra_ffmpeg_search_dirs().is_empty());
        }
    }
}
