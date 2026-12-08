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
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key, KeyCode, ModifiersState, PhysicalKey};

mod studio;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(super) enum MenuMove {
    Next,
    Prev,
    First,
    Last,
}

#[derive(Clone, Copy)]
pub(super) struct KeyInput<'a> {
    pub pressed: bool,
    pub physical: PhysicalKey,
    pub plain: Option<&'a Key>,
    pub logical: Option<&'a Key>,
    pub repeat: bool,
}

impl<'a> From<&'a KeyEvent> for KeyInput<'a> {
    fn from(key: &'a KeyEvent) -> Self {
        Self {
            pressed: key.state == ElementState::Pressed,
            physical: key.physical_key,
            plain: Some(&key.key_without_modifiers),
            logical: Some(&key.logical_key),
            repeat: key.repeat,
        }
    }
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
    pub(super) ime_composing: bool,
    pub(super) deferred_props: bool,
    studio: studio::StudioFocusState,
}

fn effective_code(key: KeyInput<'_>) -> Option<KeyCode> {
    match key.physical {
        PhysicalKey::Code(c) => Some(c),
        _ => key
            .plain
            .and_then(logical_key_code)
            .or_else(|| key.logical.and_then(logical_key_code)),
    }
}

pub(super) fn focused_id(doc: &InteractiveDocument) -> Option<String> {
    let dom = &*doc.renderer.document;
    let id = dom.get_focussed_node_id()?;
    dom.get_node(id)?.attr(local_name!("id")).map(str::to_owned)
}

pub(super) fn focus_id(doc: &mut InteractiveDocument, id: &str) -> bool {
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

pub(super) fn node_hidden_or_disabled(dom: &blitz_dom::BaseDocument, id: NodeId) -> bool {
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
            "kk-off"
                | "kk-studio-off"
                | "kk-collapsed"
                | "aw-controls-hidden"
                | "aw-episodes-closed"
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
/// Returns `true` when blurring a text input clears active IME composition with deferred props.
pub(super) fn sync_focus(
    doc: &mut InteractiveDocument,
    view: &View,
    tracker: &mut FocusTracker,
) -> bool {
    studio::sync_studio_focus(doc, view, &mut tracker.studio);
    if !view.studio.open {
        sync_menu_focus(doc, view, tracker);
        sync_browse_focus(doc, view, tracker);
    }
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
    if tracker.ime_composing
        && !doc
            .renderer
            .document
            .get_focussed_node_id()
            .and_then(|id| doc.renderer.document.get_node(id))
            .and_then(|n| n.element_data())
            .is_some_and(|e| e.text_input_data().is_some())
    {
        tracker.ime_composing = false;
        return std::mem::take(&mut tracker.deferred_props);
    }
    false
}

fn menu_handles(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::Escape
            | KeyCode::ArrowDown
            | KeyCode::ArrowUp
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::Tab
            | KeyCode::Enter
            | KeyCode::Space
    )
}

impl<E: Engine> Shared<E> {
    pub(super) fn on_ime(&mut self, ime: &winit::event::Ime) {
        match ime {
            winit::event::Ime::Preedit(s, _) if !s.is_empty() => self.focus.ime_composing = true,
            winit::event::Ime::Preedit(..)
            | winit::event::Ime::Commit(_)
            | winit::event::Ime::Disabled => self.clear_ime(),
            _ => {}
        }
    }

    pub(super) fn clear_ime(&mut self) {
        self.focus.ime_composing = false;
        if std::mem::take(&mut self.focus.deferred_props) {
            self.dirty = true;
        }
    }

    pub(super) fn sync_ime_blur(&mut self) {
        if self.focus.ime_composing && !self.typing() {
            self.clear_ime();
        }
    }

    pub(super) fn take_commit_props(
        &mut self,
    ) -> Option<std::collections::BTreeMap<String, meari::domain::Value>> {
        if !self.dirty {
            return None;
        }
        if self.focus.ime_composing && self.typing() {
            self.dirty = false;
            self.focus.deferred_props = true;
            return None;
        }
        self.dirty = false;
        Some(self.session.props(&self.controller.view))
    }

    fn menu_open(&self) -> bool {
        self.controller.view.menu_open || self.controller.view.context_menu.is_some()
    }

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

    /// True when the key event was handled here and must not also reach `driver.window_event`.
    pub(super) fn suppress_key(&mut self, mods: ModifiersState, key: KeyInput<'_>) -> bool {
        if self.controller.view.studio.open {
            return self.studio_key(mods, key);
        }
        let code = effective_code(key);
        if !key.pressed {
            return (self.menu_open() && code.is_some_and(menu_handles))
                || (!self.typing() && player_only(key));
        }
        if let Some(c) = code
            && self.menu_key(mods, c)
        {
            return true;
        }
        if self.typing() {
            if !self.focus.ime_composing {
                if code == Some(KeyCode::Enter) {
                    self.collect();
                    let query = self.session.query().to_owned();
                    self.run(Command::BrowseSearch(query));
                } else if code == Some(KeyCode::Escape) {
                    self.run(Command::ExitFullscreen);
                }
            }
            return false;
        }
        let physical = match key.physical {
            PhysicalKey::Code(c) => Some(c),
            _ => None,
        };
        let cmd = shortcut_event(mods, physical, key.plain, key.repeat)
            .or_else(|| shortcut_event(mods, physical, key.logical, key.repeat));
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
                    v.controls_visible || !v.has_media,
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
                player_only(key)
            }
            None => player_only(key),
        }
    }
}

/// Player keys the document must not also act on: Space would press a focused button,
/// and Up/Down would step a focused slider on top of the volume step.
fn player_only(key: KeyInput<'_>) -> bool {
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
