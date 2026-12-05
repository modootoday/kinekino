//! Host Studio wrapper for 2D layer preview and `A2D-12` recomposition verification.
use super::subject::{HostPixelBounds, PreviewRasterHost};
use kinekino_player::{
    application::{
        api::{ApiError, ErrorCode},
        asset_generation::RecompositionMode,
    },
    domain::asset_generation::{
        AlphaMode, AssetColor, AssetTransform, LayerKind, NormalizedPivot, PixelScale,
    },
    infrastructure::asset_raster::preview::{
        self, Asset2dLayerInput, Asset2dPreviewInput, Asset2dPreviewViewMode,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asset2dPreviewView {
    Original,
    Alpha,
    Composite,
}

#[derive(Debug, Clone)]
pub struct Asset2dLayerHostInput {
    pub layer_id: String,
    pub foreground: bool,
    pub visible: bool,
    pub locked: bool,
    pub trim: bool,
    pub mask_threshold_unit: f64,
    pub feather_radius: u32,
    pub scale_numerator: u32,
    pub scale_denominator: u32,
    pub pivot_x_norm: u32,
    pub pivot_y_norm: u32,
    pub premultiplied: bool,
}

#[derive(Debug, Clone)]
pub struct Asset2dPreviewHostInput {
    pub source_path: String,
    pub mask_path: String,
    pub layers: Vec<Asset2dLayerHostInput>,
    pub view_mode: Asset2dPreviewView,
    pub verify_recomposition: bool,
}

#[derive(Debug, Clone)]
pub struct Asset2dLayerHostMetric {
    pub layer_id: String,
    pub foreground: bool,
    pub visible: bool,
    pub source_bounds: HostPixelBounds,
    pub output_width: u32,
    pub output_height: u32,
    pub source_pivot_x_px: f64,
    pub source_pivot_y_px: f64,
}

#[derive(Debug, Clone)]
pub struct Asset2dRecompositionHost {
    pub mode: String,
    pub scale_is_identity: bool,
    pub bounds_verified: bool,
    pub max_rgb_diff: u8,
    pub max_alpha_diff: u8,
    pub mismatched_pixel_count: u64,
    pub passed: bool,
    pub failure_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Asset2dPreviewHostResult {
    pub source_width: u32,
    pub source_height: u32,
    pub preview: PreviewRasterHost,
    pub layer_metrics: Vec<Asset2dLayerHostMetric>,
    pub recomposition: Option<Asset2dRecompositionHost>,
    pub quality_approved: bool,
    pub colorimetry_verified: bool,
}

pub fn preview_asset2d(
    input: &Asset2dPreviewHostInput,
) -> Result<Asset2dPreviewHostResult, ApiError> {
    let mut layers = Vec::with_capacity(input.layers.len());
    for l in &input.layers {
        let mask_threshold = AssetTransform::threshold_from_unit(l.mask_threshold_unit)
            .map_err(|m| ApiError::new(ErrorCode::InvalidArgument, m))?;
        let transform = AssetTransform {
            trim: l.trim,
            mask_threshold,
            feather_radius: l.feather_radius,
            scale: PixelScale {
                numerator: l.scale_numerator,
                denominator: l.scale_denominator,
            },
            pivot: NormalizedPivot {
                x: l.pivot_x_norm,
                y: l.pivot_y_norm,
            },
            alpha_mode: if l.premultiplied {
                AlphaMode::Premultiplied
            } else {
                AlphaMode::Straight
            },
            color: AssetColor::Srgb,
        };
        layers.push(Asset2dLayerInput {
            layer_id: l.layer_id.clone(),
            kind: if l.foreground {
                LayerKind::Foreground
            } else {
                LayerKind::Background
            },
            visible: l.visible,
            locked: l.locked,
            transform,
        });
    }
    let res = preview::preview_asset2d(&Asset2dPreviewInput {
        source_path: input.source_path.clone(),
        mask_path: input.mask_path.clone(),
        layers,
        view_mode: match input.view_mode {
            Asset2dPreviewView::Original => Asset2dPreviewViewMode::Original,
            Asset2dPreviewView::Alpha => Asset2dPreviewViewMode::Alpha,
            Asset2dPreviewView::Composite => Asset2dPreviewViewMode::Composite,
        },
        verify_recomposition: input.verify_recomposition,
    })?;
    Ok(Asset2dPreviewHostResult {
        source_width: res.source_width,
        source_height: res.source_height,
        preview: res.preview.into(),
        layer_metrics: res
            .layer_metrics
            .into_iter()
            .map(|m| Asset2dLayerHostMetric {
                layer_id: m.layer_id,
                foreground: m.kind == LayerKind::Foreground,
                visible: m.visible,
                source_bounds: HostPixelBounds {
                    x: m.source_bounds.x as i32,
                    y: m.source_bounds.y as i32,
                    width: m.source_bounds.width,
                    height: m.source_bounds.height,
                },
                output_width: m.output_width,
                output_height: m.output_height,
                source_pivot_x_px: m.source_pivot_x_px,
                source_pivot_y_px: m.source_pivot_y_px,
            })
            .collect(),
        recomposition: res.recomposition.map(|(mode, m)| Asset2dRecompositionHost {
            mode: match mode {
                RecompositionMode::ComplementaryLayers => "complementary_layers",
                RecompositionMode::SingleLayerOverOriginalComplement => {
                    "single_layer_over_original_complement"
                }
            }
            .into(),
            scale_is_identity: m.scale_is_identity,
            bounds_verified: m.bounds_verified,
            max_rgb_diff: m.max_rgb_diff,
            max_alpha_diff: m.max_alpha_diff,
            mismatched_pixel_count: m.mismatched_pixel_count.0,
            passed: m.passed,
            failure_reason: m.failure_reason,
        }),
        quality_approved: res.quality_approved,
        colorimetry_verified: res.colorimetry_verified,
    })
}
