//! Keyboard routing: text field typing, menu/contextMenu arrow/Tab/Esc navigation with
//! focus trap and restoration, logical-key shortcut fallback, and browse scroll reset.
use super::Shared;
use crate::keys::{logical_key_code, shortcut_event};
use crate::menu::context_layout;
use crate::port::Engine;
use crate::session::{Command, path_of};
use crate::source::View;
use blitz_dom::{NodeId, local_name};
use meari_native::domain::widgets::Action;
use meari_native::infrastructure::document::InteractiveDocument;
use winit::event::KeyEvent;
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};

#[derive(Clone, Copy)]
pub(super) enum MenuMove {
    Next,
    Prev,
    First,
    Last,
}

#[derive(Default)]
pub(super) struct FocusTracker {
    prior: Option<String>,
    pending_focus: Option<String>,
    pending_menu_move: Option<MenuMove>,
    browsing: bool,
    error_empty: bool,
    menu: bool,
    context: bool,
}

fn effective_code(key: &KeyEvent) -> Option<KeyCode> {
    match key.physical_key {
        PhysicalKey::Code(c) => Some(c),
        _ => logical_key_code(&key.key_without_modifiers)
            .or_else(|| logical_key_code(&key.logical_key)),
    }
}

fn focused_id(doc: &InteractiveDocument) -> Option<String> {
    let dom = &*doc.renderer.document;
    let id = dom.get_focussed_node_id()?;
    dom.get_node(id)?.attr(local_name!("id")).map(str::to_owned)
}

fn focus_id(doc: &mut InteractiveDocument, id: &str) -> bool {
    let dom = &mut doc.renderer.document;
    let Some(node_id) = dom.get_element_by_id(id) else {
        return false;
    };
    dom.set_focus_to(node_id)
}

fn menu_items(doc: &InteractiveDocument, menu_id: &str) -> Vec<(NodeId, String)> {
    let dom = &*doc.renderer.document;
    let Ok(nodes) = dom.query_selector_all(&format!("#{menu_id} [role=\"menuitem\"]")) else {
        return Vec::new();
    };
    nodes
        .into_iter()
        .filter_map(|nid| {
            let n = dom.get_node(nid)?;
            if n.attr(local_name!("hidden")).is_some() || n.attr(local_name!("disabled")).is_some()
            {
                return None;
            }
            let id = n.attr(local_name!("id"))?.to_owned();
            Some((nid, id))
        })
        .collect()
}

fn focus_first_menu_item(doc: &mut InteractiveDocument, menu_id: &str) -> bool {
    let items = menu_items(doc, menu_id);
    if let Some((nid, _)) = items.first() {
        doc.renderer.document.set_focus_to(*nid)
    } else {
        false
    }
}

fn step_menu_focus(doc: &mut InteractiveDocument, menu_id: &str, mv: MenuMove) -> bool {
    let items = menu_items(doc, menu_id);
    if items.is_empty() {
        return false;
    }
    let current = doc.renderer.document.get_focussed_node_id();
    let pos = current.and_then(|cid| items.iter().position(|(nid, _)| *nid == cid));
    let target = match mv {
        MenuMove::First => 0,
        MenuMove::Last => items.len() - 1,
        MenuMove::Next => pos.map_or(0, |i| (i + 1) % items.len()),
        MenuMove::Prev => pos.map_or(items.len() - 1, |i| (i + items.len() - 1) % items.len()),
    };
    doc.renderer.document.set_focus_to(items[target].0);
    true
}

fn focused_menu_item_id(doc: &InteractiveDocument, menu_id: &str) -> Option<String> {
    let current = doc.renderer.document.get_focussed_node_id()?;
    menu_items(doc, menu_id)
        .into_iter()
        .find(|(nid, _)| *nid == current)
        .map(|(_, id)| id)
}

fn node_hidden_or_disabled(dom: &blitz_dom::BaseDocument, id: NodeId) -> bool {
    let Some(node) = dom.get_node(id) else {
        return true;
    };
    if node.attr(local_name!("disabled")).is_some()
        || node.attr(local_name!("aria-disabled")) == Some("true")
    {
        return true;
    }
    let hidden_class = |c: &str| {
        matches!(
            c,
            "kk-off" | "kk-collapsed" | "aw-controls-hidden" | "aw-episodes-closed"
        )
    };
    let mut cur = Some(id);
    while let Some(nid) = cur {
        let Some(anc) = dom.get_node(nid) else {
            return true;
        };
        if anc.attr(local_name!("hidden")).is_some()
            || anc.attr(local_name!("aria-hidden")) == Some("true")
            || anc.attr(local_name!("inert")).is_some()
            || anc
                .attr(local_name!("class"))
                .is_some_and(|cs| cs.split_ascii_whitespace().any(hidden_class))
            || anc.primary_styles().is_some_and(|s| {
                s.clone_display().is_none()
                    || matches!(
                        dom.resolved_style_value(nid, "visibility").as_str(),
                        "hidden" | "collapse"
                    )
            })
        {
            return true;
        }
        cur = anc.parent;
    }
    false
}

