use super::{
    API_VERSION, ApiError, build_assets, commands, package_projection, segment_subject,
    snapshot_export,
};
use crate::application::frame_capture::{FrameCapturePort, UnavailableFrameCapture};
use crate::application::model_review::{ReviewStore, UnavailableReviewStore};
use crate::application::playback_control::{PlaybackControlPort, UnavailablePlaybackControl};
use crate::application::playback_status::{PlaybackStatusPort, UnavailablePlaybackStatus};
use crate::application::subtitles::storage::{SubtitleStorage, UnavailableStorage};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
pub struct Response {
    pub api_version: &'static str,
    pub request_id: String,
    pub ok: bool,
    pub data: Option<Value>,
    pub error: Option<ApiError>,
}

impl Response {
    pub fn failure(request_id: String, mut error: ApiError) -> Self {
        let request_id = if commands::valid_request_id(&request_id) {
            request_id
        } else {
            "cli".into()
        };
        error.request_id = request_id.clone();
        Self {
            api_version: API_VERSION,
            request_id,
            ok: false,
            data: None,
            error: Some(error),
        }
    }
}

pub struct PlayerSdk<
    S = UnavailableStorage,
    D = UnavailableFrameCapture,
    P = UnavailablePlaybackStatus,
    C = UnavailablePlaybackControl,
    R = UnavailableReviewStore,
> {
    pub(super) storage: S,
    pub(super) frame_capture: D,
    pub(super) snapshot_export: Option<std::sync::Arc<snapshot_export::SnapshotPort>>,
    pub(super) subject_segmentation: Option<std::sync::Arc<segment_subject::SegmentPort>>,
    pub(super) asset_build: Option<std::sync::Arc<build_assets::BuildPort>>,
    pub(super) projection_packaging: Option<std::sync::Arc<package_projection::ProjectionPort>>,
    pub(super) card_export:
        Option<std::sync::Arc<dyn crate::application::proposals::card_export::CardImagePort>>,
    pub(super) skip_host: std::sync::Arc<dyn crate::application::skip_segments::host::SkipHostApi>,
    pub(super) playback_status: P,
    pub(super) playback_control: C,
    pub(super) review_store: R,
    pub(super) review_source:
        Option<std::sync::Arc<dyn crate::application::review_source::api::ReviewSourceApi>>,
    pub(super) review_playback: Option<
        std::sync::Arc<crate::application::review_playback::sessions::ReviewPlaybackSessions>,
    >,
    pub(super) proposal_store: std::sync::Arc<dyn crate::application::proposals::ProposalStore>,
    pub(super) project_store: std::sync::Arc<dyn crate::application::projects::ProjectStore>,
    pub(super) project_export:
        Option<std::sync::Arc<dyn crate::application::projects::ProjectExportTarget>>,
    pub(super) card_project_store:
        Option<std::sync::Arc<dyn crate::application::card_projects::CardProjectStore>>,
    pub(super) asset_artifact_inspector:
        Option<std::sync::Arc<dyn crate::application::asset_artifacts::AssetArtifactInspector>>,
    pub(super) asset_source_archives: Option<
        std::sync::Arc<dyn crate::application::asset_source_archives::AssetSourceArchivePort>,
    >,
    pub(super) asset_project_store:
        Option<std::sync::Arc<dyn crate::application::asset_projects::AssetProjectStore>>,
    pub(super) clip_project_store:
        Option<std::sync::Arc<dyn crate::application::clip_projects::ClipProjectStore>>,
    pub(super) clip_source_inspector:
        Option<std::sync::Arc<dyn crate::application::clip_render::ClipSourceInspector>>,
    pub(super) card_templates:
        Option<std::sync::Arc<dyn crate::application::card_bundle::CardTemplateCatalogPort>>,
    pub(super) clip_presets:
        Option<std::sync::Arc<dyn crate::application::clip_render::presets::ClipPresetCatalogPort>>,
    pub(super) jobs: std::sync::Arc<dyn crate::application::jobs::JobsApi>,
    pub(super) job_batches:
        Option<std::sync::Arc<dyn crate::application::job_batches::service::BatchApi>>,
    pub(super) catalog: std::sync::Arc<dyn crate::application::catalog::CatalogApi>,
    pub(super) model_catalog:
        Option<std::sync::Arc<dyn crate::application::model_catalog::ModelCatalogPort>>,
    pub(super) speaker_annotations:
        Option<std::sync::Arc<dyn crate::application::speaker_annotations::SpeakerDocumentFiles>>,
    pub(super) episode_transitions: Option<
        std::sync::Arc<crate::application::playback_session::transition::EpisodeTransitions>,
    >,
    pub(super) episode_playback:
        Option<std::sync::Arc<crate::application::playback_session::EpisodePlaybackSessions>>,
}

