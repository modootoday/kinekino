//! Deterministic contract tests for local Whisper, segmentation, depth, and composite
//! `LocalPackBackend` execution paths (`nextest`-compatible standard `#[test]`).
//!
//! Proven by these fixtures:
//! - Adapter identity, capability algebra, and `InferenceKind::LocalPack` registry routing.
//! - Pre-call admission (`0` runner invocations on missing binary/model, corrupt WAV/PNG, cancel).
//! - Post-call validation (`0` ledger entries on corrupt output, wrong format, or bad depth bounds).
//! - `$0.0` ledger accounting, `LocalPack` upload-consent exemption, RAII scratch cleanup & recovery.
//!
//! NOT proven by these fixtures (owner-approval gate via `measurement_prep::start_measurement`):
//! - Real binary compatibility, real model weights latency/VRAM/accuracy, or visual acceptance.

use kinekino_core::port::registry::{Availability, Policy};
use kinekino_core::port::{Adapter, OsId, TargetPlatform, contract};
use kinekino_inference::executor::{
    AiJob, DepthError, DepthFrame, PcmTrack, SegmentError, SegmentFrame, SpeechRegion,
    estimate_depth, segment_frame, transcribe, wav_segment,
};
use kinekino_inference::mock::reference_output;
use kinekino_inference::port::Output;
use kinekino_inference::registry::inference_registry;
use kinekino_inference::settings::Budget;
use kinekino_inference::{
    Consent, CostGuard, DepthKind, DepthUnit, InferenceBackend, InferenceCaps, InferenceError,
    InferenceKind, InferenceRequest, Task,
};
use kinekino_inference_local::{
    LocalDepthBackend, LocalPackConfig, LocalSegmentBackend, LocalVisionConfig, PackExecSpec,
    PackRunner, WhisperCliBackend, WhisperConfig, build_local_pack, probe_local_pack,
    register_local_packs, start_measurement,
};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

struct TempPack {
    dir: PathBuf,
}

impl TempPack {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kk-local-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("work")).unwrap();
        std::fs::write(dir.join("fake-bin"), b"bin").unwrap();
        std::fs::write(dir.join("model.bin"), b"model").unwrap();
        Self { dir }
    }

    fn whisper_cfg(&self) -> WhisperConfig {
        WhisperConfig {
            program: self.dir.join("fake-bin"),
            model: self.dir.join("model.bin"),
            language: "ko".into(),
            threads: 1,
            timeout: Duration::from_secs(2),
            work_dir: self.dir.join("work"),
        }
    }

    fn vision_cfg(&self, metric_bounds: Option<(f64, f64)>) -> LocalVisionConfig {
        LocalVisionConfig {
            program: self.dir.join("fake-bin"),
            model: self.dir.join("model.bin"),
            timeout: Duration::from_secs(2),
            work_dir: self.dir.join("work"),
            metric_bounds,
        }
    }
}

impl Drop for TempPack {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[derive(Clone, Default)]
struct FakePlan {
    out_bytes: Option<Vec<u8>>,
    out_ext: &'static str,
    meta_json: Option<String>,
    fail_with: Option<InferenceError>,
    delay: Duration,
}

struct FakePackRunner {
    calls: Rc<Cell<usize>>,
    plans: RefCell<Vec<FakePlan>>,
}

impl FakePackRunner {
    fn new(plans: Vec<FakePlan>) -> Self {
        Self {
            calls: Rc::new(Cell::new(0)),
            plans: RefCell::new(plans),
        }
    }

