//! In-process Studio SDK execution configured by root flags (`--model-root`, `--job-root`,
//! `--project-root`, `--proposal-root`, `--clip-project-root`, `--card-project-root`,
//! `--asset-project-root`, `--asset-build-config`, `--asset-build-config-sha256`, `--mock-inference`)
//! without spawning a child process or touching `runner.rs`.
mod asset2d;
mod projection;
mod subject;

pub use asset2d::{
    Asset2dLayerHostInput, Asset2dLayerHostMetric, Asset2dPreviewHostInput,
    Asset2dPreviewHostResult, Asset2dPreviewView, Asset2dRecompositionHost, preview_asset2d,
};
pub use projection::{
    ProjectionBundleFileHost, ProjectionDepthSourceHost, ProjectionPreviewHostInput,
    ProjectionPreviewHostResult, ProjectionPreviewView, ProjectionValidationHostEntry,
    preview_projection,
};
pub use subject::{
    HostPixelBounds, HostPixelPoint, MaskStrokeHost, MaskStrokeToolHost, PreviewRasterHost,
    RefineMaskHostInput, RefineMaskHostResult, refine_subject_mask,
    render_subject_previews_from_paths,
};

use kinekino_player::application::api::{
    ApiError, ApplicationClient, ErrorCode, PlayerSdk, Request, Response,
};
use kinekino_player::infrastructure;
use std::io::{Cursor, Read};
use std::path::Path;

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].as_str())
}

fn execute_configured(args: &[String], request: Request) -> Response {
    let request_id = request.context.request_id.clone();
    let frame = match crate::frame_tools::adapter(args) {
        Ok(frame) => frame,
        Err(error) => return Response::failure(request_id, error),
    };
    let client = PlayerSdk::new(infrastructure::subtitle_files::SubtitleFiles)
        .with_frame_capture(frame)
        .with_speaker_documents(infrastructure::speaker_annotation_files::LocalSpeakerFiles)
        .with_snapshot_export(infrastructure::snapshot_export::PngSnapshotExport);

    let client = if let Some(root) = flag(args, "--model-root") {
        match infrastructure::model_catalog::LocalModelCatalog::open(Path::new(root)) {
            Ok(catalog) => client.with_model_catalog(catalog),
            Err(error) => return Response::failure(request_id, error),
        }
    } else {
        client
    };

    let client = if let Some(root) = flag(args, "--job-root") {
        match infrastructure::jobs::read_only(Path::new(root)) {
            Ok(jobs) => client.with_jobs(jobs),
            Err(error) => return Response::failure(request_id, error),
        }
    } else {
        client
    };

    let client = if let Some(root) = flag(args, "--proposal-root") {
        match infrastructure::proposals::open_configured(Path::new(root), None) {
            Ok(store) => client.with_proposal_store(store),
            Err(error) => return Response::failure(request_id, error),
        }
    } else {
        client
    };

    let client = if let Some(root) = flag(args, "--project-root") {
        match infrastructure::projects::ProjectFiles::open(Path::new(root)) {
            Ok(store) => client
                .with_project_store(store)
                .with_project_export(infrastructure::projects::ProjectExportFiles),
            Err(error) => return Response::failure(request_id, error),
        }
    } else {
        client
    };

    let client = if let Some(root) = flag(args, "--clip-project-root") {
        match infrastructure::clip_projects::ClipProjectFiles::open(Path::new(root)) {
            Ok(store) => client.with_clip_project_store(store),
            Err(error) => return Response::failure(request_id, error),
        }
    } else {
        client
    };

    let client = if let Some(root) = flag(args, "--card-project-root") {
        match infrastructure::card_projects::CardProjectFiles::open(Path::new(root)) {
            Ok(store) => client.with_card_project_store(store),
            Err(error) => return Response::failure(request_id, error),
        }
    } else {
        client
    };

    let has_asset_proj = flag(args, "--asset-project-root").is_some();
    let cfg_path = flag(args, "--asset-build-config");
    let cfg_sha = flag(args, "--asset-build-config-sha256");
    if cfg_path.is_some() != cfg_sha.is_some() {
        return Response::failure(
            request_id,
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Asset build configuration requires both --asset-build-config and --asset-build-config-sha256",
            ),
        );
    }
    if cfg_path.is_some() && has_asset_proj {
        return Response::failure(
            request_id,
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Asset build configuration cannot be combined with --asset-project-root",
            ),
        );
    }
    let client = if let (Some(path), Some(sha)) = (cfg_path, cfg_sha) {
        if !kinekino_player::domain::frame_capture::is_absolute_local_path(path) {
            return Response::failure(
                request_id,
                ApiError::new(
                    ErrorCode::InvalidArgument,
                    "Asset build config must be an absolute local path without UNC or URL schemes",
                ),
            );
        }
        if !kinekino_player::domain::identifiers::valid_sha256(sha) {
            return Response::failure(
                request_id,
                ApiError::new(
                    ErrorCode::InvalidArgument,
                    "Pinned asset build config SHA256 required",
                ),
            );
        }
        match infrastructure::asset_build_jobs::OpenedAssetBuildHost::open(Path::new(path), sha) {
            Ok(host) => {
                let direct = infrastructure::asset_build_jobs::DirectAssetBuilder::from_host(&host);
                client
                    .with_shared_asset_project_store(host.projects)
                    .with_asset_artifact_inspector(host.artifacts)
                    .with_asset_source_archives(host.sources)
                    .with_asset_build(direct)
            }
            Err(error) => return Response::failure(request_id, error),
        }
    } else if let Some(root) = flag(args, "--asset-project-root") {
        match infrastructure::asset_projects::AssetProjectFiles::open(Path::new(root)) {
            Ok(store) => client.with_asset_project_store(store),
            Err(error) => return Response::failure(request_id, error),
        }
    } else {
        client
    };

    let mock_inference = args.iter().any(|arg| arg == "--mock-inference");
    let client = if mock_inference {
        client
            .with_subject_segmentation(infrastructure::segment_subject::MockSubjectSegmentation)
            .with_projection_packaging(infrastructure::projection::LocalProjectionPackager)
    } else {
        client.with_projection_packaging(projection::StudioProjectionNoMockPackager)
    };

    #[cfg(all(windows, feature = "card-review-export"))]
    let client = client
        .with_card_image_export(infrastructure::card_export::PngCardReviewExport)
        .with_card_template_catalog(std::sync::Arc::new(
            infrastructure::card_export::CardBundleFiles,
        ));

    client.execute(request)
}

