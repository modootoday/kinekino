//! `EstimateDepth` port mock contract: `DepthKind`/`DepthUnit` parity, deterministic 16-bit
//! grayscale PNG output, PNG/bit-depth/chunk validation, and consent/confirm/budget/cancel gates.
use kinekino_core::port::Adapter;
use kinekino_inference::executor::{AiJob, DepthError, DepthFrame, estimate_depth};
use kinekino_inference::mock::MockBackend;
use kinekino_inference::port::Output;
use kinekino_inference::settings::Budget;
use kinekino_inference::{
    Consent, ConsentScope, CostGuard, DepthKind, DepthUnit, InferenceBackend, InferenceCaps,
    InferenceError, InferenceKind, InferenceRequest, InferenceResponse, Task,
};
use std::cell::Cell;
use std::rc::Rc;

const MODEL: &str = "mock/depth";

struct Recording {
    inner: MockBackend,
    kind: InferenceKind,
    cost: f64,
    fail_with: Option<InferenceError>,
    override_output: Option<Output>,
    calls: Rc<Cell<usize>>,
    seen: Vec<InferenceRequest>,
}

impl Recording {
    fn new(inner: MockBackend) -> Self {
        Self {
            inner,
            kind: InferenceKind::Mock,
            cost: 0.01,
            fail_with: None,
            override_output: None,
            calls: Rc::new(Cell::new(0)),
            seen: Vec::new(),
        }
    }
}

impl Adapter for Recording {
    type Kind = InferenceKind;
    type Caps = InferenceCaps;
    fn kind(&self) -> InferenceKind {
        self.kind
    }
    fn capabilities(&self) -> InferenceCaps {
        self.inner.capabilities()
    }
}

impl InferenceBackend for Recording {
    fn estimate_usd(&self, _request: &InferenceRequest) -> Option<f64> {
        Some(self.cost)
    }

    fn run(
        &mut self,
        request: &InferenceRequest,
        cancel: &dyn Fn() -> bool,
    ) -> Result<InferenceResponse, InferenceError> {
        self.calls.set(self.calls.get() + 1);
        self.seen.push(request.clone());
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        let mut response = self.inner.run(request, cancel)?;
        if let Some(output) = self.override_output.take() {
            response.output = output;
        }
        response.provenance.cost_estimate_usd = self.cost;
        Ok(response)
    }
}

fn job(confirmed: bool) -> AiJob<'static> {
    AiJob {
        project: "p",
        job: "j",
        month: "2026-12",
        model: MODEL,
        confirmed,
    }
}

fn granted() -> Consent {
    let mut consent = Consent::default();
    consent.grant(ConsentScope::Project, "p", "j");
    consent
}

fn ledger_len(guard: &CostGuard) -> usize {
    guard.to_jsonl().lines().count()
}

fn encode_png(
    width: u32,
    height: u32,
    color: png::ColorType,
    depth: png::BitDepth,
    pixels: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(depth);
        if color == png::ColorType::Indexed {
            encoder.set_palette(&[0, 0, 0, 255, 255, 255]);
        }
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(pixels).unwrap();
        writer.finish().unwrap();
    }
    out
}

fn solid_rgb_png(width: u32, height: u32) -> Vec<u8> {
    let pixels = vec![120u8; (width as usize) * (height as usize) * 3];
    encode_png(
        width,
        height,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &pixels,
    )
}

