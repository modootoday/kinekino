//! Composition bridge implementing `kinekino_core::studio::StudioPort` via `kinekino_host`.
mod cards;
mod catalog;
mod frame;
mod mappers;
mod production;
mod short;
mod subtitles;

use crate::Env;
use kinekino_core::studio::*;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Default)]
pub struct StudioRoots {
    pub model_root: Option<PathBuf>,
    pub job_root: Option<PathBuf>,
    pub project_root: Option<PathBuf>,
    pub proposal_root: Option<PathBuf>,
    pub clip_project_root: Option<PathBuf>,
    pub card_project_root: Option<PathBuf>,
    pub asset_project_root: Option<PathBuf>,
    pub asset_build_config: Option<PathBuf>,
    pub asset_build_config_sha256: Option<String>,
    pub mock_inference: bool,
    pub job_endpoint: Option<String>,
}

impl StudioRoots {
    pub fn from_env(env: &Env) -> Self {
        let dir = |key: &str| env.get(key).map(PathBuf::from).filter(|p| p.is_dir());
        let file = |key: &str| env.get(key).map(PathBuf::from).filter(|p| p.is_file());
        let non_empty = |key: &str| {
            env.get(key)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        Self {
            model_root: dir("KINEKINO_MODEL_ROOT"),
            job_root: dir("KINEKINO_JOB_ROOT"),
            project_root: dir("KINEKINO_PROJECT_ROOT"),
            proposal_root: dir("KINEKINO_PROPOSAL_ROOT"),
            clip_project_root: dir("KINEKINO_CLIP_PROJECT_ROOT"),
            card_project_root: dir("KINEKINO_CARD_PROJECT_ROOT"),
            asset_project_root: dir("KINEKINO_ASSET_PROJECT_ROOT"),
            asset_build_config: file("KINEKINO_ASSET_BUILD_CONFIG"),
            asset_build_config_sha256: non_empty("KINEKINO_ASSET_BUILD_CONFIG_SHA256"),
            mock_inference: env
                .get("KINEKINO_MOCK_INFERENCE")
                .is_some_and(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes")),
            job_endpoint: non_empty("KINEKINO_JOB_ENDPOINT"),
        }
    }

    pub fn to_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        let mut push = |flag: &str, path: &Option<PathBuf>| {
            if let Some(p) = path.as_ref().filter(|p| p.is_dir()) {
                args.push(flag.to_owned());
                args.push(p.to_string_lossy().into_owned());
            }
        };
        push("--model-root", &self.model_root);
        push("--job-root", &self.job_root);
        push("--project-root", &self.project_root);
        push("--proposal-root", &self.proposal_root);
        push("--clip-project-root", &self.clip_project_root);
        push("--card-project-root", &self.card_project_root);
        push("--asset-project-root", &self.asset_project_root);
        if let Some(cfg) = &self.asset_build_config {
            args.push("--asset-build-config".into());
            args.push(cfg.to_string_lossy().into_owned());
        }
        if let Some(sha) = &self.asset_build_config_sha256 {
            args.push("--asset-build-config-sha256".into());
            args.push(sha.clone());
        }
        if self.mock_inference {
            args.push("--mock-inference".into());
        }
        args
    }
}

pub struct StudioBridge {
    args: Vec<String>,
    job_endpoint: Option<String>,
    mock_inference: bool,
    seq: AtomicU64,
}

impl StudioBridge {
    pub fn new(roots: StudioRoots) -> Self {
        Self {
            args: roots.to_args(),
            job_endpoint: roots.job_endpoint,
            mock_inference: roots.mock_inference,
            seq: AtomicU64::new(1),
        }
    }

    pub fn from_env(env: &Env) -> Self {
        Self::new(StudioRoots::from_env(env))
    }

    /// Serializes `ExportCardsJobRequest` into `production.export_cards` job `parameters`.
    pub fn export_cards_job_parameters(req: &ExportCardsJobRequest) -> Value {
        cards::export_cards_job_parameters(req)
    }

