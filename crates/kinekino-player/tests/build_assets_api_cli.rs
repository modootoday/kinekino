//! `production.build_assets` SDK, `LocalHost`, `EndpointClient`, and local CLI contract.
#[path = "support/cli_exe.rs"]
mod cli_exe;

use kinekino_player::{
    application::{
        api::{
            ApplicationClient, AssetClient, ErrorCode, PlayerSdk, Request, RequestContext,
            capabilities::COMMANDS,
        },
        asset_bundle::{
            AssetBuildReceipt, AssetBundleManifest, AssetOutputSelection, BuildAssetsRequest,
            MissingAssetFramePolicy, SavedAssetProjectPin,
        },
        asset_projects,
    },
    domain::{api_values::DecimalU64, asset_generation::*, clip_document::SourceClock},
    infrastructure::{
        asset_build_jobs::{AssetBuildHostConfig, DirectAssetBuilder, OpenedAssetBuildHost},
        asset_inputs::{FixedAssetMask, FixedAssetReview, FixedObservedFrame},
        asset_projects::AssetProjectFiles,
        content_digest,
        local_host::{EndpointClient, LocalHost, TransportOptions},
    },
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

const COMMAND: &str = "production.build_assets";

struct Fixture {
    root: PathBuf,
    config_path: PathBuf,
    config_sha256: String,
    pin: SavedAssetProjectPin,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn sha256_bytes(bytes: &[u8]) -> String {
    content_digest::sha256(&mut Cursor::new(bytes), 512 * 1024 * 1024)
        .unwrap()
        .1
}

fn encode_png(w: u32, h: u32, rgba: bool, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(if rgba {
        png::ColorType::Rgba
    } else {
        png::ColorType::Grayscale
    });
    enc.set_depth(png::BitDepth::Eight);
    if rgba {
        enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    }
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
    out
}

fn clock() -> SourceClock {
    SourceClock {
        origin_pts: "0".into(),
        time_base_numerator: 1,
        time_base_denominator: 90000,
        observation_sha256: "c".repeat(64),
    }
}

fn video_pos(pts: &str) -> AssetVideoPosition {
    AssetVideoPosition {
        source_sha256: "b".repeat(64),
        stream_index: 0,
        pts: pts.into(),
        clock: clock(),
        rotation_degrees: 0,
    }
}

fn obs_pin(id: &str, pts: &str, sha: &str) -> AssetImagePin {
    AssetImagePin {
        blob: AssetBlobPin {
            artifact_id: id.into(),
            revision: DecimalU64(1),
            sha256: sha.into(),
        },
        width: 4,
        height: 4,
        origin: AssetFrameOrigin::ObservedVideo {
            source_sha256: "b".repeat(64),
            stream_index: 0,
            pts: pts.into(),
            clock: clock(),
            rotation_degrees: 0,
        },
        declared_color: AssetColor::Srgb,
    }
}

fn mask_pin(id: &str, source: &AssetImagePin, sha: &str) -> AssetMaskPin {
    AssetMaskPin {
        blob: AssetBlobPin {
            artifact_id: id.into(),
            revision: DecimalU64(1),
            sha256: sha.into(),
        },
        source: source.clone(),
        encoding: AssetMaskEncoding::Gray8Coverage,
        origin: AssetMaskOrigin::ImportedUnverified,
    }
}

fn make_layer(layer_id: &str, kind: LayerKind, transform: AssetTransform) -> AssetLayer {
    let layer_locked = false;
    AssetLayer {
        layer_id: layer_id.into(),
        kind,
        visible: true,
        locked: layer_locked,
        transform,
    }
}

impl Fixture {
    fn new(tag: &str, producer_path: &Path) -> Self {
        let root = std::env::temp_dir().join(format!(
            "kk-build-assets-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let (projects, artifacts, inputs_dir) = (
            root.join("projects"),
            root.join("artifacts"),
            root.join("inputs"),
        );
        for d in [&projects, &artifacts, &inputs_dir] {
            fs::create_dir_all(d).unwrap();
        }
        let mut rgba = vec![0_u8; 4 * 4 * 4];
        let mut mask = vec![0_u8; 4 * 4];
        for y in 0..4_u32 {
            for x in 0..4_u32 {
                let idx = (y * 4 + x) as usize;
                rgba[idx * 4..idx * 4 + 4].copy_from_slice(&[
                    (40 + x * 40) as u8,
                    (30 + y * 40) as u8,
                    200,
                    255,
                ]);
                mask[idx] = if (1..3).contains(&x) && (1..3).contains(&y) {
                    255
                } else {
                    0
                };
            }
        }
        let img1_bytes = encode_png(4, 4, true, &rgba);
        let mask1_bytes = encode_png(4, 4, false, &mask);
        let (img1_path, mask1_path) = (inputs_dir.join("frame1.png"), inputs_dir.join("mask1.png"));
        fs::write(&img1_path, &img1_bytes).unwrap();
        fs::write(&mask1_path, &mask1_bytes).unwrap();
        let (img_sha, mask_sha) = (sha256_bytes(&img1_bytes), sha256_bytes(&mask1_bytes));
        let img1 = obs_pin("img-1", "1000", &img_sha);
        let img3 = obs_pin("img-3", "3000", &img_sha);
        let mask1 = mask_pin("mask-1", &img1, &mask_sha);
        let mask3 = mask_pin("mask-3", &img3, &mask_sha);
        let review1 = AssetBlobPin {
            artifact_id: "review-1".into(),
            revision: DecimalU64(1),
            sha256: "d".repeat(64),
        };
        let fg_transform = AssetTransform {
            trim: true,
            mask_threshold: 0,
            feather_radius: 1,
            scale: PixelScale {
                numerator: 1,
                denominator: 1,
            },
            pivot: NormalizedPivot::from_preset(PivotPreset::Center).unwrap(),
            alpha_mode: AlphaMode::Straight,
            color: AssetColor::Srgb,
        };
        let bg_transform = AssetTransform {
            alpha_mode: AlphaMode::Premultiplied,
            ..fg_transform
        };
        let doc = AssetDocument {
            schema_version: "asset-project/1".into(),
            document_id: "seq-doc".into(),
            revision: DecimalU64(1),
            sources: BTreeMap::from([
                (
                    "f1".into(),
                    AssetFrameSlot {
                        position: AssetFramePosition::Video {
                            expected: video_pos("1000"),
                        },
                        selected_image: Some(img1.clone()),
                    },
                ),
                (
                    "f2".into(),
                    AssetFrameSlot {
                        position: AssetFramePosition::Video {
                            expected: video_pos("2000"),
                        },
                        selected_image: None,
                    },
                ),
                (
                    "f3".into(),
                    AssetFrameSlot {
                        position: AssetFramePosition::Video {
                            expected: video_pos("3000"),
                        },
                        selected_image: Some(img3.clone()),
                    },
                ),
            ]),
            order_basis: AssetOrderBasis::SourceVideoClock,
            frames: vec![
                AssetFrameEntry::Available {
                    frame_id: "f1".into(),
                    input: Box::new(AssetFrameInput {
                        image: img1.clone(),
                        mask: mask1.clone(),
                        review: AssetMaskReview::Reference {
                            record: review1.clone(),
                        },
                    }),
                },
                AssetFrameEntry::Missing {
                    frame_id: "f2".into(),
                    reason: "dropped video frame".into(),
                },
                AssetFrameEntry::Available {
                    frame_id: "f3".into(),
                    input: Box::new(AssetFrameInput {
                        image: img3.clone(),
                        mask: mask3.clone(),
                        review: AssetMaskReview::UnreviewedAcknowledged {
                            mask: mask3.blob.clone(),
                        },
                    }),
                },
            ],
            layers: vec![
                make_layer("fg", LayerKind::Foreground, fg_transform),
                make_layer("bg", LayerKind::Background, bg_transform),
            ],
        };
        let store = AssetProjectFiles::open(&projects).unwrap();
        let saved = asset_projects::create(&store, &doc).unwrap();
        let producer_sha256 = sha256_bytes(&fs::read(producer_path).unwrap());
        let config = json!({
            "schema_version": "asset-build-host/1",
            "build": AssetBuildHostConfig {
                producer_sha256,
                project_root: projects,
                artifact_root: artifacts,
                images: BTreeMap::new(),
                observed_frames: BTreeMap::from([
                    ("img-1".into(), FixedObservedFrame { pin: img1, path: img1_path.clone() }),
                    ("img-3".into(), FixedObservedFrame { pin: img3, path: img1_path }),
                ]),
                masks: BTreeMap::from([
                    ("mask-1".into(), FixedAssetMask { pin: mask1.clone(), path: mask1_path.clone() }),
                    ("mask-3".into(), FixedAssetMask { pin: mask3, path: mask1_path }),
                ]),
                reviews: BTreeMap::from([
                    ("review-1".into(), FixedAssetReview { record: review1, mask: mask1, usable: true }),
                ]),
            }
        });
        let config_bytes = serde_json::to_vec_pretty(&config).unwrap();
        let config_sha256 = sha256_bytes(&config_bytes);
        let config_path = root.join("asset-host.json");
        fs::write(&config_path, config_bytes).unwrap();
        Self {
            root,
            config_path,
            config_sha256,
            pin: SavedAssetProjectPin {
                document_id: "seq-doc".into(),
                publication_revision: DecimalU64(1),
                publication_sha256: saved.publication_sha256,
            },
        }
    }

    fn request_dto(&self) -> BuildAssetsRequest {
        BuildAssetsRequest {
            project: self.pin.clone(),
            missing_frames: MissingAssetFramePolicy::PreserveGap,
            review_artifact_only: true,
            outputs: AssetOutputSelection::default(),
            acknowledge_unreviewed_masks: None,
        }
    }

    fn wire_request(&self) -> Request {
        let mut req = Request::new(COMMAND);
        req.context.request_id = "build-assets-req".into();
        req.payload = serde_json::to_value(self.request_dto()).unwrap();
        req
    }
}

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
    no_outputs.outputs = AssetOutputSelection {
        rgba_png: false,
        mask_png: false,
        manifest_json: false,
    };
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
    let local_host = LocalHost::start(Arc::new(local_sdk), TransportOptions::default()).unwrap();
    let ep_client =
        EndpointClient::new(local_host.endpoint(), TransportOptions::default()).unwrap();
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
        &["--endpoint", local_host.endpoint()],
        &ep_fixture.wire_request(),
    );
    assert_eq!(ep_code, 5, "already built -> RevisionConflict: {ep_resp}");
    assert_eq!(ep_resp["error"]["code"], "revision_conflict");
}
