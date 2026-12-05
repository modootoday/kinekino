//! Studio Subtitles (`SUB`) coordinator routing commands and worker replies.
mod convert;
mod correction;
mod ocr;
mod speech;

use super::worker::StudioReply;
use crate::controller::{Controller, Effect, Engine, StudioFilePick};
use crate::session::Command;
use kinekino_core::studio::SubtitleTab;
use std::path::Path;

pub(in super::super) fn on_open<E: Engine>(ctl: &mut Controller<E>) {
    sync_live_cue(ctl);
    match ctl.view.studio.subtitles.tab {
        SubtitleTab::Ocr => ocr::refresh_models(ctl),
        SubtitleTab::Correction if !ctl.view.studio.subtitles.correction.loaded => {
            correction::refresh(ctl);
        }
        _ => {}
    }
}

pub(in super::super) fn sync_live_cue<E: Engine>(ctl: &mut Controller<E>) {
    ctl.view.studio.subtitles.live_cue = ctl.view.subtitle.clone();
}

pub(in super::super) fn apply<E: Engine>(
    ctl: &mut Controller<E>,
    command: &Command,
) -> Option<Option<Effect>> {
    match command {
        Command::StudioSubTab(tab) => {
            ctl.view.studio.subtitles.tab = *tab;
            on_open(ctl);
            Some(None)
        }
        Command::StudioSpeechInputChanged(p) => {
            speech::set_input(ctl, p.clone());
            Some(None)
        }
        Command::StudioSpeechBrowseIn => Some(Some(speech::browse(ctl, false))),
        Command::StudioSpeechOutputChanged(p) => {
            speech::set_output(ctl, p.clone());
            Some(None)
        }
        Command::StudioSpeechBrowseOut => Some(Some(speech::browse(ctl, true))),
        Command::StudioSpeechFormat(fmt) => {
            speech::set_format(ctl, *fmt);
            Some(None)
        }
        Command::StudioSpeechMaxCharsChanged(v) => {
            ctl.view.studio.subtitles.speech.max_chars = v.clone();
            ctl.view.studio.subtitles.speech.allow_loss = false;
            Some(None)
        }
        Command::StudioSpeechMinSecsChanged(v) => {
            ctl.view.studio.subtitles.speech.min_secs = v.clone();
            ctl.view.studio.subtitles.speech.allow_loss = false;
            Some(None)
        }
        Command::StudioSpeechMaxSecsChanged(v) => {
            ctl.view.studio.subtitles.speech.max_secs = v.clone();
            ctl.view.studio.subtitles.speech.allow_loss = false;
            Some(None)
        }
        Command::StudioSpeechToggleAllowLoss => {
            let v = &mut ctl.view.studio.subtitles.speech.allow_loss;
            *v = !*v;
            Some(None)
        }
        Command::StudioSpeechRun => {
            speech::run_from_transcript(ctl);
            Some(None)
        }
        Command::StudioSpeechTranscribe => {
            speech::transcribe(ctl);
            Some(None)
        }
        Command::StudioCorrRefresh => {
            correction::refresh(ctl);
            Some(None)
        }
        Command::StudioCorrSelectRow(idx) => {
            correction::select_row(ctl, *idx);
            Some(None)
        }
        Command::StudioCorrSelectItem(idx) => {
            correction::select_item(ctl, *idx);
            Some(None)
        }
        Command::StudioCorrDraftChanged(text) => {
            ctl.view.studio.subtitles.correction.draft_input = text.clone();
            Some(None)
        }
        Command::StudioCorrSaveDraft => {
            correction::save_draft(ctl);
            Some(None)
        }
        Command::StudioCorrRevertItem => {
            correction::revert_item(ctl);
            Some(None)
        }
        Command::StudioCorrAccept => {
            correction::accept(ctl);
            Some(None)
        }
        Command::StudioCorrExportPathChanged(p) => {
            correction::set_export_path(ctl, p.clone());
            Some(None)
        }
        Command::StudioCorrBrowseExport => Some(Some(correction::browse_export(ctl))),
        Command::StudioCorrExportFormat(fmt) => {
            correction::set_export_format(ctl, *fmt);
            Some(None)
        }
        Command::StudioCorrToggleAllowLoss => {
            let v = &mut ctl.view.studio.subtitles.correction.export_allow_loss;
            *v = !*v;
            Some(None)
        }
        Command::StudioCorrExportRun => {
            correction::export_run(ctl);
            Some(None)
        }
        Command::StudioConvInputChanged(p) => {
            convert::set_input(ctl, p.clone());
            Some(None)
        }
        Command::StudioConvBrowseIn => Some(Some(convert::browse(ctl, false))),
        Command::StudioConvOutputChanged(p) => {
            convert::set_output(ctl, p.clone());
            Some(None)
        }
        Command::StudioConvBrowseOut => Some(Some(convert::browse(ctl, true))),
        Command::StudioConvInputFormat(fmt) => {
            convert::set_input_format(ctl, *fmt);
            Some(None)
        }
        Command::StudioConvOutputFormat(fmt) => {
            convert::set_output_format(ctl, *fmt);
            Some(None)
        }
        Command::StudioConvSpeakerPolicy(pol) => {
            convert::set_speaker_policy(ctl, *pol);
            Some(None)
        }
        Command::StudioConvRangeInChanged(v) => {
            convert::set_range_in(ctl, v.clone());
            Some(None)
        }
        Command::StudioConvRangeOutChanged(v) => {
            convert::set_range_out(ctl, v.clone());
            Some(None)
        }
        Command::StudioConvToggleAllowLoss => {
            let v = &mut ctl.view.studio.subtitles.convert.allow_loss;
            *v = !*v;
            Some(None)
        }
        Command::StudioConvPreview => {
            convert::preview(ctl);
            Some(None)
        }
        Command::StudioConvRun => {
            convert::run(ctl);
            Some(None)
        }
        _ => None,
    }
}

