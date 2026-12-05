//! Studio Short (`CLIP`) JobBatch inspection and CAS mutation controller.
use super::super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Engine};
use kinekino_core::studio::{JobBatchAction, JobBatchSnapshot, StudioError};

pub(super) fn inspect<E: Engine>(ctl: &mut Controller<E>) {
    let id = ctl.view.studio.short.batch.batch_id_input.trim().to_owned();
    if id.is_empty() {
        return;
    }
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.short.batch.notice = "배치 조회 중…".into();
    ctl.view.studio.short.batch.notice_kind = "info";
    worker.dispatch(StudioSlot::ShortBatchInspect, move |port| {
        StudioReply::ShortBatch(port.inspect_job_batch(&id))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn mutate<E: Engine>(ctl: &mut Controller<E>, action: JobBatchAction) {
    let Some(snap) = ctl.view.studio.short.batch.snapshot.as_ref() else {
        return;
    };
    let id = snap.batch_id.clone();
    let rev = snap.revision;
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.short.batch.notice = "배치 상태 갱신 중…".into();
    ctl.view.studio.short.batch.notice_kind = "info";
    worker.dispatch(StudioSlot::ShortBatchMutate, move |port| {
        StudioReply::ShortBatch(port.mutate_job_batch(&id, rev, action))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_snapshot<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<JobBatchSnapshot, StudioError>,
) {
    match res {
        Ok(snap) => {
            ctl.view.studio.short.batch.notice = format!(
                "배치 {} (rev {} · {}건)",
                snap.batch_id, snap.revision, snap.total
            );
            ctl.view.studio.short.batch.notice_kind = "info";
            ctl.view.studio.short.batch.snapshot = Some(snap);
        }
        Err(err) => {
            ctl.view.studio.short.batch.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.short.batch.notice_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}
