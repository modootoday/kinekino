//! Port traits of the parent module (hexagonal `ports` location).
use super::*;

pub trait AssetBuildPort: Send + Sync {
    fn build(
        &self,
        request: &BuildAssetsRequest,
        control: &dyn MutationControl,
    ) -> Result<AssetBuildReceipt, ApiError>;
}
