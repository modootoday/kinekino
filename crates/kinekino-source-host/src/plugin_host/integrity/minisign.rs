//! Cryptographic Ed25519 minisign verification and trusted public key store
//! (ADR 20261109051610 decision 6).
//!
//! Supports standard 4-line detached `.minisig` signatures in both pure (`Ed`) and
//! prehashed BLAKE2b-512 (`ED`) modes, verifying both the file signature and the
//! trusted-comment global signature via `ring::signature::ED25519`.
use super::blake2b;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ring::signature::{ED25519, UnparsedPublicKey};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const PUBKEY_PREFIX: [u8; 2] = *b"RW";
const SIG_PURE: [u8; 2] = *b"Ed";
const SIG_PREHASHED: [u8; 2] = *b"ED";
const TRUSTED_COMMENT_PREFIX: &str = "trusted comment: ";

/// A parsed minisign Ed25519 public key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedPublicKey {
    pub key_id: String,
    pub public_key: [u8; 32],
}

impl TrustedPublicKey {
    /// Parses either a 2-line minisign `.pub` document (`untrusted comment: ...\n<base64>`)
    /// or a bare single-line base64 minisign public key (`RW...`).
    pub fn parse(text: &str) -> Result<Self, String> {
        let b64 = text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with("untrusted comment:"))
            .ok_or_else(|| "minisign public key is empty".to_owned())?;
        let raw = BASE64
            .decode(b64)
            .map_err(|e| format!("invalid minisign public key base64: {e}"))?;
        if raw.len() != 42 {
            return Err(format!(
                "invalid minisign public key length: expected 42 bytes, got {}",
                raw.len()
            ));
        }
        if raw[0..2] != PUBKEY_PREFIX {
            return Err("unsupported minisign public key algorithm (expected RW)".into());
        }
        let key_id = format_key_id(&raw[2..10]);
        let mut public_key = [0u8; 32];
        public_key.copy_from_slice(&raw[10..42]);
        Ok(Self { key_id, public_key })
    }

    /// Formats this key as a standard 2-line minisign `.pub` document.
    pub fn to_minisign_pub(&self, comment: &str) -> Result<String, String> {
        let key_id_bytes = parse_key_id(&self.key_id)?;
        let mut raw = [0u8; 42];
        raw[0..2].copy_from_slice(&PUBKEY_PREFIX);
        raw[2..10].copy_from_slice(&key_id_bytes);
        raw[10..42].copy_from_slice(&self.public_key);
        Ok(format!(
            "untrusted comment: {comment}\n{}\n",
            BASE64.encode(raw)
        ))
    }
}

/// Set of trusted minisign public keys indexed by lowercase 16-hex `key_id`.
#[derive(Debug, Clone, Default)]
pub struct TrustedKeyStore {
    keys: BTreeMap<String, TrustedPublicKey>,
}

impl TrustedKeyStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: TrustedPublicKey) {
        self.keys.insert(key.key_id.clone(), key);
    }

    pub fn get(&self, key_id: &str) -> Option<&TrustedPublicKey> {
        self.keys.get(&key_id.to_ascii_lowercase())
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn key_ids(&self) -> Vec<String> {
        self.keys.keys().cloned().collect()
    }

    /// Loads every `*.pub` file in `dir`. Missing directory yields an empty store;
    /// malformed `.pub` files are reported as errors rather than silently skipped.
    pub fn load_dir(dir: &Path) -> Result<Self, String> {
        let mut store = Self::new();
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(store),
            Err(e) => return Err(format!("read trusted keys dir: {e}")),
        };
        for entry in entries {
            let entry = entry.map_err(|e| format!("read trusted keys entry: {e}"))?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("pub") {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("read {}: {e}", path.display()))?;
            let key = TrustedPublicKey::parse(&text)
                .map_err(|e| format!("parse {}: {e}", path.display()))?;
            store.insert(key);
        }
        Ok(store)
    }

    /// Loads from `KINEKINO_PLUGIN_KEYS_DIR` if set, otherwise from `<plugin_parent>/trusted-keys`
    /// (sibling of the individual plugin directory).
    pub fn load_default_for_plugin(plugin_dir: &Path) -> Result<Self, String> {
        if let Some(dir) = default_keys_dir(plugin_dir, |k| std::env::var(k).ok()) {
            Self::load_dir(&dir)
        } else {
            Ok(Self::new())
        }
    }
}

