//! RED->GREEN contract tests for PR 2-4 `kinekino_host` Studio mounting and preview kernels
//! (`--asset-project-root`, `--asset-build-config`, `--mock-inference`, `refine_subject_mask`,
//! `preview_asset2d`, `preview_projection`).
use kinekino_player::infrastructure::projection::parse_and_validate_glb;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "kk-studio-pr2-4-host-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const PRODUCER_DIGEST_BOUND_BYTES: u64 = 512 * 1024 * 1024;

fn sha256_reader_hex(reader: &mut impl std::io::Read) -> String {
    kinekino_player::infrastructure::content_digest::sha256(reader, PRODUCER_DIGEST_BOUND_BYTES)
        .unwrap()
        .1
}

fn sha256_hex(data: &[u8]) -> String {
    sha256_reader_hex(&mut std::io::Cursor::new(data))
}

fn sha256_file_hex(path: &Path) -> String {
    let mut file = fs::File::open(path).unwrap();
    sha256_reader_hex(&mut file)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn png_chunk(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    let mut crc_input = Vec::with_capacity(4 + payload.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(payload);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    out
}

fn encode_stored_png(w: u32, h: u32, color_type: u8, channels: usize, data: &[u8]) -> Vec<u8> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.push(8);
    ihdr.push(color_type);
    ihdr.extend_from_slice(&[0, 0, 0]);
    let row_bytes = (w as usize) * channels;
    let mut raw = Vec::with_capacity((h as usize) * (1 + row_bytes));
    for y in 0..h as usize {
        raw.push(0);
        raw.extend_from_slice(&data[y * row_bytes..(y + 1) * row_bytes]);
    }
    let (mut s1, mut s2) = (1u32, 0u32);
    for &b in &raw {
        s1 = (s1 + u32::from(b)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    let mut zlib = vec![0x78, 0x01, 0x01];
    let len = raw.len() as u16;
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    png.extend_from_slice(&png_chunk(b"IDAT", &zlib));
    png.extend_from_slice(&png_chunk(b"IEND", &[]));
    png
}

fn encode_rgba_png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    encode_stored_png(w, h, 6, 4, rgba)
}

fn encode_gray8_png(w: u32, h: u32, gray: &[u8]) -> Vec<u8> {
    encode_stored_png(w, h, 0, 1, gray)
}

fn make_sample_pngs(dir: &Path) -> (PathBuf, String, PathBuf, String) {
    let mut rgba = Vec::with_capacity(8 * 8 * 4);
    let mut mask = vec![0u8; 8 * 8];
    for y in 0..8u32 {
        for x in 0..8u32 {
            rgba.extend_from_slice(&[(x * 30) as u8, (y * 30) as u8, 180, 255]);
            if (2..6).contains(&x) && (2..6).contains(&y) {
                mask[(y * 8 + x) as usize] = 255;
            }
        }
    }
    let rgb_bytes = encode_rgba_png(8, 8, &rgba);
    let rgb_path = dir.join("rgb.png");
    fs::write(&rgb_path, &rgb_bytes).unwrap();
    let mask_bytes = encode_gray8_png(8, 8, &mask);
    let mask_path = dir.join("mask.png");
    fs::write(&mask_path, &mask_bytes).unwrap();
    (
        rgb_path,
        sha256_hex(&rgb_bytes),
        mask_path,
        sha256_hex(&mask_bytes),
    )
}

fn req(id: &str, command: &str, payload: Value) -> Value {
    json!({
        "context": { "request_id": id, "api_version": "1" },
        "command": command,
        "payload": payload,
    })
}

#[test]
fn unflagged_host_gates_mock_inference_but_allows_manual_projection() {
    let dir = TempDir::new("unflagged");
    let (rgb_path, _, _, _) = make_sample_pngs(dir.path());

    let caps = kinekino_host::execute_with_args(&[], req("c1", "capabilities", json!({})));
    assert_eq!(caps["ok"], true);
    assert_eq!(caps["data"]["subject_segmentation"]["available"], false);
    assert_eq!(caps["data"]["asset_projects"]["backend_available"], false);
    assert_eq!(caps["data"]["asset_build"]["available"], false);
    assert_eq!(caps["data"]["projection_packaging"]["available"], true);

    let seg = kinekino_host::execute_with_args(
        &[],
        req(
            "s1",
            "production.segment_subject",
            json!({
                "source_path": rgb_path,
                "output_mask_path": dir.path().join("seg.png"),
                "model": "mock/segment",
                "confirmed": true
            }),
        ),
    );
    assert_eq!(seg["ok"], false);
    assert_eq!(seg["error"]["code"], "unsupported");

    let mock_proj = kinekino_host::execute_with_args(
        &[],
        req(
            "p1",
            "production.package_projection",
            json!({
                "source_rgb_path": rgb_path,
                "output_dir": dir.path().join("proj-mock"),
                "depth_source": { "kind": "mock_estimate_depth", "model": "mock/depth", "depth_kind": "relative" },
                "confirmed": true
            }),
        ),
    );
    assert_eq!(mock_proj["ok"], false);
    assert_eq!(mock_proj["error"]["code"], "unsupported");

    let full_3d = kinekino_host::execute_with_args(
        &[],
        req(
            "p2",
            "production.package_projection",
            json!({
                "source_rgb_path": rgb_path,
                "output_dir": dir.path().join("proj-full3d"),
                "depth_source": { "kind": "manual_plane_only" },
                "sub_mode": "full3d_research",
                "full_3d": true
            }),
        ),
    );
    assert_eq!(full_3d["ok"], false);
    assert_eq!(full_3d["error"]["code"], "unsupported");

    let out_dir = dir.path().join("proj-manual");
    let manual = kinekino_host::execute_with_args(
        &[],
        req(
            "p3",
            "production.package_projection",
            json!({
                "source_rgb_path": rgb_path,
                "output_dir": out_dir,
                "depth_source": { "kind": "manual_plane_only" }
            }),
        ),
    );
    assert_eq!(manual["ok"], true, "{manual}");
    assert_eq!(manual["data"]["review_state"], "unreviewed");
    assert_eq!(manual["data"]["quality_approved"], false);
    assert_eq!(manual["data"]["external_viewer_roundtrip"], "unverified");
    assert_eq!(manual["data"]["full_3d_research_gate"], "disabled");
    let glb_bytes = fs::read(out_dir.join("scene.glb")).unwrap();
    parse_and_validate_glb(&glb_bytes).unwrap();

    // Existing output_dir -> revision_conflict
    let conflict = kinekino_host::execute_with_args(
        &[],
        req(
            "p4",
            "production.package_projection",
            json!({
                "source_rgb_path": rgb_path,
                "output_dir": out_dir,
                "depth_source": { "kind": "manual_plane_only" }
            }),
        ),
    );
    assert_eq!(conflict["ok"], false);
    assert_eq!(conflict["error"]["code"], "revision_conflict");
}

#[test]
fn mock_inference_flag_runs_segment_subject_and_relative_vs_metric_projection() {
    let dir = TempDir::new("mock");
    let (rgb_path, _, _, _) = make_sample_pngs(dir.path());
    let args = vec!["--mock-inference".into()];

    let seg = kinekino_host::execute_with_args(
        &args,
        req(
            "s1",
            "production.segment_subject",
            json!({
                "source_path": rgb_path,
                "output_mask_path": dir.path().join("mask_out.png"),
                "model": "mock/segment",
                "confirmed": true
            }),
        ),
    );
    assert_eq!(seg["ok"], true, "{seg}");
    assert_eq!(seg["data"]["subject"]["review_state"], "unreviewed");
    assert!(seg["data"]["subject"]["polygon_px"].is_array());

    let rel_dir = dir.path().join("proj-rel");
    let rel = kinekino_host::execute_with_args(
        &args,
        req(
            "p1",
            "production.package_projection",
            json!({
                "source_rgb_path": rgb_path,
                "output_dir": rel_dir,
                "depth_source": { "kind": "mock_estimate_depth", "model": "mock/depth", "depth_kind": "relative" },
                "confirmed": true
            }),
        ),
    );
    assert_eq!(rel["ok"], true, "{rel}");
    assert_eq!(
        rel["data"]["spec"]["units"]["geometry_unit"],
        "normalized_scene_units"
    );

    let bad_rel = kinekino_host::execute_with_args(
        &args,
        req(
            "p2",
            "production.package_projection",
            json!({
                "source_rgb_path": rgb_path,
                "output_dir": dir.path().join("proj-bad-rel"),
                "depth_source": { "kind": "mock_estimate_depth", "model": "mock/depth", "depth_kind": "relative" },
                "depth_edit": { "metric_bounds_meters": [1.0, 5.0] },
                "confirmed": true
            }),
        ),
    );
    assert_eq!(bad_rel["ok"], false);
    assert_eq!(bad_rel["error"]["code"], "invalid_argument");

    let met_dir = dir.path().join("proj-met");
    let met = kinekino_host::execute_with_args(
        &args,
        req(
            "p3",
            "production.package_projection",
            json!({
                "source_rgb_path": rgb_path,
                "output_dir": met_dir,
                "depth_source": { "kind": "mock_estimate_depth", "model": "mock/depth", "depth_kind": "metric" },
                "confirmed": true
            }),
        ),
    );
    assert_eq!(met["ok"], true, "{met}");
    assert_eq!(met["data"]["spec"]["units"]["geometry_unit"], "meters");
}

#[test]
fn asset_project_root_and_build_config_enforce_cas_mutual_exclusion_and_recomposition() {
    let dir = TempDir::new("assets");
    let (rgb_path, rgb_sha, mask_path, mask_sha) = make_sample_pngs(dir.path());
    let proj_root = dir.path().join("projects");
    let art_root = dir.path().join("artifacts");
    fs::create_dir_all(&proj_root).unwrap();
    fs::create_dir_all(&art_root).unwrap();
    let layer_locked = false;

    let proj_args = vec![
        "--asset-project-root".into(),
        proj_root.to_string_lossy().into_owned(),
    ];
    let xform = json!({
        "trim": true, "mask_threshold": 0, "feather_radius": 0,
        "scale": { "numerator": 1, "denominator": 1 },
        "pivot": { "x": 500000, "y": 500000 },
        "alpha_mode": "straight", "color": "srgb"
    });
    let img_pin = json!({
        "blob": { "artifact_id": "img-1", "revision": "1", "sha256": rgb_sha },
        "width": 8, "height": 8,
        "origin": { "kind": "static_png" },
        "declared_color": "srgb"
    });
    let doc = json!({
        "schema_version": "asset-project/1",
        "document_id": "asset-doc-1",
        "revision": "1",
        "sources": { "f0": { "position": { "kind": "static_png" }, "selected_image": img_pin } },
        "order_basis": "single_frame",
        "frames": [{
            "state": "available",
            "frame_id": "f0",
            "input": {
                "image": img_pin,
                "mask": {
                    "blob": { "artifact_id": "mask-1", "revision": "1", "sha256": mask_sha },
                    "source": img_pin,
                    "encoding": "gray8_coverage",
                    "origin": "imported_unverified"
                },
                "review": {
                    "kind": "unreviewed_acknowledged",
                    "mask": { "artifact_id": "mask-1", "revision": "1", "sha256": mask_sha }
                }
            }
        }],
        "layers": [
            { "layer_id": "bg", "kind": "background", "visible": true, "locked": layer_locked, "transform": xform },
            { "layer_id": "fg", "kind": "foreground", "visible": true, "locked": layer_locked, "transform": xform }
        ]
    });

    let created = kinekino_host::execute_with_args(
        &proj_args,
        req("a1", "asset_projects.create", json!({ "document": doc })),
    );
    assert_eq!(created["ok"], true, "{created}");
    assert_eq!(created["data"]["latest_publication_revision"], "1");

    // CAS save conflict with stale revision
    let mut doc2 = doc.clone();
    doc2["revision"] = json!("2");
    let conflict = kinekino_host::execute_with_args(
        &proj_args,
        json!({
            "context": { "request_id": "a2", "api_version": "1", "expected_revision": "9" },
            "command": "asset_projects.save_revision",
            "payload": { "document": doc2 }
        }),
    );
    assert_eq!(conflict["ok"], false);
    assert_eq!(conflict["error"]["code"], "revision_conflict");

    // Write asset-build-host/1 config and verify mutual exclusion + build_assets
    let exe_sha = sha256_file_hex(&std::env::current_exe().unwrap());
    let cfg = json!({
        "schema_version": "asset-build-host/1",
        "build": {
            "producer_sha256": exe_sha,
            "project_root": proj_root,
            "artifact_root": art_root,
            "images": { "img-1": { "path": rgb_path, "pin": doc["frames"][0]["input"]["image"] } },
            "masks": { "mask-1": { "path": mask_path, "pin": doc["frames"][0]["input"]["mask"] } }
        }
    });
    let cfg_bytes = serde_json::to_vec_pretty(&cfg).unwrap();
    let cfg_path = dir.path().join("asset-build.json");
    fs::write(&cfg_path, &cfg_bytes).unwrap();
    let cfg_sha = sha256_hex(&cfg_bytes);

    let mutual_excl = kinekino_host::execute_with_args(
        &[
            "--asset-project-root".into(),
            proj_root.to_string_lossy().into_owned(),
            "--asset-build-config".into(),
            cfg_path.to_string_lossy().into_owned(),
            "--asset-build-config-sha256".into(),
            cfg_sha.clone(),
        ],
        req("c-err", "capabilities", json!({})),
    );
    assert_eq!(mutual_excl["ok"], false);
    assert_eq!(mutual_excl["error"]["code"], "invalid_argument");

    let build_args = vec![
        "--asset-build-config".into(),
        cfg_path.to_string_lossy().into_owned(),
        "--asset-build-config-sha256".into(),
        cfg_sha,
    ];
    let built = kinekino_host::execute_with_args(
        &build_args,
        req(
            "b1",
            "production.build_assets",
            json!({
                "project": {
                    "document_id": "asset-doc-1",
                    "publication_revision": "1",
                    "publication_sha256": created["data"]["publication_sha256"]
                },
                "missing_frames": "reject",
                "review_artifact_only": true,
                "outputs": { "rgba_png": true, "mask_png": true, "manifest_json": true },
                "acknowledge_unreviewed_masks": true
            }),
        ),
    );
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(built["data"]["quality_approved"], false);
    assert_eq!(built["data"]["colorimetry_verified"], false);
    assert_eq!(
        built["data"]["manifest"]["recomposition"][0]["passed"],
        true
    );
}

#[test]
fn host_preview_kernels_refine_mask_check_a2d12_and_render_projection_without_disk_writes() {
    use kinekino_host::{
        Asset2dLayerHostInput, Asset2dPreviewHostInput, Asset2dPreviewView, HostPixelPoint,
        MaskStrokeHost, MaskStrokeToolHost, ProjectionDepthSourceHost, ProjectionPreviewHostInput,
        ProjectionPreviewView, RefineMaskHostInput, preview_asset2d, preview_projection,
        refine_subject_mask,
    };

    let dir = TempDir::new("previews");
    let (rgb_path, rgb_sha, mask_path, _) = make_sample_pngs(dir.path());
    let out_mask = dir.path().join("refined.png");
    let layer_locked = false;

    let refined = refine_subject_mask(&RefineMaskHostInput {
        source_path: rgb_path.to_string_lossy().into_owned(),
        expected_source_sha256: Some(rgb_sha.clone()),
        base_mask_path: Some(mask_path.to_string_lossy().into_owned()),
        output_mask_path: Some(out_mask.to_string_lossy().into_owned()),
        strokes: vec![MaskStrokeHost {
            tool: MaskStrokeToolHost::BrushAdd,
            points: vec![HostPixelPoint { x: 0, y: 0 }],
            radius_px: 1,
        }],
        show_outline: true,
    })
    .unwrap();
    assert_eq!(refined.review_state, "unreviewed");
    assert!(refined.coverage > 16.0 / 64.0);
    assert!(refined.polygon_px.is_some());
    assert!(out_mask.is_file());

    // overwrite: false -> revision_conflict
    let conflict = refine_subject_mask(&RefineMaskHostInput {
        source_path: rgb_path.to_string_lossy().into_owned(),
        expected_source_sha256: Some(rgb_sha),
        base_mask_path: Some(mask_path.to_string_lossy().into_owned()),
        output_mask_path: Some(out_mask.to_string_lossy().into_owned()),
        strokes: Vec::new(),
        show_outline: true,
    })
    .unwrap_err();
    assert_eq!(format!("{:?}", conflict.code), "RevisionConflict");

    let mk_layer = |id: &str, foreground: bool| Asset2dLayerHostInput {
        layer_id: id.into(),
        foreground,
        visible: true,
        locked: layer_locked,
        trim: true,
        mask_threshold_unit: 0.0,
        feather_radius: 0,
        scale_numerator: 1,
        scale_denominator: 1,
        pivot_x_norm: 500_000,
        pivot_y_norm: 500_000,
        premultiplied: false,
    };
    let a2d = preview_asset2d(&Asset2dPreviewHostInput {
        source_path: rgb_path.to_string_lossy().into_owned(),
        mask_path: mask_path.to_string_lossy().into_owned(),
        layers: vec![mk_layer("bg", false), mk_layer("fg", true)],
        view_mode: Asset2dPreviewView::Composite,
        verify_recomposition: true,
    })
    .unwrap();
    assert!(a2d.recomposition.as_ref().unwrap().passed);
    assert_eq!(a2d.layer_metrics.len(), 2);

    let before_entries: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    for view_mode in [
        ProjectionPreviewView::Rgb,
        ProjectionPreviewView::Depth,
        ProjectionPreviewView::Layers,
        ProjectionPreviewView::Projection,
    ] {
        let proj = preview_projection(&ProjectionPreviewHostInput {
            source_rgb_path: rgb_path.to_string_lossy().into_owned(),
            expected_source_rgb_sha256: None,
            source_mask_path: Some(mask_path.to_string_lossy().into_owned()),
            expected_source_mask_sha256: None,
            sub_mode: "projection_package".into(),
            view_mode,
            layered_planes: false,
            depth_source: ProjectionDepthSourceHost::ManualPlaneOnly,
            invert_depth: false,
            range_min: 0.0,
            range_max: 1.0,
            plane_count: 1,
            grid_step: 1,
            discontinuity_threshold: 0.15,
            metric_bounds_meters: None,
            yfov_deg: 45.0,
            znear: 0.1,
            zfar: 100.0,
            yaw_deg: 10.0,
            pitch_deg: -5.0,
            parallax_x: 0.0,
            parallax_y: 0.0,
            show_hole_hatch: true,
            alpha_mode: "BLEND".into(),
            opacity: 1.0,
            full_3d: false,
            rigging: false,
            allow_mock: false,
        })
        .unwrap();
        assert!(!proj.generated_fill);
        assert_eq!(proj.review_state, "unreviewed");
        assert!(!proj.quality_approved);
        assert_eq!(proj.external_viewer_roundtrip, "unverified");
        assert_eq!(proj.full_3d_research_gate, "disabled");
        assert!(proj.hole_pixel_count > 0);
    }
    let after_entries: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(before_entries.len(), after_entries.len());
}

#[test]
fn producer_digest_helper_accepts_stream_exceeding_64_mib_within_512_mib_bound() {
    use std::io::Read;
    let mut reader = std::io::repeat(0).take(64 * 1024 * 1024 + 1);
    let digest = sha256_reader_hex(&mut reader);
    assert_eq!(digest.len(), 64);
    assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
}
