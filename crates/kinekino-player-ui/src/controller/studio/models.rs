//! Studio Models (`MODEL`) controller: read-only catalog list, search/task filter, inspect, verify.
use super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Engine};
use crate::source::studio::STUDIO_MODEL_ROWS;
use kinekino_core::studio::{ModelCatalogSnapshot, ModelDetail, ModelSummary, StudioError};

#[derive(Default)]
pub struct ModelsState {
    pub all_models: Vec<ModelSummary>,
}

pub(super) fn refresh<E: Engine>(ctl: &mut Controller<E>) {
    let Some(worker) = ctl.studio.worker.as_mut() else {
        ctl.view.studio.models.notice = "모델 카탈로그가 연결되지 않았습니다.".into();
        ctl.view.studio.models.notice_kind = "info";
        return;
    };
    ctl.view.studio.models.notice = "모델 카탈로그를 불러오는 중…".into();
    ctl.view.studio.models.notice_kind = "info";
    worker.dispatch(StudioSlot::ModelsList, |port| {
        StudioReply::ModelList(port.list_models(None))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn filter_task<E: Engine>(ctl: &mut Controller<E>, task: String) {
    ctl.view.studio.models.task_filter = task;
    apply_filter(ctl);
}

pub(super) fn search<E: Engine>(ctl: &mut Controller<E>, query: String) {
    ctl.view.studio.models.query = query;
    apply_filter(ctl);
}

pub(super) fn select<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let Some(row) = ctl.view.studio.models.rows.get(idx).cloned() else {
        return;
    };
    ctl.view.studio.models.selected_index = Some(idx);
    ctl.view.studio.models.selected_detail = None;
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    let model_id = row.model_id;
    let revision = row.revision;
    worker.dispatch(StudioSlot::ModelsDetail, move |port| {
        StudioReply::ModelDetail(port.inspect_model(&model_id, &revision))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn verify<E: Engine>(ctl: &mut Controller<E>) {
    let Some(detail) = ctl.view.studio.models.selected_detail.as_ref() else {
        return;
    };
    if !ctl.view.studio.capabilities.models_verify {
        return;
    }
    let model_id = detail.summary.model_id.clone();
    let revision = detail.summary.revision.clone();
    let catalog_sha256 = detail.catalog_sha256.clone();
    let maximum_bytes = detail.total_declared_bytes.max(1);
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.models.notice = "로컬 모델 파일 SHA-256 검증 중…".into();
    ctl.view.studio.models.notice_kind = "info";
    worker.dispatch(StudioSlot::ModelsDetail, move |port| {
        StudioReply::ModelDetail(port.verify_model(
            &model_id,
            &revision,
            &catalog_sha256,
            maximum_bytes,
        ))
    });
    ctl.view.studio.busy = worker.is_busy();
}

fn apply_filter<E: Engine>(ctl: &mut Controller<E>) {
    let task = ctl.view.studio.models.task_filter.clone();
    let q = ctl.view.studio.models.query.trim().to_ascii_lowercase();
    let prev_key = ctl
        .view
        .studio
        .models
        .selected_detail
        .as_ref()
        .map(|d| (d.summary.model_id.clone(), d.summary.revision.clone()));
    let filtered: Vec<ModelSummary> = ctl
        .studio
        .models
        .all_models
        .iter()
        .filter(|m| task == "all" || m.task == task)
        .filter(|m| {
            q.is_empty()
                || m.model_id.to_ascii_lowercase().contains(&q)
                || m.repo_id.to_ascii_lowercase().contains(&q)
                || m.format.to_ascii_lowercase().contains(&q)
                || m.task_label.to_ascii_lowercase().contains(&q)
        })
        .take(STUDIO_MODEL_ROWS)
        .cloned()
        .collect();
    let next_idx = prev_key
        .as_ref()
        .and_then(|(id, rev)| {
            filtered
                .iter()
                .position(|m| &m.model_id == id && &m.revision == rev)
        })
        .or_else(|| (!filtered.is_empty()).then_some(0));
    ctl.view.studio.models.rows = filtered;
    ctl.view.studio.models.selected_index = next_idx;
    if let Some(idx) = next_idx {
        let same = prev_key.as_ref().is_some_and(|(id, rev)| {
            ctl.view
                .studio
                .models
                .rows
                .get(idx)
                .is_some_and(|m| &m.model_id == id && &m.revision == rev)
        });
        if !same || ctl.view.studio.models.selected_detail.is_none() {
            select(ctl, idx);
        }
    } else {
        ctl.view.studio.models.selected_detail = None;
    }
}

pub(super) fn handle_list<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ModelCatalogSnapshot, StudioError>,
) {
    match res {
        Ok(snap) => {
            ctl.view.studio.capabilities.models_read = true;
            ctl.view.studio.capabilities.models_verify = snap.verification_available;
            ctl.view.studio.models.catalog_sha256 = snap.catalog_sha256;
            ctl.view.studio.models.runtime_admitted = snap.runtime_admitted;
            ctl.view.studio.models.quality_approved = snap.quality_approved;
            ctl.view.studio.models.license_permission = snap.license_permission;
            ctl.studio.models.all_models = snap.models;
            ctl.view.studio.models.loaded = true;
            ctl.view.studio.models.notice = if ctl.studio.models.all_models.is_empty() {
                "선언된 모델이 없습니다.".into()
            } else {
                format!(
                    "총 {}개 고정 리비전 모델 (읽기 전용 · 설치/삭제 미지원).",
                    ctl.studio.models.all_models.len()
                )
            };
            ctl.view.studio.models.notice_kind = "info";
            apply_filter(ctl);
        }
        Err(err) => {
            ctl.view.studio.models.loaded = false;
            ctl.studio.models.all_models.clear();
            ctl.view.studio.models.rows.clear();
            ctl.view.studio.models.selected_index = None;
            ctl.view.studio.models.selected_detail = None;
            ctl.view.studio.models.notice = if err.code == "unsupported" {
                "모델 카탈로그가 연결되지 않았습니다 (--model-root / KINEKINO_MODEL_ROOT).".into()
            } else {
                err.message
            };
            ctl.view.studio.models.notice_kind = if err.code == "unsupported" {
                "info"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_detail<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ModelDetail, StudioError>,
) {
    match res {
        Ok(detail) => {
            ctl.view.studio.models.notice = format!(
                "모델 {} 무결성: {}",
                detail.summary.model_id, detail.integrity_status
            );
            ctl.view.studio.models.notice_kind = if detail.integrity_status == "not_matched" {
                "warning"
            } else {
                "info"
            };
            ctl.view.studio.models.selected_detail = Some(detail);
        }
        Err(err) => {
            ctl.view.studio.models.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.models.notice_kind = if err.code == "needs_input" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}
