//! `production.segment_subject` SDK, `LocalHost`, `EndpointClient`, and CLI `--endpoint` contract.
#[path = "support/cli_exe.rs"]
mod cli_exe;

use kinekino_player::{
    application::{
        api::{ApplicationClient, ErrorCode, PlaybackClient, PlayerSdk, Request, RequestContext},
        workspace_read::MaskReviewState,
    },
    domain::{
        api_values::DecimalU64,
        segment_subject::{SegmentSubjectReceipt, SegmentSubjectRequest},
    },
    infrastructure::{
        content_digest,
        local_host::{EndpointClient, LocalHost, TransportOptions},
        segment_subject::MockSubjectSegmentation,
    },
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Cursor, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

const COMMAND: &str = "production.segment_subject";

struct Fixture {
    root: PathBuf,
    source_bytes: Vec<u8>,
    source_sha256: String,
    source_path: PathBuf,
    output_mask_path: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "kk-segment-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let mut source_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut source_bytes, 8, 8);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[128u8; 8 * 8 * 3]).unwrap();
            writer.finish().unwrap();
        }
        let source_path = root.join("source.png");
        fs::write(&source_path, &source_bytes).unwrap();
        let source_sha256 = content_digest::sha256(
            &mut Cursor::new(&source_bytes),
            kinekino_player::domain::frame_capture::MAX_FRAME_PNG_BYTES,
        )
        .unwrap()
        .1;
        Self {
            output_mask_path: root.join("mask.png"),
            source_path,
            source_bytes,
            source_sha256,
            root,
        }
    }

    fn request_dto(&self) -> SegmentSubjectRequest {
        SegmentSubjectRequest {
            source_path: self.source_path.to_string_lossy().into_owned(),
            expected_source_sha256: Some(self.source_sha256.clone()),
            output_mask_path: self.output_mask_path.to_string_lossy().into_owned(),
            model: "mock/segment".into(),
            source_pts_us: Some(DecimalU64(123_456)),
            confirmed: false,
        }
    }

    fn wire_request(&self) -> Request {
        let mut req = Request::new(COMMAND);
        req.context.request_id = "segment-explicit-req".into();
        req.payload = serde_json::to_value(self.request_dto()).unwrap();
        req
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn invoke_cli(endpoint: Option<&str>, request: &Request) -> (i32, Value) {
    let mut cmd = Command::new(cli_exe::kinekino_cli_exe());
    if let Some(ep) = endpoint {
        cmd.args(["--endpoint", ep]);
    }
    cmd.args(["--input", "-"])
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
        "unexpected CLI stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    (
        output.status.code().unwrap(),
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

fn assert_valid_receipt(fixture: &Fixture, receipt: &SegmentSubjectReceipt) {
    assert_eq!(receipt.width_px, 8);
    assert_eq!(receipt.height_px, 8);
    assert_eq!(receipt.source_sha256, fixture.source_sha256);
    assert_eq!(receipt.source_pts_us, DecimalU64(123_456));
    assert!(receipt.coverage > 0.0 && receipt.coverage < 1.0);
    assert_eq!(receipt.subject.review_state, MaskReviewState::Unreviewed);
    let alpha = receipt.subject.alpha_asset.as_ref().expect("alpha_asset");
    assert_eq!(alpha.asset_id, receipt.output_mask_sha256);
    assert_eq!(alpha.path, receipt.output_mask_path);

    let pts = receipt.subject.polygon_px.as_ref().expect("polygon_px");
    assert!(pts.len() >= 4);
    assert!(
        pts.iter()
            .all(|p| p.x >= 0 && p.y >= 0 && p.x <= 8 && p.y <= 8)
    );

    let out_bytes = fs::read(&fixture.output_mask_path).expect("mask PNG written");
    let (_, actual_sha) = content_digest::sha256(
        &mut Cursor::new(&out_bytes),
        kinekino_player::domain::frame_capture::MAX_FRAME_PNG_BYTES,
    )
    .unwrap();
    assert_eq!(actual_sha, receipt.output_mask_sha256);
    let reader = png::Decoder::new(Cursor::new(&out_bytes))
        .read_info()
        .unwrap();
    assert_eq!((reader.info().width, reader.info().height), (8, 8));
    assert_eq!(reader.info().bit_depth, png::BitDepth::Eight);
    assert!(matches!(
        reader.info().color_type,
        png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha | png::ColorType::Rgba
    ));
    assert_eq!(
        fs::read(&fixture.source_path).unwrap(),
        fixture.source_bytes
    );
}

#[test]
fn unconfigured_sdk_keeps_segment_subject_unsupported_and_preserves_3_supported_commands() {
    kinekino_platform::install();
    let sdk = PlayerSdk::default();
    let cap = sdk.execute(Request::new("capabilities")).data.unwrap();
    assert_eq!(cap["subject_segmentation"]["available"], false);
    let supported_count = cap["commands"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["status"] == "supported")
        .count();
    assert_eq!(supported_count, 3);
    assert_eq!(
        cap["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["command"] == COMMAND)
            .unwrap()["status"],
        "unsupported"
    );
    let mut schema = Request::new("schema");
    schema.payload = json!({"command": COMMAND});
    assert_eq!(sdk.execute(schema).data.unwrap()["status"], "unsupported");

    let fixture = Fixture::new("unconfigured");
    assert_eq!(
        sdk.execute(fixture.wire_request()).error.unwrap().code,
        ErrorCode::Unsupported
    );
    assert!(!fixture.output_mask_path.exists());
}

#[test]
fn configured_sdk_preserves_port_across_reconstructing_builders_and_executes_mock() {
    kinekino_platform::install();
    let fixture = Fixture::new("builders");
    let sdk = PlayerSdk::default()
        .with_subject_segmentation(MockSubjectSegmentation)
        .with_frame_capture(kinekino_player::application::frame_capture::UnavailableFrameCapture)
        .with_playback_status(
            kinekino_player::application::playback_status::UnavailablePlaybackStatus,
        )
        .with_playback_control(
            kinekino_player::application::playback_control::UnavailablePlaybackControl,
        )
        .with_review_store(kinekino_player::application::model_review::UnavailableReviewStore);

    let cap = sdk.execute(Request::new("capabilities")).data.unwrap();
    assert_eq!(cap["subject_segmentation"]["available"], true);
    assert_eq!(cap["subject_segmentation"]["review_state"], "unreviewed");
    assert_eq!(
        cap["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["command"] == COMMAND)
            .unwrap()["status"],
        "supported"
    );

    let receipt = sdk
        .segment_subject(RequestContext::default(), fixture.request_dto())
        .expect("configured SDK executes MockSubjectSegmentation");
    assert_valid_receipt(&fixture, &receipt);
}

#[test]
fn localhost_endpoint_client_and_cli_execute_and_enforce_conflicts_and_context() {
    kinekino_platform::install();
    let fixture = Fixture::new("endpoint");
    let host = LocalHost::start(
        Arc::new(PlayerSdk::default().with_subject_segmentation(MockSubjectSegmentation)),
        TransportOptions::default(),
    )
    .unwrap();

    // Unsupported context options rejected before backend
    for field in ["timeout_ms", "idempotency_key", "expected_revision"] {
        let mut req = fixture.wire_request();
        match field {
            "timeout_ms" => req.context.timeout_ms = Some(1000),
            "idempotency_key" => req.context.idempotency_key = Some("idem-1".into()),
            _ => req.context.expected_revision = Some("1".into()),
        }
        let resp = EndpointClient::new(host.endpoint(), TransportOptions::default())
            .unwrap()
            .execute(req);
        assert_eq!(resp.error.unwrap().code, ErrorCode::Unsupported);
        assert!(!fixture.output_mask_path.exists());
    }

    // Wrong expected_source_sha256 -> RevisionConflict, no file written
    let mut bad_sha_dto = fixture.request_dto();
    bad_sha_dto.expected_source_sha256 = Some("0".repeat(64));
    let client = EndpointClient::new(host.endpoint(), TransportOptions::default()).unwrap();
    let err = client
        .segment_subject(RequestContext::default(), bad_sha_dto)
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::RevisionConflict);
    assert!(!fixture.output_mask_path.exists());

    // CLI --endpoint succeeds and writes mask PNG atomically
    let (code, cli_resp) = invoke_cli(Some(host.endpoint()), &fixture.wire_request());
    assert_eq!(code, 0, "{cli_resp}");
    assert_eq!(cli_resp["ok"], true, "{cli_resp}");
    let receipt: SegmentSubjectReceipt =
        serde_json::from_value(cli_resp["data"].clone()).expect("typed receipt");
    assert_valid_receipt(&fixture, &receipt);

    // Overwrite on same output_mask_path -> RevisionConflict
    let (code2, cli_resp2) = invoke_cli(Some(host.endpoint()), &fixture.wire_request());
    assert_eq!(code2, 5, "{cli_resp2}");
    assert_eq!(cli_resp2["error"]["code"], "revision_conflict");

    // Unconfigured CLI without --endpoint keeps default unsupported for valid local input
    let mut second_dto = fixture.request_dto();
    second_dto.output_mask_path = fixture
        .root
        .join("mask2.png")
        .to_string_lossy()
        .into_owned();
    let mut req2 = Request::new(COMMAND);
    req2.payload = serde_json::to_value(second_dto).unwrap();
    let (code3, cli_resp3) = invoke_cli(None, &req2);
    assert_eq!(code3, 3, "{cli_resp3}");
    assert_eq!(cli_resp3["error"]["code"], "unsupported");
    assert!(!fixture.root.join("mask2.png").exists());
}

#[test]
fn mock_segmentation_rejects_forward_slash_unc_without_fs_access() {
    kinekino_platform::install();
    let sdk = PlayerSdk::default().with_subject_segmentation(MockSubjectSegmentation);
    let fixture = Fixture::new("unc");
    let err = sdk
        .segment_subject(
            RequestContext::default(),
            SegmentSubjectRequest {
                source_path: "//localhost/nonexistent_share_probe/a.png".into(),
                expected_source_sha256: None,
                output_mask_path: fixture.output_mask_path.to_string_lossy().into_owned(),
                model: "mock/segment".into(),
                source_pts_us: Some(DecimalU64(0)),
                confirmed: false,
            },
        )
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgument, "{err:?}");
}

#[test]
fn mock_segmentation_accepts_4k_16bit_rgba_png() {
    kinekino_platform::install();
    let sdk = PlayerSdk::default().with_subject_segmentation(MockSubjectSegmentation);
    let fixture = Fixture::new("4k16");
    let mut png_4k = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_4k, 3840, 2160);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Sixteen);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![0u8; 3840 * 2160 * 8])
            .unwrap();
        writer.finish().unwrap();
    }
    assert!(
        png_4k.len() as u64 <= kinekino_player::domain::frame_capture::MAX_FRAME_PNG_BYTES,
        "compressed size {}",
        png_4k.len()
    );
    fs::write(&fixture.source_path, &png_4k).unwrap();
    let receipt = sdk
        .segment_subject(
            RequestContext::default(),
            SegmentSubjectRequest {
                source_path: fixture.source_path.to_string_lossy().into_owned(),
                expected_source_sha256: None,
                output_mask_path: fixture.output_mask_path.to_string_lossy().into_owned(),
                model: "mock/segment".into(),
                source_pts_us: Some(DecimalU64(0)),
                confirmed: false,
            },
        )
        .expect("4K 16-bit RGBA PNG within frame budget should succeed");
    assert_eq!(receipt.width_px, 3840);
    assert_eq!(receipt.height_px, 2160);
    assert_eq!(receipt.subject.review_state, MaskReviewState::Unreviewed);
    assert!(receipt.coverage > 0.0 && receipt.coverage < 1.0);
}
