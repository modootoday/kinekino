//! Pointer, drag, and wheel interaction for Studio interactive canvases (`Subject`, `Asset2d`, `Projection`).
use super::App;
use crate::controller::Engine;
use crate::preview_texture::{
    STUDIO_ASSET2D_CANVAS_ID, STUDIO_PROJECTION_CANVAS_ID, STUDIO_SUBJECT_CANVAS_ID,
};
use crate::session::{
    Command, StudioAsset2dCommand, StudioProjectionCommand, StudioSubjectCommand,
};
use crate::source::studio::SubjectUiTool;
use blitz_dom::{NodeId, local_name};
use kinekino_core::studio::StudioWorkspace;
use meari_native::infrastructure::document::InteractiveDocument;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum DragTarget {
    #[default]
    None,
    Subject,
    Asset2d,
    Projection,
}

#[derive(Debug, Default)]
pub(super) struct CanvasDrag {
    target: DragTarget,
    last_css: (f64, f64),
    pointer_css: (f64, f64),
}

type CanvasRect = (f32, f32, f32, f32);

fn abs_box(doc: &InteractiveDocument, mut node_id: NodeId) -> Option<CanvasRect> {
    let base = &*doc.renderer.document;
    let first = base.get_node(node_id)?;
    let (w, h) = (
        first.final_layout().size.width,
        first.final_layout().size.height,
    );
    let (mut x, mut y) = (0.0f32, 0.0f32);
    while let Some(node) = base.get_node(node_id) {
        x += node.final_layout().location.x;
        y += node.final_layout().location.y;
        match node.parent {
            Some(p) => node_id = p,
            None => break,
        }
    }
    Some((x, y, w, h))
}

fn hit_canvas(doc: &InteractiveDocument, x: f64, y: f64) -> Option<(&'static str, CanvasRect)> {
    let base = &*doc.renderer.document;
    let (scale, _) = super::context::css_viewport(doc);
    let hit = base.hit((x / scale) as f32, (y / scale) as f32)?;
    let mut cur = Some(hit.node_id);
    while let Some(nid) = cur {
        let node = base.get_node(nid)?;
        if let Some(id) = node.attr(local_name!("id")) {
            let matched = match id {
                STUDIO_SUBJECT_CANVAS_ID => Some(STUDIO_SUBJECT_CANVAS_ID),
                STUDIO_ASSET2D_CANVAS_ID => Some(STUDIO_ASSET2D_CANVAS_ID),
                STUDIO_PROJECTION_CANVAS_ID => Some(STUDIO_PROJECTION_CANVAS_ID),
                _ => None,
            };
            if let Some(cid) = matched {
                return abs_box(doc, nid).map(|r| (cid, r));
            }
        }
        cur = node.parent;
    }
    None
}

/// Maps document CSS coordinates `(cx, cy)` inside an `object-fit: contain` box to source pixels.
pub(crate) fn map_contain_pixel(
    cx: f64,
    cy: f64,
    box_rect: (f32, f32, f32, f32),
    src_w: u32,
    src_h: u32,
) -> Option<(i32, i32)> {
    let (bx, by, bw, bh) = (
        f64::from(box_rect.0),
        f64::from(box_rect.1),
        f64::from(box_rect.2),
        f64::from(box_rect.3),
    );
    if bw <= 0.0 || bh <= 0.0 || src_w == 0 || src_h == 0 {
        return None;
    }
    let sw = f64::from(src_w);
    let sh = f64::from(src_h);
    let s = (bw / sw).min(bh / sh);
    let rw = sw * s;
    let rh = sh * s;
    let ox = bx + (bw - rw) * 0.5;
    let oy = by + (bh - rh) * 0.5;
    let nx = ((cx - ox) / rw).clamp(0.0, 1.0);
    let ny = ((cy - oy) / rh).clamp(0.0, 1.0);
    Some((
        ((nx * sw).floor() as i32).clamp(0, (src_w - 1) as i32),
        ((ny * sh).floor() as i32).clamp(0, (src_h - 1) as i32),
    ))
}

impl<E: Engine> App<E> {
    pub(super) fn canvas_event(&mut self, event: &WindowEvent) -> bool {
        let studio_open = self.shared.borrow().controller.view.studio.open;
        if !studio_open {
            self.canvas_drag.target = DragTarget::None;
            return false;
        }
        match event {
            WindowEvent::PointerButton {
                state,
                position,
                primary: true,
                button,
                ..
            } if button.clone().mouse_button() == Some(MouseButton::Left) => {
                self.handle_canvas_button(*state, position.x, position.y)
            }
            WindowEvent::PointerMoved { position, .. } => {
                self.handle_canvas_move(position.x, position.y)
            }
            WindowEvent::MouseWheel { delta, .. } => self.handle_canvas_wheel(*delta),
            _ => false,
        }
    }

