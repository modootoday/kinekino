//! 2D layer preview, `asset_projects.*` CAS, and `production.build_assets` bridge (`kinekino-app`).
use super::super::StudioBridge;
use super::super::mappers::{map_job_detail, parse_u64};
use super::map_host_error;
use kinekino_core::studio::*;
use kinekino_host::{Asset2dLayerHostInput, Asset2dPreviewHostInput, Asset2dPreviewView};
use serde_json::{Value, json};

fn pivot_from_norm(x: u32, y: u32) -> AssetPivotPresetDto {
    if x == 500_000 && y == 500_000 {
        AssetPivotPresetDto::Center
    } else if x == 500_000 && y == 1_000_000 {
        AssetPivotPresetDto::Bottom
    } else {
        AssetPivotPresetDto::Custom
    }
}

fn resolve_pivot_norm(layer: &AssetLayerConfigDto) -> (u32, u32) {
    match layer.pivot_preset {
        AssetPivotPresetDto::Center => (500_000, 500_000),
        AssetPivotPresetDto::Bottom => (500_000, 1_000_000),
        AssetPivotPresetDto::Custom => (
            layer.pivot_x_norm.min(1_000_000),
            layer.pivot_y_norm.min(1_000_000),
        ),
    }
}

pub(in crate::watch::studio) fn preview_asset2d(
    req: &PreviewAsset2dRequest,
) -> Result<PreviewAsset2dReceipt, StudioError> {
    let layers = req
        .layers
        .iter()
        .map(|l| {
            let (px, py) = resolve_pivot_norm(l);
            Asset2dLayerHostInput {
                layer_id: l.layer_id.clone(),
                foreground: l.kind == AssetLayerKindDto::Foreground,
                visible: l.visible,
                locked: l.locked,
                trim: l.trim,
                mask_threshold_unit: l.mask_threshold,
                feather_radius: l.feather_radius,
                scale_numerator: l.scale.numerator,
                scale_denominator: l.scale.denominator,
                pivot_x_norm: px,
                pivot_y_norm: py,
                premultiplied: l.alpha_mode == AssetAlphaModeDto::Premultiplied,
            }
        })
        .collect();
    let res = kinekino_host::preview_asset2d(&Asset2dPreviewHostInput {
        source_path: req.source_path.clone(),
        mask_path: req.mask_path.clone(),
        layers,
        view_mode: match req.view_mode {
            Asset2dViewMode::Original => Asset2dPreviewView::Original,
            Asset2dViewMode::Alpha => Asset2dPreviewView::Alpha,
            Asset2dViewMode::Composite => Asset2dPreviewView::Composite,
        },
        verify_recomposition: req.verify_recomposition,
    })
    .map_err(map_host_error)?;

    Ok(PreviewAsset2dReceipt {
        source_width: res.source_width,
        source_height: res.source_height,
        color_space: "srgb".into(),
        preview_image: RasterPreviewImage {
            width: res.preview.width,
            height: res.preview.height,
            rgba: res.preview.rgba,
        },
        layer_metrics: res
            .layer_metrics
            .into_iter()
            .map(|m| Asset2dLayerMetricsDto {
                layer_id: m.layer_id,
                kind: if m.foreground {
                    AssetLayerKindDto::Foreground
                } else {
                    AssetLayerKindDto::Background
                },
                visible: m.visible,
                source_bounds: PixelBoundsDto {
                    x: m.source_bounds.x,
                    y: m.source_bounds.y,
                    width: m.source_bounds.width,
                    height: m.source_bounds.height,
                },
                output_width: m.output_width,
                output_height: m.output_height,
                source_pivot_x_px: m.source_pivot_x_px,
                source_pivot_y_px: m.source_pivot_y_px,
            })
            .collect(),
        recomposition: res.recomposition.map(|r| Asset2dRecompositionDto {
            mode: r.mode,
            scale_is_identity: r.scale_is_identity,
            bounds_verified: r.bounds_verified,
            max_rgb_diff: r.max_rgb_diff,
            max_alpha_diff: r.max_alpha_diff,
            mismatched_pixel_count: r.mismatched_pixel_count,
            passed: r.passed,
            failure_reason: r.failure_reason,
        }),
        quality_approved: false,
        colorimetry_verified: false,
    })
}

