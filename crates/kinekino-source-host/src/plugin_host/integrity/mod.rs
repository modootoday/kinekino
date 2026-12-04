//! Pre-spawn plugin executable integrity verification (ADR 20261109051610 decision 6).
//! Checks directory containment, optional `entry_sha256` digest, and cryptographic Ed25519
//! minisign detached signatures against a trusted key store before any plugin process spawns.
mod blake2b;
mod minisign;

pub use minisign::{TrustedKeyStore, TrustedPublicKey, default_keys_dir, verify_minisign};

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

/// Verifies `plugin.executable` using the default trusted key store
/// (`KINEKINO_PLUGIN_KEYS_DIR` or `<plugin_dir>/../trusted-keys`).
pub fn verify_executable(plugin: &PluginManifest) -> Result<VerifiedExecutable, String> {
    let keys = TrustedKeyStore::load_default_for_plugin(&plugin.dir)?;
    verify_executable_with_keys(plugin, &keys)
}

/// Verifies that `plugin.executable` stays inside `plugin.dir`, matches `entry_sha256`
/// when declared, and passes cryptographic Ed25519 minisign verification against `keys`
/// when `signature` is declared.
pub fn verify_executable_with_keys(
    plugin: &PluginManifest,
    keys: &TrustedKeyStore,
) -> Result<VerifiedExecutable, String> {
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
        let sig_text = std::fs::read_to_string(&sig_canon)
            .map_err(|e| format!("plugin {}: read signature: {e}", plugin.source.id))?;
        let exe_bytes = std::fs::read(&executable)
            .map_err(|e| format!("plugin {}: read executable: {e}", plugin.source.id))?;
        verify_minisign(&exe_bytes, &sig_text, &sig.key_id, keys)
            .map_err(|e| format!("plugin {}: {e}", plugin.source.id))?;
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
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD as BASE64;
    use kinekino_core::source::SourceCapability;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};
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

    fn make_keypair(key_id_bytes: [u8; 8]) -> (Ed25519KeyPair, TrustedPublicKey) {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let kp = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let mut pub_bytes = [0u8; 32];
        pub_bytes.copy_from_slice(kp.public_key().as_ref());
        let mut key_id = String::with_capacity(16);
        for b in key_id_bytes {
            use std::fmt::Write as _;
            let _ = write!(&mut key_id, "{b:02x}");
        }
        (
            kp,
            TrustedPublicKey {
                key_id,
                public_key: pub_bytes,
            },
        )
    }

    fn sign_minisig(
        kp: &Ed25519KeyPair,
        key_id_bytes: [u8; 8],
        data: &[u8],
        prehashed: bool,
        trusted_comment: &str,
    ) -> String {
        let (alg, sig) = if prehashed {
            let digest = blake2b::digest_512(data);
            (*b"ED", kp.sign(&digest))
        } else {
            (*b"Ed", kp.sign(data))
        };
        let mut blob = [0u8; 74];
        blob[0..2].copy_from_slice(&alg);
        blob[2..10].copy_from_slice(&key_id_bytes);
        blob[10..74].copy_from_slice(sig.as_ref());

        let mut global_msg = Vec::with_capacity(64 + trusted_comment.len());
        global_msg.extend_from_slice(sig.as_ref());
        global_msg.extend_from_slice(trusted_comment.as_bytes());
        let global_sig = kp.sign(&global_msg);

        format!(
            "untrusted comment: test signature\n{}\ntrusted comment: {trusted_comment}\n{}\n",
            BASE64.encode(blob),
            BASE64.encode(global_sig.as_ref())
        )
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
    fn verifies_ed25519_pure_and_prehashed_minisig_and_rejects_tampering_or_untrusted_key() {
        let root = temp_dir("minisig");
        let plugin_dir = root.join("com.example.sig");
        let keys_dir = root.join("trusted-keys");
        std::fs::create_dir_all(&plugin_dir).unwrap();
        std::fs::create_dir_all(&keys_dir).unwrap();

        let exe = plugin_dir.join("plugin.bin");
        let payload = b"signed-plugin-binary-contents";
        std::fs::write(&exe, payload).unwrap();

        let key_id_bytes = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
        let (kp, pubkey) = make_keypair(key_id_bytes);
        let manifest_json = format!(
            r#"{{"id":"com.example.sig","version":"1","api":"source/1","capabilities":["browse"],"executable":"plugin.bin","signature":{{"key_id":"{}"}}}}"#,
            pubkey.key_id
        );
        let manifest = PluginManifest::parse(&plugin_dir, &manifest_json).unwrap();

        // Missing .minisig is rejected.
        let err = verify_executable_with_keys(&manifest, &TrustedKeyStore::new()).unwrap_err();
        assert!(err.contains("missing detached signature"), "{err}");

        // Valid prehashed (`ED`) signature fails when key is not in store.
        let sig_pre = sign_minisig(&kp, key_id_bytes, payload, true, "release v1");
        std::fs::write(plugin_dir.join("plugin.bin.minisig"), &sig_pre).unwrap();
        let err = verify_executable_with_keys(&manifest, &TrustedKeyStore::new()).unwrap_err();
        assert!(err.contains("untrusted signing key"), "{err}");

        // Loading the `.pub` file from `<root>/trusted-keys` allows verification to pass.
        std::fs::write(
            keys_dir.join("publisher.pub"),
            pubkey.to_minisign_pub("test publisher").unwrap(),
        )
        .unwrap();
        let store = TrustedKeyStore::load_dir(&keys_dir).unwrap();
        assert_eq!(store.len(), 1);
        assert!(verify_executable_with_keys(&manifest, &store).is_ok());

        // Pure (`Ed`) signature also verifies cleanly.
        let sig_pure = sign_minisig(&kp, key_id_bytes, payload, false, "pure ed25519");
        std::fs::write(plugin_dir.join("plugin.bin.minisig"), &sig_pure).unwrap();
        assert!(verify_executable_with_keys(&manifest, &store).is_ok());

        // Tampering with the trusted comment fails the global signature check.
        let tampered_comment = sig_pure.replace("pure ed25519", "tampered comment");
        std::fs::write(plugin_dir.join("plugin.bin.minisig"), &tampered_comment).unwrap();
        let err = verify_executable_with_keys(&manifest, &store).unwrap_err();
        assert!(
            err.contains("global signature verification failed"),
            "{err}"
        );

        // Restoring signature and tampering with executable bytes fails verification.
        std::fs::write(plugin_dir.join("plugin.bin.minisig"), &sig_pre).unwrap();
        std::fs::write(&exe, b"tampered-binary-contents").unwrap();
        let err = verify_executable_with_keys(&manifest, &store).unwrap_err();
        assert!(err.contains("signature verification failed"), "{err}");

        let _ = std::fs::remove_dir_all(&root);
    }
}
