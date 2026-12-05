//! Async Studio worker off the UI thread with monotonic generation tokens per slot.
use kinekino_core::studio::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StudioSlot {
    OverviewDetect,
    QueueList,
    QueueDetail,
    QueueMutate,
    ModelsList,
    ModelsDetail,
    ExportInspect,
    ExportRun,
    SubtitlesTranscribe,
    SubtitlesFromTranscript,
    SubtitlesOcrModels,
    CorrList,
    CorrInspect,
    CorrMutate,
    CorrExport,
    ConvPreview,
    ConvRun,
    FrameCapture,
    FrameInspectPng,
    SnapshotExport,
    ShortPresets,
    ShortClipInspect,
    ShortClipSave,
    ShortRenderJob,
    ShortRecList,
    ShortRecInspect,
    ShortRecMutate,
    ShortBatchInspect,
    ShortBatchMutate,
    CardsList,
    CardsInspect,
    CardsMutate,
    CardsProjInspect,
    CardsProjSave,
    CardsTemplates,
    CardsInspectPng,
    CardsReviewPng,
    CardsExportJob,
    SubjectInspectPng,
    SubjectCaptureFrame,
    SubjectSegment,
    SubjectRefine,
    Asset2dPreview,
    AssetProjInspect,
    AssetProjSave,
    AssetBuildDirect,
    AssetBuildJob,
    ProjPreview,
    ProjPackage,
}

pub enum StudioReply {
    DetectSegments(Result<DetectSegmentsOutcome, StudioError>),
    JobList(Result<JobListSnapshot, StudioError>),
    JobDetail(Result<JobDetail, StudioError>),
    JobMutated(Result<JobDetail, StudioError>),
    ModelList(Result<ModelCatalogSnapshot, StudioError>),
    ModelDetail(Result<ModelDetail, StudioError>),
    ProjectSummary(Result<ProjectExportSummary, StudioError>),
    ProjectExported(Result<ExportProjectReceipt, StudioError>),
    Transcribe(Result<(), StudioError>),
    FromTranscript(Result<TranscriptToSubtitlesReceipt, StudioError>),
    OcrModels(Result<ModelCatalogSnapshot, StudioError>),
    CorrList(Result<CorrectionProposalList, StudioError>),
    CorrDetail(Result<CorrectionProposalDetail, StudioError>),
    CorrAccepted(Result<ProposalAcceptanceSummary, StudioError>),
    CorrExported(Result<ExportAcceptedSubtitlesReceipt, StudioError>),
    ConvPreview(Result<ConvertSubtitlesPreview, StudioError>),
    ConvReceipt(Result<ConvertSubtitlesReceipt, StudioError>),
    FrameCaptured(Result<CapturedFrameReceipt, StudioError>),
    FramePngInspected(Result<PngSourceInfo, StudioError>),
    SnapshotExported(Result<ExportSnapshotReceipt, StudioError>),
    ShortPresets(Result<Vec<ClipPresetOption>, StudioError>),
    ShortClipProject(Result<ClipProjectSummary, StudioError>),
    ShortRendered(Result<JobDetail, StudioError>),
    ShortRecList(Result<CorrectionProposalList, StudioError>),
    ShortRecDetail(Result<HighlightProposalDetail, StudioError>),
    ShortRecAccepted(Result<ProposalAcceptanceSummary, StudioError>),
    ShortBatch(Result<JobBatchSnapshot, StudioError>),
    CardsList(Result<CorrectionProposalList, StudioError>),
    CardsDetail(Result<CardsProposalDetail, StudioError>),
    CardsAccepted(Result<ProposalAcceptanceSummary, StudioError>),
    CardsProject(Result<CardProjectSummary, StudioError>),
    CardsTemplates(Result<Vec<CardTemplateOption>, StudioError>),
    CardsPngInspected(Result<PngSourceInfo, StudioError>),
    CardsReviewPng(Result<CardReviewPngReceipt, StudioError>),
    CardsExportJob(Result<JobDetail, StudioError>),
    SubjectPngInspected(Result<PngSourceInfo, StudioError>),
    SubjectFrameCaptured(Result<CapturedFrameReceipt, StudioError>),
    SubjectSegmented(Result<SegmentSubjectReceiptDto, StudioError>),
    SubjectRefined(Result<SubjectMaskPreviewReceipt, StudioError>),
    Asset2dPreviewed(Result<PreviewAsset2dReceipt, StudioError>),
    AssetProject(Result<AssetProjectSummary, StudioError>),
    AssetBuiltDirect(Result<BuildAssetsReceiptDto, StudioError>),
    AssetBuiltJob(Result<JobDetail, StudioError>),
    ProjPreviewed(Result<PreviewProjectionReceipt, StudioError>),
    ProjPackaged(Result<PackageProjectionReceiptDto, StudioError>),
}

