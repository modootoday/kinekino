//! Local host configuration only; never derived from media metadata or browser messages.
use crate::{
    application::api::{ApiError, ErrorCode},
    domain::identifiers::valid_sha256,
    infrastructure::{content_digest, immutable_storage_paths},
};
use std::{
    fs::File,
    path::{Path, PathBuf},
};

pub struct TrustedMpvExecutable {
    path: PathBuf,
    sha256: String,
    _guards: Vec<File>,
}

impl TrustedMpvExecutable {
    pub fn open(path: &Path, expected_sha256: &str) -> Result<Self, ApiError> {
        let binary_name = format!("mpv{}", std::env::consts::EXE_SUFFIX);
        if !valid_sha256(expected_sha256)
            || path.file_name().and_then(|name| name.to_str()) != Some(binary_name.as_str())
        {
            return Err(ApiError::new(
                ErrorCode::InvalidArgument,
                "Native host requires a fixed mpv executable path and SHA256",
            ));
        }
        let parent = path.parent().ok_or_else(|| {
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Missing native executable parent",
            )
        })?;
        let (parent, mut guards) = immutable_storage_paths::root(parent)?;
        let path = parent.join(&binary_name);
        let mut file = immutable_storage_paths::file(&path)?;
        let (_, sha256) = content_digest::sha256(&mut file, 512 * 1024 * 1024)?;
        if sha256 != expected_sha256 {
            return Err(ApiError::new(
                ErrorCode::SourceExpired,
                "Native executable SHA256 does not match the explicit host configuration",
            ));
        }
        guards.push(file);
        Ok(Self {
            path,
            sha256,
            _guards: guards,
        })
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn trusted_mpv_executable_accepts_current_os_binary_name() {
        let dir = std::env::temp_dir().join(format!(
            "kk-trusted-mpv-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let expected_name = format!("mpv{}", std::env::consts::EXE_SUFFIX);
        let path = dir.join(&expected_name);
        let bytes = b"synthetic-mpv-binary";
        std::fs::write(&path, bytes).unwrap();
        let sha = kinekino_media_contracts::hex_lower(Sha256::digest(bytes));

        let opened = TrustedMpvExecutable::open(&path, &sha)
            .expect("current OS mpv binary name must open and verify SHA256");
        assert_eq!(opened.path(), path.canonicalize().unwrap());
        assert_eq!(opened.sha256(), sha);

        let wrong_name = dir.join("not-mpv");
        std::fs::write(&wrong_name, bytes).unwrap();
        let err = TrustedMpvExecutable::open(&wrong_name, &sha)
            .err()
            .expect("wrong executable name must be rejected");
        assert_eq!(err.code, ErrorCode::InvalidArgument);

        drop(opened);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
