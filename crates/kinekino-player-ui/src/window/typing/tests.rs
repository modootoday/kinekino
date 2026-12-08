use super::*;
use crate::controller::Controller;
use crate::session::{Session, activate, meari_props};
use crate::texture::VideoTexture;
use kinekino_core::playback::{RgbaFrame, VideoSurface};
use kinekino_core::port::error::PortResult;
use meari_native::application::Renderer;
use meari_native::infrastructure::native_host::NativeDocumentHandle;

struct DummyEngine;
impl VideoSurface for DummyEngine {
    fn frame_ready(&mut self) -> PortResult<bool> {
        Ok(false)
    }
    fn render(&mut self, _: &mut RgbaFrame) -> PortResult<()> {
        Ok(())
    }
}
impl Engine for DummyEngine {
    fn begin_load(&mut self, _: &str, _: f64) -> PortResult<()> {
        Ok(())
    }
    fn load_ready(&mut self) -> PortResult<bool> {
        Ok(true)
    }
    fn command(&mut self, _: &[&str]) -> PortResult<()> {
        Ok(())
    }
    fn property(&mut self, _: &str) -> Option<f64> {
        None
    }
    fn text(&mut self, _: &str) -> Option<String> {
        None
    }
}

struct SharedHarness {
    shared: Shared<DummyEngine>,
}

impl SharedHarness {
    fn new(view: View) -> Self {
        let (session, mut doc) = Session::mount_with(&view, None).unwrap();
        doc.update_module_props(meari_props(&view)).unwrap();
        let mut focus = FocusTracker::default();
        sync_focus(&mut doc, &view, &mut focus);
        let handle = NativeDocumentHandle::new(doc, 1).unwrap();
        let mut controller = Controller::new(DummyEngine);
        controller.view = view;
        Self {
            shared: Shared {
                controller,
                session,
                handle,
                texture: VideoTexture::default(),
                effects: Vec::new(),
                dirty: false,
                listing: 0,
                ready: false,
                capture: None,
                captured: false,
                failure: None,
                focus,
            },
        }
    }

    fn key(&mut self, mods: ModifiersState, code: KeyCode, pressed: bool) -> bool {
        let key = KeyInput {
            pressed,
            physical: PhysicalKey::Code(code),
            plain: None,
            logical: None,
            repeat: false,
        };
        let suppressed = self.shared.suppress_key(mods, key);
        if !suppressed && pressed && code == KeyCode::Tab {
            let stamp = self.shared.handle.stamp().unwrap();
            self.shared
                .handle
                .try_reproject(&stamp, |doc| -> Result<(), String> {
                    if mods.shift_key() {
                        doc.renderer.document.focus_prev_node();
                    } else {
                        doc.renderer.document.focus_next_node();
                    }
                    Ok(())
                })
                .unwrap();
        }
        self.shared.collect();
        self.reproject();
        suppressed
    }

    fn reproject(&mut self) {
        let props = self
            .shared
            .dirty
            .then(|| self.shared.session.props(&self.shared.controller.view));
        self.shared.dirty = false;
        let (view, focus, dirty) = (
            &self.shared.controller.view,
            &mut self.shared.focus,
            &mut self.shared.dirty,
        );
        let stamp = self.shared.handle.stamp().unwrap();
        self.shared
            .handle
            .try_reproject(&stamp, |doc| -> Result<(), String> {
                if let Some(props) = props {
                    doc.update_module_props(props)?;
                }
                *dirty |= sync_focus(doc, view, focus);
                Ok(())
            })
            .unwrap();
    }

    fn focused(&self) -> Option<String> {
        self.shared.handle.try_with(focused_id).unwrap()
    }

    fn focus(&self, id: &str) {
        let stamp = self.shared.handle.stamp().unwrap();
        let (ok, _) = self
            .shared
            .handle
            .try_reproject(&stamp, |doc| Ok::<bool, String>(focus_id(doc, id)))
            .unwrap();
        assert!(ok);
    }
}

