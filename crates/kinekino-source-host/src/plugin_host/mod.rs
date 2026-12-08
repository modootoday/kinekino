//! Out-of-process media source plugins (ADR 0011 M3): manifest discovery and a
//! long-running `SourceProvider` worker over JSON lines (ADR 20261106051332).
mod document;
pub mod document_wire;
mod integrity;
mod manifest;
mod process;
mod sandbox;
mod stdio;
#[cfg(test)]
mod tests;
pub mod wire;
mod worker;

pub use document::{DocumentPlugin, DocumentRules, install_fixture_rules};
pub use integrity::{
    TrustedKeyStore, TrustedPublicKey, VerifiedExecutable, default_keys_dir, verify_executable,
    verify_executable_with_keys, verify_minisign,
};
pub use manifest::{
    Categories, DocumentSpec, MANIFEST_FILE, PluginManifest, Signature, default_dir, discover,
};
pub use process::{ProcessSource, fetch_thumbnail};
pub use sandbox::{
    ALLOW_UNSANDBOXED_ENV, PluginSandboxMode, enforcement_label, host_capabilities,
    mode_for_plugin, parse_unsandboxed_grants, sandbox_status,
};
