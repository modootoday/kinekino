use kinekino_player::application::api::ApplicationClient;
use kinekino_player::application::api::{ApiError, ErrorCode, PlayerSdk, Request, Response};
use std::io::Write;

const MAX_INPUT_BYTES: u64 = kinekino_player::application::local_host::MAX_REQUEST_BYTES as u64;
#[path = "adblock.rs"]
pub mod adblock;
#[path = "asset_build.rs"]
mod asset_build;
mod cli_args;
use cli_args::{invalid, parse, print_help};
#[path = "in_process.rs"]
mod in_process;
#[path = "projection.rs"]
mod projection;
#[path = "transport_timeout.rs"]
mod transport_timeout;
pub use in_process::{
    execute_endpoint_value, execute_value, parse_transport_timeout_ms, validate_endpoint,
};

#[derive(serde::Serialize)]
struct HostFailure {
    #[serde(flatten)]
    response: Response,
    #[serde(skip_serializing_if = "Option::is_none")]
    local_host_shutdown: Option<crate::host_shutdown::LocalHostShutdownView>,
}

fn finish_host<D>(outcome: crate::host_shutdown::HostRunOutcome<D>, host: &str) -> u8 {
    match outcome {
        crate::host_shutdown::HostRunOutcome::Complete { result: Ok(()), .. } => 0,
        crate::host_shutdown::HostRunOutcome::Complete {
            result: Err(error),
            local_host_shutdown,
        } => {
            let code = error.exit_code();
            let failure = HostFailure {
                response: Response::failure(host.into(), error),
                local_host_shutdown: local_host_shutdown
                    .map(crate::host_shutdown::LocalHostShutdownView::from),
            };
            match serde_json::to_string(&failure) {
                Ok(json) => {
                    if writeln!(std::io::stdout().lock(), "{json}").is_err() {
                        let _ = writeln!(std::io::stderr().lock(), "{json}");
                    }
                }
                Err(report_error) => {
                    // Keep the original failure object and code; never replace it with a fallback success.
                    report_host_serialization_failure(
                        &mut std::io::stderr().lock(),
                        &report_error,
                        &failure,
                    );
                }
            }
            code
        }
        crate::host_shutdown::HostRunOutcome::DependencyIncomplete(owner) => {
            let code = owner.exit_code();
            let diagnostic = owner.diagnostic(host);
            if writeln!(std::io::stdout().lock(), "{diagnostic}").is_err() {
                let _ = writeln!(std::io::stderr().lock(), "{diagnostic}");
            }
            // Keep original dependency/lease alive at abnormal process exit.
            // This is not cleanup success or SDK cancellation acknowledgment.
            std::process::exit(i32::from(code));
        }
        crate::host_shutdown::HostRunOutcome::Incomplete(owner) => {
            let code = owner.exit_code();
            let diagnostic = owner.diagnostic(host);
            if writeln!(std::io::stdout().lock(), "{diagnostic}").is_err() {
                let _ = writeln!(std::io::stderr().lock(), "{diagnostic}");
            }
            // The original Pending and dependency are alive here. This terminates the
            // process abnormally; it does not run Drop or certify SDK cancellation.
            std::process::exit(i32::from(code));
        }
    }
}

fn report_host_serialization_failure<W: Write>(
    diagnostic: &mut W,
    report_error: &dyn std::fmt::Display,
    failure: &HostFailure,
) {
    let _ = writeln!(
        diagnostic,
        "Host failure serialization failed: {report_error}; original_error={:?}",
        failure.response.error
    );
}

#[cfg(all(test, windows))]
#[path = "isolated_shutdown_tests.rs"]
mod isolated_shutdown_tests;

