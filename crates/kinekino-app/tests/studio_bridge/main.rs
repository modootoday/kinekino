//! RED->GREEN adapter contract tests for `kinekino_app::StudioBridge` against real temp SDK roots.
mod bundle_roundtrip;
mod pr2_4;
mod production;

use kinekino_app::{StudioBridge, StudioRoots};
use kinekino_core::studio::{ExportProjectRequest, StudioPort};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "kk-studio-bridge-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

#[test]
fn studio_bridge_reads_temp_roots_verifies_models_and_exports_project() {
    let model_root = TempDir::new("models");
    let rev = "c".repeat(40);
    let weights = b"bridge-test-model-bytes";
    let dir = model_root.path().join("artifacts/bridge-model").join(&rev);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("weights.bin"), weights).unwrap();
    let catalog = json!({
        "schema_version": "model-catalog/1",
        "models": [{
            "schema_version": "model-manifest/1",
            "model_id": "bridge-model",
            "task": "depth",
            "repo_id": "kinekino-test/depth-small",
            "revision": rev,
            "files": [{
                "path": "weights.bin",
                "bytes": weights.len().to_string(),
                "sha256": sha256_hex(weights)
            }],
            "format": "onnx",
            "quantization": "FP16",
            "source_model": null,
            "conversion": null,
            "tokenizer_files": [],
            "config_files": [],
            "license": {
                "identifier": "Apache-2.0",
                "reference": "https://example.test/licenses/apache2"
            },
            "supported_languages": ["en"],
            "runtime": "onnxruntime",
            "min_runtime_version": "1.17.0",
            "declared_measured_memory": null,
            "evaluation_id": null
        }]
    });
    fs::write(
        model_root.path().join("catalog.json"),
        serde_json::to_vec(&catalog).unwrap(),
    )
    .unwrap();

    let job_root = TempDir::new("jobs");
    let src = b"1\n00:00:00,000 --> 00:00:01,000\nline\n";
    let src_sha = sha256_hex(src);
    fs::create_dir_all(job_root.path().join("job-sources")).unwrap();
    fs::write(
        job_root
            .path()
            .join("job-sources")
            .join(format!("{src_sha}.utf8")),
        src,
    )
    .unwrap();
    let job_id = format!("job-{}", "d".repeat(32));
    let input_json = format!(
        "{{\"operation\":\"subtitles.convert\",\"parameters\":{{\"target_format\":\"vtt\"}},\"source\":{{\"sha256\":\"{src_sha}\",\"bytes\":\"{}\"}},\"execution_timeout_ms\":\"5000\"}}",
        src.len()
    );
    let input_sha = sha256_hex(input_json.as_bytes());
    let event_json = format!(
        "{{\"sequence\":\"1\",\"job\":{{\"schema_version\":\"1\",\"job_id\":\"{job_id}\",\"revision\":\"1\",\"attempt\":\"1\",\"input\":{input_json},\"input_sha256\":\"{input_sha}\",\"submission\":null,\"state\":\"queued\",\"cancel_requested\":false,\"publication_started\":false,\"output\":null,\"failure\":null}}}}"
    );
    let event_bytes = event_json.as_bytes();
    let event_sha = sha256_hex(event_bytes);
    let event_dir = job_root
        .path()
        .join("job-events")
        .join(format!("e-1-{job_id}"));
    fs::create_dir_all(&event_dir).unwrap();
    fs::write(event_dir.join(format!("{event_sha}.json")), event_bytes).unwrap();

    let project_root = TempDir::new("projects");
    let media_path = project_root.path().join("ep1.mp4");
    fs::write(&media_path, b"video").unwrap();
    let created = kinekino_host::execute_with_args(
        &[
            "--project-root".into(),
            project_root.path().to_string_lossy().into_owned(),
        ],
        json!({
            "context": { "request_id": "bridge-create-proj", "api_version": "1" },
            "command": "projects.create",
            "payload": {
                "project_id": "proj-bridge",
                "title": "Bridge Project",
                "content": {
                    "watching": {
                        "label": "Ep 1",
                        "source": {
                            "kind": "local_video",
                            "source_id": "src-1",
                            "path": media_path.to_string_lossy()
                        }
                    },
                    "proposals": []
                }
            }
        }),
    );
    assert_eq!(created["ok"], true, "projects.create failed: {created}");

    let bridge = StudioBridge::new(StudioRoots {
        model_root: Some(model_root.path().to_path_buf()),
        job_root: Some(job_root.path().to_path_buf()),
        project_root: Some(project_root.path().to_path_buf()),
        ..Default::default()
    });

    let caps = bridge.capabilities();
    assert!(caps.jobs_read);
    assert!(!caps.jobs_execution);
    assert!(caps.models_read);
    assert!(caps.models_verify);
    assert!(!caps.models_install);
    assert!(!caps.models_remove);
    assert!(caps.projects_read);
    assert!(caps.projects_export);
    assert!(!caps.segment_detection);

    let seg_err = bridge.detect_segments(None).unwrap_err();
    assert_eq!(seg_err.code, "unsupported");

    let jobs = bridge.list_jobs(20).unwrap();
    assert_eq!(jobs.jobs.len(), 1);
    assert_eq!(jobs.jobs[0].job_id, job_id);
    let detail = bridge.get_job(&job_id).unwrap();
    assert_eq!(detail.summary.operation, "subtitles.convert");

    let models = bridge.list_models(None).unwrap();
    assert!(!models.runtime_admitted);
    assert_eq!(models.license_permission, "not_verified");
    assert_eq!(models.models.len(), 1);
    let inspected = bridge.inspect_model("bridge-model", &rev).unwrap();
    assert_eq!(inspected.integrity_status, "not_verified");
    let verified = bridge
        .verify_model(
            "bridge-model",
            &rev,
            &models.catalog_sha256,
            inspected.total_declared_bytes,
        )
        .unwrap();
    assert_eq!(verified.integrity_status, "matched_at_verification");

    let summary = bridge.inspect_project("proj-bridge", None).unwrap();
    assert_eq!(summary.title, "Bridge Project");
    let export_dir = TempDir::new("export");
    let out_path = export_dir.path().join("bridge.json");
    let receipt = bridge
        .export_project(&ExportProjectRequest {
            project_id: "proj-bridge".into(),
            revision: 1,
            output_path: out_path.to_string_lossy().into_owned(),
        })
        .unwrap();
    assert_eq!(receipt.collision_policy, "reject");
    assert!(!receipt.overwrite);
    assert!(out_path.is_file());
}

