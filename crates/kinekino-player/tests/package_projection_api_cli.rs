//! `production.package_projection` SDK, `LocalHost`, `EndpointClient`, CLI, and GLB round-trip contract.
#[path = "support/cli_exe.rs"]
mod cli_exe;

use kinekino_inference::DepthKind;
use kinekino_player::{
    application::{
        api::{
            ApplicationClient, AssetClient, ErrorCode, PlayerSdk, Request, RequestContext,
            capabilities::COMMANDS,
        },
        projection::ProjectionPackagePort,
    },
    domain::{
        api_values::DecimalU64,
        projection::{
            CameraInput, DepthEditOptions, GlTfAlphaMode, PackageProjectionReceipt,
            PackageProjectionRequest, ProjectionDepthSource, ProjectionGeometryMode,
            ProjectionSubMode,
        },
    },
    infrastructure::{
        content_digest,
        local_host::{EndpointClient, LocalHost, TransportOptions},
        projection::{LocalProjectionPackager, parse_and_validate_glb},
    },
};
use serde_json::Value;
use std::{
    fs,
    io::{Cursor, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const COMMAND: &str = "production.package_projection";

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    root: PathBuf,
    rgb_path: PathBuf,
    rgb_sha256: String,
    mask_path: PathBuf,
    mask_sha256: String,
    depth_path: PathBuf,
    depth_sha256: String,
    output_dir: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "kk-proj-{tag}-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();

        // 8x8 RGB PNG with crisp colors.
        let mut rgb_pixels = Vec::with_capacity(8 * 8 * 3);
        for y in 0..8u8 {
            for x in 0..8u8 {
                rgb_pixels.extend_from_slice(&[x * 30, y * 30, 180]);
            }
        }
        let rgb_bytes = encode_png(8, 8, png::ColorType::Rgb, png::BitDepth::Eight, &rgb_pixels);
        let rgb_path = root.join("rgb.png");
        fs::write(&rgb_path, &rgb_bytes).unwrap();
        let rgb_sha256 = sha256(&rgb_bytes);

        // 8x8 Gray8 mask: center 4x4 foreground (255), outer background (0).
        let mut mask_pixels = vec![0u8; 64];
        for y in 2..6 {
            for x in 2..6 {
                mask_pixels[y * 8 + x] = 255;
            }
        }
        let mask_bytes = encode_png(
            8,
            8,
            png::ColorType::Grayscale,
            png::BitDepth::Eight,
            &mask_pixels,
        );
        let mask_path = root.join("mask.png");
        fs::write(&mask_path, &mask_bytes).unwrap();
        let mask_sha256 = sha256(&mask_bytes);

        // 8x8 16-bit grayscale depth: center 4x4 at 55000, background gradient 4000..12000.
        let mut depth_bytes_raw = Vec::with_capacity(64 * 2);
        for y in 0..8u16 {
            for x in 0..8u16 {
                let d: u16 = if (2..6).contains(&x) && (2..6).contains(&y) {
                    55_000
                } else {
                    4_000 + (x + y) * 500
                };
                depth_bytes_raw.extend_from_slice(&d.to_be_bytes());
            }
        }
        let depth_bytes = encode_png(
            8,
            8,
            png::ColorType::Grayscale,
            png::BitDepth::Sixteen,
            &depth_bytes_raw,
        );
        let depth_path = root.join("depth.png");
        fs::write(&depth_path, &depth_bytes).unwrap();
        let depth_sha256 = sha256(&depth_bytes);

        Self {
            output_dir: root.join("out"),
            rgb_path,
            rgb_sha256,
            mask_path,
            mask_sha256,
            depth_path,
            depth_sha256,
            root,
        }
    }

    fn request_dto(&self) -> PackageProjectionRequest {
        PackageProjectionRequest {
            source_rgb_path: self.rgb_path.to_string_lossy().into_owned(),
            expected_source_rgb_sha256: Some(self.rgb_sha256.clone()),
            source_mask_path: Some(self.mask_path.to_string_lossy().into_owned()),
            expected_source_mask_sha256: Some(self.mask_sha256.clone()),
            output_dir: self.output_dir.to_string_lossy().into_owned(),
            sub_mode: ProjectionSubMode::ProjectionPackage,
            geometry_mode: ProjectionGeometryMode::ConstrainedDepthMesh,
            depth_source: ProjectionDepthSource::MockEstimateDepth {
                model: "mock/depth".into(),
                depth_kind: DepthKind::Relative,
            },
            depth_edit: DepthEditOptions {
                invert_depth: false,
                range_min: 0.0,
                range_max: 1.0,
                plane_count: 3,
                grid_step: 1,
                discontinuity_threshold: 0.15,
                metric_bounds_meters: None,
            },
            camera: CameraInput::default(),
            alpha_mode: Some(GlTfAlphaMode::Blend),
            opacity: Some(1.0),
            source_pts_us: Some(DecimalU64(42_000)),
            source_rotation_deg: 0,
            confirmed: false,
            full_3d: false,
            rigging: false,
            vertex_budget: None,
        }
    }

    fn wire_request(&self) -> Request {
        let mut req = Request::new(COMMAND);
        req.context.request_id = "proj-req-1".into();
        req.payload = serde_json::to_value(self.request_dto()).unwrap();
        req
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn encode_png(w: u32, h: u32, color: png::ColorType, depth: png::BitDepth, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(color);
        encoder.set_depth(depth);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
    }
    out
}

fn sha256(bytes: &[u8]) -> String {
    content_digest::sha256(
        &mut Cursor::new(bytes),
        kinekino_player::domain::frame_capture::MAX_FRAME_PNG_BYTES,
    )
    .unwrap()
    .1
}

fn invoke_cli(endpoint: Option<&str>, request: &Request) -> (i32, Value) {
    let mut cmd = Command::new(cli_exe::kinekino_cli_exe());
    if let Some(ep) = endpoint {
        cmd.args(["--endpoint", ep, "--transport-timeout-ms", "15000"]);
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
        "unexpected stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    (
        output.status.code().unwrap(),
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

#[test]
fn unconfigured_sdk_keeps_3_supported_commands_and_118_inventory() {
    kinekino_platform::install();
    assert_eq!(COMMANDS.len(), 118);
    let sdk = PlayerSdk::default();
    let cap = sdk.execute(Request::new("capabilities")).data.unwrap();
    assert_eq!(cap["projection_packaging"]["available"], false);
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
    assert_eq!(
        sdk.execute(Request::new(COMMAND)).error.unwrap().code,
        ErrorCode::InvalidArgument
    );
    let fixture = Fixture::new("unconf");
    assert_eq!(
        sdk.execute(fixture.wire_request()).error.unwrap().code,
        ErrorCode::Unsupported
    );
    assert!(!fixture.output_dir.exists());
}

#[test]
fn configured_sdk_preserves_port_and_validates_glb_roundtrip_holes_and_spec() {
    kinekino_platform::install();
    let fixture = Fixture::new("roundtrip");
    let sdk = PlayerSdk::default()
        .with_projection_packaging(LocalProjectionPackager)
        .with_frame_capture(kinekino_player::application::frame_capture::UnavailableFrameCapture)
        .with_playback_status(
            kinekino_player::application::playback_status::UnavailablePlaybackStatus,
        )
        .with_playback_control(
            kinekino_player::application::playback_control::UnavailablePlaybackControl,
        )
        .with_review_store(kinekino_player::application::model_review::UnavailableReviewStore);

    let cap = sdk.execute(Request::new("capabilities")).data.unwrap();
    assert_eq!(cap["projection_packaging"]["available"], true);
    assert_eq!(
        cap["projection_packaging"]["full_3d_research_gate"],
        "disabled"
    );

    let receipt = sdk
        .package_projection(RequestContext::default(), fixture.request_dto())
        .expect("package_projection succeeds");

    assert_eq!(receipt.review_state, "unreviewed");
    assert!(!receipt.quality_approved);
    assert_eq!(receipt.external_viewer_roundtrip, "unverified");
    assert_eq!(receipt.full_3d_research_gate, "disabled");
    assert_eq!(
        receipt.spec.source_transforms.source_pts_us,
        DecimalU64(42_000)
    );
    assert_eq!(receipt.spec.source_transforms.source_rotation_deg, 0);
    assert_eq!(receipt.spec.units.geometry_unit, "normalized_scene_units");
    assert_ne!(receipt.spec.units.geometry_unit, "meters");
    assert_eq!(receipt.spec.depth.metric_bounds_meters, None);
    assert!(!receipt.spec.holes.generated_fill);
    assert!(receipt.spec.holes.hole_pixel_count > 0);
    assert!(receipt.spec.holes.discontinuity_triangles_omitted > 0);
    assert!(receipt.spec.assets.mask_png.is_some());
    assert!(receipt.spec.target_validation.glb_structural_verified);

    let glb_bytes = fs::read(&receipt.scene_glb_path).expect("scene.glb written");
    assert_eq!(sha256(&glb_bytes), receipt.scene_glb_sha256);
    let validated = parse_and_validate_glb(&glb_bytes).expect("GLB structural roundtrip passes");
    assert_eq!(validated.total_vertices, receipt.vertex_count as usize);
    assert_eq!(validated.total_triangles, receipt.triangle_count as usize);
    assert_eq!(validated.image_dimensions, vec![(8, 8)]);

    let proj_json: Value =
        serde_json::from_slice(&fs::read(&receipt.projection_json_path).unwrap()).unwrap();
    assert_eq!(proj_json["matrix_convention"], "column_major");
    assert_eq!(proj_json["handedness"], "right_handed");
    assert_eq!(proj_json["axes"]["up"], "+Y");
    assert_eq!(proj_json["axes"]["forward"], "-Z");
    assert_eq!(proj_json["uv"]["origin"], "top_left");
    assert_eq!(proj_json["target_validation"]["quality_approved"], false);
    assert_eq!(
        proj_json["target_validation"]["external_viewer_roundtrip"],
        "unverified"
    );
    assert_eq!(
        proj_json["target_validation"]["full_3d_research_gate"],
        "disabled"
    );

    // hole_mask.png decodes to 8x8 Grayscale 8-bit.
    let hole_bytes = fs::read(&receipt.hole_mask_path).unwrap();
    let hole_info = png::Decoder::new(Cursor::new(&hole_bytes))
        .read_info()
        .unwrap();
    assert_eq!((hole_info.info().width, hole_info.info().height), (8, 8));
    assert_eq!(hole_info.info().color_type, png::ColorType::Grayscale);
}

#[test]
fn localhost_cli_supports_depth_png_manual_fallback_and_rejects_conflicts_gates() {
    kinekino_platform::install();
    let fixture = Fixture::new("cli-host");
    let transport = TransportOptions {
        timeout: Duration::from_secs(15),
    };
    let host = LocalHost::start(
        Arc::new(PlayerSdk::default().with_projection_packaging(LocalProjectionPackager)),
        transport,
    )
    .unwrap();

    // Context options rejected with Unsupported.
    for field in ["timeout_ms", "idempotency_key", "expected_revision"] {
        let mut req = fixture.wire_request();
        match field {
            "timeout_ms" => req.context.timeout_ms = Some(500),
            "idempotency_key" => req.context.idempotency_key = Some("idem".into()),
            _ => req.context.expected_revision = Some("1".into()),
        }
        let resp = EndpointClient::new(host.endpoint(), transport)
            .unwrap()
            .execute(req);
        assert_eq!(resp.error.unwrap().code, ErrorCode::Unsupported);
    }

    // Explicit DepthPng via CLI --endpoint succeeds and writes bundle.
    let mut dto = fixture.request_dto();
    dto.depth_source = ProjectionDepthSource::DepthPng {
        path: fixture.depth_path.to_string_lossy().into_owned(),
        expected_sha256: Some(fixture.depth_sha256.clone()),
        depth_kind: DepthKind::Relative,
        metric_bounds_meters: None,
    };
    dto.depth_edit.invert_depth = true;
    dto.depth_edit.range_min = 0.1;
    dto.depth_edit.range_max = 0.9;
    let mut req = Request::new(COMMAND);
    req.payload = serde_json::to_value(&dto).unwrap();
    let (code, resp) = invoke_cli(Some(host.endpoint()), &req);
    assert_eq!(code, 0, "{resp}");
    let receipt: PackageProjectionReceipt = serde_json::from_value(resp["data"].clone()).unwrap();
    assert!(receipt.spec.depth.invert_depth);

    // Overwrite on same output_dir -> RevisionConflict (exit 5).
    let (code2, resp2) = invoke_cli(Some(host.endpoint()), &req);
    assert_eq!(code2, 5, "{resp2}");
    assert_eq!(resp2["error"]["code"], "revision_conflict");

    // ManualPlaneOnly fallback (PROJ-15) succeeds on new output_dir.
    let mut manual_dto = fixture.request_dto();
    manual_dto.output_dir = fixture
        .root
        .join("out_manual")
        .to_string_lossy()
        .into_owned();
    manual_dto.depth_source = ProjectionDepthSource::ManualPlaneOnly;
    manual_dto.geometry_mode = ProjectionGeometryMode::LayeredPlanes;
    manual_dto.depth_edit.plane_count = 2;
    let client = EndpointClient::new(host.endpoint(), transport).unwrap();
    let manual_receipt = client
        .package_projection(RequestContext::default(), manual_dto)
        .expect("ManualPlaneOnly fallback succeeds");
    let glb = fs::read(&manual_receipt.scene_glb_path).unwrap();
    parse_and_validate_glb(&glb).expect("ManualPlaneOnly GLB valid");

    // Vertex budget overflow -> ResourceExhausted.
    let mut budget_dto = fixture.request_dto();
    budget_dto.output_dir = fixture
        .root
        .join("out_budget")
        .to_string_lossy()
        .into_owned();
    budget_dto.vertex_budget = Some(4);
    let err = client
        .package_projection(RequestContext::default(), budget_dto)
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::ResourceExhausted);

    // Full 3D / rigging research gate -> Unsupported.
    let mut full3d = fixture.request_dto();
    full3d.output_dir = fixture.root.join("out_3d").to_string_lossy().into_owned();
    full3d.full_3d = true;
    let err = client
        .package_projection(RequestContext::default(), full3d)
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Unsupported);

    // Metric bounds on Relative depth -> InvalidArgument.
    let mut bad_metric = fixture.request_dto();
    bad_metric.output_dir = fixture
        .root
        .join("out_rel_m")
        .to_string_lossy()
        .into_owned();
    bad_metric.depth_edit.metric_bounds_meters = Some([0.5, 5.0]);
    let err = client
        .package_projection(RequestContext::default(), bad_metric)
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgument);

    // Invalid camera (NaN / near >= far / near <= 0) -> InvalidArgument.
    let mut bad_cam = fixture.request_dto();
    bad_cam.output_dir = fixture.root.join("out_cam").to_string_lossy().into_owned();
    bad_cam.camera.znear = 10.0;
    bad_cam.camera.zfar = 5.0;
    let err = client
        .package_projection(RequestContext::default(), bad_cam)
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgument);

    // Unconfigured CLI keeps default unsupported for valid payload.
    let mut unconf = fixture.request_dto();
    unconf.output_dir = fixture
        .root
        .join("out_unconf")
        .to_string_lossy()
        .into_owned();
    let mut unconf_req = Request::new(COMMAND);
    unconf_req.payload = serde_json::to_value(unconf).unwrap();
    let (code3, resp3) = invoke_cli(None, &unconf_req);
    assert_eq!(code3, 3, "{resp3}");
    assert_eq!(resp3["error"]["code"], "unsupported");
    assert!(!fixture.root.join("out_unconf").exists());
}

