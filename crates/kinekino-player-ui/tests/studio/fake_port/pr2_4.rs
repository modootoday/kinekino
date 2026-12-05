//! PR 2-4 `StudioPort` fake handlers (`subject`, `asset2d`, `projection`).
use super::FakeStudioState;
use kinekino_core::studio::*;
use std::time::Duration;

fn sample_raster(w: u32, h: u32, color: [u8; 4]) -> RasterPreviewImage {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..(w * h) {
        rgba.extend_from_slice(&color);
    }
    RasterPreviewImage {
        width: w,
        height: h,
        rgba,
    }
}

pub(super) fn segment_subject(
    st: &mut FakeStudioState,
    req: &SegmentSubjectRequestDto,
) -> Result<SegmentSubjectReceiptDto, StudioError> {
    if !st.caps.subject_segmentation {
        return Err(StudioError::unsupported(
            "피사체 분할 어댑터가 연결되지 않았습니다 (--mock-inference).",
        ));
    }
    if !req.confirmed {
        return Err(StudioError {
            code: "needs_confirm".into(),
            message: "사용자 동의(confirmed)가 필요합니다.".into(),
            remediation: Some("동의 체크 후 다시 실행하세요.".into()),
            retryable: false,
            details: None,
        });
    }
    let delay = st.delay_segment_ms;
    st.segment_calls.push(req.clone());
    if delay > 0 {
        std::thread::sleep(Duration::from_millis(delay));
    }
    Ok(SegmentSubjectReceiptDto {
        source_path: req.source_path.clone(),
        source_sha256: "a".repeat(64),
        output_mask_path: req.output_mask_path.clone(),
        output_mask_sha256: "b".repeat(64),
        output_mask_bytes: 1024,
        width_px: 128,
        height_px: 128,
        source_pts_us: req.source_pts_us.unwrap_or(0),
        coverage: 0.25,
        subject: SubjectMaskSummary {
            track_id: "track-1".into(),
            polygon_px: Some(vec![
                PixelPointDto { x: 32, y: 32 },
                PixelPointDto { x: 96, y: 32 },
                PixelPointDto { x: 96, y: 96 },
                PixelPointDto { x: 32, y: 96 },
            ]),
            bounds_px: Some(PixelBoundsDto {
                x: 32,
                y: 32,
                width: 64,
                height: 64,
            }),
            alpha_asset_id: Some("alpha-1".into()),
            alpha_asset_path: Some(req.output_mask_path.clone()),
            review_state: MaskReviewStateDto::Unreviewed,
        },
        backend: "mock-segmenter".into(),
        model: req.model.clone(),
        cost_estimate_usd: 0.0,
        preview_rgba: Some(sample_raster(16, 16, [80, 120, 200, 255])),
        preview_mask: Some(sample_raster(16, 16, [255, 255, 255, 255])),
        preview_composite: Some(sample_raster(16, 16, [40, 200, 220, 255])),
    })
}

pub(super) fn refine_subject_mask(
    st: &mut FakeStudioState,
    req: &RefineSubjectMaskRequest,
) -> Result<SubjectMaskPreviewReceipt, StudioError> {
    if !st.caps.subject_mask_refine {
        return Err(StudioError::unsupported(
            "피사체 마스크 보정 미리보기가 연결되지 않았습니다.",
        ));
    }
    st.refine_calls.push(req.clone());
    let add_delta: f64 = req
        .strokes
        .iter()
        .map(|s| match s.tool {
            SubjectStrokeTool::IncludePoint | SubjectStrokeTool::BrushAdd => 0.05,
            SubjectStrokeTool::ExcludePoint | SubjectStrokeTool::Eraser => -0.04,
            SubjectStrokeTool::Pointer => 0.0,
        })
        .sum();
    let coverage = (0.25 + add_delta).clamp(0.0, 1.0);
    Ok(SubjectMaskPreviewReceipt {
        source_path: req.source_path.clone(),
        source_sha256: "a".repeat(64),
        width_px: 128,
        height_px: 128,
        coverage,
        polygon_px: Some(vec![
            PixelPointDto { x: 24, y: 24 },
            PixelPointDto { x: 100, y: 24 },
            PixelPointDto { x: 100, y: 100 },
            PixelPointDto { x: 24, y: 100 },
        ]),
        bounds_px: Some(PixelBoundsDto {
            x: 24,
            y: 24,
            width: 76,
            height: 76,
        }),
        output_mask_path: req.output_mask_path.clone(),
        output_mask_sha256: req.output_mask_path.as_ref().map(|_| "c".repeat(64)),
        output_mask_bytes: req.output_mask_path.as_ref().map(|_| 512),
        review_state: MaskReviewStateDto::Unreviewed,
        preview_original: sample_raster(16, 16, [80, 120, 200, 255]),
        preview_mask: sample_raster(16, 16, [220, 220, 220, 255]),
        preview_composite: sample_raster(16, 16, [60, 210, 220, 255]),
    })
}

