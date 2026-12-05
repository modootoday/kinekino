//! PR 2-4 Studio bridge submodules (`subject`, `asset2d`, `projection`).
pub(super) mod asset2d;
pub(super) mod projection;
pub(super) mod subject;

use kinekino_core::studio::StudioError;
use serde::Serialize;

pub(super) fn map_host_error<E: Serialize>(err: E) -> StudioError {
    let val = serde_json::to_value(&err).unwrap_or_default();
    StudioError {
        code: val["code"]
            .as_str()
            .unwrap_or("invalid_argument")
            .to_owned(),
        message: val["message"]
            .as_str()
            .unwrap_or("Studio host operation failed")
            .to_owned(),
        remediation: val["remediation"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        retryable: val["retryable"].as_bool().unwrap_or(false),
        details: (!val["details"].is_null() && val["details"] != serde_json::json!({}))
            .then(|| val["details"].clone()),
    }
}