/// Resolves the trusted keys directory: `KINEKINO_PLUGIN_KEYS_DIR`, else
/// `<plugin_dir>/../trusted-keys`.
pub fn default_keys_dir(
    plugin_dir: &Path,
    env: impl Fn(&str) -> Option<String>,
) -> Option<PathBuf> {
    if let Some(v) = env("KINEKINO_PLUGIN_KEYS_DIR").filter(|s| !s.is_empty()) {
        return Some(PathBuf::from(v));
    }
    plugin_dir.parent().map(|p| p.join("trusted-keys"))
}

enum SigMode {
    Pure,
    Prehashed,
}

struct ParsedMinisig {
    mode: SigMode,
    key_id: String,
    signature: [u8; 64],
    trusted_comment: String,
    global_signature: [u8; 64],
}

fn parse_minisig(text: &str) -> Result<ParsedMinisig, String> {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    if lines.len() < 4 {
        return Err("invalid minisign signature: expected 4 lines".into());
    }
    if !lines[0].starts_with("untrusted comment:") {
        return Err("invalid minisign signature: missing untrusted comment header".into());
    }
    let sig_blob = BASE64
        .decode(lines[1].trim())
        .map_err(|e| format!("invalid minisign signature base64: {e}"))?;
    if sig_blob.len() != 74 {
        return Err(format!(
            "invalid minisign signature length: expected 74 bytes, got {}",
            sig_blob.len()
        ));
    }
    let mode = match [sig_blob[0], sig_blob[1]] {
        SIG_PURE => SigMode::Pure,
        SIG_PREHASHED => SigMode::Prehashed,
        _ => return Err("unsupported minisign signature algorithm (expected Ed or ED)".into()),
    };
    let key_id = format_key_id(&sig_blob[2..10]);
    let mut signature = [0u8; 64];
    signature.copy_from_slice(&sig_blob[10..74]);

    let trusted_comment = lines[2]
        .strip_prefix(TRUSTED_COMMENT_PREFIX)
        .ok_or_else(|| "invalid minisign signature: missing trusted comment line".to_owned())?
        .to_owned();

    let global_blob = BASE64
        .decode(lines[3].trim())
        .map_err(|e| format!("invalid minisign global signature base64: {e}"))?;
    if global_blob.len() != 64 {
        return Err(format!(
            "invalid minisign global signature length: expected 64 bytes, got {}",
            global_blob.len()
        ));
    }
    let mut global_signature = [0u8; 64];
    global_signature.copy_from_slice(&global_blob);

    Ok(ParsedMinisig {
        mode,
        key_id,
        signature,
        trusted_comment,
        global_signature,
    })
}

/// Cryptographically verifies a detached `.minisig` signature over `data` against
/// `expected_key_id` using `keys`.
pub fn verify_minisign(
    data: &[u8],
    sig_text: &str,
    expected_key_id: &str,
    keys: &TrustedKeyStore,
) -> Result<(), String> {
    let parsed = parse_minisig(sig_text)?;
    let expected_norm = expected_key_id.to_ascii_lowercase();
    if parsed.key_id != expected_norm {
        return Err(format!(
            "signature key_id mismatch (manifest declares {expected_norm}, signature uses {})",
            parsed.key_id
        ));
    }
    let key = keys
        .get(&expected_norm)
        .ok_or_else(|| format!("untrusted signing key {expected_norm}"))?;
    let verifier = UnparsedPublicKey::new(&ED25519, &key.public_key);

    match parsed.mode {
        SigMode::Pure => verifier
            .verify(data, &parsed.signature)
            .map_err(|_| "minisign Ed25519 signature verification failed".to_owned())?,
        SigMode::Prehashed => {
            let digest = blake2b::digest_512(data);
            verifier.verify(&digest, &parsed.signature).map_err(|_| {
                "minisign prehashed Ed25519 signature verification failed".to_owned()
            })?
        }
    }

    let mut global_msg = Vec::with_capacity(64 + parsed.trusted_comment.len());
    global_msg.extend_from_slice(&parsed.signature);
    global_msg.extend_from_slice(parsed.trusted_comment.as_bytes());
    verifier
        .verify(&global_msg, &parsed.global_signature)
        .map_err(|_| "minisign trusted comment global signature verification failed".to_owned())?;

    Ok(())
}

fn format_key_id(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(16);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn parse_key_id(hex: &str) -> Result<[u8; 8], String> {
    if hex.len() != 16 {
        return Err(format!("invalid key_id length: {}", hex.len()));
    }
    let mut out = [0u8; 8];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)
            .map_err(|_| format!("invalid hex in key_id: {hex}"))?;
    }
    Ok(out)
}