pub fn run() -> u8 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--clip-project-root" | "--asset-project-root"))
        && args.iter().any(|arg| arg.starts_with("--serve-"))
        && !args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--help" | "-h"))
    {
        let error = ApiError::new(
            ErrorCode::InvalidArgument,
            "Project roots are supported by local commands only",
        );
        let _ = writeln!(
            std::io::stdout().lock(),
            "{}",
            serde_json::to_string(&Response::failure("clip-project-host".into(), error))
                .unwrap_or_default()
        );
        return 2;
    }
    if args.iter().any(|arg| arg == "--serve-execution")
        && !args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--help" | "-h"))
    {
        return crate::execution_host::run(&args);
    }
    if args.iter().any(|arg| arg == "--serve-review")
        && !args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--help" | "-h"))
    {
        return crate::review_host::run(&args);
    }
    if args.iter().any(|arg| arg == "--serve-playback")
        && !args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--help" | "-h"))
    {
        return finish_host(crate::playback_host::run(&args), "playback-host");
    }
    if args.iter().any(|arg| arg == "--serve-native")
        && !args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--help" | "-h"))
    {
        #[cfg(windows)]
        {
            return finish_host(crate::native_host::run(&args), "native-host");
        }
        #[cfg(not(windows))]
        {
            println!(
                "{}",
                serde_json::to_string(&Response::failure(
                    "native-host".into(),
                    ApiError::new(
                        ErrorCode::Unsupported,
                        "Explicit native host requires Windows"
                    )
                ))
                .unwrap_or_default()
            );
            return 3;
        }
    }
    if args.iter().any(|arg| arg == "--serve-provider")
        && !args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--help" | "-h"))
    {
        return finish_host(crate::provider_host::run(&args), "provider-host");
    }
    if args.iter().any(|arg| arg == "--serve-jobs")
        && !args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--help" | "-h"))
    {
        return finish_host(crate::job_host::run(&args), "job-host");
    }
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_help();
        return 0;
    }
    let human = args.iter().any(|arg| arg == "--human");
    let mut command = String::new();
    let response = match parse(&args) {
        Ok(request) => {
            command.clone_from(&request.command);
            if let Some(endpoint) = args
                .windows(2)
                .find(|pair| pair[0] == "--endpoint")
                .map(|pair| pair[1].as_str())
            {
                match transport_timeout::from_args(&args) {
                    Ok(timeout) => execute_endpoint(endpoint, request, timeout),
                    Err(error) => Response::failure(request.context.request_id, error),
                }
            } else {
                execute_local(&args, request)
            }
        }
        Err(error) => Response::failure(error.request_id.clone(), error),
    };
    if kinekino_player::application::skip_segments::host::is_export_command(&command) {
        return write_export_response(&mut std::io::stdout().lock(), &command, &response, human);
    }
    let code = response.error.as_ref().map_or(0, ApiError::exit_code);
    let output = if human {
        serde_json::to_string_pretty(&response)
    } else {
        serde_json::to_string(&response)
    };
    match output {
        Ok(output) if writeln!(std::io::stdout().lock(), "{output}").is_ok() => code,
        _ => 1,
    }
}

fn write_export_response<W: Write>(
    writer: &mut W,
    command: &str,
    response: &Response,
    human: bool,
) -> u8 {
    use kinekino_player::application::local_host::{ResponseFormat, encode_command_response};
    let format = if human {
        ResponseFormat::Pretty
    } else {
        ResponseFormat::Compact
    };
    match encode_command_response(command, response, format) {
        Ok(encoded) => {
            if writer
                .write_all(&encoded.json)
                .and_then(|_| writer.write_all(b"\n"))
                .is_ok()
            {
                encoded.exit_code
            } else {
                1
            }
        }
        Err(_) => 1,
    }
}

