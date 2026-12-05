//! Studio Asset2d (`A2D`) coordinator routing commands, file picks, and worker replies.
mod layers;
mod ops;

use super::worker::StudioReply;
use crate::controller::{Controller, Effect, Engine, StudioFilePick};
use crate::session::StudioAsset2dCommand;
use std::path::Path;

pub(super) fn apply<E: Engine>(
    ctl: &mut Controller<E>,
    cmd: &StudioAsset2dCommand,
) -> Option<Effect> {
    match cmd {
        StudioAsset2dCommand::ViewMode(mode) => {
            ctl.view.studio.asset2d.view_mode = *mode;
            ops::refresh_if_ready(ctl);
        }
        StudioAsset2dCommand::SrcPathChanged(p) => {
            ctl.view.studio.asset2d.source_path = p.clone();
        }
        StudioAsset2dCommand::BrowseSrc => {
            return Some(ops::browse_png(
                StudioFilePick::Asset2dSourceIn,
                &ctl.view.studio.asset2d.source_path,
                "source.png",
            ));
        }
        StudioAsset2dCommand::MaskPathChanged(p) => {
            ctl.view.studio.asset2d.mask_path = p.clone();
        }
        StudioAsset2dCommand::BrowseMask => {
            return Some(ops::browse_png(
                StudioFilePick::Asset2dMaskIn,
                &ctl.view.studio.asset2d.mask_path,
                "mask.png",
            ));
        }
        StudioAsset2dCommand::PreviewRefresh => ops::preview_asset2d(ctl),
        StudioAsset2dCommand::ZoomIn => {
            let a = &mut ctl.view.studio.asset2d;
            a.zoom_pct = (a.zoom_pct + 25).min(400);
            a.preview_revision += 1;
        }
        StudioAsset2dCommand::ZoomOut => {
            let a = &mut ctl.view.studio.asset2d;
            a.zoom_pct = a.zoom_pct.saturating_sub(25).max(25);
            a.preview_revision += 1;
        }
        StudioAsset2dCommand::ZoomReset => {
            let a = &mut ctl.view.studio.asset2d;
            a.zoom_pct = 100;
            a.pan_x = 0;
            a.pan_y = 0;
            a.pan_x_input = "0".into();
            a.pan_y_input = "0".into();
            a.preview_revision += 1;
        }
        StudioAsset2dCommand::ToggleHandTool => {
            ctl.view.studio.asset2d.hand_tool = !ctl.view.studio.asset2d.hand_tool;
        }
        StudioAsset2dCommand::PanXChanged(s) => {
            let a = &mut ctl.view.studio.asset2d;
            a.pan_x_input = s.clone();
            if let Ok(v) = s.trim().parse::<i32>() {
                a.pan_x = v.clamp(-2048, 2048);
                a.preview_revision += 1;
            }
        }
        StudioAsset2dCommand::PanYChanged(s) => {
            let a = &mut ctl.view.studio.asset2d;
            a.pan_y_input = s.clone();
            if let Ok(v) = s.trim().parse::<i32>() {
                a.pan_y = v.clamp(-2048, 2048);
                a.preview_revision += 1;
            }
        }
        StudioAsset2dCommand::PanBy { dx, dy } => {
            let a = &mut ctl.view.studio.asset2d;
            a.pan_x = (a.pan_x + dx).clamp(-2048, 2048);
            a.pan_y = (a.pan_y + dy).clamp(-2048, 2048);
            a.pan_x_input = a.pan_x.to_string();
            a.pan_y_input = a.pan_y.to_string();
            a.preview_revision += 1;
        }
        StudioAsset2dCommand::SelectLayer(idx) => layers::select(ctl, *idx),
        StudioAsset2dCommand::ToggleLayerVisible(idx) => layers::toggle_visible(ctl, *idx),
        StudioAsset2dCommand::ToggleLayerLock(idx) => layers::toggle_lock(ctl, *idx),
        StudioAsset2dCommand::MoveLayerUp => layers::move_layer(ctl, true),
        StudioAsset2dCommand::MoveLayerDown => layers::move_layer(ctl, false),
        StudioAsset2dCommand::ThresholdChanged(s) => layers::set_threshold(ctl, s),
        StudioAsset2dCommand::FeatherChanged(s) => layers::set_feather(ctl, s),
        StudioAsset2dCommand::SetAlphaMode(mode) => layers::set_alpha_mode(ctl, *mode),
        StudioAsset2dCommand::SetPivotPreset(preset) => layers::set_pivot_preset(ctl, *preset),
        StudioAsset2dCommand::PivotXChanged(s) => layers::set_pivot_x(ctl, s),
        StudioAsset2dCommand::PivotYChanged(s) => layers::set_pivot_y(ctl, s),
        StudioAsset2dCommand::ToggleTrim => layers::toggle_trim(ctl),
        StudioAsset2dCommand::ToggleOutputRgba => {
            let v = &mut ctl.view.studio.asset2d.outputs.rgba_png;
            *v = !*v;
        }
        StudioAsset2dCommand::ToggleOutputMask => {
            let v = &mut ctl.view.studio.asset2d.outputs.mask_png;
            *v = !*v;
        }
        StudioAsset2dCommand::ToggleOutputManifest => {
            let v = &mut ctl.view.studio.asset2d.outputs.manifest_json;
            *v = !*v;
        }
        StudioAsset2dCommand::ToggleAckUnreviewed => {
            let v = &mut ctl.view.studio.asset2d.acknowledge_unreviewed;
            *v = !*v;
        }
        StudioAsset2dCommand::SetMissingPolicy(p) => {
            ctl.view.studio.asset2d.missing_policy = *p;
        }
        StudioAsset2dCommand::ProjIdChanged(s) => {
            ctl.view.studio.asset2d.project_id_input = s.clone();
        }
        StudioAsset2dCommand::InspectProject => ops::inspect_project(ctl),
        StudioAsset2dCommand::SaveProject => ops::save_project(ctl),
        StudioAsset2dCommand::BuildDirect => ops::build_assets(ctl, false),
        StudioAsset2dCommand::BuildJob => ops::build_assets(ctl, true),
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
        StudioFilePick::Asset2dSourceIn => {
            ctl.view.studio.asset2d.source_path = s;
            ops::refresh_if_ready(ctl);
            true
        }
        StudioFilePick::Asset2dMaskIn => {
            ctl.view.studio.asset2d.mask_path = s;
            ops::refresh_if_ready(ctl);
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
        StudioReply::Asset2dPreviewed(res) => {
            ops::handle_previewed(ctl, res);
            None
        }
        StudioReply::AssetProject(res) => {
            ops::handle_project(ctl, res);
            None
        }
        StudioReply::AssetBuiltDirect(res) => {
            ops::handle_built_direct(ctl, res);
            None
        }
        StudioReply::AssetBuiltJob(res) => {
            ops::handle_built_job(ctl, res);
            None
        }
        other => Some(other),
    }
}
