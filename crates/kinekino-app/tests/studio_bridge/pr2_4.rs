//! RED->GREEN adapter contract tests for PR 2-4 `kinekino_app::StudioBridge`
//! (`subject`, `asset2d`, `asset_projects`, `build_assets`, `projection`).
use super::{TempDir, sha256_hex};
use kinekino_app::{StudioBridge, StudioRoots};
use kinekino_core::studio::*;
use serde_json::json;
use std::{fs, path::Path};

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

fn make_sample_pngs(dir: &Path) -> (String, String, String, String) {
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
    let rgb_bytes = encode_stored_png(8, 8, 6, 4, &rgba);
    let rgb_path = dir.join("rgb.png");
    fs::write(&rgb_path, &rgb_bytes).unwrap();
    let mask_bytes = encode_stored_png(8, 8, 0, 1, &mask);
    let mask_path = dir.join("mask.png");
    fs::write(&mask_path, &mask_bytes).unwrap();
    (
        rgb_path.to_string_lossy().into_owned(),
        sha256_hex(&rgb_bytes),
        mask_path.to_string_lossy().into_owned(),
        sha256_hex(&mask_bytes),
    )
}

#[test]
fn default_roots_expose_local_preview_manual_projection_and_gate_mock_inference() {
    let dir = TempDir::new("pr2-4-default");
    let (rgb_path, _, _, _) = make_sample_pngs(dir.path());
    let bridge = StudioBridge::new(StudioRoots::default());

    let caps = bridge.capabilities();
    assert!(!caps.subject_segmentation);
    assert!(caps.subject_mask_refine);
    assert!(!caps.asset_projects);
    assert!(!caps.asset_build_direct);
    assert!(!caps.asset_build_job);
    assert!(caps.asset2d_preview);
    assert!(caps.projection_packaging);
    assert!(!caps.projection_mock_depth);
    assert!(!caps.projection_full_3d_research);

    assert_eq!(
        bridge
            .segment_subject(&SegmentSubjectRequestDto {
                source_path: rgb_path.clone(),
                expected_source_sha256: None,
                output_mask_path: dir.path().join("seg.png").to_string_lossy().into_owned(),
                model: "mock/segment".into(),
                source_pts_us: None,
                confirmed: true,
            })
            .unwrap_err()
            .code,
        "unsupported"
    );

    let manual_prev = bridge
        .preview_projection(&PreviewProjectionRequest {
            source_rgb_path: rgb_path.clone(),
            expected_source_rgb_sha256: None,
            source_mask_path: None,
            expected_source_mask_sha256: None,
            sub_mode: ProjectionSubModeDto::ProjectionPackage,
            view_mode: ProjectionViewModeDto::Projection,
            geometry_mode: ProjectionGeometryModeDto::ConstrainedDepthMesh,
            depth_source: ProjectionDepthSourceDto::ManualPlaneOnly,
            invert_depth: false,
            range_min: 0.0,
            range_max: 1.0,
            plane_count: 1,
            grid_step: 1,
            discontinuity_threshold: 0.15,
            metric_bounds_meters: None,
            camera: ProjectionCameraDto::default(),
            show_hole_hatch: true,
            alpha_mode: ProjectionAlphaModeDto::Blend,
            opacity: 1.0,
            full_3d: false,
            rigging: false,
        })
        .unwrap();
    assert_eq!(manual_prev.review_state, "unreviewed");
    assert!(!manual_prev.generated_fill);
    assert_eq!(manual_prev.full_3d_research_gate, "disabled");

    assert_eq!(
        bridge
            .preview_projection(&PreviewProjectionRequest {
                source_rgb_path: rgb_path,
                expected_source_rgb_sha256: None,
                source_mask_path: None,
                expected_source_mask_sha256: None,
                sub_mode: ProjectionSubModeDto::Full3dResearch,
                view_mode: ProjectionViewModeDto::Projection,
                geometry_mode: ProjectionGeometryModeDto::ConstrainedDepthMesh,
                depth_source: ProjectionDepthSourceDto::ManualPlaneOnly,
                invert_depth: false,
                range_min: 0.0,
                range_max: 1.0,
                plane_count: 1,
                grid_step: 1,
                discontinuity_threshold: 0.15,
                metric_bounds_meters: None,
                camera: ProjectionCameraDto::default(),
                show_hole_hatch: true,
                alpha_mode: ProjectionAlphaModeDto::Blend,
                opacity: 1.0,
                full_3d: true,
                rigging: false,
            })
            .unwrap_err()
            .code,
        "unsupported"
    );
}

