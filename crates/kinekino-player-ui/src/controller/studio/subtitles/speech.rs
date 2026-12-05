//! Studio Subtitles (`SUB`) Speech / Transcript controller.
use super::super::worker::{StudioReply, StudioSlot};
use crate::controller::{Controller, Effect, Engine, StudioFilePick, StudioFilePickRequest};
use kinekino_core::studio::{
    StudioError, SubtitleFormatKind, SubtitleLossItem, TranscriptToSubtitlesReceipt,
    TranscriptToSubtitlesRequest,
};
use std::path::Path;

pub(super) fn set_input<E: Engine>(ctl: &mut Controller<E>, path: String) {
    ctl.view.studio.subtitles.speech.input_path = path;
    ctl.view.studio.subtitles.speech.allow_loss = false;
    ctl.view.studio.subtitles.speech.losses.clear();
    ctl.view.studio.subtitles.speech.receipt = None;
}

pub(super) fn set_output<E: Engine>(ctl: &mut Controller<E>, path: String) {
    let trimmed = path.trim();
    ctl.view.studio.subtitles.speech.collision = !trimmed.is_empty() && Path::new(trimmed).exists();
    ctl.view.studio.subtitles.speech.output_path = path;
    ctl.view.studio.subtitles.speech.receipt = None;
}

pub(super) fn set_format<E: Engine>(ctl: &mut Controller<E>, fmt: SubtitleFormatKind) {
    ctl.view.studio.subtitles.speech.output_format = fmt;
    ctl.view.studio.subtitles.speech.allow_loss = false;
    ctl.view.studio.subtitles.speech.losses.clear();
    ctl.view.studio.subtitles.speech.receipt = None;
}

pub(super) fn browse<E: Engine>(ctl: &Controller<E>, is_output: bool) -> Effect {
    let sp = &ctl.view.studio.subtitles.speech;
    if is_output {
        let cur = sp.output_path.trim();
        let p = Path::new(cur);
        let default_dir = (!cur.is_empty())
            .then(|| p.parent().map(|d| d.to_string_lossy().into_owned()))
            .flatten();
        let default_name = (!cur.is_empty())
            .then(|| p.file_name().map(|f| f.to_string_lossy().into_owned()))
            .flatten()
            .unwrap_or_else(|| format!("transcript.{}", sp.output_format.as_str()));
        Effect::PickStudioFile(StudioFilePickRequest {
            purpose: StudioFilePick::SpeechSubtitleOut,
            default_dir,
            default_name,
            save: true,
        })
    } else {
        let cur = sp.input_path.trim();
        let default_dir = (!cur.is_empty())
            .then(|| {
                Path::new(cur)
                    .parent()
                    .map(|d| d.to_string_lossy().into_owned())
            })
            .flatten();
        Effect::PickStudioFile(StudioFilePickRequest {
            purpose: StudioFilePick::SpeechTranscriptIn,
            default_dir,
            default_name: String::new(),
            save: false,
        })
    }
}