struct Harness(View, InteractiveDocument, FocusTracker);
impl Harness {
    fn new(view: View) -> Self {
        let (_, mut doc) = Session::mount_with(&view, None).unwrap();
        doc.update_module_props(meari_props(&view)).unwrap();
        let mut tracker = FocusTracker::default();
        sync_focus(&mut doc, &view, &mut tracker);
        Self(view, doc, tracker)
    }
    fn sync(&mut self, mutate: impl FnOnce(&mut View)) {
        mutate(&mut self.0);
        self.1.update_module_props(meari_props(&self.0)).unwrap();
        sync_focus(&mut self.1, &self.0, &mut self.2);
    }
    fn valid(&mut self) {
        let vp = self.1.viewport.clone();
        self.1.renderer.rasterize(&vp).unwrap();
        let u = self.1.renderer.document.build_accessibility_tree();
        assert!(
            u.nodes.iter().any(|(id, _)| *id == u.focus),
            "AccessKit focused {:?} (dom {:?}) missing",
            u.focus,
            focused_id(&self.1)
        );
    }
    fn hide(&mut self, focus: &str, mutate: impl FnOnce(&mut View)) {
        assert!(focus_id(&mut self.1, focus));
        assert_eq!(focused_id(&self.1).as_deref(), Some(focus));
        self.sync(mutate);
        assert_ne!(focused_id(&self.1).as_deref(), Some(focus));
        self.valid();
    }
}

fn browse_view(search: bool, more: bool, mood: &'static str, rows: &[&str]) -> View {
    View {
        browsing: true,
        browse_heading: "샘플 소스 A".into(),
        browse_rows: rows.iter().map(|s| (*s).to_owned()).collect(),
        browse_search: search,
        browse_more: more,
        browse_status: if mood == "error" { "연결 실패" } else { "" }.into(),
        browse_mood: mood,
        ..View::default()
    }
}

fn base_view(browse_plugin: bool, media: bool) -> View {
    View {
        has_browse_plugin: browse_plugin,
        has_media: media,
        controls_visible: true,
        ..View::default()
    }
}

#[test]
fn context_menu_tab_and_shift_tab_step_once_with_and_without_media() {
    for (media, expected_next) in [(true, "ctxPlayPause"), (false, "ctxAutoNext")] {
        let mut v = base_view(false, media);
        v.context_menu = Some((40.0, 40.0));
        let mut h = SharedHarness::new(v);
        assert_eq!(h.focused().as_deref(), Some("ctxOpen"));
        let suppressed = h.key(ModifiersState::empty(), KeyCode::Tab, true);
        assert_eq!(
            h.focused().as_deref(),
            Some(expected_next),
            "Tab with has_media={media} must advance 1 item"
        );
        assert!(suppressed, "menu Tab must not reach driver");
        assert!(h.key(ModifiersState::empty(), KeyCode::Tab, false));
        let shift_suppressed = h.key(ModifiersState::SHIFT, KeyCode::Tab, true);
        assert_eq!(
            h.focused().as_deref(),
            Some("ctxOpen"),
            "Shift+Tab with has_media={media} must step back 1 item"
        );
        assert!(shift_suppressed, "menu Shift+Tab must not reach driver");
    }
}

#[test]
fn more_menu_tab_and_shift_tab_step_once_with_and_without_media() {
    for media in [true, false] {
        let mut v = base_view(false, media);
        v.menu_open = true;
        let mut h = SharedHarness::new(v);
        assert_eq!(h.focused().as_deref(), Some("menuOpen"));
        let suppressed = h.key(ModifiersState::empty(), KeyCode::Tab, true);
        assert_eq!(
            h.focused().as_deref(),
            Some("menuEpisodes"),
            "more menu Tab with has_media={media} must advance 1 item"
        );
        assert!(suppressed, "more menu Tab must not reach driver");
        assert!(h.key(ModifiersState::empty(), KeyCode::Tab, true));
        assert_eq!(h.focused().as_deref(), Some("menuFullscreen"));
        assert!(h.key(ModifiersState::SHIFT, KeyCode::Tab, true));
        assert_eq!(h.focused().as_deref(), Some("menuEpisodes"));
    }
}

