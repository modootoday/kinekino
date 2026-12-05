//! Adversarial regression tests for PR 3-1 defects:
//! 1. Concurrent & stale `ScratchDir` isolation.
//! 2. `LocalSegmentBackend` output validation + strict PNG CRC-32/IHDR/IDAT/zlib checks.
//! 3. Mixed-availability `LocalPackConfig` registration/probing/building.
//! 4. RIFF/WAVE chunk walker & bounds checks in `WhisperCliBackend` and `inspect_wav`.

use kinekino_core::port::registry::{Availability, Policy, Registration, Rejection, Role};
use kinekino_core::port::{Adapter, OsId, TargetPlatform};
use kinekino_inference::mock::MockBackend;
use kinekino_inference::port::Output;
use kinekino_inference::registry::{DynInference, everywhere, inference_registry};
use kinekino_inference::settings::InferenceSettings;
use kinekino_inference::{
    DepthKind, InferenceBackend, InferenceCaps, InferenceError, InferenceKind, InferenceRequest,
    Task,
};
use kinekino_inference_local::{
    LocalDepthBackend, LocalPackConfig, LocalSegmentBackend, LocalVisionConfig, PackExecSpec,
    PackRunner, WhisperCliBackend, WhisperConfig, build_local_pack, inspect_wav,
    probe_all_local_packs, probe_local_pack, register_local_packs,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::time::Duration;

struct TempDir {
    dir: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kk-adv-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("work")).unwrap();
        std::fs::write(dir.join("prog"), b"bin").unwrap();
        std::fs::write(dir.join("model.bin"), b"model").unwrap();
        Self { dir }
    }

    fn vision_cfg(&self) -> LocalVisionConfig {
        LocalVisionConfig {
            program: self.dir.join("prog"),
            model: self.dir.join("model.bin"),
            timeout: Duration::from_secs(2),
            work_dir: self.dir.join("work"),
            metric_bounds: None,
        }
    }

    fn whisper_cfg(&self) -> WhisperConfig {
        WhisperConfig {
            program: self.dir.join("prog"),
            model: self.dir.join("model.bin"),
            language: "ko".into(),
            threads: 1,
            timeout: Duration::from_secs(2),
            work_dir: self.dir.join("work"),
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn push_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(body);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn build_png(ihdr_tail: [u8; 5], idat_payload: &[u8]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&2u32.to_be_bytes());
    ihdr.extend_from_slice(&2u32.to_be_bytes());
    ihdr.extend_from_slice(&ihdr_tail);
    push_png_chunk(&mut out, b"IHDR", &ihdr);
    push_png_chunk(&mut out, b"IDAT", idat_payload);
    push_png_chunk(&mut out, b"IEND", &[]);
    out
}

fn valid_gray8_png() -> Vec<u8> {
    let raw = [0u8, 255, 0, 0, 0, 255];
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
    build_png([8, 0, 0, 0, 0], &zlib)
}

struct BarrierRunner {
    barrier: Arc<Barrier>,
    seen_dirs: Arc<Mutex<Vec<PathBuf>>>,
    out_bytes: Vec<u8>,
}

impl PackRunner for BarrierRunner {
    fn run_in(
        &self,
        dir: &Path,
        _spec: &PackExecSpec,
        _cancel: &dyn Fn() -> bool,
    ) -> Result<(), InferenceError> {
        self.seen_dirs.lock().unwrap().push(dir.to_path_buf());
        self.barrier.wait();
        std::fs::write(dir.join("out.png"), &self.out_bytes)
            .map_err(|e| InferenceError::Unavailable(format!("write out: {e}")))
    }
}

struct StaticRunner {
    calls: Arc<AtomicUsize>,
    out_name: &'static str,
    out_bytes: Vec<u8>,
    meta_json: Option<String>,
}

impl PackRunner for StaticRunner {
    fn run_in(
        &self,
        dir: &Path,
        _spec: &PackExecSpec,
        _cancel: &dyn Fn() -> bool,
    ) -> Result<(), InferenceError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        std::fs::write(dir.join(self.out_name), &self.out_bytes)
            .map_err(|e| InferenceError::Unavailable(format!("write out: {e}")))?;
        if let Some(meta) = &self.meta_json {
            std::fs::write(dir.join("meta.json"), meta)
                .map_err(|e| InferenceError::Unavailable(format!("write meta: {e}")))?;
        }
        Ok(())
    }
}

