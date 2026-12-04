//! RED tests for ObservedVideo and AssetMaskReview::Reference catalog admission.
use super::*;
use crate::domain::clip_document::SourceClock;

fn observed_origin(pts: &str) -> AssetFrameOrigin {
    AssetFrameOrigin::ObservedVideo {
        source_sha256: "b".repeat(64),
        stream_index: 0,
        pts: pts.into(),
        clock: SourceClock {
            origin_pts: "0".into(),
            time_base_numerator: 1,
            time_base_denominator: 90000,
            observation_sha256: "c".repeat(64),
        },
        rotation_degrees: 0,
    }
}

#[test]
fn configured_catalog_admits_observed_video_and_usable_reference_review() {
    let mut fixture = Fixture::new(false, false, false, false);
    let obs_image = AssetImagePin {
        blob: AssetBlobPin {
            artifact_id: "obs-frame".into(),
            revision: DecimalU64(1),
            sha256: fixture.request.image.blob.sha256.clone(),
        },
        width: 2,
        height: 1,
        origin: observed_origin("9007199254740993"),
        declared_color: AssetColor::Srgb,
    };
    let obs_mask = AssetMaskPin {
        blob: AssetBlobPin {
            artifact_id: "obs-mask".into(),
            revision: DecimalU64(1),
            sha256: fixture.request.mask.blob.sha256.clone(),
        },
        source: obs_image.clone(),
        encoding: AssetMaskEncoding::Gray8Coverage,
        origin: AssetMaskOrigin::ImportedUnverified,
    };
    let review_pin = AssetBlobPin {
        artifact_id: "review-1".into(),
        revision: DecimalU64(1),
        sha256: "d".repeat(64),
    };
    let ports = FixedAssetInputs::open_catalog(
        BTreeMap::new(),
        BTreeMap::from([(
            "obs-frame".into(),
            FixedObservedFrame {
                pin: obs_image.clone(),
                path: fixture.root.join("source.png"),
            },
        )]),
        BTreeMap::from([(
            "obs-mask".into(),
            FixedAssetMask {
                pin: obs_mask.clone(),
                path: fixture.root.join("mask.png"),
            },
        )]),
        BTreeMap::from([(
            "review-1".into(),
            FixedAssetReview {
                record: review_pin.clone(),
                mask: obs_mask.clone(),
                usable: true,
            },
        )]),
    )
    .unwrap();

    fixture.request.image = obs_image;
    fixture.request.mask = obs_mask;
    fixture.request.review = AssetMaskReview::Reference {
        record: review_pin.clone(),
    };

    let prepared = asset_generation::prepare(&fixture.request, &ports, &Control).unwrap();
    assert!(!prepared.unreviewed_mask_warning());
    let rendered = prepared.render(&RustAssetRaster, &Control).unwrap();
    assert!(!rendered.unreviewed_mask_warning());
    assert_eq!(rendered.pixels().rgba, [255, 0, 0, 64, 0, 0, 255, 255]);

    // Unusable reference review -> NeedsInput
    let unusable_ports = ports
        .with_reviews(BTreeMap::from([(
            "review-1".into(),
            FixedAssetReview {
                record: review_pin.clone(),
                mask: fixture.request.mask.clone(),
                usable: false,
            },
        )]))
        .unwrap();
    assert_eq!(
        asset_generation::prepare(&fixture.request, &unusable_ports, &Control)
            .err()
            .unwrap()
            .code,
        ErrorCode::NeedsInput
    );

    // Mismatched review record SHA -> SourceExpired
    let mut bad_req = fixture.request.clone();
    bad_req.review = AssetMaskReview::Reference {
        record: AssetBlobPin {
            sha256: "e".repeat(64),
            ..review_pin
        },
    };
    assert_eq!(
        asset_generation::prepare(&bad_req, &unusable_ports, &Control)
            .err()
            .unwrap()
            .code,
        ErrorCode::SourceExpired
    );
}
