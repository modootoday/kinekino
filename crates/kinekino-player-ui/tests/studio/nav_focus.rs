//! Studio entry/exit, nav switching, hidden-panel `tabIndex=-1` gating, and AccessKit focus tests.
use crate::support::FakeEngine;
use blitz_dom::local_name;
use kinekino_core::studio::StudioWorkspace;
use kinekino_player_ui::{Controller, PlaylistItem, Session, View, activate, meari_props};
use meari_native::{
    application::Renderer,
    domain::Viewport,
    infrastructure::{accessibility, document::InteractiveDocument},
};

fn tabindex(doc: &InteractiveDocument, sel: &str) -> Option<String> {
    let base = &*doc.renderer.document;
    let id = base.query_selector(sel).ok()??;
    base.get_node(id)?
        .attr(local_name!("tabindex"))
        .map(str::to_owned)
}

fn assert_accesskit_valid(doc: &InteractiveDocument, label: &str, step: &str) {
    let tree = accessibility::tree(doc);
    assert!(
        tree.nodes.iter().any(|(id, _)| *id == tree.focus),
        "{label} [{step}]: AccessKit focus {:?} missing from node list",
        tree.focus
    );
}

fn set_doc_viewport(doc: &mut InteractiveDocument, width: u32, height: u32) -> Viewport {
    let vp = Viewport {
        width,
        height,
        dark: true,
    };
    doc.viewport = vp.clone();
    let mut bvp = doc.renderer.document.get_viewport();
    bvp.window_size = (width, height);
    doc.renderer.document.set_viewport(bvp);
    vp
}

fn mount_at_viewport(width: u32, height: u32) -> (InteractiveDocument, Viewport) {
    let mut base_view = View::default();
    base_view.studio.open = true;
    let (_, mut doc) = Session::mount(&base_view).unwrap();
    let vp = set_doc_viewport(&mut doc, width, height);
    (doc, vp)
}

fn cycle_focus_on_doc(doc: &mut InteractiveDocument, vp: &Viewport, view: &View, label: &str) {
    doc.renderer.document.clear_focus();
    doc.update_module_props(meari_props(view)).unwrap();
    doc.renderer.rasterize(vp).unwrap();
    {
        let base = &*doc.renderer.document;
        if let Ok(Some(slot)) = base.query_selector(".aw-workspace-slot") {
            let l = *base.get_node(slot).unwrap().final_layout();
            assert!(
                l.scrollable_overflow_rect.right <= l.size.width + 1.0,
                "{label}: .aw-workspace-slot horizontal overflow: scroll={} > width={}",
                l.scrollable_overflow_rect.right,
                l.size.width
            );
        }
    }
    assert_accesskit_valid(doc, label, "initial");
    for i in 1..=28 {
        doc.renderer.document.focus_next_node();
        assert_accesskit_valid(doc, label, &format!("Tab {i}"));
    }
    for i in 1..=28 {
        doc.renderer.document.focus_prev_node();
        assert_accesskit_valid(doc, label, &format!("Shift+Tab {i}"));
    }
}

#[test]
fn viewing_and_studio_switch_preserves_media_and_gates_tabindex() {
    let mut c = Controller::new(FakeEngine::default());
    c.view.has_media = true;
    c.view.playing = true;
    c.view.position = 42.0;
    c.view.duration = 120.0;
    c.view.title = "Episode 01".into();
    c.view.playlist = vec![PlaylistItem {
        number: "01".into(),
        title: "Episode 01".into(),
    }];
    c.view.current = Some(0);

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    // Viewing active -> Studio controls must have tabIndex=-1 and #studioRoot has .kk-studio-off (not display:none).
    assert_eq!(tabindex(&doc, "#studioNavVIEW").as_deref(), Some("-1"));
    assert_eq!(tabindex(&doc, "#studioNavSEG").as_deref(), Some("-1"));
    assert_eq!(tabindex(&doc, "#studioModelQuery").as_deref(), Some("-1"));
    assert_eq!(tabindex(&doc, "#studioExportPath").as_deref(), Some("-1"));
    assert_eq!(tabindex(&doc, "#studioEntry").as_deref(), Some("0"));

    // Click #studioEntry to enter Studio.
    activate(&mut doc, "studioEntry").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert!(c.view.studio.open);
    assert_eq!(c.view.studio.workspace, StudioWorkspace::Overview);
    assert!(c.view.has_media);
    assert_eq!(c.view.position, 42.0);

    doc.update_module_props(meari_props(&c.view)).unwrap();
    doc.renderer.rasterize(&vp).unwrap();

    // Studio active -> Viewing controls must have tabIndex=-1; active Studio nav is 0; inactive subview inputs are -1.
    assert_eq!(tabindex(&doc, "#open").as_deref(), Some("-1"));
    assert_eq!(tabindex(&doc, "#playPause").as_deref(), Some("-1"));
    assert_eq!(tabindex(&doc, "#seek").as_deref(), Some("-1"));
    assert_eq!(tabindex(&doc, "#browseQuery").as_deref(), Some("-1"));
    assert_eq!(tabindex(&doc, "#studioNavVIEW").as_deref(), Some("0"));
    assert_eq!(tabindex(&doc, "#studioNavSEG").as_deref(), Some("0"));
    assert_eq!(
        tabindex(&doc, "#studioOverviewDetect").as_deref(),
        Some("0")
    );
    assert_eq!(tabindex(&doc, "#studioModelQuery").as_deref(), Some("-1"));
    assert_eq!(tabindex(&doc, "#studioExportPath").as_deref(), Some("-1"));

    // Navigate to placeholder tab (Download) -> honest unimplemented notice.
    activate(&mut doc, "studioNavSAVE").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert_eq!(c.view.studio.workspace, StudioWorkspace::Download);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let placeholder_text = {
        let base = &*doc.renderer.document;
        let id = base.query_selector("#studioPlaceholder").unwrap().unwrap();
        base.get_node(id).unwrap().text_content()
    };
    assert!(
        placeholder_text.contains("준비 중") || placeholder_text.contains("지원 예정"),
        "placeholder must be honest: {placeholder_text}"
    );

    // Return to Viewing via #studioNavVIEW -> media state intact.
    activate(&mut doc, "studioNavVIEW").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert!(!c.view.studio.open);
    assert!(c.view.has_media);
    assert_eq!(c.view.position, 42.0);
}

