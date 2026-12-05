//! Configurable `FakeStudioPort` double for Studio view and worker tests.
use kinekino_core::studio::*;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

pub struct FakeStudioState {
    pub caps: StudioCapabilities,
    pub jobs: Vec<JobDetail>,
    pub models: ModelCatalogSnapshot,
    pub model_details: Vec<ModelDetail>,
    pub project: ProjectExportSummary,
    pub cancel_calls: Vec<(String, u64)>,
    pub retry_calls: Vec<(String, u64)>,
    pub export_calls: Vec<ExportProjectRequest>,
    pub from_transcript_calls: Vec<TranscriptToSubtitlesRequest>,
    pub export_subtitles_calls: Vec<ExportAcceptedSubtitlesRequest>,
    pub proposals: Vec<CorrectionProposalDetail>,
    pub fail_verify: bool,
    pub fail_retry_conflict: bool,
    pub fail_edit_conflict: bool,
    pub delay_list_jobs_ms: u64,
    pub list_jobs_calls: AtomicUsize,
}

impl Default for FakeStudioState {
    fn default() -> Self {
        let rev = "a".repeat(40);
        let cat_sha = "b".repeat(64);
        let summary = ModelSummary {
            model_id: "asr-tiny".into(),
            task: "asr".into(),
            task_label: "음성 인식".into(),
            repo_id: "kinekino-test/asr-tiny".into(),
            revision: rev.clone(),
            format: "gguf".into(),
            quantization: "Q8_0".into(),
            license: "MIT".into(),
            license_reference: "https://example.test/mit".into(),
            runtime: "whisper.cpp".into(),
            min_runtime_version: "1.0.0".into(),
            file_count: 1,
        };
        let detail = ModelDetail {
            summary: summary.clone(),
            catalog_sha256: cat_sha.clone(),
            supported_languages: vec!["ko".into(), "en".into()],
            total_declared_bytes: 123_456,
            declared_ram_bytes: None,
            declared_vram_bytes: None,
            files: vec![ModelFileStatus {
                path: "model.gguf".into(),
                state: "present_unverified".into(),
                expected_bytes: Some(123_456),
                observed_bytes: Some(123_456),
                expected_sha256: Some("c".repeat(64)),
                observed_sha256: None,
            }],
            integrity_status: "not_verified".into(),
            runtime_admitted: false,
            quality_approved: false,
            license_permission: "not_verified".into(),
        };
        Self {
            caps: StudioCapabilities {
                jobs_read: true,
                jobs_execution: true,
                models_read: true,
                models_verify: true,
                models_install: false,
                models_remove: false,
                projects_read: true,
                projects_export: true,
                segment_detection: false,
                subtitles_convert: true,
                subtitles_ass_input: false,
                subtitles_transcribe: false,
                subtitles_ocr: false,
                proposals_read: true,
                proposals_list: true,
                proposals_export_subtitles: true,
            },
            jobs: vec![
                JobDetail {
                    summary: JobSummary {
                        job_id: format!("job-{}", "1".repeat(32)),
                        operation: "subtitles.convert".into(),
                        source_label: "ep01.srt".into(),
                        state_key: "needs_input".into(),
                        state_label: "확인 필요".into(),
                        revision: 3,
                        attempt: 1,
                        output_path: None,
                        cancel_requested: false,
                        publication_started: false,
                    },
                    source_sha256: "d".repeat(64),
                    source_bytes: 512,
                    parameters_pretty: "{\"target\":\"vtt\"}".into(),
                    output_sha256: None,
                    output_bytes: None,
                    failure_message: Some("모델을 선택해 주세요.".into()),
                    failure_remediation: Some("select_model".into()),
                    retryable: true,
                },
                JobDetail {
                    summary: JobSummary {
                        job_id: format!("job-{}", "2".repeat(32)),
                        operation: "production.render_short".into(),
                        source_label: "clip-01".into(),
                        state_key: "failed".into(),
                        state_label: "실패".into(),
                        revision: 5,
                        attempt: 2,
                        output_path: None,
                        cancel_requested: false,
                        publication_started: false,
                    },
                    source_sha256: "e".repeat(64),
                    source_bytes: 1024,
                    parameters_pretty: "{}".into(),
                    output_sha256: None,
                    output_bytes: None,
                    failure_message: Some("렌더 실패".into()),
                    failure_remediation: Some("retry".into()),
                    retryable: true,
                },
                JobDetail {
                    summary: JobSummary {
                        job_id: format!("job-{}", "3".repeat(32)),
                        operation: "subtitles.transcribe".into(),
                        source_label: "ep02.mkv".into(),
                        state_key: "running".into(),
                        state_label: "실행 중".into(),
                        revision: 2,
                        attempt: 1,
                        output_path: None,
                        cancel_requested: false,
                        publication_started: false,
                    },
                    source_sha256: "f".repeat(64),
                    source_bytes: 2048,
                    parameters_pretty: "{}".into(),
                    output_sha256: None,
                    output_bytes: None,
                    failure_message: None,
                    failure_remediation: None,
                    retryable: false,
                },
                JobDetail {
                    summary: JobSummary {
                        job_id: format!("job-{}", "4".repeat(32)),
                        operation: "segments.detect".into(),
                        source_label: "ep03.mkv".into(),
                        state_key: "cancelled".into(),
                        state_label: "취소됨".into(),
                        revision: 4,
                        attempt: 1,
                        output_path: None,
                        cancel_requested: true,
                        publication_started: false,
                    },
                    source_sha256: "0".repeat(64),
                    source_bytes: 512,
                    parameters_pretty: "{}".into(),
                    output_sha256: None,
                    output_bytes: None,
                    failure_message: None,
                    failure_remediation: None,
                    retryable: true,
                },
            ],
            models: ModelCatalogSnapshot {
                catalog_sha256: cat_sha,
                verification_available: true,
                runtime_admitted: false,
                quality_approved: false,
                license_permission: "not_verified".into(),
                models: vec![summary],
            },
            model_details: vec![detail],
            project: ProjectExportSummary {
                project_id: "proj-01".into(),
                title: "실제 프로젝트 01".into(),
                revision: 7,
                revision_sha256: "9".repeat(64),
                proposal_count: 2,
                watching_label: Some("Episode 01".into()),
                watching_source: Some("local_video".into()),
            },
            cancel_calls: vec![],
            retry_calls: vec![],
            export_calls: vec![],
            from_transcript_calls: vec![],
            export_subtitles_calls: vec![],
            proposals: vec![CorrectionProposalDetail {
                proposal_id: "corr-fake-1".into(),
                schema_version: "1".into(),
                draft_revision: 1,
                draft_state: "editable".into(),
                is_cue_source: true,
                source_id: "src-fake-1".into(),
                source_revision: 1,
                source_sha256: "8".repeat(64),
                generated_raw: "{\"task\":\"correction\",\"edits\":[{\"cue_id\":\"c0\",\"text\":\"테스트 교정\"}]}".into(),
                import_error: None,
                items: vec![CorrectionCueItem {
                    cue_id: "c0".into(),
                    start_us: Some(1_000_000),
                    end_us: Some(3_000_000),
                    source_text: "테스트 원문".into(),
                    edited_text: "테스트 교정".into(),
                    is_document_ref: false,
                }],
                acceptance: None,
            }],
            fail_verify: false,
            fail_retry_conflict: false,
            fail_edit_conflict: false,
            delay_list_jobs_ms: 0,
            list_jobs_calls: AtomicUsize::new(0),
        }
    }
}