pub(super) fn preview_asset2d(
    st: &mut FakeStudioState,
    req: &PreviewAsset2dRequest,
) -> Result<PreviewAsset2dReceipt, StudioError> {
    if !st.caps.asset2d_preview {
        return Err(StudioError::unsupported(
            "2D 레이어 에셋 미리보기가 연결되지 않았습니다.",
        ));
    }
    if req.layers.is_empty() {
        return Err(StudioError {
            code: "invalid_argument".into(),
            message: "레이어가 비어 있습니다.".into(),
            remediation: None,
            retryable: false,
            details: None,
        });
    }
    st.preview_asset2d_calls.push(req.clone());
    let metrics = req
        .layers
        .iter()
        .map(|l| Asset2dLayerMetricsDto {
            layer_id: l.layer_id.clone(),
            kind: l.kind,
            visible: l.visible,
            source_bounds: PixelBoundsDto {
                x: if l.trim { 8 } else { 0 },
                y: if l.trim { 8 } else { 0 },
                width: if l.trim { 112 } else { 128 },
                height: if l.trim { 112 } else { 128 },
            },
            output_width: if l.trim { 112 } else { 128 },
            output_height: if l.trim { 112 } else { 128 },
            source_pivot_x_px: f64::from(l.pivot_x_norm) / 1_000_000.0 * 128.0,
            source_pivot_y_px: f64::from(l.pivot_y_norm) / 1_000_000.0 * 128.0,
        })
        .collect();
    Ok(PreviewAsset2dReceipt {
        source_width: 128,
        source_height: 128,
        color_space: "srgb".into(),
        preview_image: sample_raster(16, 16, [120, 180, 240, 180]),
        layer_metrics: metrics,
        recomposition: req.verify_recomposition.then_some(Asset2dRecompositionDto {
            mode: "unpremultiplied_fg_bg".into(),
            scale_is_identity: true,
            bounds_verified: true,
            max_rgb_diff: 0,
            max_alpha_diff: 0,
            mismatched_pixel_count: 0,
            passed: true,
            failure_reason: None,
        }),
        quality_approved: false,
        colorimetry_verified: false,
    })
}

pub(super) fn inspect_asset_project(
    st: &FakeStudioState,
    document_id: &str,
) -> Result<AssetProjectSummary, StudioError> {
    if !st.caps.asset_projects {
        return Err(StudioError::unsupported(
            "2D 에셋 프로젝트 저장소가 연결되지 않았습니다 (--asset-project-root).",
        ));
    }
    st.asset_projects
        .iter()
        .find(|p| p.document_id == document_id)
        .cloned()
        .ok_or_else(|| StudioError {
            code: "not_found".into(),
            message: "Asset project not found".into(),
            remediation: None,
            retryable: false,
            details: None,
        })
}

pub(super) fn save_asset_project(
    st: &mut FakeStudioState,
    req: &SaveAssetProjectRequest,
) -> Result<AssetProjectSummary, StudioError> {
    if !st.caps.asset_projects {
        return Err(StudioError::unsupported(
            "2D 에셋 프로젝트 저장소가 연결되지 않았습니다 (--asset-project-root).",
        ));
    }
    if st.fail_asset_cas_conflict {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Asset project revision conflict".into(),
            remediation: Some("다시 조회하세요.".into()),
            retryable: true,
            details: None,
        });
    }
    let proj = st
        .asset_projects
        .iter_mut()
        .find(|p| p.document_id == req.document_id)
        .ok_or_else(|| StudioError {
            code: "not_found".into(),
            message: "Asset project not found".into(),
            remediation: None,
            retryable: false,
            details: None,
        })?;
    if proj.publication_revision != req.expected_publication_revision {
        return Err(StudioError {
            code: "revision_conflict".into(),
            message: "Expected publication revision mismatch".into(),
            remediation: None,
            retryable: true,
            details: None,
        });
    }
    proj.publication_revision += 1;
    proj.edit_revision = req.next_edit_revision;
    proj.layers = req.layers.clone();
    Ok(proj.clone())
}

