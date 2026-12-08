//! `production.build_assets` SDK, `LocalHost`, `EndpointClient`, and local CLI contract.
#[path = "support/asset_build_fixture.rs"]
mod asset_build_fixture;
#[path = "support/cli_exe.rs"]
mod cli_exe;

use asset_build_fixture::{COMMAND, Fixture};
use kinekino_player::{
    application::{
        api::{
            ApiError, ApplicationClient, AssetClient, ErrorCode, PlayerSdk, Request,
            RequestContext, capabilities::COMMANDS,
        },
        asset_bundle::{AssetBuildPort, AssetBuildReceipt, AssetBundleManifest},
        review_source::MutationControl,
    },
    domain::asset_generation::AssetOrderBasis,
    infrastructure::{
        asset_build_jobs::{DirectAssetBuilder, OpenedAssetBuildHost},
        asset_projects::AssetProjectFiles,
        local_host::{EndpointClient, LocalHost, TransportOptions},
    },
};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    sync::Arc,
};

fn invoke_cli(extra: &[&str], request: &Request) -> (i32, Value) {
    let mut cmd = Command::new(cli_exe::kinekino_cli_exe());
    cmd.args(extra)
        .args(["--input", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(request).unwrap())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    (
        output.status.code().unwrap(),
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

#[test]
fn unconfigured_sdk_keeps_3_supported_commands_and_rejects_empty_and_valid_requests() {
    kinekino_platform::install();
    assert_eq!(COMMANDS.len(), 118);
    let sdk = PlayerSdk::default();
    let cap = sdk.execute(Request::new("capabilities")).data.unwrap();
    assert_eq!(cap["asset_build"]["available"], false);
    assert_eq!(
        cap["commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["status"] == "supported")
            .count(),
        3
    );
    assert_eq!(
        cap["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["command"] == COMMAND)
            .unwrap()["status"],
        "unsupported"
    );

    // Empty `{}` -> InvalidArgument (CLI exit 2); valid payload -> Unsupported (CLI exit 3)
    assert_eq!(
        sdk.execute(Request::new(COMMAND)).error.unwrap().code,
        ErrorCode::InvalidArgument
    );
    let (exit_empty, _) = invoke_cli(&[], &Request::new(COMMAND));
    assert_eq!(exit_empty, 2);

    let fixture = Fixture::new("unconfigured", &std::env::current_exe().unwrap());
    assert_eq!(
        sdk.execute(fixture.wire_request()).error.unwrap().code,
        ErrorCode::Unsupported
    );
    let (exit_valid, _) = invoke_cli(&[], &fixture.wire_request());
    assert_eq!(exit_valid, 3);
}

#[test]
fn configured_sdk_preserves_asset_build_across_rebuilders_and_executes_sequence() {
    kinekino_platform::install();
    let fixture = Fixture::new("sdk", &std::env::current_exe().unwrap());
    let host = OpenedAssetBuildHost::open(&fixture.config_path, &fixture.config_sha256).unwrap();
    let direct = DirectAssetBuilder::from_host(&host);
    let sdk = PlayerSdk::default()
        .with_asset_build(direct)
        .with_frame_capture(kinekino_player::application::frame_capture::UnavailableFrameCapture)
        .with_playback_status(
            kinekino_player::application::playback_status::UnavailablePlaybackStatus,
        )
        .with_playback_control(
            kinekino_player::application::playback_control::UnavailablePlaybackControl,
        )
        .with_review_store(kinekino_player::application::model_review::UnavailableReviewStore);

    let cap = sdk.execute(Request::new("capabilities")).data.unwrap();
    assert_eq!(cap["asset_build"]["available"], true);
    assert_eq!(
        cap["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["command"] == COMMAND)
            .unwrap()["status"],
        "supported"
    );
    let mut schema_req = Request::new("schema");
    schema_req.payload = json!({"command": "asset_projects.create"});
    assert_eq!(
        sdk.execute(schema_req.clone()).data.unwrap()["constraints"]["build_assets_supported"],
        true
    );
    let root_only_sdk = PlayerSdk::default()
        .with_asset_project_store(AssetProjectFiles::open(&fixture.root.join("projects")).unwrap());
    assert_eq!(
        root_only_sdk.execute(schema_req).data.unwrap()["constraints"]["build_assets_supported"],
        false
    );

    // Reject all-false outputs -> InvalidArgument
    let mut no_outputs = fixture.request_dto();
    no_outputs.outputs = Default::default();
    no_outputs.outputs.rgba_png = false;
    no_outputs.outputs.mask_png = false;
    no_outputs.outputs.manifest_json = false;
    assert_eq!(
        sdk.build_assets(RequestContext::default(), no_outputs)
            .unwrap_err()
            .code,
        ErrorCode::InvalidArgument
    );

    // Reject unreviewed without ack -> NeedsInput
    let mut no_ack = fixture.request_dto();
    no_ack.acknowledge_unreviewed_masks = Some(false);
    assert_eq!(
        sdk.build_assets(RequestContext::default(), no_ack)
            .unwrap_err()
            .code,
        ErrorCode::NeedsInput
    );

    // Execute valid SourceVideoClock sequence with Reference + UnreviewedAcknowledged + PreserveGap
    let receipt = sdk
        .build_assets(RequestContext::default(), fixture.request_dto())
        .unwrap();
    assert!(!receipt.quality_approved);
    assert!(!receipt.colorimetry_verified);
    assert!(!receipt.manifest.quality_approved);
    assert!(!receipt.manifest.colorimetry_verified);
    assert_eq!(
        receipt.manifest.sequence.order_basis,
        AssetOrderBasis::SourceVideoClock
    );
    assert_eq!(receipt.manifest.sequence.frame_count.0, 3);
    assert_eq!(receipt.manifest.sequence.available_count.0, 2);
    assert_eq!(receipt.manifest.sequence.missing_count.0, 1);
    assert_eq!(receipt.manifest.recomposition.len(), 2);
    assert!(receipt.manifest.recomposition.iter().all(|r| r.passed));
    // f1 uses Reference -> unreviewed_mask_warning == false; f3 uses UnreviewedAcknowledged -> true
    assert!(!receipt.manifest.layers[0].unreviewed_mask_warning);
    assert!(receipt.manifest.layers[2].unreviewed_mask_warning);
    let out_dir = PathBuf::from(&receipt.output_dir);
    assert!(out_dir.join("manifest.json").is_file());
    let manifest_disk: AssetBundleManifest =
        serde_json::from_slice(&fs::read(out_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest_disk.sequence, receipt.manifest.sequence);

    // Overwrite same pinned revision -> RevisionConflict
    assert_eq!(
        sdk.build_assets(RequestContext::default(), fixture.request_dto())
            .unwrap_err()
            .code,
        ErrorCode::RevisionConflict
    );
}

#[test]
fn localhost_endpoint_and_local_cli_enforce_context_combo_and_path_guards() {
    kinekino_platform::install();
    let cli_bin = PathBuf::from(cli_exe::kinekino_cli_exe());
    let fixture = Fixture::new("cli", &cli_bin);

    // Local CLI with relative / UNC / URL config path or forbidden combos -> exit 2
    let sha = &fixture.config_sha256;
    for bad_args in [
        vec![
            "capabilities",
            "--asset-build-config",
            "relative.json",
            "--asset-build-config-sha256",
            sha,
        ],
        vec![
            "capabilities",
            "--asset-build-config",
            r"\\server\share\a.json",
            "--asset-build-config-sha256",
            sha,
        ],
        vec![
            "capabilities",
            "--asset-build-config",
            "https://example.invalid/a.json",
            "--asset-build-config-sha256",
            sha,
        ],
        vec![
            "capabilities",
            "--asset-build-config",
            fixture.config_path.to_str().unwrap(),
            "--asset-build-config-sha256",
            sha,
            "--endpoint",
            "unused",
        ],
        vec![
            "capabilities",
            "--asset-build-config",
            fixture.config_path.to_str().unwrap(),
            "--asset-build-config-sha256",
            sha,
            "--asset-project-root",
            fixture.root.to_str().unwrap(),
        ],
    ] {
        let (code, resp) = invoke_cli(&bad_args[1..], &Request::new("capabilities"));
        assert_eq!(code, 2, "args={bad_args:?} resp={resp}");
        assert_eq!(resp["error"]["code"], "invalid_argument");
    }

    // Local CLI execution with --asset-build-config succeeds and emits RGBA PNG + Gray8 mask PNG + manifest.json
    let (code, cli_resp) = invoke_cli(
        &[
            "--asset-build-config",
            fixture.config_path.to_str().unwrap(),
            "--asset-build-config-sha256",
            sha,
        ],
        &fixture.wire_request(),
    );
    assert_eq!(code, 0, "{cli_resp}");
    let receipt: AssetBuildReceipt = serde_json::from_value(cli_resp["data"].clone()).unwrap();
    assert!(receipt.manifest.recomposition.iter().all(|r| r.passed));

    // LocalHost + EndpointClient (pinned to current_exe) tests AssetClient::build_assets,
    // context rejection (Unsupported), and overwrite refusal (RevisionConflict).
    let ep_fixture = Fixture::new("ep", &std::env::current_exe().unwrap());
    let host_open =
        OpenedAssetBuildHost::open(&ep_fixture.config_path, &ep_fixture.config_sha256).unwrap();
    let local_sdk =
        PlayerSdk::default().with_asset_build(DirectAssetBuilder::from_host(&host_open));
    let transport = TransportOptions {
        timeout: std::time::Duration::from_secs(15),
    };
    let local_host = LocalHost::start(Arc::new(local_sdk), transport).unwrap();
    let ep_client = EndpointClient::new(local_host.endpoint(), transport).unwrap();
    for field in ["timeout_ms", "idempotency_key", "expected_revision"] {
        let mut req = ep_fixture.wire_request();
        match field {
            "timeout_ms" => req.context.timeout_ms = Some(1000),
            "idempotency_key" => req.context.idempotency_key = Some("idem-1".into()),
            _ => req.context.expected_revision = Some("1".into()),
        }
        assert_eq!(
            ep_client.execute(req).error.unwrap().code,
            ErrorCode::Unsupported
        );
    }
    let ep_receipt = ep_client
        .build_assets(RequestContext::default(), ep_fixture.request_dto())
        .unwrap();
    assert!(ep_receipt.manifest.recomposition.iter().all(|r| r.passed));
    let (ep_code, ep_resp) = invoke_cli(
        &[
            "--endpoint",
            local_host.endpoint(),
            "--transport-timeout-ms",
            "15000",
        ],
        &ep_fixture.wire_request(),
    );
    assert_eq!(ep_code, 5, "already built -> RevisionConflict: {ep_resp}");
    assert_eq!(ep_resp["error"]["code"], "revision_conflict");
}

#[test]
fn scaled_2x_checkerboard_succeeds_in_direct_asset_builder_and_sdk() {
    struct NoCancel;
    impl MutationControl for NoCancel {
        fn checkpoint(&self) -> Result<(), ApiError> {
            Ok(())
        }
    }
    kinekino_platform::install();
    for (tag, trim) in [("cb2x-trim", true), ("cb2x-notrim", false)] {
        let fixture = Fixture::new_2x_checkerboard(tag, &std::env::current_exe().unwrap(), trim);
        let host =
            OpenedAssetBuildHost::open(&fixture.config_path, &fixture.config_sha256).unwrap();
        let direct = DirectAssetBuilder::from_host(&host);
        let direct_receipt = direct.build(&fixture.request_dto(), &NoCancel).unwrap();
        assert_eq!(direct_receipt.manifest.recomposition.len(), 1);
        let rec = &direct_receipt.manifest.recomposition[0];
        assert!(rec.passed, "DirectAssetBuilder trim={trim} failed: {rec:?}");
        assert!(!rec.scale_is_identity);
        assert!(rec.max_rgb_diff <= 2 && rec.max_alpha_diff <= 1);

        let sdk_fixture = Fixture::new_2x_checkerboard(
            &format!("{tag}-sdk"),
            &std::env::current_exe().unwrap(),
            trim,
        );
        let sdk_host =
            OpenedAssetBuildHost::open(&sdk_fixture.config_path, &sdk_fixture.config_sha256)
                .unwrap();
        let sdk = PlayerSdk::default().with_asset_build(DirectAssetBuilder::from_host(&sdk_host));
        let sdk_receipt = sdk
            .build_assets(RequestContext::default(), sdk_fixture.request_dto())
            .unwrap();
        assert!(sdk_receipt.manifest.recomposition[0].passed);
    }
}

#[test]
fn direct_asset_builder_cleans_up_partial_staging_on_cancellation_and_allows_retry() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct CountCheckpoints(AtomicUsize);
    impl MutationControl for CountCheckpoints {
        fn checkpoint(&self) -> Result<(), ApiError> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }
    struct CancelAt {
        target: usize,
        count: AtomicUsize,
    }
    impl MutationControl for CancelAt {
        fn checkpoint(&self) -> Result<(), ApiError> {
            if self.count.fetch_add(1, Ordering::Relaxed) >= self.target {
                Err(ApiError::new(
                    ErrorCode::Cancelled,
                    "Cancelled mid-emit during direct build",
                ))
            } else {
                Ok(())
            }
        }
    }

    kinekino_platform::install();
    let count_fixture = Fixture::new("cancel-count", &std::env::current_exe().unwrap());
    let count_host =
        OpenedAssetBuildHost::open(&count_fixture.config_path, &count_fixture.config_sha256)
            .unwrap();
    let counter = CountCheckpoints(AtomicUsize::new(0));
    DirectAssetBuilder::from_host(&count_host)
        .build(&count_fixture.request_dto(), &counter)
        .unwrap();
    let total_checkpoints = counter.0.load(Ordering::Relaxed);
    assert!(total_checkpoints > 3);

    // Cancel during the final file emission loop (after earlier files have already been emitted).
    let fixture = Fixture::new("cancel-retry", &std::env::current_exe().unwrap());
    let host = OpenedAssetBuildHost::open(&fixture.config_path, &fixture.config_sha256).unwrap();
    let direct = DirectAssetBuilder::from_host(&host);
    let cancel = CancelAt {
        target: total_checkpoints - 2,
        count: AtomicUsize::new(0),
    };
    let err = direct.build(&fixture.request_dto(), &cancel).unwrap_err();
    assert_eq!(err.code, ErrorCode::Cancelled);

    let artifact_root = fixture.root.join("artifacts");
    let entries: Vec<_> = fs::read_dir(&artifact_root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        entries.is_empty(),
        "partial direct staging or output leaked on cancel: {entries:?}"
    );

    let ok = CountCheckpoints(AtomicUsize::new(0));
    let receipt = direct.build(&fixture.request_dto(), &ok).unwrap();
    assert!(
        PathBuf::from(&receipt.output_dir)
            .join("manifest.json")
            .is_file()
    );
}