fn focus_browse_target(doc: &mut InteractiveDocument, view: &View) {
    let error_empty = view.browse_rows.is_empty() && view.browse_mood == "error";
    if view.browse_search && !error_empty {
        focus_id(doc, "browseQuery");
    } else if error_empty {
        if !focus_id(doc, "browseRetry") {
            focus_id(doc, "browseBack");
        }
    } else {
        focus_id(
            doc,
            if view.browse_rows.is_empty() {
                "browseBack"
            } else {
                "br0"
            },
        );
    }
}

fn sync_menu_focus(doc: &mut InteractiveDocument, view: &View, tracker: &mut FocusTracker) {
    let context_open = view.context_menu.is_some();
    let menu_closed = (!view.menu_open && tracker.menu) || (!context_open && tracker.context);
    if menu_closed {
        tracker.prior = None;
        if tracker.pending_focus.is_none()
            && focused_id(doc)
                .as_deref()
                .is_some_and(|id| id.starts_with("menu") || id.starts_with("ctx"))
        {
            doc.renderer.document.clear_focus();
        }
    }
    if view.menu_open && !tracker.menu {
        if tracker.prior.is_none() {
            tracker.prior = focused_id(doc).or_else(|| Some("more".to_owned()));
        }
        focus_first_menu_item(doc, "menu");
    } else if context_open && !tracker.context {
        if tracker.prior.is_none() {
            tracker.prior = focused_id(doc);
        }
        focus_first_menu_item(doc, "contextMenu");
    }
    tracker.menu = view.menu_open;
    tracker.context = context_open;
}

fn sync_browse_focus(doc: &mut InteractiveDocument, view: &View, tracker: &mut FocusTracker) {
    let context_open = view.context_menu.is_some();
    let error_empty = view.browse_rows.is_empty() && view.browse_mood == "error";
    if (view.browsing && !tracker.browsing)
        || (view.browsing
            && !view.menu_open
            && !context_open
            && error_empty
            && !tracker.error_empty)
    {
        if !tracker.browsing && tracker.prior.is_none() {
            tracker.prior = focused_id(doc).or_else(|| Some("browse".to_owned()));
        }
        focus_browse_target(doc, view);
    } else if !view.browsing && tracker.browsing {
        let fallback = if view.has_browse_plugin {
            "browse"
        } else {
            "open"
        };
        let target = tracker.prior.take().unwrap_or_else(|| fallback.to_owned());
        if !view.has_media {
            focus_id(doc, &target);
        } else {
            doc.renderer.document.clear_focus();
        }
    }
    tracker.browsing = view.browsing;
    tracker.error_empty = view.browsing && error_empty;
}

fn guard_hidden_focus(doc: &mut InteractiveDocument, view: &View) {
    let Some(fid) = doc.renderer.document.get_focussed_node_id() else {
        return;
    };
    if !node_hidden_or_disabled(&doc.renderer.document, fid) {
        return;
    }
    if view.browsing && !view.menu_open && view.context_menu.is_none() {
        focus_browse_target(doc, view);
        if let Some(new_fid) = doc.renderer.document.get_focussed_node_id()
            && node_hidden_or_disabled(&doc.renderer.document, new_fid)
        {
            doc.renderer.document.clear_focus();
        }
    } else {
        doc.renderer.document.clear_focus();
    }
}

/// Syncs DOM focus on menu open, deferred arrow/Tab/Esc steps, and browse enter/exit,
/// then ensures DOM focus never remains on a hidden or disabled element.
pub(super) fn sync_focus(doc: &mut InteractiveDocument, view: &View, tracker: &mut FocusTracker) {
    sync_menu_focus(doc, view, tracker);
    sync_browse_focus(doc, view, tracker);
    if let Some(mv) = tracker.pending_menu_move.take()
        && let Some(id) = view
            .menu_open
            .then_some("menu")
            .or_else(|| view.context_menu.is_some().then_some("contextMenu"))
    {
        step_menu_focus(doc, id, mv);
    }
    if let Some(id) = tracker.pending_focus.take() {
        focus_id(doc, &id);
    }
    guard_hidden_focus(doc, view);
}

impl<E: Engine> Shared<E> {
    /// A text field has focus, so keys are typing rather than player shortcuts.
    fn typing(&self) -> bool {
        self.handle
            .try_with(|doc| {
                let dom = &doc.renderer.document;
                dom.get_focussed_node_id()
                    .and_then(|id| dom.get_node(id))
                    .and_then(|n| n.element_data())
                    .is_some_and(|e| e.text_input_data().is_some())
            })
            .unwrap_or(false)
    }

