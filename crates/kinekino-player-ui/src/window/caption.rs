//! The app caption row as the title bar of the undecorated window: drag moves the window,
//! a double-click maximizes; the edge resize band is checked first.
use super::{App, SMOKE_LIMIT, window_title};
use crate::controller::Engine;
use std::time::{Duration, Instant};

/// Two caption presses within this time maximize/restore, as on OS title bars.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// What a press at a point of the document lands on.
#[derive(Debug, PartialEq, Eq)]
enum PressTarget {
    /// The caption row background: drag moves the window.
    Caption,
    Other,
}

fn press_target(
    doc: &meari_native::infrastructure::document::InteractiveDocument,
    x: f64,
    y: f64,
) -> PressTarget {
    use blitz_dom::local_name;
    let base = &*doc.renderer.document;
    let scale = base.viewport().scale_f64().max(f64::MIN_POSITIVE);
    let Some(hit) = base.hit((x / scale) as f32, (y / scale) as f32) else {
        return PressTarget::Other;
    };
    let mut node = base.get_node(hit.node_id);
    while let Some(n) = node {
        if n.element_data()
            .is_some_and(|e| e.name.local == local_name!("button"))
        {
            return PressTarget::Other;
        }
        let class = n.attr(local_name!("class")).unwrap_or("");
        if class.split_whitespace().any(|c| c == "aw-window-chrome") {
            return PressTarget::Caption;
        }
        node = n.parent.and_then(|p| base.get_node(p));
    }
    PressTarget::Other
}

impl<E: Engine> App<E> {
    /// Turns the OS frame off once the window exists (Meari creates it decorated).
    pub(super) fn undecorate(&mut self) {
        let done = self.shared.borrow().handle.try_with(|doc| {
            doc.renderer
                .document
                .shell_provider
                .set_window_decorations(false)
        });
        self.undecorated = done.is_ok();
    }

    /// A left press: edge resize, caption drag or double-click maximize. `true` when the
    /// press was taken here and must not reach the document.
    pub(super) fn press(&mut self, x: f64, y: f64) -> bool {
        let (windowed, maximized) = {
            let view = &self.shared.borrow().controller.view;
            (!view.fullscreen, view.maximized)
        };
        if windowed && !maximized && self.begin_resize((x, y)) {
            return true;
        }
        let shared = self.shared.borrow();
        let target = shared
            .handle
            .try_with(|doc| press_target(doc, x, y))
            .unwrap_or(PressTarget::Other);
        if !windowed || target != PressTarget::Caption {
            return false;
        }
        let now = Instant::now();
        let double = self
            .caption_press
            .is_some_and(|t| now.duration_since(t) <= DOUBLE_CLICK);
        if double {
            drop(shared);
            self.caption_press = None;
            self.shared
                .borrow_mut()
                .run(crate::session::Command::Maximize);
            return true;
        }
        self.caption_press = Some(now);
        let _ = shared
            .handle
            .try_with(|doc| doc.renderer.document.shell_provider.drag_window());
        true
    }

    /// Syncs the OS window title across platforms (Windows/macOS/Wayland via Meari shell,
    /// plus X11 fallback where needed) whenever `view.title` changes.
    pub(super) fn sync_title(&mut self) {
        let title = self.shared.borrow().controller.view.title.clone();
        if title == self.shown_title {
            return;
        }
        let formatted = window_title(&title);
        let synced = self
            .shared
            .borrow()
            .handle
            .try_with(|doc| {
                doc.renderer
                    .document
                    .shell_provider
                    .set_window_title(formatted.clone());
            })
            .is_ok();
        #[cfg(all(unix, not(target_os = "macos")))]
        let synced = synced
            || self
                .x11
                .as_ref()
                .zip(self.window_id)
                .and_then(|(x11, id)| u32::try_from(id.into_raw()).ok().map(|w| (x11, w)))
                .is_some_and(|(x11, w)| x11.set_title(w, &formatted).is_ok());
        if synced {
            self.shown_title = title;
        }
    }

    /// Evaluates `--smoke` completion and fails immediately when `expect_media` fails to open.
    pub(super) fn check_smoke(&mut self) -> Result<(), String> {
        let Some(started) = self.smoke else {
            return Ok(());
        };
        let (opening, has_media, status, uploads, captured) = {
            let shared = self.shared.borrow();
            (
                shared.controller.is_opening(),
                shared.controller.view.has_media,
                shared.controller.view.status.clone(),
                shared.texture.uploads(),
                shared.captured,
            )
        };
        if let Some(err) = smoke_open_failure(self.expect_media, opening, has_media, &status) {
            return Err(err);
        }
        let shown = self.frames > 0 && !opening && (!has_media || uploads >= 2);
        if shown && self.capture.is_some() {
            self.shared.borrow_mut().capture = self.capture.take();
            self.capturing = true;
        } else if shown && (!self.capturing || captured) {
            self.closing = true;
        } else if started.elapsed() > SMOKE_LIMIT {
            return Err("player smoke: no video frame within the time limit".into());
        }
        Ok(())
    }
}

pub(super) fn smoke_open_failure(
    expect_media: bool,
    opening: bool,
    has_media: bool,
    status: &str,
) -> Option<String> {
    (expect_media && !opening && !has_media)
        .then(|| format!("player smoke: failed to open media: {status}"))
}

#[cfg(test)]
mod tests {
    use super::smoke_open_failure;

    #[test]
    fn expect_media_fails_smoke_immediately_when_open_finishes_without_media() {
        assert_eq!(smoke_open_failure(false, false, false, ""), None);
        assert_eq!(smoke_open_failure(true, true, false, "여는 중…"), None);
        assert_eq!(smoke_open_failure(true, false, true, ""), None);
        let err = smoke_open_failure(
            true,
            false,
            false,
            "재생할 수 없습니다: libmpv produced no frame",
        )
        .expect("must fail when expect_media finished without media");
        assert!(err.contains("failed to open media"), "{err}");
    }
}