    /// Serializes `BuildAssetsRequestDto` into `production.build_assets` job `parameters`.
    pub fn build_assets_job_parameters(req: &BuildAssetsRequestDto) -> Value {
        production::asset2d::build_assets_job_parameters(req)
    }

    pub(super) fn call(
        &self,
        command: &str,
        expected_revision: Option<String>,
        payload: Value,
    ) -> Result<Value, StudioError> {
        let id = format!("studio-{}", self.seq.fetch_add(1, Ordering::Relaxed));
        let req = json!({
            "context": {
                "request_id": id,
                "api_version": "1",
                "expected_revision": expected_revision,
            },
            "command": command,
            "payload": payload,
        });
        let resp = kinekino_host::execute_with_args(&self.args, req);
        parse_host_response(resp)
    }

    pub(super) fn call_job_host(
        &self,
        command: &str,
        expected_revision: Option<String>,
        idempotency_key: Option<String>,
        payload: Value,
    ) -> Result<Value, StudioError> {
        if let Some(ep) = &self.job_endpoint {
            let id = format!("studio-{}", self.seq.fetch_add(1, Ordering::Relaxed));
            let req = json!({
                "context": {
                    "request_id": id,
                    "api_version": "1",
                    "expected_revision": expected_revision,
                    "idempotency_key": idempotency_key,
                },
                "command": command,
                "payload": payload,
            });
            return parse_host_response(kinekino_host::execute_endpoint_with_args(ep, req));
        }
        self.call(command, expected_revision, payload)
    }
}

fn parse_host_response(resp: Value) -> Result<Value, StudioError> {
    if resp["ok"].as_bool() == Some(true) {
        return Ok(resp["data"].clone());
    }
    let err = &resp["error"];
    Err(StudioError {
        code: err["code"].as_str().unwrap_or("internal").to_owned(),
        message: err["message"]
            .as_str()
            .unwrap_or("Studio SDK request failed")
            .to_owned(),
        remediation: err["remediation"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        retryable: err["retryable"].as_bool().unwrap_or(false),
        details: (!err["details"].is_null()).then(|| err["details"].clone()),
    })
}

fn cmd_supported(data: &Value, command: &str) -> bool {
    data["commands"].as_array().is_some_and(|cmds| {
        cmds.iter().any(|c| {
            c["command"].as_str() == Some(command) && c["status"].as_str() == Some("supported")
        })
    })
}

fn has_job_op(data: &Value, op: &str) -> bool {
    data["jobs"]["operations"]
        .as_array()
        .is_some_and(|ops| ops.iter().any(|o| o.as_str() == Some(op)))
}

impl StudioPort for StudioBridge {
    fn capabilities(&self) -> StudioCapabilities {
        let Ok(data) = self.call("capabilities", None, json!({})) else {
            return StudioCapabilities::default();
        };
        let remote = self.job_endpoint.as_deref().and_then(|_| {
            self.call_job_host("capabilities", None, None, json!({}))
                .ok()
        });
        let jobs_src = remote.as_ref().unwrap_or(&data);
        let jobs_exec = jobs_src["jobs"]["execution_host_available"]
            .as_bool()
            .unwrap_or(false);
        StudioCapabilities {
            jobs_read: data["jobs"]["read_backend_available"]
                .as_bool()
                .unwrap_or(false)
                || jobs_src["jobs"]["read_backend_available"]
                    .as_bool()
                    .unwrap_or(false),
            jobs_execution: jobs_exec,
            models_read: data["model_catalog"]["available"]
                .as_bool()
                .unwrap_or(false),
            models_verify: data["model_catalog"]["integrity_verification"]
                .as_bool()
                .unwrap_or(false),
            models_install: false,
            models_remove: false,
            projects_read: data["projects"]["backend_available"]
                .as_bool()
                .unwrap_or(false),
            projects_export: data["projects"]["export"]["available"]
                .as_bool()
                .unwrap_or(false),
            segment_detection: false,
            subtitles_convert: cmd_supported(&data, "subtitles.convert"),
            subtitles_ass_input: data["subtitles"]["ass"]
                .as_str()
                .is_some_and(|v| v != "output_only"),
            subtitles_transcribe: cmd_supported(&data, "subtitles.transcribe"),
            subtitles_ocr: data["subtitles"]["ocr"].as_str() == Some("supported"),
            proposals_read: cmd_supported(&data, "proposals.inspect"),
            proposals_list: cmd_supported(&data, "proposals.list"),
            proposals_export_subtitles: cmd_supported(&data, "proposals.export_subtitles"),
            frame_capture: data["frame_capture"]["dependency"]["available"]
                .as_bool()
                .unwrap_or(false),
            frame_capture_hdr_tonemap: data["frame_capture"]["dependency"]["hdr_tone_mapping"]
                .as_bool()
                .unwrap_or(false),
            snapshot_export: data["snapshot_export"]["available"]
                .as_bool()
                .unwrap_or(false),
            clip_projects: data["clip_projects"]["backend_available"]
                .as_bool()
                .unwrap_or(false),
            clip_sources_inspect: jobs_src["clip_sources"]["backend_available"]
                .as_bool()
                .unwrap_or(false),
            render_short_job: jobs_exec && has_job_op(jobs_src, "production.render_short"),
            job_batches: jobs_src["job_batches"]["backend_available"]
                .as_bool()
                .unwrap_or(false),
            card_projects: data["card_projects"]["backend_available"]
                .as_bool()
                .unwrap_or(false),
            card_templates: data["card_templates"]["backend_available"]
                .as_bool()
                .unwrap_or(false),
            card_review_png: cmd_supported(&data, "production.export_card_review_png"),
            export_cards_job: jobs_exec && has_job_op(jobs_src, "production.export_cards"),
            highlight_recommend: false,
            subject_segmentation: data["subject_segmentation"]["available"]
                .as_bool()
                .unwrap_or(false),
            subject_mask_refine: true,
            asset_projects: data["asset_projects"]["backend_available"]
                .as_bool()
                .unwrap_or(false),
            asset_build_direct: data["asset_build"]["available"].as_bool().unwrap_or(false),
            asset_build_job: jobs_exec && has_job_op(jobs_src, "production.build_assets"),
            asset2d_preview: true,
            projection_packaging: data["projection_packaging"]["available"]
                .as_bool()
                .unwrap_or(false),
            projection_mock_depth: self.mock_inference
                && data["projection_packaging"]["available"]
                    .as_bool()
                    .unwrap_or(false),
            projection_full_3d_research: false,
        }
    }

    fn detect_segments(
        &self,
        _media_path: Option<&str>,
    ) -> Result<DetectSegmentsOutcome, StudioError> {
        let _ = self.call("segments.detect", None, json!({}))?;
        Err(StudioError::unsupported(
            "자동 구간 감지는 현재 미지원입니다.",
        ))
    }

    fn list_jobs(&self, limit: usize) -> Result<JobListSnapshot, StudioError> {
        catalog::list_jobs(self, limit)
    }

    fn get_job(&self, job_id: &str) -> Result<JobDetail, StudioError> {
        catalog::get_job(self, job_id)
    }

    fn cancel_job(&self, job_id: &str, expected_attempt: u64) -> Result<JobDetail, StudioError> {
        catalog::cancel_job(self, job_id, expected_attempt)
    }

    fn retry_job(&self, job_id: &str, expected_revision: u64) -> Result<JobDetail, StudioError> {
        catalog::retry_job(self, job_id, expected_revision)
    }

    fn list_models(&self, task: Option<&str>) -> Result<ModelCatalogSnapshot, StudioError> {
        catalog::list_models(self, task)
    }

    fn inspect_model(&self, model_id: &str, revision: &str) -> Result<ModelDetail, StudioError> {
        catalog::inspect_model(self, model_id, revision)
    }

    fn verify_model(
        &self,
        model_id: &str,
        revision: &str,
        catalog_sha256: &str,
        maximum_bytes: u64,
    ) -> Result<ModelDetail, StudioError> {
        catalog::verify_model(self, model_id, revision, catalog_sha256, maximum_bytes)
    }

    fn inspect_project(
        &self,
        project_id: &str,
        revision: Option<u64>,
    ) -> Result<ProjectExportSummary, StudioError> {
        catalog::inspect_project(self, project_id, revision)
    }

    fn export_project(
        &self,
        req: &ExportProjectRequest,
    ) -> Result<ExportProjectReceipt, StudioError> {
        catalog::export_project(self, req)
    }

    fn preview_subtitle_convert(
        &self,
        req: &ConvertSubtitlesRequest,
    ) -> Result<ConvertSubtitlesPreview, StudioError> {
        subtitles::preview_subtitle_convert(req)
    }

    fn convert_subtitles(
        &self,
        req: &ConvertSubtitlesRequest,
    ) -> Result<ConvertSubtitlesReceipt, StudioError> {
        subtitles::convert_subtitles(self, req)
    }

    fn subtitles_from_transcript(
        &self,
        req: &TranscriptToSubtitlesRequest,
    ) -> Result<TranscriptToSubtitlesReceipt, StudioError> {
        subtitles::subtitles_from_transcript(self, req)
    }

    fn list_correction_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        subtitles::list_correction_proposals(self)
    }

    fn inspect_proposal(&self, proposal_id: &str) -> Result<CorrectionProposalDetail, StudioError> {
        subtitles::inspect_proposal(self, proposal_id)
    }

    fn edit_proposal_cues(
        &self,
        req: &EditProposalCuesRequest,
    ) -> Result<CorrectionProposalDetail, StudioError> {
        subtitles::edit_proposal_cues(self, req)
    }

    fn accept_proposal(
        &self,
        proposal_id: &str,
        target_source_revision: u64,
        expected_revision: u64,
    ) -> Result<ProposalAcceptanceSummary, StudioError> {
        subtitles::accept_proposal(self, proposal_id, target_source_revision, expected_revision)
    }

    fn export_accepted_subtitles(
        &self,
        req: &ExportAcceptedSubtitlesRequest,
    ) -> Result<ExportAcceptedSubtitlesReceipt, StudioError> {
        subtitles::export_accepted_subtitles(self, req)
    }

    fn read_subtitle_preview(&self, path: &str, max_bytes: usize) -> Result<String, StudioError> {
        subtitles::read_subtitle_preview(path, max_bytes)
    }

    fn transcribe_subtitles(&self, _media_path: Option<&str>) -> Result<(), StudioError> {
        let _ = self.call("subtitles.transcribe", None, json!({}))?;
        Err(StudioError::unsupported(
            "음성 인식(ASR)은 현재 미지원입니다.",
        ))
    }

    fn capture_frame(
        &self,
        req: &CaptureFrameRequest,
    ) -> Result<CapturedFrameReceipt, StudioError> {
        frame::capture_frame(self, req)
    }

    fn inspect_png_source(&self, path: &str) -> Result<PngSourceInfo, StudioError> {
        frame::inspect_png_source(path)
    }

    fn export_snapshot(
        &self,
        req: &ExportSnapshotRequest,
    ) -> Result<ExportSnapshotReceipt, StudioError> {
        frame::export_snapshot(self, req)
    }

    fn list_clip_presets(&self) -> Result<Vec<ClipPresetOption>, StudioError> {
        short::list_clip_presets(self)
    }

    fn inspect_clip_project(
        &self,
        document_id: &str,
        revision: Option<u64>,
    ) -> Result<ClipProjectSummary, StudioError> {
        short::inspect_clip_project(self, document_id, revision)
    }

    fn save_clip_project(
        &self,
        req: &SaveClipProjectRequest,
    ) -> Result<ClipProjectSummary, StudioError> {
        short::save_clip_project(self, req)
    }

    fn submit_render_short(&self, req: &RenderShortRequest) -> Result<JobDetail, StudioError> {
        short::submit_render_short(self, req)
    }

    fn list_highlight_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        short::list_highlight_proposals(self)
    }

