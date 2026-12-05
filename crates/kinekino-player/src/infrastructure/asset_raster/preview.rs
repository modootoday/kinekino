//! Pure-Rust multi-layer 2D asset preview and `A2D-12` recomposition helper (zero disk writes).
use super::{AssetPixels, RustAssetRaster, SourcePixels};
use crate::{
    application::{
        api::{ApiError, ErrorCode},
        asset_generation::{AssetRasterPort, RecompositionMetrics, RecompositionMode},
        review_source::MutationControl,
    },
    domain::{
        asset_generation::{AlphaMode, AssetTransform, LayerKind},
        frame_capture::is_absolute_local_path,
        snapshot_export::PixelCrop,
    },
    infrastructure::{
        projection::png_io::{check_png_stream, decode_mask_alpha, read_verified_png},
        segment_subject::refine::{PreviewRaster, downsample_rgba},
        snapshot_export,
    },
};
use image::{ImageBuffer, Rgba, imageops::FilterType};

struct NoopControl;
impl MutationControl for NoopControl {
    fn checkpoint(&self) -> Result<(), ApiError> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asset2dPreviewViewMode {
    Original,
    Alpha,
    Composite,
}

#[derive(Debug, Clone)]
pub struct Asset2dLayerInput {
    pub layer_id: String,
    pub kind: LayerKind,
    pub visible: bool,
    pub locked: bool,
    pub transform: AssetTransform,
}

#[derive(Debug, Clone)]
pub struct Asset2dPreviewInput {
    pub source_path: String,
    pub mask_path: String,
    pub layers: Vec<Asset2dLayerInput>,
    pub view_mode: Asset2dPreviewViewMode,
    pub verify_recomposition: bool,
}

#[derive(Debug, Clone)]
pub struct Asset2dLayerMetric {
    pub layer_id: String,
    pub kind: LayerKind,
    pub visible: bool,
    pub source_bounds: PixelCrop,
    pub output_width: u32,
    pub output_height: u32,
    pub source_pivot_x_px: f64,
    pub source_pivot_y_px: f64,
}

#[derive(Debug, Clone)]
pub struct Asset2dPreviewResult {
    pub source_width: u32,
    pub source_height: u32,
    pub preview: PreviewRaster,
    pub layer_metrics: Vec<Asset2dLayerMetric>,
    pub recomposition: Option<(RecompositionMode, RecompositionMetrics)>,
    pub quality_approved: bool,
    pub colorimetry_verified: bool,
}

pub fn preview_asset2d(input: &Asset2dPreviewInput) -> Result<Asset2dPreviewResult, ApiError> {
    if !is_absolute_local_path(&input.source_path)
        || !input.source_path.to_ascii_lowercase().ends_with(".png")
        || !is_absolute_local_path(&input.mask_path)
        || !input.mask_path.to_ascii_lowercase().ends_with(".png")
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Source and mask inputs must be absolute local .png paths",
        ));
    }
    if input.layers.is_empty() {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "At least one 2D asset layer is required",
        ));
    }
    let (src_bytes, _) = read_verified_png(&input.source_path, None, "Source PNG")?;
    check_png_stream(&src_bytes).map_err(|m| ApiError::new(ErrorCode::InvalidArgument, m))?;
    let (w, h) = snapshot_export::inspect_static_png_with_pixel_bytes(&src_bytes, 16)?;
    let img =
        image::load_from_memory_with_format(&src_bytes, image::ImageFormat::Png).map_err(|e| {
            ApiError::new(
                ErrorCode::InvalidArgument,
                format!("Decode source PNG: {e}"),
            )
        })?;
    let rgba = img.to_rgba8();
    if rgba.dimensions() != (w, h) {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Decoded source PNG dimensions mismatch",
        ));
    }
    let src_rgba = rgba.into_raw();
    let (mask_bytes, _) = read_verified_png(&input.mask_path, None, "Mask PNG")?;
    let src_mask = decode_mask_alpha(&mask_bytes, w, h)?;

    let source = SourcePixels {
        width: w,
        height: h,
        rgba: &src_rgba,
        mask: &src_mask,
    };

    let mut rendered_layers: Vec<(&Asset2dLayerInput, AssetPixels)> = Vec::new();
    let mut layer_metrics = Vec::with_capacity(input.layers.len());
    for layer in &input.layers {
        layer
            .transform
            .validate()
            .map_err(|m| ApiError::new(ErrorCode::InvalidArgument, m))?;
        if !layer.visible {
            let (px, py) = crate::domain::asset_generation::geometry(
                layer.transform,
                w,
                h,
                PixelCrop {
                    x: 0,
                    y: 0,
                    width: w,
                    height: h,
                },
            )
            .map_err(|m| ApiError::new(ErrorCode::InvalidArgument, m))?
            .source_pivot_px(layer.transform.pivot);
            layer_metrics.push(Asset2dLayerMetric {
                layer_id: layer.layer_id.clone(),
                kind: layer.kind,
                visible: false,
                source_bounds: PixelCrop {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                },
                output_width: 0,
                output_height: 0,
                source_pivot_x_px: ratio_f64(&px),
                source_pivot_y_px: ratio_f64(&py),
            });
            continue;
        }
        let pixels = RustAssetRaster.render(source, layer.transform, layer.kind, &NoopControl)?;
        let (px, py) = pixels.geometry.source_pivot_px(layer.transform.pivot);
        layer_metrics.push(Asset2dLayerMetric {
            layer_id: layer.layer_id.clone(),
            kind: layer.kind,
            visible: true,
            source_bounds: pixels.geometry.source_bounds,
            output_width: pixels.geometry.output_width,
            output_height: pixels.geometry.output_height,
            source_pivot_x_px: ratio_f64(&px),
            source_pivot_y_px: ratio_f64(&py),
        });
        rendered_layers.push((layer, pixels));
    }

    let recomposition = if input.verify_recomposition {
        let fg = rendered_layers
            .iter()
            .find(|(l, _)| l.kind == LayerKind::Foreground)
            .map(|(l, p)| (p, l.transform));
        let bg = rendered_layers
            .iter()
            .find(|(l, _)| l.kind == LayerKind::Background)
            .map(|(l, p)| (p, l.transform));
        if fg.is_some() || bg.is_some() {
            let fallback = fg.or(bg).expect("at least one layer").1;
            let metrics =
                RustAssetRaster.verify_recomposition(source, fallback, fg, bg, &NoopControl)?;
            Some((metrics.mode, metrics))
        } else {
            None
        }
    } else {
        None
    };

    let full_rgba = match input.view_mode {
        Asset2dPreviewViewMode::Original => composite_over_checker(&src_rgba, w, h),
        Asset2dPreviewViewMode::Alpha => render_alpha_canvas(&rendered_layers, w, h),
        Asset2dPreviewViewMode::Composite => render_composite_canvas(&rendered_layers, w, h),
    };

    Ok(Asset2dPreviewResult {
        source_width: w,
        source_height: h,
        preview: downsample_rgba(&full_rgba, w, h),
        layer_metrics,
        recomposition,
        quality_approved: false,
        colorimetry_verified: false,
    })
}

