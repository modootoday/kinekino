use super::{glb, glb_validate::parse_and_validate_glb};
use crate::{
    application::projection::mesh::{MeshBuildInput, build_projection_mesh},
    domain::{
        api_values::DecimalU64,
        asset_generation::{AssetColor, SourceUv},
        projection::{
            AxesSpec, CameraInput, DepthEditOptions, DepthSpec, GeometryUnitsSpec, GlTfAlphaMode,
            Handedness, MaterialSpec, MatrixConvention, ProjectionAssetRefs,
            ProjectionGeometryMode, ProjectionSpec, ProjectionSubMode, SourceTransformsSpec,
            TargetValidationSpec, UvSpec,
        },
    },
};
use kinekino_inference::DepthKind;

fn dummy_rgba_png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer
            .write_image_data(&vec![200u8; (w as usize) * (h as usize) * 4])
            .unwrap();
        writer.finish().unwrap();
    }
    out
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
