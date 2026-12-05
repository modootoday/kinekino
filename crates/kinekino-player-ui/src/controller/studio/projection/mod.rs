//! Studio Projection (`PROJ`) coordinator routing commands, file picks, and worker replies.
mod ops;

use super::worker::StudioReply;
use crate::controller::{Controller, Effect, Engine, StudioFilePick};
use crate::session::StudioProjectionCommand;
use crate::source::studio::ProjectionDepthSourceKind;
use kinekino_core::studio::{ProjectionDepthKindDto, ProjectionSubModeDto};
use std::path::Path;

pub(super) fn apply<E: Engine>(
    ctl: &mut Controller<E>,
    cmd: &StudioProjectionCommand,
) -> Option<Effect> {
    match cmd {
        StudioProjectionCommand::Tab(tab) => {
            ctl.view.studio.projection.tab = *tab;
        }
        StudioProjectionCommand::ViewMode(mode) => {
            ctl.view.studio.projection.view_mode = *mode;
            ops::refresh_if_ready(ctl);
        }
        StudioProjectionCommand::RgbPathChanged(s) => {
            ctl.view.studio.projection.source_rgb_path = s.clone();
        }
        StudioProjectionCommand::BrowseRgb => {
            return Some(ops::browse_path(
                StudioFilePick::ProjRgbIn,
                &ctl.view.studio.projection.source_rgb_path,
                "rgb.png",
                false,
            ));
        }
        StudioProjectionCommand::MaskPathChanged(s) => {
            ctl.view.studio.projection.source_mask_path = s.clone();
        }
        StudioProjectionCommand::BrowseMask => {
            return Some(ops::browse_path(
                StudioFilePick::ProjMaskIn,
                &ctl.view.studio.projection.source_mask_path,
                "mask.png",
                false,
            ));
        }
        StudioProjectionCommand::DepthPngPathChanged(s) => {
            ctl.view.studio.projection.depth_png_path = s.clone();
        }
        StudioProjectionCommand::BrowseDepthPng => {
            return Some(ops::browse_path(
                StudioFilePick::ProjDepthIn,
                &ctl.view.studio.projection.depth_png_path,
                "depth.png",
                false,
            ));
        }
        StudioProjectionCommand::DepthModelChanged(m) => {
            ctl.view.studio.projection.depth_model = m.clone();
        }
        StudioProjectionCommand::SelectDepthSource(kind) => {
            let p = &mut ctl.view.studio.projection;
            p.depth_source_kind = *kind;
            match (*kind, p.depth_kind) {
                (ProjectionDepthSourceKind::ManualPlaneOnly, ProjectionDepthKindDto::Metric) => {
                    p.depth_kind = ProjectionDepthKindDto::Relative;
                    p.metric_min_input.clear();
                    p.metric_max_input.clear();
                    p.notice =
                        "수동 평면(ManualPlaneOnly)은 상대 깊이(Relative)만 지원해 단위를 전환했습니다."
                            .into();
                    p.notice_kind = "info";
                }
                (ProjectionDepthSourceKind::MockEstimateDepth, ProjectionDepthKindDto::Metric) => {
                    p.metric_min_input = "0.5".into();
                    p.metric_max_input = "10.0".into();
                    p.notice =
                        "Mock 깊이 추정은 모델 추정 미터 범위(0.5..10.0m)를 사용합니다.".into();
                    p.notice_kind = "info";
                }
                _ => {}
            }
        }
        StudioProjectionCommand::SetDepthKind(kind) => {
            let p = &mut ctl.view.studio.projection;
            if *kind == ProjectionDepthKindDto::Metric
                && p.depth_source_kind == ProjectionDepthSourceKind::ManualPlaneOnly
            {
                p.depth_kind = ProjectionDepthKindDto::Relative;
                p.metric_min_input.clear();
                p.metric_max_input.clear();
                p.notice =
                    "수동 평면(ManualPlaneOnly)은 미터 깊이(Metric)를 지원하지 않습니다.".into();
                p.notice_kind = "warning";
            } else {
                p.depth_kind = *kind;
                if *kind == ProjectionDepthKindDto::Relative {
                    p.metric_min_input.clear();
                    p.metric_max_input.clear();
                } else if p.depth_source_kind == ProjectionDepthSourceKind::MockEstimateDepth {
                    p.metric_min_input = "0.5".into();
                    p.metric_max_input = "10.0".into();
                    p.notice =
                        "Mock 깊이 추정은 모델 추정 미터 범위(0.5..10.0m)를 사용합니다.".into();
                    p.notice_kind = "info";
                } else if p.metric_min_input.is_empty() && p.metric_max_input.is_empty() {
                    p.metric_min_input = "0.5".into();
                    p.metric_max_input = "10.0".into();
                }
            }
        }
        StudioProjectionCommand::MetricMinChanged(s) => {
            ctl.view.studio.projection.metric_min_input = s.clone();
        }
        StudioProjectionCommand::MetricMaxChanged(s) => {
            ctl.view.studio.projection.metric_max_input = s.clone();
        }
        StudioProjectionCommand::ToggleInvertDepth => {
            let v = &mut ctl.view.studio.projection.invert_depth;
            *v = !*v;
            ops::refresh_if_ready(ctl);
        }
        StudioProjectionCommand::RangeMinChanged(s) => {
            ctl.view.studio.projection.range_min_input = s.clone();
        }
        StudioProjectionCommand::RangeMaxChanged(s) => {
            ctl.view.studio.projection.range_max_input = s.clone();
        }
        StudioProjectionCommand::PlaneCountChanged(s) => {
            ctl.view.studio.projection.plane_count_input = s.clone();
        }
        StudioProjectionCommand::GridStepChanged(s) => {
            ctl.view.studio.projection.grid_step_input = s.clone();
        }
        StudioProjectionCommand::DiscontinuityChanged(s) => {
            ctl.view.studio.projection.discontinuity_input = s.clone();
        }
        StudioProjectionCommand::YawChanged(s) => {
            let p = &mut ctl.view.studio.projection;
            p.yaw_input = s.clone();
            if let Ok(v) = s.trim().parse::<f64>()
                && v.is_finite()
            {
                p.yaw_deg = v.clamp(-30.0, 30.0);
                ops::refresh_if_ready(ctl);
            }
        }
        StudioProjectionCommand::PitchChanged(s) => {
            let p = &mut ctl.view.studio.projection;
            p.pitch_input = s.clone();
            if let Ok(v) = s.trim().parse::<f64>()
                && v.is_finite()
            {
                p.pitch_deg = v.clamp(-20.0, 20.0);
                ops::refresh_if_ready(ctl);
            }
        }
        StudioProjectionCommand::NudgeAngle { dyaw, dpitch } => {
            let p = &mut ctl.view.studio.projection;
            p.yaw_deg = (p.yaw_deg + dyaw).clamp(-30.0, 30.0);
            p.pitch_deg = (p.pitch_deg + dpitch).clamp(-20.0, 20.0);
            p.yaw_input = format!("{:.1}", p.yaw_deg);
            p.pitch_input = format!("{:.1}", p.pitch_deg);
            ops::refresh_if_ready(ctl);
        }
        StudioProjectionCommand::ResetAngle => {
            let p = &mut ctl.view.studio.projection;
            p.yaw_deg = 0.0;
            p.pitch_deg = 0.0;
            p.yaw_input = "0.0".into();
            p.pitch_input = "0.0".into();
            ops::refresh_if_ready(ctl);
        }
        StudioProjectionCommand::ToggleHoleHatch => {
            let v = &mut ctl.view.studio.projection.show_hole_hatch;
            *v = !*v;
            ops::refresh_if_ready(ctl);
        }
        StudioProjectionCommand::PreviewRefresh => ops::preview_projection(ctl),
        StudioProjectionCommand::OutDirChanged(s) => ops::set_out_dir(ctl, s.clone()),
        StudioProjectionCommand::BrowseOutDir => {
            return Some(ops::browse_path(
                StudioFilePick::ProjOutDir,
                &ctl.view.studio.projection.output_dir,
                "projection_bundle",
                false,
            ));
        }
        StudioProjectionCommand::SetSubMode(mode) => {
            if *mode != ProjectionSubModeDto::Full3dResearch {
                ctl.view.studio.projection.sub_mode = *mode;
            }
        }
        StudioProjectionCommand::SetGeometryMode(mode) => {
            ctl.view.studio.projection.geometry_mode = *mode;
        }
        StudioProjectionCommand::SetAlphaMode(mode) => {
            ctl.view.studio.projection.alpha_mode = *mode;
        }
        StudioProjectionCommand::OpacityChanged(s) => {
            ctl.view.studio.projection.opacity_input = s.clone();
        }
        StudioProjectionCommand::ToggleConfirmed => {
            let v = &mut ctl.view.studio.projection.confirmed;
            *v = !*v;
        }
        StudioProjectionCommand::ExportPackage => ops::export_package(ctl),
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
        StudioFilePick::ProjRgbIn => {
            ctl.view.studio.projection.source_rgb_path = s;
            ops::refresh_if_ready(ctl);
            true
        }
        StudioFilePick::ProjMaskIn => {
            ctl.view.studio.projection.source_mask_path = s;
            ops::refresh_if_ready(ctl);
            true
        }
        StudioFilePick::ProjDepthIn => {
            ctl.view.studio.projection.depth_png_path = s;
            ops::refresh_if_ready(ctl);
            true
        }
        StudioFilePick::ProjOutDir => {
            ops::set_out_dir(ctl, s);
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
        StudioReply::ProjPreviewed(res) => {
            ops::handle_previewed(ctl, res);
            None
        }
        StudioReply::ProjPackaged(res) => {
            ops::handle_packaged(ctl, res);
            None
        }
        other => Some(other),
    }
}
