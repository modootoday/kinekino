//! The two popup menus (⋮ above the transport and the right-click menu) share one set of
//! open/close rules (ADR 20261105161614); the controller asks here first.
use crate::session::Command;
use crate::source::View;

/// Box reserved for the right-click menu in CSS px, used to keep it inside the window.
pub const CONTEXT_MENU_SIZE: (f64, f64) = (280.0, 680.0);

/// Viewport-clamped placement and max height for the right-click context menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContextPlacement {
    pub left: f64,
    pub top: f64,
    pub max_height: f64,
}

/// Computes viewport-clamped placement and max-height for a right-click menu pressed at `press`,
/// clearing the 32px titlebar (`top >= 36`) when windowed and 97px bottom safe margin when controls show.
pub fn context_layout(
    press: (f64, f64),
    viewport: (f64, f64),
    fullscreen: bool,
    controls_visible: bool,
) -> ContextPlacement {
    let (w, max_h) = CONTEXT_MENU_SIZE;
    let margin = 8.0;
    let top_safe = if fullscreen { 8.0 } else { 36.0 };
    let bottom_safe = if controls_visible { 97.0 } else { 8.0 };
    let avail_h = (viewport.1 - top_safe - bottom_safe).max(160.0);
    let max_height = avail_h.min(max_h);
    let est_h = max_height.min(max_h);
    let max_left = (viewport.0 - w - margin).max(margin);
    let raw_left = if press.0 + w > viewport.0 - margin {
        press.0 - w
    } else {
        press.0
    };
    let left = raw_left.clamp(margin, max_left);
    let max_top = (viewport.1 - bottom_safe - est_h).max(top_safe);
    let top = if press.1 + est_h <= viewport.1 - bottom_safe {
        press.1.clamp(top_safe, max_top)
    } else if press.1 - est_h >= top_safe {
        (press.1 - est_h).clamp(top_safe, max_top)
    } else {
        top_safe
    };
    ContextPlacement {
        left,
        top,
        max_height,
    }
}

/// Top-left corner for a right-click menu pressed at `press` in a `viewport` (both CSS px),
/// clamped inside safe windowed margins.
pub fn context_anchor(press: (f64, f64), viewport: (f64, f64)) -> (f64, f64) {
    let p = context_layout(press, viewport, false, true);
    (p.left, p.top)
}

/// Applies the menu rules for `command`; `true` when the command was only about menus
/// and must go no further.
pub(crate) fn route(view: &mut View, command: &Command) -> bool {
    let open = view.menu_open || view.context_menu.is_some();
    match command {
        Command::ContextMenu(x, y) => {
            view.menu_open = false;
            view.context_menu = Some((*x, *y));
            true
        }
        Command::More => {
            view.context_menu = None;
            view.menu_open = !view.menu_open;
            true
        }
        // Esc closes an open menu first; only the next Esc leaves fullscreen.
        Command::ExitFullscreen | Command::CloseMenu if open => {
            close(view);
            true
        }
        Command::CloseMenu => true,
        // Any other command (a menu item, a click elsewhere) closes both menus.
        _ => {
            close(view);
            false
        }
    }
}

fn close(view: &mut View) {
    view.menu_open = false;
    view.context_menu = None;
    view.context_menu_max_height = None;
}
