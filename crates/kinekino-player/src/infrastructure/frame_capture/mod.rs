pub(crate) mod plan;
mod png_validation;
pub(crate) use png_validation::validate as validate_png;
mod probe;
pub(crate) use probe::selected_pts;
mod discovery;
pub(crate) mod process;
mod seek;
pub(crate) mod tools;
use crate::{
    application::{
        api::{ApiError, ErrorCode},
        frame_capture::{CapturedFrame, FrameCaptureCapability, FrameCapturePort},
    },
    domain::{
        api_values::DecimalU64,
        frame_capture::{CaptureFrame, MAX_MEDIA_BYTES},
    },
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

pub struct FfmpegFrameCapture {
    capability: FrameCaptureCapability,
    /// What to spawn. Pinned tools may differ from the capability's evidence paths
    /// (ADR 20261116151137); discovered tools spawn their own paths.
    ffmpeg_program: Option<PathBuf>,
    ffprobe_program: Option<PathBuf>,
    _tool_guards: Vec<File>,
}
impl FfmpegFrameCapture {
    pub fn discover() -> Self {
        let ffmpeg = find_tool("ffmpeg");
        let ffprobe = find_tool("ffprobe");
        // Tool version/feature probes spawn owned processes; ask once per tool pair per process.
        type Key = (Option<PathBuf>, Option<PathBuf>);
        static CACHE: std::sync::OnceLock<
            std::sync::Mutex<std::collections::HashMap<Key, FrameCaptureCapability>>,
        > = std::sync::OnceLock::new();
        let key = (ffmpeg.clone(), ffprobe.clone());
        let cache = CACHE.get_or_init(Default::default);
        if let Some(capability) = cache.lock().ok().and_then(|map| map.get(&key).cloned()) {
            return Self {
                capability,
                ffmpeg_program: ffmpeg,
                ffprobe_program: ffprobe,
                _tool_guards: Vec::new(),
            };
        }
        let found = Self::inspect_tools(
            ffmpeg.map(|path| (path.clone(), path)),
            ffprobe.map(|path| (path.clone(), path)),
            Vec::new(),
        );
        if found.capability.available
            && let Ok(mut map) = cache.lock()
        {
            map.insert(key, found.capability.clone());
        }
        found
    }

    /// Trusted host configuration only; no search or fallback on a rejected pin.
    pub fn pinned(
        ffmpeg: &Path,
        ffmpeg_sha256: &str,
        ffprobe: &Path,
        ffprobe_sha256: &str,
    ) -> Result<Self, ApiError> {
        let ffmpeg = tools::open(ffmpeg, ffmpeg_sha256)?;
        let ffprobe = tools::open(ffprobe, ffprobe_sha256)?;
        let mut guards = ffmpeg.guards;
        guards.extend(ffprobe.guards);
        Ok(Self::inspect_tools(
            Some((ffmpeg.path, ffmpeg.program)),
            Some((ffprobe.path, ffprobe.program)),
            guards,
        ))
    }

    /// Each tool is `(evidence path, program to spawn)`.
    fn inspect_tools(
        ffmpeg: Option<(PathBuf, PathBuf)>,
        ffprobe: Option<(PathBuf, PathBuf)>,
        guards: Vec<File>,
    ) -> Self {
        let (ffmpeg, ffmpeg_program) = ffmpeg.unzip();
        let (ffprobe, ffprobe_program) = ffprobe.unzip();
        let probe_timeout = Duration::from_secs(20);
        let mut failures = Vec::new();
        let mut version = |path: &PathBuf, stage: &str| {
            discovery::version(
                process::run(
                    Command::new(path).arg("-version"),
                    Instant::now() + probe_timeout,
                    16384,
                ),
                stage,
            )
            .map_err(|reason| failures.push(reason))
            .ok()
        };
        let ffmpeg_version = ffmpeg_program
            .as_ref()
            .and_then(|path| version(path, "ffmpeg_version"));
        let ffprobe_version = ffprobe_program
            .as_ref()
            .and_then(|path| version(path, "ffprobe_version"));
        let (features_available, hdr_tone_mapping) =
            ffmpeg_program.as_ref().map_or((false, false), |tool| {
                let encoders = process::run(
                    Command::new(tool).args(["-hide_banner", "-encoders"]),
                    Instant::now() + probe_timeout,
                    262144,
                );
                let filters = process::run(
                    Command::new(tool).args(["-hide_banner", "-filters"]),
                    Instant::now() + probe_timeout,
                    262144,
                );
                let contains = |output: &process::ProcessOutput, name: &str| {
                    String::from_utf8_lossy(&output.stdout)
                        .lines()
                        .any(|line| line.split_whitespace().nth(1) == Some(name))
                };
                let encoders = discovery::observe(encoders, "ffmpeg_encoders", &mut failures);
                let filters = discovery::observe(filters, "ffmpeg_filters", &mut failures);
                let core_ok = encoders.is_some_and(|output| contains(&output, "png"))
                    && filters.as_ref().is_some_and(|output| {
                        contains(output, "select") && contains(output, "showinfo")
                    });
                let hdr_ok = core_ok
                    && filters.as_ref().is_some_and(|output| {
                        contains(output, "zscale") && contains(output, "tonemap")
                    });
                (core_ok, hdr_ok)
            });
        let available = features_available
            && ffmpeg_version
                .as_ref()
                .is_some_and(|v| v.starts_with("ffmpeg version "))
            && ffprobe_version
                .as_ref()
                .is_some_and(|v| v.starts_with("ffprobe version "));
        let hdr_tone_mapping = available && hdr_tone_mapping;
        Self {
            _tool_guards: guards,
            ffmpeg_program,
            ffprobe_program,
            capability: FrameCaptureCapability {
                available,
                adapter: "external_ffmpeg_cpu".into(),
                ffmpeg_path: ffmpeg.map(|p| p.to_string_lossy().into()),
                ffprobe_path: ffprobe.map(|p| p.to_string_lossy().into()),
                ffmpeg_version,
                ffprobe_version,
                unavailable_reason: (!available).then(|| discovery::reason(&failures)),
                hdr_tone_mapping,
                hdr_mode: if hdr_tone_mapping {
                    "tone_map_to_sdr".into()
                } else {
                    "unsupported".into()
                },
            },
        }
    }
}

impl FrameCapturePort for FfmpegFrameCapture {
    fn capture_recoverable(
        &self,
        request: &CaptureFrame,
        timeout_ms: u64,
        context: crate::application::frame_capture::FrameExecutionContext<'_>,
    ) -> Result<CapturedFrame, ApiError> {
        self.capture_inner(request, timeout_ms, context.control, context.recovery)
    }
    fn capability(&self) -> FrameCaptureCapability {
        self.capability.clone()
    }
    fn capture(&self, request: &CaptureFrame, timeout_ms: u64) -> Result<CapturedFrame, ApiError> {
        self.capture_inner(request, timeout_ms, None, None)
    }
    fn cooperative_cancel_supported(&self) -> bool {
        crate::infrastructure::os_policy::host().has_cooperative_process_cancel()
    }
    fn capture_controlled(
        &self,
        request: &CaptureFrame,
        timeout_ms: u64,
        control: &dyn crate::application::review_source::MutationControl,
    ) -> Result<CapturedFrame, ApiError> {
        self.capture_inner(request, timeout_ms, Some(control), None)
    }
}

impl FfmpegFrameCapture {
    fn capture_inner(
        &self,
        request: &CaptureFrame,
        timeout_ms: u64,
        control: Option<&dyn crate::application::review_source::MutationControl>,
        recovery: Option<&dyn crate::application::sdk_execution::ReceiptRecoveryControl>,
    ) -> Result<CapturedFrame, ApiError> {
        if let Some(control) = control {
            control.checkpoint()?;
        }
        request
            .validate()
            .map_err(|message| ApiError::new(ErrorCode::InvalidArgument, message))?;
        if !(1..=crate::domain::frame_capture::MAX_CAPTURE_TIMEOUT_MS).contains(&timeout_ms) {
            return Err(ApiError::new(
                ErrorCode::InvalidArgument,
                "Invalid capture timeout",
            ));
        }
        if !self.capability.available {
            return Err(ApiError::new(
                ErrorCode::Unsupported,
                "FFmpeg/FFprobe adapter unavailable",
            ));
        }
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let input = Path::new(&request.source_path)
            .canonicalize()
            .map_err(super::new_file::io_error)?;
        if input.to_string_lossy().starts_with(r"\\?\UNC\") {
            return Err(ApiError::new(
                ErrorCode::InvalidArgument,
                "Network filesystem sources are unsupported",
            ));
        }
        let (mut source, demuxer) = open_source(input.to_str().ok_or_else(|| {
            ApiError::new(ErrorCode::InvalidArgument, "Source path is not Unicode")
        })?)?;
        let mut header = [0; 12];
        source
            .read_exact(&mut header)
            .map_err(|_| ApiError::new(ErrorCode::InvalidArgument, "Media header is incomplete"))?;
        if (demuxer == "mov" && &header[4..8] != b"ftyp")
            || (demuxer == "matroska" && header[..4] != [0x1a, 0x45, 0xdf, 0xa3])
        {
            return Err(ApiError::new(
                ErrorCode::InvalidArgument,
                "Media signature does not match the supported container",
            ));
        }
        if Path::new(&request.output_path).symlink_metadata().is_ok() {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Output already exists; choose a new path",
            ));
        }
        let info = probe::inspect(
            self.ffprobe_program.as_ref().unwrap(),
            &input,
            demuxer,
            deadline,
            control,
            recovery,
        )?;
        info.validate_with_hdr(request.source_pts_us.0, self.capability.hdr_tone_mapping)?;
        let hdr = info.hdr_classification();
        let hdr_plan = hdr.hdr_detected.then(|| plan::HdrToneMapPlan {
            transfer: info.color_transfer.as_deref().unwrap_or(""),
            primaries: info.color_primaries.as_deref(),
            color_space: info.color_space.as_deref(),
        });
        let threshold = info.time_base.threshold(request.source_pts_us.0)?;
        let mut command = Command::new(self.ffmpeg_program.as_ref().unwrap());
        let seek_timestamp = seek::input_timestamp(info.start, request.source_pts_us.0);
        command.args(plan::arguments_with_hdr(
            &input,
            demuxer,
            plan::Selection::AtOrAfter(threshold),
            seek_timestamp.as_deref(),
            2,
            hdr_plan,
        )?);
        let decoded = process::run_with_recovery(
            &mut command,
            deadline,
            crate::domain::frame_capture::MAX_FRAME_PNG_BYTES as usize,
            control,
            recovery,
        )?;
        let (width, height) = png_validation::validate(&decoded.stdout)?;
        let (ticks, time_base, actual) = probe::selected_pts(&decoded.stderr)?;
        if actual < request.source_pts_us.0
            || !info.time_base.equivalent(&time_base)
            || width != info.width
            || height != info.height
        {
            return Err(ApiError::new(
                ErrorCode::EngineFailed,
                "Decoded frame metadata does not match the requested source",
            ));
        }
        let output_sha256 = kinekino_media_contracts::hex_lower(Sha256::digest(&decoded.stdout));
        if Instant::now() >= deadline {
            return Err(ApiError::new(
                ErrorCode::Timeout,
                "Frame verification exceeded timeout; output not published",
            ));
        }
        super::new_file::publish_guarded(&request.output_path, &decoded.stdout, || {
            if let Some(control) = control {
                control.checkpoint()?;
            }
            if Instant::now() >= deadline {
                return Err(super::new_file::io_error(
                    std::io::ErrorKind::TimedOut.into(),
                ));
            }
            Ok(())
        })?;
        let color_limitation = if hdr.hdr_detected {
            "HDR source tone-mapped to BT.709 SDR RGB24 via FFmpeg zscale+tonemap(hable); output is SDR approximation without HDR metadata, ICC/sRGB tagging or player color parity"
        } else if hdr.wide_gamut_or_10bit {
            "Wide-gamut or 10-bit SDR source converted to 8-bit RGB24 without HDR tone mapping; ICC/sRGB tagging and player color parity are not validated"
        } else {
            "CPU RGB24 conversion; ICC/sRGB tagging and player color parity are not validated"
        };
        Ok(CapturedFrame {
            output_path: request.output_path.clone(),
            requested_source_pts_us: request.source_pts_us,
            actual_source_pts_us: DecimalU64(actual),
            source_pts_ticks: ticks,
            source_time_base: time_base,
            width,
            height,
            output_bytes: decoded.stdout.len() as u64,
            output_sha256: Some(output_sha256),
            source_color_space: info.color_space,
            source_color_transfer: info.color_transfer,
            source_color_primaries: info.color_primaries,
            source_color_range: info.color_range,
            source_pix_fmt: info.pix_fmt,
            hdr_detected: hdr.hdr_detected,
            hdr_format: hdr.hdr_format.map(str::to_owned),
            tone_mapping_applied: hdr.hdr_detected,
            tone_mapping_algorithm: hdr.hdr_detected.then(|| "hable_bt709_sdr".to_owned()),
            rotation_applied: false,
            source_rotation_degrees: info.rotation,
            subtitle_mode: "separate_tracks_excluded_burn_in_preserved".into(),
            limitations: vec![
                "First decoded source frame at or after requested PTS; not GUI current-frame capture".into(),
                color_limitation.into(),
                "Source rotation is not applied; burn-in text cannot be removed".into(),
            ],
            dependency: self.capability.clone(),
        })
    }
}

