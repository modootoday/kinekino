//! Deterministic local subject mask refinement, contour/coverage calculation, and preview rendering.
use crate::{
    application::{
        api::{ApiError, ErrorCode},
        workspace_read::{MaskReviewState, PixelPoint},
    },
    domain::{
        frame_capture::{MAX_FRAME_PNG_BYTES, is_absolute_local_path},
        identifiers::valid_sha256,
    },
    infrastructure::{
        content_digest,
        projection::png_io::{
            check_png_stream, decode_mask_alpha, encode_gray8_png, read_verified_png,
        },
        snapshot_export,
    },
};
use kinekino_inference::executor::extract_polygon_px;
use std::{io::Cursor, path::Path};

const MAX_PREVIEW_EDGE: u32 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskStrokeTool {
    Pointer,
    IncludePoint,
    ExcludePoint,
    BrushAdd,
    Eraser,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskStroke {
    pub tool: MaskStrokeTool,
    pub points: Vec<PixelPoint>,
    pub radius_px: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewRaster {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct RefineMaskInput {
    pub source_path: String,
    pub expected_source_sha256: Option<String>,
    pub base_mask_path: Option<String>,
    pub output_mask_path: Option<String>,
    pub strokes: Vec<MaskStroke>,
    pub show_outline: bool,
}

#[derive(Debug, Clone)]
pub struct RefineMaskResult {
    pub source_path: String,
    pub source_sha256: String,
    pub width_px: u32,
    pub height_px: u32,
    pub coverage: f64,
    pub polygon_px: Option<Vec<PixelPoint>>,
    pub bounds_px: Option<(i32, i32, u32, u32)>,
    pub output_mask_path: Option<String>,
    pub output_mask_sha256: Option<String>,
    pub output_mask_bytes: Option<u64>,
    pub review_state: MaskReviewState,
    pub preview_original: PreviewRaster,
    pub preview_mask: PreviewRaster,
    pub preview_composite: PreviewRaster,
}

pub fn refine_mask(input: &RefineMaskInput) -> Result<RefineMaskResult, ApiError> {
    validate_png_input(&input.source_path, "Source PNG")?;
    if let Some(sha) = &input.expected_source_sha256
        && !valid_sha256(sha)
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Expected source SHA256 must be canonical lowercase hexadecimal",
        ));
    }
    let (src_bytes, source_sha256) = read_verified_png(
        &input.source_path,
        input.expected_source_sha256.as_deref(),
        "Source PNG",
    )?;
    check_png_stream(&src_bytes).map_err(|m| ApiError::new(ErrorCode::InvalidArgument, m))?;
    let (width_px, height_px) =
        snapshot_export::inspect_static_png_with_pixel_bytes(&src_bytes, 16)?;
    let src_rgba = decode_rgba8(&src_bytes, width_px, height_px)?;

    let total_px = (width_px as usize) * (height_px as usize);
    let mut alpha = match &input.base_mask_path {
        Some(mask_path) if !mask_path.trim().is_empty() => {
            validate_png_input(mask_path, "Base mask PNG")?;
            let (mask_bytes, _) = read_verified_png(mask_path, None, "Base mask PNG")?;
            decode_mask_alpha(&mask_bytes, width_px, height_px)?
        }
        _ => vec![0u8; total_px],
    };

    for stroke in &input.strokes {
        apply_stroke(&mut alpha, width_px, height_px, stroke);
    }

    let fg_count = alpha.iter().filter(|&&v| v > 0).count();
    let coverage = (fg_count as f64) / (total_px.max(1) as f64);
    let polygon_px = extract_polygon_px(&alpha, width_px, height_px).map(|pts| {
        pts.into_iter()
            .map(|p| PixelPoint { x: p.x, y: p.y })
            .collect()
    });
    let bounds_px = compute_bounds(&alpha, width_px, height_px);
    let (preview_original, preview_mask, preview_composite) =
        render_subject_previews(&src_rgba, &alpha, width_px, height_px, input.show_outline);

    let (output_mask_path, output_mask_sha256, output_mask_bytes) = match &input.output_mask_path {
        Some(out_path) if !out_path.trim().is_empty() => {
            validate_new_output(&input.source_path, out_path)?;
            let encoded = encode_gray8_png(&alpha, width_px, height_px)?;
            let (bytes, sha) =
                content_digest::sha256(&mut Cursor::new(&encoded), MAX_FRAME_PNG_BYTES)?;
            kinekino_core::file_publication::publish(out_path, &encoded)?;
            (Some(out_path.clone()), Some(sha), Some(bytes))
        }
        _ => (None, None, None),
    };

    Ok(RefineMaskResult {
        source_path: input.source_path.clone(),
        source_sha256,
        width_px,
        height_px,
        coverage,
        polygon_px,
        bounds_px,
        output_mask_path,
        output_mask_sha256,
        output_mask_bytes,
        review_state: MaskReviewState::Unreviewed,
        preview_original,
        preview_mask,
        preview_composite,
    })
}

