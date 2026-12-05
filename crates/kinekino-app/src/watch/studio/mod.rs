//! Composition bridge implementing `kinekino_core::studio::StudioPort` via `kinekino_host`.
mod mappers;
mod subtitles;

use crate::Env;
use kinekino_core::studio::*;
use mappers::{map_job_detail, map_job_summary, map_model_summary, parse_opt_u64, parse_u64};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Default)]
pub struct StudioRoots {
    pub model_root: Option<PathBuf>,
    pub job_root: Option<PathBuf>,
    pub project_root: Option<PathBuf>,
    pub proposal_root: Option<PathBuf>,
}

impl StudioRoots {
    pub fn from_env(env: &Env) -> Self {
        let dir = |key: &str| env.get(key).map(PathBuf::from).filter(|p| p.is_dir());
        Self {
            model_root: dir("KINEKINO_MODEL_ROOT"),
            job_root: dir("KINEKINO_JOB_ROOT"),
            project_root: dir("KINEKINO_PROJECT_ROOT"),
            proposal_root: dir("KINEKINO_PROPOSAL_ROOT"),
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
        args
    }
}

pub struct StudioBridge {
    args: Vec<String>,
    seq: AtomicU64,
}

impl StudioBridge {
    pub fn new(roots: StudioRoots) -> Self {
        Self {
            args: roots.to_args(),
            seq: AtomicU64::new(1),
        }
    }