impl Default for PlayerSdk<UnavailableStorage> {
    fn default() -> Self {
        Self::new(UnavailableStorage)
    }
}

impl<S: SubtitleStorage> PlayerSdk<S> {
    pub fn new(storage: S) -> Self {
        Self {
            storage,
            frame_capture: UnavailableFrameCapture,
            snapshot_export: None,
            subject_segmentation: None,
            asset_build: None,
            projection_packaging: None,
            card_export: None,
            card_project_store: None,
            asset_project_store: None,
            asset_source_archives: None,
            asset_artifact_inspector: None,
            clip_project_store: None,
            clip_source_inspector: None,
            card_templates: None,
            clip_presets: None,
            skip_host: std::sync::Arc::new(
                crate::application::skip_segments::host::UnavailableSkipHost,
            ),
            playback_status: UnavailablePlaybackStatus,
            playback_control: UnavailablePlaybackControl,
            review_store: UnavailableReviewStore,
            review_source: None,
            review_playback: None,
            jobs: std::sync::Arc::new(crate::application::jobs::UnavailableJobs),
            job_batches: None,
            catalog: std::sync::Arc::new(crate::application::catalog::UnavailableCatalog),
            model_catalog: None,
            speaker_annotations: None,
            episode_playback: None,
            episode_transitions: None,
            project_export: None,
            project_store: std::sync::Arc::new(
                crate::application::projects::UnavailableProjectStore,
            ),
            proposal_store: std::sync::Arc::new(
                crate::application::proposals::UnavailableProposalStore,
            ),
        }
    }
}

impl<
    S: SubtitleStorage,
    D: FrameCapturePort,
    P: PlaybackStatusPort,
    C: PlaybackControlPort,
    R: ReviewStore,
