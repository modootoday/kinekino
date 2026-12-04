//! RED tests for A2D-12 recomposition and A2D-06/07/09 domain helpers.
use super::*;
use crate::application::asset_generation::RecompositionMode;
use crate::domain::asset_generation::{
    AssetTransform, NormalizedPivot, PivotPreset, PixelScale, ScaleRelation,
};

struct Control;
impl MutationControl for Control {
    fn checkpoint(&self) -> Result<(), ApiError> {
        Ok(())
    }
}

fn base_transform(alpha_mode: AlphaMode) -> AssetTransform {
    AssetTransform {
        trim: true,
        mask_threshold: 0,
        feather_radius: 1,
        scale: PixelScale {
            numerator: 1,
            denominator: 1,
        },
        pivot: NormalizedPivot::from_preset(PivotPreset::Center).unwrap(),
        alpha_mode,
        color: AssetColor::Srgb,
    }
}

fn synthetic_frame() -> (u32, u32, Vec<u8>, Vec<u8>) {
    let (w, h) = (8_u32, 8_u32);
    let mut rgba = vec![0_u8; (w * h * 4) as usize];
    let mut mask = vec![0_u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let r = ((x * 32) + 16).min(255) as u8;
            let g = ((y * 28) + 20).min(255) as u8;
            let b = 200_u8;
            let a = if (1..7).contains(&x) && (1..7).contains(&y) {
                255
            } else {
                200
            };
            rgba[idx * 4..idx * 4 + 4].copy_from_slice(&[r, g, b, a]);
            mask[idx] = if (2..6).contains(&x) && (2..6).contains(&y) {
                255
            } else {
                0
            };
        }
    }
    (w, h, rgba, mask)
}

#[test]
fn recomposition_1x_foreground_background_straight_and_premultiplied_passes_within_lsb() {
    let (w, h, rgba, mask) = synthetic_frame();
    let src = SourcePixels {
        width: w,
        height: h,
        rgba: &rgba,
        mask: &mask,
    };
    for mode in [AlphaMode::Straight, AlphaMode::Premultiplied] {
        let transform = base_transform(mode);
        let fg = render(src, transform, LayerKind::Foreground, &Control).unwrap();
        let bg = render(src, transform, LayerKind::Background, &Control).unwrap();
        let report = verify_recomposition(
            src,
            transform,
            Some((&fg, transform)),
            Some((&bg, transform)),
            &Control,
        )
        .unwrap();
        assert!(report.passed, "expected pass for {mode:?}: {report:?}");
        assert!(report.scale_is_identity);
        assert!(report.bounds_verified);
        assert!(
            report.max_rgb_diff <= 2,
            "max_rgb_diff={}",
            report.max_rgb_diff
        );
        assert!(
            report.max_alpha_diff <= 1,
            "max_alpha_diff={}",
            report.max_alpha_diff
        );
    }
}

#[test]
fn recomposition_1px_trim_offset_shift_or_inverted_mask_fails() {
    let (w, h, rgba, mask) = synthetic_frame();
    let src = SourcePixels {
        width: w,
        height: h,
        rgba: &rgba,
        mask: &mask,
    };
    let transform = base_transform(AlphaMode::Straight);
    let mut shifted_fg = render(src, transform, LayerKind::Foreground, &Control).unwrap();
    let bg = render(src, transform, LayerKind::Background, &Control).unwrap();
    shifted_fg.geometry.source_bounds.x += 1;
    let shifted = verify_recomposition(
        src,
        transform,
        Some((&shifted_fg, transform)),
        Some((&bg, transform)),
        &Control,
    )
    .unwrap();
    assert!(!shifted.passed, "1px offset shift must fail recomposition");

    let fg = render(src, transform, LayerKind::Foreground, &Control).unwrap();
    let inverted_mask: Vec<u8> = mask.iter().map(|v| 255 - *v).collect();
    let inverted_src = SourcePixels {
        width: w,
        height: h,
        rgba: &rgba,
        mask: &inverted_mask,
    };
    let inverted = verify_recomposition(
        inverted_src,
        transform,
        Some((&fg, transform)),
        Some((&bg, transform)),
        &Control,
    )
    .unwrap();
    assert!(!inverted.passed, "inverted mask must fail recomposition");
}

