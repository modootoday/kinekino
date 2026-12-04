use super::{
    LocalProjectionPackager, glb,
    glb::{CHUNK_BIN, CHUNK_JSON, GLB_MAGIC, GLB_VERSION, GltfRoot},
    glb_validate::parse_and_validate_glb,
    png_io::{decode_depth_png, decode_mask_alpha},
};
use crate::{
    application::{
        api::ErrorCode,
        projection::{
            ProjectionPackagePort,
            mesh::{MeshBuildInput, build_projection_mesh},
        },
    },
    domain::{
        api_values::DecimalU64,
        asset_generation::{AssetColor, SourceUv},
        projection::{
            AxesSpec, CameraInput, DepthEditOptions, DepthSpec, GeometryUnitsSpec, GlTfAlphaMode,
            Handedness, MaterialSpec, MatrixConvention, PackageProjectionRequest,
            ProjectionAssetRefs, ProjectionDepthSource, ProjectionGeometryMode, ProjectionSpec,
            ProjectionSubMode, ProjectionValidationError, SourceTransformsSpec,
            TargetValidationSpec, UvSpec,
        },
    },
};
use kinekino_inference::DepthKind;
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn dummy_rgba_png(w: u32, h: u32) -> Vec<u8> {
    encode_png(
        w,
        h,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &vec![200u8; (w as usize) * (h as usize) * 4],
    )
}

fn test_spec(w: u32, h: u32, holes: crate::domain::projection::HoleReport) -> ProjectionSpec {
    ProjectionSpec {
        schema_version: "kinekino-projection/1".into(),
        sub_mode: ProjectionSubMode::ProjectionPackage,
        geometry_mode: ProjectionGeometryMode::ConstrainedDepthMesh,
        matrix_convention: MatrixConvention::ColumnMajor,
        handedness: Handedness::RightHanded,
        axes: AxesSpec::default(),
        units: GeometryUnitsSpec {
            geometry_unit: "normalized_scene_units".into(),
            depth_kind: DepthKind::Relative,
        },
        camera: CameraInput::default().to_spec(w, h),
        uv: UvSpec {
            origin: "top_left".into(),
            u_range: [0.0, 1.0],
            v_range: [0.0, 1.0],
            preserve_aspect: true,
            source_uv: SourceUv {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
                denominator_x: w,
                denominator_y: h,
            },
        },
        material: MaterialSpec {
            alpha_mode: GlTfAlphaMode::Blend,
            alpha_cutoff: None,
            base_color_space: AssetColor::Srgb,
            opacity: 1.0,
        },
        depth: DepthSpec {
            kind: DepthKind::Relative,
            invert_depth: false,
            range_min: 0.0,
            range_max: 1.0,
            plane_count: 2,
            grid_step: 1,
            discontinuity_threshold: 0.15,
            metric_bounds_meters: None,
        },
        source_transforms: SourceTransformsSpec {
            source_pts_us: DecimalU64(0),
            source_rotation_deg: 0,
            width_px: w,
            height_px: h,
            source_sha256: "a".repeat(64),
            mask_sha256: None,
            depth_sha256: None,
            review_state: "unreviewed".into(),
        },
        holes,
        target_validation: TargetValidationSpec {
            glb_structural_verified: true,
            external_viewer_roundtrip: "unverified".into(),
            quality_approved: false,
            full_3d_research_gate: "disabled".into(),
        },
        assets: ProjectionAssetRefs {
            rgb_png: "rgb.png".into(),
            mask_png: None,
            depth_png: None,
            hole_mask_png: "hole_mask.png".into(),
            scene_glb: "scene.glb".into(),
            projection_json: "projection.json".into(),
        },
    }
}