fn build_wav(pre_junk: bool, audio_format: u16, bits: u16, data: &[u8]) -> Vec<u8> {
    let channels = 1u16;
    let sample_rate = 16_000u32;
    let block_align = channels * (bits / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    if pre_junk {
        body.extend_from_slice(b"JUNK");
        body.extend_from_slice(&4u32.to_le_bytes());
        body.extend_from_slice(b"PAD!");
    }
    body.extend_from_slice(b"fmt ");
    body.extend_from_slice(&16u32.to_le_bytes());
    body.extend_from_slice(&audio_format.to_le_bytes());
    body.extend_from_slice(&channels.to_le_bytes());
    body.extend_from_slice(&sample_rate.to_le_bytes());
    body.extend_from_slice(&byte_rate.to_le_bytes());
    body.extend_from_slice(&block_align.to_le_bytes());
    body.extend_from_slice(&bits.to_le_bytes());
    body.extend_from_slice(b"data");
    body.extend_from_slice(&(data.len() as u32).to_le_bytes());
    body.extend_from_slice(data);
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

#[test]
fn concurrent_scratch_dirs_do_not_collide() {
    let dir = TempDir::new("concurrent");
    let png = valid_gray8_png();
    let barrier = Arc::new(Barrier::new(2));
    let seen_dirs = Arc::new(Mutex::new(Vec::new()));
    let mut handles = Vec::new();
    for _ in 0..2 {
        let cfg = dir.vision_cfg();
        let bar = Arc::clone(&barrier);
        let dirs = Arc::clone(&seen_dirs);
        let inp = png.clone();
        let out = png.clone();
        handles.push(std::thread::spawn(move || {
            let mut backend = LocalSegmentBackend::with_runner(
                cfg,
                Box::new(BarrierRunner {
                    barrier: bar,
                    seen_dirs: dirs,
                    out_bytes: out,
                }),
            );
            backend.run(
                &InferenceRequest::SegmentSubject {
                    model: "m".into(),
                    image: inp,
                },
                &|| false,
            )
        }));
    }
    for h in handles {
        h.join()
            .expect("thread join")
            .expect("concurrent run succeeds");
    }
    let dirs = seen_dirs.lock().unwrap();
    assert_eq!(dirs.len(), 2);
    assert_ne!(
        dirs[0], dirs[1],
        "concurrent runs collided on {:?}",
        dirs[0]
    );
    assert_eq!(std::fs::read_dir(dir.dir.join("work")).unwrap().count(), 0);
}

#[test]
fn stale_scratch_dir_is_never_reused() {
    let dir = TempDir::new("stale");
    let pid = std::process::id();
    for seq in 1..=32 {
        let stale = dir.dir.join("work").join(format!("depth-{pid}-{seq}"));
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::write(
            stale.join("meta.json"),
            r#"{"kind":"metric","min_meters":1.0,"max_meters":2.0}"#,
        )
        .unwrap();
    }
    let png = valid_gray8_png();
    let calls = Arc::new(AtomicUsize::new(0));
    let mut backend = LocalDepthBackend::with_runner(
        dir.vision_cfg(),
        Box::new(StaticRunner {
            calls: Arc::clone(&calls),
            out_name: "out.png",
            out_bytes: png.clone(),
            meta_json: None,
        }),
    );
    let resp = backend
        .run(
            &InferenceRequest::EstimateDepth {
                model: "m".into(),
                image: png,
                depth_kind: DepthKind::Relative,
            },
            &|| false,
        )
        .expect("stale dir must be skipped, not reused");
    assert!(matches!(
        resp.output,
        Output::EstimateDepth {
            unit: kinekino_inference::DepthUnit::Relative,
            ..
        }
    ));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(
        dir.dir
            .join("work")
            .join(format!("depth-{pid}-1"))
            .join("meta.json")
            .is_file()
    );
}

#[test]
fn segment_and_depth_reject_corrupt_png_crc_ihdr_idat_and_non_png() {
    let dir = TempDir::new("png");
    let valid = valid_gray8_png();
    let calls = Arc::new(AtomicUsize::new(0));

    // 1. Non-PNG output from LocalSegmentBackend runner -> Protocol.
    let mut seg = LocalSegmentBackend::with_runner(
        dir.vision_cfg(),
        Box::new(StaticRunner {
            calls: Arc::clone(&calls),
            out_name: "out.png",
            out_bytes: b"NOT_A_PNG_AT_ALL".to_vec(),
            meta_json: None,
        }),
    );
    let err = seg
        .run(
            &InferenceRequest::SegmentSubject {
                model: "m".into(),
                image: valid.clone(),
            },
            &|| false,
        )
        .unwrap_err();
    assert!(matches!(err, InferenceError::Protocol(_)), "{err:?}");

    // 2. Corrupt CRC, invalid IHDR, empty/non-zlib IDAT -> InvalidInput with 0 runner calls.
    let mut bad_crc = valid.clone();
    let last = bad_crc.len() - 1;
    bad_crc[last] ^= 0xFF;
    let bad_color = build_png(
        [8, 99, 0, 0, 0],
        &[0x78, 0x01, 0x01, 0, 0, 0xFF, 0xFF, 0, 1],
    );
    let bad_depth = build_png([4, 2, 0, 0, 0], &[0x78, 0x01, 0x01, 0, 0, 0xFF, 0xFF, 0, 1]);
    let bad_comp = build_png([8, 0, 1, 0, 0], &[0x78, 0x01, 0x01, 0, 0, 0xFF, 0xFF, 0, 1]);
    let empty_idat = build_png([8, 0, 0, 0, 0], &[]);
    let non_zlib_idat = build_png([8, 0, 0, 0, 0], b"NOT_ZLIB_DATA");
    let bad_fcheck_idat = build_png([8, 0, 0, 0, 0], &[0x78, 0x02, 0x01, 0, 0]);

    let before = calls.load(Ordering::SeqCst);
    for bad in [
        &bad_crc,
        &bad_color,
        &bad_depth,
        &bad_comp,
        &empty_idat,
        &non_zlib_idat,
        &bad_fcheck_idat,
    ] {
        let e = seg
            .run(
                &InferenceRequest::SegmentSubject {
                    model: "m".into(),
                    image: bad.clone(),
                },
                &|| false,
            )
            .unwrap_err();
        assert!(matches!(e, InferenceError::InvalidInput(_)), "{e:?}");
    }
    assert_eq!(calls.load(Ordering::SeqCst), before);

    // 3. Corrupt output PNG on LocalDepthBackend -> Protocol.
    let mut depth = LocalDepthBackend::with_runner(
        dir.vision_cfg(),
        Box::new(StaticRunner {
            calls: Arc::clone(&calls),
            out_name: "out.png",
            out_bytes: non_zlib_idat,
            meta_json: None,
        }),
    );
    let err = depth
        .run(
            &InferenceRequest::EstimateDepth {
                model: "m".into(),
                image: valid,
                depth_kind: DepthKind::Relative,
            },
            &|| false,
        )
        .unwrap_err();
    assert!(matches!(err, InferenceError::Protocol(_)), "{err:?}");
}

#[test]
fn mixed_availability_local_pack_exposes_available_subset() {
    let dir = TempDir::new("mixed");
    let mut seg_missing = dir.vision_cfg();
    seg_missing.model = dir.dir.join("missing_seg.onnx");
    let mixed = LocalPackConfig {
        whisper: Some(dir.whisper_cfg()),
        segment: Some(seg_missing.clone()),
        depth: None,
    };
    assert_eq!(probe_local_pack(&mixed), Availability::Available);
    assert!(matches!(
        probe_all_local_packs(&mixed),
        Availability::Missing(_)
    ));
    let mut backend = build_local_pack(&mixed).expect("mixed config builds");
    assert_eq!(
        backend.capabilities(),
        InferenceCaps::of(&[Task::Transcribe, Task::SegmentSubject])
    );
    let missing_seg_err = backend
        .run(
            &InferenceRequest::SegmentSubject {
                model: "m".into(),
                image: valid_gray8_png(),
            },
            &|| false,
        )
        .unwrap_err();
    assert!(
        matches!(missing_seg_err, InferenceError::Unavailable(_)),
        "expected Unavailable for missing sub-pack, got {missing_seg_err:?}"
    );

    let linux = TargetPlatform {
        os: OsId::Linux,
        display: None,
    };
    let mut reg = inference_registry();
    register_local_packs(&mut reg, mixed);
    let sel = reg.select(
        linux,
        InferenceCaps::of(&[Task::Transcribe]),
        Policy::Only(InferenceKind::LocalPack),
    );
    assert!(sel.is_ok(), "{sel:?}");

    let d_missing_task = reg.explain(
        linux,
        InferenceCaps::of(&[Task::SegmentSubject]),
        Policy::Only(InferenceKind::LocalPack),
    );
    assert!(d_missing_task.selected.is_none());
    assert!(matches!(
        d_missing_task.considered[0].rejection,
        Some(Rejection::Missing(_))
    ));

    // When zero sub-packs are available, keep configured caps + Missing availability.
    let mut w_missing = dir.whisper_cfg();
    w_missing.model = dir.dir.join("missing_whisper.bin");
    let zero = LocalPackConfig {
        whisper: Some(w_missing),
        segment: Some(seg_missing),
        depth: None,
    };
    assert!(matches!(probe_local_pack(&zero), Availability::Missing(_)));
    let mut reg_zero = inference_registry();
    register_local_packs(&mut reg_zero, zero);
    let d_zero = reg_zero.explain(
        linux,
        InferenceCaps::of(&[Task::Transcribe]),
        Policy::Only(InferenceKind::LocalPack),
    );
    assert!(d_zero.selected.is_none());
    assert_eq!(
        d_zero.considered[0].declared,
        InferenceCaps::of(&[Task::Transcribe, Task::SegmentSubject])
    );
    assert!(matches!(
        d_zero.considered[0].rejection,
        Some(Rejection::NotAvailable(_))
    ));
}

#[test]
fn post_registration_subpack_removal_falls_back_to_hf_cloud() {
    let dir = TempDir::new("post-reg-remove");
    let seg_model = dir.dir.join("seg.onnx");
    std::fs::write(&seg_model, b"seg").unwrap();
    let mut seg_cfg = dir.vision_cfg();
    seg_cfg.model = seg_model.clone();

    let mut reg = inference_registry();
    let seg_caps = InferenceCaps::of(&[Task::SegmentSubject]);
    reg.register(Registration::new(
        InferenceKind::HfCloud,
        seg_caps,
        everywhere(Role::Fallback),
        || Availability::Available,
        move |_| Ok(Box::new(MockBackend::with_caps(seg_caps)) as Box<DynInference>),
    ));
    register_local_packs(
        &mut reg,
        LocalPackConfig {
            whisper: Some(dir.whisper_cfg()),
            segment: Some(seg_cfg),
            depth: None,
        },
    );

    // Delete seg.onnx after registration while keeping whisper model present.
    std::fs::remove_file(&seg_model).unwrap();

    let linux = TargetPlatform {
        os: OsId::Linux,
        display: None,
    };
    let policy = Policy::Prefer(InferenceKind::LocalPack);
    let explain = reg.explain(linux, seg_caps, policy);
    assert_eq!(
        explain.selected.map(|s| s.kind),
        Some(InferenceKind::HfCloud)
    );
    let rejected = explain
        .considered
        .iter()
        .find(|c| c.kind == InferenceKind::LocalPack)
        .and_then(|c| c.rejection.as_ref());
    assert!(
        matches!(rejected, Some(Rejection::NotAvailable(_))),
        "{rejected:?}"
    );

    let (sel, mut backend) = reg
        .select_and_build(linux, seg_caps, policy, &InferenceSettings::default())
        .expect("select_and_build falls back to HfCloud");
    assert_eq!(sel.kind, InferenceKind::HfCloud);
    let resp = backend
        .run(
            &InferenceRequest::SegmentSubject {
                model: "m".into(),
                image: valid_gray8_png(),
            },
            &|| false,
        )
        .expect("fallback backend succeeds");
    assert_eq!(resp.output.task(), Task::SegmentSubject);
}

#[test]
fn wav_chunk_walker_handles_junk_float_zero_stub_and_truncation() {
    let dir = TempDir::new("wav");
    let calls = Arc::new(AtomicUsize::new(0));
    let json = br#"{"transcription":[{"offsets":{"from":0,"to":200},"text":"hi"}]}"#.to_vec();
    let mut whisper = WhisperCliBackend::with_runner(
        dir.whisper_cfg(),
        Box::new(StaticRunner {
            calls: Arc::clone(&calls),
            out_name: "out.json",
            out_bytes: json,
            meta_json: None,
        }),
    );

    // 1. Zeroed 44-byte RIFF....WAVEfmt \0 stub -> InvalidInput, 0 runner calls.
    let mut stub = vec![0u8; 44];
    stub[..4].copy_from_slice(b"RIFF");
    stub[8..16].copy_from_slice(b"WAVEfmt ");
    let tx = |audio: Vec<u8>| InferenceRequest::Transcribe {
        model: "m".into(),
        audio,
    };
    assert!(matches!(
        whisper.run(&tx(stub.clone()), &|| false),
        Err(InferenceError::InvalidInput(_))
    ));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(matches!(
        inspect_wav(&stub),
        Err(InferenceError::InvalidInput(_))
    ));

    // 2. Valid JUNK-prefixed PCM16 WAV -> accepted by both whisper & inspect_wav.
    let junk_wav = build_wav(true, 1, 16, &vec![0u8; 32_000]);
    let info = inspect_wav(&junk_wav).expect("JUNK-prefixed WAV must inspect");
    assert_eq!(info.sample_rate, 16_000);
    assert!((info.duration_secs - 1.0).abs() < 1e-6);
    whisper
        .run(&tx(junk_wav), &|| false)
        .expect("JUNK-prefixed WAV must pass preflight");
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // 3. Valid IEEE float (format=3, 32-bit) -> accepted.
    let float_wav = build_wav(false, 3, 32, &vec![0u8; 64_000]);
    let float_info = inspect_wav(&float_wav).expect("IEEE float WAV must inspect");
    assert_eq!(float_info.bits_per_sample, 32);
    assert!((float_info.duration_secs - 1.0).abs() < 1e-6);

    // 4. Truncated data chunk (claims 1_000_000 bytes in 44-byte buffer) -> InvalidInput, 0 calls.
    let mut trunc_wav = build_wav(false, 1, 16, &[]);
    let len = trunc_wav.len();
    trunc_wav[len - 4..len].copy_from_slice(&1_000_000u32.to_le_bytes());
    assert!(matches!(
        inspect_wav(&trunc_wav),
        Err(InferenceError::InvalidInput(_))
    ));
    assert!(matches!(
        whisper.run(&tx(trunc_wav), &|| false),
        Err(InferenceError::InvalidInput(_))
    ));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
