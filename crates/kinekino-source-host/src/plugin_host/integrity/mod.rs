//! Pre-spawn plugin executable integrity verification (ADR 20261109051610 decision 6).
//! Checks directory containment, optional `entry_sha256` digest, and detached signature
//! presence before any plugin process is spawned.
use super::PluginManifest;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Canonicalized plugin paths verified before spawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedExecutable {
    pub executable: PathBuf,
    pub cwd: PathBuf,
}

/// Verifies that `plugin.executable` stays inside `plugin.dir`, matches `entry_sha256`
/// when declared, and has a non-empty detached `.minisig` file when `signature` is declared.
pub fn verify_executable(plugin: &PluginManifest) -> Result<VerifiedExecutable, String> {
    let cwd = plugin
        .dir
        .canonicalize()
        .map_err(|e| format!("plugin {}: dir unavailable: {e}", plugin.source.id))?;
    let executable = plugin
        .executable
        .canonicalize()
        .map_err(|e| format!("plugin {}: executable unavailable: {e}", plugin.source.id))?;
    if !executable.starts_with(&cwd) {
        return Err(format!(
            "plugin {}: executable escapes plugin directory",
            plugin.source.id
        ));
    }
    let meta = std::fs::metadata(&executable)
        .map_err(|e| format!("plugin {}: stat executable: {e}", plugin.source.id))?;
    if !meta.is_file() {
        return Err(format!(
            "plugin {}: executable is not a regular file",
            plugin.source.id
        ));
    }
    if let Some(expected) = &plugin.entry_sha256 {
        let actual = sha256_hex(&executable)
            .map_err(|e| format!("plugin {}: hash executable: {e}", plugin.source.id))?;
        if actual != *expected {
            return Err(format!(
                "plugin {}: entry_sha256 mismatch (expected {expected}, got {actual})",
                plugin.source.id
            ));
        }
    }
    if let Some(sig) = &plugin.signature {
        let mut sig_name = executable.as_os_str().to_os_string();
        sig_name.push(".minisig");
        let sig_path = PathBuf::from(sig_name);
        let sig_canon = sig_path.canonicalize().map_err(|_| {
            format!(
                "plugin {}: missing detached signature file for key {}",
                plugin.source.id, sig.key_id
            )
        })?;
        if !sig_canon.starts_with(&cwd) {
            return Err(format!(
                "plugin {}: signature file escapes plugin directory",
                plugin.source.id
            ));
        }
        let sig_meta = std::fs::metadata(&sig_canon)
            .map_err(|e| format!("plugin {}: stat signature: {e}", plugin.source.id))?;
        if !sig_meta.is_file() || sig_meta.len() == 0 {
            return Err(format!(
                "plugin {}: detached signature file for key {} is empty",
                plugin.source.id, sig.key_id
            ));
        }
    }
    Ok(VerifiedExecutable { executable, cwd })
}

fn sha256_hex(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_host::worker::PluginWorker;
    use kinekino_core::source::SourceCapability;
    use std::time::Duration;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "kk-plugin-integrity-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn verifies_matching_entry_sha256_and_rejects_mismatch() {
        let dir = temp_dir("sha256");
        let exe = dir.join("plugin.bin");
        std::fs::write(&exe, b"hello-plugin").unwrap();
        let good_hash = sha256_hex(&exe).unwrap();

        let ok_json = format!(
            r#"{{"id":"com.example.ok","version":"1","api":"source/1","capabilities":["browse"],"executable":"plugin.bin","entry_sha256":"{good_hash}"}}"#
        );
        let ok_manifest = PluginManifest::parse(&dir, &ok_json).unwrap();
        let verified = verify_executable(&ok_manifest).unwrap();
        assert_eq!(verified.executable, exe.canonicalize().unwrap());

        let bad_hash = "0".repeat(64);
        let bad_json = format!(
            r#"{{"id":"com.example.bad","version":"1","api":"source/1","capabilities":["browse"],"executable":"plugin.bin","entry_sha256":"{bad_hash}"}}"#
        );
        let bad_manifest = PluginManifest::parse(&dir, &bad_json).unwrap();
        let err = verify_executable(&bad_manifest).unwrap_err();
        assert!(err.contains("entry_sha256 mismatch"), "{err}");

        // Worker refuses to spawn a tampered executable before touching OsPolicy::process().
        let mut worker =
            PluginWorker::new(bad_manifest, Duration::from_secs(1), Duration::from_secs(5));
        let call_err = worker
            .call(
                SourceCapability::Browse,
                &crate::plugin_host::wire::Request::Browse {
                    category: crate::plugin_host::wire::Ref {
                        provider: "p".into(),
                        id: "c".into(),
                    },
                    page: 1,
                },
                None,
            )
            .unwrap_err();
        let msg = format!("{call_err:?}");
        assert!(msg.contains("entry_sha256 mismatch"), "{msg}");
        assert_eq!(worker.pid(), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_missing_detached_signature_when_declared() {
        let dir = temp_dir("sig");
        let exe = dir.join("plugin.bin");
        std::fs::write(&exe, b"signed-plugin").unwrap();
        let json = r#"{"id":"com.example.sig","version":"1","api":"source/1","capabilities":["browse"],"executable":"plugin.bin","signature":{"key_id":"0123456789abcdef"}}"#;
        let manifest = PluginManifest::parse(&dir, json).unwrap();
        let err = verify_executable(&manifest).unwrap_err();
        assert!(err.contains("missing detached signature"), "{err}");

        std::fs::write(dir.join("plugin.bin.minisig"), b"untrusted comment: test\n").unwrap();
        assert!(verify_executable(&manifest).is_ok());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