#[test]
fn metric_depth_and_apng_mask_and_bounds_parity_enforced_end_to_end() {
    kinekino_platform::install();
    let fixture = Fixture::new("metric-e2e");
    let sdk = PlayerSdk::default().with_projection_packaging(LocalProjectionPackager);

    // 1. Metric DepthPng without metric_bounds_meters -> InvalidArgument.
    let mut missing_bounds = fixture.request_dto();
    missing_bounds.output_dir = fixture.root.join("out_miss").to_string_lossy().into_owned();
    missing_bounds.depth_source = ProjectionDepthSource::DepthPng {
        path: fixture.depth_path.to_string_lossy().into_owned(),
        expected_sha256: Some(fixture.depth_sha256.clone()),
        depth_kind: DepthKind::Metric,
        metric_bounds_meters: None,
    };
    let err = sdk
        .package_projection(RequestContext::default(), missing_bounds)
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgument);

    // 2. Metric DepthPng with valid bounds -> meters + GLB Z within [-max_m, -min_m].
    let mut metric_dto = fixture.request_dto();
    metric_dto.output_dir = fixture
        .root
        .join("out_metric")
        .to_string_lossy()
        .into_owned();
    metric_dto.depth_source = ProjectionDepthSource::DepthPng {
        path: fixture.depth_path.to_string_lossy().into_owned(),
        expected_sha256: Some(fixture.depth_sha256.clone()),
        depth_kind: DepthKind::Metric,
        metric_bounds_meters: Some([0.8, 4.0]),
    };
    let receipt = sdk
        .package_projection(RequestContext::default(), metric_dto)
        .expect("metric DepthPng succeeds");
    assert_eq!(receipt.spec.units.geometry_unit, "meters");
    assert_eq!(receipt.spec.depth.metric_bounds_meters, Some([0.8, 4.0]));
    let proj_json: Value =
        serde_json::from_slice(&fs::read(&receipt.projection_json_path).unwrap()).unwrap();
    assert_eq!(proj_json["units"]["geometry_unit"], "meters");
    assert_eq!(
        proj_json["depth"]["metric_bounds_meters"],
        serde_json::json!([0.8, 4.0])
    );

    let glb_bytes = fs::read(&receipt.scene_glb_path).unwrap();
    parse_and_validate_glb(&glb_bytes).expect("metric GLB valid");
    let json_len = u32::from_le_bytes(glb_bytes[12..16].try_into().unwrap()) as usize;
    let gltf: Value = serde_json::from_slice(&glb_bytes[20..20 + json_len]).unwrap();
    for acc in gltf["accessors"].as_array().unwrap() {
        if acc["type"] == "VEC3" && acc["min"].is_array() {
            let z_min = acc["min"][2].as_f64().unwrap();
            let z_max = acc["max"][2].as_f64().unwrap();
            assert!(
                z_min >= -4.0001 && z_max <= -0.7999,
                "z range [{z_min}, {z_max}]"
            );
            assert!(z_min < -1.0, "expected metric Z < -1.0, got {z_min}");
        }
    }

    // 3. APNG mask rejected with InvalidArgument.
    let mut apng_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut apng_bytes, 8, 8);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_animated(1, 0).unwrap();
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[255u8; 64]).unwrap();
        w.finish().unwrap();
    }
    let apng_path = fixture.root.join("apng_mask.png");
    fs::write(&apng_path, &apng_bytes).unwrap();
    let mut apng_dto = fixture.request_dto();
    apng_dto.output_dir = fixture.root.join("out_apng").to_string_lossy().into_owned();
    apng_dto.source_mask_path = Some(apng_path.to_string_lossy().into_owned());
    apng_dto.expected_source_mask_sha256 = None;
    let err = sdk
        .package_projection(RequestContext::default(), apng_dto)
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgument);
}

