//! Studio Projection (`PROJ`: `Create` + `Package`) view model, TSX, and props.
pub mod props;
pub mod views_create;
pub mod views_package;

use kinekino_core::studio::{
    PackageProjectionReceiptDto, PreviewProjectionReceipt, ProjectionAlphaModeDto,
    ProjectionDepthKindDto, ProjectionGeometryModeDto, ProjectionSubModeDto, ProjectionTab,
    ProjectionViewModeDto, RasterPreviewImage,
};
use std::collections::BTreeMap;

pub const STUDIO_PROJ_FILE_ROWS: usize = 6;
pub const STUDIO_PROJ_VAL_ROWS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProjectionDepthSourceKind {
    MockEstimateDepth,
    DepthPng,
    #[default]
    ManualPlaneOnly,
}

pub const BUTTONS: [&str; 32] = [
    "studioProjTabCreate",
    "studioProjTabPackage",
    "studioProjViewRgb",
    "studioProjViewDepth",
    "studioProjViewLayers",
    "studioProjViewProjection",
    "studioProjBrowseRgb",
    "studioProjBrowseMask",
    "studioProjBrowseDepthPng",
    "studioProjSourceMock",
    "studioProjSourcePng",
    "studioProjSourceManual",
    "studioProjKindRelative",
    "studioProjKindMetric",
    "studioProjInvertDepth",
    "studioProjHoleHatchToggle",
    "studioProjYawMinus",
    "studioProjYawPlus",
    "studioProjPitchMinus",
    "studioProjPitchPlus",
    "studioProjAngleReset",
    "studioProjPreviewBtn",
    "studioProjBrowseOutDir",
    "studioProjSubMode25d",
    "studioProjSubModePackage",
    "studioProjGeomPlanes",
    "studioProjGeomMesh",
    "studioProjAlphaOpaque",
    "studioProjAlphaMask",
    "studioProjAlphaBlend",
    "studioProjConfirm",
    "studioProjExportBtn",
];

#[derive(Debug, Clone, PartialEq)]
pub struct StudioProjectionView {
    pub tab: ProjectionTab,
    pub view_mode: ProjectionViewModeDto,
    pub source_rgb_path: String,
    pub source_mask_path: String,
    pub depth_source_kind: ProjectionDepthSourceKind,
    pub depth_png_path: String,
    pub depth_model: String,
    pub depth_kind: ProjectionDepthKindDto,
    pub metric_min_input: String,
    pub metric_max_input: String,
    pub invert_depth: bool,
    pub range_min_input: String,
    pub range_max_input: String,
    pub plane_count_input: String,
    pub grid_step_input: String,
    pub discontinuity_input: String,
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub yaw_input: String,
    pub pitch_input: String,
    pub show_hole_hatch: bool,
    pub output_dir: String,
    pub dir_collision: bool,
    pub sub_mode: ProjectionSubModeDto,
    pub geometry_mode: ProjectionGeometryModeDto,
    pub alpha_mode: ProjectionAlphaModeDto,
    pub opacity_input: String,
    pub confirmed: bool,
    pub preview_receipt: Option<PreviewProjectionReceipt>,
    pub package_receipt: Option<PackageProjectionReceiptDto>,
    pub preview_image: Option<RasterPreviewImage>,
    pub preview_revision: u64,
    pub notice: String,
    pub notice_kind: &'static str,
}

impl Default for StudioProjectionView {
    fn default() -> Self {
        Self {
            tab: ProjectionTab::Create,
            view_mode: ProjectionViewModeDto::Projection,
            source_rgb_path: String::new(),
            source_mask_path: String::new(),
            depth_source_kind: ProjectionDepthSourceKind::ManualPlaneOnly,
            depth_png_path: String::new(),
            depth_model: "mock/depth".into(),
            depth_kind: ProjectionDepthKindDto::Relative,
            metric_min_input: String::new(),
            metric_max_input: String::new(),
            invert_depth: false,
            range_min_input: "0.0".into(),
            range_max_input: "1.0".into(),
            plane_count_input: "4".into(),
            grid_step_input: "8".into(),
            discontinuity_input: "0.15".into(),
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            yaw_input: "0.0".into(),
            pitch_input: "0.0".into(),
            show_hole_hatch: true,
            output_dir: String::new(),
            dir_collision: false,
            sub_mode: ProjectionSubModeDto::ProjectionPackage,
            geometry_mode: ProjectionGeometryModeDto::ConstrainedDepthMesh,
            alpha_mode: ProjectionAlphaModeDto::Blend,
            opacity_input: "1.0".into(),
            confirmed: false,
            preview_receipt: None,
            package_receipt: None,
            preview_image: None,
            preview_revision: 0,
            notice: "원본 RGB PNG와 깊이 소스를 선택해 제한 각도 투영을 미리보기하고 GLB + projection.json 패키지로 내보내세요.".into(),
            notice_kind: "info",
        }
    }
}

pub fn prop_types() -> String {
    props::prop_types()
}

pub fn insert_props(
    view: &crate::source::View,
    active: bool,
    insp_active: bool,
    out: &mut BTreeMap<String, crate::source::Prop>,
) {
    props::insert_props(view, active, insp_active, out);
}

pub fn projection_workspace() -> String {
    format!(
        r#"<section id="studioProjectionPanel" className={{props.studioProjectionClass}} aria-label="3D 투영 및 패키지" aria-hidden={{props.noStudioProjection}}>
  <header className="aw-workspace-heading"><h1>AI 제작 · 2.5D/3D 투영</h1><p>상대/미터 깊이를 분리하고 홀(미관측 영역)을 보존한 제한 깊이 메시와 glTF 2.0 GLB 번들을 생성합니다.</p></header>
  <div className="aw-subtitle-tabs" role="tablist" aria-label="3D 투영 작업 탭">
    <button id="studioProjTabCreate" className="aw-subtitle-tab" role="tab" aria-selected={{props.projTabCreateSel}} data-state={{props.projTabCreateState}} disabled={{props.noStudioProjection}} tabIndex={{props.studioProjectionTab}} onClick={{() => setstudioProjTabCreateCount(p => p + 1)}}><span className="aw-icon aw-icon-cube" aria-hidden="true"></span>투영 만들기</button>
    <button id="studioProjTabPackage" className="aw-subtitle-tab" role="tab" aria-selected={{props.projTabPackageSel}} data-state={{props.projTabPackageState}} disabled={{props.noStudioProjection}} tabIndex={{props.studioProjectionTab}} onClick={{() => setstudioProjTabPackageCount(p => p + 1)}}><span className="aw-icon aw-icon-folder" aria-hidden="true"></span>패키지 확인</button>
  </div>
  <div className="kk-studio-subslot">
    {create_panel}
    {package_panel}
  </div>
  <div id="studioProjNotice" className={{props.projNoticeClass}} role="status">
    <span className="aw-icon aw-icon-info" aria-hidden="true"></span>
    <div className="aw-notice-content"><p className="aw-notice-title">{{props.projNotice}}</p></div>
  </div>
</section>"#,
        create_panel = views_create::create_panel(),
        package_panel = views_package::package_panel(),
    )
}

pub fn projection_inspector() -> String {
    views_package::projection_inspector()
}