fn run_workspaces(w: u32, h: u32, workspaces: &[StudioWorkspace]) {
    let (mut doc, vp) = mount_at_viewport(w, h);
    for &ws in workspaces {
        let mut v = View::default();
        v.studio.open = true;
        v.studio.workspace = ws;
        v.studio.inspector_open = false;
        cycle_focus_on_doc(&mut doc, &vp, &v, &format!("{ws:?}@{w}x{h}-closed"));

        v.studio.inspector_open = true;
        cycle_focus_on_doc(&mut doc, &vp, &v, &format!("{ws:?}@{w}x{h}-open"));
    }
}

fn run_subtitle_tabs(w: u32, h: u32, first_half: bool) {
    use kinekino_core::studio::SubtitleTab;

    let mid = SubtitleTab::ALL.len() / 2;
    let tabs = if first_half {
        &SubtitleTab::ALL[..mid]
    } else {
        &SubtitleTab::ALL[mid..]
    };
    let (mut doc, vp) = mount_at_viewport(w, h);
    for &sub_tab in tabs {
        let mut v = View::default();
        v.studio.open = true;
        v.studio.workspace = StudioWorkspace::Subtitles;
        v.studio.subtitles.tab = sub_tab;
        v.studio.inspector_open = false;
        cycle_focus_on_doc(
            &mut doc,
            &vp,
            &v,
            &format!("Sub({sub_tab:?})@{w}x{h}-closed"),
        );
        v.studio.inspector_open = true;
        cycle_focus_on_doc(&mut doc, &vp, &v, &format!("Sub({sub_tab:?})@{w}x{h}-open"));
    }
}

fn run_snapshot_tabs(w: u32, h: u32) {
    use kinekino_core::studio::SnapshotTab;

    let (mut doc, vp) = mount_at_viewport(w, h);
    for snap_tab in SnapshotTab::ALL {
        let mut v = View::default();
        v.studio.open = true;
        v.studio.workspace = StudioWorkspace::Snapshot;
        v.studio.snapshot.tab = snap_tab;
        v.studio.inspector_open = false;
        cycle_focus_on_doc(
            &mut doc,
            &vp,
            &v,
            &format!("Snap({snap_tab:?})@{w}x{h}-closed"),
        );
        v.studio.inspector_open = true;
        cycle_focus_on_doc(
            &mut doc,
            &vp,
            &v,
            &format!("Snap({snap_tab:?})@{w}x{h}-open"),
        );
    }
}

fn run_short_tabs(w: u32, h: u32) {
    use kinekino_core::studio::ShortTab;

    let (mut doc, vp) = mount_at_viewport(w, h);
    for short_tab in ShortTab::ALL {
        let mut v = View::default();
        v.studio.open = true;
        v.studio.workspace = StudioWorkspace::Short;
        v.studio.short.tab = short_tab;
        v.studio.inspector_open = false;
        cycle_focus_on_doc(
            &mut doc,
            &vp,
            &v,
            &format!("Short({short_tab:?})@{w}x{h}-closed"),
        );
        v.studio.inspector_open = true;
        cycle_focus_on_doc(
            &mut doc,
            &vp,
            &v,
            &format!("Short({short_tab:?})@{w}x{h}-open"),
        );
    }
}

