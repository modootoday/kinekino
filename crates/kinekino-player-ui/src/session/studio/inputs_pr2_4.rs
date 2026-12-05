//! Controlled `<input>` DOM tracking & sync for PR 2-4 Studio workspaces (`Subject`, `Asset2d`, `Projection`).
use super::super::Command;
use super::{StudioAsset2dCommand, StudioProjectionCommand, StudioSubjectCommand};
use crate::source::View;

pub(super) const INPUT_IDS_PR2_4: [&str; 30] = [
    "studioSubjectSrcPath",
    "studioSubjectMaskOutPath",
    "studioSubjectModelInput",
    "studioSubjectPointX",
    "studioSubjectPointY",
    "studioSubjectBrushRadius",
    "studioAsset2dSrcPath",
    "studioAsset2dMaskPath",
    "studioAsset2dPanX",
    "studioAsset2dPanY",
    "studioAsset2dThreshold",
    "studioAsset2dFeather",
    "studioAsset2dPivotX",
    "studioAsset2dPivotY",
    "studioAsset2dProjIdInput",
    "studioProjRgbPath",
    "studioProjMaskPath",
    "studioProjDepthPngPath",
    "studioProjDepthModelInput",
    "studioProjMetricMin",
    "studioProjMetricMax",
    "studioProjRangeMin",
    "studioProjRangeMax",
    "studioProjPlaneCount",
    "studioProjGridStep",
    "studioProjDiscontinuity",
    "studioProjYawInput",
    "studioProjPitchInput",
    "studioProjOutDir",
    "studioProjOpacityInput",
];

pub(super) fn controlled_fields(view: &View) -> Vec<(&'static str, String)> {
    let sb = &view.studio.subject;
    let a2d = &view.studio.asset2d;
    let pr = &view.studio.projection;
    vec![
        ("studioSubjectSrcPath", sb.source_path.clone()),
        ("studioSubjectMaskOutPath", sb.output_mask_path.clone()),
        ("studioSubjectModelInput", sb.model.clone()),
        ("studioSubjectPointX", sb.point_x_input.clone()),
        ("studioSubjectPointY", sb.point_y_input.clone()),
        ("studioSubjectBrushRadius", sb.brush_radius_input.clone()),
        ("studioAsset2dSrcPath", a2d.source_path.clone()),
        ("studioAsset2dMaskPath", a2d.mask_path.clone()),
        ("studioAsset2dPanX", a2d.pan_x_input.clone()),
        ("studioAsset2dPanY", a2d.pan_y_input.clone()),
        ("studioAsset2dThreshold", a2d.threshold_input.clone()),
        ("studioAsset2dFeather", a2d.feather_input.clone()),
        ("studioAsset2dPivotX", a2d.pivot_x_input.clone()),
        ("studioAsset2dPivotY", a2d.pivot_y_input.clone()),
        ("studioAsset2dProjIdInput", a2d.project_id_input.clone()),
        ("studioProjRgbPath", pr.source_rgb_path.clone()),
        ("studioProjMaskPath", pr.source_mask_path.clone()),
        ("studioProjDepthPngPath", pr.depth_png_path.clone()),
        ("studioProjDepthModelInput", pr.depth_model.clone()),
        ("studioProjMetricMin", pr.metric_min_input.clone()),
        ("studioProjMetricMax", pr.metric_max_input.clone()),
        ("studioProjRangeMin", pr.range_min_input.clone()),
        ("studioProjRangeMax", pr.range_max_input.clone()),
        ("studioProjPlaneCount", pr.plane_count_input.clone()),
        ("studioProjGridStep", pr.grid_step_input.clone()),
        ("studioProjDiscontinuity", pr.discontinuity_input.clone()),
        ("studioProjYawInput", pr.yaw_input.clone()),
        ("studioProjPitchInput", pr.pitch_input.clone()),
        ("studioProjOutDir", pr.output_dir.clone()),
        ("studioProjOpacityInput", pr.opacity_input.clone()),
    ]
}