    fn handle_canvas_button(&mut self, state: ElementState, x: f64, y: f64) -> bool {
        if state == ElementState::Released {
            let was = std::mem::take(&mut self.canvas_drag.target);
            if was == DragTarget::Subject {
                self.shared.borrow_mut().run(Command::StudioSubject(
                    StudioSubjectCommand::CanvasStrokeEnd,
                ));
                return true;
            }
            return was != DragTarget::None;
        }
        let mut shared = self.shared.borrow_mut();
        let hit = shared.handle.try_with(|doc| {
            let (scale, _) = super::context::css_viewport(doc);
            (x / scale, y / scale, hit_canvas(doc, x, y))
        });
        let Ok((cx, cy, Some((cid, rect)))) = hit else {
            return false;
        };
        self.canvas_drag.last_css = (cx, cy);
        self.canvas_drag.pointer_css = (x, y);
        match cid {
            STUDIO_SUBJECT_CANVAS_ID => {
                self.canvas_drag.target = DragTarget::Subject;
                let (w, h, tool) = {
                    let sb = &shared.controller.view.studio.subject;
                    (sb.source_width.max(128), sb.source_height.max(128), sb.tool)
                };
                if tool != SubjectUiTool::Pan
                    && let Some((px, py)) = map_contain_pixel(cx, cy, rect, w, h)
                {
                    shared.run(Command::StudioSubject(StudioSubjectCommand::CanvasClick {
                        x: px,
                        y: py,
                    }));
                }
                true
            }
            STUDIO_ASSET2D_CANVAS_ID => {
                self.canvas_drag.target = DragTarget::Asset2d;
                true
            }
            STUDIO_PROJECTION_CANVAS_ID => {
                self.canvas_drag.target = DragTarget::Projection;
                true
            }
            _ => false,
        }
    }

    fn handle_canvas_move(&mut self, x: f64, y: f64) -> bool {
        self.canvas_drag.pointer_css = (x, y);
        if self.canvas_drag.target == DragTarget::None {
            return false;
        }
        let mut shared = self.shared.borrow_mut();
        let Ok((scale, _)) = shared.handle.try_with(super::context::css_viewport) else {
            return false;
        };
        let (cx, cy) = (x / scale, y / scale);
        let (dx, dy) = (
            (cx - self.canvas_drag.last_css.0).round() as i32,
            (cy - self.canvas_drag.last_css.1).round() as i32,
        );
        self.canvas_drag.last_css = (cx, cy);
        match self.canvas_drag.target {
            DragTarget::Subject => {
                let (w, h, tool) = {
                    let sb = &shared.controller.view.studio.subject;
                    (sb.source_width.max(128), sb.source_height.max(128), sb.tool)
                };
                if tool == SubjectUiTool::Pan {
                    if dx != 0 || dy != 0 {
                        shared.run(Command::StudioSubject(StudioSubjectCommand::PanBy {
                            dx,
                            dy,
                        }));
                    }
                } else if matches!(tool, SubjectUiTool::BrushAdd | SubjectUiTool::Eraser)
                    && let Ok(Some((_, rect))) = shared.handle.try_with(|doc| hit_canvas(doc, x, y))
                    && let Some((px, py)) = map_contain_pixel(cx, cy, rect, w, h)
                {
                    shared.run(Command::StudioSubject(
                        StudioSubjectCommand::CanvasStrokeMove { x: px, y: py },
                    ));
                }
                true
            }
            DragTarget::Asset2d => {
                if dx != 0 || dy != 0 {
                    shared.run(Command::StudioAsset2d(StudioAsset2dCommand::PanBy {
                        dx,
                        dy,
                    }));
                }
                true
            }
            DragTarget::Projection => {
                if dx != 0 || dy != 0 {
                    shared.run(Command::StudioProjection(
                        StudioProjectionCommand::NudgeAngle {
                            dyaw: f64::from(dx) * 0.25,
                            dpitch: f64::from(-dy) * 0.25,
                        },
                    ));
                }
                true
            }
            DragTarget::None => false,
        }
    }

    fn handle_canvas_wheel(&mut self, delta: MouseScrollDelta) -> bool {
        let lines = match delta {
            MouseScrollDelta::LineDelta(_, y) => y,
            MouseScrollDelta::PixelDelta(p) => (p.y as f32) / 24.0,
            _ => 0.0,
        };
        if lines.abs() < f32::EPSILON {
            return false;
        }
        let (px, py) = self.canvas_drag.pointer_css;
        let mut shared = self.shared.borrow_mut();
        let hit = shared
            .handle
            .try_with(|doc| hit_canvas(doc, px, py).map(|(id, _)| id))
            .ok()
            .flatten();
        let zoom_in = lines > 0.0;
        match (hit, shared.controller.view.studio.workspace) {
            (Some(STUDIO_SUBJECT_CANVAS_ID), _) | (None, StudioWorkspace::Subject) => {
                shared.run(Command::StudioSubject(StudioSubjectCommand::ZoomDelta(
                    if zoom_in { 25 } else { -25 },
                )));
                true
            }
            (Some(STUDIO_ASSET2D_CANVAS_ID), _) | (None, StudioWorkspace::Asset2d) => {
                shared.run(Command::StudioAsset2d(if zoom_in {
                    StudioAsset2dCommand::ZoomIn
                } else {
                    StudioAsset2dCommand::ZoomOut
                }));
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::map_contain_pixel;

    #[test]
    fn map_contain_pixel_accounts_for_letterboxing_and_clamps_bounds() {
        // 100x100 source centered inside 200x100 box -> rendered rect is x:[50..150], y:[0..100].
        assert_eq!(
            map_contain_pixel(50.0, 0.0, (0.0, 0.0, 200.0, 100.0), 100, 100),
            Some((0, 0))
        );
        assert_eq!(
            map_contain_pixel(100.0, 50.0, (0.0, 0.0, 200.0, 100.0), 100, 100),
            Some((50, 50))
        );
        assert_eq!(
            map_contain_pixel(160.0, 110.0, (0.0, 0.0, 200.0, 100.0), 100, 100),
            Some((99, 99))
        );
    }
}
