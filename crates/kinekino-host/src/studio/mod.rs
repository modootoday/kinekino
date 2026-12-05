//! In-process Studio SDK execution configured by root flags (`--model-root`, `--job-root`,
//! `--project-root`, `--proposal-root`) without spawning a child process or touching `runner.rs`.
use kinekino_player::application::api::{ApiError, ErrorCode, PlayerSdk, Request, Response};
use kinekino_player::infrastructure;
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