    fn menu_key(&mut self, mods: ModifiersState, code: KeyCode) -> bool {
        let menu_id = if self.controller.view.menu_open {
            "menu"
        } else if self.controller.view.context_menu.is_some() {
            "contextMenu"
        } else {
            return false;
        };
        match code {
            KeyCode::Escape => {
                let was_more = self.controller.view.menu_open;
                self.run(Command::CloseMenu);
                self.focus.pending_focus = self
                    .focus
                    .prior
                    .take()
                    .or_else(|| was_more.then(|| "more".to_owned()));
                true
            }
            KeyCode::ArrowDown | KeyCode::ArrowUp | KeyCode::Home | KeyCode::End | KeyCode::Tab => {
                let mv = match code {
                    KeyCode::ArrowDown => MenuMove::Next,
                    KeyCode::ArrowUp => MenuMove::Prev,
                    KeyCode::Home => MenuMove::First,
                    KeyCode::End => MenuMove::Last,
                    _ if mods.shift_key() => MenuMove::Prev,
                    _ => MenuMove::Next,
                };
                self.focus.pending_menu_move = Some(mv);
                self.dirty = true;
                true
            }
            KeyCode::Enter | KeyCode::Space => {
                let path = self
                    .handle
                    .try_with(|d| path_of(d, &focused_menu_item_id(d, menu_id)?).ok())
                    .ok()
                    .flatten();
                if let Some(path) = path {
                    let _ = self.handle.dispatch_action(Action::Activate { path });
                    self.collect();
                }
                true
            }
            _ => false,
        }
    }

    /// A pressed key; true when the key was handled here and must not also reach the document.
    pub(super) fn key(&mut self, mods: ModifiersState, key: &KeyEvent) -> bool {
        let code = effective_code(key);
        if let Some(c) = code
            && self.menu_key(mods, c)
        {
            return true;
        }
        let typing = self.typing();
        if typing {
            if code == Some(KeyCode::Enter) {
                self.collect();
                let query = self.session.query().to_owned();
                self.run(Command::BrowseSearch(query));
            } else if code == Some(KeyCode::Escape) {
                self.run(Command::ExitFullscreen);
            }
            return true;
        }
        let physical = match key.physical_key {
            PhysicalKey::Code(c) => Some(c),
            _ => None,
        };
        let cmd = shortcut_event(mods, physical, Some(&key.key_without_modifiers), key.repeat)
            .or_else(|| shortcut_event(mods, physical, Some(&key.logical_key), key.repeat));
        match cmd {
            Some(Command::ContextMenu(_, _)) => {
                self.focus.prior = self.handle.try_with(focused_id).ok().flatten();
                let (_, viewport) = self
                    .handle
                    .try_with(super::context::css_viewport)
                    .unwrap_or((1.0, (1280.0, 720.0)));
                let v = &self.controller.view;
                let placed = context_layout(
                    (viewport.0 / 2.0, viewport.1 / 2.0),
                    viewport,
                    v.fullscreen,
                    v.controls_visible,
                );
                self.controller.view.context_menu_max_height = Some(placed.max_height);
                self.run(Command::ContextMenu(placed.left, placed.top));
                true
            }
            Some(Command::More) => {
                self.focus.prior = self.handle.try_with(focused_id).ok().flatten();
                self.run(Command::More);
                false
            }
            Some(command) => {
                self.run(command);
                false
            }
            None => false,
        }
    }
}

/// Player keys the document must not also act on: Space would press a focused button,
/// and Up/Down would step a focused slider on top of the volume step.
pub(super) fn player_only(key: &KeyEvent) -> bool {
    matches!(
        effective_code(key),
        Some(KeyCode::Space | KeyCode::ArrowUp | KeyCode::ArrowDown)
    )
}

/// Scrolls the browse row list back to its top, for a newly shown listing.
pub(super) fn to_top(doc: &mut InteractiveDocument) {
    let dom = &mut doc.renderer.document;
    for id in ["browseLists", "browseRows"] {
        if let Some(node) = dom.get_element_by_id(id) {
            dom.scroll_to(node, 0.0, 0.0, blitz_dom::ScrollBehavior::Instant);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Session, activate, meari_props};
    use meari_native::application::Renderer;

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
    fn menu_focus_navigates_wraps_with_tab_and_restores_on_close() {
        let mut view = base_view(false, true);
        let (mut session, mut doc) = Session::mount(&view).unwrap();
        focus_id(&mut doc, "more");
        let mut tracker = FocusTracker::default();
        view.menu_open = true;
        doc.update_module_props(meari_props(&view)).unwrap();
        sync_focus(&mut doc, &view, &mut tracker);
        assert!(
            focused_id(&doc).as_deref() == Some("menuOpen")
                && tracker.prior.as_deref() == Some("more")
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
}