fn map_layer_from_json(raw: &Value) -> AssetLayerConfigDto {
    let xform = &raw["transform"];
    let px = xform["pivot"]["x"].as_u64().unwrap_or(500_000) as u32;
    let py = xform["pivot"]["y"].as_u64().unwrap_or(500_000) as u32;
    let thresh = xform["mask_threshold"].as_u64().unwrap_or(0).min(255) as f64 / 255.0;
    AssetLayerConfigDto {
        layer_id: raw["layer_id"].as_str().unwrap_or("").to_owned(),
        kind: if raw["kind"].as_str() == Some("background") {
            AssetLayerKindDto::Background
        } else {
            AssetLayerKindDto::Foreground
        },
        visible: raw["visible"].as_bool().unwrap_or(true),
        locked: raw["locked"].as_bool().unwrap_or(false),
        trim: xform["trim"].as_bool().unwrap_or(true),
        mask_threshold: thresh,
        feather_radius: xform["feather_radius"].as_u64().unwrap_or(0) as u32,
        scale: AssetScaleDto {
            numerator: xform["scale"]["numerator"].as_u64().unwrap_or(1) as u32,
            denominator: xform["scale"]["denominator"].as_u64().unwrap_or(1) as u32,
        },
        pivot_preset: pivot_from_norm(px, py),
        pivot_x_norm: px,
        pivot_y_norm: py,
        alpha_mode: if xform["alpha_mode"].as_str() == Some("premultiplied") {
            AssetAlphaModeDto::Premultiplied
        } else {
            AssetAlphaModeDto::Straight
        },
    }
}