#[test]
fn recomposition_scaled_2x_and_half_x_preserves_alignment_and_reports_non_identity() {
    let (w, h, rgba, mask) = synthetic_frame();
    let src = SourcePixels {
        width: w,
        height: h,
        rgba: &rgba,
        mask: &mask,
    };
    for scale in [
        PixelScale {
            numerator: 2,
            denominator: 1,
        },
        PixelScale {
            numerator: 1,
            denominator: 2,
        },
    ] {
        let transform = AssetTransform {
            trim: false,
            feather_radius: 0,
            scale,
            ..base_transform(AlphaMode::Premultiplied)
        };
        let fg = render(src, transform, LayerKind::Foreground, &Control).unwrap();
        let bg = render(src, transform, LayerKind::Background, &Control).unwrap();
        let report = verify_recomposition(
            src,
            transform,
            Some((&fg, transform)),
            Some((&bg, transform)),
            &Control,
        )
        .unwrap();
        assert!(!report.scale_is_identity);
        assert!(report.bounds_verified);
        assert!(report.passed, "scale {scale:?} failed: {report:?}");
    }
}

#[test]
fn threshold_unit_pivot_preset_and_scale_relation_follow_a2d_06_07_09() {
    assert_eq!(AssetTransform::threshold_from_unit(0.0), Ok(0));
    assert_eq!(AssetTransform::threshold_from_unit(0.5), Ok(128));
    assert_eq!(AssetTransform::threshold_from_unit(1.0), Ok(255));
    for bad in [-0.01, 1.01, f64::NAN, f64::INFINITY] {
        assert!(AssetTransform::threshold_from_unit(bad).is_err());
    }

    assert_eq!(
        NormalizedPivot::from_preset(PivotPreset::Center),
        Some(NormalizedPivot {
            x: 500_000,
            y: 500_000
        })
    );
    assert_eq!(
        NormalizedPivot::from_preset(PivotPreset::Bottom),
        Some(NormalizedPivot {
            x: 500_000,
            y: 1_000_000
        })
    );
    assert_eq!(NormalizedPivot::from_preset(PivotPreset::Custom), None);

    let geom = geometry(
        base_transform(AlphaMode::Straight),
        100,
        200,
        PixelCrop {
            x: 10,
            y: 20,
            width: 40,
            height: 80,
        },
    )
    .unwrap();
    let (px, py) = geom.source_pivot_px(NormalizedPivot {
        x: 500_000,
        y: 1_000_000,
    });
    assert_eq!(px.numerator, "50000000");
    assert_eq!(px.denominator.0, 1_000_000);
    assert_eq!(py.numerator, "200000000");
    assert_eq!(py.denominator.0, 1_000_000);

    assert_eq!(
        PixelScale {
            numerator: 1,
            denominator: 1
        }
        .relation(),
        ScaleRelation::Identity
    );
    assert_eq!(
        PixelScale {
            numerator: 2,
            denominator: 1
        }
        .relation(),
        ScaleRelation::Upscale
    );
    assert_eq!(
        PixelScale {
            numerator: 1,
            denominator: 2
        }
        .relation(),
        ScaleRelation::Downscale
    );
}

#[test]
fn single_layer_over_original_complement_passes_and_catches_inverted_mask() {
    let (w, h, rgba, mask) = synthetic_frame();
    let src = SourcePixels {
        width: w,
        height: h,
        rgba: &rgba,
        mask: &mask,
    };
    let transform = base_transform(AlphaMode::Straight);
    let fg = render(src, transform, LayerKind::Foreground, &Control).unwrap();
    let ok_report =
        verify_recomposition(src, transform, Some((&fg, transform)), None, &Control).unwrap();
    assert!(ok_report.passed);
    assert_eq!(
        ok_report.mode,
        RecompositionMode::SingleLayerOverOriginalComplement
    );
    assert!(ok_report.max_rgb_diff <= 2 && ok_report.max_alpha_diff <= 1);

    let bg = render(src, transform, LayerKind::Background, &Control).unwrap();
    let wrong_fg =
        verify_recomposition(src, transform, Some((&bg, transform)), None, &Control).unwrap();
    assert!(!wrong_fg.passed);
}

fn checkerboard_frame(alpha: u8) -> (u32, u32, Vec<u8>, Vec<u8>) {
    let (w, h) = (16_u32, 16_u32);
    let mut rgba = vec![0_u8; (w * h * 4) as usize];
    let mut mask = vec![0_u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let c = if (x + y) % 2 == 0 { 255_u8 } else { 0_u8 };
            rgba[idx * 4..idx * 4 + 4].copy_from_slice(&[c, c, c, alpha]);
            mask[idx] = if (4..12).contains(&x) && (4..12).contains(&y) {
                255
            } else {
                0
            };
        }
    }
    (w, h, rgba, mask)
}

