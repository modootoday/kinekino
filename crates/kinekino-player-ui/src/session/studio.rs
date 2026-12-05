//! Studio session polling and controlled-input DOM sync (`session/studio.rs`).
use super::{Command, count, path_of, text};
use crate::source::View;
use crate::source::studio::{
    STUDIO_BUTTONS, STUDIO_CORR_ITEMS, STUDIO_CORR_ROWS, STUDIO_JOB_ROWS, STUDIO_MODEL_ROWS,
    STUDIO_SUBTITLE_BUTTONS,
};
use kinekino_core::studio::{
    JobStatusFilter, SpeakerPolicyKind, StudioWorkspace, SubtitleFormatKind, SubtitleTab,
};
use meari::domain::component_state::StateValue;
use meari_native::infrastructure::document::InteractiveDocument;
use std::collections::BTreeMap;

pub(super) struct StudioSession {
    counts: BTreeMap<String, i64>,
    model_query_at: String,
    export_project_at: String,
    inputs: BTreeMap<&'static str, String>,
}

impl StudioSession {
    pub(super) fn from_view(view: &View) -> Self {
        let mut s = Self {
            counts: BTreeMap::new(),
            model_query_at: String::new(),
            export_project_at: String::new(),
            inputs: BTreeMap::new(),
        };
        for (id, val) in controlled_fields(view) {
            s.inputs.insert(id, val);
        }
        s
    }

    pub(super) fn export_project(&self) -> &str {
        &self.export_project_at
    }

    pub(super) fn collect(
        &mut self,
        state: &BTreeMap<String, StateValue>,
        document: &InteractiveDocument,
        out: &mut Vec<Command>,
    ) {
        let ids = STUDIO_BUTTONS
            .iter()
            .chain(STUDIO_SUBTITLE_BUTTONS.iter())
            .map(|b| (*b).to_owned())
            .chain((0..STUDIO_JOB_ROWS).map(|i| format!("studioJobRow{i}")))
            .chain((0..STUDIO_MODEL_ROWS).map(|i| format!("studioModelRow{i}")))
            .chain((0..STUDIO_CORR_ROWS).map(|i| format!("studioCorrRow{i}")))
            .chain((0..STUDIO_CORR_ITEMS).map(|i| format!("studioCorrItem{i}")));

        for id in ids {
            let now = count(state.get(&format!("{id}Count")));
            let seen = self.counts.insert(id.clone(), now).unwrap_or_default();
            for _ in seen..now {
                let index = |p: &str| id.strip_prefix(p).and_then(|i| i.parse().ok());
                if let Some(i) = index("studioJobRow") {
                    out.push(Command::StudioQueueSelect(i));
                } else if let Some(i) = index("studioModelRow") {
                    out.push(Command::StudioModelsSelect(i));
                } else if let Some(i) = index("studioCorrRow") {
                    out.push(Command::StudioCorrSelectRow(i));
                } else if let Some(i) = index("studioCorrItem") {
                    out.push(Command::StudioCorrSelectItem(i));
                } else if id == "studioExportInspect" {
                    out.push(Command::StudioExportInspect(text(
                        state.get("studioExportProjectAt"),
                    )));
                } else {
                    out.push(studio_command(&id));
                }
            }
        }

        let model_q = text(state.get("studioModelQueryAt"));
        if model_q != self.model_query_at {
            self.model_query_at = model_q.clone();
            out.push(Command::StudioModelsSearch(model_q));
        }
        self.export_project_at = text(state.get("studioExportProjectAt"));

        for (id, make_cmd) in [
            (
                "studioExportPath",
                Command::StudioExportPathChanged as fn(String) -> Command,
            ),
            ("studioSkipStartInput", Command::StudioSkipStartChanged),
            ("studioSkipEndInput", Command::StudioSkipEndChanged),
            (
                "studioSpeechTranscriptIn",
                Command::StudioSpeechInputChanged,
            ),
            ("studioSpeechOutPath", Command::StudioSpeechOutputChanged),
            ("studioSpeechMaxChars", Command::StudioSpeechMaxCharsChanged),
            ("studioSpeechMinSecs", Command::StudioSpeechMinSecsChanged),
            ("studioSpeechMaxSecs", Command::StudioSpeechMaxSecsChanged),
            ("studioCorrDraftInput", Command::StudioCorrDraftChanged),
            ("studioCorrExportPath", Command::StudioCorrExportPathChanged),
            ("studioConvInputPath", Command::StudioConvInputChanged),
            ("studioConvOutputPath", Command::StudioConvOutputChanged),
            ("studioConvRangeIn", Command::StudioConvRangeInChanged),
            ("studioConvRangeOut", Command::StudioConvRangeOutChanged),
        ] {
            if let Ok(path) = path_of(document, id)
                && let Some(val) = document.input_values.get(&path)
                && self.inputs.get(id) != Some(val)
            {
                let owned = val.clone();
                self.inputs.insert(id, owned.clone());
                out.push(make_cmd(owned));
            }
        }
    }

