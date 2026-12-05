//! Roundtrip integration test for `Controller` -> `StudioBridge` -> `card_bundle::prepare`.
use kinekino_app::{StudioBridge, StudioRoots};
use kinekino_core::playback::{FakeSurface, RgbaFrame, VideoSurface};
use kinekino_core::port::error::PortResult;
use kinekino_core::studio::*;
use kinekino_player_ui::{
    Command, Controller, Engine, StudioCardsCommand, StudioFilePick, StudioView,
};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "kk-studio-card-bundle-{tag}-{}-{}",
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
    let _ = std::mem::size_of::<StudioView>();
    for _ in 0..80 {
        c.poll();
        if !c.view.studio.busy {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

struct RoundtripPort {
    bridge: StudioBridge,
    card_root: PathBuf,
    frame_required: bool,
}

impl StudioPort for RoundtripPort {
    fn capabilities(&self) -> StudioCapabilities {
        let mut caps = self.bridge.capabilities();
        caps.card_templates = true;
        caps.export_cards_job = true;
        caps
    }
    fn detect_segments(
        &self,
        media_path: Option<&str>,
    ) -> Result<DetectSegmentsOutcome, StudioError> {
        self.bridge.detect_segments(media_path)
    }
    fn list_jobs(&self, limit: usize) -> Result<JobListSnapshot, StudioError> {
        self.bridge.list_jobs(limit)
    }
    fn get_job(&self, job_id: &str) -> Result<JobDetail, StudioError> {
        self.bridge.get_job(job_id)
    }
    fn cancel_job(&self, job_id: &str, expected_attempt: u64) -> Result<JobDetail, StudioError> {
        self.bridge.cancel_job(job_id, expected_attempt)
    }
    fn retry_job(&self, job_id: &str, expected_revision: u64) -> Result<JobDetail, StudioError> {
        self.bridge.retry_job(job_id, expected_revision)
    }
    fn list_models(&self, task: Option<&str>) -> Result<ModelCatalogSnapshot, StudioError> {
        self.bridge.list_models(task)
    }
    fn inspect_model(&self, model_id: &str, revision: &str) -> Result<ModelDetail, StudioError> {
        self.bridge.inspect_model(model_id, revision)
    }
    fn verify_model(
        &self,
        model_id: &str,
        revision: &str,
        catalog_sha256: &str,
        maximum_bytes: u64,
    ) -> Result<ModelDetail, StudioError> {
        self.bridge
            .verify_model(model_id, revision, catalog_sha256, maximum_bytes)
    }
    fn inspect_project(
        &self,
        project_id: &str,
        revision: Option<u64>,
    ) -> Result<ProjectExportSummary, StudioError> {
        self.bridge.inspect_project(project_id, revision)
    }
    fn export_project(
        &self,
        req: &ExportProjectRequest,
    ) -> Result<ExportProjectReceipt, StudioError> {
        self.bridge.export_project(req)
    }
    fn preview_subtitle_convert(
        &self,
        req: &ConvertSubtitlesRequest,
    ) -> Result<ConvertSubtitlesPreview, StudioError> {
        self.bridge.preview_subtitle_convert(req)
    }
    fn convert_subtitles(
        &self,
        req: &ConvertSubtitlesRequest,
    ) -> Result<ConvertSubtitlesReceipt, StudioError> {
        self.bridge.convert_subtitles(req)
    }
    fn subtitles_from_transcript(
        &self,
        req: &TranscriptToSubtitlesRequest,
    ) -> Result<TranscriptToSubtitlesReceipt, StudioError> {
        self.bridge.subtitles_from_transcript(req)
    }
    fn list_correction_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        self.bridge.list_correction_proposals()
    }
    fn inspect_proposal(&self, proposal_id: &str) -> Result<CorrectionProposalDetail, StudioError> {
        self.bridge.inspect_proposal(proposal_id)
    }
    fn edit_proposal_cues(
        &self,
        req: &EditProposalCuesRequest,
    ) -> Result<CorrectionProposalDetail, StudioError> {
        self.bridge.edit_proposal_cues(req)
    }
    fn accept_proposal(
        &self,
        proposal_id: &str,
        target_source_revision: u64,
        expected_revision: u64,
    ) -> Result<ProposalAcceptanceSummary, StudioError> {
        self.bridge
            .accept_proposal(proposal_id, target_source_revision, expected_revision)
    }
    fn export_accepted_subtitles(
        &self,
        req: &ExportAcceptedSubtitlesRequest,
    ) -> Result<ExportAcceptedSubtitlesReceipt, StudioError> {
        self.bridge.export_accepted_subtitles(req)
    }
    fn read_subtitle_preview(&self, path: &str, max_bytes: usize) -> Result<String, StudioError> {
        self.bridge.read_subtitle_preview(path, max_bytes)
    }
    fn list_card_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        Ok(CorrectionProposalList {
            rows: Vec::new(),
            has_next_page: false,
            next_cursor: None,
        })
    }
    fn inspect_card_project(
        &self,
        document_id: &str,
        revision: Option<u64>,
    ) -> Result<CardProjectSummary, StudioError> {
        self.bridge.inspect_card_project(document_id, revision)
    }
    fn inspect_png_source(&self, path: &str) -> Result<PngSourceInfo, StudioError> {
        self.bridge.inspect_png_source(path)
    }
    fn list_card_templates(&self) -> Result<Vec<CardTemplateOption>, StudioError> {
        let tid = if self.frame_required {
            "tmpl-frame"
        } else {
            "tmpl-text"
        };
        Ok(vec![CardTemplateOption {
            template_id: tid.into(),
            template_version: "1".into(),
            template_sha256: "a".repeat(64),
            width: 1080,
            height: 1350,
            label: tid.into(),
            frame_required: self.frame_required,
        }])
    }
    fn submit_export_cards(&self, req: &ExportCardsJobRequest) -> Result<JobDetail, StudioError> {
        let params = StudioBridge::export_cards_job_parameters(req);
        kinekino_host::prepare_card_bundle_preview(&self.card_root, params, self.frame_required)
            .map_err(|e| StudioError {
                code: format!("{:?}", e.code),
                message: e.message,
                remediation: None,
                retryable: false,
                details: None,
            })?;
        Ok(JobDetail {
            summary: JobSummary {
                job_id: format!("job-{}", "1".repeat(32)),
                operation: "production.export_cards".into(),
                source_label: req.document_id.clone(),
                state_key: "queued".into(),
                state_label: "대기".into(),
                revision: 1,
                attempt: 1,
                output_path: Some(req.output_directory.clone()),
                cancel_requested: false,
                publication_started: false,
            },
            source_sha256: req.publication_sha256.clone(),
            source_bytes: 128,
            parameters_pretty: "{}".into(),
            output_sha256: None,
            output_bytes: None,
            failure_message: None,
            failure_remediation: None,
            retryable: false,
        })
    }
}