pub(super) fn input_command(id: &str, v: String) -> Option<Command> {
    Some(match id {
        "studioSubjectSrcPath" => Command::StudioSubject(StudioSubjectCommand::SrcPathChanged(v)),
        "studioSubjectMaskOutPath" => {
            Command::StudioSubject(StudioSubjectCommand::MaskOutChanged(v))
        }
        "studioSubjectModelInput" => Command::StudioSubject(StudioSubjectCommand::ModelChanged(v)),
        "studioSubjectPointX" => Command::StudioSubject(StudioSubjectCommand::PointXChanged(v)),
        "studioSubjectPointY" => Command::StudioSubject(StudioSubjectCommand::PointYChanged(v)),
        "studioSubjectBrushRadius" => {
            Command::StudioSubject(StudioSubjectCommand::BrushRadiusChanged(v))
        }
        "studioAsset2dSrcPath" => Command::StudioAsset2d(StudioAsset2dCommand::SrcPathChanged(v)),
        "studioAsset2dMaskPath" => Command::StudioAsset2d(StudioAsset2dCommand::MaskPathChanged(v)),
        "studioAsset2dPanX" => Command::StudioAsset2d(StudioAsset2dCommand::PanXChanged(v)),
        "studioAsset2dPanY" => Command::StudioAsset2d(StudioAsset2dCommand::PanYChanged(v)),
        "studioAsset2dThreshold" => {
            Command::StudioAsset2d(StudioAsset2dCommand::ThresholdChanged(v))
        }
        "studioAsset2dFeather" => Command::StudioAsset2d(StudioAsset2dCommand::FeatherChanged(v)),
        "studioAsset2dPivotX" => Command::StudioAsset2d(StudioAsset2dCommand::PivotXChanged(v)),
        "studioAsset2dPivotY" => Command::StudioAsset2d(StudioAsset2dCommand::PivotYChanged(v)),
        "studioAsset2dProjIdInput" => {
            Command::StudioAsset2d(StudioAsset2dCommand::ProjIdChanged(v))
        }
        "studioProjRgbPath" => {
            Command::StudioProjection(StudioProjectionCommand::RgbPathChanged(v))
        }
        "studioProjMaskPath" => {
            Command::StudioProjection(StudioProjectionCommand::MaskPathChanged(v))
        }
        "studioProjDepthPngPath" => {
            Command::StudioProjection(StudioProjectionCommand::DepthPngPathChanged(v))
        }
        "studioProjDepthModelInput" => {
            Command::StudioProjection(StudioProjectionCommand::DepthModelChanged(v))
        }
        "studioProjMetricMin" => {
            Command::StudioProjection(StudioProjectionCommand::MetricMinChanged(v))
        }
        "studioProjMetricMax" => {
            Command::StudioProjection(StudioProjectionCommand::MetricMaxChanged(v))
        }
        "studioProjRangeMin" => {
            Command::StudioProjection(StudioProjectionCommand::RangeMinChanged(v))
        }
        "studioProjRangeMax" => {
            Command::StudioProjection(StudioProjectionCommand::RangeMaxChanged(v))
        }
        "studioProjPlaneCount" => {
            Command::StudioProjection(StudioProjectionCommand::PlaneCountChanged(v))
        }
        "studioProjGridStep" => {
            Command::StudioProjection(StudioProjectionCommand::GridStepChanged(v))
        }
        "studioProjDiscontinuity" => {
            Command::StudioProjection(StudioProjectionCommand::DiscontinuityChanged(v))
        }
        "studioProjYawInput" => Command::StudioProjection(StudioProjectionCommand::YawChanged(v)),
        "studioProjPitchInput" => {
            Command::StudioProjection(StudioProjectionCommand::PitchChanged(v))
        }
        "studioProjOutDir" => Command::StudioProjection(StudioProjectionCommand::OutDirChanged(v)),
        "studioProjOpacityInput" => {
            Command::StudioProjection(StudioProjectionCommand::OpacityChanged(v))
        }
        _ => return None,
    })
}
