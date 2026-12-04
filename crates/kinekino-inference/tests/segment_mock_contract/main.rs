//! Subject segmentation port mock contract (`adr:kinekino/20261108211212` & `adr:kinekino/20261204142149`).
mod gates;

use kinekino_core::port::Adapter;
use kinekino_inference::executor::{AiJob, MaskPoint, SegmentError, SegmentFrame, segment_frame};
use kinekino_inference::mock::MockBackend;
use kinekino_inference::port::Output;
use kinekino_inference::settings::Budget;
use kinekino_inference::{
    Consent, ConsentScope, CostGuard, InferenceBackend, InferenceCaps, InferenceError,
    InferenceKind, InferenceRequest, InferenceResponse,
};
use std::cell::Cell;
use std::rc::Rc;

pub(crate) const MODEL: &str = "mock/segment";

pub(crate) struct Recording {
    pub(crate) inner: MockBackend,
    pub(crate) kind: InferenceKind,
    pub(crate) cost: f64,
    pub(crate) fail_with: Option<InferenceError>,
    pub(crate) override_output: Option<Output>,
    pub(crate) calls: Rc<Cell<usize>>,
    pub(crate) seen: Vec<InferenceRequest>,
}

impl Recording {
    pub(crate) fn new(inner: MockBackend) -> Self {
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

pub(crate) fn job(confirmed: bool) -> AiJob<'static> {
    AiJob {
        project: "p",
        job: "j",
        month: "2026-12",
        model: MODEL,
        confirmed,
    }
}

pub(crate) fn granted() -> Consent {
    let mut consent = Consent::default();
    consent.grant(ConsentScope::Project, "p", "j");
    consent
}

pub(crate) fn ledger_len(guard: &CostGuard) -> usize {
    guard.to_jsonl().lines().count()
}

pub(crate) fn encode_png(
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

pub(crate) fn solid_rgb_png(width: u32, height: u32) -> Vec<u8> {
    let pixels = vec![120u8; (width as usize) * (height as usize) * 3];
    encode_png(
        width,
        height,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &pixels,
    )
}

fn twice_signed_area(points: &[MaskPoint]) -> i64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (&points[i], &points[(i + 1) % n]);
            i64::from(a.x) * i64::from(b.y) - i64::from(b.x) * i64::from(a.y)
        })
        .sum()
}

#[test]
fn mock_segment_returns_decodable_grayscale_png_and_polygon() {
    let mut backend = Recording::new(MockBackend::default());
    let mut guard = CostGuard::new(Budget::default());
    let input_png = solid_rgb_png(8, 8);
    let frame = SegmentFrame {
        png: &input_png,
        width_px: 8,
        height_px: 8,
        source_pts_us: 42_000,
    };
    let outcome = segment_frame(
        &mut backend,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| false,
    )
    .expect("mock segment succeeds");
    assert_eq!(outcome.width_px, 8);
    assert_eq!(outcome.height_px, 8);
    assert_eq!(outcome.source_pts_us, 42_000);
    assert!(
        outcome.coverage > 0.0 && outcome.coverage < 1.0,
        "coverage={}",
        outcome.coverage
    );
    assert_eq!(backend.calls.get(), 1);
    assert_eq!(ledger_len(&guard), 1);
    assert!(matches!(
        &backend.seen[0],
        InferenceRequest::SegmentSubject { model, image } if model == MODEL && image == &input_png
    ));

    let reader = png::Decoder::new(std::io::Cursor::new(&outcome.mask_png))
        .read_info()
        .expect("mask_png decodable");
    assert_eq!((reader.info().width, reader.info().height), (8, 8));
    assert_eq!(reader.info().color_type, png::ColorType::Grayscale);
    assert_eq!(reader.info().bit_depth, png::BitDepth::Eight);

    let pts = outcome.polygon_px.as_ref().expect("non-empty polygon");
    assert!(pts.len() >= 4);
    assert!(
        pts.iter()
            .all(|p| p.x >= 0 && p.y >= 0 && p.x <= 8 && p.y <= 8)
    );
    assert!(pts.windows(2).all(|w| w[0] != w[1]));
    assert_ne!(twice_signed_area(pts), 0);
}