pub(in super::super) fn handle_reply<E: Engine>(
    ctl: &mut Controller<E>,
    reply: StudioReply,
) -> Option<StudioReply> {
    match reply {
        StudioReply::Transcribe(res) => {
            speech::handle_transcribe_reply(ctl, res);
            None
        }
        StudioReply::FromTranscript(res) => {
            speech::handle_from_transcript(ctl, res);
            None
        }
        StudioReply::OcrModels(res) => {
            ocr::handle_models(ctl, res);
            None
        }
        StudioReply::CorrList(res) => {
            correction::handle_list(ctl, res);
            None
        }
        StudioReply::CorrDetail(res) => {
            correction::handle_detail(ctl, res);
            None
        }
        StudioReply::CorrAccepted(res) => {
            correction::handle_accepted(ctl, res);
            None
        }
        StudioReply::CorrExported(res) => {
            correction::handle_exported(ctl, res);
            None
        }
        StudioReply::ConvPreview(res) => {
            convert::handle_preview(ctl, res);
            None
        }
        StudioReply::ConvReceipt(res) => {
            convert::handle_receipt(ctl, res);
            None
        }
        other => Some(other),
    }
}

pub(in super::super) fn file_picked<E: Engine>(
    ctl: &mut Controller<E>,
    purpose: StudioFilePick,
    path: Option<&Path>,
) -> bool {
    let Some(p) = path else {
        return false;
    };
    let s = p.to_string_lossy().into_owned();
    match purpose {
        StudioFilePick::SpeechTranscriptIn => speech::set_input(ctl, s),
        StudioFilePick::SpeechSubtitleOut => speech::set_output(ctl, s),
        StudioFilePick::CorrectionExportOut => correction::set_export_path(ctl, s),
        StudioFilePick::ConvertInput => convert::set_input(ctl, s),
        StudioFilePick::ConvertOutput => convert::set_output(ctl, s),
        StudioFilePick::ExportOutput => return false,
    }
    true
}
