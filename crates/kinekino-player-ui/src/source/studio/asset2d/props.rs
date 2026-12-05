//! Typed Meari prop definitions and prop builder for Studio Asset2d (`A2D`).
use super::STUDIO_ASSET2D_LAYERS;
use crate::source::{
    Prop, View,
    studio::props::{notice_class, t, tab},
};
use kinekino_core::studio::{
    Asset2dViewMode, AssetAlphaModeDto, AssetLayerKindDto, AssetMissingFramePolicyDto,
    AssetPivotPresetDto,
};
use std::collections::BTreeMap;

pub fn prop_types() -> String {
    let mut s = String::from(
        " studioAsset2dClass: string; noStudioAsset2d: boolean; noStudioAsset2dInspector: boolean; studioAsset2dTab: string; studioAsset2dInspTab: string; a2dViewOrig: boolean; a2dViewAlpha: boolean; a2dViewComp: boolean; a2dZoomText: string; a2dHandOn: boolean; a2dPanXValue: string; a2dPanYValue: string; a2dHasCanvas: boolean; a2dSrcValue: string; a2dMaskValue: string; a2dLayerUpDisabled: boolean; a2dLayerDownDisabled: boolean; a2dLayerUpTab: string; a2dLayerDownTab: string; a2dLayerEditDisabled: boolean; a2dLayerEditTab: string; a2dInspEditDisabled: boolean; a2dInspEditTab: string; a2dThresholdValue: string; a2dFeatherValue: string; a2dAlphaStraight: boolean; a2dAlphaPremul: boolean; a2dPivotCenter: boolean; a2dPivotBottom: boolean; a2dPivotCustom: boolean; a2dPivotXValue: string; a2dPivotYValue: string; a2dTrimOn: boolean; a2dGeometryText: string; a2dRecompText: string; a2dOutRgba: boolean; a2dOutMask: boolean; a2dOutManifest: boolean; a2dAckUnreviewed: boolean; a2dMissingFail: boolean; a2dMissingSkip: boolean; a2dProjIdValue: string; a2dProjDisabled: boolean; a2dProjTab: string; a2dBuildDirectDisabled: boolean; a2dBuildDirectTab: string; a2dBuildJobDisabled: boolean; a2dBuildJobTab: string; a2dNoticeClass: string; a2dNotice: string; a2dReceiptText: string; a2dCapProj: string; a2dCapBuild: string;",
    );
    for i in 0..STUDIO_ASSET2D_LAYERS {
        s.push_str(&format!(
            " noA2dLayer{i}: boolean; a2dLayerSel{i}: string; a2dLayerTab{i}: string; a2dLayerName{i}: string; a2dLayerKind{i}: string; a2dLayerVisIcon{i}: string; a2dLayerVisPressed{i}: boolean; a2dLayerLockIcon{i}: string; a2dLayerLockPressed{i}: boolean;"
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
    let a = &st.asset2d;
    let caps = &st.capabilities;
    out.insert(
        "studioAsset2dClass".into(),
        t(if active {
            "aw-workspace kk-studio-panel"
        } else {
            "aw-workspace kk-studio-panel kk-studio-off"
        }),
    );
    out.insert("noStudioAsset2d".into(), Prop::Bool(!active));
    out.insert("noStudioAsset2dInspector".into(), Prop::Bool(!insp_active));
    out.insert("studioAsset2dTab".into(), tab(active));
    out.insert("studioAsset2dInspTab".into(), tab(insp_active));

    out.insert(
        "a2dViewOrig".into(),
        Prop::Bool(a.view_mode == Asset2dViewMode::Original),
    );
    out.insert(
        "a2dViewAlpha".into(),
        Prop::Bool(a.view_mode == Asset2dViewMode::Alpha),
    );
    out.insert(
        "a2dViewComp".into(),
        Prop::Bool(a.view_mode == Asset2dViewMode::Composite),
    );
    out.insert("a2dZoomText".into(), t(&format!("{}%", a.zoom_pct)));
    out.insert("a2dHandOn".into(), Prop::Bool(a.hand_tool));
    out.insert("a2dPanXValue".into(), t(&a.pan_x_input));
    out.insert("a2dPanYValue".into(), t(&a.pan_y_input));
    out.insert(
        "a2dHasCanvas".into(),
        Prop::Bool(active && a.preview_image.is_some()),
    );
    out.insert("a2dSrcValue".into(), t(&a.source_path));
    out.insert("a2dMaskValue".into(), t(&a.mask_path));

    let up_ok = active && a.selected_layer > 0 && !a.layers.is_empty();
    let down_ok = active && a.selected_layer + 1 < a.layers.len();
    out.insert("a2dLayerUpDisabled".into(), Prop::Bool(!up_ok));
    out.insert("a2dLayerDownDisabled".into(), Prop::Bool(!down_ok));
    out.insert("a2dLayerUpTab".into(), tab(up_ok));
    out.insert("a2dLayerDownTab".into(), tab(down_ok));

    for i in 0..STUDIO_ASSET2D_LAYERS {
        let layer = a.layers.get(i);
        out.insert(format!("noA2dLayer{i}"), Prop::Bool(layer.is_none()));
        out.insert(
            format!("a2dLayerSel{i}"),
            t(if layer.is_some() && a.selected_layer == i {
                "true"
            } else {
                "false"
            }),
        );
        out.insert(format!("a2dLayerTab{i}"), tab(active && layer.is_some()));
        out.insert(
            format!("a2dLayerName{i}"),
            t(layer.map_or("", |l| l.layer_id.as_str())),
        );
        out.insert(
            format!("a2dLayerKind{i}"),
            t(match layer.map(|l| l.kind) {
                Some(AssetLayerKindDto::Foreground) => "Foreground",
                Some(AssetLayerKindDto::Background) => "Background",
                None => "",
            }),
        );
        let vis = layer.is_some_and(|l| l.visible);
        let lck = layer.is_some_and(|l| l.locked);
        out.insert(
            format!("a2dLayerVisIcon{i}"),
            t(if vis {
                "aw-icon aw-icon-eye"
            } else {
                "aw-icon aw-icon-eye-off"
            }),
        );
        out.insert(format!("a2dLayerVisPressed{i}"), Prop::Bool(vis));
        out.insert(
            format!("a2dLayerLockIcon{i}"),
            t(if lck {
                "aw-icon aw-icon-lock"
            } else {
                "aw-icon aw-icon-unlock"
            }),
        );
        out.insert(format!("a2dLayerLockPressed{i}"), Prop::Bool(lck));
    }

    let sel = a.layers.get(a.selected_layer);
    let sel_locked = sel.is_some_and(|l| l.locked);
    let edit_ok = active && sel.is_some() && !sel_locked;
    let insp_edit_ok = insp_active && sel.is_some() && !sel_locked;
    out.insert("a2dLayerEditDisabled".into(), Prop::Bool(!edit_ok));
    out.insert("a2dLayerEditTab".into(), tab(edit_ok));
    out.insert("a2dInspEditDisabled".into(), Prop::Bool(!insp_edit_ok));
    out.insert("a2dInspEditTab".into(), tab(insp_edit_ok));

    out.insert("a2dThresholdValue".into(), t(&a.threshold_input));
    out.insert("a2dFeatherValue".into(), t(&a.feather_input));
    out.insert(
        "a2dAlphaStraight".into(),
        Prop::Bool(sel.is_none_or(|l| l.alpha_mode == AssetAlphaModeDto::Straight)),
    );
    out.insert(
        "a2dAlphaPremul".into(),
        Prop::Bool(sel.is_some_and(|l| l.alpha_mode == AssetAlphaModeDto::Premultiplied)),
    );
    out.insert(
        "a2dPivotCenter".into(),
        Prop::Bool(sel.is_none_or(|l| l.pivot_preset == AssetPivotPresetDto::Center)),
    );
    out.insert(
        "a2dPivotBottom".into(),
        Prop::Bool(sel.is_some_and(|l| l.pivot_preset == AssetPivotPresetDto::Bottom)),
    );
    out.insert(
        "a2dPivotCustom".into(),
        Prop::Bool(sel.is_some_and(|l| l.pivot_preset == AssetPivotPresetDto::Custom)),
    );
    out.insert("a2dPivotXValue".into(), t(&a.pivot_x_input));
    out.insert("a2dPivotYValue".into(), t(&a.pivot_y_input));
    out.insert("a2dTrimOn".into(), Prop::Bool(sel.is_some_and(|l| l.trim)));

    let geom_text = sel
        .and_then(|l| a.layer_metrics.iter().find(|m| m.layer_id == l.layer_id))
        .map_or_else(
            || "미리보기 후 AssetGeometry 표시".into(),
            |m| {
                format!(
                    "bounds=({}, {}, {}×{}) → {}×{} · pivot=({:.1}, {:.1})px",
                    m.source_bounds.x,
                    m.source_bounds.y,
                    m.source_bounds.width,
                    m.source_bounds.height,
                    m.output_width,
                    m.output_height,
                    m.source_pivot_x_px,
                    m.source_pivot_y_px
                )
            },
        );
    out.insert("a2dGeometryText".into(), t(&geom_text));

    let recomp_text = a.recomposition.as_ref().map_or_else(
        || "A2D-12 미검증".into(),
        |r| {
            format!(
                "passed={} · max_rgb_diff={} · max_alpha_diff={} · mismatch={}px",
                r.passed, r.max_rgb_diff, r.max_alpha_diff, r.mismatched_pixel_count
            )
        },
    );
    out.insert("a2dRecompText".into(), t(&recomp_text));

    out.insert("a2dOutRgba".into(), Prop::Bool(a.outputs.rgba_png));
    out.insert("a2dOutMask".into(), Prop::Bool(a.outputs.mask_png));
    out.insert("a2dOutManifest".into(), Prop::Bool(a.outputs.manifest_json));
    out.insert(
        "a2dAckUnreviewed".into(),
        Prop::Bool(a.acknowledge_unreviewed),
    );
    out.insert(
        "a2dMissingFail".into(),
        Prop::Bool(a.missing_policy == AssetMissingFramePolicyDto::Fail),
    );
    out.insert(
        "a2dMissingSkip".into(),
        Prop::Bool(a.missing_policy == AssetMissingFramePolicyDto::SkipWithManifest),
    );
    out.insert("a2dProjIdValue".into(), t(&a.project_id_input));

    let proj_ok = active && caps.asset_projects;
    out.insert("a2dProjDisabled".into(), Prop::Bool(!proj_ok));
    out.insert("a2dProjTab".into(), tab(proj_ok));

    let build_direct_ok = insp_active && caps.asset_build_direct && a.project.is_some();
    let build_job_ok = insp_active && caps.asset_build_job && a.project.is_some();
    out.insert(
        "a2dBuildDirectDisabled".into(),
        Prop::Bool(!build_direct_ok),
    );
    out.insert("a2dBuildDirectTab".into(), tab(build_direct_ok));
    out.insert("a2dBuildJobDisabled".into(), Prop::Bool(!build_job_ok));
    out.insert("a2dBuildJobTab".into(), tab(build_job_ok));

    out.insert("a2dNoticeClass".into(), t(notice_class(a.notice_kind)));
    out.insert("a2dNotice".into(), t(&a.notice));
    let receipt_text = a.build_receipt.as_ref().map_or_else(
        || "quality_approved: false · colorimetry_verified: false".into(),
        |r| {
            format!(
                "artifact={} · files={} · quality_approved={} · colorimetry_verified={}",
                r.artifact_id,
                r.emitted_files.len(),
                r.quality_approved,
                r.colorimetry_verified
            )
        },
    );
    out.insert("a2dReceiptText".into(), t(&receipt_text));
    out.insert(
        "a2dCapProj".into(),
        t(if caps.asset_projects {
            "연결됨 (CAS)"
        } else {
            "미연결 (--asset-project-root)"
        }),
    );
    out.insert(
        "a2dCapBuild".into(),
        t(if caps.asset_build_direct {
            "직접 빌드 활성"
        } else if caps.asset_build_job {
            "작업 호스트 활성"
        } else {
            "미연결 (--asset-build-config)"
        }),
    );
}
