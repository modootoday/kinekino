//! Frame capture and snapshot pixel-crop bridge methods (`kinekino-app`).
use super::StudioBridge;
use super::mappers::{parse_u64, serialize_err_to_studio};
use kinekino_core::studio::*;
use serde_json::json;

pub(super) fn capture_frame(
    bridge: &StudioBridge,
    req: &CaptureFrameRequest,
) -> Result<CapturedFrameReceipt, StudioError> {
    let data = bridge.call(
        "production.capture_frame",
        None,
        json!({
            "source_path": req.source_path,
            "source_pts_us": req.source_pts_us.to_string(),
            "output_path": req.output_path,
        }),
    )?;
    Ok(CapturedFrameReceipt {
        output_path: data["output_path"]
            .as_str()
            .unwrap_or(&req.output_path)
            .to_owned(),
        requested_source_pts_us: parse_u64(&data["requested_source_pts_us"]),
        actual_source_pts_us: parse_u64(&data["actual_source_pts_us"]),
        width: data["width"].as_u64().unwrap_or(0) as u32,
        height: data["height"].as_u64().unwrap_or(0) as u32,
        output_bytes: parse_u64(&data["output_bytes"]),
        output_sha256: data["output_sha256"].as_str().map(str::to_owned),
        color_space: data["source_color_space"].as_str().map(str::to_owned),
        color_transfer: data["source_color_transfer"].as_str().map(str::to_owned),
        color_primaries: data["source_color_primaries"].as_str().map(str::to_owned),
        hdr_detected: data["hdr_detected"].as_bool().unwrap_or(false),
        hdr_format: data["hdr_format"].as_str().map(str::to_owned),
        tone_mapping_applied: data["tone_mapping_applied"].as_bool().unwrap_or(false),
        tone_mapping_algorithm: data["tone_mapping_algorithm"].as_str().map(str::to_owned),
        subtitle_mode: data["subtitle_mode"]
            .as_str()
            .unwrap_or("separate_tracks_excluded_burn_in_preserved")
            .to_owned(),
        limitations: data["limitations"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
    })
}

pub(super) fn inspect_png_source(path: &str) -> Result<PngSourceInfo, StudioError> {
    kinekino_host::inspect_png_source(path)
        .map(|info| PngSourceInfo {
            path: info.path,
            sha256: info.sha256,
            width: info.width,
            height: info.height,
            bytes: info.bytes,
        })
        .map_err(|e| {
            let val = serde_json::to_value(&e).unwrap_or_default();
            serialize_err_to_studio(val, e.message, e.remediation, e.retryable, e.details)
        })
}

pub(super) fn export_snapshot(
    bridge: &StudioBridge,
    req: &ExportSnapshotRequest,
) -> Result<ExportSnapshotReceipt, StudioError> {
    let data = bridge.call(
        "production.export_snapshot",
        None,
        json!({
            "source_path": req.source_path,
            "expected_source_sha256": req.expected_source_sha256,
            "output_path": req.output_path,
            "crop": {
                "x": req.x,
                "y": req.y,
                "width": req.width,
                "height": req.height,
            }
        }),
    )?;
    Ok(ExportSnapshotReceipt {
        output_path: data["output_path"]
            .as_str()
            .unwrap_or(&req.output_path)
            .to_owned(),
        source_sha256: data["source_sha256"]
            .as_str()
            .unwrap_or(&req.expected_source_sha256)
            .to_owned(),
        output_sha256: data["output_sha256"].as_str().unwrap_or("").to_owned(),
        source_width: data["source_width"].as_u64().unwrap_or(0) as u32,
        source_height: data["source_height"].as_u64().unwrap_or(0) as u32,
        x: data["crop"]["x"].as_u64().unwrap_or(u64::from(req.x)) as u32,
        y: data["crop"]["y"].as_u64().unwrap_or(u64::from(req.y)) as u32,
        width: data["crop"]["width"]
            .as_u64()
            .unwrap_or(u64::from(req.width)) as u32,
        height: data["crop"]["height"]
            .as_u64()
            .unwrap_or(u64::from(req.height)) as u32,
        output_bytes: parse_u64(&data["output_bytes"]),
        metadata_preserved: data["metadata_preserved"].as_bool().unwrap_or(false),
    })
}