fn run_projection_tabs(w: u32, h: u32) {
    use kinekino_core::studio::ProjectionTab;

    let (mut doc, vp) = mount_at_viewport(w, h);
    for proj_tab in ProjectionTab::ALL {
        let mut v = View::default();
        v.studio.open = true;
        v.studio.workspace = StudioWorkspace::Projection;
        v.studio.projection.tab = proj_tab;
        v.studio.inspector_open = false;
        cycle_focus_on_doc(
            &mut doc,
            &vp,
            &v,
            &format!("Proj({proj_tab:?})@{w}x{h}-closed"),
        );
        v.studio.inspector_open = true;
        cycle_focus_on_doc(
            &mut doc,
            &vp,
            &v,
            &format!("Proj({proj_tab:?})@{w}x{h}-open"),
        );
    }
}

macro_rules! studio_focus_resolution_tests {
    ($mod_name:ident, $w:expr, $h:expr) => {
        mod $mod_name {
            use super::*;

            #[test]
            fn workspaces_core() {
                run_workspaces(
                    $w,
                    $h,
                    &[
                        StudioWorkspace::Overview,
                        StudioWorkspace::Subtitles,
                        StudioWorkspace::Subject,
                    ],
                );
            }

            #[test]
            fn workspaces_media() {
                run_workspaces(
                    $w,
                    $h,
                    &[
                        StudioWorkspace::Snapshot,
                        StudioWorkspace::Short,
                        StudioWorkspace::Cards,
                    ],
                );
            }

            #[test]
            fn workspaces_layers() {
                run_workspaces(
                    $w,
                    $h,
                    &[StudioWorkspace::Asset2d, StudioWorkspace::Projection],
                );
            }

            #[test]
            fn workspaces_ops() {
                run_workspaces(
                    $w,
                    $h,
                    &[
                        StudioWorkspace::Queue,
                        StudioWorkspace::Models,
                        StudioWorkspace::Export,
                    ],
                );
            }

            #[test]
            fn subtabs_subtitles_first() {
                run_subtitle_tabs($w, $h, true);
            }

            #[test]
            fn subtabs_subtitles_second() {
                run_subtitle_tabs($w, $h, false);
            }

            #[test]
            fn subtabs_snapshot() {
                run_snapshot_tabs($w, $h);
            }

            #[test]
            fn subtabs_short() {
                run_short_tabs($w, $h);
            }

            #[test]
            fn subtabs_projection() {
                run_projection_tabs($w, $h);
            }
        }
    };
}

studio_focus_resolution_tests!(res_960x540, 960, 540);
studio_focus_resolution_tests!(res_1280x720, 1280, 720);
studio_focus_resolution_tests!(res_1920x1080, 1920, 1080);

#[test]
fn studio_inactive_inputs_keep_tabindex_minus_one_and_no_display_none_ancestor() {
    use kinekino_core::studio::SubtitleTab;

    let has_display_none_ancestor = |doc: &InteractiveDocument, sel: &str| -> bool {
        let base = &*doc.renderer.document;
        let Some(mut cur) = base.query_selector(sel).ok().flatten() else {
            return true;
        };
        while let Some(node) = base.get_node(cur) {
            if node
                .primary_styles()
                .is_some_and(|s| s.clone_display().is_none())
            {
                return true;
            }
            match node.parent {
                Some(p) => cur = p,
                None => break,
            }
        }
        false
    };

    let mut v = View::default();
    v.studio.open = true;
    v.studio.workspace = StudioWorkspace::Subtitles;
    v.studio.subtitles.tab = SubtitleTab::Convert;
    v.studio.inspector_open = false;

    let (_, mut doc) = Session::mount(&v).unwrap();
    let vp = set_doc_viewport(&mut doc, 960, 540);
    doc.update_module_props(meari_props(&v)).unwrap();
    doc.renderer.rasterize(&vp).unwrap();

    // Inactive SEG skip, Speech, Correction, Frame, Short, Cards inputs must have tabIndex="-1" and NO display:none ancestor.
    for inactive in [
        "#studioSkipStartInput",
        "#studioSkipEndInput",
        "#studioSpeechTranscriptIn",
        "#studioSpeechOutPath",
        "#studioCorrDraftInput",
        "#studioCorrExportPath",
        "#studioFrameCapturePts",
        "#studioFrameCaptureOut",
        "#studioSnapSrcPath",
        "#studioSnapOutPath",
        "#studioShortProjIdInput",
        "#studioShortHighlightTitle",
        "#studioShortBatchIdInput",
        "#studioCardsFrontInput",
        "#studioCardsBackInput",
        "#studioCardsProjIdInput",
        "#studioCardsFramePath",
        "#studioCardsOutPath",
        "#studioSubjectSrcPath",
        "#studioSubjectMaskOutPath",
        "#studioSubjectModelInput",
        "#studioSubjectPointX",
        "#studioSubjectPointY",
        "#studioSubjectBrushRadius",
        "#studioAsset2dSrcPath",
        "#studioAsset2dMaskPath",
        "#studioAsset2dThreshold",
        "#studioAsset2dFeather",
        "#studioAsset2dPivotX",
        "#studioAsset2dPivotY",
        "#studioAsset2dProjIdInput",
        "#studioProjRgbPath",
        "#studioProjMaskPath",
        "#studioProjDepthPngPath",
        "#studioProjDepthModelInput",
        "#studioProjMetricMin",
        "#studioProjMetricMax",
        "#studioProjRangeMin",
        "#studioProjRangeMax",
        "#studioProjPlaneCount",
        "#studioProjGridStep",
        "#studioProjDiscontinuity",
        "#studioProjYawInput",
        "#studioProjPitchInput",
        "#studioProjOutDir",
        "#studioProjOpacityInput",
    ] {
        assert_eq!(
            tabindex(&doc, inactive).as_deref(),
            Some("-1"),
            "{inactive} must have tabIndex=-1 when inactive"
        );
        assert!(
            !has_display_none_ancestor(&doc, inactive),
            "{inactive} must NOT have a display:none ancestor"
        );
    }
    // Active Convert input has tabIndex="0" and no display:none ancestor.
    assert_eq!(tabindex(&doc, "#studioConvInputPath").as_deref(), Some("0"));
    assert!(!has_display_none_ancestor(&doc, "#studioConvInputPath"));
}