#[test]
fn studio_bridge_wires_subtitles_convert_from_transcript_correction_and_unsupported() {
    use kinekino_core::studio::{
        ConvertSubtitlesRequest, EditProposalCuesRequest, ExportAcceptedSubtitlesRequest,
        SpeakerPolicyKind, SubtitleFormatKind, TranscriptToSubtitlesRequest,
    };

    let prop_root = TempDir::new("bridge-props");
    let work_dir = TempDir::new("bridge-sub-work");
    let src_text = "테스트 원문";
    let created = kinekino_host::execute_with_args(
        &[
            "--proposal-root".into(),
            prop_root.path().to_string_lossy().into_owned(),
        ],
        json!({
            "context": { "request_id": "seed-prop", "api_version": "1" },
            "command": "proposals.create",
            "payload": {
                "proposal_id": "prop-bridge-1",
                "source": {
                    "source_id": "src-b1",
                    "source_revision": "1",
                    "source_sha256": sha256_hex(src_text.as_bytes()),
                    "cues": [{ "cue_id": "c0", "text": src_text, "start_us": "1000000", "end_us": "2500000" }]
                },
                "generated": {
                    "task": "correction",
                    "raw_text": json!({ "task": "correction", "edits": [{ "cue_id": "c0", "text": "교정안" }] }).to_string()
                }
            }
        }),
    );
    assert_eq!(created["ok"], true, "{created}");

    let no_prop_bridge = StudioBridge::new(StudioRoots::default());
    let caps_no_prop = no_prop_bridge.capabilities();
    assert!(caps_no_prop.subtitles_convert);
    assert!(!caps_no_prop.subtitles_transcribe);
    assert!(!caps_no_prop.subtitles_ocr);
    assert!(!caps_no_prop.proposals_read);
    assert_eq!(
        no_prop_bridge.list_correction_proposals().unwrap_err().code,
        "unsupported"
    );

    let bridge = StudioBridge::new(StudioRoots {
        proposal_root: Some(prop_root.path().to_path_buf()),
        ..Default::default()
    });
    let caps = bridge.capabilities();
    assert!(caps.proposals_read);
    assert!(caps.proposals_list);
    assert!(caps.proposals_export_subtitles);

    // Dry-run convert preview + real convert.
    let ass_in = work_dir.path().join("in.ass");
    let srt_out = work_dir.path().join("out.srt");
    fs::write(
        &ass_in,
        "[Script Info]\nTitle: A\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize\nStyle: Default,Arial,20\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\an8}Hi\n",
    )
    .unwrap();
    let prev = bridge
        .preview_subtitle_convert(&ConvertSubtitlesRequest {
            input_path: ass_in.to_string_lossy().into_owned(),
            output_path: srt_out.to_string_lossy().into_owned(),
            input_format: SubtitleFormatKind::Ass,
            output_format: SubtitleFormatKind::Srt,
            speaker_policy: SpeakerPolicyKind::Omit,
            allow_loss: false,
            range_in_us: None,
            range_out_us: None,
        })
        .unwrap();
    assert!(!srt_out.exists());
    assert!(!prev.losses.is_empty());

    let needs = bridge
        .convert_subtitles(&ConvertSubtitlesRequest {
            input_path: ass_in.to_string_lossy().into_owned(),
            output_path: srt_out.to_string_lossy().into_owned(),
            input_format: SubtitleFormatKind::Ass,
            output_format: SubtitleFormatKind::Srt,
            speaker_policy: SpeakerPolicyKind::Omit,
            allow_loss: false,
            range_in_us: None,
            range_out_us: None,
        })
        .unwrap_err();
    assert_eq!(needs.code, "needs_input");

    let conv_ok = bridge
        .convert_subtitles(&ConvertSubtitlesRequest {
            input_path: ass_in.to_string_lossy().into_owned(),
            output_path: srt_out.to_string_lossy().into_owned(),
            input_format: SubtitleFormatKind::Ass,
            output_format: SubtitleFormatKind::Srt,
            speaker_policy: SpeakerPolicyKind::Omit,
            allow_loss: true,
            range_in_us: None,
            range_out_us: None,
        })
        .unwrap();
    assert_eq!(conv_ok.cue_count, 1);
    assert!(!conv_ok.overwrite);

    // from_transcript
    let tr_in = work_dir.path().join("tr.json");
    let tr_out = work_dir.path().join("tr.vtt");
    fs::write(
        &tr_in,
        r#"{"chunks":[{"start":0.0,"end":1.0,"text":"안녕"}]}"#,
    )
    .unwrap();
    let tr_res = bridge
        .subtitles_from_transcript(&TranscriptToSubtitlesRequest {
            input_path: tr_in.to_string_lossy().into_owned(),
            output_path: tr_out.to_string_lossy().into_owned(),
            output_format: SubtitleFormatKind::Vtt,
            max_chars: 42,
            max_secs: 6.0,
            min_secs: 0.7,
            max_gap_secs: 0.8,
            allow_loss: false,
        })
        .unwrap();
    assert_eq!(tr_res.cue_count, 1);
    assert!(tr_out.is_file());

    // Correction lifecycle via StudioPort.
    let list = bridge.list_correction_proposals().unwrap();
    assert_eq!(list.rows.len(), 1);
    let detail = bridge.inspect_proposal("prop-bridge-1").unwrap();
    assert!(detail.acceptance.is_none());
    let updated = bridge
        .edit_proposal_cues(&EditProposalCuesRequest {
            proposal_id: "prop-bridge-1".into(),
            expected_revision: 1,
            is_cue_source: true,
            edits: vec![("c0".into(), "수정됨".into())],
        })
        .unwrap();
    assert_eq!(updated.draft_revision, 2);
    let receipt = bridge.accept_proposal("prop-bridge-1", 1, 2).unwrap();
    assert!(!receipt.automatic_application_enabled);
    let exported = bridge
        .export_accepted_subtitles(&ExportAcceptedSubtitlesRequest {
            proposal_id: "prop-bridge-1".into(),
            draft_revision: receipt.draft_revision,
            source_id: receipt.source_id,
            source_revision: receipt.source_revision,
            source_sha256: receipt.source_sha256,
            output_revision: receipt.output_revision,
            output_path: work_dir
                .path()
                .join("corr.srt")
                .to_string_lossy()
                .into_owned(),
            output_format: SubtitleFormatKind::Srt,
            allow_loss: false,
        })
        .unwrap();
    assert!(!exported.overwrite);
    assert_eq!(exported.cue_count, 1);
}

