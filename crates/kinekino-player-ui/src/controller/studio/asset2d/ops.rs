//! Async dispatch & reply handlers for Studio Asset2d (`A2D`).
use super::super::worker::{StudioReply, StudioSlot};
use super::layers::sync_inputs_from_selected;
use crate::controller::{Controller, Effect, Engine, StudioFilePick, StudioFilePickRequest};
use kinekino_core::studio::{
    AssetProjectSummary, BuildAssetsReceiptDto, BuildAssetsRequestDto, JobDetail,
    PreviewAsset2dReceipt, PreviewAsset2dRequest, SaveAssetProjectRequest, StudioError,
};
use std::path::Path;

pub(super) fn browse_png(purpose: StudioFilePick, cur: &str, fallback_name: &str) -> Effect {
    let cur = cur.trim();
    let p = Path::new(cur);
    let default_dir = (!cur.is_empty())
        .then(|| p.parent().map(|d| d.to_string_lossy().into_owned()))
        .flatten();
    let default_name = (!cur.is_empty())
        .then(|| p.file_name().map(|f| f.to_string_lossy().into_owned()))
        .flatten()
        .unwrap_or_else(|| fallback_name.into());
    Effect::PickStudioFile(StudioFilePickRequest {
        purpose,
        default_dir,
        default_name,
        save: false,
    })
}

pub(super) fn refresh_if_ready<E: Engine>(ctl: &mut Controller<E>) {
    let a = &ctl.view.studio.asset2d;
    if !a.source_path.trim().is_empty()
        && !a.mask_path.trim().is_empty()
        && ctl.studio.capabilities.asset2d_preview
    {
        preview_asset2d(ctl);
    }
}

