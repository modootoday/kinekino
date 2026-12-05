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
    moved: bool,
    last_css: (f64, f64),
    pointer_css: (f64, f64),
}

impl CanvasDrag {
    fn take_subject_stroke_end(&mut self) -> (bool, bool) {
        let was = std::mem::take(&mut self.target);
        let moved = std::mem::take(&mut self.moved);
        (was == DragTarget::Subject && moved, was != DragTarget::None)
    }
}

type CanvasRect = (f32, f32, f32, f32);

#[derive(Debug, Clone, Copy)]
pub(crate) struct SubjectCanvasMapping {
    pub src: (u32, u32),
    pub preview: (u32, u32),
    pub zoom_pct: u32,
    pub pan: (i32, i32),
}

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

/// Maps document CSS coordinates `(cx, cy)` inside an `object-fit: contain` box to source pixels,
/// inverting `preview_texture::apply_zoom_pan` (`zoom_pct`, `pan_x`, `pan_y`) on the preview buffer.
pub(crate) fn map_contain_pixel_transformed(
    cx: f64,
    cy: f64,
    box_rect: CanvasRect,
    map: SubjectCanvasMapping,
) -> Option<(i32, i32)> {
    let (src_w, src_h) = map.src;
    let (bx, by, bw, bh) = (
        f64::from(box_rect.0),
        f64::from(box_rect.1),
        f64::from(box_rect.2),
        f64::from(box_rect.3),
    );
    if bw <= 0.0 || bh <= 0.0 || src_w == 0 || src_h == 0 {
        return None;
    }
    let pw = f64::from(map.preview.0.max(1));
    let ph = f64::from(map.preview.1.max(1));
    let sw = f64::from(src_w);
    let sh = f64::from(src_h);
    let s = (bw / pw).min(bh / ph);
    let rw = pw * s;
    let rh = ph * s;
    let ox = bx + (bw - rw) * 0.5;
    let oy = by + (bh - rh) * 0.5;
    let dx = ((cx - ox) / rw).clamp(0.0, 1.0) * pw;
    let dy = ((cy - oy) / rh).clamp(0.0, 1.0) * ph;
    let (pan_x, pan_y) = map.pan;
    let (sx, sy) = if map.zoom_pct == 100 && pan_x == 0 && pan_y == 0 {
        (dx, dy)
    } else {
        let scale = f64::from(map.zoom_pct.clamp(25, 400)) / 100.0;
        let pcx = pw / 2.0;
        let pcy = ph / 2.0;
        (
            (((dx - pcx - f64::from(pan_x)) / scale) + pcx).clamp(0.0, pw),
            (((dy - pcy - f64::from(pan_y)) / scale) + pcy).clamp(0.0, ph),
        )
    };
    let nx = (sx / pw).clamp(0.0, 1.0);
    let ny = (sy / ph).clamp(0.0, 1.0);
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
            let (dispatch_end, had_target) = self.canvas_drag.take_subject_stroke_end();
            if dispatch_end {
                self.shared.borrow_mut().run(Command::StudioSubject(
                    StudioSubjectCommand::CanvasStrokeEnd,
                ));
                return true;
            }
            return had_target;
        }
        let mut shared = self.shared.borrow_mut();
        let hit = shared.handle.try_with(|doc| {
            let (scale, _) = super::context::css_viewport(doc);
            (x / scale, y / scale, hit_canvas(doc, x, y))
        });
        let Ok((cx, cy, Some((cid, rect)))) = hit else {
            return false;
        };
        self.canvas_drag.moved = false;
        self.canvas_drag.last_css = (cx, cy);
        self.canvas_drag.pointer_css = (x, y);
        match cid {
            STUDIO_SUBJECT_CANVAS_ID => {
                self.canvas_drag.target = DragTarget::Subject;
                let (map, tool) = {
                    let sb = &shared.controller.view.studio.subject;
                    let w = sb.source_width.max(128);
                    let h = sb.source_height.max(128);
                    let preview = sb
                        .active_preview_image()
                        .map_or((w, h), |img| (img.width.max(1), img.height.max(1)));
                    (
                        SubjectCanvasMapping {
                            src: (w, h),
                            preview,
                            zoom_pct: sb.zoom_pct,
                            pan: (sb.pan_x, sb.pan_y),
                        },
                        sb.tool,
                    )
                };
                if tool != SubjectUiTool::Pan
                    && let Some((px, py)) = map_contain_pixel_transformed(cx, cy, rect, map)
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
                let (map, tool) = {
                    let sb = &shared.controller.view.studio.subject;
                    let w = sb.source_width.max(128);
                    let h = sb.source_height.max(128);
                    let preview = sb
                        .active_preview_image()
                        .map_or((w, h), |img| (img.width.max(1), img.height.max(1)));
                    (
                        SubjectCanvasMapping {
                            src: (w, h),
                            preview,
                            zoom_pct: sb.zoom_pct,
                            pan: (sb.pan_x, sb.pan_y),
                        },
                        sb.tool,
                    )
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
                    && let Some((px, py)) = map_contain_pixel_transformed(cx, cy, rect, map)
                {
                    self.canvas_drag.moved = true;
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
    use super::{CanvasDrag, DragTarget, SubjectCanvasMapping, map_contain_pixel_transformed};

    fn map_contain_pixel(
        cx: f64,
        cy: f64,
        box_rect: (f32, f32, f32, f32),
        src_w: u32,
        src_h: u32,
    ) -> Option<(i32, i32)> {
        map_contain_pixel_transformed(
            cx,
            cy,
            box_rect,
            SubjectCanvasMapping {
                src: (src_w, src_h),
                preview: (src_w, src_h),
                zoom_pct: 100,
                pan: (0, 0),
            },
        )
    }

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

    #[test]
    fn map_contain_pixel_transformed_inverts_zoom_and_pan() {
        let map = SubjectCanvasMapping {
            src: (100, 100),
            preview: (100, 100),
            zoom_pct: 200,
            pan: (10, -10),
        };
        // Source (50, 50) -> displayed at ((50 - 50)*2 + 50 + 10, (50 - 50)*2 + 50 - 10) = (60, 40).
        assert_eq!(
            map_contain_pixel_transformed(60.0, 40.0, (0.0, 0.0, 100.0, 100.0), map),
            Some((50, 50))
        );
        // Source (60, 40) -> displayed at ((60 - 50)*2 + 50 + 10, (40 - 50)*2 + 50 - 10) = (80, 20).
        assert_eq!(
            map_contain_pixel_transformed(80.0, 20.0, (0.0, 0.0, 100.0, 100.0), map),
            Some((60, 40))
        );
    }

    #[test]
    fn subject_release_only_dispatches_stroke_end_after_drag_move() {
        let mut drag = CanvasDrag {
            target: DragTarget::Subject,
            moved: false,
            ..Default::default()
        };
        assert_eq!(drag.take_subject_stroke_end(), (false, true));
        drag.target = DragTarget::Subject;
        drag.moved = true;
        assert_eq!(drag.take_subject_stroke_end(), (true, true));
        assert_eq!(drag.take_subject_stroke_end(), (false, false));
    }
}
