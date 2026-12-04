use super::{Recording, encode_png, granted, job, ledger_len, solid_rgb_png};
use kinekino_inference::executor::{SegmentError, SegmentFrame, segment_frame};
use kinekino_inference::mock::MockBackend;
use kinekino_inference::port::Output;
use kinekino_inference::settings::Budget;
use kinekino_inference::{Consent, CostGuard, InferenceCaps, InferenceError, InferenceKind, Task};

#[test]
fn dimension_mismatch_corrupt_mask_or_wrong_task_fail_protocol_without_charging() {
    let input_png = solid_rgb_png(4, 4);
    let frame = SegmentFrame {
        png: &input_png,
        width_px: 4,
        height_px: 4,
        source_pts_us: 0,
    };

    let wrong_dim_mask = encode_png(
        2,
        2,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &[255; 4],
    );
    let stub_4_bytes = vec![0x89, b'P', b'N', b'G'];
    let mut truncated = encode_png(
        4,
        4,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &[255; 16],
    );
    truncated.truncate(truncated.len() - 6);

    for bad_out in [
        Output::SegmentSubject {
            mask_png: wrong_dim_mask,
        },
        Output::SegmentSubject {
            mask_png: stub_4_bytes,
        },
        Output::SegmentSubject {
            mask_png: truncated,
        },
        Output::Generate {
            text: "wrong".into(),
        },
    ] {
        let mut backend = Recording::new(MockBackend::default());
        backend.override_output = Some(bad_out);
        let mut guard = CostGuard::new(Budget::default());
        let err = segment_frame(
            &mut backend,
            &mut guard,
            &granted(),
            &job(true),
            &frame,
            &|| false,
        )
        .unwrap_err();
        assert!(
            matches!(err, SegmentError::Failed(InferenceError::Protocol(_))),
            "{err:?}"
        );
        assert_eq!(backend.calls.get(), 1);
        assert_eq!(ledger_len(&guard), 0);
    }
}

#[test]
fn invalid_input_or_unsupported_refused_with_zero_calls() {
    let valid_png = solid_rgb_png(4, 4);
    for (png_bytes, w, h) in [
        (b"not a png".as_slice(), 4, 4),
        (valid_png.as_slice(), 0, 4),
        (valid_png.as_slice(), 8, 4),
    ] {
        let mut backend = Recording::new(MockBackend::default());
        let mut guard = CostGuard::new(Budget::default());
        let frame = SegmentFrame {
            png: png_bytes,
            width_px: w,
            height_px: h,
            source_pts_us: 0,
        };
        let err = segment_frame(
            &mut backend,
            &mut guard,
            &granted(),
            &job(true),
            &frame,
            &|| false,
        )
        .unwrap_err();
        assert!(
            matches!(err, SegmentError::Failed(InferenceError::InvalidInput(_))),
            "{err:?}"
        );
        assert_eq!(backend.calls.get(), 0);
        assert_eq!(ledger_len(&guard), 0);
    }

    let mut backend = Recording::new(MockBackend::default());
    let mut guard = CostGuard::new(Budget::default());
    let mut empty_model = job(true);
    empty_model.model = "   ";
    let frame = SegmentFrame {
        png: &valid_png,
        width_px: 4,
        height_px: 4,
        source_pts_us: 0,
    };
    let err = segment_frame(
        &mut backend,
        &mut guard,
        &granted(),
        &empty_model,
        &frame,
        &|| false,
    )
    .unwrap_err();
    assert!(
        matches!(err, SegmentError::Failed(InferenceError::Unsupported(_))),
        "{err:?}"
    );
    assert_eq!(backend.calls.get(), 0);

    let mut no_cap = Recording::new(MockBackend::with_caps(InferenceCaps::of(&[Task::Generate])));
    let err = segment_frame(
        &mut no_cap,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| false,
    )
    .unwrap_err();
    assert!(
        matches!(err, SegmentError::Failed(InferenceError::Unsupported(_))),
        "{err:?}"
    );
    assert_eq!(no_cap.calls.get(), 0);
}

#[test]
fn consent_confirm_budget_cancel_and_backend_errors_behave_per_contract() {
    let input_png = solid_rgb_png(4, 4);
    let frame = SegmentFrame {
        png: &input_png,
        width_px: 4,
        height_px: 4,
        source_pts_us: 0,
    };

    let mut backend = Recording::new(MockBackend::default());
    let mut guard = CostGuard::new(Budget::default());
    let err = segment_frame(
        &mut backend,
        &mut guard,
        &Consent::default(),
        &job(true),
        &frame,
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        SegmentError::Failed(InferenceError::ConsentRequired(_))
    ));
    assert_eq!(backend.calls.get(), 0);

    let mut local = Recording::new(MockBackend::default());
    local.kind = InferenceKind::LocalPack;
    segment_frame(
        &mut local,
        &mut guard,
        &Consent::default(),
        &job(true),
        &frame,
        &|| false,
    )
    .expect("LocalPack does not need upload consent");
    assert_eq!(local.calls.get(), 1);

    let mut backend = Recording::new(MockBackend::default());
    let mut guard = CostGuard::new(Budget::default());
    let err = segment_frame(
        &mut backend,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| true,
    )
    .unwrap_err();
    assert_eq!(err, SegmentError::Failed(InferenceError::Cancelled));
    assert_eq!(backend.calls.get(), 0);

    let mut near = Recording::new(MockBackend::default());
    near.cost = 0.85;
    let mut guard = CostGuard::new(Budget {
        total_usd: 1.0,
        per_call_usd: 1.0,
        ..Budget::default()
    });
    let err = segment_frame(
        &mut near,
        &mut guard,
        &granted(),
        &job(false),
        &frame,
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(err, SegmentError::NeedsConfirm { .. }), "{err:?}");
    assert_eq!(near.calls.get(), 0);

    let mut over = Recording::new(MockBackend::default());
    over.cost = 2.0;
    let err = segment_frame(
        &mut over,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| false,
    )
    .unwrap_err();
    assert!(
        matches!(err, SegmentError::Failed(InferenceError::Budget(_))),
        "{err:?}"
    );
    assert_eq!(over.calls.get(), 0);

    for expected in [
        InferenceError::Unavailable("down".into()),
        InferenceError::RateLimited("429".into()),
        InferenceError::Timeout("slow".into()),
        InferenceError::Auth("401".into()),
        InferenceError::Budget("402".into()),
    ] {
        let mut failing = Recording::new(MockBackend::default());
        failing.fail_with = Some(expected.clone());
        let mut guard = CostGuard::new(Budget::default());
        let err = segment_frame(
            &mut failing,
            &mut guard,
            &granted(),
            &job(true),
            &frame,
            &|| false,
        )
        .unwrap_err();
        assert_eq!(err, SegmentError::Failed(expected));
        assert_eq!(failing.calls.get(), 1);
        assert_eq!(ledger_len(&guard), 0);
    }
}
