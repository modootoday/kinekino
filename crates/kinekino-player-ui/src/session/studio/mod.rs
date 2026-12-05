//! Studio session polling and controlled-input DOM sync (`session/studio/`).
mod commands;
mod commands_pr2_4;
mod inputs;
mod inputs_pr2_4;

pub use commands::{StudioCardsCommand, StudioFrameCommand, StudioShortCommand};
pub use commands_pr2_4::{StudioAsset2dCommand, StudioProjectionCommand, StudioSubjectCommand};

use super::{Command, count, text};
use crate::source::View;
use crate::source::studio::{
    STUDIO_BUTTONS, STUDIO_CORR_ITEMS, STUDIO_CORR_ROWS, STUDIO_JOB_ROWS, STUDIO_MODEL_ROWS,
    STUDIO_SUBTITLE_BUTTONS, asset2d, cards, frame, projection, short, subject,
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
        for (id, val) in inputs::controlled_fields(view) {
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
            .chain(subject::BUTTONS.iter())
            .chain(frame::BUTTONS.iter())
            .chain(short::BUTTONS.iter())
            .chain(cards::BUTTONS.iter())
            .chain(asset2d::BUTTONS.iter())
            .chain(projection::BUTTONS.iter())
            .map(|b| (*b).to_owned())
            .chain((0..STUDIO_JOB_ROWS).map(|i| format!("studioJobRow{i}")))
            .chain((0..STUDIO_MODEL_ROWS).map(|i| format!("studioModelRow{i}")))
            .chain((0..STUDIO_CORR_ROWS).map(|i| format!("studioCorrRow{i}")))
            .chain((0..STUDIO_CORR_ITEMS).map(|i| format!("studioCorrItem{i}")))
            .chain((0..short::STUDIO_SHORT_PRESETS).map(|i| format!("studioShortPreset{i}")))
            .chain((0..short::STUDIO_SHORT_REC_ROWS).map(|i| format!("studioShortRecRow{i}")))
            .chain((0..short::STUDIO_SHORT_REC_ITEMS).map(|i| format!("studioShortRecItem{i}")))
            .chain((0..cards::STUDIO_CARDS_PROP_ROWS).map(|i| format!("studioCardsPropRow{i}")))
            .chain((0..cards::STUDIO_CARDS_ITEMS).map(|i| format!("studioCardsItem{i}")))
            .chain((0..asset2d::STUDIO_ASSET2D_LAYERS).flat_map(|i| {
                [
                    format!("studioAsset2dLayerRow{i}"),
                    format!("studioAsset2dLayerVis{i}"),
                    format!("studioAsset2dLayerLock{i}"),
                ]
            }));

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
                } else if let Some(i) = index("studioShortPreset") {
                    out.push(Command::StudioShort(StudioShortCommand::SelectPreset(i)));
                } else if let Some(i) = index("studioShortRecRow") {
                    out.push(Command::StudioShort(StudioShortCommand::RecSelectRow(i)));
                } else if let Some(i) = index("studioShortRecItem") {
                    out.push(Command::StudioShort(StudioShortCommand::RecSelectItem(i)));
                } else if let Some(i) = index("studioCardsPropRow") {
                    out.push(Command::StudioCards(StudioCardsCommand::SelectPropRow(i)));
                } else if let Some(i) = index("studioCardsItem") {
                    out.push(Command::StudioCards(StudioCardsCommand::SelectItem(i)));
                } else if let Some(i) = index("studioAsset2dLayerRow") {
                    out.push(Command::StudioAsset2d(StudioAsset2dCommand::SelectLayer(i)));
                } else if let Some(i) = index("studioAsset2dLayerVis") {
                    out.push(Command::StudioAsset2d(
                        StudioAsset2dCommand::ToggleLayerVisible(i),
                    ));
                } else if let Some(i) = index("studioAsset2dLayerLock") {
                    out.push(Command::StudioAsset2d(
                        StudioAsset2dCommand::ToggleLayerLock(i),
                    ));
                } else if id == "studioExportInspect" {
                    out.push(Command::StudioExportInspect(text(
                        state.get("studioExportProjectAt"),
                    )));
                } else {
                    out.push(commands::studio_command(&id));
                }
            }
        }

        let model_q = text(state.get("studioModelQueryAt"));
        if model_q != self.model_query_at {
            self.model_query_at = model_q.clone();
            out.push(Command::StudioModelsSearch(model_q));
        }
        self.export_project_at = text(state.get("studioExportProjectAt"));

        inputs::collect_inputs(document, &mut self.inputs, out);
    }

    pub(super) fn sync_inputs(&mut self, document: &mut InteractiveDocument, view: &View) {
        inputs::sync_inputs(document, &mut self.inputs, view);
    }
}