/// Executes one request JSON (`{"command", "context", "payload"}`) with explicit `--*-root` args.
pub fn execute_with_args(args: &[String], request: serde_json::Value) -> serde_json::Value {
    kinekino_platform::install();
    let response = match serde_json::from_value::<Request>(request) {
        Ok(request) => match request.validate() {
            Ok(()) => execute_configured(args, request),
            Err(error) => Response::failure("studio".into(), error),
        },
        Err(_) => Response::failure(
            "studio".into(),
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Invalid request JSON or unknown field",
            ),
        ),
    };
    serde_json::to_value(&response).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleConvertLoss {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleConvertPreview {
    pub cue_count: usize,
    pub source_preview: String,
    pub target_preview: String,
    pub losses: Vec<SubtitleConvertLoss>,
}

fn parse_subtitle_format(
    raw: &str,
) -> Result<kinekino_player::domain::subtitles::SubtitleFormat, ApiError> {
    use kinekino_player::domain::subtitles::SubtitleFormat;
    match raw {
        "srt" => Ok(SubtitleFormat::Srt),
        "vtt" => Ok(SubtitleFormat::Vtt),
        "ass" => Ok(SubtitleFormat::Ass),
        _ => Err(ApiError::new(
            ErrorCode::Unsupported,
            "Input must be UTF-8 SRT, WebVTT or ASS v4+; output SRT, WebVTT or ASS",
        )),
    }
}

fn parse_speaker_policy(
    raw: &str,
) -> Result<kinekino_player::domain::subtitles::SpeakerPolicy, ApiError> {
    use kinekino_player::domain::subtitles::SpeakerPolicy;
    match raw {
        "omit" | "" => Ok(SpeakerPolicy::Omit),
        "prefix" => Ok(SpeakerPolicy::Prefix),
        _ => Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Invalid speaker_policy (expected omit or prefix)",
        )),
    }
}

fn truncate_utf8_preview(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n…", &text[..end])
}