pub(super) fn build_assets_direct(
    st: &mut FakeStudioState,
    req: &BuildAssetsRequestDto,
) -> Result<BuildAssetsReceiptDto, StudioError> {
    if !st.caps.asset_build_direct {
        return Err(StudioError::unsupported(
            "직접 2D 에셋 빌드는 --asset-build-config 설정이 필요합니다.",
        ));
    }
    if req.acknowledge_unreviewed_masks != Some(true) {
        return Err(StudioError {
            code: "needs_input".into(),
            message: "미검토 마스크 확인(acknowledge_unreviewed_masks)이 필요합니다.".into(),
            remediation: None,
            retryable: false,
            details: None,
        });
    }
    st.build_assets_calls.push(req.clone());
    Ok(BuildAssetsReceiptDto {
        schema_version: "asset-build-receipt/1".into(),
        artifact_id: "asset-art-1".into(),
        output_dir: "/tmp/asset-build-out".into(),
        manifest_sha256: req.outputs.manifest_json.then(|| "d".repeat(64)),
        emitted_files: vec![AssetBuildEmittedFileDto {
            name: "f0_fg.png".into(),
            sha256: "e".repeat(64),
            bytes: 4096,
        }],
        recompositions: vec![Asset2dRecompositionDto {
            mode: "unpremultiplied_fg_bg".into(),
            scale_is_identity: true,
            bounds_verified: true,
            max_rgb_diff: 0,
            max_alpha_diff: 0,
            mismatched_pixel_count: 0,
            passed: true,
            failure_reason: None,
        }],
        outputs: req.outputs,
        quality_approved: false,
        colorimetry_verified: false,
    })
}

pub(super) fn submit_build_assets_job(
    st: &mut FakeStudioState,
    req: &BuildAssetsRequestDto,
) -> Result<JobDetail, StudioError> {
    if !st.caps.asset_build_job {
        return Err(StudioError::unsupported(
            "2D 에셋 빌드 작업은 실행 호스트(--job-endpoint) 연결이 필요합니다.",
        ));
    }
    st.build_assets_calls.push(req.clone());
    Ok(st.jobs[0].clone())
}

fn validate_projection_common(
    st: &FakeStudioState,
    depth_source: &ProjectionDepthSourceDto,
    metric_bounds: Option<[f64; 2]>,
    full_3d: bool,
    rigging: bool,
    sub_mode: ProjectionSubModeDto,
) -> Result<(ProjectionDepthKindDto, String), StudioError> {
    if !st.caps.projection_packaging {
        return Err(StudioError::unsupported(
            "3D 투영 패키징이 연결되지 않았습니다.",
        ));
    }
    if full_3d || rigging || sub_mode == ProjectionSubModeDto::Full3dResearch {
        return Err(StudioError::unsupported(
            "완전 3D 메시 생성 및 리깅은 연구 게이트 비활성 상태입니다.",
        ));
    }
    let kind = match depth_source {
        ProjectionDepthSourceDto::MockEstimateDepth { depth_kind, .. } => {
            if !st.caps.projection_mock_depth {
                return Err(StudioError::unsupported(
                    "Mock 깊이 추정은 --mock-inference 플래그가 필요합니다.",
                ));
            }
            *depth_kind
        }
        ProjectionDepthSourceDto::DepthPng { depth_kind, .. } => *depth_kind,
        ProjectionDepthSourceDto::ManualPlaneOnly => ProjectionDepthKindDto::Relative,
    };
    match (depth_source, kind, metric_bounds) {
        (_, ProjectionDepthKindDto::Relative, Some(_)) => {
            return Err(StudioError {
                code: "invalid_argument".into(),
                message: "Relative depth must not specify metric_bounds_meters".into(),
                remediation: None,
                retryable: false,
                details: None,
            });
        }
        (
            ProjectionDepthSourceDto::MockEstimateDepth { .. },
            ProjectionDepthKindDto::Metric,
            Some(bounds),
        ) if bounds != [0.5, 10.0] => {
            return Err(StudioError {
                code: "invalid_argument".into(),
                message:
                    "depth_edit.metric_bounds_meters conflicts with estimated metric depth bounds"
                        .into(),
                remediation: None,
                retryable: false,
                details: None,
            });
        }
        (
            ProjectionDepthSourceDto::DepthPng { .. },
            ProjectionDepthKindDto::Metric,
            Some([min_m, max_m]),
        ) if !min_m.is_finite() || !max_m.is_finite() || min_m <= 0.0 || min_m > max_m => {
            return Err(StudioError {
                code: "invalid_argument".into(),
                message: "Metric depth requires 0 < min_meters <= max_meters".into(),
                remediation: None,
                retryable: false,
                details: None,
            });
        }
        (ProjectionDepthSourceDto::DepthPng { .. }, ProjectionDepthKindDto::Metric, None) => {
            return Err(StudioError {
                code: "invalid_argument".into(),
                message: "Metric depth requires metric_bounds_meters".into(),
                remediation: None,
                retryable: false,
                details: None,
            });
        }
        _ => {}
    }
    let unit = match kind {
        ProjectionDepthKindDto::Relative => "normalized_scene_units".into(),
        ProjectionDepthKindDto::Metric => "meters".into(),
    };
    Ok((kind, unit))
}