#[test]
fn task_bit_6_and_mock_16bit_grayscale_depth_are_deterministic() {
    assert!(InferenceCaps::all().contains(Task::EstimateDepth));
    assert_eq!(Task::EstimateDepth.name(), "estimate-depth");
    assert_eq!(Task::EstimateDepth as u8, 6);

    let input_png = solid_rgb_png(8, 8);
    let frame = DepthFrame {
        png: &input_png,
        width_px: 8,
        height_px: 8,
        source_pts_us: 90_000,
        depth_kind: DepthKind::Relative,
    };

    let mut b1 = Recording::new(MockBackend::default());
    let mut g1 = CostGuard::new(Budget::default());
    let out1 = estimate_depth(&mut b1, &mut g1, &granted(), &job(true), &frame, &|| false)
        .expect("relative mock depth succeeds");
    assert_eq!(out1.unit, DepthUnit::Relative);
    assert_eq!(out1.width_px, 8);
    assert_eq!(out1.height_px, 8);
    assert_eq!(out1.source_pts_us, 90_000);
    assert_eq!(out1.bit_depth, png::BitDepth::Sixteen);
    assert_eq!(out1.normalized_depth.len(), 64);
    assert!(out1.min_normalized >= 0.0 && out1.max_normalized <= 1.0);
    assert!(out1.min_normalized < out1.max_normalized);
    assert_eq!(b1.calls.get(), 1);
    assert_eq!(ledger_len(&g1), 1);
    assert!(matches!(
        &b1.seen[0],
        InferenceRequest::EstimateDepth {
            model,
            image,
            depth_kind: DepthKind::Relative
        } if model == MODEL && image == &input_png
    ));

    let reader = png::Decoder::new(std::io::Cursor::new(&out1.depth_png))
        .read_info()
        .expect("depth_png decodable");
    assert_eq!((reader.info().width, reader.info().height), (8, 8));
    assert_eq!(reader.info().color_type, png::ColorType::Grayscale);
    assert_eq!(reader.info().bit_depth, png::BitDepth::Sixteen);

    let mut b2 = Recording::new(MockBackend::default());
    let mut g2 = CostGuard::new(Budget::default());
    let out2 = estimate_depth(&mut b2, &mut g2, &granted(), &job(true), &frame, &|| false).unwrap();
    assert_eq!(out1.depth_png, out2.depth_png);
}

#[test]
fn depth_kind_and_unit_parity_forbids_meters_on_relative_and_invalid_metric_bounds() {
    let input_png = solid_rgb_png(4, 4);
    let valid_16 = encode_png(
        4,
        4,
        png::ColorType::Grayscale,
        png::BitDepth::Sixteen,
        &[128u8; 32],
    );

    // Relative request receiving Metric unit -> Protocol, 0 ledger charge.
    let rel_frame = DepthFrame {
        png: &input_png,
        width_px: 4,
        height_px: 4,
        source_pts_us: 0,
        depth_kind: DepthKind::Relative,
    };
    let mut backend = Recording::new(MockBackend::default());
    backend.override_output = Some(Output::EstimateDepth {
        depth_png: valid_16.clone(),
        unit: DepthUnit::Metric {
            min_meters: 0.5,
            max_meters: 5.0,
        },
        width_px: 4,
        height_px: 4,
    });
    let mut guard = CostGuard::new(Budget::default());
    let err = estimate_depth(
        &mut backend,
        &mut guard,
        &granted(),
        &job(true),
        &rel_frame,
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        DepthError::Failed(InferenceError::Protocol(_))
    ));
    assert_eq!(ledger_len(&guard), 0);

    // Metric request receiving Relative or invalid/non-finite bounds -> Protocol, 0 ledger charge.
    let met_frame = DepthFrame {
        png: &input_png,
        width_px: 4,
        height_px: 4,
        source_pts_us: 0,
        depth_kind: DepthKind::Metric,
    };
    for bad_unit in [
        DepthUnit::Relative,
        DepthUnit::Metric {
            min_meters: 0.0,
            max_meters: 5.0,
        },
        DepthUnit::Metric {
            min_meters: -1.0,
            max_meters: 5.0,
        },
        DepthUnit::Metric {
            min_meters: 6.0,
            max_meters: 5.0,
        },
        DepthUnit::Metric {
            min_meters: f64::NAN,
            max_meters: 5.0,
        },
        DepthUnit::Metric {
            min_meters: 1.0,
            max_meters: f64::INFINITY,
        },
    ] {
        let mut backend = Recording::new(MockBackend::default());
        backend.override_output = Some(Output::EstimateDepth {
            depth_png: valid_16.clone(),
            unit: bad_unit,
            width_px: 4,
            height_px: 4,
        });
        let mut guard = CostGuard::new(Budget::default());
        let err = estimate_depth(
            &mut backend,
            &mut guard,
            &granted(),
            &job(true),
            &met_frame,
            &|| false,
        )
        .unwrap_err();
        assert!(
            matches!(err, DepthError::Failed(InferenceError::Protocol(_))),
            "{bad_unit:?} -> {err:?}"
        );
        assert_eq!(ledger_len(&guard), 0);
    }

    // Valid Metric succeeds.
    let mut backend = Recording::new(MockBackend::default());
    let mut guard = CostGuard::new(Budget::default());
    let ok = estimate_depth(
        &mut backend,
        &mut guard,
        &granted(),
        &job(true),
        &met_frame,
        &|| false,
    )
    .expect("metric depth succeeds");
    assert!(matches!(ok.unit, DepthUnit::Metric { .. }));
    assert_eq!(ledger_len(&guard), 1);
}

