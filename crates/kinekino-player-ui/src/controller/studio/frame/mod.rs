//! Studio Snapshot (`FRAME`: `RawFrame` + `Crop`) controller.
use super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Effect, Engine, Media, StudioFilePick, StudioFilePickRequest};
use crate::session::StudioFrameCommand;
use kinekino_core::studio::{
    CaptureFrameRequest, CapturedFrameReceipt, ExportSnapshotReceipt, ExportSnapshotRequest,
    PngSourceInfo, SnapshotTab, StudioError,
};
use std::path::Path;

fn open_local_media<E: Engine>(ctl: &Controller<E>) -> Option<String> {
    let idx = ctl.view.current?;
    match ctl.files.get(idx) {
        Some(Media::Local(p)) => Some(p.to_string_lossy().into_owned()),
        _ => None,
    }
}

pub(super) fn apply<E: Engine>(
    ctl: &mut Controller<E>,
    cmd: &StudioFrameCommand,
) -> Option<Effect> {
    match cmd {
        StudioFrameCommand::Tab(tab) => {
            ctl.view.studio.snapshot.tab = *tab;
        }
        StudioFrameCommand::StepBack => frame_step(ctl, false),
        StudioFrameCommand::StepForward => frame_step(ctl, true),
        StudioFrameCommand::UseCurrentPts => {
            let pts = (ctl.view.position.max(0.0) * 1_000_000.0).round() as u64;
            ctl.view.studio.snapshot.raw.pts_input = pts.to_string();
        }
        StudioFrameCommand::PtsChanged(s) => {
            ctl.view.studio.snapshot.raw.pts_input = s.clone();
        }
        StudioFrameCommand::CaptureOutChanged(p) => set_capture_out(ctl, p.clone()),
        StudioFrameCommand::BrowseCaptureOut => {
            return Some(browse_png(
                StudioFilePick::FrameCaptureOut,
                &ctl.view.studio.snapshot.raw.output_path,
                "frame.png",
                true,
            ));
        }
        StudioFrameCommand::CaptureRun => capture_run(ctl),
        StudioFrameCommand::LockToggle => {
            if let Some(last) = ctl.view.studio.snapshot.raw.captures.first().cloned() {
                ctl.view.studio.snapshot.raw.locked = Some(last);
                ctl.view.studio.snapshot.raw.notice = "캡처된 프레임을 고정했습니다.".into();
                ctl.view.studio.snapshot.raw.notice_kind = "info";
            }
        }
        StudioFrameCommand::SendLockedToCrop => send_locked_to_crop(ctl),
        StudioFrameCommand::SnapSrcChanged(p) => {
            let cr = &mut ctl.view.studio.snapshot.crop;
            cr.source_path = p.clone();
            cr.source_sha256.clear();
            cr.source_width = 0;
            cr.source_height = 0;
            cr.source_bytes = 0;
            cr.receipt = None;
        }
        StudioFrameCommand::BrowseSnapSrc => {
            return Some(browse_png(
                StudioFilePick::SnapshotSourceIn,
                &ctl.view.studio.snapshot.crop.source_path,
                "source.png",
                false,
            ));
        }
        StudioFrameCommand::InspectSnapSrc => inspect_snap_src(ctl),
        StudioFrameCommand::SnapOutChanged(p) => set_snap_out(ctl, p.clone()),
        StudioFrameCommand::BrowseSnapOut => {
            return Some(browse_png(
                StudioFilePick::SnapshotOut,
                &ctl.view.studio.snapshot.crop.output_path,
                "snapshot_crop.png",
                true,
            ));
        }
        StudioFrameCommand::CropXChanged(s) => ctl.view.studio.snapshot.crop.x_input = s.clone(),
        StudioFrameCommand::CropYChanged(s) => ctl.view.studio.snapshot.crop.y_input = s.clone(),
        StudioFrameCommand::CropWChanged(s) => ctl.view.studio.snapshot.crop.w_input = s.clone(),
        StudioFrameCommand::CropHChanged(s) => ctl.view.studio.snapshot.crop.h_input = s.clone(),
        StudioFrameCommand::CropPresetFull => apply_aspect(ctl, None),
        StudioFrameCommand::CropPreset16x9 => apply_aspect(ctl, Some((16, 9))),
        StudioFrameCommand::CropPreset9x16 => apply_aspect(ctl, Some((9, 16))),
        StudioFrameCommand::ExportSnapRun => export_snap_run(ctl),
    }
    None
}

