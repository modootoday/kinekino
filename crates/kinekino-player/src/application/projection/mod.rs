pub mod mesh;
pub mod ports;

use crate::{
    application::api::{ApiError, ErrorCode},
    domain::projection::{
        PackageProjectionReceipt, PackageProjectionRequest, ProjectionValidationError,
    },
};
pub use ports::ProjectionPackagePort;

pub fn package(
    port: &(impl ProjectionPackagePort + ?Sized),
    request: &PackageProjectionRequest,
) -> Result<PackageProjectionReceipt, ApiError> {
    request.validate().map_err(map_validation_error)?;
    port.package(request)
}

pub fn map_validation_error(err: ProjectionValidationError) -> ApiError {
    match err {
        ProjectionValidationError::InvalidArgument(msg) => {
            ApiError::new(ErrorCode::InvalidArgument, msg)
        }
        ProjectionValidationError::Unsupported(msg) => ApiError::new(ErrorCode::Unsupported, msg),
    }
}