pub(super) fn preview_projection(
    st: &mut FakeStudioState,
    req: &PreviewProjectionRequest,
) -> Result<PreviewProjectionReceipt, StudioError> {
    let (depth_kind, geometry_unit) = validate_projection_common(
        st,
        &req.depth_source,
        req.metric_bounds_meters,
        req.full_3d,
        req.rigging,
        req.sub_mode,
    )?;
    st.preview_projection_calls.push(req.clone());
    Ok(PreviewProjectionReceipt {
        width_px: 128,
        height_px: 128,
        depth_kind,
        geometry_unit,
        metric_bounds_meters: (depth_kind == ProjectionDepthKindDto::Metric)
            .then(|| req.metric_bounds_meters.unwrap_or([0.5, 10.0])),
        vertex_count: 256,
        triangle_count: 420,
        plane_count: req.plane_count,
        hole_pixel_count: 48,
        hole_fraction: 0.025,
        discontinuity_triangles_omitted: 14,
        generated_fill: false,
        review_state: "unreviewed".into(),
        quality_approved: false,
        external_viewer_roundtrip: "unverified".into(),
        full_3d_research_gate: "disabled".into(),
        preview_image: sample_raster(16, 16, [90, 140, 210, 255]),
        bundle_files: vec![
            ProjectionBundleFileEntry {
                file_name: "scene.glb".into(),
                role: "gltf_binary".into(),
                planned: true,
            },
            ProjectionBundleFileEntry {
                file_name: "projection.json".into(),
                role: "projection_spec".into(),
                planned: true,
            },
            ProjectionBundleFileEntry {
                file_name: "hole_mask.png".into(),
                role: "unobserved_hole_mask".into(),
                planned: true,
            },
        ],
        validation_rows: vec![
            ProjectionValidationRow {
                key: "axes_handedness".into(),
                status: "ok".into(),
                detail: "+Y up / -Z forward / +X right / right_handed / column_major".into(),
            },
            ProjectionValidationRow {
                key: "full_3d_research_gate".into(),
                status: "disabled".into(),
                detail: "full_3d=false, rigging=false".into(),
            },
        ],
    })
}

pub(super) fn package_projection(
    st: &mut FakeStudioState,
    req: &PackageProjectionRequestDto,
) -> Result<PackageProjectionReceiptDto, StudioError> {
    let (depth_kind, geometry_unit) = validate_projection_common(
        st,
        &req.depth_source,
        req.metric_bounds_meters,
        req.full_3d,
        req.rigging,
        req.sub_mode,
    )?;
    if !req.confirmed {
        return Err(StudioError {
            code: "needs_confirm".into(),
            message: "내보내기 동의(confirmed)가 필요합니다.".into(),
            remediation: None,
            retryable: false,
            details: None,
        });
    }
    st.package_projection_calls.push(req.clone());
    let out = req.output_dir.trim_end_matches(['/', '\\']);
    Ok(PackageProjectionReceiptDto {
        schema_version: "projection-package/1".into(),
        output_dir: req.output_dir.clone(),
        scene_glb_path: format!("{out}/scene.glb"),
        scene_glb_sha256: "1".repeat(64),
        scene_glb_bytes: 4096,
        projection_json_path: format!("{out}/projection.json"),
        projection_json_sha256: "2".repeat(64),
        hole_mask_path: format!("{out}/hole_mask.png"),
        hole_mask_sha256: "3".repeat(64),
        emitted_files: vec![
            "rgb.png".into(),
            "hole_mask.png".into(),
            "scene.glb".into(),
            "projection.json".into(),
        ],
        vertex_count: 256,
        triangle_count: 420,
        plane_count: req.plane_count,
        hole_pixel_count: 48,
        hole_fraction: 0.025,
        discontinuity_triangles_omitted: 14,
        generated_fill: false,
        geometry_unit,
        depth_kind,
        review_state: "unreviewed".into(),
        quality_approved: false,
        external_viewer_roundtrip: "unverified".into(),
        full_3d_research_gate: "disabled".into(),
        validation_rows: vec![
            ProjectionValidationRow {
                key: "glb_structural_verified".into(),
                status: "ok".into(),
                detail: "true (magic/version/JSON chunk verified)".into(),
            },
            ProjectionValidationRow {
                key: "external_viewer_roundtrip".into(),
                status: "unverified".into(),
                detail: "unverified".into(),
            },
        ],
    })
}
