//! Subject segmentation and local mask-refinement bridge methods (`kinekino-app`).
use super::super::StudioBridge;
use super::super::mappers::parse_u64;
use super::map_host_error;
use kinekino_core::studio::*;
use kinekino_host::{
    HostPixelPoint, MaskStrokeHost, MaskStrokeToolHost, PreviewRasterHost, RefineMaskHostInput,
};
use serde_json::json;

fn to_raster(r: PreviewRasterHost) -> RasterPreviewImage {
    RasterPreviewImage {
        width: r.width,
        height: r.height,
        rgba: r.rgba,
    }
}

fn bounds_from_polygon(pts: &[PixelPointDto]) -> Option<PixelBoundsDto> {
    if pts.is_empty() {
        return None;
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for p in pts {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    Some(PixelBoundsDto {
        x: min_x,
        y: min_y,
        width: (max_x - min_x).max(0) as u32,
        height: (max_y - min_y).max(0) as u32,
    })
}

pub(in crate::watch::studio) fn segment_subject(
    bridge: &StudioBridge,
    req: &SegmentSubjectRequestDto,
) -> Result<SegmentSubjectReceiptDto, StudioError> {
    let data = bridge.call(
        "production.segment_subject",
        None,
        json!({
            "source_path": req.source_path,
            "expected_source_sha256": req.expected_source_sha256,
            "output_mask_path": req.output_mask_path,
            "model": req.model,
            "source_pts_us": req.source_pts_us.map(|v| v.to_string()),
            "confirmed": req.confirmed,
        }),
    )?;
    let out_mask = data["output_mask_path"]
        .as_str()
        .unwrap_or(&req.output_mask_path)
        .to_owned();
    let polygon_px = data["subject"]["polygon_px"].as_array().map(|arr| {
        arr.iter()
            .filter_map(|p| {
                Some(PixelPointDto {
                    x: p["x"].as_i64()? as i32,
                    y: p["y"].as_i64()? as i32,
                })
            })
            .collect::<Vec<_>>()
    });
    let bounds_px = polygon_px.as_deref().and_then(bounds_from_polygon);
    let previews = kinekino_host::render_subject_previews_from_paths(
        data["source_path"].as_str().unwrap_or(&req.source_path),
        &out_mask,
        true,
    )
    .ok();
    let (preview_rgba, preview_mask, preview_composite) = match previews {
        Some((orig, mask, comp)) => (
            Some(to_raster(orig)),
            Some(to_raster(mask)),
            Some(to_raster(comp)),
        ),
        None => (None, None, None),
    };
    Ok(SegmentSubjectReceiptDto {
        source_path: data["source_path"]
            .as_str()
            .unwrap_or(&req.source_path)
            .to_owned(),
        source_sha256: data["source_sha256"].as_str().unwrap_or("").to_owned(),
        output_mask_path: out_mask.clone(),
        output_mask_sha256: data["output_mask_sha256"].as_str().unwrap_or("").to_owned(),
        output_mask_bytes: parse_u64(&data["output_mask_bytes"]),
        width_px: data["width_px"].as_u64().unwrap_or(0) as u32,
        height_px: data["height_px"].as_u64().unwrap_or(0) as u32,
        source_pts_us: parse_u64(&data["source_pts_us"]),
        coverage: data["coverage"].as_f64().unwrap_or(0.0),
        subject: SubjectMaskSummary {
            track_id: data["subject"]["track_id"]
                .as_str()
                .unwrap_or("subject-001")
                .to_owned(),
            polygon_px,
            bounds_px,
            alpha_asset_id: data["subject"]["alpha_asset"]["asset_id"]
                .as_str()
                .map(str::to_owned),
            alpha_asset_path: data["subject"]["alpha_asset"]["path"]
                .as_str()
                .map(str::to_owned)
                .or(Some(out_mask)),
            review_state: MaskReviewStateDto::Unreviewed,
        },
        backend: data["backend"].as_str().unwrap_or("mock").to_owned(),
        model: data["model"].as_str().unwrap_or(&req.model).to_owned(),
        cost_estimate_usd: data["cost_estimate_usd"].as_f64().unwrap_or(0.0),
        preview_rgba,
        preview_mask,
        preview_composite,
    })
}

pub(in crate::watch::studio) fn refine_subject_mask(
    req: &RefineSubjectMaskRequest,
) -> Result<SubjectMaskPreviewReceipt, StudioError> {
    let strokes = req
        .strokes
        .iter()
        .map(|s| MaskStrokeHost {
            tool: match s.tool {
                SubjectStrokeTool::Pointer => MaskStrokeToolHost::Pointer,
                SubjectStrokeTool::IncludePoint => MaskStrokeToolHost::IncludePoint,
                SubjectStrokeTool::ExcludePoint => MaskStrokeToolHost::ExcludePoint,
                SubjectStrokeTool::BrushAdd => MaskStrokeToolHost::BrushAdd,
                SubjectStrokeTool::Eraser => MaskStrokeToolHost::Eraser,
            },
            points: s
                .points
                .iter()
                .map(|p| HostPixelPoint { x: p.x, y: p.y })
                .collect(),
            radius_px: s.radius_px,
        })
        .collect();
    let res = kinekino_host::refine_subject_mask(&RefineMaskHostInput {
        source_path: req.source_path.clone(),
        expected_source_sha256: req.expected_source_sha256.clone(),
        base_mask_path: req.base_mask_path.clone(),
        output_mask_path: req.output_mask_path.clone(),
        strokes,
        show_outline: req.show_outline,
    })
    .map_err(map_host_error)?;

    Ok(SubjectMaskPreviewReceipt {
        source_path: res.source_path,
        source_sha256: res.source_sha256,
        width_px: res.width_px,
        height_px: res.height_px,
        coverage: res.coverage,
        polygon_px: res.polygon_px.map(|pts| {
            pts.into_iter()
                .map(|p| PixelPointDto { x: p.x, y: p.y })
                .collect()
        }),
        bounds_px: res.bounds_px.map(|b| PixelBoundsDto {
            x: b.x,
            y: b.y,
            width: b.width,
            height: b.height,
        }),
        output_mask_path: res.output_mask_path,
        output_mask_sha256: res.output_mask_sha256,
        output_mask_bytes: res.output_mask_bytes,
        review_state: MaskReviewStateDto::Unreviewed,
        preview_original: to_raster(res.preview_original),
        preview_mask: to_raster(res.preview_mask),
        preview_composite: to_raster(res.preview_composite),
    })
}
