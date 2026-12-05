//! Studio Subtitles (`SUB`) Conversion controller (`preview_subtitle_convert` + `subtitles.convert`/`export_range`).
use super::super::worker::{StudioReply, StudioSlot};
use crate::controller::skip::parse_clock_secs;
use crate::controller::{Controller, Effect, Engine, StudioFilePick, StudioFilePickRequest};
use kinekino_core::studio::{
    ConvertSubtitlesPreview, ConvertSubtitlesReceipt, ConvertSubtitlesRequest, SpeakerPolicyKind,
    StudioError, SubtitleFormatKind, SubtitleLossItem,
};
use std::path::Path;

fn reset_loss_gate<E: Engine>(ctl: &mut Controller<E>) {
    let conv = &mut ctl.view.studio.subtitles.convert;
    conv.allow_loss = false;
    conv.receipt = None;
}

pub(super) fn set_input<E: Engine>(ctl: &mut Controller<E>, path: String) {
    ctl.view.studio.subtitles.convert.input_path = path;
    ctl.view.studio.subtitles.convert.preview = None;
    ctl.view.studio.subtitles.convert.losses.clear();
    reset_loss_gate(ctl);
}

pub(super) fn set_output<E: Engine>(ctl: &mut Controller<E>, path: String) {
    let trimmed = path.trim();
    ctl.view.studio.subtitles.convert.collision =
        !trimmed.is_empty() && Path::new(trimmed).exists();
    ctl.view.studio.subtitles.convert.output_path = path;
    reset_loss_gate(ctl);
}

pub(super) fn set_input_format<E: Engine>(ctl: &mut Controller<E>, fmt: SubtitleFormatKind) {
    ctl.view.studio.subtitles.convert.input_format = fmt;
    reset_loss_gate(ctl);
}

pub(super) fn set_output_format<E: Engine>(ctl: &mut Controller<E>, fmt: SubtitleFormatKind) {
    ctl.view.studio.subtitles.convert.output_format = fmt;
    reset_loss_gate(ctl);
}

pub(super) fn set_speaker_policy<E: Engine>(ctl: &mut Controller<E>, policy: SpeakerPolicyKind) {
    ctl.view.studio.subtitles.convert.speaker_policy = policy;
    reset_loss_gate(ctl);
}

pub(super) fn set_range_in<E: Engine>(ctl: &mut Controller<E>, text: String) {
    ctl.view.studio.subtitles.convert.range_in = text;
    reset_loss_gate(ctl);
}

pub(super) fn set_range_out<E: Engine>(ctl: &mut Controller<E>, text: String) {
    ctl.view.studio.subtitles.convert.range_out = text;
    reset_loss_gate(ctl);
}

pub(super) fn browse<E: Engine>(ctl: &Controller<E>, is_output: bool) -> Effect {
    let conv = &ctl.view.studio.subtitles.convert;
    if is_output {
        let cur = conv.output_path.trim();
        let p = Path::new(cur);
        let default_dir = (!cur.is_empty())
            .then(|| p.parent().map(|d| d.to_string_lossy().into_owned()))
            .flatten();
        let default_name = (!cur.is_empty())
            .then(|| p.file_name().map(|f| f.to_string_lossy().into_owned()))
            .flatten()
            .unwrap_or_else(|| format!("converted.{}", conv.output_format.as_str()));
        Effect::PickStudioFile(StudioFilePickRequest {
            purpose: StudioFilePick::ConvertOutput,
            default_dir,
            default_name,
            save: true,
        })
    } else {
        let cur = conv.input_path.trim();
        let default_dir = (!cur.is_empty())
            .then(|| {
                Path::new(cur)
                    .parent()
                    .map(|d| d.to_string_lossy().into_owned())
            })
            .flatten();
        Effect::PickStudioFile(StudioFilePickRequest {
            purpose: StudioFilePick::ConvertInput,
            default_dir,
            default_name: String::new(),
            save: false,
        })
    }
}

fn build_request<E: Engine>(
    ctl: &Controller<E>,
    require_output: bool,
) -> Result<ConvertSubtitlesRequest, &'static str> {
    let conv = &ctl.view.studio.subtitles.convert;
    let in_path = conv.input_path.trim();
    if in_path.is_empty() {
        return Err("입력 자막 파일 경로를 입력하세요.");
    }
    let out_path = conv.output_path.trim();
    if require_output && (out_path.is_empty() || out_path == in_path) {
        return Err("입력과 다른 새 출력 경로를 지정하세요.");
    }
    let (r_in, r_out) = (conv.range_in.trim(), conv.range_out.trim());
    let (range_in_us, range_out_us) = match (r_in.is_empty(), r_out.is_empty()) {
        (true, true) => (None, None),
        (false, false) => {
            let (Some(a), Some(b)) = (parse_clock_secs(r_in), parse_clock_secs(r_out)) else {
                return Err("구간 시간 형식이 올바르지 않습니다 (예: 0:10 또는 10.5).");
            };
            if a >= b {
                return Err("구간 끝은 시작보다 뒤여야 합니다.");
            }
            (
                Some((a * 1_000_000.0).round() as u64),
                Some((b * 1_000_000.0).round() as u64),
            )
        }
        _ => return Err("구간 내보내기를 쓰려면 시작과 끝을 모두 입력하세요."),
    };
    Ok(ConvertSubtitlesRequest {
        input_path: in_path.to_owned(),
        output_path: out_path.to_owned(),
        input_format: conv.input_format,
        output_format: conv.output_format,
        speaker_policy: conv.speaker_policy,
        allow_loss: conv.allow_loss,
        range_in_us,
        range_out_us,
    })
}

