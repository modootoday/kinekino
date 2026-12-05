//! Studio Short (`CLIP`) coordinator routing commands and worker replies.
mod batch;
mod manual;
mod recommend;

use super::worker::StudioReply;
use crate::controller::{Controller, Engine};
use crate::session::StudioShortCommand;
use kinekino_core::studio::ShortTab;

pub(super) fn on_open<E: Engine>(ctl: &mut Controller<E>) {
    if !ctl.view.studio.short.presets_loaded {
        manual::load_presets(ctl);
    }
    if ctl.view.studio.short.tab == ShortTab::Recommend && !ctl.view.studio.short.recommend.loaded {
        recommend::refresh(ctl);
    }
}

pub(super) fn apply<E: Engine>(ctl: &mut Controller<E>, cmd: &StudioShortCommand) {
    match cmd {
        StudioShortCommand::Tab(tab) => {
            ctl.view.studio.short.tab = *tab;
            on_open(ctl);
        }
        StudioShortCommand::ProjIdChanged(s) => {
            ctl.view.studio.short.manual.project_id_input = s.clone();
        }
        StudioShortCommand::InspectProject => manual::inspect_project(ctl),
        StudioShortCommand::SaveProject => manual::save_project(ctl),
        StudioShortCommand::StartChanged(s) => {
            ctl.view.studio.short.manual.start_input = s.clone();
        }
        StudioShortCommand::EndChanged(s) => ctl.view.studio.short.manual.end_input = s.clone(),
        StudioShortCommand::CropXChanged(s) => {
            ctl.view.studio.short.manual.crop_x_input = s.clone()
        }
        StudioShortCommand::CropYChanged(s) => {
            ctl.view.studio.short.manual.crop_y_input = s.clone()
        }
        StudioShortCommand::CropWChanged(s) => {
            ctl.view.studio.short.manual.crop_w_input = s.clone()
        }
        StudioShortCommand::CropHChanged(s) => {
            ctl.view.studio.short.manual.crop_h_input = s.clone()
        }
        StudioShortCommand::SelectPreset(idx) => manual::select_preset(ctl, *idx),
        StudioShortCommand::ToggleReviewOnly => {
            let v = &mut ctl.view.studio.short.manual.render_review_only;
            *v = !*v;
        }
        StudioShortCommand::RenderShort => manual::render_short(ctl),
        StudioShortCommand::RecRefresh => recommend::refresh(ctl),
        StudioShortCommand::RecSelectRow(idx) => recommend::select_row(ctl, *idx),
        StudioShortCommand::RecSelectItem(idx) => recommend::select_item(ctl, *idx),
        StudioShortCommand::RecTitleChanged(s) => {
            ctl.view.studio.short.recommend.title_input = s.clone();
        }
        StudioShortCommand::RecSaveDraft => recommend::save_draft(ctl),
        StudioShortCommand::RecAccept => recommend::accept(ctl),
        StudioShortCommand::RecApplyToManual => recommend::apply_to_manual(ctl),
        StudioShortCommand::BatchIdChanged(s) => {
            ctl.view.studio.short.batch.batch_id_input = s.clone();
        }
        StudioShortCommand::BatchInspect => batch::inspect(ctl),
        StudioShortCommand::BatchMutate(action) => batch::mutate(ctl, *action),
    }
}

pub(super) fn handle_reply<E: Engine>(
    ctl: &mut Controller<E>,
    reply: StudioReply,
) -> Option<StudioReply> {
    match reply {
        StudioReply::ShortPresets(res) => {
            manual::handle_presets(ctl, res);
            None
        }
        StudioReply::ShortClipProject(res) => {
            manual::handle_project(ctl, res);
            None
        }
        StudioReply::ShortRendered(res) => {
            manual::handle_rendered(ctl, res);
            None
        }
        StudioReply::ShortRecList(res) => {
            recommend::handle_list(ctl, res);
            None
        }
        StudioReply::ShortRecDetail(res) => {
            recommend::handle_detail(ctl, res);
            None
        }
        StudioReply::ShortRecAccepted(res) => {
            recommend::handle_accepted(ctl, res);
            None
        }
        StudioReply::ShortBatch(res) => {
            batch::handle_snapshot(ctl, res);
            None
        }
        other => Some(other),
    }
}