/// Side-effect-free read-only preview for subtitle conversion (never writes to disk).
pub fn preview_subtitle_convert(
    input_path: &str,
    input_format: &str,
    output_format: &str,
    speaker_policy: &str,
    range: Option<(u64, u64)>,
) -> Result<SubtitleConvertPreview, ApiError> {
    use kinekino_player::application::subtitles::storage::{MAX_SUBTITLE_BYTES, SubtitleStorage};
    use kinekino_player::domain::api_values::DecimalU64;
    use kinekino_player::domain::subtitles::{SubtitleError, parser, range as sub_range, render};

    if input_path.trim().is_empty() {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Input path must be nonempty",
        ));
    }
    let in_fmt = parse_subtitle_format(input_format)?;
    let out_fmt = parse_subtitle_format(output_format)?;
    let policy = parse_speaker_policy(speaker_policy)?;
    let storage = infrastructure::subtitle_files::SubtitleFiles;
    let source = storage.read_utf8(input_path)?;
    if source.len() > MAX_SUBTITLE_BYTES {
        return Err(ApiError::new(
            ErrorCode::ResourceExhausted,
            "Subtitle input exceeds 8 MiB",
        ));
    }
    let map_sub_err = |e: SubtitleError| match e {
        SubtitleError::Invalid(m) => ApiError::new(ErrorCode::InvalidArgument, m),
        SubtitleError::Unsupported(m) => ApiError::new(ErrorCode::Unsupported, m),
    };
    let doc = parser::parse(&source, in_fmt, policy).map_err(map_sub_err)?;
    let doc = if let Some((in_us, out_us)) = range {
        sub_range::select(
            &doc,
            sub_range::SubtitleRange {
                in_us: DecimalU64(in_us),
                out_us: DecimalU64(out_us),
            },
        )
        .map_err(map_sub_err)?
    } else {
        doc
    };
    let rendered = render::render(&doc, out_fmt);
    Ok(SubtitleConvertPreview {
        cue_count: doc.cues.len(),
        source_preview: truncate_utf8_preview(&source, 4096),
        target_preview: truncate_utf8_preview(&rendered, 4096),
        losses: doc
            .losses
            .into_iter()
            .map(|l| SubtitleConvertLoss {
                code: l.code,
                message: l.message,
            })
            .collect(),
    })
}

/// Bounded strict UTF-8 subtitle/transcript read-only preview.
pub fn read_subtitle_preview(path: &str, max_bytes: usize) -> Result<String, ApiError> {
    use kinekino_player::application::subtitles::storage::{MAX_SUBTITLE_BYTES, SubtitleStorage};
    if path.trim().is_empty() {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Input path must be nonempty",
        ));
    }
    let storage = infrastructure::subtitle_files::SubtitleFiles;
    let raw = storage.read_utf8(path)?;
    if raw.len() > MAX_SUBTITLE_BYTES {
        return Err(ApiError::new(
            ErrorCode::ResourceExhausted,
            "Subtitle input exceeds 8 MiB",
        ));
    }
    Ok(truncate_utf8_preview(&raw, max_bytes.max(1)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngSourceInfoHost {
    pub path: String,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

/// Validates and inspects an existing local static `.png` file without network/FFmpeg.
pub fn inspect_png_source(path: &str) -> Result<PngSourceInfoHost, ApiError> {
    use kinekino_player::domain::frame_capture::{MAX_FRAME_PNG_BYTES, is_absolute_local_path};
    let trimmed = path.trim();
    if trimmed.is_empty()
        || !is_absolute_local_path(trimmed)
        || !trimmed.to_ascii_lowercase().ends_with(".png")
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Source must be an explicit absolute local .png path",
        ));
    }
    let canonical = Path::new(trimmed).canonicalize().map_err(|e| {
        ApiError::new(
            if e.kind() == std::io::ErrorKind::NotFound {
                ErrorCode::NotFound
            } else {
                ErrorCode::InvalidArgument
            },
            format!("Cannot open source PNG: {e}"),
        )
    })?;
    if canonical.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Network PNG sources are unsupported",
        ));
    }
    let file = std::fs::File::open(&canonical)
        .map_err(|e| ApiError::new(ErrorCode::InvalidArgument, format!("Cannot open PNG: {e}")))?;
    if !file
        .metadata()
        .map_err(|e| ApiError::new(ErrorCode::InvalidArgument, format!("Cannot stat PNG: {e}")))?
        .is_file()
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Source must be a regular PNG file",
        ));
    }
    let mut bytes = Vec::new();
    file.take(MAX_FRAME_PNG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| ApiError::new(ErrorCode::InvalidArgument, format!("Cannot read PNG: {e}")))?;
    if bytes.len() as u64 > MAX_FRAME_PNG_BYTES {
        return Err(ApiError::new(
            ErrorCode::ResourceExhausted,
            "PNG exceeds the shared 64 MiB frame byte limit",
        ));
    }
    let (byte_count, sha256) =
        infrastructure::content_digest::sha256(&mut Cursor::new(&bytes), MAX_FRAME_PNG_BYTES)?;
    let (width, height) = infrastructure::snapshot_export::inspect_static_png(&bytes)?;
    Ok(PngSourceInfoHost {
        path: trimmed.to_owned(),
        sha256,
        width,
        height,
        bytes: byte_count,
    })
}