pub fn render_subject_previews_from_paths(
    source_path: &str,
    mask_path: &str,
    show_outline: bool,
) -> Result<(PreviewRaster, PreviewRaster, PreviewRaster), ApiError> {
    let (src_bytes, _) = read_verified_png(source_path, None, "Source PNG")?;
    let (w, h) = snapshot_export::inspect_static_png_with_pixel_bytes(&src_bytes, 16)?;
    let src_rgba = decode_rgba8(&src_bytes, w, h)?;
    let (mask_bytes, _) = read_verified_png(mask_path, None, "Mask PNG")?;
    let alpha = decode_mask_alpha(&mask_bytes, w, h)?;
    Ok(render_subject_previews(
        &src_rgba,
        &alpha,
        w,
        h,
        show_outline,
    ))
}

pub fn render_subject_previews(
    src_rgba: &[u8],
    alpha: &[u8],
    w: u32,
    h: u32,
    show_outline: bool,
) -> (PreviewRaster, PreviewRaster, PreviewRaster) {
    let total = (w as usize) * (h as usize);
    let mut mask_rgba = Vec::with_capacity(total * 4);
    let mut comp_rgba = Vec::with_capacity(total * 4);
    for y in 0..h as usize {
        for x in 0..w as usize {
            let idx = y * (w as usize) + x;
            let a = alpha[idx];
            mask_rgba.extend_from_slice(&[a, a, a, 255]);
            let px = &src_rgba[idx * 4..idx * 4 + 4];
            let on_edge = show_outline && a > 0 && is_boundary(alpha, w as usize, h as usize, x, y);
            if on_edge {
                comp_rgba.extend_from_slice(&[34, 211, 238, 255]);
            } else if a > 0 {
                let af = u32::from(a);
                let bg = 255 - af;
                let r = ((u32::from(px[0]) * af + (u32::from(px[0]) * 35 / 100) * bg) / 255) as u8;
                let g = ((u32::from(px[1]) * af + (u32::from(px[1]) * 35 / 100) * bg) / 255) as u8;
                let b = ((u32::from(px[2]) * af + (u32::from(px[2]) * 35 / 100) * bg) / 255) as u8;
                comp_rgba.extend_from_slice(&[r, g, b, 255]);
            } else {
                comp_rgba.extend_from_slice(&[
                    (u16::from(px[0]) * 35 / 100) as u8,
                    (u16::from(px[1]) * 35 / 100) as u8,
                    (u16::from(px[2]) * 35 / 100) as u8,
                    255,
                ]);
            }
        }
    }
    (
        downsample_rgba(src_rgba, w, h),
        downsample_rgba(&mask_rgba, w, h),
        downsample_rgba(&comp_rgba, w, h),
    )
}

pub(crate) fn downsample_rgba(rgba: &[u8], w: u32, h: u32) -> PreviewRaster {
    if w.max(h) <= MAX_PREVIEW_EDGE {
        return PreviewRaster {
            width: w,
            height: h,
            rgba: rgba.to_vec(),
        };
    }
    let scale = f64::from(MAX_PREVIEW_EDGE) / f64::from(w.max(h));
    let pw = ((f64::from(w) * scale).round() as u32).max(1);
    let ph = ((f64::from(h) * scale).round() as u32).max(1);
    let mut out = Vec::with_capacity((pw as usize) * (ph as usize) * 4);
    for oy in 0..ph {
        let sy = ((u64::from(oy) * u64::from(h)) / u64::from(ph)).min(u64::from(h - 1)) as usize;
        for ox in 0..pw {
            let sx =
                ((u64::from(ox) * u64::from(w)) / u64::from(pw)).min(u64::from(w - 1)) as usize;
            let idx = (sy * (w as usize) + sx) * 4;
            out.extend_from_slice(&rgba[idx..idx + 4]);
        }
    }
    PreviewRaster {
        width: pw,
        height: ph,
        rgba: out,
    }
}

fn is_boundary(alpha: &[u8], w: usize, h: usize, x: usize, y: usize) -> bool {
    x == 0
        || y == 0
        || x + 1 == w
        || y + 1 == h
        || alpha[y * w + (x - 1)] == 0
        || alpha[y * w + (x + 1)] == 0
        || alpha[(y - 1) * w + x] == 0
        || alpha[(y + 1) * w + x] == 0
}

