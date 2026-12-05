//! PR 2-4 RED->GREEN tests for `Projection` (`PROJ`: `Create` + `Package`) workspace.
use super::fixtures::{
    assert_panel_no_overflow, dom_text_by_id, has_display_none_ancestor, is_disabled,
    set_doc_viewport, settle_all, tabindex,
};
use crate::fake_port::{FakeStudioPort, FakeStudioState};
use crate::support::FakeEngine;
use blitz_dom::node::{ImageData, SpecialElementData};
use kinekino_core::studio::{
    ProjectionDepthKindDto, ProjectionTab, ProjectionViewModeDto, StudioWorkspace,
};
use kinekino_player_ui::{
    Command, Controller, ProjectionDepthSourceKind, STUDIO_PROJECTION_CANVAS_ID, Session,
    StudioPreviewTexture, StudioProjectionCommand, activate, meari_props,
};
use meari_native::application::Renderer;
use std::sync::{Arc, Mutex};

#[test]
fn projection_create_and_package_enforce_relative_units_angle_clamp_research_gate_and_export() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    {
        let mut st = state.lock().unwrap();
        st.caps.projection_packaging = true;
        st.caps.projection_mock_depth = true;
    }
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Projection));

    let dir = std::env::temp_dir().join(format!("kk-proj-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rgb_png = dir.join("rgb.png");
    std::fs::write(&rgb_png, b"rgb").unwrap();
    let out_dir = dir.join("pkg-out");

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    // 1. Zero mockup fake strings, Relative units explicit, meter bounds disabled, research gate disabled.
    let create_text = dom_text_by_id(&doc, "#studioProjCreatePanel");
    let pkg_text = dom_text_by_id(&doc, "#studioProjPackagePanel");
    let insp_text = dom_text_by_id(&doc, "#studioProjectionInspector");
    for fake in ["scene.gltf", "2의 거듭제곱", "자동으로 늘립니다"] {
        assert!(
            !create_text.contains(fake) && !pkg_text.contains(fake) && !insp_text.contains(fake),
            "Projection must not contain mockup placeholder {fake}"
        );
    }
    assert!(insp_text.contains("normalized_scene_units"));
    assert!(is_disabled(&doc, "#studioProjMetricMin"));
    assert!(is_disabled(&doc, "#studioProjMetricMax"));
    assert!(is_disabled(&doc, "#studioProjFull3dDisabled"));
    assert!(is_disabled(&doc, "#studioProjRiggingDisabled"));

    // 2. Inactive Package tab inputs must have tabIndex=-1 and NO display:none ancestor,
    //    and inactive #studioProjPackagePanel must have visibility=hidden & pointer-events=none (F2).
    assert_eq!(tabindex(&doc, "#studioProjOutDir").as_deref(), Some("-1"));
    assert_eq!(
        tabindex(&doc, "#studioProjOpacityInput").as_deref(),
        Some("-1")
    );
    assert!(!has_display_none_ancestor(&doc, "#studioProjOutDir"));
    assert!(!has_display_none_ancestor(&doc, "#studioProjOpacityInput"));
    {
        let base = &*doc.renderer.document;
        let create_id = base
            .query_selector("#studioProjCreatePanel")
            .unwrap()
            .unwrap();
        let pkg_id = base
            .query_selector("#studioProjPackagePanel")
            .unwrap()
            .unwrap();
        assert_eq!(
            base.resolved_style_value(create_id, "visibility"),
            "visible"
        );
        assert_eq!(base.resolved_style_value(pkg_id, "visibility"), "hidden");
        assert_eq!(base.resolved_style_value(pkg_id, "pointer-events"), "none");
    }

    // 2b. ManualPlaneOnly disables/rejects Metric depth (F5).
    assert!(is_disabled(&doc, "#studioProjKindMetric"));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::SetDepthKind(ProjectionDepthKindDto::Metric),
    ));
    assert_eq!(
        c.view.studio.projection.depth_kind,
        ProjectionDepthKindDto::Relative
    );
    assert_eq!(c.view.studio.projection.notice_kind, "warning");

    // 3. Constrained angle preview clamping (yaw [-30, 30], pitch [-20, 20]) & preview upload.
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::RgbPathChanged(rgb_png.to_string_lossy().into_owned()),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::SelectDepthSource(ProjectionDepthSourceKind::MockEstimateDepth),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::NudgeAngle {
            dyaw: 50.0,
            dpitch: -40.0,
        },
    ));
    assert!((c.view.studio.projection.yaw_deg - 30.0).abs() < 1e-6);
    assert!((c.view.studio.projection.pitch_deg - (-20.0)).abs() < 1e-6);

    c.apply(Command::StudioProjection(
        StudioProjectionCommand::ViewMode(ProjectionViewModeDto::Depth),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::PreviewRefresh,
    ));
    settle_all(&mut c);
    let preview_count_before = state.lock().unwrap().preview_projection_calls.len();
    assert!(preview_count_before >= 1);
    assert!(
        c.view
            .studio
            .projection
            .preview_receipt
            .as_ref()
            .is_some_and(|r| !r.generated_fill && r.full_3d_research_gate == "disabled")
    );

    doc.update_module_props(meari_props(&c.view)).unwrap();
    let mut preview_tex = StudioPreviewTexture::default();
    assert!(preview_tex.sync(&mut doc, &c.view).unwrap());
    {
        let dom = &*doc.renderer.document;
        let id = dom.get_element_by_id(STUDIO_PROJECTION_CANVAS_ID).unwrap();
        let node = dom.get_node(id).unwrap();
        assert!(matches!(
            node.element_data().unwrap().special_data,
            SpecialElementData::Image(ref img) if matches!(**img, ImageData::Raster(_))
        ));
    }

    // 4. MockEstimateDepth + Metric disables meter inputs and sends None consistently;
    //    DepthPng + Metric enables meter inputs, blocks invalid bounds, and sends [min, max].
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::SetDepthKind(ProjectionDepthKindDto::Metric),
    ));
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(is_disabled(&doc, "#studioProjMetricMin"));
    assert!(is_disabled(&doc, "#studioProjMetricMax"));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::PreviewRefresh,
    ));
    settle_all(&mut c);
    {
        let st = state.lock().unwrap();
        let last = st.preview_projection_calls.last().unwrap();
        assert_eq!(last.metric_bounds_meters, None);
    }

    let depth_png = dir.join("depth.png");
    std::fs::write(&depth_png, b"depth").unwrap();
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::SelectDepthSource(ProjectionDepthSourceKind::DepthPng),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::DepthPngPathChanged(depth_png.to_string_lossy().into_owned()),
    ));
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(!is_disabled(&doc, "#studioProjMetricMin"));
    assert!(!is_disabled(&doc, "#studioProjMetricMax"));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::MetricMinChanged("5.0".into()),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::MetricMaxChanged("2.0".into()),
    ));
    let preview_count_before_bad = state.lock().unwrap().preview_projection_calls.len();
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::PreviewRefresh,
    ));
    settle_all(&mut c);
    assert_eq!(
        state.lock().unwrap().preview_projection_calls.len(),
        preview_count_before_bad
    );
    assert_eq!(c.view.studio.projection.notice_kind, "warning");

    // Valid DepthPng Metric bounds [1.0, 4.5] carry consistently through PreviewRefresh.
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::MetricMinChanged("1.0".into()),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::MetricMaxChanged("4.5".into()),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::PreviewRefresh,
    ));
    settle_all(&mut c);
    {
        let st = state.lock().unwrap();
        let last = st.preview_projection_calls.last().unwrap();
        assert_eq!(last.metric_bounds_meters, Some([1.0, 4.5]));
    }

    // Switch back to Relative -> clears meter inputs, then restore MockEstimateDepth + Relative.
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::SetDepthKind(ProjectionDepthKindDto::Relative),
    ));
    assert!(c.view.studio.projection.metric_min_input.is_empty());

    // 5. Switch to Package tab -> Create inputs gated with tabIndex=-1 & NO display:none,
    //    and inactive #studioProjCreatePanel has visibility=hidden & pointer-events=none (F2).
    activate(&mut doc, "studioProjTabPackage").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert_eq!(c.view.studio.projection.tab, ProjectionTab::Package);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    doc.renderer.rasterize(&vp).unwrap();
    assert_eq!(tabindex(&doc, "#studioProjRgbPath").as_deref(), Some("-1"));
    assert!(!has_display_none_ancestor(&doc, "#studioProjRgbPath"));
    assert_eq!(tabindex(&doc, "#studioProjOutDir").as_deref(), Some("0"));
    {
        let base = &*doc.renderer.document;
        let create_id = base
            .query_selector("#studioProjCreatePanel")
            .unwrap()
            .unwrap();
        let pkg_id = base
            .query_selector("#studioProjPackagePanel")
            .unwrap()
            .unwrap();
        assert_eq!(base.resolved_style_value(create_id, "visibility"), "hidden");
        assert_eq!(
            base.resolved_style_value(create_id, "pointer-events"),
            "none"
        );
        assert_eq!(base.resolved_style_value(pkg_id, "visibility"), "visible");
    }

    // Export requires confirmed consent.
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::OutDirChanged(out_dir.to_string_lossy().into_owned()),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::ExportPackage,
    ));
    settle_all(&mut c);
    assert_eq!(state.lock().unwrap().package_projection_calls.len(), 0);

    c.apply(Command::StudioProjection(
        StudioProjectionCommand::ToggleConfirmed,
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::ExportPackage,
    ));
    settle_all(&mut c);
    assert_eq!(state.lock().unwrap().package_projection_calls.len(), 1);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let pkg_after = dom_text_by_id(&doc, "#studioProjPackagePanel");
    assert!(pkg_after.contains("scene.glb"));
    assert!(pkg_after.contains("projection.json"));
    assert!(pkg_after.contains("unverified"));
    assert!(pkg_after.contains("unreviewed"));

    // 5b. ExportPackage Metric consistency: MockEstimateDepth sends None, DepthPng sends [1.0, 4.5].
    let out_dir_mock = dir.join("pkg-mock-metric");
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::SelectDepthSource(ProjectionDepthSourceKind::MockEstimateDepth),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::SetDepthKind(ProjectionDepthKindDto::Metric),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::OutDirChanged(out_dir_mock.to_string_lossy().into_owned()),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::ExportPackage,
    ));
    settle_all(&mut c);
    let out_dir_png = dir.join("pkg-png-metric");
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::SelectDepthSource(ProjectionDepthSourceKind::DepthPng),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::MetricMinChanged("1.0".into()),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::MetricMaxChanged("4.5".into()),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::OutDirChanged(out_dir_png.to_string_lossy().into_owned()),
    ));
    c.apply(Command::StudioProjection(
        StudioProjectionCommand::ExportPackage,
    ));
    settle_all(&mut c);
    {
        let st = state.lock().unwrap();
        assert_eq!(st.package_projection_calls.len(), 3);
        assert_eq!(st.package_projection_calls[1].metric_bounds_meters, None);
        assert_eq!(
            st.package_projection_calls[2].metric_bounds_meters,
            Some([1.0, 4.5])
        );
    }

    // 6. Responsive overflow check across 3 resolutions on both tabs.
    for tab in ProjectionTab::ALL {
        c.view.studio.projection.tab = tab;
        for (w, h) in [(960, 540), (1280, 720), (1920, 1080)] {
            let (_, mut rdoc) = Session::mount(&c.view).unwrap();
            let rvp = set_doc_viewport(&mut rdoc, w, h);
            rdoc.update_module_props(meari_props(&c.view)).unwrap();
            rdoc.renderer.rasterize(&rvp).unwrap();
            assert_panel_no_overflow(
                &rdoc,
                "#studioProjectionPanel",
                &format!("Projection({tab:?})@{w}x{h}"),
            );
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn projection_notice_never_overlaps_active_subpanel_across_resolutions() {
    let mut c = Controller::new(FakeEngine::default());
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Projection));

    for tab in ProjectionTab::ALL {
        c.view.studio.projection.tab = tab;
        let active_sel = match tab {
            ProjectionTab::Create => "#studioProjCreatePanel",
            ProjectionTab::Package => "#studioProjPackagePanel",
        };
        for inspector_open in [false, true] {
            c.view.studio.inspector_open = inspector_open;
            for (w, h) in [(960, 540), (1280, 720), (1920, 1080)] {
                let (_, mut rdoc) = Session::mount(&c.view).unwrap();
                let rvp = set_doc_viewport(&mut rdoc, w, h);
                rdoc.update_module_props(meari_props(&c.view)).unwrap();
                rdoc.renderer.rasterize(&rvp).unwrap();
                let label = format!("Projection({tab:?}, insp={inspector_open})@{w}x{h}");
                assert_panel_no_overflow(&rdoc, "#studioProjectionPanel", &label);

                let base = &*rdoc.renderer.document;
                let subslot_id = base
                    .query_selector("#studioProjectionPanel .kk-studio-subslot")
                    .unwrap()
                    .unwrap();
                let active_id = base.query_selector(active_sel).unwrap().unwrap();
                let notice_id = base.query_selector("#studioProjNotice").unwrap().unwrap();

                let subslot_l = *base.get_node(subslot_id).unwrap().final_layout();
                let active_l = *base.get_node(active_id).unwrap().final_layout();
                let notice_l = *base.get_node(notice_id).unwrap().final_layout();

                let active_bottom_in_subslot = active_l.location.y + active_l.size.height;
                let active_bottom_in_panel = subslot_l.location.y + active_bottom_in_subslot;
                assert!(
                    subslot_l.size.height + 0.5 >= active_bottom_in_subslot,
                    "{label}: .kk-studio-subslot shrank below {active_sel} (subslot_h={:.1} < active_bottom={:.1})",
                    subslot_l.size.height,
                    active_bottom_in_subslot
                );
                assert!(
                    notice_l.location.y + 0.5 >= active_bottom_in_panel,
                    "{label}: #studioProjNotice overlaps {active_sel} (notice_y={:.1} < active_bottom={:.1})",
                    notice_l.location.y,
                    active_bottom_in_panel
                );
            }
        }
    }
}