#[test]
fn bug_a_wide_metric_bounds_preserve_endpoint_z_with_zero_and_255_depth() {
    kinekino_platform::install();
    let fixture = Fixture::new("metric-wide");
    let depth_path = fixture.root.join("depth_extremes.png");
    let mut px = [0u8; 64];
    px[32..].fill(255);
    let bytes = encode_png(8, 8, png::ColorType::Grayscale, png::BitDepth::Eight, &px);
    fs::write(&depth_path, bytes).unwrap();
    for (tag, bounds) in [("10k", [0.1, 10_000.0]), ("1m", [0.1, 1_000_000.0])] {
        let mut dto = fixture.request_dto();
        dto.output_dir = fixture.root.join(tag).to_string_lossy().into_owned();
        dto.depth_source = ProjectionDepthSource::DepthPng {
            path: depth_path.to_string_lossy().into_owned(),
            expected_sha256: None,
            depth_kind: DepthKind::Metric,
            metric_bounds_meters: Some(bounds),
        };
        let receipt = LocalProjectionPackager.package(&dto).unwrap();
        let glb_bytes = fs::read(&receipt.scene_glb_path).unwrap();
        parse_and_validate_glb(&glb_bytes).unwrap();
        let json_len = u32::from_le_bytes(glb_bytes[12..16].try_into().unwrap()) as usize;
        let gltf: Value = serde_json::from_slice(&glb_bytes[20..20 + json_len]).unwrap();
        let (mut min_seen, mut max_seen) = (f64::INFINITY, f64::NEG_INFINITY);
        for acc in gltf["accessors"].as_array().unwrap() {
            if acc["type"] == "VEC3" && acc["min"].is_array() {
                let z_min = acc["min"][2].as_f64().unwrap();
                let z_max = acc["max"][2].as_f64().unwrap();
                assert!(
                    z_min >= f64::from(-(bounds[1] as f32))
                        && z_max <= f64::from(-(bounds[0] as f32))
                );
                min_seen = min_seen.min(z_min);
                max_seen = max_seen.max(z_max);
            }
        }
        assert_eq!(min_seen, f64::from(-(bounds[1] as f32)));
        assert_eq!(max_seen, f64::from(-(bounds[0] as f32)));
    }
}