pub(super) fn run_from_transcript<E: Engine>(ctl: &mut Controller<E>) {
    let sp = &ctl.view.studio.subtitles.speech;
    let input_path = sp.input_path.trim().to_owned();
    let output_path = sp.output_path.trim().to_owned();
    if input_path.is_empty() || output_path.is_empty() || input_path == output_path {
        ctl.view.studio.subtitles.speech.notice =
            "트랜스크립트 JSON 입력 경로와 새 자막 출력 경로를 서로 다르게 지정하세요.".into();
        ctl.view.studio.subtitles.speech.notice_kind = "warning";
        return;
    }
    if Path::new(&output_path).exists() {
        ctl.view.studio.subtitles.speech.collision = true;
        ctl.view.studio.subtitles.speech.notice =
            "출력 경로에 파일이 이미 존재합니다 (overwrite: false).".into();
        ctl.view.studio.subtitles.speech.notice_kind = "warning";
        return;
    }
    let max_chars = sp.max_chars.trim().parse::<usize>().unwrap_or(0);
    let min_secs = sp.min_secs.trim().parse::<f64>().unwrap_or(-1.0);
    let max_secs = sp.max_secs.trim().parse::<f64>().unwrap_or(-1.0);
    if !(1..=200).contains(&max_chars)
        || !min_secs.is_finite()
        || !max_secs.is_finite()
        || max_secs <= 0.0
        || max_secs > 60.0
        || min_secs < 0.0
        || min_secs > max_secs
    {
        ctl.view.studio.subtitles.speech.notice =
            "레이아웃 범위가 올바르지 않습니다 (max_chars 1..200, 0 <= min_secs <= max_secs <= 60).".into();
        ctl.view.studio.subtitles.speech.notice_kind = "warning";
        return;
    }
    let req = TranscriptToSubtitlesRequest {
        input_path,
        output_path,
        output_format: sp.output_format,
        max_chars,
        max_secs,
        min_secs,
        max_gap_secs: 0.8,
        allow_loss: sp.allow_loss,
    };
    let Some(worker) = ctl.studio.worker.as_mut() else {
        ctl.view.studio.subtitles.speech.notice = "자막 변환 호스트가 연결되지 않았습니다.".into();
        ctl.view.studio.subtitles.speech.notice_kind = "info";
        return;
    };
    ctl.view.studio.subtitles.speech.notice = "트랜스크립트 자막 생성 중…".into();
    ctl.view.studio.subtitles.speech.notice_kind = "info";
    worker.dispatch(StudioSlot::SubtitlesFromTranscript, move |port| {
        StudioReply::FromTranscript(port.subtitles_from_transcript(&req))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn transcribe<E: Engine>(ctl: &mut Controller<E>) {
    let Some(worker) = ctl.studio.worker.as_mut() else {
        ctl.view.studio.subtitles.speech.notice =
            "음성 인식(ASR) 실행은 현재 미지원입니다 (subtitles.transcribe: unsupported).".into();
        ctl.view.studio.subtitles.speech.notice_kind = "info";
        return;
    };
    worker.dispatch(StudioSlot::SubtitlesTranscribe, |port| {
        StudioReply::Transcribe(port.transcribe_subtitles(None))
    });
    ctl.view.studio.busy = worker.is_busy();
}

pub(super) fn handle_transcribe_reply<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<(), StudioError>,
) {
    if let Err(err) = res {
        ctl.view.studio.subtitles.speech.notice = if err.code == "unsupported" {
            "음성 인식(ASR) 실행은 현재 미지원입니다 (subtitles.transcribe: unsupported).".into()
        } else {
            format!("[{}] {}", err.code, err.message)
        };
        ctl.view.studio.subtitles.speech.notice_kind = if err.code == "unsupported" {
            "info"
        } else {
            "danger"
        };
    }
}

pub(super) fn handle_from_transcript<E: Engine>(
    ctl: &mut Controller<E>,
    res: Result<TranscriptToSubtitlesReceipt, StudioError>,
) {
    match res {
        Ok(receipt) => {
            ctl.view.studio.subtitles.speech.losses = receipt.losses.clone();
            ctl.view.studio.subtitles.speech.notice = format!(
                "자막 생성 완료 ({}개 큐 · {} chunks · overwrite: false)",
                receipt.cue_count, receipt.source_chunks
            );
            ctl.view.studio.subtitles.speech.notice_kind = "info";
            ctl.view.studio.subtitles.speech.receipt = Some(receipt);
        }
        Err(err) => {
            ctl.view.studio.subtitles.speech.receipt = None;
            if err.code == "needs_input" {
                ctl.view.studio.subtitles.speech.losses = err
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
                ctl.view.studio.subtitles.speech.notice =
                    "변환 손실 항목을 확인한 뒤 allow_loss를 켜고 다시 실행하세요.".into();
                ctl.view.studio.subtitles.speech.notice_kind = "warning";
            } else {
                ctl.view.studio.subtitles.speech.notice = format!("[{}] {}", err.code, err.message);
                ctl.view.studio.subtitles.speech.notice_kind = "danger";
            }
        }
    }
}
