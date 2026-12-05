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