#[test]
fn key_suppression_isolates_menu_keys_from_text_typing_and_player_shortcuts() {
    let mut h = SharedHarness::new(browse_view(true, false, "", &["Work 0"]));
    assert_eq!(h.focused().as_deref(), Some("browseQuery"));
    // Typing in search input must reach the document (including Space, arrows, Tab).
    for code in [KeyCode::Space, KeyCode::ArrowDown, KeyCode::Tab] {
        assert!(!h.key(ModifiersState::empty(), code, true));
        assert!(!h.key(ModifiersState::empty(), code, false));
    }

    let mut h = SharedHarness::new(base_view(false, true));
    h.focus("playPause");
    // Outside menus & text inputs: Tab traverses DOM, Space/Up/Down stay player-only, Shift+F10 opens context menu.
    assert!(!h.key(ModifiersState::empty(), KeyCode::Tab, true));
    for code in [KeyCode::Space, KeyCode::ArrowUp, KeyCode::ArrowDown] {
        assert!(h.key(ModifiersState::empty(), code, true));
        assert!(h.key(ModifiersState::empty(), code, false));
    }
    assert!(h.key(ModifiersState::SHIFT, KeyCode::F10, true));
    assert_eq!(h.focused().as_deref(), Some("ctxOpen"));
    // Open menu suppresses driver forwarding for navigation & activation keys.
    for code in [
        KeyCode::Tab,
        KeyCode::ArrowDown,
        KeyCode::ArrowUp,
        KeyCode::Home,
        KeyCode::End,
    ] {
        let mut mh = SharedHarness::new(View {
            menu_open: true,
            ..base_view(false, true)
        });
        assert!(mh.key(ModifiersState::empty(), code, true));
        assert!(mh.key(ModifiersState::empty(), code, false));
    }
    for code in [KeyCode::Space, KeyCode::Enter, KeyCode::Escape] {
        let mut mh = SharedHarness::new(View {
            menu_open: true,
            ..base_view(false, true)
        });
        assert!(mh.key(ModifiersState::empty(), code, true));
    }
}

#[test]
fn menu_focus_navigates_wraps_with_tab_and_restores_on_close() {
    let mut view = base_view(false, true);
    let (mut session, mut doc) = Session::mount(&view).unwrap();
    focus_id(&mut doc, "more");
    let mut tracker = FocusTracker::default();
    view.menu_open = true;
    doc.update_module_props(meari_props(&view)).unwrap();
    sync_focus(&mut doc, &view, &mut tracker);
    assert!(
        focused_id(&doc).as_deref() == Some("menuOpen") && tracker.prior.as_deref() == Some("more")
    );
    for (mv, exp) in [
        (MenuMove::Next, "menuEpisodes"),
        (MenuMove::Last, "menuFullscreen"),
        (MenuMove::Next, "menuOpen"),
        (MenuMove::Prev, "menuFullscreen"),
        (MenuMove::First, "menuOpen"),
    ] {
        assert!(step_menu_focus(&mut doc, "menu", mv));
        assert_eq!(focused_id(&doc).as_deref(), Some(exp));
    }
    let id = focused_menu_item_id(&doc, "menu").unwrap();
    activate(&mut doc, &id).unwrap();
    assert_eq!(session.commands(&doc).unwrap(), vec![Command::Open]);
    let restore = tracker.prior.take().unwrap();
    assert!(focus_id(&mut doc, &restore) && focused_id(&doc).as_deref() == Some("more"));
}

#[test]
fn context_menu_navigation_skips_hidden_and_disabled_items() {
    let mut v = base_view(false, false);
    v.context_menu = Some((40.0, 40.0));
    let mut doc = Harness::new(v).1;
    assert_eq!(focused_id(&doc).as_deref(), Some("ctxOpen"));
    assert!(step_menu_focus(&mut doc, "contextMenu", MenuMove::Next));
    assert_eq!(focused_id(&doc).as_deref(), Some("ctxAutoNext"));
    assert!(step_menu_focus(&mut doc, "contextMenu", MenuMove::Last));
    assert_eq!(focused_id(&doc).as_deref(), Some("ctxFullscreen"));
}

#[test]
fn browse_error_focuses_recovery_action_and_keeps_accesskit_valid() {
    let mut h = Harness::new(browse_view(true, false, "error", &[]));
    assert_eq!(focused_id(&h.1).as_deref(), Some("browseRetry"));
    h.valid();
}