fn gradient_frame(alpha: u8) -> (u32, u32, Vec<u8>, Vec<u8>) {
    let (w, h) = (16_u32, 16_u32);
    let mut rgba = vec![0_u8; (w * h * 4) as usize];
    let mut mask = vec![0_u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let r = (16 + x * 14).min(255) as u8;
            let g = (24 + y * 13).min(255) as u8;
            let b = (240 - x * 8) as u8;
            rgba[idx * 4..idx * 4 + 4].copy_from_slice(&[r, g, b, alpha]);
            mask[idx] = if (4..12).contains(&x) && (4..12).contains(&y) {
                255
            } else {
                0
            };
        }
    }
    (w, h, rgba, mask)
}

fn shift_rgba_right_1px(layer: &mut AssetPixels) {
    let w = layer.geometry.output_width as usize;
    let h = layer.geometry.output_height as usize;
    let orig = layer.rgba.clone();
    for y in 0..h {
        for x in 0..w {
            let src_x = x.saturating_sub(1);
            let dst = (y * w + x) * 4;
            let src = (y * w + src_x) * 4;
            layer.rgba[dst..dst + 4].copy_from_slice(&orig[src..src + 4]);
        }
    }
}

#[test]
fn recomposition_scaled_2x_checkerboard_straight_and_premultiplied_passes() {
    let scale = PixelScale {
        numerator: 2,
        denominator: 1,
    };
    for alpha in [255_u8, 1_u8] {
        let (w, h, rgba, mask) = checkerboard_frame(alpha);
        let src = SourcePixels {
            width: w,
            height: h,
            rgba: &rgba,
            mask: &mask,
        };
        for mode in [AlphaMode::Straight, AlphaMode::Premultiplied] {
            if alpha == 1 && mode != AlphaMode::Straight {
                continue;
            }
            for trim in [true, false] {
                let transform = AssetTransform {
                    trim,
                    feather_radius: 0,
                    scale,
                    ..base_transform(mode)
                };
                let fg = render(src, transform, LayerKind::Foreground, &Control).unwrap();
                let bg = render(src, transform, LayerKind::Background, &Control).unwrap();
                let report = verify_recomposition(
                    src,
                    transform,
                    Some((&fg, transform)),
                    Some((&bg, transform)),
                    &Control,
                )
                .unwrap();
                assert!(!report.scale_is_identity);
                assert!(report.bounds_verified);
                assert!(
                    report.passed,
                    "2x checkerboard alpha={alpha} mode={mode:?} trim={trim} failed: {report:?}"
                );
                assert!(report.max_rgb_diff <= 2 && report.max_alpha_diff <= 1);
            }
        }
    }
}

