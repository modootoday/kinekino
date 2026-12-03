//! Windows Credential Manager (`CredReadW`/`CredWriteW`/`CredDeleteW`) credential adapter.
//!
//! Stores generic per-user credentials under an injective `kinekino/<service>/<account>`
//! target name with `CRED_PERSIST_LOCAL_MACHINE`. Product assembly falls back to
//! `SessionCredentialStore` only when [`WindowsCredentialStore::try_open`] returns `Unavailable`.
use kinekino_core::port::credential::{CredentialStore, Secret, require_credential_key};
use kinekino_core::port::error::{ErrorCode, PortError, PortResult};
use std::ptr;
use windows::Win32::Foundation::{
    ERROR_NO_SUCH_LOGON_SESSION, ERROR_NOT_FOUND, ERROR_NOT_SUPPORTED,
};
use windows::Win32::Security::Credentials::{
    CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW,
    CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows::core::{PCWSTR, PWSTR};

const TARGET_PREFIX: &str = "kinekino/";
const PROBE_TARGET: &str = "kinekino/.probe/availability";

/// Windows Credential Manager–backed [`CredentialStore`]. Construct with [`Self::try_open`].
#[derive(Debug, Default)]
pub struct WindowsCredentialStore;

impl WindowsCredentialStore {
    /// Probes Credential Manager availability for the current logon session.
    pub fn try_open() -> PortResult<Self> {
        let target = to_wide(PROBE_TARGET)?;
        let mut raw: *mut CREDENTIALW = ptr::null_mut();
        // SAFETY: `target` is NUL-terminated UTF-16; `raw` is freed if the call succeeds.
        let res = unsafe { CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut raw) };
        match res {
            Ok(()) => {
                if !raw.is_null() {
                    // SAFETY: pointer returned by `CredReadW`.
                    unsafe { CredFree(raw.cast()) };
                }
                Ok(Self)
            }
            Err(err) if win32_code(&err) == Some(ERROR_NOT_FOUND.0) => Ok(Self),
            Err(err) => Err(map_cred_error("probe", err)),
        }
    }

    /// Same as [`Self::try_open`].
    pub fn open() -> PortResult<Self> {
        Self::try_open()
    }
}

struct CredGuard(*mut CREDENTIALW);

impl Drop for CredGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: pointer was allocated by `CredReadW`.
            unsafe { CredFree(self.0.cast()) };
        }
    }
}

fn win32_code(err: &windows::core::Error) -> Option<u32> {
    let hr = err.code().0 as u32;
    if (hr >> 16) == 0x8007 {
        Some(hr & 0xffff)
    } else {
        None
    }
}

fn map_cred_error(op: &str, err: windows::core::Error) -> PortError {
    let code = match win32_code(&err) {
        Some(c) if c == ERROR_NO_SUCH_LOGON_SESSION.0 || c == ERROR_NOT_SUPPORTED.0 => {
            ErrorCode::Unavailable
        }
        _ => ErrorCode::Io,
    };
    PortError::new(code, format!("windows credential manager {op}: {err}"))
}

fn encode_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '/' => out.push_str("%2F"),
            _ => out.push(ch),
        }
    }
    out
}

fn encode_target(service: &str, account: &str) -> PortResult<String> {
    if service.contains('\0') || account.contains('\0') {
        return Err(PortError::new(
            ErrorCode::InvalidInput,
            "credential service and account must not contain NUL",
        ));
    }
    Ok(format!(
        "{TARGET_PREFIX}{}/{}",
        encode_segment(service),
        encode_segment(account)
    ))
}

fn to_wide(value: &str) -> PortResult<Vec<u16>> {
    if value.contains('\0') {
        return Err(PortError::new(
            ErrorCode::InvalidInput,
            "credential field must not contain NUL",
        ));
    }
    let mut wide: Vec<u16> = value.encode_utf16().collect();
    wide.push(0);
    Ok(wide)
}