#[test]
fn grayscale_8_and_16_accepted_while_rgb_indexed_trns_apng_and_mismatch_fail_uncharged() {
    let input_png = solid_rgb_png(4, 4);
    let frame = DepthFrame {
        png: &input_png,
        width_px: 4,
        height_px: 4,
        source_pts_us: 0,
        depth_kind: DepthKind::Relative,
    };

    // 8-bit grayscale accepted.
    let g8 = encode_png(
        4,
        4,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &[128u8; 16],
    );
    let mut backend = Recording::new(MockBackend::default());
    backend.override_output = Some(Output::EstimateDepth {
        depth_png: g8,
        unit: DepthUnit::Relative,
        width_px: 4,
        height_px: 4,
    });
    let mut guard = CostGuard::new(Budget::default());
    let out8 = estimate_depth(
        &mut backend,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| false,
    )
    .expect("8-bit grayscale accepted");
    assert_eq!(out8.bit_depth, png::BitDepth::Eight);
    assert_eq!(ledger_len(&guard), 1);

    // Invalid formats -> Protocol, 0 ledger charge.
    let rgb = encode_png(4, 4, png::ColorType::Rgb, png::BitDepth::Eight, &[255; 48]);
    let idx = encode_png(
        4,
        4,
        png::ColorType::Indexed,
        png::BitDepth::Eight,
        &[1; 16],
    );
    let rgba = encode_png(4, 4, png::ColorType::Rgba, png::BitDepth::Eight, &[255; 64]);
    let wrong_dim = encode_png(
        2,
        2,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &[255; 4],
    );
    let mut trns = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut trns, 4, 4);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_trns(vec![0u8, 0u8]);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[255u8; 16]).unwrap();
        writer.finish().unwrap();
    }
    let mut apng = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut apng, 4, 4);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_animated(1, 0).unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[255u8; 16]).unwrap();
        writer.finish().unwrap();
    }

    for bad_out in [
        Output::EstimateDepth {
            depth_png: rgb,
            unit: DepthUnit::Relative,
            width_px: 4,
            height_px: 4,
        },
        Output::EstimateDepth {
            depth_png: idx,
            unit: DepthUnit::Relative,
            width_px: 4,
            height_px: 4,
        },
        Output::EstimateDepth {
            depth_png: rgba,
            unit: DepthUnit::Relative,
            width_px: 4,
            height_px: 4,
        },
        Output::EstimateDepth {
            depth_png: trns,
            unit: DepthUnit::Relative,
            width_px: 4,
            height_px: 4,
        },
        Output::EstimateDepth {
            depth_png: apng,
            unit: DepthUnit::Relative,
            width_px: 4,
            height_px: 4,
        },
        Output::EstimateDepth {
            depth_png: wrong_dim,
            unit: DepthUnit::Relative,
            width_px: 4,
            height_px: 4,
        },
        Output::EstimateDepth {
            depth_png: encode_png(
                4,
                4,
                png::ColorType::Grayscale,
                png::BitDepth::Eight,
                &[0; 16],
            ),
            unit: DepthUnit::Relative,
            width_px: 2,
            height_px: 2,
        },
        Output::Generate { text: "bad".into() },
    ] {
        let mut backend = Recording::new(MockBackend::default());
        backend.override_output = Some(bad_out);
        let mut guard = CostGuard::new(Budget::default());
        let err = estimate_depth(
            &mut backend,
            &mut guard,
            &granted(),
            &job(true),
            &frame,
            &|| false,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            DepthError::Failed(InferenceError::Protocol(_))
        ));
        assert_eq!(backend.calls.get(), 1);
        assert_eq!(ledger_len(&guard), 0);
    }
}