/// Forwards one strict Request JSON to an explicit `--serve-jobs` endpoint.
pub fn execute_endpoint_with_args(endpoint: &str, request: serde_json::Value) -> serde_json::Value {
    kinekino_platform::install();
    let response = match serde_json::from_value::<Request>(request) {
        Ok(request) => match request.validate() {
            Ok(()) => {
                let req_id = request.context.request_id.clone();
                match infrastructure::local_host::EndpointClient::new(
                    endpoint,
                    infrastructure::local_host::TransportOptions::default(),
                ) {
                    Ok(client) => client.execute(request),
                    Err(error) => Response::failure(req_id, error),
                }
            }
            Err(error) => Response::failure("studio".into(), error),
        },
        Err(_) => Response::failure(
            "studio".into(),
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Invalid request JSON or unknown field",
            ),
        ),
    };
    serde_json::to_value(&response).unwrap_or_default()
}

/// Validates and prepares a `production.export_cards` parameter payload via `card_bundle::prepare`.
pub fn prepare_card_bundle_preview(
    card_project_root: &Path,
    parameters: serde_json::Value,
    frame_required: bool,
) -> Result<usize, ApiError> {
    use kinekino_player::application::card_bundle::{
        self, BundleFrameObservation, BundleTemplatePin, CardBundleAssets, CardBundleRequest,
        SelectedCardFrame,
    };
    use kinekino_player::domain::{api_values::DecimalU64, card_document::CardCanvas};

    struct HostCardBundleAssets {
        frame_required: bool,
    }
    impl CardBundleAssets for HostCardBundleAssets {
        fn verify_template(&self, canvas: &CardCanvas) -> Result<BundleTemplatePin, ApiError> {
            Ok(BundleTemplatePin {
                role_layouts_and_pages: false,
                frame_required: self.frame_required,
                canvas: canvas.clone(),
                common_font_sha256: vec!["0".repeat(64)],
                license_refs: vec!["OFL-1.1".into()],
                limitations: vec!["host_prepare_preview_only".into()],
            })
        }
        fn inspect_frame(
            &self,
            selection: &SelectedCardFrame,
        ) -> Result<BundleFrameObservation, ApiError> {
            let info = inspect_png_source(&selection.path)?;
            if info.sha256 != selection.png_sha256 {
                return Err(ApiError::new(
                    ErrorCode::RevisionConflict,
                    "Selected PNG SHA256 differs from file on disk",
                ));
            }
            Ok(BundleFrameObservation {
                sha256: info.sha256,
                bytes: DecimalU64(info.bytes),
                width: info.width,
                height: info.height,
            })
        }
        fn verify_new_output_directory(&self, path: &str) -> Result<(), ApiError> {
            let p = Path::new(path);
            if !p.is_absolute() {
                return Err(ApiError::new(
                    ErrorCode::InvalidArgument,
                    "Output directory must be absolute",
                ));
            }
            if p.exists() {
                return Err(ApiError::new(
                    ErrorCode::RevisionConflict,
                    "Output directory already exists",
                ));
            }
            Ok(())
        }
    }

    let request: CardBundleRequest = serde_json::from_value(parameters).map_err(|e| {
        ApiError::new(
            ErrorCode::InvalidArgument,
            format!("Invalid card bundle request: {e}"),
        )
    })?;
    let store = infrastructure::card_projects::CardProjectFiles::open(card_project_root)?;
    let prepared = card_bundle::prepare(&store, &HostCardBundleAssets { frame_required }, request)?;
    Ok(prepared.cards.len())
}