#[test]
fn configured_bridge_runs_subject_refine_asset2d_cas_build_and_projection_package() {
    let dir = TempDir::new("pr2-4-cfg");
    let (rgb_path, rgb_sha, mask_path, mask_sha) = make_sample_pngs(dir.path());
    let proj_root = dir.path().join("asset-projects");
    let art_root = dir.path().join("asset-artifacts");
    fs::create_dir_all(&proj_root).unwrap();
    fs::create_dir_all(&art_root).unwrap();
    let layer_locked = false;

    let bridge = StudioBridge::new(StudioRoots {
        asset_project_root: Some(proj_root.clone()),
        mock_inference: true,
        ..Default::default()
    });
    let caps = bridge.capabilities();
    assert!(caps.subject_segmentation);
    assert!(caps.asset_projects);
    assert!(caps.projection_mock_depth);
    assert!(!caps.projection_full_3d_research);

    // 1. Segment subject + refine with stroke + undo (re-run without stroke) + save
    let seg_path = dir
        .path()
        .join("seg_mask.png")
        .to_string_lossy()
        .into_owned();
    let seg = bridge
        .segment_subject(&SegmentSubjectRequestDto {
            source_path: rgb_path.clone(),
            expected_source_sha256: Some(rgb_sha.clone()),
            output_mask_path: seg_path.clone(),
            model: "mock/segment".into(),
            source_pts_us: Some(0),
            confirmed: true,
        })
        .unwrap();
    assert_eq!(seg.subject.review_state, MaskReviewStateDto::Unreviewed);
    assert!(seg.preview_rgba.is_some());

    let added = bridge
        .refine_subject_mask(&RefineSubjectMaskRequest {
            source_path: rgb_path.clone(),
            expected_source_sha256: Some(rgb_sha.clone()),
            base_mask_path: Some(seg_path.clone()),
            output_mask_path: None,
            strokes: vec![SubjectMaskStroke {
                tool: SubjectStrokeTool::BrushAdd,
                points: vec![PixelPointDto { x: 0, y: 0 }],
                radius_px: 1,
            }],
            view_mode: SubjectViewMode::Composite,
            show_outline: true,
        })
        .unwrap();
    let undone_path = dir
        .path()
        .join("refined_undo.png")
        .to_string_lossy()
        .into_owned();
    let undone = bridge
        .refine_subject_mask(&RefineSubjectMaskRequest {
            source_path: rgb_path.clone(),
            expected_source_sha256: Some(rgb_sha.clone()),
            base_mask_path: Some(seg_path),
            output_mask_path: Some(undone_path.clone()),
            strokes: Vec::new(),
            view_mode: SubjectViewMode::Composite,
            show_outline: true,
        })
        .unwrap();
    assert!(added.coverage >= undone.coverage);
    assert!(Path::new(&undone_path).is_file());

    // 2. Preview asset2d + seed & save asset_project CAS
    let mk_layer = |id: &str, kind: AssetLayerKindDto| AssetLayerConfigDto {
        layer_id: id.into(),
        kind,
        visible: true,
        locked: layer_locked,
        trim: true,
        mask_threshold: 0.0,
        feather_radius: 0,
        scale: AssetScaleDto::default(),
        pivot_preset: AssetPivotPresetDto::Center,
        pivot_x_norm: 500_000,
        pivot_y_norm: 500_000,
        alpha_mode: AssetAlphaModeDto::Straight,
    };
    let a2d = bridge
        .preview_asset2d(&PreviewAsset2dRequest {
            source_path: rgb_path.clone(),
            mask_path: mask_path.clone(),
            layers: vec![
                mk_layer("bg", AssetLayerKindDto::Background),
                mk_layer("fg", AssetLayerKindDto::Foreground),
            ],
            view_mode: Asset2dViewMode::Composite,
            verify_recomposition: true,
        })
        .unwrap();
    assert!(a2d.recomposition.as_ref().unwrap().passed);
    assert!(!a2d.quality_approved);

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
    let mask_pin = json!({
        "blob": { "artifact_id": "mask-1", "revision": "1", "sha256": mask_sha },
        "source": img_pin,
        "encoding": "gray8_coverage",
        "origin": "imported_unverified"
    });
    let doc = json!({
        "schema_version": "asset-project/1",
        "document_id": "bridge-asset-1",
        "revision": "1",
        "sources": { "f0": { "position": { "kind": "static_png" }, "selected_image": img_pin } },
        "order_basis": "single_frame",
        "frames": [{
            "state": "available",
            "frame_id": "f0",
            "input": {
                "image": img_pin,
                "mask": mask_pin,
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
        &[
            "--asset-project-root".into(),
            proj_root.to_string_lossy().into_owned(),
        ],
        json!({
            "context": { "request_id": "seed-a1", "api_version": "1" },
            "command": "asset_projects.create",
            "payload": { "document": doc }
        }),
    );
    assert_eq!(created["ok"], true, "{created}");
    let inspected = bridge
        .inspect_asset_project("bridge-asset-1", None)
        .unwrap();
    assert_eq!(inspected.publication_revision, 1);

    let saved = bridge
        .save_asset_project(&SaveAssetProjectRequest {
            document_id: "bridge-asset-1".into(),
            expected_publication_revision: 1,
            next_edit_revision: 2,
            layers: vec![
                mk_layer("fg", AssetLayerKindDto::Foreground),
                AssetLayerConfigDto {
                    visible: false,
                    ..mk_layer("bg", AssetLayerKindDto::Background)
                },
            ],
        })
        .unwrap();
    assert_eq!(saved.publication_revision, 2);
    assert_eq!(saved.layers[0].layer_id, "fg");
    assert!(!saved.layers[1].visible);

    // 3. Direct asset build via asset_build_config bridge
    let exe_sha = sha256_hex(&fs::read(std::env::current_exe().unwrap()).unwrap());
    let cfg = json!({
        "schema_version": "asset-build-host/1",
        "build": {
            "producer_sha256": exe_sha,
            "project_root": proj_root,
            "artifact_root": art_root,
            "images": { "img-1": { "path": rgb_path, "pin": img_pin } },
            "masks": { "mask-1": { "path": mask_path, "pin": mask_pin } }
        }
    });
    let cfg_bytes = serde_json::to_vec_pretty(&cfg).unwrap();
    let cfg_path = dir.path().join("asset-build.json");
    fs::write(&cfg_path, &cfg_bytes).unwrap();
    let cfg_sha = sha256_hex(&cfg_bytes);
    let build_bridge = StudioBridge::new(StudioRoots {
        asset_build_config: Some(cfg_path),
        asset_build_config_sha256: Some(cfg_sha),
        ..Default::default()
    });
    assert!(build_bridge.capabilities().asset_build_direct);
    let built = build_bridge
        .build_assets_direct(&BuildAssetsRequestDto {
            document_id: "bridge-asset-1".into(),
            publication_revision: saved.publication_revision,
            publication_sha256: saved.publication_sha256.clone(),
            missing_frames: AssetMissingFramePolicyDto::Fail,
            review_artifact_only: true,
            outputs: AssetOutputSelectionDto::default(),
            acknowledge_unreviewed_masks: Some(true),
            idempotency_key: None,
        })
        .unwrap();
    assert!(!built.quality_approved);
    assert!(!built.colorimetry_verified);
    assert!(built.recompositions[0].passed);
    assert_eq!(
        bridge
            .submit_build_assets_job(&BuildAssetsRequestDto {
                document_id: "bridge-asset-1".into(),
                publication_revision: saved.publication_revision,
                publication_sha256: saved.publication_sha256.clone(),
                missing_frames: AssetMissingFramePolicyDto::Fail,
                review_artifact_only: true,
                outputs: AssetOutputSelectionDto::default(),
                acknowledge_unreviewed_masks: Some(true),
                idempotency_key: Some("job-k1".into()),
            })
            .unwrap_err()
            .code,
        "unsupported"
    );

    let env_roots = StudioRoots::from_env(&kinekino_app::Env::from_pairs([
        (
            "KINEKINO_ASSET_PROJECT_ROOT",
            proj_root.to_string_lossy().into_owned(),
        ),
        ("KINEKINO_MOCK_INFERENCE", "1".to_owned()),
    ]));
    assert!(env_roots.asset_project_root.is_some());
    assert!(env_roots.mock_inference);

    // 4. Projection preview + package_projection
    let proj_prev = bridge
        .preview_projection(&PreviewProjectionRequest {
            source_rgb_path: rgb_path.clone(),
            expected_source_rgb_sha256: None,
            source_mask_path: Some(mask_path.clone()),
            expected_source_mask_sha256: None,
            sub_mode: ProjectionSubModeDto::ProjectionPackage,
            view_mode: ProjectionViewModeDto::Projection,
            geometry_mode: ProjectionGeometryModeDto::ConstrainedDepthMesh,
            depth_source: ProjectionDepthSourceDto::MockEstimateDepth {
                model: "mock/depth".into(),
                depth_kind: ProjectionDepthKindDto::Relative,
            },
            invert_depth: false,
            range_min: 0.0,
            range_max: 1.0,
            plane_count: 2,
            grid_step: 1,
            discontinuity_threshold: 0.15,
            metric_bounds_meters: None,
            camera: ProjectionCameraDto::default(),
            show_hole_hatch: true,
            alpha_mode: ProjectionAlphaModeDto::Blend,
            opacity: 1.0,
            full_3d: false,
            rigging: false,
        })
        .unwrap();
    assert!(proj_prev.hole_pixel_count > 0);
    assert!(!proj_prev.generated_fill);

    let pkg_dir = dir.path().join("proj-pkg");
    let pkg = bridge
        .package_projection(&PackageProjectionRequestDto {
            source_rgb_path: rgb_path,
            expected_source_rgb_sha256: None,
            source_mask_path: Some(mask_path),
            expected_source_mask_sha256: None,
            output_dir: pkg_dir.to_string_lossy().into_owned(),
            sub_mode: ProjectionSubModeDto::ProjectionPackage,
            geometry_mode: ProjectionGeometryModeDto::ConstrainedDepthMesh,
            depth_source: ProjectionDepthSourceDto::MockEstimateDepth {
                model: "mock/depth".into(),
                depth_kind: ProjectionDepthKindDto::Relative,
            },
            invert_depth: false,
            range_min: 0.0,
            range_max: 1.0,
            plane_count: 2,
            grid_step: 1,
            discontinuity_threshold: 0.15,
            metric_bounds_meters: None,
            camera: ProjectionCameraDto::default(),
            alpha_mode: ProjectionAlphaModeDto::Blend,
            opacity: 1.0,
            source_pts_us: Some(0),
            source_rotation_deg: 0,
            confirmed: true,
            full_3d: false,
            rigging: false,
            vertex_budget: None,
        })
        .unwrap();
    assert_eq!(pkg.review_state, "unreviewed");
    assert_eq!(pkg.external_viewer_roundtrip, "unverified");
    assert_eq!(pkg.full_3d_research_gate, "disabled");
    assert!(Path::new(&pkg.scene_glb_path).is_file());
    assert!(Path::new(&pkg.projection_json_path).is_file());
    assert!(Path::new(&pkg.hole_mask_path).is_file());
}

#[test]
fn submit_build_assets_job_validates_idempotency_key_and_preserves_outputs_and_ack() {
    let bridge = StudioBridge::new(StudioRoots::default());
    let req = BuildAssetsRequestDto {
        document_id: "bridge-asset-1".into(),
        publication_revision: 1,
        publication_sha256: "a".repeat(64),
        missing_frames: AssetMissingFramePolicyDto::SkipWithManifest,
        review_artifact_only: true,
        outputs: AssetOutputSelectionDto {
            rgba_png: true,
            mask_png: false,
            manifest_json: true,
        },
        acknowledge_unreviewed_masks: Some(false),
        idempotency_key: None,
    };
    assert_eq!(
        bridge.submit_build_assets_job(&req).unwrap_err().code,
        "invalid_argument"
    );
    let blank_req = BuildAssetsRequestDto {
        idempotency_key: Some("   ".into()),
        ..req.clone()
    };
    assert_eq!(
        bridge.submit_build_assets_job(&blank_req).unwrap_err().code,
        "invalid_argument"
    );
    let params = StudioBridge::build_assets_job_parameters(&req);
    assert_eq!(params["outputs"]["rgba_png"], true);
    assert_eq!(params["outputs"]["mask_png"], false);
    assert_eq!(params["outputs"]["manifest_json"], true);
    assert_eq!(params["acknowledge_unreviewed_masks"], false);
}
