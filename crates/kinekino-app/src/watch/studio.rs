//! Composition bridge implementing `kinekino_core::studio::StudioPort` via `kinekino_host`.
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

    fn call(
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

fn parse_u64(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
        .unwrap_or(0)
}

fn parse_opt_u64(v: &Value) -> Option<u64> {
    if v.is_null() {
        None
    } else {
        v.as_u64()
            .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
    }
}

fn job_state_label(key: &str) -> &'static str {
    match key {
        "queued" => "대기",
        "running" => "실행 중",
        "cancelling" => "취소 중",
        "verifying" => "검증 중",
        "completed" => "완료",
        "needs_input" => "확인 필요",
        "failed" => "실패",
        "cancelled" => "취소됨",
        "interrupted" => "중단됨",
        _ => "알 수 없음",
    }
}

fn task_label(task: &str) -> &'static str {
    match task {
        "asr" => "음성 인식",
        "text" => "텍스트",
        "ocr" => "화면 OCR",
        "subject" => "피사체 분할",
        "depth" => "깊이 추정",
        "speaker_segmentation" => "화자 분리",
        "speaker_embedding" => "화자 임베딩",
        "vad" => "음성 구간",
        "alignment" => "자막 정렬",
        _ => "기타",
    }
}

fn map_job_summary(raw: &Value) -> JobSummary {
    let state_key = raw["state"].as_str().unwrap_or("unknown").to_owned();
    let sha = raw["input"]["source"]["sha256"].as_str().unwrap_or("");
    let short_sha = sha.get(..8).unwrap_or(sha);
    let src_bytes = parse_u64(&raw["input"]["source"]["bytes"]);
    let source_label = if short_sha.is_empty() {
        format!("{src_bytes} B")
    } else {
        format!("{short_sha} ({src_bytes} B)")
    };
    JobSummary {
        job_id: raw["job_id"].as_str().unwrap_or("").to_owned(),
        operation: raw["input"]["operation"].as_str().unwrap_or("").to_owned(),
        source_label,
        state_label: job_state_label(&state_key).to_owned(),
        state_key,
        revision: parse_u64(&raw["revision"]),
        attempt: parse_u64(&raw["attempt"]),
        output_path: raw["output"]["path"].as_str().map(str::to_owned),
        cancel_requested: raw["cancel_requested"].as_bool().unwrap_or(false),
        publication_started: raw["publication_started"].as_bool().unwrap_or(false),
    }
}

fn map_job_detail(raw: &Value) -> JobDetail {
    let params = &raw["input"]["parameters"];
    let parameters_pretty =
        serde_json::to_string_pretty(params).unwrap_or_else(|_| "{}".to_owned());
    let failure = &raw["failure"];
    JobDetail {
        summary: map_job_summary(raw),
        source_sha256: raw["input"]["source"]["sha256"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        source_bytes: parse_u64(&raw["input"]["source"]["bytes"]),
        parameters_pretty,
        output_sha256: raw["output"]["sha256"].as_str().map(str::to_owned),
        output_bytes: parse_opt_u64(&raw["output"]["bytes"]),
        failure_message: failure["message"].as_str().map(str::to_owned),
        failure_remediation: failure["remediation"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        retryable: failure["retryable"].as_bool().unwrap_or(false),
    }
}

fn map_model_summary(raw: &Value, file_count_override: Option<usize>) -> ModelSummary {
    let task = raw["task"].as_str().unwrap_or("").to_owned();
    ModelSummary {
        model_id: raw["model_id"].as_str().unwrap_or("").to_owned(),
        task_label: task_label(&task).to_owned(),
        task,
        repo_id: raw["repo_id"].as_str().unwrap_or("").to_owned(),
        revision: raw["revision"].as_str().unwrap_or("").to_owned(),
        format: raw["format"].as_str().unwrap_or("").to_owned(),
        quantization: raw["quantization"].as_str().unwrap_or("").to_owned(),
        license: raw["license"]["identifier"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        license_reference: raw["license"]["reference"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        runtime: raw["runtime"].as_str().unwrap_or("").to_owned(),
        min_runtime_version: raw["min_runtime_version"].as_str().unwrap_or("").to_owned(),
        file_count: file_count_override
            .unwrap_or_else(|| raw["file_count"].as_u64().unwrap_or(0) as usize),
    }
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
}
