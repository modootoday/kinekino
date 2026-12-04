//! Direct `production.build_assets` wire projection; pixels/admission stay behind `AssetBuildPort`.
mod schema;
use super::{ApiError, ErrorCode, Request};
use crate::application::{
    asset_bundle::{AssetBuildPort, BuildAssetsRequest},
    review_source::MutationControl,
};
use serde_json::Value;

pub(super) const COMMAND: &str = "production.build_assets";
pub(super) type BuildPort = dyn AssetBuildPort;

struct Observe;
impl MutationControl for Observe {
    fn checkpoint(&self) -> Result<(), ApiError> {
        Ok(())
    }
}

pub(super) fn execute(
    request: &Request,
    port: Option<&BuildPort>,
    control: Option<&dyn MutationControl>,
) -> Result<Value, ApiError> {
    let input: BuildAssetsRequest =
        serde_json::from_value(request.payload.clone()).map_err(|_| {
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Strict saved asset bundle request required",
            )
        })?;
    input.validate()?;
    if request.context.expected_revision.is_some()
        || request.context.idempotency_key.is_some()
        || request.context.timeout_ms.is_some()
    {
        return Err(ApiError::new(
            ErrorCode::Unsupported,
            "Direct asset build does not support revision, idempotency or timeout options",
        ));
    }
    let port = port.ok_or_else(|| {
        ApiError::new(
            ErrorCode::Unsupported,
            "Direct asset build adapter unavailable",
        )
    })?;
    let receipt = port.build(&input, control.unwrap_or(&Observe))?;
    serde_json::to_value(receipt)
        .map_err(|_| ApiError::new(ErrorCode::Internal, "Invalid asset build receipt"))
}

pub(super) fn schema(request: &Request, available: bool) -> Result<Value, ApiError> {
    schema::schema(COMMAND, request, available)
}

pub(super) fn capabilities(value: &mut Value, available: bool) {
    schema::capabilities(COMMAND, value, available);
}