fn ratio_f64(ratio: &crate::domain::asset_generation::SignedPixelRatio) -> f64 {
    let num = ratio.numerator.parse::<f64>().unwrap_or(0.0);
    let den = (ratio.denominator.0.max(1)) as f64;
    num / den
}

fn checker_pixel(x: u32, y: u32) -> [u8; 3] {
    if ((x / 8) + (y / 8)).is_multiple_of(2) {
        [44, 48, 56]
    } else {
        [62, 68, 78]
    }
}

fn composite_over_checker(src_rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w as usize) * (h as usize) * 4);
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let a = u32::from(src_rgba[idx + 3]);
            let inv = 255 - a;
            let chk = checker_pixel(x, y);
            out.push(((u32::from(src_rgba[idx]) * a + u32::from(chk[0]) * inv) / 255) as u8);
            out.push(((u32::from(src_rgba[idx + 1]) * a + u32::from(chk[1]) * inv) / 255) as u8);
            out.push(((u32::from(src_rgba[idx + 2]) * a + u32::from(chk[2]) * inv) / 255) as u8);
            out.push(255);
        }
    }
    out
}

fn render_alpha_canvas(layers: &[(&Asset2dLayerInput, AssetPixels)], w: u32, h: u32) -> Vec<u8> {
    let mut accum = vec![0.0_f32; (w as usize) * (h as usize)];
    for (_, px) in layers {
        let b = px.geometry.source_bounds;
        let scaled = resize_to_bounds(px, b.width, b.height);
        for dy in 0..b.height {
            for dx in 0..b.width {
                let s_idx = ((dy * b.width + dx) * 4) as usize;
                let d_idx = ((b.y + dy) * w + (b.x + dx)) as usize;
                let a = f32::from(scaled[s_idx + 3]) / 255.0;
                accum[d_idx] = 1.0 - (1.0 - accum[d_idx]) * (1.0 - a);
            }
        }
    }
    let mut out = Vec::with_capacity(accum.len() * 4);
    for a in accum {
        let v = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        out.extend_from_slice(&[v, v, v, 255]);
    }
    out
}

fn render_composite_canvas(
    layers: &[(&Asset2dLayerInput, AssetPixels)],
    w: u32,
    h: u32,
) -> Vec<u8> {
    let mut canvas = Vec::with_capacity((w as usize) * (h as usize) * 4);
    for y in 0..h {
        for x in 0..w {
            let chk = checker_pixel(x, y);
            canvas.extend_from_slice(&[chk[0], chk[1], chk[2], 255]);
        }
    }
    for (_, px) in layers {
        let b = px.geometry.source_bounds;
        let src = resize_to_bounds(px, b.width, b.height);
        for dy in 0..b.height {
            for dx in 0..b.width {
                let s_idx = ((dy * b.width + dx) * 4) as usize;
                let d_idx = (((b.y + dy) * w + (b.x + dx)) * 4) as usize;
                let a = u32::from(src[s_idx + 3]);
                if a == 0 {
                    continue;
                }
                let inv = 255 - a;
                for c in 0..3 {
                    let fg_term = match px.alpha_mode {
                        AlphaMode::Straight => u32::from(src[s_idx + c]) * a,
                        AlphaMode::Premultiplied => u32::from(src[s_idx + c]) * 255,
                    };
                    let blended = (fg_term + u32::from(canvas[d_idx + c]) * inv) / 255;
                    canvas[d_idx + c] = blended.min(255) as u8;
                }
            }
        }
    }
    canvas
}

fn resize_to_bounds(px: &AssetPixels, target_w: u32, target_h: u32) -> Vec<u8> {
    if (px.geometry.output_width, px.geometry.output_height) == (target_w, target_h) {
        return px.rgba.clone();
    }
    let Some(buf) = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(
        px.geometry.output_width,
        px.geometry.output_height,
        px.rgba.clone(),
    ) else {
        return vec![0u8; (target_w as usize) * (target_h as usize) * 4];
    };
    image::imageops::resize(&buf, target_w, target_h, FilterType::Triangle).into_raw()
}
