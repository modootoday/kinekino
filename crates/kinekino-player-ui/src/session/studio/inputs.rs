//! Controlled `<input>` and `<textarea>` DOM tracking & sync for all Studio workspaces.
use super::super::{Command, path_of};
use super::{StudioCardsCommand, StudioFrameCommand, StudioShortCommand};
use crate::source::View;
use meari_native::infrastructure::document::InteractiveDocument;
use std::collections::BTreeMap;

pub(super) fn controlled_fields(view: &View) -> Vec<(&'static str, String)> {
    let st = &view.studio;
    let sub = &st.subtitles;
    let fr = &st.snapshot;
    let sh = &st.short;
    let ca = &st.cards;
    let mut fields = vec![
        ("studioExportPath", st.export.output_path.clone()),
        ("studioSkipStartInput", st.overview.skip_start_input.clone()),
        ("studioSkipEndInput", st.overview.skip_end_input.clone()),
        ("studioSpeechTranscriptIn", sub.speech.input_path.clone()),
        ("studioSpeechOutPath", sub.speech.output_path.clone()),
        ("studioSpeechMaxChars", sub.speech.max_chars.clone()),
        ("studioSpeechMinSecs", sub.speech.min_secs.clone()),
        ("studioSpeechMaxSecs", sub.speech.max_secs.clone()),
        ("studioCorrDraftInput", sub.correction.draft_input.clone()),
        ("studioCorrExportPath", sub.correction.export_path.clone()),
        ("studioConvInputPath", sub.convert.input_path.clone()),
        ("studioConvOutputPath", sub.convert.output_path.clone()),
        ("studioConvRangeIn", sub.convert.range_in.clone()),
        ("studioConvRangeOut", sub.convert.range_out.clone()),
        ("studioFrameCapturePts", fr.raw.pts_input.clone()),
        ("studioFrameCaptureOut", fr.raw.output_path.clone()),
        ("studioSnapSrcPath", fr.crop.source_path.clone()),
        ("studioSnapOutPath", fr.crop.output_path.clone()),
        ("studioSnapCropX", fr.crop.x_input.clone()),
        ("studioSnapCropY", fr.crop.y_input.clone()),
        ("studioSnapCropW", fr.crop.w_input.clone()),
        ("studioSnapCropH", fr.crop.h_input.clone()),
        ("studioShortProjIdInput", sh.manual.project_id_input.clone()),
        ("studioShortStartInput", sh.manual.start_input.clone()),
        ("studioShortEndInput", sh.manual.end_input.clone()),
        ("studioShortCropX", sh.manual.crop_x_input.clone()),
        ("studioShortCropY", sh.manual.crop_y_input.clone()),
        ("studioShortCropW", sh.manual.crop_w_input.clone()),
        ("studioShortCropH", sh.manual.crop_h_input.clone()),
        (
            "studioShortHighlightTitle",
            sh.recommend.title_input.clone(),
        ),
        ("studioShortBatchIdInput", sh.batch.batch_id_input.clone()),
        ("studioCardsFrontInput", ca.front_input.clone()),
        ("studioCardsBackInput", ca.back_input.clone()),
        ("studioCardsProjIdInput", ca.project_id_input.clone()),
        ("studioCardsFramePath", ca.frame_path_input.clone()),
        ("studioCardsOutPath", ca.output_path_input.clone()),
    ];
    fields.extend(super::inputs_pr2_4::controlled_fields(view));
    fields
}