fn apply_stroke(alpha: &mut [u8], w: u32, h: u32, stroke: &MaskStroke) {
    let val = match stroke.tool {
        MaskStrokeTool::Pointer => return,
        MaskStrokeTool::IncludePoint | MaskStrokeTool::BrushAdd => 255u8,
        MaskStrokeTool::ExcludePoint | MaskStrokeTool::Eraser => 0u8,
    };
    if stroke.points.is_empty() {
        return;
    }
    let r = stroke.radius_px.clamp(1, 64) as i32;
    for pair in stroke.points.windows(2) {
        stamp_segment(alpha, w, h, pair[0], pair[1], r, val);
    }
    if stroke.points.len() == 1 {
        stamp_disc(alpha, w, h, stroke.points[0].x, stroke.points[0].y, r, val);
    }
}

fn stamp_segment(alpha: &mut [u8], w: u32, h: u32, a: PixelPoint, b: PixelPoint, r: i32, val: u8) {
    if w == 0 || h == 0 {
        return;
    }
    let (ax, ay) = (i64::from(a.x), i64::from(a.y));
    let (bx, by) = (i64::from(b.x), i64::from(b.y));
    let dx = bx - ax;
    let dy = by - ay;
    let steps = dx.abs().max(dy.abs()).max(1);
    let r64 = i64::from(r);
    let (x_lo, x_hi) = axis_step_bounds(ax, dx, steps, -r64, i64::from(w) - 1 + r64);
    let (y_lo, y_hi) = axis_step_bounds(ay, dy, steps, -r64, i64::from(h) - 1 + r64);
    let step_lo = x_lo.max(y_lo).max(0);
    let step_hi = x_hi.min(y_hi).min(i128::from(steps));
    if step_lo > step_hi {
        return;
    }
    let steps_128 = i128::from(steps);
    for step in step_lo..=step_hi {
        let x = (i128::from(ax) + (i128::from(dx) * step) / steps_128) as i64;
        let y = (i128::from(ay) + (i128::from(dy) * step) / steps_128) as i64;
        stamp_disc_i64(alpha, w, h, x, y, r64, val);
    }
}

fn axis_step_bounds(a: i64, d: i64, steps: i64, min_b: i64, max_b: i64) -> (i128, i128) {
    let steps_128 = i128::from(steps);
    if d == 0 {
        return if a < min_b || a > max_b {
            (1, 0)
        } else {
            (0, steps_128)
        };
    }
    let (min_m, max_m) = (i128::from(min_b) - 1, i128::from(max_b) + 1);
    let (a128, d128) = (i128::from(a), i128::from(d));
    if d128 > 0 {
        let lo = if min_m > a128 {
            ((min_m - a128) * steps_128) / d128
        } else {
            0
        };
        let hi = if max_m < a128 {
            -1
        } else {
            ((max_m - a128) * steps_128) / d128 + 1
        };
        (lo, hi)
    } else {
        let ad = -d128;
        let lo = if a128 > max_m {
            ((a128 - max_m) * steps_128) / ad
        } else {
            0
        };
        let hi = if a128 < min_m {
            -1
        } else {
            ((a128 - min_m) * steps_128) / ad + 1
        };
        (lo, hi)
    }
}

fn stamp_disc(alpha: &mut [u8], w: u32, h: u32, cx: i32, cy: i32, r: i32, val: u8) {
    stamp_disc_i64(alpha, w, h, i64::from(cx), i64::from(cy), i64::from(r), val);
}

fn stamp_disc_i64(alpha: &mut [u8], w: u32, h: u32, cx: i64, cy: i64, r: i64, val: u8) {
    if w == 0 || h == 0 {
        return;
    }
    let (wi, hi) = (i64::from(w), i64::from(h));
    let min_x = (cx - r).max(0);
    let max_x = (cx + r).min(wi - 1);
    let min_y = (cy - r).max(0);
    let max_y = (cy + r).min(hi - 1);
    let r_sq = r * r;
    for y in min_y..=max_y {
        let dy = y - cy;
        for x in min_x..=max_x {
            let dx = x - cx;
            if dx * dx + dy * dy <= r_sq {
                alpha[(y as usize) * (w as usize) + (x as usize)] = val;
            }
        }
    }
}

fn compute_bounds(alpha: &[u8], w: u32, h: u32) -> Option<(i32, i32, u32, u32)> {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0u32, 0u32);
    for y in 0..h {
        for x in 0..w {
            if alpha[(y as usize) * (w as usize) + (x as usize)] > 0 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x + 1);
                max_y = max_y.max(y + 1);
            }
        }
    }
    (min_x < max_x && min_y < max_y)
        .then(|| (min_x as i32, min_y as i32, max_x - min_x, max_y - min_y))
}

fn validate_png_input(path: &str, label: &str) -> Result<(), ApiError> {
    if !is_absolute_local_path(path) || !path.to_ascii_lowercase().ends_with(".png") {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            format!("{label} must be an absolute local .png path"),
        ));
    }
    Ok(())
}