#[test]
fn studio_bridge_correction_controller_accept_export_losses_and_revert_all() {
    use kinekino_core::playback::{FakeSurface, RgbaFrame, VideoSurface};
    use kinekino_core::port::error::PortResult;
    use kinekino_core::studio::{StudioWorkspace, SubtitleTab};
    use kinekino_player_ui::{Command, Controller, Engine, StudioView, meari_props};
    use std::time::Duration;

    #[derive(Default)]
    struct NoopEngine(FakeSurface);
    impl VideoSurface for NoopEngine {
        fn frame_ready(&mut self) -> PortResult<bool> {
            self.0.frame_ready()
        }
        fn render(&mut self, frame: &mut RgbaFrame) -> PortResult<()> {
            self.0.render(frame)
        }
    }
    impl Engine for NoopEngine {
        fn begin_load(&mut self, _: &str, _: f64) -> PortResult<()> {
            Ok(())
        }
        fn load_ready(&mut self) -> PortResult<bool> {
            Ok(true)
        }
        fn command(&mut self, _: &[&str]) -> PortResult<()> {
            Ok(())
        }
        fn property(&mut self, _: &str) -> Option<f64> {
            None
        }
    }
    fn settle(c: &mut Controller<NoopEngine>) {
        for _ in 0..80 {
            c.poll();
            if !c.view.studio.busy {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let _ = std::mem::size_of::<StudioView>();

    let prop_root = TempDir::new("bridge-corr-e2e");
    let work_dir = TempDir::new("bridge-corr-e2e-out");
    let src_text = "테스트 원문";
    let created = kinekino_host::execute_with_args(
        &[
            "--proposal-root".into(),
            prop_root.path().to_string_lossy().into_owned(),
        ],
        json!({
            "context": { "request_id": "seed-e2e", "api_version": "1" },
            "command": "proposals.create",
            "payload": {
                "proposal_id": "prop-e2e-1",
                "source": {
                    "source_id": "src-e2e",
                    "source_revision": "1",
                    "source_sha256": sha256_hex(src_text.as_bytes()),
                    "cues": [{ "cue_id": "c0", "text": src_text, "start_us": "1000500", "end_us": "2500000" }]
                },
                "generated": {
                    "task": "correction",
                    "raw_text": json!({ "task": "correction", "edits": [{ "cue_id": "c0", "text": "교정안" }] }).to_string()
                }
            }
        }),
    );
    assert_eq!(created["ok"], true, "{created}");

    let bridge = StudioBridge::new(StudioRoots {
        proposal_root: Some(prop_root.path().to_path_buf()),
        ..Default::default()
    });
    let mut c = Controller::new(NoopEngine::default()).with_studio(Box::new(bridge));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Subtitles));
    c.apply(Command::StudioSubTab(SubtitleTab::Correction));
    settle(&mut c);

    // Bug 1: accept bumps draft_revision so subsequent save does not hit revision_conflict.
    c.apply(Command::StudioCorrAccept);
    settle(&mut c);
    fn corr(ctl: &Controller<NoopEngine>) -> &StudioView {
        &ctl.view.studio
    }
    assert_eq!(
        corr(&c)
            .subtitles
            .correction
            .detail
            .as_ref()
            .unwrap()
            .draft_revision,
        2
    );
    c.apply(Command::StudioCorrDraftChanged("수락 후 편집".into()));
    c.apply(Command::StudioCorrSaveDraft);
    settle(&mut c);
    assert!(
        !corr(&c)
            .subtitles
            .correction
            .notice
            .contains("revision_conflict"),
        "post-accept save failed: {}",
        corr(&c).subtitles.correction.notice
    );

    // Bug 3: revert all cues to source_text and save succeeds against real ProposalPayload::validate.
    c.apply(Command::StudioCorrRevertItem);
    c.apply(Command::StudioCorrSaveDraft);
    settle(&mut c);
    assert!(
        !corr(&c)
            .subtitles
            .correction
            .notice
            .contains("invalid_argument"),
        "revert-all save failed: {}",
        corr(&c).subtitles.correction.notice
    );
    assert_eq!(
        corr(&c).subtitles.correction.detail.as_ref().unwrap().items[0].edited_text,
        src_text
    );

    // Bug 2: accept and export sub-ms cue to SRT without allow_loss -> needs_input losses bound in props.
    c.apply(Command::StudioCorrAccept);
    settle(&mut c);
    let srt_out = work_dir.path().join("e2e-loss.srt");
    c.apply(Command::StudioCorrExportPathChanged(
        srt_out.to_string_lossy().into_owned(),
    ));
    c.apply(Command::StudioCorrExportRun);
    settle(&mut c);
    assert!(
        c.view
            .studio
            .subtitles
            .correction
            .export_losses
            .iter()
            .any(|l| l.code == "timestamp_precision_reduced")
    );
    let props = meari_props(&c.view);
    assert!(
        format!("{:?}", props.get("noCorrExportLosses")).contains("Bool(false)"),
        "expected noCorrExportLosses=Bool(false), got {:?}",
        props.get("noCorrExportLosses")
    );
    let loss_prop = format!("{:?}", props.get("corrExportLosses"));
    assert!(
        loss_prop.contains("timestamp_precision_reduced"),
        "expected corrExportLosses to contain timestamp_precision_reduced, got {loss_prop}"
    );
}
