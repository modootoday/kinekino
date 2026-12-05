//! Typed Meari prop definitions and prop builder for Studio Projection (`PROJ`).
use super::{ProjectionDepthSourceKind, STUDIO_PROJ_FILE_ROWS, STUDIO_PROJ_VAL_ROWS};
use crate::source::{
    Prop, View,
    studio::props::{notice_class, t, tab},
};
use kinekino_core::studio::{
    ProjectionAlphaModeDto, ProjectionDepthKindDto, ProjectionGeometryModeDto,
    ProjectionSubModeDto, ProjectionTab, ProjectionViewModeDto,
};
use std::collections::BTreeMap;

pub fn prop_types() -> String {
    let mut s = String::from(
        " studioProjectionClass: string; noStudioProjection: boolean; noStudioProjectionInspector: boolean; studioProjectionTab: string; studioProjInspTab: string; projTabCreateSel: boolean; projTabPackageSel: boolean; projTabCreateState: string; projTabPackageState: string; studioProjCreateClass: string; studioProjPackageClass: string; noStudioProjCreate: boolean; noStudioProjPackage: boolean; studioProjCreateTab: string; studioProjPackageTab: string; projViewRgb: boolean; projViewDepth: boolean; projViewLayers: boolean; projViewProj: boolean; projHasCanvas: boolean; projRgbValue: string; projMaskValue: string; projDepthPngValue: string; projDepthModelValue: string; projSourceMock: boolean; projSourcePng: boolean; projSourceManual: boolean; projMockDisabled: boolean; projMockTab: string; projDepthPngDisabled: boolean; projDepthPngTab: string; projDepthModelDisabled: boolean; projDepthModelTab: string; projKindRelative: boolean; projKindMetric: boolean; projKindMetricDisabled: boolean; projKindMetricTab: string; projMetricDisabled: boolean; projMetricTab: string; projMetricMinValue: string; projMetricMaxValue: string; projUnitLabel: string; projInvertOn: boolean; projHoleHatchOn: boolean; projRangeMinValue: string; projRangeMaxValue: string; projPlaneCountValue: string; projGridStepValue: string; projDiscontinuityValue: string; projYawValue: string; projPitchValue: string; projHoleStats: string; projOutDirValue: string; projDirCollision: boolean; projSub25d: boolean; projSubPackage: boolean; projGeomPlanes: boolean; projGeomMesh: boolean; projAlphaOpaque: boolean; projAlphaMask: boolean; projAlphaBlend: boolean; projOpacityValue: string; projConfirmPressed: boolean; projExportDisabled: boolean; projExportTab: string; projMeshStats: string; projReviewText: string; projRoundtripText: string; projNoticeClass: string; projNotice: string; projCapPack: string; projCapMock: string;",
    );
    for i in 0..STUDIO_PROJ_FILE_ROWS {
        s.push_str(&format!(
            " noProjFile{i}: boolean; projFileName{i}: string; projFileRole{i}: string;"
        ));
    }
    for i in 0..STUDIO_PROJ_VAL_ROWS {
        s.push_str(&format!(
            " noProjVal{i}: boolean; projValKey{i}: string; projValStatus{i}: string; projValDetail{i}: string;"
        ));
    }
    s
}

