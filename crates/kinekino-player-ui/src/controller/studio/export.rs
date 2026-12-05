//! Studio Export (`OUT`) controller: `projects.inspect`, collision check, `projects.export` receipt.
use super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Effect, Engine};
use kinekino_core::studio::{
    ExportProjectReceipt, ExportProjectRequest, ProjectExportSummary, StudioError,
};
use std::path::Path;

pub(super) fn inspect<E: Engine>(ctl: &mut Controller<E>, project_id: String) {
    let trimmed = project_id.trim().to_owned();
    ctl.view.studio.export.project_id_input = trimmed.clone();
    ctl.view.studio.export.receipt = None;
    if trimmed.is_empty() {
        ctl.view.studio.export.summary = None;
        ctl.view.studio.export.status_notice = "프로젝트 ID를 입력하세요.".into();
        ctl.view.studio.export.status_kind = "warning";
        return;
    }
    let Some(worker) = ctl.studio.worker.as_mut() else {
        ctl.view.studio.export.status_notice = "프로젝트 저장소가 연결되지 않았습니다.".into();
        ctl.view.studio.export.status_kind = "info";
        return;
    };
    ctl.view.studio.export.status_notice = "프로젝트 리비전 조회 중…".into();
    ctl.view.studio.export.status_kind = "info";
    worker.dispatch(StudioSlot::ExportInspect, move |port| {
        StudioReply::ProjectSummary(port.inspect_project(&trimmed, None))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn set_path<E: Engine>(ctl: &mut Controller<E>, path: String) {
    ctl.view.studio.export.output_path = path.clone();
    ctl.view.studio.export.receipt = None;
    let trimmed = path.trim();
    if trimmed.is_empty() {
        ctl.view.studio.export.collision = false;
        ctl.view.studio.export.collision_notice.clear();
        return;
    }
    let p = Path::new(trimmed);
    if p.exists() {
        ctl.view.studio.export.collision = true;
        ctl.view.studio.export.collision_notice =
            "같은 이름의 파일이 이미 존재합니다. 새 파일 경로를 지정하세요 (collision_policy: reject, overwrite: false).".into();
    } else {
        ctl.view.studio.export.collision = false;
        ctl.view.studio.export.collision_notice.clear();
    }
}

pub(super) fn browse<E: Engine>(ctl: &Controller<E>) -> Effect {
    let cur = ctl.view.studio.export.output_path.trim();
    let p = Path::new(cur);
    let default_dir = (!cur.is_empty())
        .then(|| p.parent().map(|d| d.to_string_lossy().into_owned()))
        .flatten();
    let default_name = (!cur.is_empty())
        .then(|| p.file_name().map(|f| f.to_string_lossy().into_owned()))
        .flatten()
        .unwrap_or_else(|| "project-export.json".into());
    Effect::PickStudioFile(super::StudioFilePickRequest {
        purpose: super::StudioFilePick::ExportOutput,
        default_dir,
        default_name,
        save: true,
    })
}

pub(super) fn picked<E: Engine>(ctl: &mut Controller<E>, path: Option<&Path>) -> bool {
    match path {
        Some(p) => {
            set_path(ctl, p.to_string_lossy().into_owned());
            true
        }
        None => {
            ctl.view.studio.export.status_notice =
                "저장 경로 선택이 취소되었거나 파일 창을 열 수 없습니다.".into();
            ctl.view.studio.export.status_kind = "info";
            true
        }
    }
}

pub(super) fn run<E: Engine>(ctl: &mut Controller<E>) {
    let Some(summary) = ctl.view.studio.export.summary.as_ref() else {
        ctl.view.studio.export.status_notice = "먼저 프로젝트를 조회하세요.".into();
        ctl.view.studio.export.status_kind = "warning";
        return;
    };
    let path = ctl.view.studio.export.output_path.trim().to_owned();
    if path.is_empty() || !Path::new(&path).is_absolute() {
        ctl.view.studio.export.status_notice =
            "새 파일을 가리키는 절대 경로를 입력해야 합니다.".into();
        ctl.view.studio.export.status_kind = "warning";
        return;
    }
    if Path::new(&path).exists() {
        set_path(ctl, path);
        return;
    }
    let req = ExportProjectRequest {
        project_id: summary.project_id.clone(),
        revision: summary.revision,
        output_path: path,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        ctl.view.studio.export.status_notice = "내보내기 대상 어댑터가 연결되지 않았습니다.".into();
        ctl.view.studio.export.status_kind = "info";
        return;
    };
    ctl.view.studio.export.status_notice = "프로젝트 내보내기 실행 중…".into();
    ctl.view.studio.export.status_kind = "info";
    worker.dispatch(StudioSlot::ExportRun, move |port| {
        StudioReply::ProjectExported(port.export_project(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_summary<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ProjectExportSummary, StudioError>,
) {
    match res {
        Ok(summary) => {
            ctl.view.studio.export.status_notice = format!(
                "프로젝트 {} (리비전 {}) 조회 완료.",
                summary.project_id, summary.revision
            );
            ctl.view.studio.export.status_kind = "info";
            ctl.view.studio.export.summary = Some(summary);
        }
        Err(err) => {
            ctl.view.studio.export.summary = None;
            ctl.view.studio.export.status_notice = if err.code == "unsupported" {
                "프로젝트 저장소가 연결되지 않았습니다 (--project-root / KINEKINO_PROJECT_ROOT)."
                    .into()
            } else {
                format!("[{}] {}", err.code, err.message)
            };
            ctl.view.studio.export.status_kind = if err.code == "unsupported" {
                "info"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_exported<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ExportProjectReceipt, StudioError>,
) {
    match res {
        Ok(receipt) => {
            ctl.view.studio.export.status_notice = "내보내기 완료 (새 파일 생성됨).".into();
            ctl.view.studio.export.status_kind = "info";
            ctl.view.studio.export.receipt = Some(receipt);
        }
        Err(err) => {
            ctl.view.studio.export.receipt = None;
            ctl.view.studio.export.status_notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.export.status_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}