fn map_asset_project(data: &Value) -> AssetProjectSummary {
    let doc = &data["publication"]["document"];
    let order_basis = match doc["order_basis"].as_str() {
        Some("declared_frame_order") => AssetOrderBasisDto::DeclaredFrameOrder,
        Some("source_video_clock") => AssetOrderBasisDto::SourceVideoClock,
        _ => AssetOrderBasisDto::SingleFrame,
    };
    let frames = doc["frames"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|f| {
                    let available = f["state"].as_str() == Some("available");
                    let input = &f["input"];
                    let pts = input["image"]["origin"]["pts"].as_str().map(str::to_owned);
                    AssetProjectFrameDto {
                        frame_id: f["frame_id"].as_str().unwrap_or("").to_owned(),
                        available,
                        pts,
                        missing_reason: f["reason"].as_str().map(str::to_owned),
                        image_artifact_id: input["image"]["blob"]["artifact_id"]
                            .as_str()
                            .map(str::to_owned),
                        mask_artifact_id: input["mask"]["blob"]["artifact_id"]
                            .as_str()
                            .map(str::to_owned),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let layers = doc["layers"]
        .as_array()
        .map(|arr| arr.iter().map(map_layer_from_json).collect())
        .unwrap_or_default();
    AssetProjectSummary {
        document_id: doc["document_id"].as_str().unwrap_or("").to_owned(),
        publication_revision: parse_u64(&data["latest_publication_revision"]),
        publication_sha256: data["publication_sha256"].as_str().unwrap_or("").to_owned(),
        edit_revision: parse_u64(&doc["revision"]),
        order_basis,
        frames,
        layers,
        quality_approved: false,
        source_admitted: false,
        review_admitted: false,
    }
}

pub(in crate::watch::studio) fn inspect_asset_project(
    bridge: &StudioBridge,
    document_id: &str,
    revision: Option<u64>,
) -> Result<AssetProjectSummary, StudioError> {
    let data = bridge.call(
        "asset_projects.inspect",
        None,
        json!({
            "document_id": document_id,
            "publication_revision": revision.map(|r| r.to_string()),
        }),
    )?;
    Ok(map_asset_project(&data))
}

pub(in crate::watch::studio) fn save_asset_project(
    bridge: &StudioBridge,
    req: &SaveAssetProjectRequest,
) -> Result<AssetProjectSummary, StudioError> {
    let current = bridge.call(
        "asset_projects.inspect",
        None,
        json!({
            "document_id": req.document_id,
            "publication_revision": req.expected_publication_revision.to_string(),
        }),
    )?;
    let mut doc = current["publication"]["document"].clone();
    doc["revision"] = json!(req.next_edit_revision.to_string());
    let layers: Vec<Value> = req
        .layers
        .iter()
        .map(|l| {
            let (px, py) = resolve_pivot_norm(l);
            let thresh = (l.mask_threshold.clamp(0.0, 1.0) * 255.0).round() as u8;
            json!({
                "layer_id": l.layer_id,
                "kind": match l.kind {
                    AssetLayerKindDto::Foreground => "foreground",
                    AssetLayerKindDto::Background => "background",
                },
                "visible": l.visible,
                "locked": l.locked,
                "transform": {
                    "trim": l.trim,
                    "mask_threshold": thresh,
                    "feather_radius": l.feather_radius,
                    "scale": {
                        "numerator": l.scale.numerator,
                        "denominator": l.scale.denominator,
                    },
                    "pivot": { "x": px, "y": py },
                    "alpha_mode": match l.alpha_mode {
                        AssetAlphaModeDto::Straight => "straight",
                        AssetAlphaModeDto::Premultiplied => "premultiplied",
                    },
                    "color": "srgb",
                }
            })
        })
        .collect();
    doc["layers"] = json!(layers);
    let saved = bridge.call(
        "asset_projects.save_revision",
        Some(req.expected_publication_revision.to_string()),
        json!({ "document": doc }),
    )?;
    Ok(map_asset_project(&saved))
}

fn missing_policy_wire(p: AssetMissingFramePolicyDto) -> &'static str {
    match p {
        AssetMissingFramePolicyDto::Fail => "reject",
        AssetMissingFramePolicyDto::SkipWithManifest => "preserve_gap",
    }
}

pub(in crate::watch::studio) fn build_assets_direct(
    bridge: &StudioBridge,
    req: &BuildAssetsRequestDto,
) -> Result<BuildAssetsReceiptDto, StudioError> {
    let data = bridge.call(
        "production.build_assets",
        None,
        json!({
            "project": {
                "document_id": req.document_id,
                "publication_revision": req.publication_revision.to_string(),
                "publication_sha256": req.publication_sha256,
            },
            "missing_frames": missing_policy_wire(req.missing_frames),
            "review_artifact_only": req.review_artifact_only,
            "outputs": {
                "rgba_png": req.outputs.rgba_png,
                "mask_png": req.outputs.mask_png,
                "manifest_json": req.outputs.manifest_json,
            },
            "acknowledge_unreviewed_masks": req.acknowledge_unreviewed_masks,
        }),
    )?;
    let emitted_files = data["emitted_files"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|f| AssetBuildEmittedFileDto {
                    name: f["name"].as_str().unwrap_or("").to_owned(),
                    sha256: f["sha256"].as_str().unwrap_or("").to_owned(),
                    bytes: parse_u64(&f["bytes"]),
                })
                .collect()
        })
        .unwrap_or_default();
    let recompositions = data["manifest"]["recomposition"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|r| Asset2dRecompositionDto {
                    mode: r["mode"].as_str().unwrap_or("").to_owned(),
                    scale_is_identity: r["scale_is_identity"].as_bool().unwrap_or(false),
                    bounds_verified: r["bounds_verified"].as_bool().unwrap_or(false),
                    max_rgb_diff: r["max_rgb_diff"].as_u64().unwrap_or(255) as u8,
                    max_alpha_diff: r["max_alpha_diff"].as_u64().unwrap_or(255) as u8,
                    mismatched_pixel_count: parse_u64(&r["mismatched_pixel_count"]),
                    passed: r["passed"].as_bool().unwrap_or(false),
                    failure_reason: r["failure_reason"].as_str().map(str::to_owned),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(BuildAssetsReceiptDto {
        schema_version: data["schema_version"]
            .as_str()
            .unwrap_or("asset-build-receipt/1")
            .to_owned(),
        artifact_id: data["artifact_id"].as_str().unwrap_or("").to_owned(),
        output_dir: data["output_dir"].as_str().unwrap_or("").to_owned(),
        manifest_sha256: data["manifest_sha256"].as_str().map(str::to_owned),
        emitted_files,
        recompositions,
        outputs: req.outputs,
        quality_approved: false,
        colorimetry_verified: false,
    })
}

pub(in crate::watch::studio) fn build_assets_job_parameters(req: &BuildAssetsRequestDto) -> Value {
    json!({
        "project": {
            "document_id": req.document_id,
            "publication_revision": req.publication_revision.to_string(),
            "publication_sha256": req.publication_sha256,
        },
        "missing_frames": missing_policy_wire(req.missing_frames),
        "review_artifact_only": req.review_artifact_only,
        "outputs": {
            "rgba_png": req.outputs.rgba_png,
            "mask_png": req.outputs.mask_png,
            "manifest_json": req.outputs.manifest_json,
        },
        "acknowledge_unreviewed_masks": req.acknowledge_unreviewed_masks,
    })
}

pub(in crate::watch::studio) fn submit_build_assets_job(
    bridge: &StudioBridge,
    req: &BuildAssetsRequestDto,
) -> Result<JobDetail, StudioError> {
    let key = req
        .idempotency_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .ok_or_else(|| StudioError {
            code: "invalid_argument".into(),
            message: "2D 에셋 빌드 작업 제출에는 비어 있지 않은 idempotency_key가 필요합니다."
                .into(),
            remediation: None,
            retryable: false,
            details: None,
        })?;
    let data = bridge.call_job_host(
        "jobs.submit",
        None,
        Some(key.to_owned()),
        json!({
            "operation": "production.build_assets",
            "parameters": build_assets_job_parameters(req),
        }),
    )?;
    Ok(map_job_detail(&data))
}
