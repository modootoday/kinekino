use super::{MAX_INPUT_BYTES, asset_build, transport_timeout};
use kinekino_player::application::api::{ApiError, ErrorCode, Request};
use std::io::Read;

pub(super) fn invalid(message: &str) -> ApiError {
    ApiError::new(ErrorCode::InvalidArgument, message)
}

pub(super) fn print_help() {
    println!(
        "Asset build jobs: --serve-jobs --job-root EXISTING_ABSOLUTE_DIRECTORY --asset-build-config ABSOLUTE_FILE --asset-build-config-sha256 SHA256; pinned asset-build-host/1 with current producer SHA, project/artifact roots and fixed PNG/mask catalogs. Submit production.build_assets through jobs.submit using the returned endpoint; direct production command remains unsupported. Review artifacts only, no inference/video admission/user quality approval."
    );
    println!(
        "Asset projects: asset_projects.create/inspect/save_revision require --asset-project-root EXISTING_ABSOLUTE_DIRECTORY; local storage only, no source/review admission, rendering, timeout/idempotency or quality approval.\nClip projects: clip_projects.create/inspect/save_revision require --clip-project-root EXISTING_ABSOLUTE_DIRECTORY and strict Request JSON. Save requires expected_revision of the publication head. Local commands only; do not combine with --endpoint or --serve-* hosts. No media provenance verification, rendering, timeout/idempotency, automatic retry or quality approval."
    );
    println!(
        "Manual speakers: subtitles.speakers reads speaker-annotations/1 JSON; subtitles.edit_speakers requires input SHA, expected_revision, new output and explicit add/rename/merge/split/assign_cues/delete/undo/redo edits. Original spans/history are preserved. No overwrite, diarization, media binding, global latest CAS or quality approval. Use --input and inspect schema."
    );
    println!(
        "Models: --model-root ABS_DIR enables read-only models.list/inspect/verify. Inspect requires exact revision; verify additionally pins catalog_sha256 and maximum_bytes with optional timeout_ms (1..120000, default30000). Hash matching is point-in-time file integrity, never engine compatibility, license permission, quality approval or persisted admission. install/remove remain unavailable. No downloads or model execution."
    );
    println!(
        "Review host: --serve-review --review-host-config ABS_JSON --review-host-config-sha256 SHA256. Explicit local producer inputs/tools/limits; creates fresh source-bound evidence before ready. No imported authority or automatic restart resume. stdin EOF closes original transport and media owners. GUI/model/network are not started."
    );
    println!(
        "Combined playback: --serve-playback --job-root ABS_DIR --catalog-root ABS_DIR --browser-profile-root ABS_DIR --mpv-executable ABS_MPV_EXE --mpv-sha256 SHA256. One owned browser jobs/native host, stdin EOF shutdown. playback.previous/next submit a verified-list adjacent resolution; observe then explicitly commit the owned transition. Resolve completion and process creation do not mean media playback. No automatic retry or host restart resumption."
    );
    println!(
        "Native playback: --serve-native --catalog-root ABS_DIR --mpv-executable ABS_MPV_EXE --mpv-sha256 SHA256 creates an explicit owned host and stops on stdin EOF. playback.open accepts a stored resolution artifact ID, paused and volume_percent. Process start is not media load/decode. playback.engine reports instance-bound observations. Controls and playback.close require engine_instance_id. No automatic host startup, source reconstruction, command retry or instance replacement."
    );
    println!(
        "{} CLI\nUsage: kinekino <version|capabilities|schema COMMAND|GROUP ACTION> [--json|--human] [--request-id ID] [--timeout-ms MS] [--expected-revision N] [--idempotency-key KEY] [--endpoint ENDPOINT]\n       kinekino --input FILE|- [--json|--human] [--endpoint ENDPOINT]\n--input reads a full Request JSON with context, command and payload. Do not combine it with a positional command or context flags.\nDiscovery, subtitles.convert (UTF-8 SRT/WebVTT/ASS via full Request JSON) and subtitles.from_transcript (ASR transcript JSON chunks to SRT/WebVTT/styled ASS) are supported. production.capture_frame accepts local MP4/MKV/WebM and writes PNG when FFmpeg/FFprobe are available. production.export_snapshot accepts a fixed-SHA local PNG and explicit pixel crop, writes a new PNG without FFmpeg, and does not preserve ancillary metadata. Query capabilities for current dependency availability. --endpoint forwards one request to an explicit current-user local host (Windows named pipe or Unix domain socket under XDG_RUNTIME_DIR), with a 5-second transport deadline and no automatic retry or fallback. Without --endpoint the CLI uses its in-process SDK. Host capabilities depend on the SDK adapters actually injected. Transport timeout or disconnect after transmission means execution may have occurred; accepted/unobserved control receipts do not mean mpv applied the command.",
        kinekino_player::domain::product::PRODUCT.display_name
    );
    println!(
        "Endpoint transport: --transport-timeout-ms 10..30000 explicitly overrides the default 5000 ms deadline and requires --endpoint. It also works with --input and does not change Request.context.timeout_ms. Expiry after transmission remains execution_unknown; no automatic retry."
    );
    println!(
        "Review commands reviews.inspect/reviews.record_decision/reviews.decisions/reviews.read_text_asset require --review-root ABSOLUTE_DIRECTORY with prepared packages/objects/decisions directories. Text reads require package-referenced strict UTF-8 text/JSON at most 64 KiB. Association inspect/create/revise and range_draft read/save additionally require --user-review-root EXISTING_ABSOLUTE_DIRECTORY disjoint from the evidence root. Use full Request JSON and query schema. Read commands open the user root readonly; other commands enable its user transaction namespace. Only package-custodied declared media is admitted; decode/PTS/readiness are not verified. Mutations require an idempotency key; revise requires expected_revision. The default review backend is unavailable. Do not combine local roots with --endpoint. Decisions never enable automatic application or approve an entire model."
    );
    println!(
        "Proposal commands proposals.create/inspect/edit/accept require --proposal-root ABSOLUTE_DIRECTORY (existing empty local directory initially). Typed output revisions preserve source and generated originals; rendering/export is separate. proposals.export_subtitles explicitly consumes a fixed accepted OutputReviewTarget and writes a new SRT/VTT file; inspect schema, review losses and explicitly acknowledge allow_loss. It does not infer cue timing, Accept, overwrite or apply a project. Malformed imports remain needs_repair. Edit/accept require expected_revision; acceptance is explicit and independent of model quality reviews. Do not combine local roots with --endpoint."
    );
    println!(
        "Project commands projects.create/inspect/save_revision/export require --project-root ABSOLUTE_DIRECTORY. projects.export writes one fixed stored revision to a new absolute output_path and never overwrites an existing file. Live proposal captures also require --proposal-root; saved captures can be reopened and saved without it. Nonempty source/work context is mandatory. Save requires expected_revision and does not automatically retry conflicts. Stored locators never open media or URLs. Project-current acceptance and media binding remain unverified. Do not combine local roots with --endpoint."
    );
    println!(
        "Capture edits: proposals.edit_capture / proposals.accept_capture require both --project-root and --proposal-root. Payload anchor selects an immutable project revision/hash and proposal capture/hash. Omit expected for the original capture, then explicitly reuse returned continuation for later mutations; it is a CAS expectation, not an authority token. Exact accept retry repeats the original request. Legacy captures without origin stay read-only. Context expected_revision/idempotency_key/timeout_ms are unsupported. No automatic refresh, project save or media application."
    );
    println!(
        "Card projects: card_projects.create/inspect/save_revision require --card-project-root EXISTING_ABSOLUTE_DIRECTORY and full Request JSON. Save requires expected_revision of the publication head; edit revision is separate. No timeout/idempotency, automatic retry, media opening or quality approval. Do not combine a local root with --endpoint. A card-review-export build can explicitly start --serve-jobs --job-root ABS_DIR --card-project-root ABS_DIR to add production.export_cards to jobs.submit alongside subtitle conversion/range export. This is unapproved review-artifact output. The direct production.export_cards RPC remains unsupported; use durable Jobs. Combined VAD/card host configuration is currently rejected."
    );
    println!(
        "Accepted output review: proposals.inspect_output_review_target / proposals.record_output_decision / proposals.output_decisions use --proposal-root and the common SDK. Only record requires expected_revision=current output revision; decision_id is the exact-request retry identity. Transport idempotency_key/timeout_ms are unsupported. Bound inspect/record require the explicit historical verifier; history reads stored records with current_evidence=not_checked. Technical acceptance, declared review verdict, local record time and actual media application are distinct. No automatic application or model-sample success is granted."
    );
    println!(
        "Historical imports use proposals.import_historical with explicit proposal/source IDs, source_revision and companion reference. Configure --proposal-root plus --historical-verifier ABS_EXE --historical-verifier-sha256 SHA256 --historical-workspace ABS_DIR --historical-package LABEL. No verifier is discovered automatically. Bound proposal/project reads, saved captures and acceptance retries require this configuration and reverify original evidence. Verification is synchronous and does not approve model quality or apply output."
    );
    println!(
        "Jobs: --job-root ABSOLUTE_DIRECTORY provides get/list/watch only. Start an explicit worker with kinekino --serve-jobs --job-root ABSOLUTE_DIRECTORY; it prints a current-user endpoint and stops on stdin EOF. Use --endpoint for jobs.submit/cancel/retry. Submit requires idempotency_key; the default host supports subtitles.convert, subtitles.export_range and subtitles.from_transcript. Product VAD opt-in adds paired --vad-root ABS_RELEASE_BUNDLE --vad-workspace ABS_DATA_ROOT and requires an independently configured Rust product release/native deployment; absent pins return NeedsInput before ready. Workspace audio/audio-ID.wav must be strict PCM16 mono16k WAV, destination IDs map under outputs, and source SHA is the original WAV SHA. No caller flag grants model rights. Source snapshots, no-overwrite output, worker cancel acknowledgement and restart Interrupted are shared Rust policies. watch returns one bounded durable event page, not an implicit stream. retry requires expected_revision; cancel requires payload.expected_attempt. No automatic host startup, restart execution or frame jobs."
    );
    println!(
        "Experimental catalog reads require --catalog-root ABSOLUTE_DIRECTORY. catalog.search accepts category (airing/completed/movies) and page only; episodes.list accepts series_url. Actual site selectors remain unverified. Complete HTTP bodies are captured before parsing; metadata contains relative artifact references, UTC capture time and SHA. Text search/genres/sort/media resolution are unsupported. No automatic retry. Do not combine local roots with --endpoint."
    );
    println!(
        "Pinned frame tools (Windows local commands or --serve-jobs): provide --frame-ffmpeg ABS_EXE --frame-ffmpeg-sha256 SHA256 --frame-ffprobe ABS_EXE --frame-ffprobe-sha256 SHA256 together. Verified files remain guarded while the adapter lives; a rejected pin never falls back to PATH. Decoder feature/version checks still apply. Job host pin checks precede ready and job store startup; capture is a direct SDK command, not a job executor. Do not combine local flags with --endpoint. Without these options local commands retain automatic discovery and job hosts retain no frame adapter. Other serve hosts and GUI are not configured by these flags; visual/color equivalence remains unapproved."
    );
    println!(
        "Experimental browser jobs: --serve-provider --job-root ABS_DIR --catalog-root ABS_DIR --browser-profile-root ABS_DIR. Submit catalog.search or episodes.list through jobs.submit at its endpoint; read completed SHA with the same catalog command and result_artifact_sha256. DOM has null HTTP status. First use requires an empty dedicated profile. Roots must be separate. Stops on stdin EOF; popup/resolve/media/native support is separate."
    );
    println!(
        "Explicit execution host: --serve-execution requires complete pinned --frame-ffmpeg/--frame-ffprobe paths and SHA256 flags. Ready lists private execution RPCs; use full Request JSON through --endpoint. Submit only admits an operation. Observe its original result and explicitly acknowledge before stdin EOF. Unresolved work or unacknowledged results make shutdown incomplete; no automatic retry or result ACK."
    );
}