#[test]
fn gray_and_alpha_formats_accepted_while_rgb_indexed_and_16bit_fail_protocol_uncharged() {
    let input_png = solid_rgb_png(4, 4);
    let frame = SegmentFrame {
        png: &input_png,
        width_px: 4,
        height_px: 4,
        source_pts_us: 0,
    };

    let gray_pixels: Vec<u8> = (0..16)
        .map(|i| if i == 5 || i == 6 { 200 } else { 0 })
        .collect();
    let ga_pixels: Vec<u8> = (0..16)
        .flat_map(|i| [0u8, if i == 5 || i == 6 { 255 } else { 0 }])
        .collect();
    let rgba_pixels: Vec<u8> = (0..16)
        .flat_map(|i| [10u8, 20, 30, if i == 5 || i == 6 { 128 } else { 0 }])
        .collect();
    for mask_png in [
        encode_png(
            4,
            4,
            png::ColorType::Grayscale,
            png::BitDepth::Eight,
            &gray_pixels,
        ),
        encode_png(
            4,
            4,
            png::ColorType::GrayscaleAlpha,
            png::BitDepth::Eight,
            &ga_pixels,
        ),
        encode_png(
            4,
            4,
            png::ColorType::Rgba,
            png::BitDepth::Eight,
            &rgba_pixels,
        ),
    ] {
        let mut backend = Recording::new(MockBackend::default());
        backend.override_output = Some(Output::SegmentSubject { mask_png });
        let mut guard = CostGuard::new(Budget::default());
        let out = segment_frame(
            &mut backend,
            &mut guard,
            &granted(),
            &job(true),
            &frame,
            &|| false,
        )
        .expect("accepted mask format");
        assert!((out.coverage - (2.0 / 16.0)).abs() < 1e-9);
        assert_eq!(ledger_len(&guard), 1);
    }

    let rgb_mask = encode_png(4, 4, png::ColorType::Rgb, png::BitDepth::Eight, &[255; 48]);
    let idx_mask = encode_png(
        4,
        4,
        png::ColorType::Indexed,
        png::BitDepth::Eight,
        &[1; 16],
    );
    let g16_mask = encode_png(
        4,
        4,
        png::ColorType::Grayscale,
        png::BitDepth::Sixteen,
        &[255; 32],
    );
    for bad_mask in [rgb_mask, idx_mask, g16_mask] {
        let mut backend = Recording::new(MockBackend::default());
        backend.override_output = Some(Output::SegmentSubject { mask_png: bad_mask });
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
        assert_eq!(ledger_len(&guard), 0, "Protocol must never charge ledger");
    }
}

#[test]
fn polarity_never_inverts_for_all_zero_and_all_255_and_border_dominant_masks() {
    let input_png = solid_rgb_png(4, 4);
    let frame = SegmentFrame {
        png: &input_png,
        width_px: 4,
        height_px: 4,
        source_pts_us: 100,
    };

    let zero_mask = encode_png(
        4,
        4,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &[0; 16],
    );
    let mut backend = Recording::new(MockBackend::default());
    backend.override_output = Some(Output::SegmentSubject {
        mask_png: zero_mask,
    });
    let mut guard = CostGuard::new(Budget::default());
    let zero_out = segment_frame(
        &mut backend,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| false,
    )
    .unwrap();
    assert_eq!(zero_out.coverage, 0.0);
    assert_eq!(zero_out.polygon_px, None);

    let full_mask = encode_png(
        4,
        4,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &[255; 16],
    );
    let mut backend = Recording::new(MockBackend::default());
    backend.override_output = Some(Output::SegmentSubject {
        mask_png: full_mask,
    });
    let mut guard = CostGuard::new(Budget::default());
    let full_out = segment_frame(
        &mut backend,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| false,
    )
    .unwrap();
    assert_eq!(full_out.coverage, 1.0);
    let pts = full_out.polygon_px.as_ref().unwrap();
    assert_eq!(twice_signed_area(pts).abs(), 2 * 4 * 4);

    let mut mostly_fg = vec![255u8; 16];
    mostly_fg[5] = 0;
    mostly_fg[6] = 0;
    let border_mask = encode_png(
        4,
        4,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &mostly_fg,
    );
    let mut backend = Recording::new(MockBackend::default());
    backend.override_output = Some(Output::SegmentSubject {
        mask_png: border_mask,
    });
    let mut guard = CostGuard::new(Budget::default());
    let border_out = segment_frame(
        &mut backend,
        &mut guard,
        &granted(),
        &job(true),
        &frame,
        &|| false,
    )
    .unwrap();
    assert!((border_out.coverage - (14.0 / 16.0)).abs() < 1e-9);
}

#[test]
fn grayscale_8bit_mask_with_trns_chunk_fails_protocol_uncharged() {
    let input_png = solid_rgb_png(4, 4);
    let frame = SegmentFrame {
        png: &input_png,
        width_px: 4,
        height_px: 4,
        source_pts_us: 0,
    };
    let mut mask_with_trns = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut mask_with_trns, 4, 4);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_trns(vec![0u8, 0u8]);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[255u8; 16]).unwrap();
        writer.finish().unwrap();
    }
    let mut backend = Recording::new(MockBackend::default());
    backend.override_output = Some(Output::SegmentSubject {
        mask_png: mask_with_trns,
    });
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