pub(super) fn file_picked<E: Engine>(
    ctl: &mut Controller<E>,
    purpose: StudioFilePick,
    path: &Path,
) -> bool {
    let s = path.to_string_lossy().into_owned();
    match purpose {
        StudioFilePick::FrameCaptureOut => {
            set_capture_out(ctl, s);
            true
        }
        StudioFilePick::SnapshotSourceIn => {
            let cr = &mut ctl.view.studio.snapshot.crop;
            cr.source_path = s;
            cr.source_sha256.clear();
            cr.source_width = 0;
            cr.source_height = 0;
            cr.source_bytes = 0;
            cr.receipt = None;
            inspect_snap_src(ctl);
            true
        }
        StudioFilePick::SnapshotOut => {
            set_snap_out(ctl, s);
            true
        }
        _ => false,
    }
}

fn browse_png(purpose: StudioFilePick, cur: &str, fallback_name: &str, save: bool) -> Effect {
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
        save,
    })
}

fn set_capture_out<E: Engine>(ctl: &mut Controller<E>, path: String) {
    let trimmed = path.trim();
    ctl.view.studio.snapshot.raw.collision = !trimmed.is_empty() && Path::new(trimmed).exists();
    ctl.view.studio.snapshot.raw.output_path = path;
}

fn set_snap_out<E: Engine>(ctl: &mut Controller<E>, path: String) {
    let trimmed = path.trim();
    ctl.view.studio.snapshot.crop.collision = !trimmed.is_empty() && Path::new(trimmed).exists();
    ctl.view.studio.snapshot.crop.output_path = path;
    ctl.view.studio.snapshot.crop.receipt = None;
}

fn frame_step<E: Engine>(ctl: &mut Controller<E>, forward: bool) {
    if !ctl.view.has_media {
        ctl.view.studio.snapshot.raw.notice =
            "인접 프레임 디코더 PTS 미연결 (열린 미디어 없음).".into();
        ctl.view.studio.snapshot.raw.notice_kind = "warning";
        return;
    }
    let cmd = if forward {
        "frame-step"
    } else {
        "frame-back-step"
    };
    if let Err(err) = ctl.engine.command(&[cmd]) {
        ctl.view.studio.snapshot.raw.notice = format!("프레임 이동 실패: {}", err.message);
        ctl.view.studio.snapshot.raw.notice_kind = "warning";
    } else {
        ctl.view.studio.snapshot.raw.notice = format!("엔진 명령 실행: {cmd}");
        ctl.view.studio.snapshot.raw.notice_kind = "info";
    }
}

