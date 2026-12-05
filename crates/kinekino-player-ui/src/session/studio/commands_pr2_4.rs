//! PR 2-4 Studio command enums (`Subject`, `Asset2d`, `Projection`) and button routing.
use super::super::Command;
use crate::source::studio::{ProjectionDepthSourceKind, SubjectUiTool};
use kinekino_core::studio::{
    Asset2dViewMode, AssetAlphaModeDto, AssetMissingFramePolicyDto, AssetPivotPresetDto,
    ProjectionAlphaModeDto, ProjectionDepthKindDto, ProjectionGeometryModeDto,
    ProjectionSubModeDto, ProjectionTab, ProjectionViewModeDto, SubjectViewMode,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudioSubjectCommand {
    SelectTool(SubjectUiTool),
    ViewMode(SubjectViewMode),
    ToggleOutline,
    SrcPathChanged(String),
    BrowseSrc,
    InspectSrc,
    CaptureCurrentFrame,
    MaskOutChanged(String),
    BrowseMaskOut,
    ModelChanged(String),
    ToggleConfirmed,
    PointXChanged(String),
    PointYChanged(String),
    BrushRadiusChanged(String),
    AddPointAtInputs,
    CanvasClick { x: i32, y: i32 },
    CanvasStrokeMove { x: i32, y: i32 },
    CanvasStrokeEnd,
    PanBy { dx: i32, dy: i32 },
    ZoomDelta(i32),
    ZoomReset,
    UndoStroke,
    ClearStrokes,
    RecomputePreview,
    SaveRefinedMask,
    RunSegment,
    CancelSegment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudioAsset2dCommand {
    ViewMode(Asset2dViewMode),
    SrcPathChanged(String),
    BrowseSrc,
    MaskPathChanged(String),
    BrowseMask,
    PreviewRefresh,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleHandTool,
    PanXChanged(String),
    PanYChanged(String),
    PanBy { dx: i32, dy: i32 },
    SelectLayer(usize),
    ToggleLayerVisible(usize),
    ToggleLayerLock(usize),
    MoveLayerUp,
    MoveLayerDown,
    ThresholdChanged(String),
    FeatherChanged(String),
    SetAlphaMode(AssetAlphaModeDto),
    SetPivotPreset(AssetPivotPresetDto),
    PivotXChanged(String),
    PivotYChanged(String),
    ToggleTrim,
    ToggleOutputRgba,
    ToggleOutputMask,
    ToggleOutputManifest,
    ToggleAckUnreviewed,
    SetMissingPolicy(AssetMissingFramePolicyDto),
    ProjIdChanged(String),
    InspectProject,
    SaveProject,
    BuildDirect,
    BuildJob,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StudioProjectionCommand {
    Tab(ProjectionTab),
    ViewMode(ProjectionViewModeDto),
    RgbPathChanged(String),
    BrowseRgb,
    MaskPathChanged(String),
    BrowseMask,
    DepthPngPathChanged(String),
    BrowseDepthPng,
    DepthModelChanged(String),
    SelectDepthSource(ProjectionDepthSourceKind),
    SetDepthKind(ProjectionDepthKindDto),
    MetricMinChanged(String),
    MetricMaxChanged(String),
    ToggleInvertDepth,
    RangeMinChanged(String),
    RangeMaxChanged(String),
    PlaneCountChanged(String),
    GridStepChanged(String),
    DiscontinuityChanged(String),
    YawChanged(String),
    PitchChanged(String),
    NudgeAngle { dyaw: f64, dpitch: f64 },
    ResetAngle,
    ToggleHoleHatch,
    PreviewRefresh,
    OutDirChanged(String),
    BrowseOutDir,
    SetSubMode(ProjectionSubModeDto),
    SetGeometryMode(ProjectionGeometryModeDto),
    SetAlphaMode(ProjectionAlphaModeDto),
    OpacityChanged(String),
    ToggleConfirmed,
    ExportPackage,
}

pub(super) fn studio_pr2_4_command(button: &str) -> Option<Command> {
    Some(match button {
        "studioSubjectViewOriginal" => {
            Command::StudioSubject(StudioSubjectCommand::ViewMode(SubjectViewMode::Original))
        }
        "studioSubjectViewMask" => {
            Command::StudioSubject(StudioSubjectCommand::ViewMode(SubjectViewMode::Mask))
        }
        "studioSubjectViewComposite" => {
            Command::StudioSubject(StudioSubjectCommand::ViewMode(SubjectViewMode::Composite))
        }
        "studioSubjectOutlineToggle" => Command::StudioSubject(StudioSubjectCommand::ToggleOutline),
        "studioSubjectRecompute" => Command::StudioSubject(StudioSubjectCommand::RecomputePreview),
        "studioSubjectToolPointer" => {
            Command::StudioSubject(StudioSubjectCommand::SelectTool(SubjectUiTool::Pointer))
        }
        "studioSubjectToolInclude" => Command::StudioSubject(StudioSubjectCommand::SelectTool(
            SubjectUiTool::IncludePoint,
        )),
        "studioSubjectToolExclude" => Command::StudioSubject(StudioSubjectCommand::SelectTool(
            SubjectUiTool::ExcludePoint,
        )),
        "studioSubjectToolBrushAdd" => {
            Command::StudioSubject(StudioSubjectCommand::SelectTool(SubjectUiTool::BrushAdd))
        }
        "studioSubjectToolEraser" => {
            Command::StudioSubject(StudioSubjectCommand::SelectTool(SubjectUiTool::Eraser))
        }
        "studioSubjectToolPan" => {
            Command::StudioSubject(StudioSubjectCommand::SelectTool(SubjectUiTool::Pan))
        }
        "studioSubjectToolZoom" => {
            Command::StudioSubject(StudioSubjectCommand::SelectTool(SubjectUiTool::Zoom))
        }
        "studioSubjectZoomReset" => Command::StudioSubject(StudioSubjectCommand::ZoomReset),
        "studioSubjectBrowseSrc" => Command::StudioSubject(StudioSubjectCommand::BrowseSrc),
        "studioSubjectInspectSrc" => Command::StudioSubject(StudioSubjectCommand::InspectSrc),
        "studioSubjectCaptureCurrent" => {
            Command::StudioSubject(StudioSubjectCommand::CaptureCurrentFrame)
        }
        "studioSubjectBrowseMaskOut" => Command::StudioSubject(StudioSubjectCommand::BrowseMaskOut),
        "studioSubjectAddPoint" => Command::StudioSubject(StudioSubjectCommand::AddPointAtInputs),
        "studioSubjectUndo" => Command::StudioSubject(StudioSubjectCommand::UndoStroke),
        "studioSubjectClearStrokes" => Command::StudioSubject(StudioSubjectCommand::ClearStrokes),
        "studioSubjectConfirm" => Command::StudioSubject(StudioSubjectCommand::ToggleConfirmed),
        "studioSubjectSaveMask" => Command::StudioSubject(StudioSubjectCommand::SaveRefinedMask),
        "studioSubjectRun" => Command::StudioSubject(StudioSubjectCommand::RunSegment),
        "studioSubjectCancel" => Command::StudioSubject(StudioSubjectCommand::CancelSegment),
        "studioAsset2dViewOriginal" => {
            Command::StudioAsset2d(StudioAsset2dCommand::ViewMode(Asset2dViewMode::Original))
        }
        "studioAsset2dViewAlpha" => {
            Command::StudioAsset2d(StudioAsset2dCommand::ViewMode(Asset2dViewMode::Alpha))
        }
        "studioAsset2dViewComposite" => {
            Command::StudioAsset2d(StudioAsset2dCommand::ViewMode(Asset2dViewMode::Composite))
        }
        "studioAsset2dZoomOut" => Command::StudioAsset2d(StudioAsset2dCommand::ZoomOut),
        "studioAsset2dZoomReset" => Command::StudioAsset2d(StudioAsset2dCommand::ZoomReset),
        "studioAsset2dZoomIn" => Command::StudioAsset2d(StudioAsset2dCommand::ZoomIn),
        "studioAsset2dToolHand" => Command::StudioAsset2d(StudioAsset2dCommand::ToggleHandTool),
        "studioAsset2dBrowseSrc" => Command::StudioAsset2d(StudioAsset2dCommand::BrowseSrc),
        "studioAsset2dBrowseMask" => Command::StudioAsset2d(StudioAsset2dCommand::BrowseMask),
        "studioAsset2dPreviewBtn" => Command::StudioAsset2d(StudioAsset2dCommand::PreviewRefresh),
        "studioAsset2dLayerUp" => Command::StudioAsset2d(StudioAsset2dCommand::MoveLayerUp),
        "studioAsset2dLayerDown" => Command::StudioAsset2d(StudioAsset2dCommand::MoveLayerDown),
        "studioAsset2dAlphaStraight" => Command::StudioAsset2d(StudioAsset2dCommand::SetAlphaMode(
            AssetAlphaModeDto::Straight,
        )),
        "studioAsset2dAlphaPremultiplied" => Command::StudioAsset2d(
            StudioAsset2dCommand::SetAlphaMode(AssetAlphaModeDto::Premultiplied),
        ),
        "studioAsset2dPivotCenter" => Command::StudioAsset2d(StudioAsset2dCommand::SetPivotPreset(
            AssetPivotPresetDto::Center,
        )),
        "studioAsset2dPivotBottom" => Command::StudioAsset2d(StudioAsset2dCommand::SetPivotPreset(
            AssetPivotPresetDto::Bottom,
        )),
        "studioAsset2dPivotCustom" => Command::StudioAsset2d(StudioAsset2dCommand::SetPivotPreset(
            AssetPivotPresetDto::Custom,
        )),
        "studioAsset2dTrimToggle" => Command::StudioAsset2d(StudioAsset2dCommand::ToggleTrim),
        "studioAsset2dOutRgba" => Command::StudioAsset2d(StudioAsset2dCommand::ToggleOutputRgba),
        "studioAsset2dOutMask" => Command::StudioAsset2d(StudioAsset2dCommand::ToggleOutputMask),
        "studioAsset2dOutManifest" => {
            Command::StudioAsset2d(StudioAsset2dCommand::ToggleOutputManifest)
        }
        "studioAsset2dAckUnreviewed" => {
            Command::StudioAsset2d(StudioAsset2dCommand::ToggleAckUnreviewed)
        }
        "studioAsset2dMissingFail" => Command::StudioAsset2d(
            StudioAsset2dCommand::SetMissingPolicy(AssetMissingFramePolicyDto::Fail),
        ),
        "studioAsset2dMissingSkip" => Command::StudioAsset2d(
            StudioAsset2dCommand::SetMissingPolicy(AssetMissingFramePolicyDto::SkipWithManifest),
        ),
        "studioAsset2dProjInspect" => Command::StudioAsset2d(StudioAsset2dCommand::InspectProject),
        "studioAsset2dProjSave" => Command::StudioAsset2d(StudioAsset2dCommand::SaveProject),
        "studioAsset2dBuildDirect" => Command::StudioAsset2d(StudioAsset2dCommand::BuildDirect),
        "studioAsset2dBuildJob" => Command::StudioAsset2d(StudioAsset2dCommand::BuildJob),
        "studioProjTabCreate" => {
            Command::StudioProjection(StudioProjectionCommand::Tab(ProjectionTab::Create))
        }
        "studioProjTabPackage" => {
            Command::StudioProjection(StudioProjectionCommand::Tab(ProjectionTab::Package))
        }
        "studioProjViewRgb" => Command::StudioProjection(StudioProjectionCommand::ViewMode(
            ProjectionViewModeDto::Rgb,
        )),
        "studioProjViewDepth" => Command::StudioProjection(StudioProjectionCommand::ViewMode(
            ProjectionViewModeDto::Depth,
        )),
        "studioProjViewLayers" => Command::StudioProjection(StudioProjectionCommand::ViewMode(
            ProjectionViewModeDto::Layers,
        )),
        "studioProjViewProjection" => Command::StudioProjection(StudioProjectionCommand::ViewMode(
            ProjectionViewModeDto::Projection,
        )),
        "studioProjBrowseRgb" => Command::StudioProjection(StudioProjectionCommand::BrowseRgb),
        "studioProjBrowseMask" => Command::StudioProjection(StudioProjectionCommand::BrowseMask),
        "studioProjBrowseDepthPng" => {
            Command::StudioProjection(StudioProjectionCommand::BrowseDepthPng)
        }
        "studioProjSourceMock" => {
            Command::StudioProjection(StudioProjectionCommand::SelectDepthSource(
                ProjectionDepthSourceKind::MockEstimateDepth,
            ))
        }
        "studioProjSourcePng" => Command::StudioProjection(
            StudioProjectionCommand::SelectDepthSource(ProjectionDepthSourceKind::DepthPng),
        ),
        "studioProjSourceManual" => Command::StudioProjection(
            StudioProjectionCommand::SelectDepthSource(ProjectionDepthSourceKind::ManualPlaneOnly),
        ),
        "studioProjKindRelative" => Command::StudioProjection(
            StudioProjectionCommand::SetDepthKind(ProjectionDepthKindDto::Relative),
        ),
        "studioProjKindMetric" => Command::StudioProjection(StudioProjectionCommand::SetDepthKind(
            ProjectionDepthKindDto::Metric,
        )),
        "studioProjInvertDepth" => {
            Command::StudioProjection(StudioProjectionCommand::ToggleInvertDepth)
        }
        "studioProjHoleHatchToggle" => {
            Command::StudioProjection(StudioProjectionCommand::ToggleHoleHatch)
        }
        "studioProjYawMinus" => Command::StudioProjection(StudioProjectionCommand::NudgeAngle {
            dyaw: -5.0,
            dpitch: 0.0,
        }),
        "studioProjYawPlus" => Command::StudioProjection(StudioProjectionCommand::NudgeAngle {
            dyaw: 5.0,
            dpitch: 0.0,
        }),
        "studioProjPitchMinus" => Command::StudioProjection(StudioProjectionCommand::NudgeAngle {
            dyaw: 0.0,
            dpitch: -5.0,
        }),
        "studioProjPitchPlus" => Command::StudioProjection(StudioProjectionCommand::NudgeAngle {
            dyaw: 0.0,
            dpitch: 5.0,
        }),
        "studioProjAngleReset" => Command::StudioProjection(StudioProjectionCommand::ResetAngle),
        "studioProjPreviewBtn" => {
            Command::StudioProjection(StudioProjectionCommand::PreviewRefresh)
        }
        "studioProjBrowseOutDir" => {
            Command::StudioProjection(StudioProjectionCommand::BrowseOutDir)
        }
        "studioProjSubMode25d" => Command::StudioProjection(StudioProjectionCommand::SetSubMode(
            ProjectionSubModeDto::Depth25d,
        )),
        "studioProjSubModePackage" => Command::StudioProjection(
            StudioProjectionCommand::SetSubMode(ProjectionSubModeDto::ProjectionPackage),
        ),
        "studioProjGeomPlanes" => Command::StudioProjection(
            StudioProjectionCommand::SetGeometryMode(ProjectionGeometryModeDto::LayeredPlanes),
        ),
        "studioProjGeomMesh" => {
            Command::StudioProjection(StudioProjectionCommand::SetGeometryMode(
                ProjectionGeometryModeDto::ConstrainedDepthMesh,
            ))
        }
        "studioProjAlphaOpaque" => Command::StudioProjection(
            StudioProjectionCommand::SetAlphaMode(ProjectionAlphaModeDto::Opaque),
        ),
        "studioProjAlphaMask" => Command::StudioProjection(StudioProjectionCommand::SetAlphaMode(
            ProjectionAlphaModeDto::Mask,
        )),
        "studioProjAlphaBlend" => Command::StudioProjection(StudioProjectionCommand::SetAlphaMode(
            ProjectionAlphaModeDto::Blend,
        )),
        "studioProjConfirm" => Command::StudioProjection(StudioProjectionCommand::ToggleConfirmed),
        "studioProjExportBtn" => Command::StudioProjection(StudioProjectionCommand::ExportPackage),
        _ => return None,
    })
}