#[test]
fn glb_encoder_is_deterministic_and_validator_rejects_corrupted_chunks() {
    let depth = vec![
        0.1, 0.1, 0.1, 0.1, 0.1, 0.9, 0.9, 0.1, 0.1, 0.9, 0.9, 0.1, 0.1, 0.1, 0.1, 0.1,
    ];
    let mesh = build_projection_mesh(&MeshBuildInput {
        width_px: 4,
        height_px: 4,
        normalized_depth: &depth,
        mask_alpha: None,
        edit: &DepthEditOptions {
            plane_count: 2,
            ..DepthEditOptions::default()
        },
        geometry_mode: ProjectionGeometryMode::ConstrainedDepthMesh,
        vertex_budget: 1024,
        metric_bounds_meters: None,
    })
    .unwrap();
    assert!(mesh.holes.hole_pixel_count > 0);
    assert!(mesh.holes.discontinuity_triangles_omitted > 0);
    assert!(!mesh.holes.generated_fill);

    let spec = test_spec(4, 4, mesh.holes.clone());
    let png = dummy_rgba_png(4, 4);
    let glb1 = glb::encode_glb(&mesh, &spec, &png).unwrap();
    let glb2 = glb::encode_glb(&mesh, &spec, &png).unwrap();
    assert_eq!(glb1, glb2);

    let validated = parse_and_validate_glb(&glb1).expect("valid GLB");
    assert_eq!(validated.image_dimensions, vec![(4, 4)]);
    assert_eq!(validated.total_vertices, mesh.total_vertices as usize);
    assert_eq!(validated.total_triangles, mesh.total_triangles as usize);

    let mut bad_magic = glb1.clone();
    bad_magic[0] = b'X';
    assert!(parse_and_validate_glb(&bad_magic).is_err());

    let mut truncated = glb1;
    truncated.pop();
    assert!(parse_and_validate_glb(&truncated).is_err());

    let nan_cam = CameraInput {
        yfov_deg: f64::NAN,
        ..Default::default()
    };
    assert!(nan_cam.validate().is_err());
    let zero_near = CameraInput {
        znear: 0.0,
        ..Default::default()
    };
    assert!(zero_near.validate().is_err());
}

fn encode_png(w: u32, h: u32, color: png::ColorType, depth: png::BitDepth, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(color);
        enc.set_depth(depth);
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
    }
    out
}

fn encode_apng_rgba(w: u32, h: u32, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_animated(1, 0).unwrap();
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
    }
    out
}

fn mutate_glb(glb_bytes: &[u8], mutate: impl FnOnce(&mut GltfRoot, &mut Vec<u8>)) -> Vec<u8> {
    let json_len = u32::from_le_bytes(glb_bytes[12..16].try_into().unwrap()) as usize;
    let mut root: GltfRoot = serde_json::from_slice(&glb_bytes[20..20 + json_len]).unwrap();
    let bin_start = 20 + json_len + 8;
    let mut bin = glb_bytes[bin_start..].to_vec();
    mutate(&mut root, &mut bin);
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    root.buffers[0].byte_length = bin.len();
    let mut json = serde_json::to_vec(&root).unwrap();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let total_len = (12 + 8 + json.len() + 8 + bin.len()) as u32;
    let mut out = Vec::with_capacity(total_len as usize);
    out.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    out.extend_from_slice(&GLB_VERSION.to_le_bytes());
    out.extend_from_slice(&total_len.to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(&json);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
    out.extend_from_slice(&bin);
    out
}

fn read_glb_z_bounds(glb_bytes: &[u8]) -> (f32, f32) {
    let json_len = u32::from_le_bytes(glb_bytes[12..16].try_into().unwrap()) as usize;
    let root: GltfRoot = serde_json::from_slice(&glb_bytes[20..20 + json_len]).unwrap();
    let bin = &glb_bytes[20 + json_len + 8..];
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    for mesh in &root.meshes {
        for prim in &mesh.primitives {
            let acc = &root.accessors[prim.attributes.position];
            let bv = &root.buffer_views[acc.buffer_view];
            let raw = &bin[bv.byte_offset + acc.byte_offset
                ..bv.byte_offset + acc.byte_offset + acc.count * 12];
            for chunk in raw.as_chunks::<12>().0 {
                let z = f32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]);
                min_z = min_z.min(z);
                max_z = max_z.max(z);
            }
        }
    }
    (min_z, max_z)
}

#[test]
fn bug1_png_decoders_reject_trailing_bytes_corrupt_iend_crc_apng_and_trns() {
    let gray2 = |d: &[u8]| encode_png(2, 2, png::ColorType::Grayscale, png::BitDepth::Eight, d);
    let depth = gray2(&[10, 20, 30, 40]);
    let mut depth_trailing = depth.clone();
    depth_trailing.extend_from_slice(b"TRAILING_GARBAGE");
    assert!(decode_depth_png(&depth_trailing, 2, 2).is_err());

    let mut depth_bad_iend = depth;
    let last = depth_bad_iend.len() - 1;
    depth_bad_iend[last] ^= 0xFF;
    assert!(decode_depth_png(&depth_bad_iend, 2, 2).is_err());

    let mask_apng = encode_apng_rgba(2, 2, &[255; 16]);
    assert!(decode_mask_alpha(&mask_apng, 2, 2).is_err());

    let mask = gray2(&[0, 255, 255, 0]);
    let mut mask_trailing = mask.clone();
    mask_trailing.extend_from_slice(b"TRAILING");
    assert!(decode_mask_alpha(&mask_trailing, 2, 2).is_err());

    let mut mask_bad_iend = mask;
    let mlast = mask_bad_iend.len() - 1;
    mask_bad_iend[mlast] ^= 0xFF;
    assert!(decode_mask_alpha(&mask_bad_iend, 2, 2).is_err());

    let mut trns_mask = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut trns_mask, 2, 2);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_trns(vec![0, 0]);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[0, 255, 255, 0]).unwrap();
        w.finish().unwrap();
    }
    assert!(decode_mask_alpha(&trns_mask, 2, 2).is_err());
}

