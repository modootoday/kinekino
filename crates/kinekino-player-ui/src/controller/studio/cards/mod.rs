//! Studio Cards (`CARD`) coordinator routing commands, file picks, and worker replies.
mod export;
mod proposals;

use super::worker::StudioReply;
use crate::controller::{Controller, Effect, Engine, StudioFilePick};
use crate::session::StudioCardsCommand;
use std::path::Path;

pub(super) fn on_open<E: Engine>(ctl: &mut Controller<E>) {
    if ctl.view.studio.cards.templates.is_empty() {
        export::load_templates(ctl);
    }
    if !ctl.view.studio.cards.loaded {
        proposals::refresh(ctl);
    }
}

pub(super) fn apply<E: Engine>(
    ctl: &mut Controller<E>,
    cmd: &StudioCardsCommand,
) -> Option<Effect> {
    match cmd {
        StudioCardsCommand::PropRefresh => proposals::refresh(ctl),
        StudioCardsCommand::SelectPropRow(idx) => proposals::select_row(ctl, *idx),
        StudioCardsCommand::SelectItem(idx) => proposals::select_item(ctl, *idx),
        StudioCardsCommand::FrontChanged(s) => ctl.view.studio.cards.front_input = s.clone(),
        StudioCardsCommand::BackChanged(s) => ctl.view.studio.cards.back_input = s.clone(),
        StudioCardsCommand::AddCard => export::add_card(ctl),
        StudioCardsCommand::DuplicateCard => export::duplicate_card(ctl),
        StudioCardsCommand::DeleteCard => export::delete_card(ctl),
        StudioCardsCommand::UndoCard => export::undo_card(ctl),
        StudioCardsCommand::SaveProposal => proposals::save_proposal(ctl),
        StudioCardsCommand::AcceptProposal => proposals::accept_proposal(ctl),
        StudioCardsCommand::ProjIdChanged(s) => ctl.view.studio.cards.project_id_input = s.clone(),
        StudioCardsCommand::InspectProject => export::inspect_project(ctl),
        StudioCardsCommand::SaveProject => export::save_project(ctl),
        StudioCardsCommand::FramePathChanged(s) => {
            ctl.view.studio.cards.frame_path_input = s.clone();
            ctl.view.studio.cards.frame_sha256.clear();
        }
        StudioCardsCommand::BrowseFrame => {
            return Some(export::browse_png(
                StudioFilePick::CardsFrameIn,
                &ctl.view.studio.cards.frame_path_input,
                "frame.png",
                false,
            ));
        }
        StudioCardsCommand::InspectFrame => export::inspect_frame(ctl),
        StudioCardsCommand::OutPathChanged(s) => {
            ctl.view.studio.cards.output_path_input = s.clone()
        }
        StudioCardsCommand::BrowseOut => {
            return Some(export::browse_png(
                StudioFilePick::CardsReviewPngOut,
                &ctl.view.studio.cards.output_path_input,
                "card_review.png",
                true,
            ));
        }
        StudioCardsCommand::ToggleReviewOnly => {
            let v = &mut ctl.view.studio.cards.review_artifact_only;
            *v = !*v;
        }
        StudioCardsCommand::ExportReviewPng => export::export_review_png(ctl),
        StudioCardsCommand::ExportBundleJob => export::export_bundle_job(ctl),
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
        StudioFilePick::CardsFrameIn => {
            ctl.view.studio.cards.frame_path_input = s;
            ctl.view.studio.cards.frame_sha256.clear();
            export::inspect_frame(ctl);
            true
        }
        StudioFilePick::CardsReviewPngOut => {
            ctl.view.studio.cards.output_path_input = s;
            true
        }
        _ => false,
    }
}

pub(super) fn handle_reply<E: Engine>(
    ctl: &mut Controller<E>,
    reply: StudioReply,
) -> Option<StudioReply> {
    match reply {
        StudioReply::CardsList(res) => {
            proposals::handle_list(ctl, res);
            None
        }
        StudioReply::CardsDetail(res) => {
            proposals::handle_detail(ctl, res);
            None
        }
        StudioReply::CardsAccepted(res) => {
            proposals::handle_accepted(ctl, res);
            None
        }
        StudioReply::CardsProject(res) => {
            export::handle_project(ctl, res);
            None
        }
        StudioReply::CardsTemplates(res) => {
            export::handle_templates(ctl, res);
            None
        }
        StudioReply::CardsPngInspected(res) => {
            export::handle_png_inspected(ctl, res);
            None
        }
        StudioReply::CardsReviewPng(res) => {
            export::handle_review_png(ctl, res);
            None
        }
        StudioReply::CardsExportJob(res) => {
            export::handle_export_job(ctl, res);
            None
        }
        other => Some(other),
    }
}
