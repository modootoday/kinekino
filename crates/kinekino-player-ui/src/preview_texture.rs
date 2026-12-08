//! Live Studio preview raster upload (`RasterImageData`) for Subject, Asset2d, and Projection canvases.
use crate::source::View;
use blitz_dom::node::{ImageData, RasterImageData, SpecialElementData};
use kinekino_core::studio::{ProjectionTab, RasterPreviewImage, StudioWorkspace};
use linebender_resource_handle::Blob;
use meari_native::infrastructure::document::InteractiveDocument;
use std::sync::Arc;

pub const STUDIO_SUBJECT_CANVAS_ID: &str = "studioSubjectCanvas";
pub const STUDIO_ASSET2D_CANVAS_ID: &str = "studioAsset2dCanvas";
pub const STUDIO_PROJECTION_CANVAS_ID: &str = "studioProjectionCanvas";

#[derive(Debug, Default)]
pub struct StudioPreviewTexture {
    subj_rev: u64,
    a2d_rev: u64,
    proj_rev: u64,
    browse_rev: u64,
    browse_grid: bool,
    browse_uploaded: Vec<bool>,
    uploads: u64,
    last_target: Option<&'static str>,
}

impl StudioPreviewTexture {
    pub fn uploads(&self) -> u64 {
        self.uploads
    }

    pub fn last_target(&self) -> Option<&str> {
        self.last_target
    }

    pub fn has_pending(&self, view: &View) -> bool {
        if !view.studio.open {
            return view.browsing
                && view.browse_grid
                && (!self.browse_grid || view.browse_thumb_rev != self.browse_rev);
        }
        match view.studio.workspace {
            StudioWorkspace::Subject => {
                view.studio.subject.preview_revision != self.subj_rev
                    && view.studio.subject.active_preview_image().is_some()
            }
            StudioWorkspace::Asset2d => {
                view.studio.asset2d.preview_revision != self.a2d_rev
                    && view.studio.asset2d.preview_image.is_some()
            }
            StudioWorkspace::Projection => {
                view.studio.projection.tab == ProjectionTab::Create
                    && view.studio.projection.preview_revision != self.proj_rev
                    && view.studio.projection.preview_image.is_some()
            }
            _ => false,
        }
    }