#[test]
fn recomposition_scaled_2x_and_half_x_rejects_adversarial_perturbations() {
    let scales = [
        PixelScale {
            numerator: 2,
            denominator: 1,
        },
        PixelScale {
            numerator: 1,
            denominator: 2,
        },
    ];
    let (w, h, rgba, mask) = gradient_frame(255);
    let src = SourcePixels {
        width: w,
        height: h,
        rgba: &rgba,
        mask: &mask,
    };
    let (lw, lh, low_rgba, low_mask) = gradient_frame(40);
    let low_src = SourcePixels {
        width: lw,
        height: lh,
        rgba: &low_rgba,
        mask: &low_mask,
    };
    let low_inv_mask: Vec<u8> = low_mask.iter().map(|v| 255 - *v).collect();
    let low_inv_src = SourcePixels {
        width: lw,
        height: lh,
        rgba: &low_rgba,
        mask: &low_inv_mask,
    };
    let swap_rgba: Vec<u8> = [160_u8, 100, 130, 255].repeat((w * h) as usize);
    let swap_src = SourcePixels {
        width: w,
        height: h,
        rgba: &swap_rgba,
        mask: &mask,
    };

    for scale in scales {
        let notrim_t = AssetTransform {
            trim: false,
            feather_radius: 0,
            scale,
            ..base_transform(AlphaMode::Straight)
        };
        let bg_notrim = render(src, notrim_t, LayerKind::Background, &Control).unwrap();

        // 1) Completely zeroed fg (trim: false)
        let mut zero_fg = render(src, notrim_t, LayerKind::Foreground, &Control).unwrap();
        zero_fg.rgba.fill(0);
        let r_zero = verify_recomposition(
            src,
            notrim_t,
            Some((&zero_fg, notrim_t)),
            Some((&bg_notrim, notrim_t)),
            &Control,
        )
        .unwrap();
        assert!(!r_zero.passed, "zeroed fg at {scale:?} must fail");

        // 2a) 1px content shift (trim: false)
        let mut shift_notrim = render(src, notrim_t, LayerKind::Foreground, &Control).unwrap();
        shift_rgba_right_1px(&mut shift_notrim);
        let r_shift_nt = verify_recomposition(
            src,
            notrim_t,
            Some((&shift_notrim, notrim_t)),
            Some((&bg_notrim, notrim_t)),
            &Control,
        )
        .unwrap();
        assert!(
            !r_shift_nt.passed,
            "1px shift (trim=false) at {scale:?} must fail"
        );

        // 2b) 1px content shift (trim: true on gradient)
        let trim_t = AssetTransform {
            trim: true,
            ..notrim_t
        };
        let mut shift_trim = render(src, trim_t, LayerKind::Foreground, &Control).unwrap();
        let bg_trim = render(src, trim_t, LayerKind::Background, &Control).unwrap();
        shift_rgba_right_1px(&mut shift_trim);
        let r_shift_t = verify_recomposition(
            src,
            trim_t,
            Some((&shift_trim, trim_t)),
            Some((&bg_trim, trim_t)),
            &Control,
        )
        .unwrap();
        assert!(
            !r_shift_t.passed,
            "1px shift (trim=true) at {scale:?} must fail"
        );

        // 3) R<->B channel swap (|R-B| = 30, trim: true)
        let mut swap_fg = render(swap_src, trim_t, LayerKind::Foreground, &Control).unwrap();
        let swap_bg = render(swap_src, trim_t, LayerKind::Background, &Control).unwrap();
        for px in swap_fg.rgba.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
        let r_swap = verify_recomposition(
            swap_src,
            trim_t,
            Some((&swap_fg, trim_t)),
            Some((&swap_bg, trim_t)),
            &Control,
        )
        .unwrap();
        assert!(!r_swap.passed, "R<->B swap at {scale:?} must fail");

        // 4) Inverted mask on low-alpha (A=40, trim: false)
        let low_fg = render(low_src, notrim_t, LayerKind::Foreground, &Control).unwrap();
        let low_bg = render(low_src, notrim_t, LayerKind::Background, &Control).unwrap();
        let r_inv = verify_recomposition(
            low_inv_src,
            notrim_t,
            Some((&low_fg, notrim_t)),
            Some((&low_bg, notrim_t)),
            &Control,
        )
        .unwrap();
        assert!(
            !r_inv.passed,
            "inverted low-alpha mask at {scale:?} must fail"
        );
    }
}

#[test]
fn recomposition_mixed_scale_1x_fg_2x_bg_enforces_strict_1x_layer() {
    let (w, h, rgba, mask) = gradient_frame(255);
    let src = SourcePixels {
        width: w,
        height: h,
        rgba: &rgba,
        mask: &mask,
    };
    let fg_t = AssetTransform {
        trim: false,
        feather_radius: 0,
        scale: PixelScale {
            numerator: 1,
            denominator: 1,
        },
        ..base_transform(AlphaMode::Straight)
    };
    let bg_t = AssetTransform {
        trim: false,
        feather_radius: 0,
        scale: PixelScale {
            numerator: 2,
            denominator: 1,
        },
        ..base_transform(AlphaMode::Premultiplied)
    };
    let fg_ok = render(src, fg_t, LayerKind::Foreground, &Control).unwrap();
    let bg_ok = render(src, bg_t, LayerKind::Background, &Control).unwrap();
    let ok = verify_recomposition(
        src,
        fg_t,
        Some((&fg_ok, fg_t)),
        Some((&bg_ok, bg_t)),
        &Control,
    )
    .unwrap();
    assert!(ok.passed, "valid mixed 1x fg + 2x bg must pass: {ok:?}");
    assert!(!ok.scale_is_identity);

    let mut fg_shifted = render(src, fg_t, LayerKind::Foreground, &Control).unwrap();
    shift_rgba_right_1px(&mut fg_shifted);
    let bad_shift = verify_recomposition(
        src,
        fg_t,
        Some((&fg_shifted, fg_t)),
        Some((&bg_ok, bg_t)),
        &Control,
    )
    .unwrap();
    assert!(
        !bad_shift.passed,
        "1px fg shift in mixed 1x/2x must fail recomposition"
    );

    let mut fg_corrupt = fg_ok;
    let mid = ((6 * w + 6) * 4) as usize;
    fg_corrupt.rgba[mid] = fg_corrupt.rgba[mid].wrapping_add(30);
    let bad_corrupt = verify_recomposition(
        src,
        fg_t,
        Some((&fg_corrupt, fg_t)),
        Some((&bg_ok, bg_t)),
        &Control,
    )
    .unwrap();
    assert!(
        !bad_corrupt.passed,
        "corrupted fg pixel in mixed 1x/2x must fail recomposition"
    );
}
