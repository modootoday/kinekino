//! PR 2-4 RED->GREEN tests for `Asset2d` (`A2D`) workspace.
use super::fixtures::{
    assert_panel_no_overflow, dom_text_by_id, is_disabled, set_doc_viewport, settle_all,
};
use crate::fake_port::{FakeStudioPort, FakeStudioState};
use crate::support::FakeEngine;
use blitz_dom::node::{ImageData, SpecialElementData};
use kinekino_core::studio::{
    Asset2dViewMode, AssetAlphaModeDto, AssetPivotPresetDto, StudioWorkspace,
};
use kinekino_player_ui::{
    Command, Controller, STUDIO_ASSET2D_CANVAS_ID, Session, StudioAsset2dCommand,
    StudioPreviewTexture, meari_props,
};
use meari_native::application::Renderer;
use std::sync::{Arc, Mutex};

#[test]
fn asset2d_excludes_mockup_fakes_handles_layers_lock_zoom_pan_and_build() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    {
        let mut st = state.lock().unwrap();
        st.caps.asset2d_preview = true;
        st.caps.asset_projects = true;
        st.caps.asset_build_direct = true;
    }
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Asset2d));

    let dir = std::env::temp_dir().join(format!("kk-a2d-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src_png = dir.join("rgb.png");
    let mask_png = dir.join("mask.png");
    std::fs::write(&src_png, b"rgb").unwrap();
    std::fs::write(&mask_png, b"mask").unwrap();

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    // 1. Zero mockup fake strings.
    let panel_text = dom_text_by_id(&doc, "#studioAsset2dPanel");
    let insp_text = dom_text_by_id(&doc, "#studioAsset2dInspector");
    for fake in ["08:24.120", "그림자", "X 512", "Y 980", "120", "880"] {
        assert!(
            !panel_text.contains(fake) && !insp_text.contains(fake),
            "Asset2d must not contain mockup placeholder {fake}"
        );
    }
    assert!(insp_text.contains("sRGB"));

    // 2. Preview upload over checkerboard.
    c.apply(Command::StudioAsset2d(
        StudioAsset2dCommand::SrcPathChanged(src_png.to_string_lossy().into_owned()),
    ));
    c.apply(Command::StudioAsset2d(
        StudioAsset2dCommand::MaskPathChanged(mask_png.to_string_lossy().into_owned()),
    ));
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::PreviewRefresh));
    settle_all(&mut c);
    assert_eq!(state.lock().unwrap().preview_asset2d_calls.len(), 1);
    assert!(
        c.view
            .studio
            .asset2d
            .recomposition
            .as_ref()
            .is_some_and(|r| r.passed)
    );

    doc.update_module_props(meari_props(&c.view)).unwrap();
    let mut preview_tex = StudioPreviewTexture::default();
    assert!(preview_tex.sync(&mut doc, &c.view).unwrap());
    {
        let dom = &*doc.renderer.document;
        let id = dom.get_element_by_id(STUDIO_ASSET2D_CANVAS_ID).unwrap();
        let node = dom.get_node(id).unwrap();
        assert!(matches!(
            node.element_data().unwrap().special_data,
            SpecialElementData::Image(ref img) if matches!(**img, ImageData::Raster(_))
        ));
    }

    // 3. View mode, zoom, pan, reset.
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::ViewMode(
        Asset2dViewMode::Alpha,
    )));
    settle_all(&mut c);
    assert_eq!(c.view.studio.asset2d.view_mode, Asset2dViewMode::Alpha);
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::ZoomIn));
    assert!(c.view.studio.asset2d.zoom_pct > 100);
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::PanBy {
        dx: 24,
        dy: -16,
    }));
    assert_eq!(
        (c.view.studio.asset2d.pan_x, c.view.studio.asset2d.pan_y),
        (24, -16)
    );
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::ZoomReset));
    assert_eq!(c.view.studio.asset2d.zoom_pct, 100);
    assert_eq!(
        (c.view.studio.asset2d.pan_x, c.view.studio.asset2d.pan_y),
        (0, 0)
    );

    // 4. Layer order + hide + lock blocking edits.
    assert_eq!(c.view.studio.asset2d.layers[0].layer_id, "fg");
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::MoveLayerDown));
    assert_eq!(c.view.studio.asset2d.layers[0].layer_id, "bg");
    assert_eq!(c.view.studio.asset2d.selected_layer, 1);
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::MoveLayerUp));
    assert_eq!(c.view.studio.asset2d.layers[0].layer_id, "fg");

    c.apply(Command::StudioAsset2d(
        StudioAsset2dCommand::ToggleLayerLock(0),
    ));
    assert!(c.view.studio.asset2d.layers[0].locked);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(is_disabled(&doc, "#studioAsset2dThreshold"));
    assert!(is_disabled(&doc, "#studioAsset2dFeather"));
    assert!(is_disabled(&doc, "#studioAsset2dTrimToggle"));

    // Locked layer blocks controller edit & move attempts (Minor 3).
    c.apply(Command::StudioAsset2d(
        StudioAsset2dCommand::ThresholdChanged("128".into()),
    ));
    assert_eq!(c.view.studio.asset2d.layers[0].mask_threshold, 0.0);
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::MoveLayerDown));
    assert_eq!(c.view.studio.asset2d.layers[0].layer_id, "fg");
    assert_eq!(c.view.studio.asset2d.selected_layer, 0);
    assert_eq!(c.view.studio.asset2d.notice_kind, "warning");
    // Unlocked target moving onto locked neighbor is also blocked.
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::SelectLayer(1)));
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::MoveLayerUp));
    assert_eq!(c.view.studio.asset2d.layers[0].layer_id, "fg");
    assert_eq!(c.view.studio.asset2d.selected_layer, 1);
    assert_eq!(c.view.studio.asset2d.notice_kind, "warning");
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::SelectLayer(0)));

    // Unlock and apply threshold / feather / Premultiplied / PivotPreset::Bottom / trim.
    c.apply(Command::StudioAsset2d(
        StudioAsset2dCommand::ToggleLayerLock(0),
    ));
    assert!(!c.view.studio.asset2d.layers[0].locked);
    c.apply(Command::StudioAsset2d(
        StudioAsset2dCommand::ThresholdChanged("128".into()),
    ));
    c.apply(Command::StudioAsset2d(
        StudioAsset2dCommand::FeatherChanged("4".into()),
    ));
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::SetAlphaMode(
        AssetAlphaModeDto::Premultiplied,
    )));
    c.apply(Command::StudioAsset2d(
        StudioAsset2dCommand::SetPivotPreset(AssetPivotPresetDto::Bottom),
    ));
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::ToggleTrim));
    assert!((c.view.studio.asset2d.layers[0].mask_threshold - 128.0 / 255.0).abs() < 1e-6);
    assert_eq!(c.view.studio.asset2d.layers[0].feather_radius, 4);
    assert_eq!(
        c.view.studio.asset2d.layers[0].alpha_mode,
        AssetAlphaModeDto::Premultiplied
    );
    assert_eq!(c.view.studio.asset2d.layers[0].pivot_y_norm, 1_000_000);

    // 5. Inspect & save project CAS + build_assets_direct requires acknowledge_unreviewed_masks.
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::ProjIdChanged(
        "asset-doc-1".into(),
    )));
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::InspectProject));
    settle_all(&mut c);
    assert!(c.view.studio.asset2d.project.is_some());

    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::SaveProject));
    settle_all(&mut c);
    assert_eq!(
        c.view
            .studio
            .asset2d
            .project
            .as_ref()
            .unwrap()
            .publication_revision,
        2
    );

    // Build without acknowledge_unreviewed_masks is blocked.
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::BuildDirect));
    settle_all(&mut c);
    assert_eq!(state.lock().unwrap().build_assets_calls.len(), 0);

    c.apply(Command::StudioAsset2d(
        StudioAsset2dCommand::ToggleAckUnreviewed,
    ));
    c.apply(Command::StudioAsset2d(StudioAsset2dCommand::BuildDirect));
    settle_all(&mut c);
    assert_eq!(state.lock().unwrap().build_assets_calls.len(), 1);
    assert!(
        c.view
            .studio
            .asset2d
            .build_receipt
            .as_ref()
            .is_some_and(|r| !r.quality_approved && !r.colorimetry_verified)
    );

    // 6. Responsive overflow check across 3 resolutions.
    for (w, h) in [(960, 540), (1280, 720), (1920, 1080)] {
        let (_, mut rdoc) = Session::mount(&c.view).unwrap();
        let rvp = set_doc_viewport(&mut rdoc, w, h);
        rdoc.update_module_props(meari_props(&c.view)).unwrap();
        rdoc.renderer.rasterize(&rvp).unwrap();
        assert_panel_no_overflow(&rdoc, "#studioAsset2dPanel", &format!("Asset2d@{w}x{h}"));
    }

    let _ = std::fs::remove_dir_all(&dir);
}