    fn single(plan: FakePlan) -> Self {
        Self::new(vec![plan])
    }
}

impl PackRunner for FakePackRunner {
    fn run_in(
        &self,
        dir: &Path,
        spec: &PackExecSpec,
        cancel: &dyn Fn() -> bool,
    ) -> Result<(), InferenceError> {
        self.calls.set(self.calls.get() + 1);
        let plan = {
            let mut list = self.plans.borrow_mut();
            if list.len() > 1 {
                list.remove(0)
            } else {
                list.first().cloned().unwrap_or_default()
            }
        };
        if !plan.delay.is_zero() {
            let started = std::time::Instant::now();
            while started.elapsed() < plan.delay {
                if cancel() {
                    return Err(InferenceError::Cancelled);
                }
                if started.elapsed() >= spec.timeout {
                    return Err(InferenceError::Timeout("fake timeout".into()));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        if cancel() {
            return Err(InferenceError::Cancelled);
        }
        if let Some(err) = plan.fail_with {
            return Err(err);
        }
        if let Some(bytes) = plan.out_bytes {
            let name = if plan.out_ext == "json" {
                "out.json"
            } else {
                "out.png"
            };
            std::fs::write(dir.join(name), bytes).unwrap();
        }
        if let Some(meta) = plan.meta_json {
            std::fs::write(dir.join("meta.json"), meta).unwrap();
        }
        Ok(())
    }
}

fn encode_png(w: u32, h: u32, color_type: u8, bit_depth: u8, bpp: usize, pixels: &[u8]) -> Vec<u8> {
    let push_chunk = |out: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]| {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(tag);
        out.extend_from_slice(body);
        let mut crc = 0xFFFF_FFFFu32;
        for &b in &out[start..] {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        out.extend_from_slice(&(!crc).to_be_bytes());
    };
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[bit_depth, color_type, 0, 0, 0]);
    push_chunk(&mut out, b"IHDR", &ihdr);
    let mut raw = Vec::with_capacity(((w as usize) * bpp + 1) * (h as usize));
    for row in pixels.chunks_exact((w as usize) * bpp) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let (mut s1, mut s2) = (1u32, 0u32);
    for &b in &raw {
        s1 = (s1 + u32::from(b)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    let len = raw.len() as u16;
    let mut zlib = vec![0x78, 0x01, 0x01];
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
    push_chunk(&mut out, b"IDAT", &zlib);
    push_chunk(&mut out, b"IEND", &[]);
    out
}

fn rgb_png(w: u32, h: u32) -> Vec<u8> {
    encode_png(w, h, 2, 8, 3, &vec![128u8; (w as usize) * (h as usize) * 3])
}

fn zero_mask_png(w: u32, h: u32) -> Vec<u8> {
    encode_png(w, h, 0, 8, 1, &vec![0u8; (w as usize) * (h as usize)])
}

fn fg_mask_png(input: &[u8]) -> Vec<u8> {
    let Output::SegmentSubject { mask_png } = reference_output(&InferenceRequest::SegmentSubject {
        model: "m".into(),
        image: input.to_vec(),
    }) else {
        unreachable!()
    };
    mask_png
}

fn depth_gray16(input: &[u8]) -> Vec<u8> {
    let Output::EstimateDepth { depth_png, .. } =
        reference_output(&InferenceRequest::EstimateDepth {
            model: "m".into(),
            image: input.to_vec(),
            depth_kind: DepthKind::Relative,
        })
    else {
        unreachable!()
    };
    depth_png
}

fn job(confirmed: bool) -> AiJob<'static> {
    AiJob {
        project: "p",
        job: "j",
        month: "2026-12",
        model: "local-model",
        confirmed,
    }
}

fn ledger_len(guard: &CostGuard) -> usize {
    guard.to_jsonl().lines().count()
}

fn png_plan(bytes: Vec<u8>) -> FakePlan {
    FakePlan {
        out_bytes: Some(bytes),
        out_ext: "png",
        ..Default::default()
    }
}

fn depth_plan(bytes: Vec<u8>, meta: Option<&str>) -> FakePlan {
    FakePlan {
        out_bytes: Some(bytes),
        out_ext: "png",
        meta_json: meta.map(str::to_owned),
        ..Default::default()
    }
}

fn work_count(pack: &TempPack) -> usize {
    std::fs::read_dir(pack.dir.join("work")).unwrap().count()
}

fn run_tx(
    backend: &mut dyn InferenceBackend,
    guard: &mut CostGuard,
    track: &PcmTrack,
    regions: &[SpeechRegion],
) -> Result<kinekino_inference::executor::Transcript, kinekino_inference::executor::TranscribeError>
{
    transcribe(
        backend,
        guard,
        &Consent::default(),
        &job(false),
        track,
        regions,
        &|| false,
    )
}

fn run_seg(
    backend: &mut dyn InferenceBackend,
    guard: &mut CostGuard,
    frame: &SegmentFrame<'_>,
) -> Result<kinekino_inference::executor::SegmentOutcome, SegmentError> {
    segment_frame(
        backend,
        guard,
        &Consent::default(),
        &job(false),
        frame,
        &|| false,
    )
}

fn run_depth(
    backend: &mut dyn InferenceBackend,
    guard: &mut CostGuard,
    frame: &DepthFrame<'_>,
) -> Result<kinekino_inference::executor::DepthOutcome, DepthError> {
    estimate_depth(
        backend,
        guard,
        &Consent::default(),
        &job(false),
        frame,
        &|| false,
    )
}

#[test]
fn whisper_runner_preflight_gates_and_recovery() {
    let pack = TempPack::new("whisper");
    let mut bad_cfg = pack.whisper_cfg();
    bad_cfg.model = pack.dir.join("absent.bin");
    let runner = FakePackRunner::single(FakePlan::default());
    let calls = Rc::clone(&runner.calls);
    let mut missing = WhisperCliBackend::with_runner(bad_cfg, Box::new(runner));
    let track = PcmTrack {
        sample_rate: 16_000,
        samples: vec![0; 16_000],
    };
    let wav = wav_segment(
        &track,
        SpeechRegion {
            start: 0.0,
            end: 0.5,
        },
    )
    .unwrap();
    let req = InferenceRequest::Transcribe {
        model: "local".into(),
        audio: wav,
    };
    assert!(matches!(
        missing.run(&req, &|| false),
        Err(InferenceError::Unavailable(_))
    ));
    assert_eq!(calls.get(), 0);
    assert!(!pack.dir.join("absent.bin").exists());

    // Corrupt WAV (RIFF without WAVEfmt) makes 0 runner calls.
    let mut bad_wav = vec![0u8; 64];
    bad_wav[..4].copy_from_slice(b"RIFF");
    let runner = FakePackRunner::single(FakePlan::default());
    let calls = Rc::clone(&runner.calls);
    let mut b = WhisperCliBackend::with_runner(pack.whisper_cfg(), Box::new(runner));
    assert!(matches!(
        b.run(
            &InferenceRequest::Transcribe {
                model: "local".into(),
                audio: bad_wav,
            },
            &|| false
        ),
        Err(InferenceError::InvalidInput(_))
    ));
    assert_eq!(calls.get(), 0);

    // Failure -> cleanup -> subsequent recovery succeeds on same backend & work_dir.
    let ok_json = br#"{"transcription":[{"offsets":{"from":0,"to":500},"text":"ok"}]}"#.to_vec();
    let runner = FakePackRunner::new(vec![
        FakePlan {
            fail_with: Some(InferenceError::Unavailable("transient".into())),
            ..Default::default()
        },
        FakePlan {
            out_bytes: Some(ok_json),
            out_ext: "json",
            ..Default::default()
        },
    ]);
    let mut cfg = pack.whisper_cfg();
    cfg.timeout = Duration::from_millis(200);
    let mut backend = WhisperCliBackend::with_runner(cfg, Box::new(runner));
    let mut guard = CostGuard::new(Budget::default());
    let regions = [SpeechRegion {
        start: 0.0,
        end: 0.5,
    }];
    assert!(run_tx(&mut backend, &mut guard, &track, &regions).is_err());
    assert_eq!(ledger_len(&guard), 0);
    assert_eq!(work_count(&pack), 0);

    let t = run_tx(&mut backend, &mut guard, &track, &regions).expect("recovery transcribe");
    assert_eq!(t.text, "ok");
    assert_eq!(t.cost_usd, 0.0);
    assert_eq!(ledger_len(&guard), 1);
    assert_eq!(work_count(&pack), 0);
}

#[test]
fn segment_backend_contracts_errors_and_recovery() {
    let pack = TempPack::new("segment");
    let input = rgb_png(4, 4);

    let runner = FakePackRunner::single(png_plan(fg_mask_png(&input)));
    let calls = Rc::clone(&runner.calls);
    let mut backend = LocalSegmentBackend::with_runner(pack.vision_cfg(None), Box::new(runner));
    contract::check_identity(&backend, InferenceCaps::all());
    assert_eq!(backend.kind(), InferenceKind::LocalPack);
    contract::check_unsupported(
        "embed",
        backend.run(
            &InferenceRequest::Embed {
                model: "m".into(),
                text: "t".into(),
            },
            &|| false,
        ),
    );
    assert_eq!(calls.get(), 0);

    // Corrupt input PNG -> InvalidInput with 0 invocations
    assert!(matches!(
        backend.run(
            &InferenceRequest::SegmentSubject {
                model: "m".into(),
                image: b"not-a-png".to_vec(),
            },
            &|| false
        ),
        Err(InferenceError::InvalidInput(_))
    ));
    assert_eq!(calls.get(), 0);

    // Full executor path (no consent required for LocalPack, $0.0 ledger, polygon + coverage)
    let frame = SegmentFrame {
        png: &input,
        width_px: 4,
        height_px: 4,
        source_pts_us: 12_000,
    };
    let mut guard = CostGuard::new(Budget::default());
    let outcome = run_seg(&mut backend, &mut guard, &frame).expect("segment succeeds");
    assert!((outcome.coverage - 0.25).abs() < 1e-6);
    assert!(outcome.polygon_px.is_some());
    assert_eq!(outcome.spend.cost_usd, 0.0);
    assert_eq!(outcome.spend.provenance[0].backend, "local-pack/segment");
    assert_eq!(ledger_len(&guard), 1);
    assert_eq!(work_count(&pack), 0);

    // Empty 0% mask -> polygon_px == None, coverage == 0.0
    let zero_runner = FakePackRunner::single(png_plan(zero_mask_png(4, 4)));
    let mut zero_backend =
        LocalSegmentBackend::with_runner(pack.vision_cfg(None), Box::new(zero_runner));
    let zero_out = run_seg(&mut zero_backend, &mut guard, &frame).unwrap();
    assert_eq!(zero_out.coverage, 0.0);
    assert_eq!(zero_out.polygon_px, None);

    // Bad output PNG (RGB instead of Grayscale/Alpha) -> Protocol, 0 ledger entries, then recovery!
    let rec_runner =
        FakePackRunner::new(vec![png_plan(rgb_png(4, 4)), png_plan(fg_mask_png(&input))]);
    let rec_calls = Rc::clone(&rec_runner.calls);
    let mut rec_backend =
        LocalSegmentBackend::with_runner(pack.vision_cfg(None), Box::new(rec_runner));
    let mut rec_guard = CostGuard::new(Budget::default());
    let err = run_seg(&mut rec_backend, &mut rec_guard, &frame).unwrap_err();
    assert!(matches!(
        err,
        SegmentError::Failed(InferenceError::Protocol(_))
    ));
    assert_eq!(rec_calls.get(), 1);
    assert_eq!(ledger_len(&rec_guard), 0);
    assert_eq!(work_count(&pack), 0);

    assert!(run_seg(&mut rec_backend, &mut rec_guard, &frame).is_ok());
    assert_eq!(ledger_len(&rec_guard), 1);
}

#[test]
fn depth_backend_contracts_relative_metric_and_recovery() {
    let pack = TempPack::new("depth");
    let input = rgb_png(4, 4);
    let rel_frame = DepthFrame {
        png: &input,
        width_px: 4,
        height_px: 4,
        source_pts_us: 33_000,
        depth_kind: DepthKind::Relative,
    };

    // Relative + Metric round-trip
    let depth_png = depth_gray16(&input);
    let runner = FakePackRunner::new(vec![
        depth_plan(depth_png.clone(), Some(r#"{"kind":"relative"}"#)),
        depth_plan(
            depth_png.clone(),
            Some(r#"{"kind":"metric","min_meters":0.5,"max_meters":8.0}"#),
        ),
    ]);
    let mut backend = LocalDepthBackend::with_runner(pack.vision_cfg(None), Box::new(runner));
    contract::check_identity(&backend, InferenceCaps::all());
    let mut guard = CostGuard::new(Budget::default());
    let rel = run_depth(&mut backend, &mut guard, &rel_frame).expect("relative depth succeeds");
    assert_eq!(rel.unit, DepthUnit::Relative);
    assert_eq!(rel.spend.cost_usd, 0.0);
    assert_eq!(rel.spend.provenance[0].backend, "local-pack/depth");

    let met_frame = DepthFrame {
        depth_kind: DepthKind::Metric,
        ..rel_frame
    };
    let met = run_depth(&mut backend, &mut guard, &met_frame).expect("metric depth succeeds");
    assert_eq!(
        met.unit,
        DepthUnit::Metric {
            min_meters: 0.5,
            max_meters: 8.0
        }
    );
    assert_eq!(ledger_len(&guard), 2);

    // Unit mismatch + invalid metric bounds -> Protocol (0 ledger) + timeout -> recovery
    let err_runner = FakePackRunner::new(vec![
        depth_plan(
            depth_png.clone(),
            Some(r#"{"kind":"metric","min_meters":1.0,"max_meters":2.0}"#),
        ),
        depth_plan(
            depth_png.clone(),
            Some(r#"{"kind":"metric","min_meters":5.0,"max_meters":1.0}"#),
        ),
        FakePlan {
            delay: Duration::from_millis(250),
            ..Default::default()
        },
        depth_plan(depth_png, None),
    ]);
    let mut cfg = pack.vision_cfg(None);
    cfg.timeout = Duration::from_millis(120);
    let mut err_backend = LocalDepthBackend::with_runner(cfg, Box::new(err_runner));
    let mut err_guard = CostGuard::new(Budget::default());

    assert!(matches!(
        run_depth(&mut err_backend, &mut err_guard, &rel_frame),
        Err(DepthError::Failed(InferenceError::Protocol(_)))
    ));
    assert!(matches!(
        run_depth(&mut err_backend, &mut err_guard, &met_frame),
        Err(DepthError::Failed(InferenceError::Protocol(_)))
    ));
    assert!(matches!(
        run_depth(&mut err_backend, &mut err_guard, &rel_frame),
        Err(DepthError::Failed(InferenceError::Timeout(_)))
    ));
    assert_eq!(ledger_len(&err_guard), 0);
    assert_eq!(work_count(&pack), 0);

    // Recovery succeeds after Protocol and Timeout failures.
    assert!(run_depth(&mut err_backend, &mut err_guard, &rel_frame).is_ok());
    assert_eq!(ledger_len(&err_guard), 1);
}

#[test]
fn composite_local_pack_registry_and_measurement_gate() {
    let pack = TempPack::new("composite");
    let cfg = LocalPackConfig {
        whisper: Some(pack.whisper_cfg()),
        segment: Some(pack.vision_cfg(None)),
        depth: Some(pack.vision_cfg(Some((0.5, 10.0)))),
    };
    assert_eq!(probe_local_pack(&cfg), Availability::Available);
    let composite = build_local_pack(&cfg).expect("build composite local pack");
    let expected_caps =
        InferenceCaps::of(&[Task::Transcribe, Task::SegmentSubject, Task::EstimateDepth]);
    contract::check_identity(&composite, InferenceCaps::all());
    assert_eq!(composite.capabilities(), expected_caps);

    let mut reg = inference_registry();
    register_local_packs(&mut reg, cfg.clone());
    let linux = TargetPlatform {
        os: OsId::Linux,
        display: None,
    };
    let only = Policy::Only(InferenceKind::LocalPack);
    let d = reg.explain(linux, expected_caps, only);
    assert_eq!(d.selected.map(|s| s.kind), Some(InferenceKind::LocalPack));

    // Missing depth model advertises only available subset (Transcribe, SegmentSubject).
    let mut missing_cfg = cfg;
    missing_cfg.depth.as_mut().unwrap().model = pack.dir.join("missing.onnx");
    assert_eq!(probe_local_pack(&missing_cfg), Availability::Available);
    let mut reg2 = inference_registry();
    register_local_packs(&mut reg2, missing_cfg);
    assert!(reg2.explain(linux, expected_caps, only).selected.is_none());
    let tx = InferenceCaps::of(&[Task::Transcribe]);
    assert!(reg2.explain(linux, tx, only).selected.is_some());

    // Live measurement remains blocked behind explicit owner approval.
    assert!(matches!(
        start_measurement(&pack.whisper_cfg()),
        Err(InferenceError::Unsupported(_))
    ));
}