fn open_source(path: &str) -> Result<(File, &'static str), ApiError> {
    let extension = Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let demuxer = if extension == "mp4" {
        "mov"
    } else {
        "matroska"
    };
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    crate::infrastructure::os_policy::apply_share_mode(
        &mut options,
        crate::infrastructure::os_policy::ShareMode::ReadOnly,
    );
    let file = options.open(path).map_err(super::new_file::io_error)?;
    let metadata = file.metadata().map_err(super::new_file::io_error)?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Source must be a nonempty regular media file",
        ));
    }
    if metadata.len() > MAX_MEDIA_BYTES {
        return Err(ApiError::new(
            ErrorCode::ResourceExhausted,
            "Source media exceeds 16 GiB limit",
        ));
    }
    Ok((file, demuxer))
}

fn find_tool(name: &str) -> Option<PathBuf> {
    let host = crate::infrastructure::os_policy::host();
    let executable = format!("{name}{}", host.executable_suffix());
    let mut candidates = Vec::new();
    if let Ok(current) = std::env::current_exe()
        && let Some(parent) = current.parent()
    {
        candidates.push(parent.join(&executable));
    }
    for dir in host.extra_ffmpeg_search_dirs() {
        candidates.push(PathBuf::from(dir).join(&executable));
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).map(|p| p.join(&executable)));
    }
    candidates
        .into_iter()
        .find(|path| {
            path.metadata()
                .is_ok_and(|m| m.is_file() && m.len() > 100_000)
        })
        .and_then(|p| p.canonicalize().ok())
}
