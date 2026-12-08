//! Platform port: capabilities the core needs from an OS adapter crate.
pub mod clock;
pub mod font_cache;
pub mod ipc;
pub mod policy;
pub mod process;
pub mod runtime_modules;
pub mod settings_window;
pub mod window;

pub use policy::{
    CloseFailure, FileIdentity, FileIdentity128, OpenFlags, OsFamily, OsPolicy, PlatformHost,
    ShareMode, install, is_installed, os,
};