> PlayerSdk<S, D, P, C, R>
{
    pub fn with_frame_capture<F: FrameCapturePort>(
        self,
        frame_capture: F,
    ) -> PlayerSdk<S, F, P, C, R> {
        PlayerSdk {
            storage: self.storage,
            frame_capture,
            snapshot_export: self.snapshot_export,
            subject_segmentation: self.subject_segmentation,
            asset_build: self.asset_build,
            projection_packaging: self.projection_packaging,
            card_export: self.card_export,
            skip_host: self.skip_host,
            playback_status: self.playback_status,
            playback_control: self.playback_control,
            review_store: self.review_store,
            review_source: self.review_source,
            proposal_store: self.proposal_store,
            review_playback: self.review_playback,
            project_store: self.project_store,
            project_export: self.project_export,
            card_project_store: self.card_project_store,
            asset_project_store: self.asset_project_store,
            asset_source_archives: self.asset_source_archives,
            asset_artifact_inspector: self.asset_artifact_inspector,
            clip_project_store: self.clip_project_store,
            clip_source_inspector: self.clip_source_inspector,
            card_templates: self.card_templates,
            clip_presets: self.clip_presets,
            jobs: self.jobs,
            job_batches: self.job_batches,
            catalog: self.catalog,
            model_catalog: self.model_catalog,
            speaker_annotations: self.speaker_annotations,
            episode_playback: self.episode_playback,
            episode_transitions: self.episode_transitions,
        }
    }
    pub fn with_playback_status<F: PlaybackStatusPort>(
        self,
        playback_status: F,
    ) -> PlayerSdk<S, D, F, C, R> {
        PlayerSdk {
            storage: self.storage,
            frame_capture: self.frame_capture,
            snapshot_export: self.snapshot_export,
            subject_segmentation: self.subject_segmentation,
            asset_build: self.asset_build,
            projection_packaging: self.projection_packaging,
            card_export: self.card_export,
            skip_host: self.skip_host,
            playback_status,
            playback_control: self.playback_control,
            review_store: self.review_store,
            review_source: self.review_source,
            proposal_store: self.proposal_store,
            review_playback: self.review_playback,
            project_store: self.project_store,
            project_export: self.project_export,
            card_project_store: self.card_project_store,
            asset_project_store: self.asset_project_store,
            asset_source_archives: self.asset_source_archives,
            asset_artifact_inspector: self.asset_artifact_inspector,
            clip_project_store: self.clip_project_store,
            clip_source_inspector: self.clip_source_inspector,
            card_templates: self.card_templates,
            clip_presets: self.clip_presets,
            jobs: self.jobs,
            job_batches: self.job_batches,
            catalog: self.catalog,
            model_catalog: self.model_catalog,
            speaker_annotations: self.speaker_annotations,
            episode_playback: self.episode_playback,
            episode_transitions: self.episode_transitions,
        }
    }
    pub fn with_playback_control<F: PlaybackControlPort>(
        self,
        playback_control: F,
    ) -> PlayerSdk<S, D, P, F, R> {
        PlayerSdk {
            storage: self.storage,
            frame_capture: self.frame_capture,
            snapshot_export: self.snapshot_export,
            subject_segmentation: self.subject_segmentation,
            asset_build: self.asset_build,
            projection_packaging: self.projection_packaging,
            card_export: self.card_export,
            skip_host: self.skip_host,
            playback_status: self.playback_status,
            playback_control,
            review_store: self.review_store,
            review_source: self.review_source,
            proposal_store: self.proposal_store,
            review_playback: self.review_playback,
            project_store: self.project_store,
            project_export: self.project_export,
            card_project_store: self.card_project_store,
            asset_project_store: self.asset_project_store,
            asset_source_archives: self.asset_source_archives,
            asset_artifact_inspector: self.asset_artifact_inspector,
            clip_project_store: self.clip_project_store,
            clip_source_inspector: self.clip_source_inspector,
            card_templates: self.card_templates,
            clip_presets: self.clip_presets,
            jobs: self.jobs,
            job_batches: self.job_batches,
            catalog: self.catalog,
            model_catalog: self.model_catalog,
            speaker_annotations: self.speaker_annotations,
            episode_playback: self.episode_playback,
            episode_transitions: self.episode_transitions,
        }
    }
    pub fn with_review_store<F: ReviewStore>(self, review_store: F) -> PlayerSdk<S, D, P, C, F> {
        PlayerSdk {
            storage: self.storage,
            frame_capture: self.frame_capture,
            snapshot_export: self.snapshot_export,
            subject_segmentation: self.subject_segmentation,
            asset_build: self.asset_build,
            projection_packaging: self.projection_packaging,
            card_export: self.card_export,
            skip_host: self.skip_host,
            playback_status: self.playback_status,
            playback_control: self.playback_control,
            review_store,
            review_source: self.review_source,
            proposal_store: self.proposal_store,
            review_playback: self.review_playback,
            project_store: self.project_store,
            project_export: self.project_export,
            card_project_store: self.card_project_store,
            asset_project_store: self.asset_project_store,
            asset_source_archives: self.asset_source_archives,
            asset_artifact_inspector: self.asset_artifact_inspector,
            clip_project_store: self.clip_project_store,
            clip_source_inspector: self.clip_source_inspector,
            card_templates: self.card_templates,
            clip_presets: self.clip_presets,
            jobs: self.jobs,
            job_batches: self.job_batches,
            catalog: self.catalog,
            model_catalog: self.model_catalog,
            speaker_annotations: self.speaker_annotations,
            episode_playback: self.episode_playback,
            episode_transitions: self.episode_transitions,
        }
    }
    pub fn with_review_source(
        mut self,
        api: impl crate::application::review_source::api::ReviewSourceApi + 'static,
    ) -> Self {
        self.review_source = Some(std::sync::Arc::new(api));
        self
    }
    pub fn with_review_playback_sessions(
        mut self,
        sessions: std::sync::Arc<
            crate::application::review_playback::sessions::ReviewPlaybackSessions,
        >,
    ) -> Self {
        self.review_playback = Some(sessions);
        self
    }
    pub fn with_proposal_store(
        mut self,
        store: impl crate::application::proposals::ProposalStore + 'static,
    ) -> Self {
        self.proposal_store = std::sync::Arc::new(store);
        self
    }
    pub fn with_card_image_export(
        mut self,
        port: impl crate::application::proposals::card_export::CardImagePort + 'static,
    ) -> Self {
        self.card_export = Some(std::sync::Arc::new(port));
        self
    }
    pub fn with_skip_host(
        mut self,
        host: std::sync::Arc<dyn crate::application::skip_segments::host::SkipHostApi>,
    ) -> Self {
        self.skip_host = host;
        self
    }
    pub fn with_shared_episode_playback(
        mut self,
        sessions: std::sync::Arc<crate::application::playback_session::EpisodePlaybackSessions>,
    ) -> Self {
        self.episode_playback = Some(sessions);
        self
    }
    pub fn with_snapshot_export(
        mut self,
        port: impl crate::application::snapshot_export::SnapshotExportPort + Send + Sync + 'static,
    ) -> Self {
        self.snapshot_export = Some(std::sync::Arc::new(port));
        self
    }
    pub fn with_subject_segmentation(
        mut self,
        port: impl crate::application::segment_subject::SubjectSegmentationPort + Send + Sync + 'static,
    ) -> Self {
        self.subject_segmentation = Some(std::sync::Arc::new(port));
        self
    }
    pub fn with_asset_build(
        mut self,
        port: impl crate::application::asset_bundle::AssetBuildPort + 'static,
    ) -> Self {
        self.asset_build = Some(std::sync::Arc::new(port));
        self
    }
    pub fn with_shared_asset_build(
        mut self,
        port: std::sync::Arc<dyn crate::application::asset_bundle::AssetBuildPort>,
    ) -> Self {
        self.asset_build = Some(port);
        self
    }
    pub fn with_projection_packaging(
        mut self,
        port: impl crate::application::projection::ProjectionPackagePort + 'static,
    ) -> Self {
        self.projection_packaging = Some(std::sync::Arc::new(port));
        self
    }
    pub fn with_project_store(
        mut self,
        store: impl crate::application::projects::ProjectStore + 'static,
    ) -> Self {
        self.project_store = std::sync::Arc::new(store);
        self
    }
    /// Adds the create-only destination used by `projects.export`.
    pub fn with_project_export(
        mut self,
        target: impl crate::application::projects::ProjectExportTarget + 'static,
    ) -> Self {
        self.project_export = Some(std::sync::Arc::new(target));
        self
    }
    pub fn with_card_project_store(
        mut self,
        store: impl crate::application::card_projects::CardProjectStore + 'static,
    ) -> Self {
        self.card_project_store = Some(std::sync::Arc::new(store));
        self
    }
    pub fn with_asset_source_archives(
        mut self,
        port: std::sync::Arc<dyn crate::application::asset_source_archives::AssetSourceArchivePort>,
    ) -> Self {
        self.asset_source_archives = Some(port);
        self
    }
    pub fn with_asset_artifact_inspector(
        mut self,
        port: std::sync::Arc<dyn crate::application::asset_artifacts::AssetArtifactInspector>,
    ) -> Self {
        self.asset_artifact_inspector = Some(port);
        self
    }
    pub fn with_asset_project_store(
        mut self,
        store: impl crate::application::asset_projects::AssetProjectStore + 'static,
    ) -> Self {
        self.asset_project_store = Some(std::sync::Arc::new(store));
        self
    }
    pub fn with_shared_asset_project_store(
        mut self,
        store: std::sync::Arc<dyn crate::application::asset_projects::AssetProjectStore>,
    ) -> Self {
        self.asset_project_store = Some(store);
        self
    }
    pub fn with_clip_project_store(
        mut self,
        store: impl crate::application::clip_projects::ClipProjectStore + 'static,
    ) -> Self {
        self.clip_project_store = Some(std::sync::Arc::new(store));
        self
    }
    pub fn with_jobs(
        mut self,
        jobs: std::sync::Arc<dyn crate::application::jobs::JobsApi>,
    ) -> Self {
        self.jobs = jobs;
        self.job_batches = None;
        self
    }
    pub fn with_shared_clip_project_store(
        mut self,
        store: std::sync::Arc<dyn crate::application::clip_projects::ClipProjectStore>,
    ) -> Self {
        self.clip_project_store = Some(store);
        self
    }
    pub fn with_clip_source_inspector(
        mut self,
        inspector: std::sync::Arc<dyn crate::application::clip_render::ClipSourceInspector>,
    ) -> Self {
        self.clip_source_inspector = Some(inspector);
        self
    }
    pub fn with_job_batches(
        mut self,
        batches: std::sync::Arc<dyn crate::application::job_batches::service::BatchApi>,
    ) -> Self {
        self.job_batches = Some(batches);
        self
    }
    pub fn with_shared_card_project_store(
        mut self,
        store: std::sync::Arc<dyn crate::application::card_projects::CardProjectStore>,
    ) -> Self {
        self.card_project_store = Some(store);
        self
    }
    pub fn with_card_template_catalog(
        mut self,
        port: std::sync::Arc<dyn crate::application::card_bundle::CardTemplateCatalogPort>,
    ) -> Self {
        self.card_templates = Some(port);
        self
    }
    pub fn with_clip_preset_catalog(
        mut self,
        port: std::sync::Arc<dyn crate::application::clip_render::presets::ClipPresetCatalogPort>,
    ) -> Self {
        self.clip_presets = Some(port);
        self
    }
    pub fn with_catalog(
        mut self,
        catalog: impl crate::application::catalog::CatalogApi + 'static,
    ) -> Self {
        self.catalog = std::sync::Arc::new(catalog);
        self
    }
    pub fn with_model_catalog(
        mut self,
        catalog: impl crate::application::model_catalog::ModelCatalogPort + 'static,
    ) -> Self {
        self.model_catalog = Some(std::sync::Arc::new(catalog));
        self
    }
    pub fn with_speaker_documents(
        mut self,
        files: impl crate::application::speaker_annotations::SpeakerDocumentFiles + 'static,
    ) -> Self {
        self.speaker_annotations = Some(std::sync::Arc::new(files));
        self
    }
    pub fn with_episode_transitions(
        mut self,
        transitions: crate::application::playback_session::transition::EpisodeTransitions,
    ) -> Self {
        self.episode_transitions = Some(std::sync::Arc::new(transitions));
        self
    }
    pub fn with_episode_playback(
        mut self,
        sessions: crate::application::playback_session::EpisodePlaybackSessions,
    ) -> Self {
        self.episode_playback = Some(std::sync::Arc::new(sessions));
        self
    }
}
