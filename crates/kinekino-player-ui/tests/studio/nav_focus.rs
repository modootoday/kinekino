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

fn cycle_focus_at_viewport(view: &View, width: u32, height: u32, label: &str) {
    let (_, mut doc) = Session::mount(view).unwrap();
    let vp = Viewport {
        width,
        height,
        dark: true,
    };
    doc.viewport = vp.clone();
    doc.update_module_props(meari_props(view)).unwrap();
    doc.renderer.rasterize(&vp).unwrap();
    assert_accesskit_valid(&doc, label, "initial");
    for i in 1..=28 {
        doc.renderer.document.focus_next_node();
        assert_accesskit_valid(&doc, label, &format!("Tab {i}"));
    }
    for i in 1..=28 {
        doc.renderer.document.focus_prev_node();
        assert_accesskit_valid(&doc, label, &format!("Shift+Tab {i}"));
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

    // Navigate to placeholder tab (PR 2-2..2-4) -> honest unimplemented notice.
    activate(&mut doc, "studioNavSUB").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert_eq!(c.view.studio.workspace, StudioWorkspace::Subtitles);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let placeholder_text = {
        let base = &*doc.renderer.document;
        let id = base.query_selector("#studioPlaceholder").unwrap().unwrap();
        base.get_node(id).unwrap().text_content()
    };
    assert!(
        placeholder_text.contains("준비 중") || placeholder_text.contains("지원 예정"),
        "PR 2-2..2-4 placeholder must be honest: {placeholder_text}"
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

#[test]
fn studio_accesskit_focus_valid_across_three_resolutions_and_narrow_drawer() {
    for (w, h) in [(960, 540), (1280, 720), (1920, 1080)] {
        for ws in [
            StudioWorkspace::Overview,
            StudioWorkspace::Queue,
            StudioWorkspace::Models,
            StudioWorkspace::Export,
        ] {
            let mut v = View::default();
            v.studio.open = true;
            v.studio.workspace = ws;
            v.studio.inspector_open = false;
            cycle_focus_at_viewport(&v, w, h, &format!("{ws:?}@{w}x{h}-closed"));

            v.studio.inspector_open = true;
            cycle_focus_at_viewport(&v, w, h, &format!("{ws:?}@{w}x{h}-open"));
        }
    }
}
