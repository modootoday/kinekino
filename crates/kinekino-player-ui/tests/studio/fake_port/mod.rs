//! Configurable `FakeStudioPort` double for Studio view and worker tests.
mod pr2_3;
mod state;

pub use state::FakeStudioState;

use kinekino_core::studio::*;
use std::{
    sync::{Arc, Mutex, atomic::Ordering},
    time::Duration,
};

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
        if req.edits.is_empty() || req.edits.iter().any(|(_, t)| t.trim().is_empty()) {
            return Err(StudioError {
                code: "invalid_argument".into(),
                message:
                    "Draft requires bounded text and unique references to existing source cues"
                        .into(),
                remediation: None,
                retryable: false,
                details: None,
            });
        }
        let p = st
            .proposals
            .iter_mut()
            .find(|p| p.proposal_id == req.proposal_id)
            .unwrap();
        if p.draft_revision != req.expected_revision {
            return Err(StudioError {
                code: "revision_conflict".into(),
                message: "Proposal revision changed; inspect before editing or accepting".into(),
                remediation: None,
                retryable: true,
                details: None,
            });
        }
        p.draft_revision += 1;
        p.acceptance = None;
        for item in &mut p.items {
            if let Some((_, text)) = req.edits.iter().find(|(id, _)| *id == item.cue_id) {
                item.edited_text = text.clone();
            } else {
                item.edited_text = item.source_text.clone();
            }
        }
        Ok(p.clone())
    }

    fn accept_proposal(
        &self,
        proposal_id: &str,
        target_source_revision: u64,
        expected_revision: u64,
    ) -> Result<ProposalAcceptanceSummary, StudioError> {
        let mut st = self.0.lock().unwrap();
        if let Some(res) = pr2_3::accept_any_proposal(
            &mut st,
            proposal_id,
            target_source_revision,
            expected_revision,
        ) {
            return res;
        }
        let p = st
            .proposals
            .iter_mut()
            .find(|p| p.proposal_id == proposal_id)
            .unwrap();
        if p.draft_revision != expected_revision {
            return Err(StudioError {
                code: "revision_conflict".into(),
                message: "Proposal revision changed; inspect before editing or accepting".into(),
                remediation: None,
                retryable: true,
                details: None,
            });
        }
        let output_revision = p.draft_revision + 1;
        let acc = ProposalAcceptanceSummary {
            proposal_id: p.proposal_id.clone(),
            draft_revision: p.draft_revision,
            source_id: p.source_id.clone(),
            source_revision: target_source_revision,
            source_sha256: p.source_sha256.clone(),
            output_revision,
            automatic_application_enabled: false,
        };
        p.draft_revision = output_revision;
        p.acceptance = Some(acc.clone());
        Ok(acc)
    }

    fn export_accepted_subtitles(
        &self,
        req: &ExportAcceptedSubtitlesRequest,
    ) -> Result<ExportAcceptedSubtitlesReceipt, StudioError> {
        let mut st = self.0.lock().unwrap();
        let has_sub_ms = st
            .proposals
            .iter()
            .find(|p| p.proposal_id == req.proposal_id)
            .is_some_and(|p| {
                p.items.iter().any(|i| {
                    i.start_us.is_some_and(|u| u % 1000 != 0)
                        || i.end_us.is_some_and(|u| u % 1000 != 0)
                })
            });
        let losses = if has_sub_ms && req.output_format != SubtitleFormatKind::Ass {
            vec![SubtitleLossItem {
                code: "timestamp_precision_reduced".into(),
                message: "SRT/VTT timestamps truncate microseconds to milliseconds".into(),
            }]
        } else {
            vec![]
        };
        if !losses.is_empty() && !req.allow_loss {
            return Err(StudioError::needs_input_losses("Review losses", &losses));
        }
        st.export_subtitles_calls.push(req.clone());
        Ok(ExportAcceptedSubtitlesReceipt {
            output_path: req.output_path.clone(),
            output_format: req.output_format,
            output_sha256: "6".repeat(64),
            output_bytes: 42,
            cue_count: 1,
            losses,
            overwrite: false,
        })
    }

    fn read_subtitle_preview(&self, _path: &str, _max_bytes: usize) -> Result<String, StudioError> {
        Ok(String::new())
    }

    fn capture_frame(
        &self,
        req: &CaptureFrameRequest,
    ) -> Result<CapturedFrameReceipt, StudioError> {
        pr2_3::capture_frame(&mut self.0.lock().unwrap(), req)
    }
    fn inspect_png_source(&self, path: &str) -> Result<PngSourceInfo, StudioError> {
        pr2_3::inspect_png_source(&self.0.lock().unwrap(), path)
    }
    fn export_snapshot(
        &self,
        req: &ExportSnapshotRequest,
    ) -> Result<ExportSnapshotReceipt, StudioError> {
        pr2_3::export_snapshot(&mut self.0.lock().unwrap(), req)
    }
    fn list_clip_presets(&self) -> Result<Vec<ClipPresetOption>, StudioError> {
        Ok(self.0.lock().unwrap().clip_presets.clone())
    }
    fn inspect_clip_project(
        &self,
        document_id: &str,
        _revision: Option<u64>,
    ) -> Result<ClipProjectSummary, StudioError> {
        self.0
            .lock()
            .unwrap()
            .clip_projects
            .iter()
            .find(|p| p.document_id == document_id)
            .cloned()
            .ok_or_else(|| StudioError {
                code: "not_found".into(),
                message: "Clip project not found".into(),
                remediation: None,
                retryable: false,
                details: None,
            })
    }
    fn save_clip_project(
        &self,
        req: &SaveClipProjectRequest,
    ) -> Result<ClipProjectSummary, StudioError> {
        pr2_3::save_clip_project(&mut self.0.lock().unwrap(), req)
    }
    fn submit_render_short(&self, req: &RenderShortRequest) -> Result<JobDetail, StudioError> {
        let mut st = self.0.lock().unwrap();
        if !st.caps.render_short_job {
            return Err(StudioError::unsupported("render_short requires job host"));
        }
        st.render_short_calls.push(req.clone());
        Ok(st.jobs[1].clone())
    }
    fn list_highlight_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        pr2_3::list_highlight_proposals(&self.0.lock().unwrap())
    }
    fn inspect_highlight_proposal(
        &self,
        proposal_id: &str,
    ) -> Result<HighlightProposalDetail, StudioError> {
        self.0
            .lock()
            .unwrap()
            .highlight_proposals
            .iter()
            .find(|p| p.proposal_id == proposal_id)
            .cloned()
            .ok_or_else(|| StudioError::unsupported("missing"))
    }
    fn edit_highlight_proposal(
        &self,
        req: &EditHighlightsRequest,
    ) -> Result<HighlightProposalDetail, StudioError> {
        pr2_3::edit_highlight_proposal(&mut self.0.lock().unwrap(), req)
    }
    fn inspect_job_batch(&self, batch_id: &str) -> Result<JobBatchSnapshot, StudioError> {
        let st = self.0.lock().unwrap();
        if !st.caps.job_batches {
            return Err(StudioError::unsupported("job_batches requires job host"));
        }
        st.job_batches
            .iter()
            .find(|b| b.batch_id == batch_id)
            .cloned()
            .ok_or_else(|| StudioError::unsupported("not_found"))
    }
    fn mutate_job_batch(
        &self,
        batch_id: &str,
        expected_revision: u64,
        _action: JobBatchAction,
    ) -> Result<JobBatchSnapshot, StudioError> {
        pr2_3::mutate_job_batch(&mut self.0.lock().unwrap(), batch_id, expected_revision)
    }
    fn list_card_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        pr2_3::list_card_proposals(&self.0.lock().unwrap())
    }
    fn inspect_cards_proposal(
        &self,
        proposal_id: &str,
    ) -> Result<CardsProposalDetail, StudioError> {
        self.0
            .lock()
            .unwrap()
            .card_proposals
            .iter()
            .find(|p| p.proposal_id == proposal_id)
            .cloned()
            .ok_or_else(|| StudioError::unsupported("missing"))
    }
    fn edit_cards_proposal(
        &self,
        req: &EditCardsProposalRequest,
    ) -> Result<CardsProposalDetail, StudioError> {
        pr2_3::edit_cards_proposal(&mut self.0.lock().unwrap(), req)
    }
    fn inspect_card_project(
        &self,
        document_id: &str,
        _revision: Option<u64>,
    ) -> Result<CardProjectSummary, StudioError> {
        self.0
            .lock()
            .unwrap()
            .card_projects
            .iter()
            .find(|p| p.document_id == document_id)
            .cloned()
            .ok_or_else(|| StudioError {
                code: "not_found".into(),
                message: "Card project not found".into(),
                remediation: None,
                retryable: false,
                details: None,
            })
    }
    fn save_card_project(
        &self,
        req: &SaveCardProjectRequest,
    ) -> Result<CardProjectSummary, StudioError> {
        pr2_3::save_card_project(&mut self.0.lock().unwrap(), req)
    }
    fn list_card_templates(&self) -> Result<Vec<CardTemplateOption>, StudioError> {
        Ok(self.0.lock().unwrap().card_templates.clone())
    }
    fn export_card_review_png(
        &self,
        req: &ExportCardReviewPngRequest,
    ) -> Result<CardReviewPngReceipt, StudioError> {
        pr2_3::export_card_review_png(&mut self.0.lock().unwrap(), req)
    }
    fn submit_export_cards(&self, req: &ExportCardsJobRequest) -> Result<JobDetail, StudioError> {
        let mut st = self.0.lock().unwrap();
        if !st.caps.export_cards_job {
            return Err(StudioError::unsupported("export_cards requires job host"));
        }
        st.export_cards_calls.push(req.clone());
        Ok(st.jobs[0].clone())
    }
}