pub(super) fn parse(args: &[String]) -> Result<Request, ApiError> {
    let mut words = Vec::new();
    let mut options = std::collections::BTreeMap::new();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if matches!(arg.as_str(), "--json" | "--human") {
            if options.insert(arg.as_str(), "").is_some() {
                return Err(invalid("Duplicate output option"));
            }
        } else if arg.starts_with('-') {
            if !matches!(
                arg.as_str(),
                "--input"
                    | "--frame-ffmpeg"
                    | "--frame-ffmpeg-sha256"
                    | "--frame-ffprobe"
                    | "--frame-ffprobe-sha256"
                    | "--request-id"
                    | "--timeout-ms"
                    | "--expected-revision"
                    | "--idempotency-key"
                    | "--endpoint"
                    | "--transport-timeout-ms"
                    | "--review-root"
                    | "--user-review-root"
                    | "--review-media-config"
                    | "--review-media-config-sha256"
                    | "--proposal-root"
                    | "--historical-verifier"
                    | "--historical-verifier-sha256"
                    | "--historical-workspace"
                    | "--historical-package"
                    | "--project-root"
                    | "--card-project-root"
                    | "--clip-project-root"
                    | "--asset-project-root"
                    | "--asset-build-config"
                    | "--asset-build-config-sha256"
                    | "--job-root"
                    | "--catalog-root"
                    | "--model-root"
            ) {
                return Err(invalid("Unknown option"));
            }
            index += 1;
            let value = args
                .get(index)
                .filter(|v| !v.starts_with("--"))
                .ok_or_else(|| invalid("Option requires a value"))?;
            if options.insert(arg.as_str(), value.as_str()).is_some() {
                return Err(invalid("Duplicate option"));
            }
        } else {
            words.push(arg.as_str());
        }
        index += 1;
    }
    if options.contains_key("--human") && options.contains_key("--json") {
        return Err(invalid("Conflicting output options"));
    }
    transport_timeout::from_args(args)?;
    let mut request = if let Some(path) = options.get("--input") {
        if options.keys().any(|key| {
            !matches!(
                *key,
                "--input"
                    | "--frame-ffmpeg"
                    | "--frame-ffmpeg-sha256"
                    | "--frame-ffprobe"
                    | "--frame-ffprobe-sha256"
                    | "--human"
                    | "--json"
                    | "--endpoint"
                    | "--transport-timeout-ms"
                    | "--review-root"
                    | "--user-review-root"
                    | "--review-media-config"
                    | "--review-media-config-sha256"
                    | "--proposal-root"
                    | "--historical-verifier"
                    | "--historical-verifier-sha256"
                    | "--historical-workspace"
                    | "--historical-package"
                    | "--project-root"
                    | "--card-project-root"
                    | "--clip-project-root"
                    | "--asset-project-root"
                    | "--asset-build-config"
                    | "--asset-build-config-sha256"
                    | "--job-root"
                    | "--catalog-root"
                    | "--model-root"
            )
        }) {
            return Err(invalid("JSON context and context flags cannot be combined"));
        }
        read_request(path)?
    } else {
        let mut request = Request::new("");
        if let Some(id) = options.get("--request-id") {
            request.context.request_id = (*id).into();
        }
        if let Some(key) = options.get("--idempotency-key") {
            request.context.idempotency_key = Some((*key).into());
        }
        if let Some(revision) = options.get("--expected-revision") {
            request.context.expected_revision = Some((*revision).into());
        }
        if let Some(timeout) = options.get("--timeout-ms") {
            request.context.timeout_ms =
                Some(timeout.parse().map_err(|_| invalid("Invalid timeout"))?);
        }
        request
    };
    if !words.is_empty() {
        if !request.command.is_empty() {
            return Err(invalid("Command duplicated in JSON and arguments"));
        }
        request.command = match words.as_slice() {
            ["schema", command] => {
                request.payload = serde_json::json!({"command":command.replace(' ',".")});
                "schema".into()
            }
            ["schema", group, action] => {
                request.payload = serde_json::json!({"command":format!("{group}.{action}")});
                "schema".into()
            }
            [command] => (*command).into(),
            [group, action] => format!("{group}.{action}"),
            _ => return Err(invalid("Invalid command arguments")),
        };
    }
    request.validate()?;
    crate::frame_tools::options(args)?;
    kinekino_player::application::launch::historical_verifier(args)
        .map_err(|_| invalid("Invalid historical verifier configuration"))?;
    if options.contains_key("--endpoint")
        && (options.contains_key("--review-root")
            || options.contains_key("--frame-ffmpeg")
            || options.contains_key("--user-review-root")
            || options.contains_key("--proposal-root")
            || options.contains_key("--project-root")
            || options.contains_key("--card-project-root")
            || options.contains_key("--clip-project-root")
            || options.contains_key("--asset-project-root")
            || options.contains_key("--asset-build-config")
            || options.contains_key("--asset-build-config-sha256")
            || options.contains_key("--job-root")
            || options.contains_key("--catalog-root")
            || options.contains_key("--model-root"))
    {
        let mut error = invalid("Local review root and remote endpoint cannot be combined");
        error.request_id = request.context.request_id;
        return Err(error);
    }
    if options.contains_key("--user-review-root") && !options.contains_key("--review-root") {
        return Err(invalid("--user-review-root requires --review-root"));
    }
    if options.contains_key("--review-media-config")
        != options.contains_key("--review-media-config-sha256")
        || options.contains_key("--review-media-config")
            && (!options.contains_key("--review-root")
                || !options.contains_key("--user-review-root")
                || options.contains_key("--endpoint"))
    {
        return Err(invalid(
            "Pinned media configuration requires both settings flags and local review/user roots",
        ));
    }
    asset_build::validate_options(&options)?;
    Ok(request)
}

fn read_request(path: &str) -> Result<Request, ApiError> {
    let reader: Box<dyn Read> = if path == "-" {
        Box::new(std::io::stdin())
    } else {
        Box::new(std::fs::File::open(path).map_err(|_| invalid("Cannot open input file"))?)
    };
    let mut bytes = Vec::new();
    reader
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid("Cannot read input"))?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err(invalid("Input exceeds 1 MiB limit"));
    }
    serde_json::from_slice(&bytes).map_err(|_| invalid("Invalid request JSON or unknown field"))
}