pub struct FakeStudioPort(pub Arc<Mutex<FakeStudioState>>);

impl StudioPort for FakeStudioPort {
    fn capabilities(&self) -> StudioCapabilities {
        self.0.lock().unwrap().caps.clone()
    }
    fn detect_segments(
        &self,
        _media_path: Option<&str>,
    ) -> Result<DetectSegmentsOutcome, StudioError> {
        Err(StudioError {
            code: "unsupported".into(),
            message: "Command requires an unavailable application adapter".into(),
            remediation: None,
            retryable: false,
            details: None,
        })
    }
    fn list_jobs(&self, _limit: usize) -> Result<JobListSnapshot, StudioError> {
        let (delay, call_idx, caps, jobs) = {
            let st = self.0.lock().unwrap();
            let idx = st.list_jobs_calls.fetch_add(1, Ordering::SeqCst);
            (
                st.delay_list_jobs_ms,
                idx,
                st.caps.clone(),
                st.jobs
                    .iter()
                    .map(|j| j.summary.clone())
                    .collect::<Vec<_>>(),
            )
        };
        if delay > 0 && call_idx == 0 {
            std::thread::sleep(Duration::from_millis(delay));
        }
        Ok(JobListSnapshot {
            capability_read: caps.jobs_read,
            capability_exec: caps.jobs_execution,
            jobs,
            has_next_page: false,
        })
    }
    fn get_job(&self, job_id: &str) -> Result<JobDetail, StudioError> {
        self.0
            .lock()
            .unwrap()
            .jobs
            .iter()
            .find(|j| j.summary.job_id == job_id)
            .cloned()
            .ok_or_else(|| StudioError {
                code: "not_found".into(),
                message: "Job not found".into(),
                remediation: None,
                retryable: false,
                details: None,
            })
    }
    fn cancel_job(&self, job_id: &str, expected_attempt: u64) -> Result<JobDetail, StudioError> {
        let mut st = self.0.lock().unwrap();
        st.cancel_calls.push((job_id.into(), expected_attempt));
        let j = st
            .jobs
            .iter_mut()
            .find(|j| j.summary.job_id == job_id)
            .unwrap();
        j.summary.state_key = "cancelling".into();
        j.summary.state_label = "취소 중".into();
        j.summary.cancel_requested = true;
        Ok(j.clone())
    }
    fn retry_job(&self, job_id: &str, expected_revision: u64) -> Result<JobDetail, StudioError> {
        let mut st = self.0.lock().unwrap();
        st.retry_calls.push((job_id.into(), expected_revision));
        if st.fail_retry_conflict {
            return Err(StudioError {
                code: "revision_conflict".into(),
                message: "Job revision changed".into(),
                remediation: Some("refresh_job".into()),
                retryable: true,
                details: None,
            });
        }
        let j = st
            .jobs
            .iter_mut()
            .find(|j| j.summary.job_id == job_id)
            .unwrap();
        j.summary.revision += 1;
        j.summary.attempt += 1;
        j.summary.state_key = "queued".into();
        j.summary.state_label = "대기".into();
        j.failure_message = None;
        Ok(j.clone())
    }
    fn list_models(&self, task: Option<&str>) -> Result<ModelCatalogSnapshot, StudioError> {
        let st = self.0.lock().unwrap();
        let mut snap = st.models.clone();
        if let Some(t) = task {
            snap.models.retain(|m| m.task == t);
        }
        Ok(snap)
    }
    fn inspect_model(&self, model_id: &str, revision: &str) -> Result<ModelDetail, StudioError> {
        self.0
            .lock()
            .unwrap()
            .model_details
            .iter()
            .find(|m| m.summary.model_id == model_id && m.summary.revision == revision)
            .cloned()
            .ok_or_else(|| StudioError {
                code: "not_found".into(),
                message: "Model not found".into(),
                remediation: None,
                retryable: false,
                details: None,
            })
    }
    fn verify_model(
        &self,
        model_id: &str,
        revision: &str,
        _catalog_sha256: &str,
        _maximum_bytes: u64,
    ) -> Result<ModelDetail, StudioError> {
        let mut st = self.0.lock().unwrap();
        let fail = st.fail_verify;
        let m = st
            .model_details
            .iter_mut()
            .find(|m| m.summary.model_id == model_id && m.summary.revision == revision)
            .unwrap();
        if fail {
            m.integrity_status = "not_matched".into();
            m.files[0].state = "hash_mismatch".into();
            return Err(StudioError {
                code: "needs_input".into(),
                message: "Declared model files did not match; review integrity report".into(),
                remediation: None,
                retryable: false,
                details: None,
            });
        }
        m.integrity_status = "matched_at_verification".into();
        m.files[0].state = "matched".into();
        m.files[0].observed_sha256 = m.files[0].expected_sha256.clone();
        Ok(m.clone())
    }
    fn inspect_project(
        &self,
        project_id: &str,
        _revision: Option<u64>,
    ) -> Result<ProjectExportSummary, StudioError> {
        let st = self.0.lock().unwrap();
        if st.project.project_id != project_id {
            return Err(StudioError {
                code: "not_found".into(),
                message: "Project not found".into(),
                remediation: None,
                retryable: false,
                details: None,
            });
        }
        Ok(st.project.clone())
    }
    fn export_project(
        &self,
        req: &ExportProjectRequest,
    ) -> Result<ExportProjectReceipt, StudioError> {
        let mut st = self.0.lock().unwrap();
        st.export_calls.push(req.clone());
        Ok(ExportProjectReceipt {
            project_id: req.project_id.clone(),
            revision: req.revision,
            revision_sha256: st.project.revision_sha256.clone(),
            output_path: req.output_path.clone(),
            output_sha256: "7".repeat(64),
            output_bytes: 2048,
            collision_policy: "reject".into(),
            overwrite: false,
        })
    }