fn capture_run<E: Engine>(ctl: &mut Controller<E>) {
    let Some(source_path) = open_local_media(ctl) else {
        ctl.view.studio.snapshot.raw.notice =
            "로컬 미디어 파일(.mp4/.mkv/.webm)을 먼저 여세요.".into();
        ctl.view.studio.snapshot.raw.notice_kind = "warning";
        return;
    };
    let raw = &ctl.view.studio.snapshot.raw;
    let out_path = raw.output_path.trim().to_owned();
    if out_path.is_empty() || Path::new(&out_path).exists() {
        ctl.view.studio.snapshot.raw.collision =
            !out_path.is_empty() && Path::new(&out_path).exists();
        ctl.view.studio.snapshot.raw.notice =
            "새 출력 PNG 경로를 지정하세요 (overwrite: false).".into();
        ctl.view.studio.snapshot.raw.notice_kind = "warning";
        return;
    }
    let Ok(pts_us) = raw.pts_input.trim().parse::<u64>() else {
        ctl.view.studio.snapshot.raw.notice = "PTS(µs)는 0 이상 정수로 입력하세요.".into();
        ctl.view.studio.snapshot.raw.notice_kind = "warning";
        return;
    };
    let req = CaptureFrameRequest {
        source_path,
        source_pts_us: pts_us,
        output_path: out_path,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.snapshot.raw.notice = "원본 프레임 캡처 중…".into();
    ctl.view.studio.snapshot.raw.notice_kind = "info";
    worker.dispatch(StudioSlot::FrameCapture, move |port| {
        StudioReply::FrameCaptured(port.capture_frame(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

fn send_locked_to_crop<E: Engine>(ctl: &mut Controller<E>) {
    let Some(locked) = ctl.view.studio.snapshot.raw.locked.clone() else {
        return;
    };
    let Some(sha) = locked.output_sha256 else {
        ctl.view.studio.snapshot.raw.notice =
            "고정된 프레임의 PNG SHA256이 없어 크롭 편집으로 보낼 수 없습니다.".into();
        ctl.view.studio.snapshot.raw.notice_kind = "warning";
        return;
    };
    let cr = &mut ctl.view.studio.snapshot.crop;
    cr.source_path = locked.output_path;
    cr.source_sha256 = sha;
    cr.source_width = locked.width;
    cr.source_height = locked.height;
    cr.source_bytes = locked.output_bytes;
    cr.x_input = "0".into();
    cr.y_input = "0".into();
    cr.w_input = locked.width.to_string();
    cr.h_input = locked.height.to_string();
    cr.receipt = None;
    cr.notice = "고정 프레임의 경로와 SHA256을 채웠습니다. 새 출력 PNG 경로를 지정하세요.".into();
    cr.notice_kind = "info";
    ctl.view.studio.snapshot.tab = SnapshotTab::Crop;
}

fn inspect_snap_src<E: Engine>(ctl: &mut Controller<E>) {
    let path = ctl.view.studio.snapshot.crop.source_path.trim().to_owned();
    if path.is_empty() {
        return;
    }
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    worker.dispatch(StudioSlot::FrameInspectPng, move |port| {
        StudioReply::FramePngInspected(port.inspect_png_source(&path))
    });
    ctl.view.studio.busy = worker.is_busy();
}

fn apply_aspect<E: Engine>(ctl: &mut Controller<E>, ratio: Option<(u32, u32)>) {
    let cr = &mut ctl.view.studio.snapshot.crop;
    if cr.source_width == 0 || cr.source_height == 0 {
        return;
    }
    let (sw, sh) = (cr.source_width, cr.source_height);
    let (w, h) = match ratio {
        None => (sw, sh),
        Some((rw, rh)) => {
            if u64::from(sw) * u64::from(rh) > u64::from(sh) * u64::from(rw) {
                (((u64::from(sh) * u64::from(rw)) / u64::from(rh)) as u32, sh)
            } else {
                (sw, ((u64::from(sw) * u64::from(rh)) / u64::from(rw)) as u32)
            }
        }
    };
    let w = w.max(1).min(sw);
    let h = h.max(1).min(sh);
    cr.x_input = ((sw - w) / 2).to_string();
    cr.y_input = ((sh - h) / 2).to_string();
    cr.w_input = w.to_string();
    cr.h_input = h.to_string();
}

fn export_snap_run<E: Engine>(ctl: &mut Controller<E>) {
    let cr = &ctl.view.studio.snapshot.crop;
    if cr.source_path.trim().is_empty() || cr.source_sha256.is_empty() {
        ctl.view.studio.snapshot.crop.notice =
            "원본 PNG를 지정하고 SHA 검사를 먼저 완료하세요.".into();
        ctl.view.studio.snapshot.crop.notice_kind = "warning";
        return;
    }
    let out_path = cr.output_path.trim().to_owned();
    if out_path.is_empty() || Path::new(&out_path).exists() {
        ctl.view.studio.snapshot.crop.collision =
            !out_path.is_empty() && Path::new(&out_path).exists();
        ctl.view.studio.snapshot.crop.notice =
            "새 출력 PNG 경로를 지정하세요 (overwrite: false).".into();
        ctl.view.studio.snapshot.crop.notice_kind = "warning";
        return;
    }
    let parse_u32 = |s: &str| s.trim().parse::<u32>().ok();
    let (Some(x), Some(y), Some(w), Some(h)) = (
        parse_u32(&cr.x_input),
        parse_u32(&cr.y_input),
        parse_u32(&cr.w_input),
        parse_u32(&cr.h_input),
    ) else {
        ctl.view.studio.snapshot.crop.notice = "크롭 좌표는 0 이상 정수로 입력하세요.".into();
        ctl.view.studio.snapshot.crop.notice_kind = "warning";
        return;
    };
    if w == 0
        || h == 0
        || (cr.source_width > 0
            && (x.saturating_add(w) > cr.source_width || y.saturating_add(h) > cr.source_height))
    {
        ctl.view.studio.snapshot.crop.notice =
            "크롭 영역이 원본 PNG 해상도 범위를 벗어났습니다.".into();
        ctl.view.studio.snapshot.crop.notice_kind = "warning";
        return;
    }
    let req = ExportSnapshotRequest {
        source_path: cr.source_path.clone(),
        expected_source_sha256: cr.source_sha256.clone(),
        output_path: out_path,
        x,
        y,
        width: w,
        height: h,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.snapshot.crop.notice = "스냅샷 크롭 저장 중…".into();
    ctl.view.studio.snapshot.crop.notice_kind = "info";
    worker.dispatch(StudioSlot::SnapshotExport, move |port| {
        StudioReply::SnapshotExported(port.export_snapshot(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_captured<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<CapturedFrameReceipt, StudioError>,
) {
    match res {
        Ok(r) => {
            let raw = &mut ctl.view.studio.snapshot.raw;
            raw.notice = format!(
                "프레임 캡처 완료: {} ({}×{} · {} µs)",
                r.output_path, r.width, r.height, r.actual_source_pts_us
            );
            raw.notice_kind = "info";
            raw.locked = Some(r.clone());
            raw.captures.insert(0, r);
        }
        Err(err) => {
            ctl.view.studio.snapshot.raw.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.snapshot.raw.notice_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}

pub(super) fn handle_png_inspected<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<PngSourceInfo, StudioError>,
) {
    match res {
        Ok(info) => {
            let cr = &mut ctl.view.studio.snapshot.crop;
            cr.source_path = info.path;
            cr.source_sha256 = info.sha256;
            cr.source_width = info.width;
            cr.source_height = info.height;
            cr.source_bytes = info.bytes;
            if cr.w_input.trim().is_empty() {
                cr.w_input = info.width.to_string();
            }
            if cr.h_input.trim().is_empty() {
                cr.h_input = info.height.to_string();
            }
            cr.notice = format!("PNG 검사 완료 ({} × {}).", info.width, info.height);
            cr.notice_kind = "info";
        }
        Err(err) => {
            let cr = &mut ctl.view.studio.snapshot.crop;
            cr.source_sha256.clear();
            cr.source_width = 0;
            cr.source_height = 0;
            cr.source_bytes = 0;
            cr.receipt = None;
            cr.notice = format!("[{}] {}", err.code, err.message);
            cr.notice_kind = "danger";
        }
    }
}

pub(super) fn handle_snapshot_exported<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ExportSnapshotReceipt, StudioError>,
) {
    match res {
        Ok(r) => {
            let cr = &mut ctl.view.studio.snapshot.crop;
            cr.notice = format!(
                "스냅샷 저장 완료: {} (metadata_preserved: false)",
                r.output_path
            );
            cr.notice_kind = "info";
            cr.receipt = Some(r);
        }
        Err(err) => {
            ctl.view.studio.snapshot.crop.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.snapshot.crop.notice_kind = if err.code == "revision_conflict" {
                "warning"
            } else {
                "danger"
            };
        }
    }
}