    pub(super) fn sync_inputs(&mut self, document: &mut InteractiveDocument, view: &View) {
        for (id, val) in controlled_fields(view) {
            if self.inputs.get(id) != Some(&val) {
                if let Ok(path) = path_of(document, id) {
                    document.input_values.remove(&path);
                }
                self.inputs.insert(id, val);
            }
        }
    }
}

fn controlled_fields(view: &View) -> [(&'static str, String); 14] {
    let st = &view.studio;
    let sub = &st.subtitles;
    [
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
    ]
}

fn studio_command(button: &str) -> Command {
    match button {
        "openStudio" | "studioEntry" => Command::EnterStudio,
        "studioNavVIEW" => Command::ExitStudio,
        "studioMin" => Command::Minimize,
        "studioMax" => Command::Maximize,
        "studioClose" => Command::Close,
        "studioInspectorToggle" | "studioInspectorClose" => Command::StudioToggleInspector,
        "studioQueueFooterToggle" => Command::StudioToggleQueueDrawer,
        "studioOverviewDetect" => Command::StudioOverviewDetect,
        "studioSkipPlayPause" => Command::PlayPause,
        "studioSkipJumpStart" => Command::StudioSkipJumpStart,
        "studioSkipJumpEnd" => Command::StudioSkipJumpEnd,
        "studioSkipMarkStart" => Command::MarkSkipStart,
        "studioSkipMarkEnd" => Command::MarkSkipEnd,
        "studioSkipSave" => Command::StudioSkipSaveInput,
        "studioSkipPreview" => Command::StudioSkipPreview,
        "studioSkipApply" => Command::SkipSegment,
        "studioSkipClear" => Command::ClearSkip,
        "studioOverviewGoQueue" => Command::StudioNav(StudioWorkspace::Queue),
        "studioOverviewGoModels" => Command::StudioNav(StudioWorkspace::Models),
        "studioOverviewGoExport" => Command::StudioNav(StudioWorkspace::Export),
        "studioQueueRefresh" => Command::StudioQueueRefresh,
        "studioJobFilterAll" => Command::StudioQueueFilter(JobStatusFilter::All),
        "studioJobFilterRunning" => Command::StudioQueueFilter(JobStatusFilter::Running),
        "studioJobFilterNeedsInput" => Command::StudioQueueFilter(JobStatusFilter::NeedsInput),
        "studioJobFilterFailed" => Command::StudioQueueFilter(JobStatusFilter::Failed),
        "studioJobFilterCompleted" => Command::StudioQueueFilter(JobStatusFilter::Completed),
        "studioJobRetry" => Command::StudioQueueRetry,
        "studioJobCancel" => Command::StudioQueueCancel,
        "studioModelsRefresh" => Command::StudioModelsRefresh,
        "studioModelTaskAll" => Command::StudioModelsFilterTask("all".into()),
        "studioModelTaskAsr" => Command::StudioModelsFilterTask("asr".into()),
        "studioModelTaskOcr" => Command::StudioModelsFilterTask("ocr".into()),
        "studioModelTaskSubject" => Command::StudioModelsFilterTask("subject".into()),
        "studioModelTaskDepth" => Command::StudioModelsFilterTask("depth".into()),
        "studioModelVerify" => Command::StudioModelsVerify,
        "studioExportBrowse" => Command::StudioExportBrowsePath,
        "studioExportRun" => Command::StudioExportRun,
        "studioSubTabSpeech" => Command::StudioSubTab(SubtitleTab::Speech),
        "studioSubTabOcr" => Command::StudioSubTab(SubtitleTab::Ocr),
        "studioSubTabCorrection" => Command::StudioSubTab(SubtitleTab::Correction),
        "studioSubTabConvert" => Command::StudioSubTab(SubtitleTab::Convert),
        "studioSpeechCycleSub" => Command::CycleSubtitle,
        "studioSpeechTranscribe" => Command::StudioSpeechTranscribe,
        "studioSpeechBrowseIn" => Command::StudioSpeechBrowseIn,
        "studioSpeechBrowseOut" => Command::StudioSpeechBrowseOut,
        "studioSpeechFmtSrt" => Command::StudioSpeechFormat(SubtitleFormatKind::Srt),
        "studioSpeechFmtVtt" => Command::StudioSpeechFormat(SubtitleFormatKind::Vtt),
        "studioSpeechFmtAss" => Command::StudioSpeechFormat(SubtitleFormatKind::Ass),
        "studioSpeechAllowLoss" => Command::StudioSpeechToggleAllowLoss,
        "studioSpeechRun" => Command::StudioSpeechRun,
        "studioCorrRefresh" => Command::StudioCorrRefresh,
        "studioCorrSaveDraft" => Command::StudioCorrSaveDraft,
        "studioCorrRevertItem" => Command::StudioCorrRevertItem,
        "studioCorrAccept" => Command::StudioCorrAccept,
        "studioCorrBrowseExport" => Command::StudioCorrBrowseExport,
        "studioCorrExportSrt" => Command::StudioCorrExportFormat(SubtitleFormatKind::Srt),
        "studioCorrExportVtt" => Command::StudioCorrExportFormat(SubtitleFormatKind::Vtt),
        "studioCorrExportAss" => Command::StudioCorrExportFormat(SubtitleFormatKind::Ass),
        "studioCorrAllowLoss" => Command::StudioCorrToggleAllowLoss,
        "studioCorrExportRun" => Command::StudioCorrExportRun,
        "studioConvBrowseIn" => Command::StudioConvBrowseIn,
        "studioConvBrowseOut" => Command::StudioConvBrowseOut,
        "studioConvInSrt" => Command::StudioConvInputFormat(SubtitleFormatKind::Srt),
        "studioConvInVtt" => Command::StudioConvInputFormat(SubtitleFormatKind::Vtt),
        "studioConvInAss" => Command::StudioConvInputFormat(SubtitleFormatKind::Ass),
        "studioConvOutSrt" => Command::StudioConvOutputFormat(SubtitleFormatKind::Srt),
        "studioConvOutVtt" => Command::StudioConvOutputFormat(SubtitleFormatKind::Vtt),
        "studioConvOutAss" => Command::StudioConvOutputFormat(SubtitleFormatKind::Ass),
        "studioConvSpeakerOmit" => Command::StudioConvSpeakerPolicy(SpeakerPolicyKind::Omit),
        "studioConvSpeakerPrefix" => Command::StudioConvSpeakerPolicy(SpeakerPolicyKind::Prefix),
        "studioConvAllowLoss" => Command::StudioConvToggleAllowLoss,
        "studioConvPreviewBtn" => Command::StudioConvPreview,
        "studioConvRun" => Command::StudioConvRun,
        other => {
            if let Some(id) = other.strip_prefix("studioNav")
                && let Some(ws) = StudioWorkspace::from_id(id)
            {
                return Command::StudioNav(ws);
            }
            Command::Close
        }
    }
}
