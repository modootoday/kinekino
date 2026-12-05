//! Studio Overview (`SEG`) controller: syncs real `SkipRange` and dispatches `detect_segments`.
use super::worker::{StudioReply, StudioSlot, StudioWorker};
use crate::controller::{Controller, Engine, Media};
use crate::session::clock;
use kinekino_core::studio::{DetectSegmentsOutcome, StudioError};

pub(super) fn sync_overview_skip<E: Engine>(ctl: &mut Controller<E>) {
    let summary = if let Some(range) = ctl.skip.range() {
        format!(
            "수동 건너뛰기 구간: {} – {}",
            clock(range.start()),
            clock(range.end())
        )
    } else if let Some(start) = ctl.skip.open_start() {
        format!("시작 지점 표시됨: {} (Ctrl+]로 끝 지점 지정)", clock(start))
    } else if ctl.view.has_media {
        "지정된 수동 건너뛰기 구간이 없습니다 (Ctrl+[ / Ctrl+]로 지정).".into()
    } else {
        "열린 미디어가 없습니다.".into()
    };
    ctl.view.studio.overview.skip_summary = summary;
}

pub(super) fn detect_segments<E: Engine>(ctl: &mut Controller<E>) {
    let media_path = ctl
        .view
        .current
        .and_then(|idx| ctl.files.get(idx))
        .and_then(|m| match m {
            Media::Local(p) => Some(p.to_string_lossy().into_owned()),
            Media::Remote(_) => None,
        });
    let Some(worker) = ctl.studio.worker.as_mut() else {
        ctl.view.studio.overview.detect_notice =
            "자동 구간 감지는 현재 미지원입니다 (호스트 미연결).".into();
        ctl.view.studio.overview.detect_is_error = false;
        return;
    };
    ctl.view.studio.overview.detect_notice = "구간 감지 요청 중…".into();
    ctl.view.studio.overview.detect_is_error = false;
    worker.dispatch(StudioSlot::OverviewDetect, move |port| {
        StudioReply::DetectSegments(port.detect_segments(media_path.as_deref()))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_reply<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<DetectSegmentsOutcome, StudioError>,
) {
    match res {
        Ok(outcome) => {
            ctl.view.studio.overview.detect_notice = if outcome.notice.is_empty() {
                format!("감지된 구간 {}건", outcome.segments.len())
            } else {
                outcome.notice
            };
            ctl.view.studio.overview.detect_is_error = false;
        }
        Err(err) => {
            ctl.view.studio.overview.detect_notice = if err.code == "unsupported" {
                "자동 구간 감지는 현재 미지원입니다. 수동 구간 지정을 사용하세요.".into()
            } else {
                err.message
            };
            ctl.view.studio.overview.detect_is_error = err.code != "unsupported";
        }
    }
}

#[allow(dead_code)]
fn _worker_check(_: &StudioWorker) {}