#[test]
fn closed_studio_inspector_dock_is_hidden_across_three_resolutions() {
    let is_hidden_or_none = |dom: &blitz_dom::BaseDocument, id: blitz_dom::NodeId| -> bool {
        let Some(node) = dom.get_node(id) else {
            return true;
        };
        let display_none = match node.primary_styles() {
            None => true,
            Some(s) => s.clone_display().is_none(),
        };
        if display_none {
            return true;
        }
        dom.resolved_style_value(id, "visibility") == "hidden"
            && dom.resolved_style_value(id, "pointer-events") == "none"
    };

    for (w, h) in [(960, 540), (1280, 720), (1920, 1080)] {
        let mut v = View::default();
        v.studio.open = true;
        v.studio.workspace = StudioWorkspace::Overview;
        v.studio.inspector_open = false;

        let (_, mut doc) = Session::mount(&v).unwrap();
        let vp = set_doc_viewport(&mut doc, w, h);
        doc.update_module_props(meari_props(&v)).unwrap();
        doc.renderer.rasterize(&vp).unwrap();

        let base = &*doc.renderer.document;
        let dock = base
            .query_selector("#studioInspectorDock")
            .unwrap()
            .unwrap();
        assert!(
            is_hidden_or_none(base, dock),
            "closed #studioInspectorDock must be hidden at {w}x{h}"
        );
        let dock_layout = *base.get_node(dock).unwrap().final_layout();
        assert_eq!(
            dock_layout.size.width, 0.0,
            "closed #studioInspectorDock must collapse to 0px width at {w}x{h}"
        );
        if w >= 1280 {
            let slot = base.query_selector(".aw-workspace-slot").unwrap().unwrap();
            let slot_layout = *base.get_node(slot).unwrap().final_layout();
            assert!(
                slot_layout.size.width > (w as f32 - 260.0),
                "closed inspector at {w}x{h} must collapse 300px column so workspace expands: slot_width={}, dock_width={}",
                slot_layout.size.width,
                dock_layout.size.width
            );
        }

        // Open inspector at desktop >= 1280px hides #studioInspectorToggle.
        v.studio.inspector_open = true;
        doc.update_module_props(meari_props(&v)).unwrap();
        doc.renderer.rasterize(&vp).unwrap();
        if w >= 1280 {
            let base = &*doc.renderer.document;
            let toggle = base
                .query_selector("#studioInspectorToggle")
                .unwrap()
                .unwrap();
            let trigger = base
                .query_selector(".aw-inspector-trigger")
                .unwrap()
                .unwrap();
            assert!(
                is_hidden_or_none(base, toggle) || is_hidden_or_none(base, trigger),
                "desktop {w}x{h} open inspector must hide #studioInspectorToggle"
            );
            assert_eq!(
                tabindex(&doc, "#studioInspectorToggle").as_deref(),
                Some("-1"),
                "hidden desktop #studioInspectorToggle must have tabIndex=-1"
            );
        }
    }
}