#[test]
fn bug2_glb_validator_rejects_broken_links_non_triangle_mode_and_bad_embedded_images() {
    let depth = vec![0.2; 16];
    let mesh = build_projection_mesh(&MeshBuildInput {
        width_px: 4,
        height_px: 4,
        normalized_depth: &depth,
        mask_alpha: None,
        edit: &DepthEditOptions::default(),
        geometry_mode: ProjectionGeometryMode::ConstrainedDepthMesh,
        vertex_budget: 1024,
        metric_bounds_meters: None,
    })
    .unwrap();
    let spec = test_spec(4, 4, mesh.holes.clone());
    let base = glb::encode_glb(&mesh, &spec, &dummy_rgba_png(4, 4)).unwrap();

    assert!(parse_and_validate_glb(&mutate_glb(&base, |r, _| r.textures[0].source = 99)).is_err());
    assert!(parse_and_validate_glb(&mutate_glb(&base, |r, _| r.textures[0].sampler = 99)).is_err());
    assert!(
        parse_and_validate_glb(&mutate_glb(&base, |r, _| r.nodes[0].camera = Some(99))).is_err()
    );
    assert!(parse_and_validate_glb(&mutate_glb(&base, |r, _| r.nodes[1].mesh = Some(99))).is_err());
    assert!(parse_and_validate_glb(&mutate_glb(&base, |r, _| r.scenes[0].nodes.push(99))).is_err());
    assert!(parse_and_validate_glb(&mutate_glb(&base, |r, _| r.scene = 99)).is_err());
    assert!(
        parse_and_validate_glb(&mutate_glb(&base, |r, _| r.meshes[0].primitives[0].mode = Some(0)))
            .is_err()
    );

    let replace_img = |img_bytes: Vec<u8>| {
        mutate_glb(&base, |r, bin| {
            let offset = bin.len();
            bin.extend_from_slice(&img_bytes);
            let bv = &mut r.buffer_views[r.images[0].buffer_view];
            (bv.byte_offset, bv.byte_length) = (offset, img_bytes.len());
        })
    };
    let gray_1x1 = encode_png(
        1,
        1,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &[128],
    );
    assert!(parse_and_validate_glb(&replace_img(gray_1x1)).is_err());
    assert!(parse_and_validate_glb(&replace_img(dummy_rgba_png(1, 1))).is_err());
    assert!(parse_and_validate_glb(&replace_img(encode_apng_rgba(4, 4, &[200u8; 64]))).is_err());

    let mut trailing_4x4 = dummy_rgba_png(4, 4);
    trailing_4x4.extend_from_slice(b"GARBAGE");
    assert!(parse_and_validate_glb(&replace_img(trailing_4x4)).is_err());
}

