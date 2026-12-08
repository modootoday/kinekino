//! OS-neutral Studio SDK/Jobs port (`Class::Contract`).
use super::cards::*;
use super::frame::*;
use super::jobs::*;
use super::models::*;
use super::projection::*;
use super::shorts::*;
use super::subject_assets::*;
use super::subtitles::*;
use super::workspace::*;
use crate::projects::*;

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

    fn capture_frame(
        &self,
        _req: &CaptureFrameRequest,
    ) -> Result<CapturedFrameReceipt, StudioError> {
        Err(StudioError::unsupported(
            "프레임 캡처 어댑터가 연결되지 않았습니다 (production.capture_frame).",
        ))
    }
    fn inspect_png_source(&self, _path: &str) -> Result<PngSourceInfo, StudioError> {
        Err(StudioError::unsupported(
            "PNG 소스 검사를 지원하지 않습니다.",
        ))
    }
    fn export_snapshot(
        &self,
        _req: &ExportSnapshotRequest,
    ) -> Result<ExportSnapshotReceipt, StudioError> {
        Err(StudioError::unsupported(
            "스냅샷 크롭 내보내기가 연결되지 않았습니다 (production.export_snapshot).",
        ))
    }
    fn list_clip_presets(&self) -> Result<Vec<ClipPresetOption>, StudioError> {
        Err(StudioError::unsupported(
            "숏폼 프리셋 카탈로그를 조회할 수 없습니다.",
        ))
    }
    fn inspect_clip_project(
        &self,
        _document_id: &str,
        _revision: Option<u64>,
    ) -> Result<ClipProjectSummary, StudioError> {
        Err(StudioError::unsupported(
            "숏폼 프로젝트 저장소가 연결되지 않았습니다 (--clip-project-root).",
        ))
    }
    fn save_clip_project(
        &self,
        _req: &SaveClipProjectRequest,
    ) -> Result<ClipProjectSummary, StudioError> {
        Err(StudioError::unsupported(
            "숏폼 프로젝트 저장소가 연결되지 않았습니다 (--clip-project-root).",
        ))
    }
    fn submit_render_short(&self, _req: &RenderShortRequest) -> Result<JobDetail, StudioError> {
        Err(StudioError::unsupported(
            "숏폼 렌더링 작업은 실행 호스트(--job-endpoint) 연결이 필요합니다 (production.render_short).",
        ))
    }
    fn list_highlight_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        Err(StudioError::unsupported(
            "제안 저장소가 연결되지 않았습니다 (--proposal-root).",
        ))
    }
    fn inspect_highlight_proposal(
        &self,
        _proposal_id: &str,
    ) -> Result<HighlightProposalDetail, StudioError> {
        Err(StudioError::unsupported(
            "제안 저장소가 연결되지 않았습니다 (--proposal-root).",
        ))
    }
    fn edit_highlight_proposal(
        &self,
        _req: &EditHighlightsRequest,
    ) -> Result<HighlightProposalDetail, StudioError> {
        Err(StudioError::unsupported(
            "제안 저장소가 연결되지 않았습니다 (--proposal-root).",
        ))
    }
    fn inspect_job_batch(&self, _batch_id: &str) -> Result<JobBatchSnapshot, StudioError> {
        Err(StudioError::unsupported(
            "일괄 작업 백엔드는 실행 호스트(--job-endpoint) 연결이 필요합니다 (job_batches.inspect).",
        ))
    }
    fn mutate_job_batch(
        &self,
        _batch_id: &str,
        _expected_revision: u64,
        _action: JobBatchAction,
    ) -> Result<JobBatchSnapshot, StudioError> {
        Err(StudioError::unsupported(
            "일괄 작업 실행은 실행 호스트(--job-endpoint) 연결이 필요합니다.",
        ))
    }
    fn list_card_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        Err(StudioError::unsupported(
            "제안 저장소가 연결되지 않았습니다 (--proposal-root).",
        ))
    }
    fn inspect_cards_proposal(
        &self,
        _proposal_id: &str,
    ) -> Result<CardsProposalDetail, StudioError> {
        Err(StudioError::unsupported(
            "제안 저장소가 연결되지 않았습니다 (--proposal-root).",
        ))
    }
    fn edit_cards_proposal(
        &self,
        _req: &EditCardsProposalRequest,
    ) -> Result<CardsProposalDetail, StudioError> {
        Err(StudioError::unsupported(
            "제안 저장소가 연결되지 않았습니다 (--proposal-root).",
        ))
    }
    fn inspect_card_project(
        &self,
        _document_id: &str,
        _revision: Option<u64>,
    ) -> Result<CardProjectSummary, StudioError> {
        Err(StudioError::unsupported(
            "카드 프로젝트 저장소가 연결되지 않았습니다 (--card-project-root).",
        ))
    }
    fn save_card_project(
        &self,
        _req: &SaveCardProjectRequest,
    ) -> Result<CardProjectSummary, StudioError> {
        Err(StudioError::unsupported(
            "카드 프로젝트 저장소가 연결되지 않았습니다 (--card-project-root).",
        ))
    }
    fn list_card_templates(&self) -> Result<Vec<CardTemplateOption>, StudioError> {
        Err(StudioError::unsupported(
            "카드 템플릿 카탈로그를 사용할 수 없습니다.",
        ))
    }
    fn export_card_review_png(
        &self,
        _req: &ExportCardReviewPngRequest,
    ) -> Result<CardReviewPngReceipt, StudioError> {
        Err(StudioError::unsupported(
            "단일 카드 검토 PNG 내보내기는 Windows card-review-export 빌드가 필요합니다.",
        ))
    }
    fn submit_export_cards(&self, _req: &ExportCardsJobRequest) -> Result<JobDetail, StudioError> {
        Err(StudioError::unsupported(
            "카드 번들 내보내기 작업은 실행 호스트(--job-endpoint)와 card-review-export 빌드가 필요합니다.",
        ))
    }

    fn segment_subject(
        &self,
        _req: &SegmentSubjectRequestDto,
    ) -> Result<SegmentSubjectReceiptDto, StudioError> {
        Err(StudioError::unsupported(
            "피사체 분할 어댑터가 연결되지 않았습니다 (--mock-inference).",
        ))
    }

    fn refine_subject_mask(
        &self,
        _req: &RefineSubjectMaskRequest,
    ) -> Result<SubjectMaskPreviewReceipt, StudioError> {
        Err(StudioError::unsupported(
            "피사체 마스크 보정 미리보기가 연결되지 않았습니다.",
        ))
    }

    fn preview_asset2d(
        &self,
        _req: &PreviewAsset2dRequest,
    ) -> Result<PreviewAsset2dReceipt, StudioError> {
        Err(StudioError::unsupported(
            "2D 레이어 에셋 미리보기가 연결되지 않았습니다.",
        ))
    }

    fn inspect_asset_project(
        &self,
        _document_id: &str,
        _revision: Option<u64>,
    ) -> Result<AssetProjectSummary, StudioError> {
        Err(StudioError::unsupported(
            "2D 에셋 프로젝트 저장소가 연결되지 않았습니다 (--asset-project-root).",
        ))
    }

    fn save_asset_project(
        &self,
        _req: &SaveAssetProjectRequest,
    ) -> Result<AssetProjectSummary, StudioError> {
        Err(StudioError::unsupported(
            "2D 에셋 프로젝트 저장소가 연결되지 않았습니다 (--asset-project-root).",
        ))
    }

    fn build_assets_direct(
        &self,
        _req: &BuildAssetsRequestDto,
    ) -> Result<BuildAssetsReceiptDto, StudioError> {
        Err(StudioError::unsupported(
            "직접 2D 에셋 빌드는 --asset-build-config 및 --asset-build-config-sha256 설정이 필요합니다 (production.build_assets).",
        ))
    }

    fn submit_build_assets_job(
        &self,
        _req: &BuildAssetsRequestDto,
    ) -> Result<JobDetail, StudioError> {
        Err(StudioError::unsupported(
            "2D 에셋 빌드 작업은 실행 호스트(--job-endpoint) 연결이 필요합니다 (production.build_assets).",
        ))
    }

    fn preview_projection(
        &self,
        _req: &PreviewProjectionRequest,
    ) -> Result<PreviewProjectionReceipt, StudioError> {
        Err(StudioError::unsupported(
            "3D 투영 미리보기가 연결되지 않았습니다.",
        ))
    }

    fn package_projection(
        &self,
        _req: &PackageProjectionRequestDto,
    ) -> Result<PackageProjectionReceiptDto, StudioError> {
        Err(StudioError::unsupported(
            "3D 투영 패키지 내보내기가 연결되지 않았습니다 (production.package_projection).",
        ))
    }
}
