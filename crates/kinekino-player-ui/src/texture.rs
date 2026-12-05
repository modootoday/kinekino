//! `VideoSurface` → Meari raster texture. The video element's laid-out box decides the
//! frame size; a frame is pulled only when the surface has a new one or the box resized,
//! and is painted by Meari's image path (honouring CSS `object-fit`).
use crate::source::View;
use blitz_dom::node::{ImageData, RasterImageData, SpecialElementData};
use kinekino_core::playback::{RgbaFrame, VideoSurface};
use kinekino_core::port::error::{ErrorCode, PortError, PortResult};
use linebender_resource_handle::Blob;
use meari_native::infrastructure::document::InteractiveDocument;
use std::sync::Arc;

/// A surface whose readiness was already read (and latched) by the host.
pub(crate) struct Latched<'a, E: crate::controller::Engine> {
    pub inner: &'a mut E,
    pub ready: bool,
}

impl<E: crate::controller::Engine> VideoSurface for Latched<'_, E> {
    fn frame_ready(&mut self) -> PortResult<bool> {
        Ok(self.ready)
    }
    fn render(&mut self, frame: &mut RgbaFrame) -> PortResult<()> {
        self.inner.render(frame)
    }
}

/// Element id the player source gives its viewing video box.
pub const VIDEO_ID: &str = "video";
/// Element id the Studio Overview (`SEG`) source gives its stage video box.
pub const STUDIO_VIDEO_ID: &str = "studioVideo";
/// Element id the Studio Subtitles (`SUB`) source gives its stage video box.
pub const STUDIO_SUBTITLES_VIDEO_ID: &str = "studioSubtitlesVideo";
/// Element id the Studio Snapshot RawFrame (`FRAME`) source gives its stage video box.
pub const STUDIO_SNAPSHOT_VIDEO_ID: &str = "studioSnapshotVideo";
/// Element id the Studio Short (`CLIP`) source gives its stage video box.
pub const STUDIO_SHORT_VIDEO_ID: &str = "studioShortVideo";

/// Returns the active video element ID for `view`, or `None` if no video stage is shown.
pub fn active_video_id(view: &View) -> Option<&'static str> {
    use kinekino_core::studio::{ShortTab, SnapshotTab, StudioWorkspace};
    if !view.has_media {
        return None;
    }
    if view.studio.open {
        match view.studio.workspace {
            StudioWorkspace::Overview => Some(STUDIO_VIDEO_ID),
            StudioWorkspace::Subtitles => Some(STUDIO_SUBTITLES_VIDEO_ID),
            StudioWorkspace::Snapshot if view.studio.snapshot.tab == SnapshotTab::RawFrame => {
                Some(STUDIO_SNAPSHOT_VIDEO_ID)
            }
            StudioWorkspace::Short
                if matches!(
                    view.studio.short.tab,
                    ShortTab::Manual | ShortTab::Recommend
                ) =>
            {
                Some(STUDIO_SHORT_VIDEO_ID)
            }
            _ => None,
        }
    } else {
        Some(VIDEO_ID)
    }
}

#[derive(Debug, Default)]
pub struct VideoTexture {
    frame: Option<RgbaFrame>,
    uploads: u64,
    last_target: Option<String>,
    studio_preview: crate::preview_texture::StudioPreviewTexture,
}

fn missing(id: &str) -> PortError {
    PortError::new(
        ErrorCode::InvalidInput,
        format!("Player video element #{id} is missing"),
    )
}

impl VideoTexture {
    /// Frames uploaded so far (evidence for smoke runs and tests).
    pub fn uploads(&self) -> u64 {
        self.uploads
    }

    /// Last video element ID uploaded into by this texture (evidence for tests).
    pub fn last_target(&self) -> Option<&str> {
        self.last_target.as_deref()
    }

    /// Size in pixels of the target video box after the last layout; `None` before layout.
    pub fn target_size_at(
        document: &InteractiveDocument,
        element_id: &str,
    ) -> PortResult<Option<(u32, u32)>> {
        let dom = &document.renderer.document;
        let id = dom
            .get_element_by_id(element_id)
            .ok_or_else(|| missing(element_id))?;
        let size = dom
            .get_node(id)
            .ok_or_else(|| missing(element_id))?
            .final_layout()
            .size;
        let (w, h) = (size.width.round() as u32, size.height.round() as u32);
        Ok((w > 0 && h > 0).then_some((w, h)))
    }

    /// Size in pixels of the viewing video box after the last layout; `None` before layout.
    pub fn target_size(document: &InteractiveDocument) -> PortResult<Option<(u32, u32)>> {
        Self::target_size_at(document, VIDEO_ID)
    }

    /// Pulls a frame into `element_id` when one is due. Returns whether it uploaded.
    pub fn upload_at(
        &mut self,
        document: &mut InteractiveDocument,
        surface: &mut dyn VideoSurface,
        element_id: &str,
    ) -> PortResult<bool> {
        let Some((w, h)) = Self::target_size_at(document, element_id)? else {
            return Ok(false);
        };
        let resized = self
            .frame
            .as_ref()
            .is_none_or(|f| (f.width, f.height) != (w, h));
        let switched = self.last_target.as_deref() != Some(element_id);
        if !resized && !switched && !surface.frame_ready()? {
            return Ok(false);
        }
        let mut frame = match self.frame.take() {
            Some(f) if !resized => f,
            _ => RgbaFrame::new(w, h)?,
        };
        surface.render(&mut frame)?;
        let dom = &mut document.renderer.document;
        let id = dom
            .get_element_by_id(element_id)
            .ok_or_else(|| missing(element_id))?;
        let node = dom.get_node_mut(id).ok_or_else(|| missing(element_id))?;
        let element = node.element_data_mut().ok_or_else(|| missing(element_id))?;
        element.special_data =
            SpecialElementData::Image(Box::new(ImageData::Raster(RasterImageData {
                width: w,
                height: h,
                data: Blob::new(Arc::new(frame.pixels.clone())),
            })));
        node.clear_layout_cache();
        self.frame = Some(frame);
        self.uploads += 1;
        self.last_target = Some(element_id.to_owned());
        Ok(true)
    }

    /// Pulls a frame into the viewing video element when one is due.
    pub fn upload(
        &mut self,
        document: &mut InteractiveDocument,
        surface: &mut dyn VideoSurface,
    ) -> PortResult<bool> {
        self.upload_at(document, surface, VIDEO_ID)
    }

    pub fn has_pending_studio(&self, view: &View) -> bool {
        self.studio_preview.has_pending(view)
    }

    pub fn sync_studio(
        &mut self,
        document: &mut InteractiveDocument,
        view: &View,
    ) -> Result<bool, String> {
        self.studio_preview.sync(document, view)
    }
}