    fn inspect_highlight_proposal(
        &self,
        proposal_id: &str,
    ) -> Result<HighlightProposalDetail, StudioError> {
        short::inspect_highlight_proposal(self, proposal_id)
    }

    fn edit_highlight_proposal(
        &self,
        req: &EditHighlightsRequest,
    ) -> Result<HighlightProposalDetail, StudioError> {
        short::edit_highlight_proposal(self, req)
    }

    fn inspect_job_batch(&self, batch_id: &str) -> Result<JobBatchSnapshot, StudioError> {
        short::inspect_job_batch(self, batch_id)
    }

    fn mutate_job_batch(
        &self,
        batch_id: &str,
        expected_revision: u64,
        action: JobBatchAction,
    ) -> Result<JobBatchSnapshot, StudioError> {
        short::mutate_job_batch(self, batch_id, expected_revision, action)
    }

    fn list_card_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        cards::list_card_proposals(self)
    }

    fn inspect_cards_proposal(
        &self,
        proposal_id: &str,
    ) -> Result<CardsProposalDetail, StudioError> {
        cards::inspect_cards_proposal(self, proposal_id)
    }

    fn edit_cards_proposal(
        &self,
        req: &EditCardsProposalRequest,
    ) -> Result<CardsProposalDetail, StudioError> {
        cards::edit_cards_proposal(self, req)
    }

    fn inspect_card_project(
        &self,
        document_id: &str,
        revision: Option<u64>,
    ) -> Result<CardProjectSummary, StudioError> {
        cards::inspect_card_project(self, document_id, revision)
    }

    fn save_card_project(
        &self,
        req: &SaveCardProjectRequest,
    ) -> Result<CardProjectSummary, StudioError> {
        cards::save_card_project(self, req)
    }

    fn list_card_templates(&self) -> Result<Vec<CardTemplateOption>, StudioError> {
        cards::list_card_templates(self)
    }

    fn export_card_review_png(
        &self,
        req: &ExportCardReviewPngRequest,
    ) -> Result<CardReviewPngReceipt, StudioError> {
        cards::export_card_review_png(self, req)
    }

    fn submit_export_cards(&self, req: &ExportCardsJobRequest) -> Result<JobDetail, StudioError> {
        cards::submit_export_cards(self, req)
    }

    fn segment_subject(
        &self,
        req: &SegmentSubjectRequestDto,
    ) -> Result<SegmentSubjectReceiptDto, StudioError> {
        production::subject::segment_subject(self, req)
    }

    fn refine_subject_mask(
        &self,
        req: &RefineSubjectMaskRequest,
    ) -> Result<SubjectMaskPreviewReceipt, StudioError> {
        production::subject::refine_subject_mask(req)
    }

    fn preview_asset2d(
        &self,
        req: &PreviewAsset2dRequest,
    ) -> Result<PreviewAsset2dReceipt, StudioError> {
        production::asset2d::preview_asset2d(req)
    }

    fn inspect_asset_project(
        &self,
        document_id: &str,
        revision: Option<u64>,
    ) -> Result<AssetProjectSummary, StudioError> {
        production::asset2d::inspect_asset_project(self, document_id, revision)
    }

    fn save_asset_project(
        &self,
        req: &SaveAssetProjectRequest,
    ) -> Result<AssetProjectSummary, StudioError> {
        production::asset2d::save_asset_project(self, req)
    }

    fn build_assets_direct(
        &self,
        req: &BuildAssetsRequestDto,
    ) -> Result<BuildAssetsReceiptDto, StudioError> {
        production::asset2d::build_assets_direct(self, req)
    }

    fn submit_build_assets_job(
        &self,
        req: &BuildAssetsRequestDto,
    ) -> Result<JobDetail, StudioError> {
        production::asset2d::submit_build_assets_job(self, req)
    }

    fn preview_projection(
        &self,
        req: &PreviewProjectionRequest,
    ) -> Result<PreviewProjectionReceipt, StudioError> {
        production::projection::preview_projection(self.mock_inference, req)
    }

    fn package_projection(
        &self,
        req: &PackageProjectionRequestDto,
    ) -> Result<PackageProjectionReceiptDto, StudioError> {
        production::projection::package_projection(self, req)
    }
}