#[test]
fn export_bundle_job_roundtrips_through_card_bundle_prepare_for_framed_and_text_only_projects() {
    let card_root = TempDir::new("cards");
    let work_dir = TempDir::new("work");
    let frame_png = work_dir.path().join("pinned.png");
    fs::write(&frame_png, super::production::make_4x4_rgba_png()).unwrap();

    let host_args = vec![
        "--card-project-root".into(),
        card_root.path().to_string_lossy().into_owned(),
    ];
    let info = kinekino_host::inspect_png_source(frame_png.to_str().unwrap()).unwrap();
    let sha = "a".repeat(64);

    // Seed a frame-required CardProject with 2 cards sharing frame-art-1.
    let created_framed = kinekino_host::execute_with_args(
        &host_args,
        json!({
            "context": { "request_id": "mk-framed", "api_version": "1" },
            "command": "card_projects.create",
            "payload": {
                "document": {
                    "schema_version": "1",
                    "document_id": "card-framed-1",
                    "revision": "1",
                    "source": {
                        "source_id": "src-1",
                        "source_revision": "1",
                        "source_sha256": sha,
                        "cues": [{ "cue_id": "c0", "text": "대사", "start_us": "1000000", "end_us": "3000000" }]
                    },
                    "layout": {
                        "canvas": { "width": 1080, "height": 1350, "template_id": "tmpl-frame", "template_version": "1", "template_sha256": sha },
                        "cards": [
                            { "card_id": "card-1", "role": "cover", "text_kind": "summary", "content": { "front": "표지", "back": "요약", "source_refs": ["c0"] }, "frame": { "artifact_id": "frame-art-1", "png_sha256": info.sha256, "source_sha256": sha, "declared_source_pts_us": null }, "alt_text_draft": "대체1" },
                            { "card_id": "card-2", "role": "closing", "text_kind": "summary", "content": { "front": "끝", "back": "마무리", "source_refs": ["c0"] }, "frame": { "artifact_id": "frame-art-1", "png_sha256": info.sha256, "source_sha256": sha, "declared_source_pts_us": null }, "alt_text_draft": "대체2" }
                        ],
                        "caption_draft": "캡션"
                    }
                }
            }
        }),
    );
    assert_eq!(created_framed["ok"], true, "{created_framed}");

    // Seed a text-only CardProject (`frame: null`).
    let created_text = kinekino_host::execute_with_args(
        &host_args,
        json!({
            "context": { "request_id": "mk-text", "api_version": "1" },
            "command": "card_projects.create",
            "payload": {
                "document": {
                    "schema_version": "1",
                    "document_id": "card-text-1",
                    "revision": "1",
                    "source": {
                        "source_id": "src-2",
                        "source_revision": "1",
                        "source_sha256": sha,
                        "cues": [{ "cue_id": "c0", "text": "대사", "start_us": "1000000", "end_us": "3000000" }]
                    },
                    "layout": {
                        "canvas": { "width": 1080, "height": 1350, "template_id": "tmpl-text", "template_version": "1", "template_sha256": sha },
                        "cards": [
                            { "card_id": "card-1", "role": "cover", "text_kind": "summary", "content": { "front": "텍스트", "back": "본문", "source_refs": ["c0"] }, "frame": null, "alt_text_draft": "대체" }
                        ],
                        "caption_draft": "캡션"
                    }
                }
            }
        }),
    );
    assert_eq!(created_text["ok"], true, "{created_text}");

    let mk_bridge = || {
        StudioBridge::new(StudioRoots {
            card_project_root: Some(card_root.path().to_path_buf()),
            ..Default::default()
        })
    };

    // 1) Framed project: missing frame PNG fails cleanly in UI AND directly in card_bundle::prepare.
    let mut c = Controller::new(NoopEngine::default()).with_studio(Box::new(RoundtripPort {
        bridge: mk_bridge(),
        card_root: card_root.path().to_path_buf(),
        frame_required: true,
    }));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Cards));
    settle(&mut c);
    c.apply(Command::StudioCards(StudioCardsCommand::ProjIdChanged(
        "card-framed-1".into(),
    )));
    c.apply(Command::StudioCards(StudioCardsCommand::InspectProject));
    settle(&mut c);
    let out_framed = work_dir.path().join("bundle-framed");
    c.apply(Command::StudioCards(StudioCardsCommand::OutPathChanged(
        out_framed.to_string_lossy().into_owned(),
    )));
    c.apply(Command::StudioCards(StudioCardsCommand::ToggleReviewOnly));
    c.apply(Command::StudioCards(StudioCardsCommand::ExportBundleJob));
    settle(&mut c);
    assert!(c.view.studio.cards.bundle_job.is_none());
    assert_eq!(c.view.studio.cards.notice_kind, "warning");

    let empty_params = StudioBridge::export_cards_job_parameters(&ExportCardsJobRequest {
        document_id: "card-framed-1".into(),
        publication_revision: 1,
        publication_sha256: created_framed["data"]["publication_sha256"]
            .as_str()
            .unwrap()
            .to_owned(),
        frames: vec![],
        output_directory: out_framed.to_string_lossy().into_owned(),
        review_artifact_only: true,
        idempotency_key: "missing-frame".into(),
    });
    let err = kinekino_host::prepare_card_bundle_preview(card_root.path(), empty_params, true)
        .unwrap_err();
    assert!(
        err.message.contains("No PNG selection"),
        "unexpected err: {err:?}"
    );

    // 2) Pick & inspect real PNG -> ExportBundleJob passes card_bundle::prepare end-to-end!
    assert!(c.studio_file_picked(StudioFilePick::CardsFrameIn, Some(&frame_png)));
    settle(&mut c);
    c.apply(Command::StudioCards(StudioCardsCommand::ExportBundleJob));
    settle(&mut c);
    assert!(
        c.view.studio.cards.bundle_job.is_some(),
        "framed ExportBundleJob failed: {}",
        c.view.studio.cards.notice
    );

    // 3) Text-only project (`frame_required = false`) with inspected PNG in UI -> succeeds without
    //    triggering "Unused PNG selections are not admitted".
    let mut c_text = Controller::new(NoopEngine::default()).with_studio(Box::new(RoundtripPort {
        bridge: mk_bridge(),
        card_root: card_root.path().to_path_buf(),
        frame_required: false,
    }));
    c_text.apply(Command::EnterStudio);
    c_text.apply(Command::StudioNav(StudioWorkspace::Cards));
    settle(&mut c_text);
    c_text.apply(Command::StudioCards(StudioCardsCommand::ProjIdChanged(
        "card-text-1".into(),
    )));
    c_text.apply(Command::StudioCards(StudioCardsCommand::InspectProject));
    settle(&mut c_text);
    assert!(c_text.studio_file_picked(StudioFilePick::CardsFrameIn, Some(&frame_png)));
    settle(&mut c_text);
    let out_text = work_dir.path().join("bundle-text");
    c_text.apply(Command::StudioCards(StudioCardsCommand::OutPathChanged(
        out_text.to_string_lossy().into_owned(),
    )));
    c_text.apply(Command::StudioCards(StudioCardsCommand::ToggleReviewOnly));
    c_text.apply(Command::StudioCards(StudioCardsCommand::ExportBundleJob));
    settle(&mut c_text);
    assert!(
        c_text.view.studio.cards.bundle_job.is_some(),
        "text-only ExportBundleJob failed: {}",
        c_text.view.studio.cards.notice
    );
}
