//! Sequence, recomposition, and direct build_assets DTOs (`sot:kinekino/2d` A2D-11..14).
use super::*;
use crate::application::asset_generation::{RecompositionMetrics, RecompositionMode};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetSequenceFrame {
    pub position: DecimalU64,
    pub frame_id: String,
    pub pts: Option<String>,
    pub missing_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetSequenceManifest {
    pub order_basis: AssetOrderBasis,
    pub frame_count: DecimalU64,
    pub available_count: DecimalU64,
    pub missing_count: DecimalU64,
    pub frames: Vec<AssetSequenceFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetFrameRecomposition {
    pub frame_position: DecimalU64,
    pub frame_id: String,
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

impl AssetFrameRecomposition {
    pub fn from_metrics(
        frame_position: DecimalU64,
        frame_id: String,
        m: RecompositionMetrics,
    ) -> Self {
        Self {
            frame_position,
            frame_id,
            mode: m.mode,
            scale_is_identity: m.scale_is_identity,
            bounds_verified: m.bounds_verified,
            max_rgb_diff: m.max_rgb_diff,
            max_alpha_diff: m.max_alpha_diff,
            mean_abs_diff_millionths: m.mean_abs_diff_millionths,
            mismatched_pixel_count: m.mismatched_pixel_count,
            tolerance_max_channel_diff: m.tolerance_max_channel_diff,
            passed: m.passed,
            failure_reason: m.failure_reason,
        }
    }
}

pub fn build_sequence_manifest(plan: &AssetBundlePlan) -> AssetSequenceManifest {
    let mut available_count = 0_u64;
    let mut missing_count = 0_u64;
    let frames = plan
        .frames
        .iter()
        .map(|frame| {
            if frame.missing_reason.is_some() {
                missing_count += 1;
            } else {
                available_count += 1;
            }
            let pts = match &frame.source {
                AssetFramePosition::StaticPng => None,
                AssetFramePosition::Video { expected } => Some(expected.pts.clone()),
            };
            AssetSequenceFrame {
                position: frame.position,
                frame_id: frame.frame_id.clone(),
                pts,
                missing_reason: frame.missing_reason.clone(),
            }
        })
        .collect();
    AssetSequenceManifest {
        order_basis: plan.order_basis,
        frame_count: DecimalU64(plan.frames.len() as u64),
        available_count: DecimalU64(available_count),
        missing_count: DecimalU64(missing_count),
        frames,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetOutputSelection {
    pub rgba_png: bool,
    pub mask_png: bool,
    pub manifest_json: bool,
}

impl Default for AssetOutputSelection {
    fn default() -> Self {
        Self {
            rgba_png: true,
            mask_png: true,
            manifest_json: true,
        }
    }
}

impl AssetOutputSelection {
    pub fn validate(self) -> Result<(), &'static str> {
        if !self.rgba_png && !self.mask_png && !self.manifest_json {
            return Err("Select at least one asset output (rgba_png, mask_png, or manifest_json)");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildAssetsRequest {
    pub project: SavedAssetProjectPin,
    pub missing_frames: MissingAssetFramePolicy,
    pub review_artifact_only: bool,
    #[serde(default)]
    pub outputs: AssetOutputSelection,
    #[serde(default)]
    pub acknowledge_unreviewed_masks: Option<bool>,
}

impl BuildAssetsRequest {
    pub fn validate(&self) -> Result<(), ApiError> {
        self.project.validate()?;
        self.outputs
            .validate()
            .map_err(|message| ApiError::new(ErrorCode::InvalidArgument, message))?;
        Ok(())
    }

    pub fn as_bundle_request(&self) -> AssetBundleRequest {
        AssetBundleRequest {
            project: self.project.clone(),
            missing_frames: self.missing_frames,
            review_artifact_only: self.review_artifact_only,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetBuildReceipt {
    pub schema_version: String,
    pub artifact_id: String,
    pub output_dir: String,
    pub manifest_sha256: Option<String>,
    pub emitted_files: Vec<AssetBundleFile>,
    pub manifest: AssetBundleManifest,
    pub outputs: AssetOutputSelection,
    pub quality_approved: bool,
    pub colorimetry_verified: bool,
}
