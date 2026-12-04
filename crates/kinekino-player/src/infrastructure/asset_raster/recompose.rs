//! A2D-12 recomposition verification onto original sRGB8 + alpha canvas.
use super::*;
use crate::application::asset_generation::{RecompositionMetrics, RecompositionMode};
use crate::domain::api_values::DecimalU64;

fn premult_pixel(pixel: &[u8], mode: AlphaMode) -> [u8; 4] {
    match mode {
        AlphaMode::Premultiplied => [pixel[0], pixel[1], pixel[2], pixel[3]],
        AlphaMode::Straight => {
            let a = u32::from(pixel[3]);
            [
                ((u32::from(pixel[0]) * a + 127) / 255) as u8,
                ((u32::from(pixel[1]) * a + 127) / 255) as u8,
                ((u32::from(pixel[2]) * a + 127) / 255) as u8,
                pixel[3],
            ]
        }
    }
}

fn srgb_lut() -> [f32; 256] {
    let mut lut = [0_f32; 256];
    for (idx, entry) in lut.iter_mut().enumerate() {
        *entry = linear(idx as u8);
    }
    lut
}

fn expected_layer_alpha(
    source: SourcePixels<'_>,
    transform: AssetTransform,
    kind: LayerKind,
    control: &dyn MutationControl,
) -> Result<(Vec<u8>, Option<PixelCrop>), ApiError> {
    let mut mask: Vec<u8> = source
        .mask
        .iter()
        .map(|v| {
            if *v <= transform.mask_threshold {
                0
            } else {
                *v
            }
        })
        .collect();
    if transform.feather_radius > 0 {
        mask = feather::apply(
            &mask,
            source.width,
            source.height,
            transform.feather_radius,
            control,
        )?;
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (source.width, source.height, 0_u32, 0_u32);
    for (y, row) in mask.chunks_exact_mut(source.width as usize).enumerate() {
        control.checkpoint()?;
        for (x, value) in row.iter_mut().enumerate() {
            if kind == LayerKind::Background {
                *value = 255 - *value;
            }
            let idx = y * source.width as usize + x;
            *value = ((u32::from(*value) * u32::from(source.rgba[idx * 4 + 3]) + 127) / 255) as u8;
            if *value > 0 {
                min_x = min_x.min(x as u32);
                min_y = min_y.min(y as u32);
                max_x = max_x.max(x as u32 + 1);
                max_y = max_y.max(y as u32 + 1);
            }
        }
    }
    let tight = (min_x < max_x && min_y < max_y).then_some(PixelCrop {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    });
    Ok((mask, tight))
}

fn check_layer_bounds(
    source: SourcePixels<'_>,
    layer: &AssetPixels,
    transform: AssetTransform,
    tight: Option<PixelCrop>,
) -> bool {
    let Ok(expected) = geometry(
        transform,
        source.width,
        source.height,
        layer.geometry.source_bounds,
    ) else {
        return false;
    };
    let Ok(out_count) = pixel_count(expected.output_width, expected.output_height) else {
        return false;
    };
    if layer.geometry != expected
        || layer.rgba.len() != out_count * 4
        || layer.mask.len() != out_count
        || layer.alpha_mode != transform.alpha_mode
        || layer.color != transform.color
    {
        return false;
    }
    if transform.trim && Some(layer.geometry.source_bounds) != tight {
        return false;
    }
    true
}

fn resample_premult(
    rgba: &[u8],
    alpha_override: Option<&[u8]>,
    mode: AlphaMode,
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
) -> Result<Vec<u8>, ApiError> {
    let lut = srgb_lut();
    let count = pixel_count(src_w, src_h).map_err(invalid)?;
    let mut associated = Vec::with_capacity(count * 4);
    for idx in 0..count {
        let p = &rgba[idx * 4..idx * 4 + 4];
        let a_byte = alpha_override.map_or(p[3], |a| a[idx]);
        let a = f32::from(a_byte) / 255.0;
        for c in 0..3 {
            let straight = match mode {
                AlphaMode::Straight => p[c],
                AlphaMode::Premultiplied => {
                    if p[3] == 0 {
                        0
                    } else {
                        ((u32::from(p[c]) * 255 + u32::from(p[3]) / 2) / u32::from(p[3])).min(255)
                            as u8
                    }
                }
            };
            associated.push(lut[straight as usize] * a);
        }
        associated.push(a);
    }
    let buf = ImageBuffer::<Rgba<f32>, Vec<f32>>::from_raw(src_w, src_h, associated)
        .ok_or_else(|| invalid("Recomposition buffer dimension mismatch"))?;
    let resized = if (src_w, src_h) == (dst_w, dst_h) {
        buf
    } else {
        resize(&buf, dst_w, dst_h, FilterType::Lanczos3)
    };
    let mut out = Vec::with_capacity(dst_w as usize * dst_h as usize * 4);
    for pixel in resized.as_raw().as_chunks::<4>().0 {
        let alpha = pixel[3].clamp(0.0, 1.0);
        let alpha_byte = (alpha * 255.0).round() as u8;
        for channel in &pixel[..3] {
            let straight = if alpha_byte == 0 {
                0
            } else {
                encoded(channel.clamp(0.0, alpha) / alpha)
            };
            out.push(((u32::from(straight) * u32::from(alpha_byte) + 127) / 255) as u8);
        }
        out.push(alpha_byte);
    }
    Ok(out)
}

fn add_crop_to_canvas(
    canvas: &mut [u16],
    canvas_w: u32,
    bounds: PixelCrop,
    crop_premult: &[u8],
    expected_alpha: &[u8],
    max_layer_alpha_diff: &mut u8,
) {
    for dy in 0..bounds.height {
        for dx in 0..bounds.width {
            let src_idx = (dy * bounds.width + dx) as usize;
            let dst_idx = ((bounds.y + dy) * canvas_w + (bounds.x + dx)) as usize;
            for c in 0..4 {
                canvas[dst_idx * 4 + c] += u16::from(crop_premult[src_idx * 4 + c]);
            }
            let diff = crop_premult[src_idx * 4 + 3].abs_diff(expected_alpha[dst_idx]);
            *max_layer_alpha_diff = (*max_layer_alpha_diff).max(diff);
        }
    }
}

fn add_original_complement(canvas: &mut [u16], source_rgba: &[u8], comp_alpha: &[u8]) {
    for (idx, a) in comp_alpha.iter().enumerate() {
        let p = &source_rgba[idx * 4..idx * 4 + 4];
        let a32 = u32::from(*a);
        for c in 0..3 {
            canvas[idx * 4 + c] += ((u32::from(p[c]) * a32 + 127) / 255) as u16;
        }
        canvas[idx * 4 + 3] += u16::from(*a);
    }
}

fn diff_premult_buffers(
    actual: &[u16],
    expected_premult: &[u8],
    pixel_count_total: usize,
    rgb_tol: u8,
    alpha_tol: u8,
) -> (u8, u8, u64, u64) {
    let mut max_rgb = 0_u8;
    let mut max_alpha = 0_u8;
    let mut sum_abs = 0_u64;
    let mut mismatched = 0_u64;
    for idx in 0..pixel_count_total {
        let mut p_rgb = 0_u8;
        for c in 0..3 {
            let a = actual[idx * 4 + c].min(255) as u8;
            let d = a.abs_diff(expected_premult[idx * 4 + c]);
            p_rgb = p_rgb.max(d);
            sum_abs += u64::from(d);
        }
        let a_byte = actual[idx * 4 + 3].min(255) as u8;
        let a_diff = a_byte.abs_diff(expected_premult[idx * 4 + 3]);
        sum_abs += u64::from(a_diff);
        max_rgb = max_rgb.max(p_rgb);
        max_alpha = max_alpha.max(a_diff);
        if p_rgb > rgb_tol || a_diff > alpha_tol {
            mismatched += 1;
        }
    }
    let denom = (pixel_count_total as u64 * 4).max(1);
    let mean_millionths = (sum_abs * 1_000_000) / denom;
    (max_rgb, max_alpha, mean_millionths, mismatched)
}

fn crop_original_rgba(source: SourcePixels<'_>, bounds: PixelCrop, alpha_mask: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity((bounds.width * bounds.height * 4) as usize);
    for dy in 0..bounds.height {
        for dx in 0..bounds.width {
            let idx = ((bounds.y + dy) * source.width + (bounds.x + dx)) as usize;
            out.extend_from_slice(&source.rgba[idx * 4..idx * 4 + 3]);
            out.push(alpha_mask[idx]);
        }
    }
    out
}

fn scaled_layer_diff(
    source: SourcePixels<'_>,
    layer: &AssetPixels,
    expected_alpha: &[u8],
) -> Result<(u8, u8, u64, u64), ApiError> {
    let bounds = layer.geometry.source_bounds;
    let out_w = layer.geometry.output_width;
    let out_h = layer.geometry.output_height;
    let (actual_premult, expected_premult, n_pixels) =
        if out_w >= bounds.width && out_h >= bounds.height {
            let unscaled = resample_premult(
                &layer.rgba,
                None,
                layer.alpha_mode,
                out_w,
                out_h,
                bounds.width,
                bounds.height,
            )?;
            let expected_crop = crop_original_rgba(source, bounds, expected_alpha);
            let mut expected = Vec::with_capacity(expected_crop.len());
            for px in expected_crop.as_chunks::<4>().0 {
                expected.extend_from_slice(&premult_pixel(px, AlphaMode::Straight));
            }
            (unscaled, expected, (bounds.width * bounds.height) as usize)
        } else {
            let expected_crop = crop_original_rgba(source, bounds, expected_alpha);
            let downscaled_expected = resample_premult(
                &expected_crop,
                None,
                AlphaMode::Straight,
                bounds.width,
                bounds.height,
                out_w,
                out_h,
            )?;
            let mut actual = Vec::with_capacity(layer.rgba.len());
            for px in layer.rgba.as_chunks::<4>().0 {
                actual.extend_from_slice(&premult_pixel(px, layer.alpha_mode));
            }
            (actual, downscaled_expected, (out_w * out_h) as usize)
        };
    let actual_u16: Vec<u16> = actual_premult.into_iter().map(u16::from).collect();
    Ok(diff_premult_buffers(
        &actual_u16,
        &expected_premult,
        n_pixels,
        32,
        32,
    ))
}

fn verify_identity(
    source: SourcePixels<'_>,
    mode: RecompositionMode,
    fg: Option<(&AssetPixels, AssetTransform)>,
    bg: Option<(&AssetPixels, AssetTransform)>,
    exp_fg_alpha: &[u8],
    exp_bg_alpha: &[u8],
) -> RecompositionMetrics {
    let count = (source.width as usize) * (source.height as usize);
    let mut canvas = vec![0_u16; count * 4];
    let mut layer_alpha_diff = 0_u8;
    if let Some((layer, _)) = fg {
        let premult: Vec<u8> = layer
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| premult_pixel(p, layer.alpha_mode))
            .collect();
        add_crop_to_canvas(
            &mut canvas,
            source.width,
            layer.geometry.source_bounds,
            &premult,
            exp_fg_alpha,
            &mut layer_alpha_diff,
        );
    } else {
        add_original_complement(&mut canvas, source.rgba, exp_fg_alpha);
    }
    if let Some((layer, _)) = bg {
        let premult: Vec<u8> = layer
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| premult_pixel(p, layer.alpha_mode))
            .collect();
        add_crop_to_canvas(
            &mut canvas,
            source.width,
            layer.geometry.source_bounds,
            &premult,
            exp_bg_alpha,
            &mut layer_alpha_diff,
        );
    } else {
        add_original_complement(&mut canvas, source.rgba, exp_bg_alpha);
    }
    let expected_orig: Vec<u8> = source
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| premult_pixel(p, AlphaMode::Straight))
        .collect();
    let (max_rgb_diff, canvas_alpha_diff, mean_millionths, mismatched) =
        diff_premult_buffers(&canvas, &expected_orig, count, 2, 1);
    let max_alpha_diff = canvas_alpha_diff.max(layer_alpha_diff);
    let passed = max_rgb_diff <= 2 && max_alpha_diff <= 1;
    RecompositionMetrics {
        mode,
        scale_is_identity: true,
        bounds_verified: true,
        max_rgb_diff,
        max_alpha_diff,
        mean_abs_diff_millionths: DecimalU64(mean_millionths),
        mismatched_pixel_count: DecimalU64(mismatched),
        tolerance_max_channel_diff: 2,
        passed,
        failure_reason: (!passed).then(|| {
            format!(
                "1x recomposition exceeded tolerance: max_rgb_diff={max_rgb_diff}, max_alpha_diff={max_alpha_diff}"
            )
        }),
    }
}

