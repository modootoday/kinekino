//! Focus traversal (`Tab` / `Shift+Tab`) must never land on a node hidden from the
//! AccessKit tree across any player view state or state transition.
use blitz_dom::local_name;
use kinekino_player_ui::{PlaylistItem, Session, View, meari_props};
use meari_native::application::Renderer;
use meari_native::infrastructure::accessibility;

fn node_label(doc: &meari_native::infrastructure::document::InteractiveDocument) -> String {
    let base = &*doc.renderer.document;
    let Some(nid) = base.get_focussed_node_id() else {
        return "<none>".to_owned();
    };
    let Some(node) = base.get_node(nid) else {
        return format!("<missing:{nid:?}>");
    };
    let tag = node
        .element_data()
        .map(|e| e.name.local.as_ref())
        .unwrap_or("node");
    let id = node.attr(local_name!("id")).unwrap_or("");
    format!("{tag}#{id}({nid:?})")
}

fn assert_focus_in_accesskit_tree(
    doc: &meari_native::infrastructure::document::InteractiveDocument,
    label: &str,
    step_desc: &str,
) {
    let tree = accessibility::tree(doc);
    assert!(
        tree.nodes.iter().any(|(id, _)| *id == tree.focus),
        "{label} [{step_desc}]: AccessKit Focused ID {:?} ({}) is not in the node list",
        tree.focus,
        node_label(doc)
    );
}

fn step_cycle(
    doc: &mut meari_native::infrastructure::document::InteractiveDocument,
    label: &str,
    steps: usize,
) {
    assert_focus_in_accesskit_tree(doc, label, "initial");
    for step in 1..=steps {
        doc.renderer.document.focus_next_node();
        assert_focus_in_accesskit_tree(doc, label, &format!("Tab {step}"));
    }
    for step in 1..=steps {
        doc.renderer.document.focus_prev_node();
        assert_focus_in_accesskit_tree(doc, label, &format!("Shift+Tab {step}"));
    }
}