pub fn insert_props(
    view: &View,
    active: bool,
    insp_active: bool,
    out: &mut BTreeMap<String, Prop>,
) {
    let st = &view.studio;
    let p = &st.projection;
    let caps = &st.capabilities;
    let is_create = active && p.tab == ProjectionTab::Create;
    let is_pkg = active && p.tab == ProjectionTab::Package;

    out.insert(
        "studioProjectionClass".into(),
        t(if active {
            "aw-workspace kk-studio-panel"
        } else {
            "aw-workspace kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioProjection".into(), Prop::Bool(!active));
    out.insert(
        "noStudioProjectionInspector".into(),
        Prop::Bool(!insp_active),
    );
    out.insert("studioProjectionTab".into(), tab(active));
    out.insert("studioProjInspTab".into(), tab(insp_active));

    out.insert(
        "projTabCreateSel".into(),
        Prop::Bool(p.tab == ProjectionTab::Create),
    );
    out.insert(
        "projTabPackageSel".into(),
        Prop::Bool(p.tab == ProjectionTab::Package),
    );
    out.insert(
        "projTabCreateState".into(),
        t(if p.tab == ProjectionTab::Create {
            "active"
        } else {
            "inactive"
        }),
    );
    out.insert(
        "projTabPackageState".into(),
        t(if p.tab == ProjectionTab::Package {
            "active"
        } else {
            "inactive"
        }),
    );
    out.insert(
        "studioProjCreateClass".into(),
        t(if is_create {
            "kk-studio-subpanel kk-studio-panel"
        } else {
            "kk-studio-subpanel kk-studio-panel kk-studio-off"
        }),
    );
    out.insert(
        "studioProjPackageClass".into(),
        t(if is_pkg {
            "kk-studio-subpanel kk-studio-panel"
        } else {
            "kk-studio-subpanel kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioProjCreate".into(), Prop::Bool(!is_create));
    out.insert("noStudioProjPackage".into(), Prop::Bool(!is_pkg));
    out.insert("studioProjCreateTab".into(), tab(is_create));
    out.insert("studioProjPackageTab".into(), tab(is_pkg));

    out.insert(
        "projViewRgb".into(),
        Prop::Bool(p.view_mode == ProjectionViewModeDto::Rgb),
    );
    out.insert(
        "projViewDepth".into(),
        Prop::Bool(p.view_mode == ProjectionViewModeDto::Depth),
    );
    out.insert(
        "projViewLayers".into(),
        Prop::Bool(p.view_mode == ProjectionViewModeDto::Layers),
    );
    out.insert(
        "projViewProj".into(),
        Prop::Bool(p.view_mode == ProjectionViewModeDto::Projection),
    );
    out.insert(
        "projHasCanvas".into(),
        Prop::Bool(is_create && p.preview_image.is_some()),
    );

    out.insert("projRgbValue".into(), t(&p.source_rgb_path));
    out.insert("projMaskValue".into(), t(&p.source_mask_path));
    out.insert("projDepthPngValue".into(), t(&p.depth_png_path));
    out.insert("projDepthModelValue".into(), t(&p.depth_model));

    out.insert(
        "projSourceMock".into(),
        Prop::Bool(p.depth_source_kind == ProjectionDepthSourceKind::MockEstimateDepth),
    );
    out.insert(
        "projSourcePng".into(),
        Prop::Bool(p.depth_source_kind == ProjectionDepthSourceKind::DepthPng),
    );
    out.insert(
        "projSourceManual".into(),
        Prop::Bool(p.depth_source_kind == ProjectionDepthSourceKind::ManualPlaneOnly),
    );

    let mock_ok = is_create && caps.projection_mock_depth;
    let png_ok = is_create && p.depth_source_kind == ProjectionDepthSourceKind::DepthPng;
    let model_ok = is_create && p.depth_source_kind == ProjectionDepthSourceKind::MockEstimateDepth;
    out.insert("projMockDisabled".into(), Prop::Bool(!mock_ok));
    out.insert("projMockTab".into(), tab(mock_ok));
    out.insert("projDepthPngDisabled".into(), Prop::Bool(!png_ok));
    out.insert("projDepthPngTab".into(), tab(png_ok));
    out.insert("projDepthModelDisabled".into(), Prop::Bool(!model_ok));
    out.insert("projDepthModelTab".into(), tab(model_ok));

    let is_metric = p.depth_kind == ProjectionDepthKindDto::Metric
        && p.depth_source_kind != ProjectionDepthSourceKind::ManualPlaneOnly;
    let metric_kind_ok =
        is_create && p.depth_source_kind != ProjectionDepthSourceKind::ManualPlaneOnly;
    let metric_ok =
        is_create && is_metric && p.depth_source_kind == ProjectionDepthSourceKind::DepthPng;
    out.insert("projKindRelative".into(), Prop::Bool(!is_metric));
    out.insert("projKindMetric".into(), Prop::Bool(is_metric));
    out.insert("projKindMetricDisabled".into(), Prop::Bool(!metric_kind_ok));
    out.insert("projKindMetricTab".into(), tab(metric_kind_ok));
    out.insert("projMetricDisabled".into(), Prop::Bool(!metric_ok));
    out.insert("projMetricTab".into(), tab(metric_ok));
    out.insert("projMetricMinValue".into(), t(&p.metric_min_input));
    out.insert("projMetricMaxValue".into(), t(&p.metric_max_input));
    out.insert(
        "projUnitLabel".into(),
        t(if !is_metric {
            "normalized_scene_units (단위 없음)"
        } else if p.depth_source_kind == ProjectionDepthSourceKind::MockEstimateDepth {
            "meters (추정 범위 0.5..10.0m 고정)"
        } else {
            "meters (0 < min <= max)"
        }),
    );

    out.insert("projInvertOn".into(), Prop::Bool(p.invert_depth));
    out.insert("projHoleHatchOn".into(), Prop::Bool(p.show_hole_hatch));
    out.insert("projRangeMinValue".into(), t(&p.range_min_input));
    out.insert("projRangeMaxValue".into(), t(&p.range_max_input));
    out.insert("projPlaneCountValue".into(), t(&p.plane_count_input));
    out.insert("projGridStepValue".into(), t(&p.grid_step_input));
    out.insert("projDiscontinuityValue".into(), t(&p.discontinuity_input));
    out.insert("projYawValue".into(), t(&p.yaw_input));
    out.insert("projPitchValue".into(), t(&p.pitch_input));

    let hole_stats = p.preview_receipt.as_ref().map_or_else(
        || "미리보기 전 (generated_fill: false)".into(),
        |r| {
            format!(
                "홀 {}px ({:.2}%) · 생략 삼각형 {} · generated_fill: {}",
                r.hole_pixel_count,
                r.hole_fraction * 100.0,
                r.discontinuity_triangles_omitted,
                r.generated_fill
            )
        },
    );
    out.insert("projHoleStats".into(), t(&hole_stats));

    out.insert("projOutDirValue".into(), t(&p.output_dir));
    out.insert("projDirCollision".into(), Prop::Bool(p.dir_collision));
    out.insert(
        "projSub25d".into(),
        Prop::Bool(p.sub_mode == ProjectionSubModeDto::Depth25d),
    );
    out.insert(
        "projSubPackage".into(),
        Prop::Bool(p.sub_mode == ProjectionSubModeDto::ProjectionPackage),
    );
    out.insert(
        "projGeomPlanes".into(),
        Prop::Bool(p.geometry_mode == ProjectionGeometryModeDto::LayeredPlanes),
    );
    out.insert(
        "projGeomMesh".into(),
        Prop::Bool(p.geometry_mode == ProjectionGeometryModeDto::ConstrainedDepthMesh),
    );
    out.insert(
        "projAlphaOpaque".into(),
        Prop::Bool(p.alpha_mode == ProjectionAlphaModeDto::Opaque),
    );
    out.insert(
        "projAlphaMask".into(),
        Prop::Bool(p.alpha_mode == ProjectionAlphaModeDto::Mask),
    );
    out.insert(
        "projAlphaBlend".into(),
        Prop::Bool(p.alpha_mode == ProjectionAlphaModeDto::Blend),
    );
    out.insert("projOpacityValue".into(), t(&p.opacity_input));
    out.insert("projConfirmPressed".into(), Prop::Bool(p.confirmed));

    let export_ok =
        is_pkg && caps.projection_packaging && !p.dir_collision && !p.output_dir.trim().is_empty();
    out.insert("projExportDisabled".into(), Prop::Bool(!export_ok));
    out.insert("projExportTab".into(), tab(export_ok));

    let (files, vals, mesh_stats, rev_text, rt_text) = if let Some(pkg) = &p.package_receipt {
        let fl: Vec<(String, String)> = pkg
            .emitted_files
            .iter()
            .map(|f| (f.clone(), "emitted".into()))
            .collect();
        (
            fl,
            pkg.validation_rows.clone(),
            format!(
                "V={} · T={} · planes={}",
                pkg.vertex_count, pkg.triangle_count, pkg.plane_count
            ),
            format!(
                "{} (quality_approved: {})",
                pkg.review_state, pkg.quality_approved
            ),
            pkg.external_viewer_roundtrip.clone(),
        )
    } else if let Some(prev) = &p.preview_receipt {
        let fl: Vec<(String, String)> = prev
            .bundle_files
            .iter()
            .map(|f| (f.file_name.clone(), f.role.clone()))
            .collect();
        (
            fl,
            prev.validation_rows.clone(),
            format!(
                "V={} · T={} · planes={}",
                prev.vertex_count, prev.triangle_count, prev.plane_count
            ),
            format!(
                "{} (quality_approved: {})",
                prev.review_state, prev.quality_approved
            ),
            prev.external_viewer_roundtrip.clone(),
        )
    } else {
        (
            Vec::new(),
            Vec::new(),
            "—".into(),
            "unreviewed (quality_approved: false)".into(),
            "unverified".into(),
        )
    };

    out.insert("projMeshStats".into(), t(&mesh_stats));
    out.insert("projReviewText".into(), t(&rev_text));
    out.insert("projRoundtripText".into(), t(&rt_text));

    for i in 0..STUDIO_PROJ_FILE_ROWS {
        let row = files.get(i);
        out.insert(format!("noProjFile{i}"), Prop::Bool(row.is_none()));
        out.insert(
            format!("projFileName{i}"),
            t(row.map_or("", |(n, _)| n.as_str())),
        );
        out.insert(
            format!("projFileRole{i}"),
            t(row.map_or("", |(_, r)| r.as_str())),
        );
    }
    for i in 0..STUDIO_PROJ_VAL_ROWS {
        let row = vals.get(i);
        out.insert(format!("noProjVal{i}"), Prop::Bool(row.is_none()));
        out.insert(
            format!("projValKey{i}"),
            t(row.map_or("", |v| v.key.as_str())),
        );
        out.insert(
            format!("projValStatus{i}"),
            t(row.map_or("", |v| v.status.as_str())),
        );
        out.insert(
            format!("projValDetail{i}"),
            t(row.map_or("", |v| v.detail.as_str())),
        );
    }

    out.insert("projNoticeClass".into(), t(notice_class(p.notice_kind)));
    out.insert("projNotice".into(), t(&p.notice));
    out.insert(
        "projCapPack".into(),
        t(if caps.projection_packaging {
            "지원"
        } else {
            "미연결"
        }),
    );
    out.insert(
        "projCapMock".into(),
        t(if caps.projection_mock_depth {
            "Mock 깊이 활성"
        } else {
            "미연결 (--mock-inference)"
        }),
    );
}
