//! Explicit host tool configuration; never sourced from request payload or browser metadata.
use kinekino_player::{
    application::{
        api::{ApiError, ErrorCode},
        frame_capture::{
            CapturedFrame, FrameCaptureCapability, FrameCapturePort, FrameExecutionContext,
        },
        review_source::MutationControl,
    },
    domain::frame_capture::CaptureFrame,
    infrastructure::frame_capture::FfmpegFrameCapture,
};
use std::sync::OnceLock;

pub struct LazyFrameCapture {
    inner: OnceLock<FfmpegFrameCapture>,
    discover: Box<dyn Fn() -> FfmpegFrameCapture + Send + Sync>,
}

impl LazyFrameCapture {
    pub fn discover_lazy() -> Self {
        Self::with_discover(FfmpegFrameCapture::discover)
    }

    pub fn pinned(capture: FfmpegFrameCapture) -> Self {
        Self {
            inner: OnceLock::from(capture),
            discover: Box::new(FfmpegFrameCapture::discover),
        }
    }

    #[cfg(test)]
    fn with_discover<F>(discover: F) -> Self
    where
        F: Fn() -> FfmpegFrameCapture + Send + Sync + 'static,
    {
        Self {
            inner: OnceLock::new(),
            discover: Box::new(discover),
        }
    }

    #[cfg(not(test))]
    fn with_discover(discover: fn() -> FfmpegFrameCapture) -> Self {
        Self {
            inner: OnceLock::new(),
            discover: Box::new(discover),
        }
    }

    fn get(&self) -> &FfmpegFrameCapture {
        self.inner.get_or_init(|| (self.discover)())
    }
}

impl FrameCapturePort for LazyFrameCapture {
    fn capture_recoverable(
        &self,
        request: &CaptureFrame,
        timeout_ms: u64,
        context: FrameExecutionContext<'_>,
    ) -> Result<CapturedFrame, ApiError> {
        self.get().capture_recoverable(request, timeout_ms, context)
    }

    fn capability(&self) -> FrameCaptureCapability {
        self.get().capability()
    }

    fn capture(&self, request: &CaptureFrame, timeout_ms: u64) -> Result<CapturedFrame, ApiError> {
        self.get().capture(request, timeout_ms)
    }

    fn cooperative_cancel_supported(&self) -> bool {
        self.get().cooperative_cancel_supported()
    }

    fn capture_controlled(
        &self,
        request: &CaptureFrame,
        timeout_ms: u64,
        control: &dyn MutationControl,
    ) -> Result<CapturedFrame, ApiError> {
        self.get().capture_controlled(request, timeout_ms, control)
    }
}

pub fn options(args: &[String]) -> Result<Option<[&str; 4]>, ApiError> {
    let flags = [
        "--frame-ffmpeg",
        "--frame-ffmpeg-sha256",
        "--frame-ffprobe",
        "--frame-ffprobe-sha256",
    ];
    let mut values = [None; 4];
    for (index, arg) in args.iter().enumerate() {
        if !is_option(arg) {
            continue;
        }
        if let Some(slot) = flags.iter().position(|flag| *flag == arg) {
            let value = args
                .get(index + 1)
                .filter(|value| !value.starts_with("--"))
                .ok_or_else(|| {
                    ApiError::new(ErrorCode::InvalidArgument, "Frame option requires a value")
                })?;
            if values[slot].replace(value.as_str()).is_some() {
                return Err(ApiError::new(
                    ErrorCode::InvalidArgument,
                    "Duplicate frame tool option",
                ));
            }
        }
    }
    if values.iter().all(Option::is_none) {
        return Ok(None);
    }
    let [
        Some(ffmpeg),
        Some(ffmpeg_sha),
        Some(ffprobe),
        Some(ffprobe_sha),
    ] = values
    else {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Frame tool paths and SHA256 pins must be supplied together",
        ));
    };
    if !std::path::Path::new(ffmpeg).is_absolute()
        || !std::path::Path::new(ffprobe).is_absolute()
        || !kinekino_player::domain::identifiers::valid_sha256(ffmpeg_sha)
        || !kinekino_player::domain::identifiers::valid_sha256(ffprobe_sha)
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Invalid explicit frame tool configuration",
        ));
    }
    Ok(Some([ffmpeg, ffmpeg_sha, ffprobe, ffprobe_sha]))
}

pub fn adapter(args: &[String]) -> Result<LazyFrameCapture, ApiError> {
    Ok(match configured(args)? {
        Some(capture) => LazyFrameCapture::pinned(capture),
        None => LazyFrameCapture::discover_lazy(),
    })
}

pub fn is_option(flag: &str) -> bool {
    matches!(
        flag,
        "--frame-ffmpeg" | "--frame-ffmpeg-sha256" | "--frame-ffprobe" | "--frame-ffprobe-sha256"
    )
}

pub fn configured(args: &[String]) -> Result<Option<FfmpegFrameCapture>, ApiError> {
    match options(args)? {
        None => Ok(None),
        Some([ffmpeg, ffmpeg_sha, ffprobe, ffprobe_sha]) => FfmpegFrameCapture::pinned(
            std::path::Path::new(ffmpeg),
            ffmpeg_sha,
            std::path::Path::new(ffprobe),
            ffprobe_sha,
        )
        .map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kinekino_player::{
        application::api::{PlayerSdk, Request},
        infrastructure::subtitle_files::SubtitleFiles,
    };
    use serde_json::json;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[test]
    fn lazy_frame_capture_defers_discovery_until_queried_and_skips_schema_version() {
        kinekino_platform::install();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let lazy = LazyFrameCapture::with_discover(move || {
            counter.fetch_add(1, Ordering::SeqCst);
            FfmpegFrameCapture::discover()
        });
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        let sdk = PlayerSdk::new(SubtitleFiles).with_frame_capture(lazy);
        let version_resp = sdk.execute(Request::new("version"));
        assert!(version_resp.ok, "{:?}", version_resp.error);
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        let mut schema_version = Request::new("schema");
        schema_version.payload = json!({ "command": "version" });
        let schema_resp = sdk.execute(schema_version);
        assert!(schema_resp.ok, "{:?}", schema_resp.error);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "schema \"version\" must not trigger FFmpeg discovery"
        );

        let mut schema_capture = Request::new("schema");
        schema_capture.payload = json!({ "command": "production.capture_frame" });
        let capture_schema_resp = sdk.execute(schema_capture);
        assert!(capture_schema_resp.ok, "{:?}", capture_schema_resp.error);
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let caps_resp = sdk.execute(Request::new("capabilities"));
        assert!(caps_resp.ok, "{:?}", caps_resp.error);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "OnceLock must cache discovery across subsequent queries"
        );
    }

    #[test]
    fn adapter_still_validates_explicit_frame_flags_eagerly() {
        let bad = vec!["--frame-ffmpeg".to_owned(), "relative.exe".to_owned()];
        let err = adapter(&bad)
            .err()
            .expect("incomplete frame flags must fail eagerly");
        assert_eq!(err.code, ErrorCode::InvalidArgument);
    }
}