pub(super) fn preview_asset2d<E: Engine>(ctl: &mut Controller<E>) {
    let a = &ctl.view.studio.asset2d;
    if a.source_path.trim().is_empty() || a.mask_path.trim().is_empty() {
        ctl.view.studio.asset2d.notice =
            "원본 PNG와 마스크 PNG 경로를 모두 지정하세요 (NeedsInput).".into();
        ctl.view.studio.asset2d.notice_kind = "warning";
        return;
    }
    if !ctl.studio.capabilities.asset2d_preview {
        ctl.view.studio.asset2d.notice =
            "2D 레이어 에셋 미리보기가 연결되지 않았습니다 (unsupported).".into();
        ctl.view.studio.asset2d.notice_kind = "warning";
        return;
    }
    let req = PreviewAsset2dRequest {
        source_path: a.source_path.trim().to_owned(),
        mask_path: a.mask_path.trim().to_owned(),
        layers: a.layers.clone(),
        view_mode: a.view_mode,
        verify_recomposition: true,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::Asset2dPreview, move |port| {
        StudioReply::Asset2dPreviewed(port.preview_asset2d(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn inspect_project<E: Engine>(ctl: &mut Controller<E>) {
    let id = ctl.view.studio.asset2d.project_id_input.trim().to_owned();
    if id.is_empty() {
        ctl.view.studio.asset2d.notice = "프로젝트 ID를 입력하세요.".into();
        ctl.view.studio.asset2d.notice_kind = "warning";
        return;
    }
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::AssetProjInspect, move |port| {
        StudioReply::AssetProject(port.inspect_asset_project(&id, None))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn save_project<E: Engine>(ctl: &mut Controller<E>) {
    let a = &ctl.view.studio.asset2d;
    let Some(proj) = a.project.as_ref() else {
        ctl.view.studio.asset2d.notice = "먼저 프로젝트를 조회하세요.".into();
        ctl.view.studio.asset2d.notice_kind = "warning";
        return;
    };
    let req = SaveAssetProjectRequest {
        document_id: proj.document_id.clone(),
        expected_publication_revision: proj.publication_revision,
        next_edit_revision: proj.edit_revision + 1,
        layers: a.layers.clone(),
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::AssetProjSave, move |port| {
        StudioReply::AssetProject(port.save_asset_project(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn build_assets<E: Engine>(ctl: &mut Controller<E>, as_job: bool) {
    let a = &ctl.view.studio.asset2d;
    let Some(proj) = a.project.as_ref() else {
        ctl.view.studio.asset2d.notice = "먼저 2D 에셋 프로젝트를 조회하세요.".into();
        ctl.view.studio.asset2d.notice_kind = "warning";
        return;
    };
    if !a.acknowledge_unreviewed {
        ctl.view.studio.asset2d.notice =
            "미검토 마스크 확인(acknowledge_unreviewed_masks) 체크가 필요합니다.".into();
        ctl.view.studio.asset2d.notice_kind = "warning";
        return;
    }
    let req = BuildAssetsRequestDto {
        document_id: proj.document_id.clone(),
        publication_revision: proj.publication_revision,
        publication_sha256: proj.publication_sha256.clone(),
        missing_frames: a.missing_policy,
        review_artifact_only: true,
        outputs: a.outputs,
        acknowledge_unreviewed_masks: Some(true),
        idempotency_key: as_job.then(|| {
            format!(
                "build-assets-{}-{}",
                proj.document_id, proj.publication_revision
            )
        }),
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    if as_job {
        worker.dispatch(StudioSlot::AssetBuildJob, move |port| {
            StudioReply::AssetBuiltJob(port.submit_build_assets_job(&req))
        });
    } else {
        worker.dispatch(StudioSlot::AssetBuildDirect, move |port| {
            StudioReply::AssetBuiltDirect(port.build_assets_direct(&req))
        });
    }
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_previewed<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<PreviewAsset2dReceipt, StudioError>,
) {
    let a = &mut ctl.view.studio.asset2d;
    match res {
        Ok(r) => {
            a.source_width = r.source_width;
            a.source_height = r.source_height;
            a.layer_metrics = r.layer_metrics;
            a.recomposition = r.recomposition;
            a.preview_image = Some(r.preview_image);
            a.preview_revision += 1;
            let passed = a.recomposition.as_ref().is_some_and(|x| x.passed);
            a.notice = format!(
                "2D 미리보기 완료 ({}×{}, sRGB, A2D-12 passed={passed}).",
                a.source_width, a.source_height
            );
            a.notice_kind = if passed { "info" } else { "warning" };
        }
        Err(err) => {
            a.notice = format!("[{}] {}", err.code, err.message);
            a.notice_kind = if err.code == "unsupported" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_project<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<AssetProjectSummary, StudioError>,
) {
    let a = &mut ctl.view.studio.asset2d;
    match res {
        Ok(proj) => {
            if !proj.layers.is_empty() {
                a.layers = proj.layers.clone();
                a.selected_layer = a.selected_layer.min(a.layers.len() - 1);
                sync_inputs_from_selected(
                    &a.layers,
                    a.selected_layer,
                    &mut a.threshold_input,
                    &mut a.feather_input,
                    &mut a.pivot_x_input,
                    &mut a.pivot_y_input,
                );
            }
            a.notice = format!(
                "프로젝트 {} (pub_rev={}, edit_rev={}) 로드/저장 완료.",
                proj.document_id, proj.publication_revision, proj.edit_revision
            );
            a.notice_kind = "info";
            a.project = Some(proj);
        }
        Err(err) => {
            a.notice = format!("[{}] {}", err.code, err.message);
            a.notice_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_built_direct<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<BuildAssetsReceiptDto, StudioError>,
) {
    let a = &mut ctl.view.studio.asset2d;
    match res {
        Ok(r) => {
            if let Some(first) = r.recompositions.first() {
                a.recomposition = Some(first.clone());
            }
            a.notice = format!(
                "2D 에셋 빌드 완료: {} ({}개 파일, quality_approved=false).",
                r.output_dir,
                r.emitted_files.len()
            );
            a.notice_kind = "info";
            a.build_receipt = Some(r);
        }
        Err(err) => {
            a.notice = format!("[{}] {}", err.code, err.message);
            a.notice_kind = if matches!(err.code.as_str(), "unsupported" | "needs_input") {
                "warning"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_built_job<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<JobDetail, StudioError>,
) {
    let a = &mut ctl.view.studio.asset2d;
    match res {
        Ok(job) => {
            a.notice = format!("2D 에셋 빌드 작업 등록: {}", job.summary.job_id);
            a.notice_kind = "info";
        }
        Err(err) => {
            a.notice = format!("[{}] {}", err.code, err.message);
            a.notice_kind = "warning";
        }
    }
}
