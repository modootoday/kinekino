//! Right-click menu (ADR 20261105161614): open at the pointer, move, close rules,
//! groups wired to M1 commands (M2-3), placement inside the window.
use super::folder;
use super::support::FakeEngine;
use kinekino_player_ui::{
    CONTEXT_MENU_SIZE, Command, ContextPlacement, Controller, Effect, SEEK_STEP_1, SEEK_STEP_2,
    Session, activate, context_anchor, context_layout, meari_props,
};
use meari_native::application::Renderer;
use std::time::{Duration, Instant};

#[test]
fn right_click_opens_moves_and_other_commands_close_it() {
    let mut c = Controller::new(FakeEngine::default());
    assert_eq!(c.view.context_menu, None);
    c.view.menu_open = true;
    assert_eq!(c.apply(Command::ContextMenu(100.0, 80.0)), None);
    assert_eq!(c.view.context_menu, Some((100.0, 80.0)));
    assert!(!c.view.menu_open, "the ⋮ menu closes");
    c.apply(Command::ContextMenu(300.0, 200.0));
    assert_eq!(
        c.view.context_menu,
        Some((300.0, 200.0)),
        "a second right-click moves it"
    );
    c.apply(Command::Mute);
    assert_eq!(c.view.context_menu, None, "any other command closes it");
    c.apply(Command::ContextMenu(10.0, 10.0));
    c.apply(Command::More);
    assert!(
        c.view.menu_open && c.view.context_menu.is_none(),
        "⋮ replaces it"
    );
    c.apply(Command::ContextMenu(10.0, 10.0));
    c.apply(Command::CloseMenu);
    assert!(!c.view.menu_open && c.view.context_menu.is_none());
    c.apply(Command::More);
    c.apply(Command::CloseMenu);
    assert!(!c.view.menu_open, "CloseMenu closes the ⋮ menu too");
}

