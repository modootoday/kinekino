//! Unit tests for catalog admission, A2D-12 recomposition failure, and manifest validation.
use super::*;
use crate::application::asset_projects;
use crate::domain::clip_document::SourceClock;
use crate::infrastructure::asset_inputs::{FixedAssetReview, FixedObservedFrame};
use crate::infrastructure::asset_raster::RustAssetRaster;

#[test]
fn unit_catalog_admits_observed_video_and_reference_review_and_rejects_unusable() {
    let origin = AssetFrameOrigin::ObservedVideo {
        source_sha256: "b".repeat(64),
        stream_index: 0,
        pts: "42".into(),
        clock: SourceClock {
            origin_pts: "0".into(),
            time_base_numerator: 1,
            time_base_denominator: 90000,
            observation_sha256: "c".repeat(64),
        },
        rotation_degrees: 0,
    };
    let img = AssetImagePin {
        blob: AssetBlobPin {
            artifact_id: "obs-1".into(),
            revision: DecimalU64(1),
            sha256: "d".repeat(64),
        },
        width: 2,
        height: 2,
        origin,
        declared_color: AssetColor::Srgb,
    };
    let mask = AssetMaskPin {
        blob: AssetBlobPin {
            artifact_id: "mask-1".into(),
            revision: DecimalU64(1),
            sha256: "e".repeat(64),
        },
        source: img.clone(),
        encoding: AssetMaskEncoding::Gray8Coverage,
        origin: AssetMaskOrigin::ImportedUnverified,
    };
    let review_pin = AssetBlobPin {
        artifact_id: "rev-1".into(),
        revision: DecimalU64(1),
        sha256: "f".repeat(64),
    };
    let req = AssetFrameRequest {
        schema_version: "asset-frame-build/1".into(),
        image: img.clone(),
        mask: mask.clone(),
        review: AssetMaskReview::Reference {
            record: review_pin.clone(),
        },
        layer: LayerKind::Foreground,
        transform: AssetTransform {
            trim: false,
            mask_threshold: 0,
            feather_radius: 0,
            scale: PixelScale {
                numerator: 1,
                denominator: 1,
            },
            pivot: NormalizedPivot {
                x: 500_000,
                y: 500_000,
            },
            alpha_mode: AlphaMode::Straight,
            color: AssetColor::Srgb,
        },
    };
    let base = std::env::temp_dir();
    let mut cfg = AssetBuildHostConfig {
        producer_sha256: "a".repeat(64),
        project_root: base.join("p"),
        artifact_root: base.join("a"),
        images: BTreeMap::new(),
        observed_frames: BTreeMap::new(),
        masks: BTreeMap::from([(
            "mask-1".into(),
            FixedAssetMask {
                pin: mask.clone(),
                path: base.join("m.png"),
            },
        )]),
        reviews: BTreeMap::new(),
    };
    assert_eq!(
        validate_unit_catalog(&cfg, &req).unwrap_err().code,
        ErrorCode::Unsupported
    );
    cfg.observed_frames.insert(
        "obs-1".into(),
        FixedObservedFrame {
            pin: img,
            path: base.join("i.png"),
        },
    );
    assert_eq!(
        validate_unit_catalog(&cfg, &req).unwrap_err().code,
        ErrorCode::Unsupported
    );
    cfg.reviews.insert(
        "rev-1".into(),
        FixedAssetReview {
            record: review_pin,
            mask,
            usable: false,
        },
    );
    assert_eq!(
        validate_unit_catalog(&cfg, &req).unwrap_err().code,
        ErrorCode::NeedsInput
    );
    cfg.reviews.get_mut("rev-1").unwrap().usable = true;
    assert!(validate_unit_catalog(&cfg, &req).is_ok());
}