fn execute_local(args: &[String], request: Request) -> Response {
    if request.command == kinekino_player::application::proposals::card_export::COMMAND
        || request.command == "schema"
            && request.payload["command"]
                == kinekino_player::application::proposals::card_export::COMMAND
    {
        #[cfg(windows)]
        {
            return execute_card_review(args, request);
        }
        #[cfg(not(windows))]
        {
            return PlayerSdk::default().execute(request);
        }
    }
    if let Some(response) = projection::try_execute_pure_png(&request) {
        return response;
    }
    let historical = match kinekino_player::application::launch::historical_verifier(args) {
        Ok(config) => config,
        Err(_) => {
            return Response::failure(
                request.context.request_id,
                invalid("Invalid historical verifier configuration"),
            );
        }
    };
    let frame = match crate::frame_tools::adapter(args) {
        Ok(frame) => frame,
        Err(error) => return Response::failure(request.context.request_id, error),
    };
    let client = PlayerSdk::new(kinekino_player::infrastructure::subtitle_files::SubtitleFiles)
        .with_frame_capture(frame);
    let client = client.with_speaker_documents(
        kinekino_player::infrastructure::speaker_annotation_files::LocalSpeakerFiles,
    );
    let client = if let Some(root) = args
        .windows(2)
        .find(|pair| pair[0] == "--model-root")
        .map(|pair| pair[1].as_str())
    {
        match kinekino_player::infrastructure::model_catalog::LocalModelCatalog::open(
            std::path::Path::new(root),
        ) {
            Ok(catalog) => client.with_model_catalog(catalog),
            Err(error) => return Response::failure(request.context.request_id, error),
        }
    } else {
        client
    };
    #[cfg(all(windows, feature = "card-review-export"))]
    let client = client
        .with_card_image_export(kinekino_player::infrastructure::card_export::PngCardReviewExport);
    let client = client
        .with_snapshot_export(kinekino_player::infrastructure::snapshot_export::PngSnapshotExport);
    let client = if let Some(root) = args
        .windows(2)
        .find(|pair| pair[0] == "--catalog-root")
        .map(|pair| pair[1].as_str())
    {
        if matches!(
            request.command.as_str(),
            "catalog.read_raw" | "episodes.inspect_resolution"
        ) || request.payload.get("result_artifact_sha256").is_some()
        {
            match kinekino_player::infrastructure::catalog::archive(std::path::Path::new(root)) {
                Ok(catalog) => client.with_catalog(catalog),
                Err(error) => return Response::failure(request.context.request_id, error),
            }
        } else {
            match kinekino_player::infrastructure::catalog::open(std::path::Path::new(root)) {
                Ok(catalog) => client.with_catalog(catalog),
                Err(error) => return Response::failure(request.context.request_id, error),
            }
        }
    } else {
        client
    };
    let client = if let Some(root) = args
        .windows(2)
        .find(|pair| pair[0] == "--job-root")
        .map(|pair| pair[1].as_str())
    {
        match kinekino_player::infrastructure::jobs::read_only(std::path::Path::new(root)) {
            Ok(jobs) => client.with_jobs(jobs),
            Err(error) => return Response::failure(request.context.request_id, error),
        }
    } else {
        client
    };
    // The historical evidence verifier runs a pinned external program; off Windows it is
    // refused until its process ownership is checked there. Proposal storage itself opens.
    #[cfg(not(windows))]
    if historical.is_some() {
        return Response::failure(
            request.context.request_id,
            ApiError::new(
                ErrorCode::Unsupported,
                "The historical evidence verifier requires Windows",
            ),
        );
    }
    let client = if let Some(root) = args
        .windows(2)
        .find(|p| p[0] == "--proposal-root")
        .map(|p| p[1].as_str())
    {
        match kinekino_player::infrastructure::proposals::open_configured(
            std::path::Path::new(root),
            historical.as_ref(),
        ) {
            Ok(store) => client.with_proposal_store(store),
            Err(error) => return Response::failure(request.context.request_id, error),
        }
    } else {
        client
    };
    let client = if let Some(root) = args
        .windows(2)
        .find(|p| p[0] == "--project-root")
        .map(|p| p[1].as_str())
    {
        match kinekino_player::infrastructure::projects::ProjectFiles::open(std::path::Path::new(
            root,
        )) {
            Ok(store) => client
                .with_project_store(store)
                .with_project_export(kinekino_player::infrastructure::projects::ProjectExportFiles),
            Err(error) => return Response::failure(request.context.request_id, error),
        }
    } else {
        client
    };
    let client = if let Some(root) = args
        .windows(2)
        .find(|p| p[0] == "--card-project-root")
        .map(|p| p[1].as_str())
    {
        match kinekino_player::infrastructure::card_projects::CardProjectFiles::open(
            std::path::Path::new(root),
        ) {
            Ok(store) => client.with_card_project_store(store),
            Err(error) => return Response::failure(request.context.request_id, error),
        }
    } else {
        client
    };
    let client = if let Some(root) = args
        .windows(2)
        .find(|pair| pair[0] == "--asset-project-root")
        .map(|pair| pair[1].as_str())
    {
        match kinekino_player::infrastructure::asset_projects::AssetProjectFiles::open(
            std::path::Path::new(root),
        ) {
            Ok(store) => client.with_asset_project_store(store),
            Err(error) => return Response::failure(request.context.request_id, error),
        }
    } else {
        client
    };
    let client = match asset_build::configure(args, client) {
        Ok(client) => client,
        Err(error) => return Response::failure(request.context.request_id, error),
    };
    let client = if let Some(root) = args
        .windows(2)
        .find(|pair| pair[0] == "--clip-project-root")
        .map(|pair| pair[1].as_str())
    {
        match kinekino_player::infrastructure::clip_projects::ClipProjectFiles::open(
            std::path::Path::new(root),
        ) {
            Ok(store) => client.with_clip_project_store(store),
            Err(error) => return Response::failure(request.context.request_id, error),
        }
    } else {
        client
    };
    if let Some(root) = args
        .windows(2)
        .find(|pair| pair[0] == "--review-root")
        .map(|pair| pair[1].as_str())
    {
        match kinekino_player::infrastructure::model_review::ReviewFiles::open(
            std::path::Path::new(root),
        ) {
            Ok(store) => {
                let client = client.with_review_store(store);
                if let Some(user_root) = args
                    .windows(2)
                    .find(|pair| pair[0] == "--user-review-root")
                    .map(|pair| pair[1].as_str())
                {
                    let writable = !kinekino_player::application::review_source::api::is_read(
                        &request.command,
                    ) && request.command
                        != kinekino_player::application::review_source::media_api::INSPECT;
                    match kinekino_player::infrastructure::review_source::open_api(
                        std::path::Path::new(root),
                        std::path::Path::new(user_root),
                        writable,
                    ) {
                        Ok(api) => {
                            let api = if let Some(path) = args
                                .windows(2)
                                .find(|pair| pair[0] == "--review-media-config")
                                .map(|pair| pair[1].as_str())
                            {
                                let sha = args
                                    .windows(2)
                                    .find(|pair| pair[0] == "--review-media-config-sha256")
                                    .map(|pair| pair[1].as_str())
                                    .unwrap_or("");
                                match kinekino_player::infrastructure::review_source::media_preparation::MediaPreparationFiles::from_pinned_settings(std::path::PathBuf::from(root), std::path::Path::new(path), sha, writable) {
                                    Ok(port) => api.with_media_preparation(port),
                                    Err(error) => return Response::failure(request.context.request_id, error),
                                }
                            } else {
                                api
                            };
                            client.with_review_source(api).execute(request)
                        }
                        Err(error) => Response::failure(request.context.request_id, error),
                    }
                } else {
                    client.execute(request)
                }
            }
            Err(error) => Response::failure(request.context.request_id, error),
        }
    } else {
        client.execute(request)
    }
}
#[cfg(windows)]
fn execute_card_review(args: &[String], request: Request) -> Response {
    let historical = match kinekino_player::application::launch::historical_verifier(args) {
        Ok(config) => config,
        Err(_) => {
            return Response::failure(
                request.context.request_id,
                invalid("Invalid historical verifier configuration"),
            );
        }
    };
    let client = PlayerSdk::default();
    #[cfg(feature = "card-review-export")]
    let client = client
        .with_card_image_export(kinekino_player::infrastructure::card_export::PngCardReviewExport);
    let client = if let Some(root) = args
        .windows(2)
        .find(|p| p[0] == "--proposal-root")
        .map(|p| p[1].as_str())
    {
        match kinekino_player::infrastructure::proposals::open_configured(
            std::path::Path::new(root),
            historical.as_ref(),
        ) {
            Ok(store) => client.with_proposal_store(store),
            Err(error) => return Response::failure(request.context.request_id, error),
        }
    } else {
        client
    };
    client.execute(request)
}

fn execute_endpoint(endpoint: &str, request: Request, timeout: std::time::Duration) -> Response {
    use kinekino_player::infrastructure::local_host::{EndpointClient, TransportOptions};
    match EndpointClient::new(endpoint, TransportOptions { timeout }) {
        Ok(client) => client.execute(request),
        Err(error) => Response::failure(request.context.request_id, error),
    }
}

#[cfg(test)]
mod tests;
