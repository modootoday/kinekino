//! OS-neutral Studio SDK/Jobs port (`Class::Contract`).
use super::dto::*;
use super::subtitles_dto::*;

/// Consumed by `kinekino-player-ui` (`Class::Adapter`) and composed in `kinekino-app`.
pub trait StudioPort: Send + Sync {
    fn capabilities(&self) -> StudioCapabilities;

    fn detect_segments(
        &self,
        media_path: Option<&str>,
    ) -> Result<DetectSegmentsOutcome, StudioError>;

    fn list_jobs(&self, limit: usize) -> Result<JobListSnapshot, StudioError>;
    fn get_job(&self, job_id: &str) -> Result<JobDetail, StudioError>;
    fn cancel_job(&self, job_id: &str, expected_attempt: u64) -> Result<JobDetail, StudioError>;
    fn retry_job(&self, job_id: &str, expected_revision: u64) -> Result<JobDetail, StudioError>;

    fn list_models(&self, task: Option<&str>) -> Result<ModelCatalogSnapshot, StudioError>;
    fn inspect_model(&self, model_id: &str, revision: &str) -> Result<ModelDetail, StudioError>;
    fn verify_model(
        &self,
        model_id: &str,
        revision: &str,
        catalog_sha256: &str,
        maximum_bytes: u64,
    ) -> Result<ModelDetail, StudioError>;

    fn inspect_project(
        &self,
        project_id: &str,
        revision: Option<u64>,
    ) -> Result<ProjectExportSummary, StudioError>;
    fn export_project(
        &self,
        req: &ExportProjectRequest,
    ) -> Result<ExportProjectReceipt, StudioError>;

    fn preview_subtitle_convert(
        &self,
        req: &ConvertSubtitlesRequest,
    ) -> Result<ConvertSubtitlesPreview, StudioError>;
    fn convert_subtitles(
        &self,
        req: &ConvertSubtitlesRequest,
    ) -> Result<ConvertSubtitlesReceipt, StudioError>;
    fn subtitles_from_transcript(
        &self,
        req: &TranscriptToSubtitlesRequest,
    ) -> Result<TranscriptToSubtitlesReceipt, StudioError>;
    fn list_correction_proposals(&self) -> Result<CorrectionProposalList, StudioError>;
    fn inspect_proposal(&self, proposal_id: &str) -> Result<CorrectionProposalDetail, StudioError>;
    fn edit_proposal_cues(
        &self,
        req: &EditProposalCuesRequest,
    ) -> Result<CorrectionProposalDetail, StudioError>;
    fn accept_proposal(
        &self,
        proposal_id: &str,
        target_source_revision: u64,
        expected_revision: u64,
    ) -> Result<ProposalAcceptanceSummary, StudioError>;
    fn export_accepted_subtitles(
        &self,
        req: &ExportAcceptedSubtitlesRequest,
    ) -> Result<ExportAcceptedSubtitlesReceipt, StudioError>;
    fn read_subtitle_preview(&self, path: &str, max_bytes: usize) -> Result<String, StudioError>;
    fn transcribe_subtitles(&self, _media_path: Option<&str>) -> Result<(), StudioError> {
        Err(StudioError::unsupported(
            "음성 인식(ASR)은 현재 미지원입니다 (subtitles.transcribe: unsupported).",
        ))
    }
    fn run_ocr(&self, _media_path: Option<&str>) -> Result<(), StudioError> {
        Err(StudioError::unsupported(
            "화면 OCR은 현재 미지원입니다 (subtitles.ocr: unsupported).",
        ))
    }
}
