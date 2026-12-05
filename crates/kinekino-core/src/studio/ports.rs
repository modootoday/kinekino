//! OS-neutral Studio SDK/Jobs port (`Class::Contract`).
use super::dto::*;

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
}
