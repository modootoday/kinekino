//! Studio Queue (`JOB`) controller: explicit refresh, status filter, detail, CAS cancel/retry.
use super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Engine};
use crate::source::studio::STUDIO_JOB_ROWS;
use kinekino_core::studio::{JobDetail, JobListSnapshot, JobStatusFilter, JobSummary, StudioError};

#[derive(Default)]
pub struct QueueState {
    pub all_jobs: Vec<JobSummary>,
}

pub(super) fn refresh<E: Engine>(ctl: &mut Controller<E>) {
    let Some(worker) = ctl.studio.worker.as_mut() else {
        ctl.view.studio.queue.notice = "작업 저장소가 연결되지 않았습니다.".into();
        ctl.view.studio.queue.notice_kind = "info";
        return;
    };
    ctl.view.studio.queue.notice = "작업 목록을 불러오는 중…".into();
    ctl.view.studio.queue.notice_kind = "info";
    worker.dispatch(StudioSlot::QueueList, |port| {
        StudioReply::JobList(port.list_jobs(STUDIO_JOB_ROWS))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn set_filter<E: Engine>(ctl: &mut Controller<E>, filter: JobStatusFilter) {
    ctl.view.studio.queue.filter = filter;
    apply_filter(ctl);
}

pub(super) fn select<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let Some(row) = ctl.view.studio.queue.rows.get(idx).cloned() else {
        return;
    };
    ctl.view.studio.queue.selected_index = Some(idx);
    ctl.view.studio.queue.selected_detail = None;
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    let job_id = row.job_id;
    worker.dispatch(StudioSlot::QueueDetail, move |port| {
        StudioReply::JobDetail(port.get_job(&job_id))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn cancel<E: Engine>(ctl: &mut Controller<E>) {
    let exec = ctl.view.studio.capabilities.jobs_execution;
    let Some(detail) = ctl.view.studio.queue.selected_detail.as_ref() else {
        return;
    };
    if !detail.summary.can_cancel(exec) {
        return;
    }
    let job_id = detail.summary.job_id.clone();
    let expected_attempt = detail.summary.attempt;
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::QueueMutate, move |port| {
        StudioReply::JobMutated(port.cancel_job(&job_id, expected_attempt))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn retry<E: Engine>(ctl: &mut Controller<E>) {
    let exec = ctl.view.studio.capabilities.jobs_execution;
    let Some(detail) = ctl.view.studio.queue.selected_detail.as_ref() else {
        return;
    };
    if !detail.summary.can_retry(exec) {
        return;
    }
    let job_id = detail.summary.job_id.clone();
    let expected_revision = detail.summary.revision;
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::QueueMutate, move |port| {
        StudioReply::JobMutated(port.retry_job(&job_id, expected_revision))
    });
    ctl.view.studio.busy = worker.is_busy();
}

fn apply_filter<E: Engine>(ctl: &mut Controller<E>) {
    let filter = ctl.view.studio.queue.filter;
    let prev_id = ctl
        .view
        .studio
        .queue
        .selected_detail
        .as_ref()
        .map(|d| d.summary.job_id.clone());
    let filtered: Vec<JobSummary> = ctl
        .studio
        .queue
        .all_jobs
        .iter()
        .filter(|j| filter.matches(&j.state_key))
        .take(STUDIO_JOB_ROWS)
        .cloned()
        .collect();
    let next_idx = prev_id
        .as_deref()
        .and_then(|id| filtered.iter().position(|j| j.job_id == id))
        .or_else(|| (!filtered.is_empty()).then_some(0));
    ctl.view.studio.queue.rows = filtered;
    ctl.view.studio.queue.selected_index = next_idx;
    if let Some(idx) = next_idx {
        let same_job = prev_id.as_deref()
            == ctl
                .view
                .studio
                .queue
                .rows
                .get(idx)
                .map(|r| r.job_id.as_str());
        if !same_job || ctl.view.studio.queue.selected_detail.is_none() {
            select(ctl, idx);
        }
    } else {
        ctl.view.studio.queue.selected_detail = None;
    }
}

pub(super) fn handle_list<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<JobListSnapshot, StudioError>,
) {
    match res {
        Ok(snap) => {
            ctl.view.studio.capabilities.jobs_read = snap.capability_read;
            ctl.view.studio.capabilities.jobs_execution = snap.capability_exec;
            ctl.studio.queue.all_jobs = snap.jobs;
            ctl.view.studio.queue.loaded = true;
            ctl.view.studio.queue.notice = if ctl.studio.queue.all_jobs.is_empty() {
                "등록된 작업이 없습니다.".into()
            } else {
                format!(
                    "총 {}개 작업을 조회했습니다 (수동 새로고침).",
                    ctl.studio.queue.all_jobs.len()
                )
            };
            ctl.view.studio.queue.notice_kind = "info";
            apply_filter(ctl);
        }
        Err(err) => {
            ctl.view.studio.queue.loaded = false;
            ctl.studio.queue.all_jobs.clear();
            ctl.view.studio.queue.rows.clear();
            ctl.view.studio.queue.selected_index = None;
            ctl.view.studio.queue.selected_detail = None;
            ctl.view.studio.queue.notice = if err.code == "unsupported" {
                "작업 저장소가 연결되지 않았습니다 (--job-root / KINEKINO_JOB_ROOT).".into()
            } else {
                err.message
            };
            ctl.view.studio.queue.notice_kind = if err.code == "unsupported" {
                "info"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_detail<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<JobDetail, StudioError>,
) {
    match res {
        Ok(detail) => {
            if let Some(slot) = ctl
                .studio
                .queue
                .all_jobs
                .iter_mut()
                .find(|j| j.job_id == detail.summary.job_id)
            {
                *slot = detail.summary.clone();
            }
            if let Some(slot) = ctl
                .view
                .studio
                .queue
                .rows
                .iter_mut()
                .find(|j| j.job_id == detail.summary.job_id)
            {
                *slot = detail.summary.clone();
            }
            ctl.view.studio.queue.selected_detail = Some(detail);
        }
        Err(err) => {
            ctl.view.studio.queue.notice = err.message;
            ctl.view.studio.queue.notice_kind = "danger";
        }
    }
}

pub(super) fn handle_mutated<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<JobDetail, StudioError>,
) {
    match res {
        Ok(detail) => {
            ctl.view.studio.queue.notice =
                format!("작업 {} 상태가 갱신되었습니다.", detail.summary.job_id);
            ctl.view.studio.queue.notice_kind = "info";
            handle_detail(ctl, Ok(detail));
        }
        Err(err) => {
            ctl.view.studio.queue.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.queue.notice_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}
