//! Plan P6 player window on Meari: one native code path for Linux and Windows (macOS via CI).
//! Frames come from any `VideoSurface` (libmpv in production) and are uploaded into the
//! document's `<video id="video">` as a raster texture; no WebView, no GL interop.
mod catalog;
mod controller;
mod keys;
mod menu;
mod port;
mod preview_texture;
mod session;
mod source;
mod styles;
mod texture;
mod window;

pub use catalog::{BROWSE_ROWS, Catalog};
pub use controller::{
    Controller, Effect, Engine, HIDE_AFTER, NOTICE_FOR, RESTORE_HOLD, SEEK_STEP_1, SEEK_STEP_2,
    SEEK_STEP_3, SEEK_STEP_4, SPEED_MAX, SPEED_MIN, SPEED_STEP, StudioFilePick,
    TRANSPORT_HEIGHT_PX, VOLUME_STEP, siblings,
};
pub use keys::{shortcut, shortcut_event};
pub use menu::{CONTEXT_MENU_SIZE, ContextPlacement, context_anchor, context_layout};
pub use preview_texture::{
    STUDIO_ASSET2D_CANVAS_ID, STUDIO_PROJECTION_CANVAS_ID, STUDIO_SUBJECT_CANVAS_ID,
    StudioPreviewTexture,
};
pub use session::{
    Command, Mockup, Session, StudioAsset2dCommand, StudioCardsCommand, StudioFrameCommand,
    StudioProjectionCommand, StudioShortCommand, StudioSubjectCommand, VIEWPORT, activate, clock,
    meari_props, path_of,
};
pub use source::studio::{ProjectionDepthSourceKind, StudioView, SubjectUiTool};
pub use source::{PRODUCT, PlaylistItem, View};
pub use styles::prepare as prepare_styles;
pub use texture::{
    STUDIO_SHORT_VIDEO_ID, STUDIO_SNAPSHOT_VIDEO_ID, STUDIO_SUBTITLES_VIDEO_ID, STUDIO_VIDEO_ID,
    VIDEO_ID, VideoTexture, active_video_id,
};
pub use window::actions::{PortRefusal, WindowOps, perform};
pub use window::{Options, RendererChoice, RendererReport, Report, run};