    fn preview_subtitle_convert(
        &self,
        _req: &ConvertSubtitlesRequest,
    ) -> Result<ConvertSubtitlesPreview, StudioError> {
        Ok(ConvertSubtitlesPreview {
            cue_count: 1,
            source_preview: "Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\an8}Hi".into(),
            target_preview: "1\n00:00:01,000 --> 00:00:02,000\nHi\n".into(),
            losses: vec![SubtitleLossItem {
                code: "markup_removed".into(),
                message: "Override tags removed".into(),
            }],
        })
    }

    fn convert_subtitles(
        &self,
        req: &ConvertSubtitlesRequest,
    ) -> Result<ConvertSubtitlesReceipt, StudioError> {
        if !req.allow_loss {
            return Err(StudioError::needs_input_losses(
                "Review losses",
                &[SubtitleLossItem {
                    code: "markup_removed".into(),
                    message: "Override tags removed".into(),
                }],
            ));
        }
        Ok(ConvertSubtitlesReceipt {
            output_path: req.output_path.clone(),
            output_format: req.output_format,
            cue_count: 1,
            output_bytes: 32,
            losses: vec![],
            encoding: "utf-8".into(),
            overwrite: false,
        })
    }

    fn subtitles_from_transcript(
        &self,
        req: &TranscriptToSubtitlesRequest,
    ) -> Result<TranscriptToSubtitlesReceipt, StudioError> {
        let mut st = self.0.lock().unwrap();
        st.from_transcript_calls.push(req.clone());
        Ok(TranscriptToSubtitlesReceipt {
            output_path: req.output_path.clone(),
            output_format: req.output_format,
            cue_count: 1,
            source_chunks: 1,
            output_bytes: 28,
            losses: vec![],
            encoding: "utf-8".into(),
            overwrite: false,
        })
    }