enum WorkerOutcome {
    Reply(Box<StudioReply>),
    Panicked,
}

struct Envelope {
    slot: StudioSlot,
    generation: u64,
    outcome: WorkerOutcome,
}

struct PanicGuard {
    tx: Sender<Envelope>,
    slot: StudioSlot,
    generation: u64,
    armed: bool,
}

impl Drop for PanicGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = self.tx.send(Envelope {
                slot: self.slot,
                generation: self.generation,
                outcome: WorkerOutcome::Panicked,
            });
        }
    }
}

pub struct StudioWorker {
    port: Arc<dyn StudioPort>,
    tx: Sender<Envelope>,
    rx: Receiver<Envelope>,
    seq: u64,
    latest: BTreeMap<StudioSlot, u64>,
    in_flight: BTreeMap<StudioSlot, u64>,
}

impl StudioWorker {
    pub fn new(port: Box<dyn StudioPort>) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            port: Arc::from(port),
            tx,
            rx,
            seq: 0,
            latest: BTreeMap::new(),
            in_flight: BTreeMap::new(),
        }
    }

    pub fn capabilities_sync(&self) -> StudioCapabilities {
        self.port.capabilities()
    }

    pub fn dispatch(
        &mut self,
        slot: StudioSlot,
        call: impl FnOnce(&dyn StudioPort) -> StudioReply + Send + 'static,
    ) {
        self.seq += 1;
        let generation = self.seq;
        self.latest.insert(slot, generation);
        self.in_flight.insert(slot, generation);
        let port = Arc::clone(&self.port);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut guard = PanicGuard {
                tx: tx.clone(),
                slot,
                generation,
                armed: true,
            };
            let reply = call(port.as_ref());
            guard.armed = false;
            let _ = tx.send(Envelope {
                slot,
                generation,
                outcome: WorkerOutcome::Reply(Box::new(reply)),
            });
        });
    }

    fn panic_reply(slot: StudioSlot) -> StudioReply {
        let err = StudioError {
            code: "internal".into(),
            message: "스튜디오 작업자 실행 중 예기치 않은 오류가 발생했습니다.".into(),
            remediation: Some("작업을 다시 시도하세요.".into()),
            retryable: true,
            details: None,
        };
        match slot {
            StudioSlot::OverviewDetect => StudioReply::DetectSegments(Err(err)),
            StudioSlot::QueueList => StudioReply::JobList(Err(err)),
            StudioSlot::QueueDetail => StudioReply::JobDetail(Err(err)),
            StudioSlot::QueueMutate => StudioReply::JobMutated(Err(err)),
            StudioSlot::ModelsList => StudioReply::ModelList(Err(err)),
            StudioSlot::ModelsDetail => StudioReply::ModelDetail(Err(err)),
            StudioSlot::ExportInspect => StudioReply::ProjectSummary(Err(err)),
            StudioSlot::ExportRun => StudioReply::ProjectExported(Err(err)),
            StudioSlot::SubtitlesTranscribe => StudioReply::Transcribe(Err(err)),
            StudioSlot::SubtitlesFromTranscript => StudioReply::FromTranscript(Err(err)),
            StudioSlot::SubtitlesOcrModels => StudioReply::OcrModels(Err(err)),
            StudioSlot::CorrList => StudioReply::CorrList(Err(err)),
            StudioSlot::CorrInspect | StudioSlot::CorrMutate => StudioReply::CorrDetail(Err(err)),
            StudioSlot::CorrExport => StudioReply::CorrExported(Err(err)),
            StudioSlot::ConvPreview => StudioReply::ConvPreview(Err(err)),
            StudioSlot::ConvRun => StudioReply::ConvReceipt(Err(err)),
            StudioSlot::FrameCapture => StudioReply::FrameCaptured(Err(err)),
            StudioSlot::FrameInspectPng => StudioReply::FramePngInspected(Err(err)),
            StudioSlot::SnapshotExport => StudioReply::SnapshotExported(Err(err)),
            StudioSlot::ShortPresets => StudioReply::ShortPresets(Err(err)),
            StudioSlot::ShortClipInspect | StudioSlot::ShortClipSave => {
                StudioReply::ShortClipProject(Err(err))
            }
            StudioSlot::ShortRenderJob => StudioReply::ShortRendered(Err(err)),
            StudioSlot::ShortRecList => StudioReply::ShortRecList(Err(err)),
            StudioSlot::ShortRecInspect | StudioSlot::ShortRecMutate => {
                StudioReply::ShortRecDetail(Err(err))
            }
            StudioSlot::ShortBatchInspect | StudioSlot::ShortBatchMutate => {
                StudioReply::ShortBatch(Err(err))
            }
            StudioSlot::CardsList => StudioReply::CardsList(Err(err)),
            StudioSlot::CardsInspect | StudioSlot::CardsMutate => {
                StudioReply::CardsDetail(Err(err))
            }
            StudioSlot::CardsProjInspect | StudioSlot::CardsProjSave => {
                StudioReply::CardsProject(Err(err))
            }
            StudioSlot::CardsTemplates => StudioReply::CardsTemplates(Err(err)),
            StudioSlot::CardsInspectPng => StudioReply::CardsPngInspected(Err(err)),
            StudioSlot::CardsReviewPng => StudioReply::CardsReviewPng(Err(err)),
            StudioSlot::CardsExportJob => StudioReply::CardsExportJob(Err(err)),
            StudioSlot::SubjectInspectPng => StudioReply::SubjectPngInspected(Err(err)),
            StudioSlot::SubjectCaptureFrame => StudioReply::SubjectFrameCaptured(Err(err)),
            StudioSlot::SubjectSegment => StudioReply::SubjectSegmented(Err(err)),
            StudioSlot::SubjectRefine => StudioReply::SubjectRefined(Err(err)),
            StudioSlot::Asset2dPreview => StudioReply::Asset2dPreviewed(Err(err)),
            StudioSlot::AssetProjInspect | StudioSlot::AssetProjSave => {
                StudioReply::AssetProject(Err(err))
            }
            StudioSlot::AssetBuildDirect => StudioReply::AssetBuiltDirect(Err(err)),
            StudioSlot::AssetBuildJob => StudioReply::AssetBuiltJob(Err(err)),
            StudioSlot::ProjPreview => StudioReply::ProjPreviewed(Err(err)),
            StudioSlot::ProjPackage => StudioReply::ProjPackaged(Err(err)),
        }
    }

    pub fn cancel_slot(&mut self, slot: StudioSlot) {
        self.seq += 1;
        self.latest.insert(slot, self.seq);
        self.in_flight.remove(&slot);
    }

    pub fn drain(&mut self) -> Vec<StudioReply> {
        let mut out = Vec::new();
        while let Ok(env) = self.rx.try_recv() {
            if self.latest.get(&env.slot) == Some(&env.generation) {
                self.in_flight.remove(&env.slot);
                out.push(match env.outcome {
                    WorkerOutcome::Reply(reply) => *reply,
                    WorkerOutcome::Panicked => Self::panic_reply(env.slot),
                });
            }
        }
        out
    }

    pub fn is_busy(&self) -> bool {
        !self.in_flight.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct PanickingPort;
    impl StudioPort for PanickingPort {
        fn capabilities(&self) -> StudioCapabilities {
            StudioCapabilities::default()
        }
        fn detect_segments(
            &self,
            _media_path: Option<&str>,
        ) -> Result<DetectSegmentsOutcome, StudioError> {
            panic!("boom");
        }
        fn list_jobs(&self, _limit: usize) -> Result<JobListSnapshot, StudioError> {
            panic!("boom");
        }
        fn get_job(&self, _job_id: &str) -> Result<JobDetail, StudioError> {
            panic!("boom");
        }
        fn cancel_job(
            &self,
            _job_id: &str,
            _expected_attempt: u64,
        ) -> Result<JobDetail, StudioError> {
            panic!("boom");
        }
        fn retry_job(
            &self,
            _job_id: &str,
            _expected_revision: u64,
        ) -> Result<JobDetail, StudioError> {
            panic!("boom");
        }
        fn list_models(&self, _task: Option<&str>) -> Result<ModelCatalogSnapshot, StudioError> {
            panic!("boom");
        }
        fn inspect_model(
            &self,
            _model_id: &str,
            _revision: &str,
        ) -> Result<ModelDetail, StudioError> {
            panic!("boom");
        }
        fn verify_model(
            &self,
            _model_id: &str,
            _revision: &str,
            _catalog_sha256: &str,
            _maximum_bytes: u64,
        ) -> Result<ModelDetail, StudioError> {
            panic!("boom");
        }
        fn inspect_project(
            &self,
            _project_id: &str,
            _revision: Option<u64>,
        ) -> Result<ProjectExportSummary, StudioError> {
            panic!("boom");
        }
        fn export_project(
            &self,
            _req: &ExportProjectRequest,
        ) -> Result<ExportProjectReceipt, StudioError> {
            panic!("boom");
        }
        fn preview_subtitle_convert(
            &self,
            _req: &ConvertSubtitlesRequest,
        ) -> Result<ConvertSubtitlesPreview, StudioError> {
            panic!("boom");
        }
        fn convert_subtitles(
            &self,
            _req: &ConvertSubtitlesRequest,
        ) -> Result<ConvertSubtitlesReceipt, StudioError> {
            panic!("boom");
        }
        fn subtitles_from_transcript(
            &self,
            _req: &TranscriptToSubtitlesRequest,
        ) -> Result<TranscriptToSubtitlesReceipt, StudioError> {
            panic!("boom");
        }
        fn list_correction_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
            panic!("boom");
        }
        fn inspect_proposal(
            &self,
            _proposal_id: &str,
        ) -> Result<CorrectionProposalDetail, StudioError> {
            panic!("boom");
        }
        fn edit_proposal_cues(
            &self,
            _req: &EditProposalCuesRequest,
        ) -> Result<CorrectionProposalDetail, StudioError> {
            panic!("boom");
        }
        fn accept_proposal(
            &self,
            _proposal_id: &str,
            _target_source_revision: u64,
            _expected_revision: u64,
        ) -> Result<ProposalAcceptanceSummary, StudioError> {
            panic!("boom");
        }
        fn export_accepted_subtitles(
            &self,
            _req: &ExportAcceptedSubtitlesRequest,
        ) -> Result<ExportAcceptedSubtitlesReceipt, StudioError> {
            panic!("boom");
        }
        fn read_subtitle_preview(
            &self,
            _path: &str,
            _max_bytes: usize,
        ) -> Result<String, StudioError> {
            panic!("boom");
        }
    }

    #[test]
    fn worker_panic_clears_busy_and_emits_internal_error() {
        let mut worker = StudioWorker::new(Box::new(PanickingPort));
        worker.dispatch(StudioSlot::QueueList, |p| {
            StudioReply::JobList(p.list_jobs(16))
        });
        assert!(worker.is_busy());
        let mut replies = Vec::new();
        for _ in 0..40 {
            replies.extend(worker.drain());
            if !worker.is_busy() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!worker.is_busy(), "in_flight must clear after panic");
        assert_eq!(replies.len(), 1);
        match &replies[0] {
            StudioReply::JobList(Err(err)) => assert_eq!(err.code, "internal"),
            _ => panic!("expected internal error reply after panic"),
        }
    }
}