#[test]
fn esc_closes_only_the_context_menu_first() {
    let (dir, files) = folder("ctx-esc");
    let mut c = Controller::new(FakeEngine::default());
    c.open(&files[0]);
    c.view.fullscreen = true;
    c.apply(Command::ContextMenu(50.0, 50.0));
    assert_eq!(c.apply(Command::ExitFullscreen), None);
    assert!(c.view.fullscreen && c.view.context_menu.is_none());
    assert_eq!(
        c.apply(Command::ExitFullscreen),
        Some(Effect::Fullscreen(false))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_open_context_menu_keeps_fullscreen_controls_visible() {
    let (dir, files) = folder("ctx-idle");
    let mut c = Controller::new(FakeEngine::default());
    c.open(&files[0]);
    c.apply(Command::ToggleFullscreen);
    c.view.playing = true;
    c.view.status.clear();
    c.apply(Command::ContextMenu(50.0, 50.0));
    let later = Instant::now() + Duration::from_secs(60);
    c.idle(later);
    assert!(c.view.controls_visible, "no auto-hide under an open menu");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_anchor_stays_inside_the_window() {
    let w = CONTEXT_MENU_SIZE.0;
    let view = (1280.0, 900.0);
    assert_eq!(context_anchor((100.0, 50.0), view), (100.0, 50.0));
    let bottom_right = context_anchor((1200.0, 800.0), view);
    assert!(
        bottom_right.0 <= 1200.0 - w + 0.5 && bottom_right.1 >= 36.0,
        "near bottom-right flips left & up within safe bounds: {bottom_right:?}"
    );
    assert_eq!(
        context_anchor((100.0, 100.0), (200.0, 200.0)),
        (8.0, 36.0),
        "a window smaller than the menu pins it inside safe margins"
    );
}

#[test]
fn context_layout_clamps_viewport_and_safe_margins_at_960x540_and_1280x720() {
    // 960x540 windowed with controls visible: top >= 36, bottom <= 540 - 97 = 443, max_height == 407
    let small = context_layout((500.0, 300.0), (960.0, 540.0), false, true);
    assert_eq!(
        small,
        ContextPlacement {
            left: 500.0,
            top: 36.0,
            max_height: 407.0,
        }
    );
    assert!(small.top >= 36.0 && small.top + small.max_height <= 540.0 - 97.0);

    // Near right edge flips left and clamps inside [8, viewport.0 - 280 - 8]
    let right = context_layout((920.0, 100.0), (960.0, 540.0), false, true);
    assert_eq!(right.left, 920.0 - 280.0);
    assert!(right.left >= 8.0 && right.left + 280.0 <= 960.0 - 8.0);

    // 1280x720 windowed with controls visible: top >= 36, bottom <= 720 - 97 = 623, max_height == 587
    let hd = context_layout((500.0, 180.0), (1280.0, 720.0), false, true);
    assert_eq!(
        hd,
        ContextPlacement {
            left: 500.0,
            top: 36.0,
            max_height: 587.0,
        }
    );
    assert!(hd.top >= 36.0 && hd.top + hd.max_height <= 720.0 - 97.0);

    // 1920x1080 right-click near bottom clamps upward so bottom clears 89px transport + 8px gap
    let fhd_bottom = context_layout((960.0, 1040.0), (1920.0, 1080.0), false, true);
    assert_eq!(
        fhd_bottom,
        ContextPlacement {
            left: 960.0,
            top: 303.0,
            max_height: 680.0,
        }
    );
    assert!(fhd_bottom.top >= 36.0 && fhd_bottom.top + fhd_bottom.max_height <= 1080.0 - 97.0);

    // Shift+F10 centered press across all three viewport sizes stays inside safe bounds
    for (vw, vh) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
        let centered = context_layout((vw / 2.0, vh / 2.0), (vw, vh), false, true);
        assert!(
            centered.top >= 36.0 && centered.top + centered.max_height <= vh - 97.0,
            "{vw}x{vh} centered placement {centered:?} invaded safe bounds"
        );
    }

    // Fullscreen without controls relaxes safe bounds to 8px
    let fs = context_layout((40.0, 2.0), (1280.0, 720.0), true, false);
    assert_eq!(fs.top, 8.0);
    assert_eq!(fs.max_height, 680.0);
}

#[test]
fn context_items_map_to_existing_commands_and_lay_out_at_the_pointer() {
    let (dir, files) = folder("ctx-items");
    let mut c = Controller::new(FakeEngine::default());
    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    let viewport = doc.viewport.clone();
    let hidden = |doc: &meari_native::infrastructure::document::InteractiveDocument, sel: &str| {
        let base = &*doc.renderer.document;
        let id = base.query_selector(sel).unwrap().unwrap();
        let node = base.get_node(id).unwrap();
        node.attr(blitz_dom::local_name!("hidden")).is_some()
    };
    let disabled = |doc: &meari_native::infrastructure::document::InteractiveDocument,
                    sel: &str| {
        let base = &*doc.renderer.document;
        let id = base.query_selector(sel).unwrap().unwrap();
        let node = base.get_node(id).unwrap();
        node.attr(blitz_dom::local_name!("disabled")).is_some()
    };
    assert!(hidden(&doc, "#contextMenu"), "closed at start");
    c.apply(Command::ContextMenu(120.0, 90.0));
    doc.update_module_props(meari_props(&c.view)).unwrap();
    doc.renderer.rasterize(&viewport).unwrap();
    assert!(!hidden(&doc, "#contextMenu"));
    for id in ["#ctxPlayPause", "#ctxSubtitle", "#ctxAudio"] {
        assert!(disabled(&doc, id), "{id} needs media");
    }
    assert!(!disabled(&doc, "#ctxOpen") && !disabled(&doc, "#ctxFullscreen"));
    {
        let base = &*doc.renderer.document;
        let id = base.query_selector("#contextMenu").unwrap().unwrap();
        let node = base.get_node(id).unwrap();
        let l = *node.final_layout();
        let (mut x, mut y) = (l.location.x, l.location.y);
        let mut parent = node.layout_parent.get();
        while let Some(p) = parent {
            let pn = base.get_node(p).unwrap();
            x += pn.final_layout().location.x;
            y += pn.final_layout().location.y;
            parent = pn.layout_parent.get();
        }
        eprintln!("context menu {x},{y} {}x{}", l.size.width, l.size.height);
        assert!(
            (x - 120.0).abs() <= 1.0 && (y - 90.0).abs() <= 1.0,
            "at the pointer"
        );
        let (w, h) = CONTEXT_MENU_SIZE;
        assert!(l.size.width <= w as f32 + 0.5 && l.size.height <= h as f32 + 0.5);
        assert!(l.size.height >= 6.0 * 32.0, "room for six groups");
        let groups: Vec<String> = base
            .query_selector_all("#contextMenu .kk-menu-heading")
            .unwrap()
            .into_iter()
            .map(|n| base.get_node(n).unwrap().text_content())
            .collect();
        assert_eq!(groups, ["열기", "재생", "구간", "자막", "오디오", "화면"]);
    }
    assert_eq!(
        click(&mut session, &mut doc, &mut c, "ctxOpen"),
        [Command::Open]
    );
    assert!(c.view.context_menu.is_none(), "an item closes the menu");
    // Media adds playlist rows, which are fixed per mount.
    c.open(&files[0]);
    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    for (id, command) in [
        ("ctxPlayPause", Command::PlayPause),
        ("ctxSubtitle", Command::CycleSubtitle),
        ("ctxAudio", Command::CycleAudio),
        ("ctxFullscreen", Command::ToggleFullscreen),
    ] {
        c.apply(Command::ContextMenu(10.0, 10.0));
        doc.update_module_props(meari_props(&c.view)).unwrap();
        assert_eq!(click(&mut session, &mut doc, &mut c, id), [command], "{id}");
        assert!(c.view.context_menu.is_none());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Activates `#id`, runs its commands through `c` and refreshes the props; the commands.
fn click(
    session: &mut Session,
    doc: &mut meari_native::infrastructure::document::InteractiveDocument,
    c: &mut Controller<FakeEngine>,
    id: &str,
) -> Vec<Command> {
    activate(doc, id).unwrap();
    let commands = session.commands(doc).unwrap();
    for command in commands.iter().cloned() {
        c.apply(command);
    }
    doc.update_module_props(meari_props(&c.view)).unwrap();
    commands
}

#[test]
fn m1_commands_map_from_context_menu_items() {
    let (dir, files) = folder("ctx-m1");
    let mut c = Controller::new(FakeEngine::default());
    c.open(&files[0]);
    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    let cases: &[(&str, Command)] = &[
        ("ctxPrevious", Command::Previous),
        ("ctxNext", Command::Next),
        ("ctxAutoNext", Command::ToggleAutoNext),
        ("ctxSpeedDown", Command::SpeedDown),
        ("ctxSpeedUp", Command::SpeedUp),
        ("ctxSpeedReset", Command::SpeedReset),
        ("ctxSeekBack5", Command::SeekBy(-SEEK_STEP_1)),
        ("ctxSeekFwd5", Command::SeekBy(SEEK_STEP_1)),
        ("ctxSeekBack30", Command::SeekBy(-SEEK_STEP_2)),
        ("ctxSeekFwd30", Command::SeekBy(SEEK_STEP_2)),
        ("ctxVolumeUp", Command::VolumeUp),
        ("ctxVolumeDown", Command::VolumeDown),
        ("ctxMute", Command::Mute),
        ("ctxMarkSkipStart", Command::MarkSkipStart),
        ("ctxMarkSkipEnd", Command::MarkSkipEnd),
        ("ctxSkipSegment", Command::SkipSegment),
        ("ctxClearSkip", Command::ClearSkip),
    ];
    for (id, command) in cases {
        c.apply(Command::ContextMenu(10.0, 10.0));
        doc.update_module_props(meari_props(&c.view)).unwrap();
        assert_eq!(
            click(&mut session, &mut doc, &mut c, id).as_slice(),
            std::slice::from_ref(command),
            "{id}"
        );
        assert!(c.view.context_menu.is_none(), "{id} closes the menu");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn m1_media_items_are_disabled_without_media_and_headings_include_skip() {
    let mut c = Controller::new(FakeEngine::default());
    let (_session, mut doc) = Session::mount(&c.view).unwrap();
    let viewport = doc.viewport.clone();
    let disabled = |doc: &meari_native::infrastructure::document::InteractiveDocument,
                    sel: &str| {
        let base = &*doc.renderer.document;
        let id = base.query_selector(sel).unwrap().unwrap();
        let node = base.get_node(id).unwrap();
        node.attr(blitz_dom::local_name!("disabled")).is_some()
    };
    c.apply(Command::ContextMenu(40.0, 40.0));
    doc.update_module_props(meari_props(&c.view)).unwrap();
    doc.renderer.rasterize(&viewport).unwrap();
    for id in [
        "#ctxPrevious",
        "#ctxNext",
        "#ctxSpeedDown",
        "#ctxSpeedUp",
        "#ctxSpeedReset",
        "#ctxSeekBack5",
        "#ctxSeekFwd5",
        "#ctxSeekBack30",
        "#ctxSeekFwd30",
        "#ctxMarkSkipStart",
        "#ctxMarkSkipEnd",
        "#ctxSkipSegment",
        "#ctxClearSkip",
        "#ctxPlayPause",
        "#ctxSubtitle",
        "#ctxAudio",
    ] {
        assert!(disabled(&doc, id), "{id} needs media");
    }
    for id in [
        "#ctxMute",
        "#ctxVolumeUp",
        "#ctxVolumeDown",
        "#ctxAutoNext",
        "#ctxFullscreen",
    ] {
        assert!(!disabled(&doc, id), "{id} stays enabled");
    }
    {
        let base = &*doc.renderer.document;
        let id = base.query_selector("#contextMenu").unwrap().unwrap();
        let node = base.get_node(id).unwrap();
        let l = *node.final_layout();
        eprintln!(
            "m1 context menu {}x{} (reservation {:?})",
            l.size.width, l.size.height, CONTEXT_MENU_SIZE
        );
        let (w, h) = CONTEXT_MENU_SIZE;
        assert!(
            l.size.width <= w as f32 + 0.5 && l.size.height <= h as f32 + 0.5,
            "laid-out menu must fit the reservation"
        );
        assert!(
            l.size.height > 360.0,
            "M2-3 grows past the M2-2 360px skeleton"
        );
        let groups: Vec<String> = base
            .query_selector_all("#contextMenu .kk-menu-heading")
            .unwrap()
            .into_iter()
            .map(|n| base.get_node(n).unwrap().text_content())
            .collect();
        assert_eq!(
            groups,
            ["열기", "재생", "구간", "자막", "오디오", "화면"],
            "flat groups including 구간"
        );
    }
}

/// Content must stay viewport-clamped and scrollable so the menu never invades the
/// top titlebar or bottom transport/seekbar at 960x540, 1280x720, or 1920x1080 while keeping all items reachable.
#[test]
fn context_menu_last_item_fits_inside_the_reserved_box() {
    let abs_y = |base: &blitz_dom::BaseDocument, sel: &str| {
        let id = base.query_selector(sel).unwrap().unwrap();
        let node = base.get_node(id).unwrap();
        let l = *node.final_layout();
        let mut y = l.location.y;
        let mut parent = node.layout_parent.get();
        while let Some(p) = parent {
            let pn = base.get_node(p).unwrap();
            y += pn.final_layout().location.y;
            parent = pn.layout_parent.get();
        }
        (y, l.size)
    };

    for (vw, vh) in [(960u32, 540u32), (1280u32, 720u32), (1920u32, 1080u32)] {
        let cases = [
            (
                "right_click",
                context_layout((500.0, 180.0), (vw as f64, vh as f64), false, true),
                true,
            ),
            (
                "shift_f10",
                context_layout(
                    (vw as f64 / 2.0, vh as f64 / 2.0),
                    (vw as f64, vh as f64),
                    false,
                    true,
                ),
                true,
            ),
            (
                "near_bottom",
                context_layout(
                    (vw as f64 / 2.0, vh as f64 - 40.0),
                    (vw as f64, vh as f64),
                    false,
                    true,
                ),
                true,
            ),
            (
                "css_fallback",
                context_layout((500.0, 180.0), (vw as f64, vh as f64), false, true),
                false,
            ),
        ];
        for (mode, placed, with_inline_max_h) in cases {
            let mut c = Controller::new(FakeEngine::default());
            c.view.has_media = true;
            c.view.has_browse_plugin = true;
            c.view.playing = true;
            c.view.auto_next = true;
            c.apply(Command::ContextMenu(placed.left, placed.top));
            c.view.context_menu_max_height = with_inline_max_h.then_some(placed.max_height);
            let (_session, mut doc) = Session::mount(&c.view).unwrap();
            let viewport = meari_native::domain::Viewport {
                width: vw,
                height: vh,
                dark: true,
            };
            doc.viewport = viewport.clone();
            doc.update_module_props(meari_props(&c.view)).unwrap();
            doc.renderer.layout(&viewport, 0.0).unwrap();
            doc.renderer.rasterize(&viewport).unwrap();
            let base = &*doc.renderer.document;
            let (my, menu_size) = abs_y(base, "#contextMenu");
            let (transport_y, transport_size) = abs_y(base, "#transport");
            let (seek_y, seek_size) = abs_y(base, "#seek");
            eprintln!(
                "{vw}x{vh} ({mode}): menu_y={my} menu_h={} transport_y={transport_y} transport_h={} seek_y={seek_y} seek_h={}",
                menu_size.height, transport_size.height, seek_size.height
            );
            assert!(
                my >= 35.5,
                "{vw}x{vh} ({mode}): context menu top {my} overlaps 32px titlebar"
            );
            assert!(
                my + menu_size.height <= transport_y - 2.5,
                "{vw}x{vh} ({mode}): context menu bottom {} overlaps #transport top {transport_y}",
                my + menu_size.height
            );
            assert!(
                my + menu_size.height <= seek_y - 3.5,
                "{vw}x{vh} ({mode}): context menu bottom {} overlaps #seek top {seek_y}",
                my + menu_size.height
            );
            let max_expected_h = if with_inline_max_h {
                placed.max_height as f32
            } else {
                vh as f32 - 133.0
            };
            assert!(
                menu_size.width <= CONTEXT_MENU_SIZE.0 as f32 + 0.5
                    && menu_size.height <= max_expected_h + 0.5,
                "{vw}x{vh} ({mode}): menu box {menu_size:?} exceeds clamped max_height {max_expected_h}"
            );
            let last_id = base.query_selector("#ctxFullscreen").unwrap().unwrap();
            let last = base.get_node(last_id).unwrap();
            assert!(last.final_layout().size.height > 0.0);
            let auto_next = base
                .get_node(base.query_selector("#ctxAutoNext").unwrap().unwrap())
                .unwrap();
            assert_eq!(
                auto_next.attr(blitz_dom::local_name!("aria-checked")),
                Some("true")
            );
        }
    }
}