pub(super) fn preview<E: Engine>(ctl: &mut Controller<E>) {
    let req = match build_request(ctl, false) {
        Ok(r) => r,
        Err(msg) => {
            ctl.view.studio.subtitles.convert.notice = msg.into();
            ctl.view.studio.subtitles.convert.notice_kind = "warning";
            return;
        }
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        ctl.view.studio.subtitles.convert.notice =
            "자막 미리보기 어댑터가 연결되지 않았습니다.".into();
        ctl.view.studio.subtitles.convert.notice_kind = "info";
        return;
    };
    ctl.view.studio.subtitles.convert.notice = "미리보기 생성 중 (디스크 쓰기 없음)…".into();
    ctl.view.studio.subtitles.convert.notice_kind = "info";
    worker.dispatch(StudioSlot::ConvPreview, move |port| {
        StudioReply::ConvPreview(port.preview_subtitle_convert(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn run<E: Engine>(ctl: &mut Controller<E>) {
    let req = match build_request(ctl, true) {
        Ok(r) => r,
        Err(msg) => {
            ctl.view.studio.subtitles.convert.notice = msg.into();
            ctl.view.studio.subtitles.convert.notice_kind = "warning";
            return;
        }
    };
    if Path::new(&req.output_path).exists() {
        ctl.view.studio.subtitles.convert.collision = true;
        ctl.view.studio.subtitles.convert.notice =
            "출력 경로에 파일이 이미 존재합니다 (overwrite: false).".into();
        ctl.view.studio.subtitles.convert.notice_kind = "warning";
        return;
    }
    let Some(worker) = ctl.studio.worker.as_mut() else {
        return;
    };
    ctl.view.studio.subtitles.convert.notice = "자막 변환 및 새 파일 저장 중…".into();
    ctl.view.studio.subtitles.convert.notice_kind = "info";
    worker.dispatch(StudioSlot::ConvRun, move |port| {
        StudioReply::ConvReceipt(port.convert_subtitles(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_preview<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ConvertSubtitlesPreview, StudioError>,
) {
    match res {
        Ok(preview) => {
            ctl.view.studio.subtitles.convert.losses = preview.losses.clone();
            ctl.view.studio.subtitles.convert.notice = format!(
                "미리보기 준비 완료 ({}개 큐 · 손실 {}건 · 디스크 쓰기 없음)",
                preview.cue_count,
                preview.losses.len()
            );
            ctl.view.studio.subtitles.convert.notice_kind = if preview.losses.is_empty() {
                "info"
            } else {
                "warning"
            };
            ctl.view.studio.subtitles.convert.preview = Some(preview);
        }
        Err(err) => {
            ctl.view.studio.subtitles.convert.preview = None;
            ctl.view.studio.subtitles.convert.notice = format!("[{}] {}", err.code, err.message);
            ctl.view.studio.subtitles.convert.notice_kind = "danger";
        }
    }
}

pub(super) fn handle_receipt<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<ConvertSubtitlesReceipt, StudioError>,
) {
    match res {
        Ok(receipt) => {
            ctl.view.studio.subtitles.convert.losses = receipt.losses.clone();
            ctl.view.studio.subtitles.convert.notice = format!(
                "변환 완료: {} ({}개 큐 · {} B · overwrite: {})",
                receipt.output_path, receipt.cue_count, receipt.output_bytes, receipt.overwrite
            );
            ctl.view.studio.subtitles.convert.notice_kind = "info";
            ctl.view.studio.subtitles.convert.receipt = Some(receipt);
        }
        Err(err) => {
            ctl.view.studio.subtitles.convert.receipt = None;
            if err.code == "needs_input" {
                ctl.view.studio.subtitles.convert.losses = err
                    .details
                    .as_ref()
                    .and_then(|d| d["losses"].as_array())
                    .map(|arr| {
                        arr.iter()
                            .map(|l| SubtitleLossItem {
                                code: l["code"].as_str().unwrap_or("").to_owned(),
                                message: l["message"].as_str().unwrap_or("").to_owned(),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ctl.view.studio.subtitles.convert.notice =
                    "변환 손실을 검토한 뒤 allow_loss를 켜고 다시 실행하세요.".into();
                ctl.view.studio.subtitles.convert.notice_kind = "warning";
            } else {
                ctl.view.studio.subtitles.convert.notice =
                    format!("[{}] {}", err.code, err.message);
                ctl.view.studio.subtitles.convert.notice_kind = if err.code == "revision_conflict" {
                    "warning"
                } else {
                    "danger"
                };
            }
        }
    }
}
