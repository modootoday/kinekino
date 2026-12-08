//! SDK runner and OS host processes (playback/native/provider/job/review). Adapter crate:
//! platform `cfg` lives here; composed by `kinekino-app`.
// Linux build: Windows-only adapters are cfg-gated, so their callees look unused here. Removed once kinekino-platform split lands.
#![cfg_attr(
    not(windows),
    allow(dead_code, unused_imports, unused_variables, unreachable_code)
)]
#[path = "execution_host.rs"]
mod execution_host;
#[path = "frame_tools.rs"]
mod frame_tools;
#[path = "host_shutdown/mod.rs"]
mod host_shutdown;
#[path = "job_host.rs"]
mod job_host;
#[cfg(windows)]
#[path = "native_host/mod.rs"]
mod native_host;
#[path = "playback_host.rs"]
mod playback_host;
#[path = "provider_host.rs"]
mod provider_host;
#[path = "review_host/mod.rs"]
mod review_host;
#[path = "runner/mod.rs"]
mod runner;

pub mod fixtures;
#[path = "player_gui/mod.rs"]
pub mod player_gui;
mod studio;
pub use runner::{
    adblock, execute_endpoint_value, execute_value, parse_transport_timeout_ms, run,
    validate_endpoint,
};
pub use studio::{
    Asset2dLayerHostInput, Asset2dLayerHostMetric, Asset2dPreviewHostInput,
    Asset2dPreviewHostResult, Asset2dPreviewView, Asset2dRecompositionHost, HostPixelBounds,
    HostPixelPoint, MaskStrokeHost, MaskStrokeToolHost, PngSourceInfoHost, PreviewRasterHost,
    ProjectionBundleFileHost, ProjectionDepthSourceHost, ProjectionPreviewHostInput,
    ProjectionPreviewHostResult, ProjectionPreviewView, ProjectionValidationHostEntry,
    RefineMaskHostInput, RefineMaskHostResult, SubtitleConvertLoss, SubtitleConvertPreview,
    execute_endpoint_with_args, execute_with_args, inspect_png_source, prepare_card_bundle_preview,
    preview_asset2d, preview_projection, preview_subtitle_convert, read_subtitle_preview,
    refine_subject_mask, render_subject_previews_from_paths,
};