#[test]
fn consent_confirm_budget_cancel_invalid_input_and_unsupported_gates_make_zero_calls() {
    let valid_png = solid_rgb_png(4, 4);
    let frame = DepthFrame {
        png: &valid_png,
        width_px: 4,
        height_px: 4,
        source_pts_us: 0,
        depth_kind: DepthKind::Relative,
    };

    // ConsentRequired
    let mut backend = Recording::new(MockBackend::default());
    let mut guard = CostGuard::new(Budget::default());
    let err = estimate_depth(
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
        DepthError::Failed(InferenceError::ConsentRequired(_))
    ));
    assert_eq!(backend.calls.get(), 0);

    // LocalPack skips upload consent
    let mut local = Recording::new(MockBackend::default());
    local.kind = InferenceKind::LocalPack;
    estimate_depth(
        &mut local,
        &mut guard,
        &Consent::default(),
        &job(true),
        &frame,
        &|| false,
    )
    .expect("LocalPack succeeds without upload consent");
    assert_eq!(local.calls.get(), 1);

    // Cancelled
    let mut backend = Recording::new(MockBackend::default());
    let err = estimate_depth(
        &mut backend,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| true,
    )
    .unwrap_err();
    assert_eq!(err, DepthError::Failed(InferenceError::Cancelled));
    assert_eq!(backend.calls.get(), 0);

    // NeedsConfirm
    let mut near = Recording::new(MockBackend::default());
    near.cost = 0.85;
    let mut guard = CostGuard::new(Budget {
        total_usd: 1.0,
        per_call_usd: 1.0,
        ..Budget::default()
    });
    let err = estimate_depth(
        &mut near,
        &mut guard,
        &granted(),
        &job(false),
        &frame,
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(err, DepthError::NeedsConfirm { .. }));
    assert_eq!(near.calls.get(), 0);

    // Budget
    let mut over = Recording::new(MockBackend::default());
    over.cost = 2.0;
    let err = estimate_depth(
        &mut over,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(err, DepthError::Failed(InferenceError::Budget(_))));
    assert_eq!(over.calls.get(), 0);

    // InvalidInput
    let bad_frame = DepthFrame {
        png: b"not a png",
        width_px: 4,
        height_px: 4,
        source_pts_us: 0,
        depth_kind: DepthKind::Relative,
    };
    let mut backend = Recording::new(MockBackend::default());
    let err = estimate_depth(
        &mut backend,
        &mut guard,
        &granted(),
        &job(true),
        &bad_frame,
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        DepthError::Failed(InferenceError::InvalidInput(_))
    ));
    assert_eq!(backend.calls.get(), 0);

    // Unsupported (missing capability & empty model)
    let mut no_cap = Recording::new(MockBackend::with_caps(InferenceCaps::of(&[Task::Generate])));
    let err = estimate_depth(
        &mut no_cap,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        DepthError::Failed(InferenceError::Unsupported(_))
    ));
    assert_eq!(no_cap.calls.get(), 0);

    let mut empty_job = job(true);
    empty_job.model = "  ";
    let mut backend = Recording::new(MockBackend::default());
    let err = estimate_depth(
        &mut backend,
        &mut guard,
        &granted(),
        &empty_job,
        &frame,
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        DepthError::Failed(InferenceError::Unsupported(_))
    ));
    assert_eq!(backend.calls.get(), 0);
}