fn validate_new_output(source_path: &str, out_path: &str) -> Result<(), ApiError> {
    validate_png_input(out_path, "Output mask PNG")?;
    let src_canon = Path::new(source_path)
        .canonicalize()
        .map_err(kinekino_core::file_publication::io_error)?;
    let out = Path::new(out_path);
    if out.symlink_metadata().is_ok() {
        return Err(ApiError::new(
            ErrorCode::RevisionConflict,
            "Output mask already exists; choose a new path",
        ));
    }
    let parent = out
        .parent()
        .ok_or_else(|| {
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Output must name a new PNG file",
            )
        })?
        .canonicalize()
        .map_err(kinekino_core::file_publication::io_error)?;
    if parent.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Network PNG outputs are unsupported",
        ));
    }
    if let Some(name) = out.file_name()
        && parent.join(name) == src_canon
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Output mask must be a distinct new .png path",
        ));
    }
    Ok(())
}

fn decode_rgba8(bytes: &[u8], w: u32, h: u32) -> Result<Vec<u8>, ApiError> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map_err(|e| {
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
    Ok(rgba.into_raw())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn write_test_png(path: &Path, w: u32, h: u32) {
        let mut bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut bytes, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            writer
                .write_image_data(&vec![128u8; (w as usize) * (h as usize) * 4])
                .unwrap();
            writer.finish().unwrap();
        }
        let mut f = std::fs::File::create(path).unwrap();
        f.write_all(&bytes).unwrap();
    }

    #[test]
    fn refine_empty_mask_and_full_erase_do_not_panic_and_zero_coverage() {
        let dir = std::env::temp_dir().join(format!(
            "kk-refine-empty-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.png");
        write_test_png(&src, 16, 16);

        let empty = refine_mask(&RefineMaskInput {
            source_path: src.to_string_lossy().into_owned(),
            expected_source_sha256: None,
            base_mask_path: None,
            output_mask_path: None,
            strokes: Vec::new(),
            show_outline: true,
        })
        .unwrap();
        assert_eq!(empty.coverage, 0.0);
        assert!(empty.bounds_px.is_none());
        assert!(empty.polygon_px.is_none());

        let erased = refine_mask(&RefineMaskInput {
            source_path: src.to_string_lossy().into_owned(),
            expected_source_sha256: None,
            base_mask_path: None,
            output_mask_path: None,
            strokes: vec![
                MaskStroke {
                    tool: MaskStrokeTool::IncludePoint,
                    points: vec![PixelPoint { x: 8, y: 8 }],
                    radius_px: 4,
                },
                MaskStroke {
                    tool: MaskStrokeTool::ExcludePoint,
                    points: vec![PixelPoint { x: 8, y: 8 }],
                    radius_px: 12,
                },
            ],
            show_outline: true,
        })
        .unwrap();
        assert_eq!(erased.coverage, 0.0);
        assert!(erased.bounds_px.is_none());
        assert!(erased.polygon_px.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refine_extreme_i32_coordinates_do_not_panic() {
        let dir = std::env::temp_dir().join(format!(
            "kk-refine-extreme-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.png");
        write_test_png(&src, 16, 16);

        let offscreen = refine_mask(&RefineMaskInput {
            source_path: src.to_string_lossy().into_owned(),
            expected_source_sha256: None,
            base_mask_path: None,
            output_mask_path: None,
            strokes: vec![
                MaskStroke {
                    tool: MaskStrokeTool::IncludePoint,
                    points: vec![PixelPoint {
                        x: i32::MAX,
                        y: i32::MAX,
                    }],
                    radius_px: 16,
                },
                MaskStroke {
                    tool: MaskStrokeTool::IncludePoint,
                    points: vec![PixelPoint {
                        x: i32::MIN,
                        y: i32::MIN,
                    }],
                    radius_px: 16,
                },
                MaskStroke {
                    tool: MaskStrokeTool::BrushAdd,
                    points: vec![
                        PixelPoint {
                            x: i32::MIN,
                            y: i32::MIN,
                        },
                        PixelPoint {
                            x: i32::MIN + 5,
                            y: i32::MIN + 5,
                        },
                    ],
                    radius_px: 8,
                },
            ],
            show_outline: true,
        })
        .unwrap();
        assert_eq!(offscreen.coverage, 0.0);
        assert!(offscreen.bounds_px.is_none());

        let crossing = refine_mask(&RefineMaskInput {
            source_path: src.to_string_lossy().into_owned(),
            expected_source_sha256: None,
            base_mask_path: None,
            output_mask_path: None,
            strokes: vec![MaskStroke {
                tool: MaskStrokeTool::BrushAdd,
                points: vec![
                    PixelPoint { x: i32::MIN, y: 8 },
                    PixelPoint { x: i32::MAX, y: 8 },
                ],
                radius_px: 2,
            }],
            show_outline: true,
        })
        .unwrap();
        assert!(crossing.coverage > 0.0);
        assert!(crossing.bounds_px.is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