#[test]
fn bug3_metric_depth_requires_bounds_rejects_conflicts_and_maps_vertex_z_in_meters() {
    struct TempDir(PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let root = std::env::temp_dir().join(format!(
        "kk-proj-unit-metric-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    let _guard = TempDir(root.clone());

    let (rgb_path, depth_path) = (root.join("rgb.png"), root.join("depth.png"));
    let rgb_png = encode_png(4, 4, png::ColorType::Rgb, png::BitDepth::Eight, &[120; 48]);
    let depth_samples = [
        0u8, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255,
    ];
    let d_png = encode_png(
        4,
        4,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &depth_samples,
    );
    fs::write(&rgb_path, rgb_png).unwrap();
    fs::write(&depth_path, d_png).unwrap();

    let base_req = |depth_source, depth_edit, out_name: &str| PackageProjectionRequest {
        source_rgb_path: rgb_path.to_string_lossy().into_owned(),
        expected_source_rgb_sha256: None,
        source_mask_path: None,
        expected_source_mask_sha256: None,
        output_dir: root.join(out_name).to_string_lossy().into_owned(),
        sub_mode: ProjectionSubMode::ProjectionPackage,
        geometry_mode: ProjectionGeometryMode::ConstrainedDepthMesh,
        depth_source,
        depth_edit,
        camera: CameraInput::default(),
        alpha_mode: Some(GlTfAlphaMode::Blend),
        opacity: Some(1.0),
        source_pts_us: None,
        source_rotation_deg: 0,
        confirmed: false,
        full_3d: false,
        rigging: false,
        vertex_budget: None,
    };

    // Metric DepthPng without metric_bounds_meters -> InvalidArgument.
    let missing_bounds = base_req(
        ProjectionDepthSource::DepthPng {
            path: depth_path.to_string_lossy().into_owned(),
            expected_sha256: None,
            depth_kind: DepthKind::Metric,
            metric_bounds_meters: None,
        },
        DepthEditOptions::default(),
        "out_missing",
    );
    assert!(matches!(
        missing_bounds.validate(),
        Err(ProjectionValidationError::InvalidArgument(_))
    ));

    // Conflicting DepthPng.metric_bounds_meters vs depth_edit.metric_bounds_meters -> InvalidArgument.
    let conflicting = base_req(
        ProjectionDepthSource::DepthPng {
            path: depth_path.to_string_lossy().into_owned(),
            expected_sha256: None,
            depth_kind: DepthKind::Metric,
            metric_bounds_meters: Some([1.0, 4.0]),
        },
        DepthEditOptions {
            metric_bounds_meters: Some([2.0, 8.0]),
            ..DepthEditOptions::default()
        },
        "out_conflict",
    );
    assert!(matches!(
        conflicting.validate(),
        Err(ProjectionValidationError::InvalidArgument(_))
    ));

    // Valid Metric DepthPng -> units = "meters", metric_bounds_meters = Some([1.0, 4.0]), Z in [-4.0, -1.0].
    let valid_metric = base_req(
        ProjectionDepthSource::DepthPng {
            path: depth_path.to_string_lossy().into_owned(),
            expected_sha256: None,
            depth_kind: DepthKind::Metric,
            metric_bounds_meters: Some([1.0, 4.0]),
        },
        DepthEditOptions::default(),
        "out_metric_png",
    );
    let receipt = LocalProjectionPackager.package(&valid_metric).unwrap();
    assert_eq!(receipt.spec.units.geometry_unit, "meters");
    assert_eq!(receipt.spec.depth.metric_bounds_meters, Some([1.0, 4.0]));
    let glb_bytes = fs::read(&receipt.scene_glb_path).unwrap();
    let (min_z, max_z) = read_glb_z_bounds(&glb_bytes);
    assert!(
        (-4.01..=-3.99).contains(&min_z),
        "expected min_z ~ -4.0, got {min_z}"
    );
    assert!(
        (-1.01..=-0.99).contains(&max_z),
        "expected max_z ~ -1.0, got {max_z}"
    );

    // MockEstimateDepth with Metric + conflicting depth_edit.metric_bounds_meters -> InvalidArgument.
    let mock_conflict = base_req(
        ProjectionDepthSource::MockEstimateDepth {
            model: "mock/depth".into(),
            depth_kind: DepthKind::Metric,
        },
        DepthEditOptions {
            metric_bounds_meters: Some([1.0, 2.0]),
            ..DepthEditOptions::default()
        },
        "out_mock_conflict",
    );
    assert_eq!(
        LocalProjectionPackager
            .package(&mock_conflict)
            .unwrap_err()
            .code,
        ErrorCode::InvalidArgument
    );

    // MockEstimateDepth with Metric + matching/None bounds -> units = "meters", bounds = Some([0.5, 10.0]), Z in [-10.0, -0.5].
    let mut mock_metric = base_req(
        ProjectionDepthSource::MockEstimateDepth {
            model: "mock/depth".into(),
            depth_kind: DepthKind::Metric,
        },
        DepthEditOptions {
            plane_count: 2,
            ..DepthEditOptions::default()
        },
        "out_mock_metric_planes",
    );
    mock_metric.geometry_mode = ProjectionGeometryMode::LayeredPlanes;
    let mock_receipt = LocalProjectionPackager.package(&mock_metric).unwrap();
    assert_eq!(mock_receipt.spec.units.geometry_unit, "meters");
    assert_eq!(
        mock_receipt.spec.depth.metric_bounds_meters,
        Some([0.5, 10.0])
    );
    let mock_glb = fs::read(&mock_receipt.scene_glb_path).unwrap();
    let (m_min_z, m_max_z) = read_glb_z_bounds(&mock_glb);
    assert!(
        m_min_z >= -10.0 && m_max_z <= -0.5 && m_min_z < -5.0,
        "expected layered plane metric Z in [-10.0, -0.5], got [{m_min_z}, {m_max_z}]"
    );
}

#[test]
fn bug_b_glb_validator_rejects_empty_mesh_primitives() {
    let mesh = build_projection_mesh(&MeshBuildInput {
        width_px: 4,
        height_px: 4,
        normalized_depth: &[0.2; 16],
        mask_alpha: None,
        edit: &DepthEditOptions::default(),
        geometry_mode: ProjectionGeometryMode::ConstrainedDepthMesh,
        vertex_budget: 1024,
        metric_bounds_meters: None,
    })
    .unwrap();
    let spec = test_spec(4, 4, mesh.holes.clone());
    let base = glb::encode_glb(&mesh, &spec, &dummy_rgba_png(4, 4)).unwrap();
    let empty_prims = mutate_glb(&base, |r, _| r.meshes[0].primitives.clear());
    assert!(parse_and_validate_glb(&empty_prims).is_err());
}

#[test]
fn bug_metric_z_rejects_tampered_z_and_f32_overflow_while_allowing_wide_bounds() {
    use ProjectionGeometryMode::{ConstrainedDepthMesh, LayeredPlanes};
    let depth = [
        0.0, 0.0, 0.0, 0.0, 0.1, 0.1, 0.1, 0.1, 0.9, 0.9, 0.9, 0.9, 1.0, 1.0, 1.0, 1.0,
    ];
    let mk_mesh = |mode, bounds| {
        let edit = DepthEditOptions {
            plane_count: 4,
            ..DepthEditOptions::default()
        };
        build_projection_mesh(&MeshBuildInput {
            width_px: 4,
            height_px: 4,
            normalized_depth: &depth,
            mask_alpha: None,
            edit: &edit,
            geometry_mode: mode,
            vertex_budget: 1024,
            metric_bounds_meters: Some(bounds),
        })
    };
    let mut glb_1m = Vec::new();
    for bounds in [
        [0.1, 10_000.0],
        [0.1, 1_000_000.0],
        [0.001, 50_000.0],
        [1e-5, 1e6],
    ] {
        for mode in [ConstrainedDepthMesh, LayeredPlanes] {
            let mesh = mk_mesh(mode, bounds).unwrap();
            let mut spec = test_spec(4, 4, mesh.holes.clone());
            spec.units = GeometryUnitsSpec {
                geometry_unit: "meters".into(),
                depth_kind: DepthKind::Metric,
            };
            (spec.depth.kind, spec.depth.metric_bounds_meters) = (DepthKind::Metric, Some(bounds));
            let bytes = glb::encode_glb(&mesh, &spec, &dummy_rgba_png(4, 4)).unwrap();
            parse_and_validate_glb(&bytes).unwrap();
            if bounds == [0.1, 1_000_000.0] && mode == ConstrainedDepthMesh {
                glb_1m = bytes;
            }
        }
    }
    for z_val in [0.0_f32, 0.5, -0.0001, -1_000_000.5] {
        let tampered = mutate_glb(&glb_1m, |r, bin| {
            let acc = &mut r.accessors[r.meshes[0].primitives[0].attributes.position];
            let start = r.buffer_views[acc.buffer_view].byte_offset + acc.byte_offset;
            bin[start + 8..start + 12].copy_from_slice(&z_val.to_le_bytes());
            let (mut mn, mut mx) = (f32::INFINITY, f32::NEG_INFINITY);
            for c in bin[start..start + acc.count * 12].as_chunks::<12>().0 {
                let z = f32::from_le_bytes([c[8], c[9], c[10], c[11]]);
                (mn, mx) = (mn.min(z), mx.max(z));
            }
            acc.min.as_mut().unwrap()[2] = f64::from(mn);
            acc.max.as_mut().unwrap()[2] = f64::from(mx);
        });
        assert_eq!(
            parse_and_validate_glb(&tampered).unwrap_err(),
            "metric vertex Z outside metric_bounds_meters range"
        );
    }
    for bad in [[1.0, 1e40], [1e-50, 10.0]] {
        assert!(mk_mesh(ConstrainedDepthMesh, bad).is_err());
        let bad_glb = mutate_glb(&glb_1m, |r, _| {
            r.asset
                .extras
                .kinekino_projection
                .depth
                .metric_bounds_meters = Some(bad)
        });
        assert!(parse_and_validate_glb(&bad_glb).is_err());
    }
}