fn assert_tab_cycle_accesskit_valid(label: &str, view: View, steps: usize) {
    let (_, mut doc) = Session::mount(&view).unwrap();
    doc.update_module_props(meari_props(&view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();
    step_cycle(&mut doc, label, steps);
}

fn sample_playlist() -> Vec<PlaylistItem> {
    vec![
        PlaylistItem {
            number: "01".into(),
            title: "Episode 1".into(),
        },
        PlaylistItem {
            number: "02".into(),
            title: "Episode 2".into(),
        },
    ]
}

fn media_view() -> View {
    View {
        title: "Episode 1".into(),
        work: "Sample".into(),
        playlist: sample_playlist(),
        current: Some(0),
        has_media: true,
        playing: true,
        controls_visible: true,
        position: 30.0,
        duration: 120.0,
        ..View::default()
    }
}

#[test]
fn tab_and_shift_tab_stay_inside_accesskit_tree_on_start_states() {
    assert_tab_cycle_accesskit_valid("start_no_browse", View::default(), 20);
    assert_tab_cycle_accesskit_valid(
        "start_with_browse",
        View {
            has_browse_plugin: true,
            ..View::default()
        },
        20,
    );
}

#[test]
fn tab_and_shift_tab_stay_inside_accesskit_tree_on_watch_states() {
    assert_tab_cycle_accesskit_valid("watch_windowed", media_view(), 24);
    assert_tab_cycle_accesskit_valid(
        "watch_skip_offer",
        View {
            skip_offer: true,
            ..media_view()
        },
        24,
    );
    assert_tab_cycle_accesskit_valid(
        "watch_fullscreen_visible",
        View {
            fullscreen: true,
            controls_visible: true,
            ..media_view()
        },
        24,
    );
    assert_tab_cycle_accesskit_valid(
        "watch_fullscreen_controls_hidden",
        View {
            fullscreen: true,
            controls_visible: false,
            ..media_view()
        },
        24,
    );
    assert_tab_cycle_accesskit_valid(
        "watch_docked_playlist",
        View {
            panel_open: true,
            ..media_view()
        },
        28,
    );
}

#[test]
fn tab_and_shift_tab_stay_inside_accesskit_tree_on_browse_and_menu_states() {
    assert_tab_cycle_accesskit_valid(
        "browse_sources",
        View {
            browsing: true,
            has_browse_plugin: true,
            browse_heading: "작품 탐색".into(),
            browse_rows: vec!["Source A".into(), "Source B".into()],
            ..View::default()
        },
        24,
    );
    assert_tab_cycle_accesskit_valid(
        "browse_search",
        View {
            browsing: true,
            has_browse_plugin: true,
            browse_heading: "Source A".into(),
            browse_search: true,
            browse_more: true,
            browse_rows: vec!["Item 1".into(), "Item 2".into()],
            ..View::default()
        },
        24,
    );
    assert_tab_cycle_accesskit_valid(
        "browse_empty",
        View {
            browsing: true,
            has_browse_plugin: true,
            browse_heading: "작품 탐색".into(),
            browse_mood: "idle",
            browse_status: "empty".into(),
            ..View::default()
        },
        20,
    );
    assert_tab_cycle_accesskit_valid(
        "browse_error",
        View {
            browsing: true,
            has_browse_plugin: true,
            browse_heading: "Source A".into(),
            browse_search: true,
            browse_mood: "error",
            browse_status: "error".into(),
            ..View::default()
        },
        20,
    );
    assert_tab_cycle_accesskit_valid(
        "menu_open",
        View {
            menu_open: true,
            ..media_view()
        },
        28,
    );
    assert_tab_cycle_accesskit_valid(
        "context_menu_no_browse",
        View {
            context_menu: Some((40.0, 40.0)),
            has_browse_plugin: false,
            ..media_view()
        },
        40,
    );
    assert_tab_cycle_accesskit_valid(
        "context_menu_with_browse",
        View {
            context_menu: Some((40.0, 40.0)),
            has_browse_plugin: true,
            ..media_view()
        },
        40,
    );
    assert_tab_cycle_accesskit_valid(
        "menu_open_no_media",
        View {
            menu_open: true,
            ..View::default()
        },
        20,
    );
    assert_tab_cycle_accesskit_valid(
        "context_menu_no_media",
        View {
            context_menu: Some((40.0, 40.0)),
            ..View::default()
        },
        32,
    );
}

#[test]
fn dynamic_transitions_preserve_valid_accesskit_focus_on_tab_traversal() {
    let mut view = View {
        playlist: sample_playlist(),
        ..View::default()
    };
    let (_, mut doc) = Session::mount(&view).unwrap();
    let vp = doc.viewport.clone();
    let update = |doc: &mut meari_native::infrastructure::document::InteractiveDocument,
                  view: &View| {
        doc.update_module_props(meari_props(view)).unwrap();
        doc.renderer.rasterize(&vp).unwrap();
    };

    update(&mut doc, &view);
    step_cycle(&mut doc, "transition_start", 12);

    view.has_media = true;
    view.playing = true;
    view.current = Some(0);
    view.controls_visible = true;
    update(&mut doc, &view);
    doc.renderer.document.clear_focus();
    step_cycle(&mut doc, "transition_watch", 16);

    view.fullscreen = true;
    update(&mut doc, &view);
    doc.renderer.document.clear_focus();
    step_cycle(&mut doc, "transition_fullscreen_visible", 16);

    view.controls_visible = false;
    update(&mut doc, &view);
    doc.renderer.document.clear_focus();
    step_cycle(&mut doc, "transition_fullscreen_hidden", 16);

    view.fullscreen = false;
    view.controls_visible = true;
    view.studio.open = true;
    for ws in [
        kinekino_core::studio::StudioWorkspace::Overview,
        kinekino_core::studio::StudioWorkspace::Queue,
        kinekino_core::studio::StudioWorkspace::Models,
        kinekino_core::studio::StudioWorkspace::Export,
    ] {
        view.studio.workspace = ws;
        update(&mut doc, &view);
        doc.renderer.document.clear_focus();
        step_cycle(&mut doc, &format!("studio_{ws:?}"), 24);
    }
}
