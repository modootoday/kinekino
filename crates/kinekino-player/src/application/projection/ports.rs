//! Application port for 2.5D/3D projection packaging (`r-port` compliant location).
use crate::{
    application::api::ApiError,
    domain::projection::{PackageProjectionReceipt, PackageProjectionRequest},
};

pub trait ProjectionPackagePort: Send + Sync {
    fn package(
        &self,
        request: &PackageProjectionRequest,
    ) -> Result<PackageProjectionReceipt, ApiError>;
}
