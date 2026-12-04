//! Port traits of the parent module (hexagonal `ports` location).
use super::*;
use crate::domain::api_values::DecimalU64;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecompositionMode {
    ComplementaryLayers,
    SingleLayerOverOriginalComplement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecompositionMetrics {
    pub mode: RecompositionMode,
    pub scale_is_identity: bool,
    pub bounds_verified: bool,
    pub max_rgb_diff: u8,
    pub max_alpha_diff: u8,
    pub mean_abs_diff_millionths: DecimalU64,
    pub mismatched_pixel_count: DecimalU64,
    pub tolerance_max_channel_diff: u8,
    pub passed: bool,
    pub failure_reason: Option<String>,
}

pub trait AssetRasterPort {
    fn render(
        &self,
        input: AssetRasterInput<'_>,
        transform: AssetTransform,
        layer: LayerKind,
        control: &dyn MutationControl,
    ) -> Result<AssetRasterOutput, ApiError>;

    fn verify_recomposition(
        &self,
        source: AssetRasterInput<'_>,
        fallback_transform: AssetTransform,
        fg: Option<(&AssetRasterOutput, AssetTransform)>,
        bg: Option<(&AssetRasterOutput, AssetTransform)>,
        control: &dyn MutationControl,
    ) -> Result<RecompositionMetrics, ApiError>;
}