#[test]
fn browse_error_transition_while_browsing_moves_focus_off_collapsed_query() {
    let mut h = Harness::new(browse_view(true, false, "", &["Work 0"]));
    assert_eq!(focused_id(&h.1).as_deref(), Some("browseQuery"));
    h.sync(|v| {
        v.browse_rows.clear();
        v.browse_status = "연결 실패".into();
        v.browse_mood = "error";
    });
    assert_eq!(focused_id(&h.1).as_deref(), Some("browseRetry"));
    h.valid();
}

#[test]
fn closing_menu_without_escape_clears_stale_prior_and_hidden_focus() {
    let mut h = Harness::new(base_view(true, false));
    focus_id(&mut h.1, "more");
    h.sync(|v| v.menu_open = true);
    assert!(
        focused_id(&h.1).as_deref() == Some("menuOpen") && h.2.prior.as_deref() == Some("more")
    );
    h.sync(|v| v.menu_open = false);
    assert_eq!(h.2.prior, None);
    h.valid();
}

#[test]
fn browse_more_hidden_on_final_page_moves_focus_and_keeps_accesskit_valid() {
    let mut h = Harness::new(browse_view(true, true, "", &["Work 0"]));
    h.hide("browseMore", |v| {
        v.browse_rows.push("Work 1".into());
        v.browse_more = false;
    });
}

#[test]
fn browse_layout_hidden_on_return_to_sources_moves_focus_and_keeps_accesskit_valid() {
    let mut h = Harness::new(browse_view(true, false, "", &["Work 0"]));
    h.hide("browseLayout", |v| {
        v.browse_search = false;
        v.browse_heading = "작품 탐색".into();
        v.browse_rows = vec!["샘플 소스 A".into()];
    });
}

#[test]
fn start_open_hidden_when_media_opens_clears_focus_and_keeps_accesskit_valid() {
    let mut h = Harness::new(base_view(true, false));
    h.hide("open", |v| {
        v.has_media = true;
        v.playing = true;
        v.title = "Episode 1".into();
    });
}

#[test]
fn panel_hidden_by_close_or_fullscreen_clears_focus_and_keeps_accesskit_valid() {
    let ep = crate::source::PlaylistItem {
        number: "01".into(),
        title: "Ep 1".into(),
    };
    let mut v = base_view(false, true);
    v.panel_open = true;
    v.current = Some(0);
    v.playlist.push(ep);
    let mut h = Harness::new(v);
    h.hide("panelClose", |v| v.panel_open = false);
    h.sync(|v| v.panel_open = true);
    h.hide("ep0", |v| v.fullscreen = true);
}

#[test]
fn hidden_transport_skip_offer_and_chrome_clear_focus_and_keep_accesskit_valid() {
    let mut v = base_view(false, true);
    v.skip_offer = true;
    let mut h = Harness::new(v);
    h.hide("playPause", |v| v.controls_visible = false);
    h.sync(|v| v.controls_visible = true);
    h.hide("fullscreen", |v| v.controls_visible = false);
    h.sync(|v| v.controls_visible = true);
    h.hide("skipSegment", |v| v.skip_offer = false);
    h.hide("close", |v| v.fullscreen = true);
}

#[test]
fn studio_enter_exit_restores_prior_focus_and_isolates_player_shortcuts() {
    let mut v = base_view(false, true);
    v.studio.open = false;
    let mut h = SharedHarness::new(v);
    h.focus("studioEntry");
    h.shared.run(Command::EnterStudio);
    h.reproject();
    assert!(h.shared.controller.view.studio.open);
    assert_eq!(h.focused().as_deref(), Some("studioNavSEG"));

    // Viewing playback Space shortcut must NOT trigger PlayPause while in Studio.
    assert!(!h.key(ModifiersState::empty(), KeyCode::Space, true));
    assert!(!h.shared.controller.view.playing);

    // Esc exits Studio (when inspector is closed) and restores #studioEntry.
    h.shared.controller.view.studio.inspector_open = false;
    h.reproject();
    assert!(h.key(ModifiersState::empty(), KeyCode::Escape, true));
    assert!(!h.shared.controller.view.studio.open);
    assert_eq!(h.focused().as_deref(), Some("studioEntry"));
}