fn verify_scaled(
    source: SourcePixels<'_>,
    mode: RecompositionMode,
    fg: Option<(&AssetPixels, AssetTransform)>,
    bg: Option<(&AssetPixels, AssetTransform)>,
    exp_fg_alpha: &[u8],
    exp_bg_alpha: &[u8],
) -> Result<RecompositionMetrics, ApiError> {
    let mut max_rgb = 0_u8;
    let mut max_alpha = 0_u8;
    let mut sum_mean = 0_u64;
    let mut layers_checked = 0_u64;
    let mut mismatched = 0_u64;
    if let Some((layer, _)) = fg {
        let (r, a, m, mm) = scaled_layer_diff(source, layer, exp_fg_alpha)?;
        max_rgb = max_rgb.max(r);
        max_alpha = max_alpha.max(a);
        sum_mean += m;
        mismatched += mm;
        layers_checked += 1;
    }
    if let Some((layer, _)) = bg {
        let (r, a, m, mm) = scaled_layer_diff(source, layer, exp_bg_alpha)?;
        max_rgb = max_rgb.max(r);
        max_alpha = max_alpha.max(a);
        sum_mean += m;
        mismatched += mm;
        layers_checked += 1;
    }
    let mean_millionths = sum_mean / layers_checked.max(1);
    let passed = mean_millionths <= 32_000_000;
    Ok(RecompositionMetrics {
        mode,
        scale_is_identity: false,
        bounds_verified: true,
        max_rgb_diff: max_rgb,
        max_alpha_diff: max_alpha,
        mean_abs_diff_millionths: DecimalU64(mean_millionths),
        mismatched_pixel_count: DecimalU64(mismatched),
        tolerance_max_channel_diff: 32,
        passed,
        failure_reason: (!passed).then(|| {
            format!(
                "Scaled recomposition mean_abs_diff_millionths={mean_millionths} exceeded limit"
            )
        }),
    })
}