impl CredentialStore for WindowsCredentialStore {
    fn get(&self, service: &str, account: &str) -> PortResult<Option<Secret>> {
        require_credential_key(service, account)?;
        let target = to_wide(&encode_target(service, account)?)?;
        let mut raw: *mut CREDENTIALW = ptr::null_mut();
        // SAFETY: `target` is NUL-terminated UTF-16; `CredGuard` frees `raw` on all paths.
        let res = unsafe { CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut raw) };
        match res {
            Ok(()) => {
                let _guard = CredGuard(raw);
                // SAFETY: `CredReadW` succeeded so `raw` is non-null and valid until `CredFree`.
                let cred = unsafe { &*raw };
                let bytes = if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
                    &[][..]
                } else {
                    // SAFETY: `CredentialBlob` points to `CredentialBlobSize` readable bytes.
                    unsafe {
                        std::slice::from_raw_parts(
                            cred.CredentialBlob,
                            cred.CredentialBlobSize as usize,
                        )
                    }
                };
                let text = std::str::from_utf8(bytes).map_err(|e| {
                    PortError::new(
                        ErrorCode::Io,
                        format!("windows credential value is not utf-8: {e}"),
                    )
                })?;
                Ok(Some(Secret::new(text)))
            }
            Err(err) if win32_code(&err) == Some(ERROR_NOT_FOUND.0) => Ok(None),
            Err(err) => Err(map_cred_error("read", err)),
        }
    }

    fn set(&mut self, service: &str, account: &str, secret: Secret) -> PortResult<()> {
        require_credential_key(service, account)?;
        let mut target = to_wide(&encode_target(service, account)?)?;
        let mut user = to_wide(account)?;
        let mut blob = secret.expose().as_bytes().to_vec();
        if blob.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
            return Err(PortError::new(
                ErrorCode::InvalidInput,
                format!(
                    "credential secret exceeds Windows Credential Manager limit ({CRED_MAX_CREDENTIAL_BLOB_SIZE} bytes)"
                ),
            ));
        }
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_mut_ptr()),
            UserName: PWSTR(user.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: if blob.is_empty() {
                ptr::null_mut()
            } else {
                blob.as_mut_ptr()
            },
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: all pointers inside `cred` remain live for the duration of `CredWriteW`.
        unsafe { CredWriteW(&cred, 0) }.map_err(|err| map_cred_error("write", err))
    }

    fn delete(&mut self, service: &str, account: &str) -> PortResult<bool> {
        require_credential_key(service, account)?;
        let target = to_wide(&encode_target(service, account)?)?;
        // SAFETY: `target` is NUL-terminated UTF-16.
        let res = unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None) };
        match res {
            Ok(()) => Ok(true),
            Err(err) if win32_code(&err) == Some(ERROR_NOT_FOUND.0) => Ok(false),
            Err(err) => Err(map_cred_error("delete", err)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kinekino_core::port::contract::check_credential_store;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn scrub(store: &mut WindowsCredentialStore) {
        for (svc, acct) in [
            ("kinekino.contract", "harness"),
            ("svc.a", "acct.1"),
            ("svc.a", "acct.2"),
            ("svc.b", "acct.1"),
            ("svc.missing", "acct.missing"),
        ] {
            let _ = store.delete(svc, acct);
        }
    }

    #[test]
    fn target_encoding_is_injective_across_slashes_and_percent() {
        let a = encode_target("svc/a", "b").unwrap();
        let b = encode_target("svc", "a/b").unwrap();
        assert_ne!(a, b);
        assert_ne!(
            encode_target("svc%2Fa", "b").unwrap(),
            encode_target("svc/a", "b").unwrap()
        );
    }

    #[test]
    fn windows_credential_manager_meets_contract() {
        let _guard = TEST_LOCK.lock().unwrap();
        let mut store = match WindowsCredentialStore::try_open() {
            Ok(s) => s,
            Err(e) if e.code == ErrorCode::Unavailable => {
                eprintln!(
                    "skip windows_credential_manager_meets_contract: Credential Manager unavailable ({e})"
                );
                return;
            }
            Err(e) => panic!("unexpected error opening Windows Credential Manager: {e}"),
        };
        scrub(&mut store);
        check_credential_store(&mut store)
            .expect("Windows Credential Manager adapter must meet CredentialStore contract");
        scrub(&mut store);
    }
}