#[test]
fn asset_bundle_output_and_recomposition_failure_emit_expected_codes() {
    let root = std::env::temp_dir().join(format!("kk-bundle-recomp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let projects_dir = root.join("projects");
    let inputs_dir = root.join("inputs");
    fs::create_dir_all(&projects_dir).unwrap();
    fs::create_dir_all(&inputs_dir).unwrap();
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png_bytes, 2, 2);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[200, 100, 50, 255].repeat(4)).unwrap();
        w.finish().unwrap();
    }
    let mut mask_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut mask_bytes, 2, 2);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[255, 0, 255, 0]).unwrap();
        w.finish().unwrap();
    }
    let img_path = inputs_dir.join("img.png");
    let mask_path = inputs_dir.join("mask.png");
    fs::write(&img_path, &png_bytes).unwrap();
    fs::write(&mask_path, &mask_bytes).unwrap();
    let img = AssetImagePin {
        blob: AssetBlobPin {
            artifact_id: "img".into(),
            revision: DecimalU64(1),
            sha256: hash(&png_bytes),
        },
        width: 2,
        height: 2,
        origin: AssetFrameOrigin::StaticPng,
        declared_color: AssetColor::Srgb,
    };
    let mask = AssetMaskPin {
        blob: AssetBlobPin {
            artifact_id: "mask".into(),
            revision: DecimalU64(1),
            sha256: hash(&mask_bytes),
        },
        source: img.clone(),
        encoding: AssetMaskEncoding::Gray8Coverage,
        origin: AssetMaskOrigin::ImportedUnverified,
    };
    let layer_locked = false;
    let doc = AssetDocument {
        schema_version: "asset-project/1".into(),
        document_id: "doc-recomp".into(),
        revision: DecimalU64(1),
        sources: BTreeMap::from([(
            "f1".into(),
            AssetFrameSlot {
                position: AssetFramePosition::StaticPng,
                selected_image: Some(img.clone()),
            },
        )]),
        order_basis: AssetOrderBasis::SingleFrame,
        frames: vec![AssetFrameEntry::Available {
            frame_id: "f1".into(),
            input: Box::new(AssetFrameInput {
                image: img.clone(),
                mask: mask.clone(),
                review: AssetMaskReview::UnreviewedAcknowledged {
                    mask: mask.blob.clone(),
                },
            }),
        }],
        layers: vec![AssetLayer {
            layer_id: "fg".into(),
            kind: LayerKind::Foreground,
            visible: true,
            locked: layer_locked,
            transform: AssetTransform {
                trim: false,
                mask_threshold: 0,
                feather_radius: 0,
                scale: PixelScale {
                    numerator: 1,
                    denominator: 1,
                },
                pivot: NormalizedPivot {
                    x: 500_000,
                    y: 500_000,
                },
                alpha_mode: AlphaMode::Straight,
                color: AssetColor::Srgb,
            },
        }],
    };
    let projects = AssetProjectFiles::open(&projects_dir).unwrap();
    let saved = asset_projects::create(&projects, &doc).unwrap();
    let inputs = FixedAssetInputs::new(
        BTreeMap::from([(
            "img".into(),
            FixedAssetImage {
                pin: img,
                path: img_path,
            },
        )]),
        BTreeMap::from([(
            "mask".into(),
            FixedAssetMask {
                pin: mask,
                path: mask_path,
            },
        )]),
    )
    .unwrap();
    let req = AssetBundleRequest {
        project: SavedAssetProjectPin {
            document_id: "doc-recomp".into(),
            publication_revision: DecimalU64(1),
            publication_sha256: saved.publication_sha256,
        },
        missing_frames: MissingAssetFramePolicy::Reject,
        review_artifact_only: true,
        outputs: AssetOutputSelection::default(),
        acknowledge_unreviewed_masks: None,
    };
    let captured = capture(&projects, &req, &Observe).unwrap();
    let mut builder = AssetBundleOutputBuilder::new(&captured);
    let encoded = captured
        .render_frame(0, &inputs, &RustAssetRaster, &Observe)
        .unwrap()
        .encode(&RustAssetLayerEncoder, &Observe)
        .unwrap();
    builder.push(encoded, &Observe).unwrap();
    let output = builder.finish(&RustAssetRaster, &Observe).unwrap();
    assert_eq!(output.manifest().recomposition.len(), 1);
    assert!(output.manifest().recomposition[0].passed);

    struct FailingRaster;
    impl crate::application::asset_generation::AssetRasterPort for FailingRaster {
        fn render(
            &self,
            input: crate::application::asset_generation::AssetRasterInput<'_>,
            transform: AssetTransform,
            layer: LayerKind,
            control: &dyn MutationControl,
        ) -> Result<crate::application::asset_generation::AssetRasterOutput, ApiError> {
            RustAssetRaster.render(input, transform, layer, control)
        }
        fn verify_recomposition(
            &self,
            source: crate::application::asset_generation::AssetRasterInput<'_>,
            fallback_transform: AssetTransform,
            fg: Option<(
                &crate::application::asset_generation::AssetRasterOutput,
                AssetTransform,
            )>,
            bg: Option<(
                &crate::application::asset_generation::AssetRasterOutput,
                AssetTransform,
            )>,
            control: &dyn MutationControl,
        ) -> Result<crate::application::asset_generation::RecompositionMetrics, ApiError> {
            let mut m = RustAssetRaster.verify_recomposition(
                source,
                fallback_transform,
                fg,
                bg,
                control,
            )?;
            m.passed = false;
            m.failure_reason = Some("injected failure".into());
            Ok(m)
        }
    }
    let mut builder2 = AssetBundleOutputBuilder::new(&captured);
    let encoded2 = captured
        .render_frame(0, &inputs, &RustAssetRaster, &Observe)
        .unwrap()
        .encode(&RustAssetLayerEncoder, &Observe)
        .unwrap();
    builder2.push(encoded2, &Observe).unwrap();
    assert_eq!(
        builder2
            .finish(&FailingRaster, &Observe)
            .err()
            .unwrap()
            .code,
        ErrorCode::EngineFailed
    );
    let _ = fs::remove_dir_all(&root);
}