    pub fn sync(&mut self, doc: &mut InteractiveDocument, view: &View) -> Result<bool, String> {
        if !view.studio.open {
            return self.sync_browse(doc, view);
        }
        match view.studio.workspace {
            StudioWorkspace::Subject => {
                let sb = &view.studio.subject;
                if sb.preview_revision == self.subj_rev {
                    return Ok(false);
                }
                let Some(img) = sb.active_preview_image() else {
                    return Ok(false);
                };
                let transformed = apply_zoom_pan(img, sb.zoom_pct, sb.pan_x, sb.pan_y);
                upload_raster(doc, STUDIO_SUBJECT_CANVAS_ID, &transformed)?;
                self.subj_rev = sb.preview_revision;
                self.uploads += 1;
                self.last_target = Some(STUDIO_SUBJECT_CANVAS_ID);
                Ok(true)
            }
            StudioWorkspace::Asset2d => {
                let a2d = &view.studio.asset2d;
                if a2d.preview_revision == self.a2d_rev {
                    return Ok(false);
                }
                let Some(img) = &a2d.preview_image else {
                    return Ok(false);
                };
                let transformed = apply_zoom_pan(img, a2d.zoom_pct, a2d.pan_x, a2d.pan_y);
                upload_raster(doc, STUDIO_ASSET2D_CANVAS_ID, &transformed)?;
                self.a2d_rev = a2d.preview_revision;
                self.uploads += 1;
                self.last_target = Some(STUDIO_ASSET2D_CANVAS_ID);
                Ok(true)
            }
            StudioWorkspace::Projection => {
                let pr = &view.studio.projection;
                if pr.tab != ProjectionTab::Create || pr.preview_revision == self.proj_rev {
                    return Ok(false);
                }
                let Some(img) = &pr.preview_image else {
                    return Ok(false);
                };
                upload_raster(doc, STUDIO_PROJECTION_CANVAS_ID, img)?;
                self.proj_rev = pr.preview_revision;
                self.uploads += 1;
                self.last_target = Some(STUDIO_PROJECTION_CANVAS_ID);
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn sync_browse(&mut self, doc: &mut InteractiveDocument, view: &View) -> Result<bool, String> {
        if !view.browsing || !view.browse_grid {
            self.browse_grid = false;
            return Ok(false);
        }
        if self.browse_grid && view.browse_thumb_rev == self.browse_rev {
            return Ok(false);
        }
        if self.browse_uploaded.len() < crate::catalog::BROWSE_ROWS {
            self.browse_uploaded
                .resize(crate::catalog::BROWSE_ROWS, false);
        }
        let mut changed = false;
        for i in 0..crate::catalog::BROWSE_ROWS {
            let elem_id = format!("brThumb{i}");
            if let Some(Some(img)) = view.browse_thumbs.get(i) {
                let preview = RasterPreviewImage {
                    width: img.width,
                    height: img.height,
                    rgba: img.rgba.clone(),
                };
                upload_raster(doc, &elem_id, &preview)?;
                self.browse_uploaded[i] = true;
                self.uploads += 1;
                changed = true;
            } else if self.browse_uploaded[i] {
                clear_raster(doc, &elem_id);
                self.browse_uploaded[i] = false;
                changed = true;
            }
        }
        self.browse_rev = view.browse_thumb_rev;
        self.browse_grid = true;
        Ok(changed)
    }
}

fn clear_raster(document: &mut InteractiveDocument, element_id: &str) {
    let dom = &mut document.renderer.document;
    if let Some(id) = dom.get_element_by_id(element_id)
        && let Some(node) = dom.get_node_mut(id)
        && let Some(element) = node.element_data_mut()
    {
        element.special_data = SpecialElementData::None;
        node.clear_layout_cache();
    }
}

fn upload_raster(
    document: &mut InteractiveDocument,
    element_id: &str,
    img: &RasterPreviewImage,
) -> Result<(), String> {
    let expected = (img.width as usize)
        .saturating_mul(img.height as usize)
        .saturating_mul(4);
    if img.width == 0 || img.height == 0 || img.rgba.len() != expected {
        return Err(format!(
            "invalid raster preview dimensions for #{element_id}"
        ));
    }
    let dom = &mut document.renderer.document;
    let id = dom
        .get_element_by_id(element_id)
        .ok_or_else(|| format!("Studio canvas element #{element_id} is missing"))?;
    let node = dom
        .get_node_mut(id)
        .ok_or_else(|| format!("Studio canvas node #{element_id} is missing"))?;
    let element = node
        .element_data_mut()
        .ok_or_else(|| format!("Studio canvas element data #{element_id} is missing"))?;
    element.special_data =
        SpecialElementData::Image(Box::new(ImageData::Raster(RasterImageData {
            width: img.width,
            height: img.height,
            data: Blob::new(Arc::new(img.rgba.clone())),
        })));
    node.clear_layout_cache();
    Ok(())
}

pub(crate) fn apply_zoom_pan(
    src: &RasterPreviewImage,
    zoom_pct: u32,
    pan_x: i32,
    pan_y: i32,
) -> RasterPreviewImage {
    if zoom_pct == 100 && pan_x == 0 && pan_y == 0 {
        return src.clone();
    }
    let w = src.width.max(1);
    let h = src.height.max(1);
    let expected = (w as usize) * (h as usize) * 4;
    if src.rgba.len() != expected {
        return src.clone();
    }
    let scale = (f64::from(zoom_pct.clamp(25, 400))) / 100.0;
    let cx = f64::from(w) / 2.0;
    let cy = f64::from(h) / 2.0;
    let mut out = vec![0u8; expected];
    for dy in 0..h {
        let sy_f = ((f64::from(dy) - cy - f64::from(pan_y)) / scale) + cy;
        let sy = sy_f.floor() as i32;
        if sy < 0 || sy >= h as i32 {
            continue;
        }
        for dx in 0..w {
            let sx_f = ((f64::from(dx) - cx - f64::from(pan_x)) / scale) + cx;
            let sx = sx_f.floor() as i32;
            if sx < 0 || sx >= w as i32 {
                continue;
            }
            let src_idx = ((sy as usize) * (w as usize) + (sx as usize)) * 4;
            let dst_idx = ((dy as usize) * (w as usize) + (dx as usize)) * 4;
            out[dst_idx..dst_idx + 4].copy_from_slice(&src.rgba[src_idx..src_idx + 4]);
        }
    }
    RasterPreviewImage {
        width: w,
        height: h,
        rgba: out,
    }
}