#[test]
fn ime_composition_suppresses_enter_escape_and_defers_prop_patch() {
    let mut h = SharedHarness::new(browse_view(true, false, "", &["Work 0"]));
    assert_eq!(h.focused().as_deref(), Some("browseQuery"));

    // Start Korean IME preedit ("ㅎ") in DOM text editor without updating React queryAt state.
    h.shared
        .on_ime(&winit::event::Ime::Preedit("ㅎ".into(), Some((0, 1))));
    let stamp = h.shared.handle.stamp().unwrap();
    h.shared
        .handle
        .try_reproject(&stamp, |doc| -> Result<(), String> {
            let dom = &mut doc.renderer.document;
            let nid = dom.get_element_by_id("browseQuery").unwrap();
            dom.get_node_mut(nid)
                .unwrap()
                .element_data_mut()
                .unwrap()
                .text_input_data_mut()
                .unwrap()
                .editor
                .set_text("ㅎ");
            Ok(())
        })
        .unwrap();

    // Background dirty commit while composing must NOT clobber the preedit!
    h.shared.dirty = true;
    let props = h.shared.take_commit_props();
    assert!(
        props.is_none(),
        "props update must defer during IME preedit"
    );
    h.shared
        .handle
        .try_with(|doc| {
            let dom = &doc.renderer.document;
            let nid = dom.get_element_by_id("browseQuery").unwrap();
            let text = dom
                .get_node(nid)
                .unwrap()
                .element_data()
                .unwrap()
                .text_input_data()
                .unwrap()
                .editor
                .text()
                .to_string();
            assert_eq!(text, "ㅎ");
        })
        .unwrap();

    // Enter and Escape during IME composition must NOT submit search or exit browse.
    assert!(!h.key(ModifiersState::empty(), KeyCode::Enter, true));
    assert!(h.shared.controller.view.browsing);
    assert_eq!(h.shared.controller.view.browse_heading, "샘플 소스 A");
    assert!(!h.key(ModifiersState::empty(), KeyCode::Escape, true));
    assert!(h.shared.controller.view.browsing);

    // Commit ("한") clears ime_composing and marks deferred props dirty for flush.
    h.shared.on_ime(&winit::event::Ime::Commit("한".into()));
    assert!(!h.shared.focus.ime_composing);
    assert!(
        h.shared.dirty,
        "deferred props must flush after Ime::Commit"
    );

    // Disabled / Focused(false) clears ime_composing cleanly.
    h.shared
        .on_ime(&winit::event::Ime::Preedit("ㄱ".into(), None));
    assert!(h.shared.focus.ime_composing);
    h.shared.clear_ime();
    assert!(!h.shared.focus.ime_composing);
}

#[test]
fn ime_blur_via_sync_focus_flushes_deferred_props() {
    let mut h = SharedHarness::new(browse_view(true, false, "", &["Work 0"]));
    assert_eq!(h.focused().as_deref(), Some("browseQuery"));
    h.shared
        .on_ime(&winit::event::Ime::Preedit("ㅎ".into(), Some((0, 1))));
    h.shared.dirty = true;
    assert!(h.shared.take_commit_props().is_none());
    assert!(h.shared.focus.deferred_props);
    assert!(!h.shared.dirty);

    // In-window blur during active IME (error mood moves focus from browseQuery to browseRetry)
    // must clear ime_composing AND flush deferred_props into dirty = true.
    h.shared.controller.view.browse_rows.clear();
    h.shared.controller.view.browse_status = "연결 실패".into();
    h.shared.controller.view.browse_mood = "error";
    h.reproject();

    assert_ne!(h.focused().as_deref(), Some("browseQuery"));
    assert!(!h.shared.focus.ime_composing);
    assert!(!h.shared.focus.deferred_props);
    assert!(
        h.shared.dirty,
        "deferred_props must flip dirty to true when sync_focus blurs text input"
    );
    assert!(h.shared.take_commit_props().is_some());

    // Direct DOM blur (e.g. pointer/Tab inside driver.window_event) without reproject also flushes.
    h.focus("browseQuery");
    h.shared
        .on_ime(&winit::event::Ime::Preedit("ㄱ".into(), Some((0, 1))));
    h.shared.dirty = true;
    assert!(h.shared.take_commit_props().is_none());
    h.focus("browseSearch");
    h.shared.sync_ime_blur();
    assert!(!h.shared.focus.ime_composing);
    assert!(!h.shared.focus.deferred_props);
    assert!(h.shared.dirty);
}
