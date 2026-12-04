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