fn input_command(id: &str, v: String) -> Option<Command> {
    Some(match id {
        "studioExportPath" => Command::StudioExportPathChanged(v),
        "studioSkipStartInput" => Command::StudioSkipStartChanged(v),
        "studioSkipEndInput" => Command::StudioSkipEndChanged(v),
        "studioSpeechTranscriptIn" => Command::StudioSpeechInputChanged(v),
        "studioSpeechOutPath" => Command::StudioSpeechOutputChanged(v),
        "studioSpeechMaxChars" => Command::StudioSpeechMaxCharsChanged(v),
        "studioSpeechMinSecs" => Command::StudioSpeechMinSecsChanged(v),
        "studioSpeechMaxSecs" => Command::StudioSpeechMaxSecsChanged(v),
        "studioCorrDraftInput" => Command::StudioCorrDraftChanged(v),
        "studioCorrExportPath" => Command::StudioCorrExportPathChanged(v),
        "studioConvInputPath" => Command::StudioConvInputChanged(v),
        "studioConvOutputPath" => Command::StudioConvOutputChanged(v),
        "studioConvRangeIn" => Command::StudioConvRangeInChanged(v),
        "studioConvRangeOut" => Command::StudioConvRangeOutChanged(v),
        "studioFrameCapturePts" => Command::StudioFrame(StudioFrameCommand::PtsChanged(v)),
        "studioFrameCaptureOut" => Command::StudioFrame(StudioFrameCommand::CaptureOutChanged(v)),
        "studioSnapSrcPath" => Command::StudioFrame(StudioFrameCommand::SnapSrcChanged(v)),
        "studioSnapOutPath" => Command::StudioFrame(StudioFrameCommand::SnapOutChanged(v)),
        "studioSnapCropX" => Command::StudioFrame(StudioFrameCommand::CropXChanged(v)),
        "studioSnapCropY" => Command::StudioFrame(StudioFrameCommand::CropYChanged(v)),
        "studioSnapCropW" => Command::StudioFrame(StudioFrameCommand::CropWChanged(v)),
        "studioSnapCropH" => Command::StudioFrame(StudioFrameCommand::CropHChanged(v)),
        "studioShortProjIdInput" => Command::StudioShort(StudioShortCommand::ProjIdChanged(v)),
        "studioShortStartInput" => Command::StudioShort(StudioShortCommand::StartChanged(v)),
        "studioShortEndInput" => Command::StudioShort(StudioShortCommand::EndChanged(v)),
        "studioShortCropX" => Command::StudioShort(StudioShortCommand::CropXChanged(v)),
        "studioShortCropY" => Command::StudioShort(StudioShortCommand::CropYChanged(v)),
        "studioShortCropW" => Command::StudioShort(StudioShortCommand::CropWChanged(v)),
        "studioShortCropH" => Command::StudioShort(StudioShortCommand::CropHChanged(v)),
        "studioShortHighlightTitle" => Command::StudioShort(StudioShortCommand::RecTitleChanged(v)),
        "studioShortBatchIdInput" => Command::StudioShort(StudioShortCommand::BatchIdChanged(v)),
        "studioCardsFrontInput" => Command::StudioCards(StudioCardsCommand::FrontChanged(v)),
        "studioCardsBackInput" => Command::StudioCards(StudioCardsCommand::BackChanged(v)),
        "studioCardsProjIdInput" => Command::StudioCards(StudioCardsCommand::ProjIdChanged(v)),
        "studioCardsFramePath" => Command::StudioCards(StudioCardsCommand::FramePathChanged(v)),
        "studioCardsOutPath" => Command::StudioCards(StudioCardsCommand::OutPathChanged(v)),
        _ => return super::inputs_pr2_4::input_command(id, v),
    })
}

const INPUT_IDS: [&str; 36] = [
    "studioExportPath",
    "studioSkipStartInput",
    "studioSkipEndInput",
    "studioSpeechTranscriptIn",
    "studioSpeechOutPath",
    "studioSpeechMaxChars",
    "studioSpeechMinSecs",
    "studioSpeechMaxSecs",
    "studioCorrDraftInput",
    "studioCorrExportPath",
    "studioConvInputPath",
    "studioConvOutputPath",
    "studioConvRangeIn",
    "studioConvRangeOut",
    "studioFrameCapturePts",
    "studioFrameCaptureOut",
    "studioSnapSrcPath",
    "studioSnapOutPath",
    "studioSnapCropX",
    "studioSnapCropY",
    "studioSnapCropW",
    "studioSnapCropH",
    "studioShortProjIdInput",
    "studioShortStartInput",
    "studioShortEndInput",
    "studioShortCropX",
    "studioShortCropY",
    "studioShortCropW",
    "studioShortCropH",
    "studioShortHighlightTitle",
    "studioShortBatchIdInput",
    "studioCardsFrontInput",
    "studioCardsBackInput",
    "studioCardsProjIdInput",
    "studioCardsFramePath",
    "studioCardsOutPath",
];

pub(super) fn collect_inputs(
    document: &InteractiveDocument,
    inputs: &mut BTreeMap<&'static str, String>,
    out: &mut Vec<Command>,
) {
    for id in INPUT_IDS
        .iter()
        .copied()
        .chain(super::inputs_pr2_4::INPUT_IDS_PR2_4.iter().copied())
    {
        if let Ok(path) = path_of(document, id)
            && let Some(val) = document.input_values.get(&path)
            && inputs.get(id) != Some(val)
        {
            let owned = val.clone();
            inputs.insert(id, owned.clone());
            if let Some(cmd) = input_command(id, owned) {
                out.push(cmd);
            }
        }
    }
}

pub(super) fn sync_inputs(
    document: &mut InteractiveDocument,
    inputs: &mut BTreeMap<&'static str, String>,
    view: &View,
) {
    for (id, val) in controlled_fields(view) {
        if inputs.get(id) != Some(&val) {
            if let Ok(path) = path_of(document, id) {
                document.input_values.remove(&path);
            }
            inputs.insert(id, val);
        }
    }
}