pub fn verify_recomposition(
    source: SourcePixels<'_>,
    fallback_transform: AssetTransform,
    fg: Option<(&AssetPixels, AssetTransform)>,
    bg: Option<(&AssetPixels, AssetTransform)>,
    control: &dyn MutationControl,
) -> Result<RecompositionMetrics, ApiError> {
    let count = pixel_count(source.width, source.height).map_err(invalid)?;
    if source.rgba.len() != count * 4 || source.mask.len() != count {
        return Err(invalid("Source RGBA/mask dimensions differ"));
    }
    if fg.is_none() && bg.is_none() {
        return Err(invalid("At least one rendered layer required"));
    }
    control.checkpoint()?;
    let mode = if fg.is_some() && bg.is_some() {
        RecompositionMode::ComplementaryLayers
    } else {
        RecompositionMode::SingleLayerOverOriginalComplement
    };
    let ref_transform = fg.map_or(fallback_transform, |(_, t)| t);
    let (exp_fg_alpha, tight_fg) =
        expected_layer_alpha(source, ref_transform, LayerKind::Foreground, control)?;
    let bg_transform = bg.map_or(ref_transform, |(_, t)| t);
    let (exp_bg_alpha, tight_bg) =
        expected_layer_alpha(source, bg_transform, LayerKind::Background, control)?;

    let mut bounds_verified = true;
    let mut scale_is_identity = true;
    if let Some((layer, t)) = fg {
        bounds_verified &= check_layer_bounds(source, layer, t, tight_fg);
        scale_is_identity &= t.scale.relation() == ScaleRelation::Identity;
    }
    if let Some((layer, t)) = bg {
        bounds_verified &= check_layer_bounds(source, layer, t, tight_bg);
        scale_is_identity &= t.scale.relation() == ScaleRelation::Identity;
    }
    if !bounds_verified {
        return Ok(RecompositionMetrics {
            mode,
            scale_is_identity,
            bounds_verified: false,
            max_rgb_diff: 255,
            max_alpha_diff: 255,
            mean_abs_diff_millionths: DecimalU64(255_000_000),
            mismatched_pixel_count: DecimalU64(count as u64),
            tolerance_max_channel_diff: if scale_is_identity { 2 } else { 32 },
            passed: false,
            failure_reason: Some("Layer bounds or geometry mismatch against source mask".into()),
        });
    }
    if scale_is_identity {
        Ok(verify_identity(
            source,
            mode,
            fg,
            bg,
            &exp_fg_alpha,
            &exp_bg_alpha,
        ))
    } else {
        verify_scaled(source, mode, fg, bg, &exp_fg_alpha, &exp_bg_alpha)
    }
}