    pub fn from_env(env: &Env) -> Self {
        Self::new(StudioRoots::from_env(env))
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
}

fn cmd_supported(data: &Value, command: &str) -> bool {
    data["commands"].as_array().is_some_and(|cmds| {
        cmds.iter().any(|c| {
            c["command"].as_str() == Some(command) && c["status"].as_str() == Some("supported")
        })
    })
}

impl StudioPort for StudioBridge {
    fn capabilities(&self) -> StudioCapabilities {
        let Ok(data) = self.call("capabilities", None, json!({})) else {
            return StudioCapabilities::default();
        };
        StudioCapabilities {
            jobs_read: data["jobs"]["read_backend_available"]
                .as_bool()
                .unwrap_or(false),
            jobs_execution: data["jobs"]["execution_host_available"]
                .as_bool()
                .unwrap_or(false),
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
        let caps = self.capabilities();
        let data = self.call(
            "jobs.list",
            None,
            json!({ "cursor": null, "limit": limit.clamp(1, 200) }),
        )?;
        let jobs = data["jobs"]
            .as_array()
            .map(|arr| arr.iter().map(map_job_summary).collect())
            .unwrap_or_default();
        Ok(JobListSnapshot {
            capability_read: caps.jobs_read,
            capability_exec: caps.jobs_execution,
            jobs,
            has_next_page: !data["next_cursor"].is_null(),
        })
    }

    fn get_job(&self, job_id: &str) -> Result<JobDetail, StudioError> {
        let data = self.call("jobs.get", None, json!({ "job_id": job_id }))?;
        Ok(map_job_detail(&data))
    }

    fn cancel_job(&self, job_id: &str, expected_attempt: u64) -> Result<JobDetail, StudioError> {
        let data = self.call(
            "jobs.cancel",
            None,
            json!({ "job_id": job_id, "expected_attempt": expected_attempt.to_string() }),
        )?;
        Ok(map_job_detail(&data["job"]))
    }

    fn retry_job(&self, job_id: &str, expected_revision: u64) -> Result<JobDetail, StudioError> {
        let data = self.call(
            "jobs.retry",
            Some(expected_revision.to_string()),
            json!({ "job_id": job_id }),
        )?;
        Ok(map_job_detail(&data))
    }

    fn list_models(&self, task: Option<&str>) -> Result<ModelCatalogSnapshot, StudioError> {
        let caps = self.capabilities();
        let payload = match task.filter(|t| !t.is_empty() && *t != "all") {
            Some(t) => json!({ "task": t }),
            None => json!({}),
        };
        let data = self.call("models.list", None, payload)?;
        let models = data["data"]["models"]
            .as_array()
            .map(|arr| arr.iter().map(|m| map_model_summary(m, None)).collect())
            .unwrap_or_default();
        Ok(ModelCatalogSnapshot {
            catalog_sha256: data["catalog_sha256"].as_str().unwrap_or("").to_owned(),
            verification_available: caps.models_verify,
            runtime_admitted: data["runtime_admitted"].as_bool().unwrap_or(false),
            quality_approved: data["quality_approved"].as_bool().unwrap_or(false),
            license_permission: data["license_permission"]
                .as_str()
                .unwrap_or("not_verified")
                .to_owned(),
            models,
        })
    }

    fn inspect_model(&self, model_id: &str, revision: &str) -> Result<ModelDetail, StudioError> {
        let data = self.call(
            "models.inspect",
            None,
            json!({ "model_id": model_id, "revision": revision }),
        )?;
        let manifest = &data["data"]["manifest"];
        let declared_files = manifest["files"].as_array().cloned().unwrap_or_default();
        let local_files = data["data"]["local_files"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut total_declared_bytes = 0u64;
        let mut files = Vec::with_capacity(declared_files.len());
        for f in &declared_files {
            let path = f["path"].as_str().unwrap_or("").to_owned();
            let expected = parse_opt_u64(&f["bytes"]);
            total_declared_bytes = total_declared_bytes.saturating_add(expected.unwrap_or(0));
            let obs = local_files
                .iter()
                .find(|o| o["path"].as_str() == Some(path.as_str()));
            files.push(ModelFileStatus {
                path,
                state: obs
                    .and_then(|o| o["state"].as_str())
                    .unwrap_or("missing")
                    .to_owned(),
                expected_bytes: expected,
                observed_bytes: obs.and_then(|o| parse_opt_u64(&o["observed_bytes"])),
                expected_sha256: f["sha256"].as_str().map(str::to_owned),
                observed_sha256: None,
            });
        }
        let summary = map_model_summary(manifest, Some(declared_files.len()));
        let supported_languages = manifest["supported_languages"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let mem = &manifest["declared_measured_memory"];
        Ok(ModelDetail {
            summary,
            catalog_sha256: data["catalog_sha256"].as_str().unwrap_or("").to_owned(),
            supported_languages,
            total_declared_bytes,
            declared_ram_bytes: (!mem.is_null()).then(|| parse_u64(&mem["ram_bytes"])),
            declared_vram_bytes: (!mem.is_null()).then(|| parse_u64(&mem["vram_bytes"])),
            files,
            integrity_status: data["data"]["integrity"]
                .as_str()
                .unwrap_or("not_verified")
                .to_owned(),
            runtime_admitted: data["runtime_admitted"].as_bool().unwrap_or(false),
            quality_approved: data["quality_approved"].as_bool().unwrap_or(false),
            license_permission: data["license_permission"]
                .as_str()
                .unwrap_or("not_verified")
                .to_owned(),
        })
    }

    fn verify_model(
        &self,
        model_id: &str,
        revision: &str,
        catalog_sha256: &str,
        maximum_bytes: u64,
    ) -> Result<ModelDetail, StudioError> {
        let detail = self.inspect_model(model_id, revision)?;
        let budget = maximum_bytes.max(detail.total_declared_bytes).max(1);
        let res = self.call(
            "models.verify",
            None,
            json!({
                "model_id": model_id,
                "revision": revision,
                "catalog_sha256": catalog_sha256,
                "maximum_bytes": budget.to_string(),
            }),
        );
        let report = match res {
            Ok(data) => data,
            Err(err) => {
                if let Some(details) = &err.details
                    && details["data"]["verification"].is_object()
                {
                    let mut out = detail;
                    out.integrity_status = details["data"]["integrity"]
                        .as_str()
                        .unwrap_or("not_matched")
                        .to_owned();
                    if let Some(vfiles) = details["data"]["verification"]["files"].as_array() {
                        out.files = vfiles
                            .iter()
                            .map(|f| ModelFileStatus {
                                path: f["path"].as_str().unwrap_or("").to_owned(),
                                state: f["state"].as_str().unwrap_or("missing").to_owned(),
                                expected_bytes: parse_opt_u64(&f["expected_bytes"]),
                                observed_bytes: parse_opt_u64(&f["observed_bytes"]),
                                expected_sha256: f["expected_sha256"].as_str().map(str::to_owned),
                                observed_sha256: f["observed_sha256"].as_str().map(str::to_owned),
                            })
                            .collect();
                    }
                    return Ok(out);
                }
                return Err(err);
            }
        };
        let mut out = detail;
        out.integrity_status = report["data"]["integrity"]
            .as_str()
            .unwrap_or("matched_at_verification")
            .to_owned();
        if let Some(vfiles) = report["data"]["verification"]["files"].as_array() {
            out.files = vfiles
                .iter()
                .map(|f| ModelFileStatus {
                    path: f["path"].as_str().unwrap_or("").to_owned(),
                    state: f["state"].as_str().unwrap_or("matched").to_owned(),
                    expected_bytes: parse_opt_u64(&f["expected_bytes"]),
                    observed_bytes: parse_opt_u64(&f["observed_bytes"]),
                    expected_sha256: f["expected_sha256"].as_str().map(str::to_owned),
                    observed_sha256: f["observed_sha256"].as_str().map(str::to_owned),
                })
                .collect();
        }
        Ok(out)
    }

    fn inspect_project(
        &self,
        project_id: &str,
        revision: Option<u64>,
    ) -> Result<ProjectExportSummary, StudioError> {
        let data = self.call(
            "projects.inspect",
            None,
            json!({
                "project_id": project_id,
                "revision": revision.map(|r| r.to_string()),
            }),
        )?;
        let project = &data["project"];
        Ok(ProjectExportSummary {
            project_id: project["project_id"].as_str().unwrap_or("").to_owned(),
            title: project["title"].as_str().unwrap_or("").to_owned(),
            revision: parse_u64(&project["revision"]),
            revision_sha256: data["revision_sha256"].as_str().unwrap_or("").to_owned(),
            proposal_count: project["proposals"].as_array().map_or(0, |a| a.len()),
            watching_label: project["watching"]["label"].as_str().map(str::to_owned),
            watching_source: project["watching"]["source"]["kind"]
                .as_str()
                .map(str::to_owned),
        })
    }

    fn export_project(
        &self,
        req: &ExportProjectRequest,
    ) -> Result<ExportProjectReceipt, StudioError> {
        let data = self.call(
            "projects.export",
            None,
            json!({
                "project_id": req.project_id,
                "revision": req.revision.to_string(),
                "output_path": req.output_path,
            }),
        )?;
        Ok(ExportProjectReceipt {
            project_id: data["project_id"].as_str().unwrap_or("").to_owned(),
            revision: parse_u64(&data["revision"]),
            revision_sha256: data["revision_sha256"].as_str().unwrap_or("").to_owned(),
            output_path: data["output_path"].as_str().unwrap_or("").to_owned(),
            output_sha256: data["output_sha256"].as_str().unwrap_or("").to_owned(),
            output_bytes: parse_u64(&data["output_bytes"]),
            collision_policy: data["collision_policy"]
                .as_str()
                .unwrap_or("reject")
                .to_owned(),
            overwrite: data["overwrite"].as_bool().unwrap_or(false),
        })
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
}