    fn list_correction_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        let st = self.0.lock().unwrap();
        let rows = st
            .proposals
            .iter()
            .map(|p| CorrectionProposalRow {
                proposal_id: p.proposal_id.clone(),
                draft_revision: p.draft_revision,
                draft_state: p.draft_state.clone(),
                source_id: p.source_id.clone(),
                source_revision: p.source_revision,
                source_sha256: p.source_sha256.clone(),
                typed_item_count: p.items.len() as u32,
            })
            .collect();
        Ok(CorrectionProposalList {
            rows,
            has_next_page: false,
            next_cursor: None,
        })
    }

    fn inspect_proposal(&self, proposal_id: &str) -> Result<CorrectionProposalDetail, StudioError> {
        self.0
            .lock()
            .unwrap()
            .proposals
            .iter()
            .find(|p| p.proposal_id == proposal_id)
            .cloned()
            .ok_or_else(|| StudioError::unsupported("missing"))
    }

    fn edit_proposal_cues(
        &self,
        req: &EditProposalCuesRequest,
    ) -> Result<CorrectionProposalDetail, StudioError> {
        let mut st = self.0.lock().unwrap();
        if st.fail_edit_conflict {
            return Err(StudioError {
                code: "revision_conflict".into(),
                message: "Draft revision conflict".into(),
                remediation: None,
                retryable: true,
                details: None,
            });
        }
        let p = st
            .proposals
            .iter_mut()
            .find(|p| p.proposal_id == req.proposal_id)
            .unwrap();
        p.draft_revision += 1;
        p.acceptance = None;
        for (cue_id, text) in &req.edits {
            if let Some(item) = p.items.iter_mut().find(|i| i.cue_id == *cue_id) {
                item.edited_text = text.clone();
            }
        }
        Ok(p.clone())
    }

    fn accept_proposal(
        &self,
        proposal_id: &str,
        target_source_revision: u64,
        _expected_revision: u64,
    ) -> Result<ProposalAcceptanceSummary, StudioError> {
        let mut st = self.0.lock().unwrap();
        let p = st
            .proposals
            .iter_mut()
            .find(|p| p.proposal_id == proposal_id)
            .unwrap();
        let acc = ProposalAcceptanceSummary {
            proposal_id: p.proposal_id.clone(),
            draft_revision: p.draft_revision,
            source_id: p.source_id.clone(),
            source_revision: target_source_revision,
            source_sha256: p.source_sha256.clone(),
            output_revision: p.draft_revision,
            automatic_application_enabled: false,
        };
        p.acceptance = Some(acc.clone());
        Ok(acc)
    }

    fn export_accepted_subtitles(
        &self,
        req: &ExportAcceptedSubtitlesRequest,
    ) -> Result<ExportAcceptedSubtitlesReceipt, StudioError> {
        let mut st = self.0.lock().unwrap();
        st.export_subtitles_calls.push(req.clone());
        Ok(ExportAcceptedSubtitlesReceipt {
            output_path: req.output_path.clone(),
            output_format: req.output_format,
            output_sha256: "6".repeat(64),
            output_bytes: 42,
            cue_count: 1,
            losses: vec![],
            overwrite: false,
        })
    }

    fn read_subtitle_preview(&self, _path: &str, _max_bytes: usize) -> Result<String, StudioError> {
        Ok(String::new())
    }
}
