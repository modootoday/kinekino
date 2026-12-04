//! `production.package_projection` wire adapter; packaging remains behind `ProjectionPackagePort`.
mod schema;

use super::{ApiError, ErrorCode, Request};
use crate::{
    application::projection::{ProjectionPackagePort, map_validation_error},
    domain::projection::PackageProjectionRequest,
};
use serde_json::Value;

pub(super) const COMMAND: &str = "production.package_projection";
pub(super) type ProjectionPort = dyn ProjectionPackagePort;

pub(super) fn execute(request: &Request, port: Option<&ProjectionPort>) -> Result<Value, ApiError> {
    let input: PackageProjectionRequest =
        serde_json::from_value(request.payload.clone()).map_err(|_| {
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Expected local source_rgb_path, output_dir, and depth_source",
            )
        })?;
    input.validate().map_err(map_validation_error)?;
    if request.context.expected_revision.is_some()
        || request.context.idempotency_key.is_some()
        || request.context.timeout_ms.is_some()
    {
        return Err(ApiError::new(
            ErrorCode::Unsupported,
            "Projection packaging does not support revision, idempotency or timeout options",
        ));
    }
    let port = port.ok_or_else(|| {
        ApiError::new(
            ErrorCode::Unsupported,
            "No projection packaging adapter configured",
        )
    })?;
    serde_json::to_value(crate::application::projection::package(port, &input)?)
        .map_err(|_| ApiError::new(ErrorCode::Internal, "Invalid projection package receipt"))
}

pub(super) fn schema(request: &Request, available: bool) -> Result<Value, ApiError> {
    schema::schema(COMMAND, request, available)
}

pub(super) fn capabilities(value: &mut Value, available: bool) {
    schema::capabilities(COMMAND, value, available);
}
