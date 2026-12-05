//! Jobs, model catalog, and project export bridge methods (`kinekino-app`).
use super::StudioBridge;
use super::mappers::{
    map_job_detail, map_job_summary, map_model_summary, parse_opt_u64, parse_u64,
};
use kinekino_core::studio::*;
use serde_json::json;

pub(super) fn list_jobs(
    bridge: &StudioBridge,
    limit: usize,
) -> Result<JobListSnapshot, StudioError> {
    let caps = bridge.capabilities();
    let data = bridge.call(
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

pub(super) fn get_job(bridge: &StudioBridge, job_id: &str) -> Result<JobDetail, StudioError> {
    let data = bridge.call("jobs.get", None, json!({ "job_id": job_id }))?;
    Ok(map_job_detail(&data))
}

pub(super) fn cancel_job(
    bridge: &StudioBridge,
    job_id: &str,
    expected_attempt: u64,
) -> Result<JobDetail, StudioError> {
    let data = bridge.call(
        "jobs.cancel",
        None,
        json!({ "job_id": job_id, "expected_attempt": expected_attempt.to_string() }),
    )?;
    Ok(map_job_detail(&data["job"]))
}

pub(super) fn retry_job(
    bridge: &StudioBridge,
    job_id: &str,
    expected_revision: u64,
) -> Result<JobDetail, StudioError> {
    let data = bridge.call(
        "jobs.retry",
        Some(expected_revision.to_string()),
        json!({ "job_id": job_id }),
    )?;
    Ok(map_job_detail(&data))
}

pub(super) fn list_models(
    bridge: &StudioBridge,
    task: Option<&str>,
) -> Result<ModelCatalogSnapshot, StudioError> {
    let caps = bridge.capabilities();
    let payload = match task.filter(|t| !t.is_empty() && *t != "all") {
        Some(t) => json!({ "task": t }),
        None => json!({}),
    };
    let data = bridge.call("models.list", None, payload)?;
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

pub(super) fn inspect_model(
    bridge: &StudioBridge,
    model_id: &str,
    revision: &str,
) -> Result<ModelDetail, StudioError> {
    let data = bridge.call(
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

pub(super) fn verify_model(
    bridge: &StudioBridge,
    model_id: &str,
    revision: &str,
    catalog_sha256: &str,
    maximum_bytes: u64,
) -> Result<ModelDetail, StudioError> {
    let detail = inspect_model(bridge, model_id, revision)?;
    let budget = maximum_bytes.max(detail.total_declared_bytes).max(1);
    let res = bridge.call(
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

pub(super) fn inspect_project(
    bridge: &StudioBridge,
    project_id: &str,
    revision: Option<u64>,
) -> Result<ProjectExportSummary, StudioError> {
    let data = bridge.call(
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

pub(super) fn export_project(
    bridge: &StudioBridge,
    req: &ExportProjectRequest,
) -> Result<ExportProjectReceipt, StudioError> {
    let data = bridge.call(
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
