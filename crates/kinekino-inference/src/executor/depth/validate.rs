//! Strict PNG and depth-unit validation for `EstimateDepth`.
use crate::port::{DepthKind, DepthUnit, InferenceError, Output};
use std::io::Cursor;

const MAX_PNG_BYTES: usize = 64 * 1024 * 1024;
const MAX_PIXELS: u64 = 3840 * 2160;

pub(super) struct ValidatedDepth {
    pub(super) depth_png: Vec<u8>,
    pub(super) bit_depth: png::BitDepth,
    pub(super) normalized_depth: Vec<f32>,
    pub(super) unit: DepthUnit,
    pub(super) min_normalized: f32,
    pub(super) max_normalized: f32,
}

fn check_png_stream(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.len() > MAX_PNG_BYTES || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("invalid PNG header or byte limit");
    }
    let mut offset = 8usize;
    loop {
        let header = bytes
            .get(offset..offset.checked_add(8).ok_or("offset overflow")?)
            .ok_or("truncated PNG chunk")?;
        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        let end = offset
            .checked_add(length)
            .and_then(|n| n.checked_add(12))
            .ok_or("chunk length overflow")?;
        if end > bytes.len() {
            return Err("truncated PNG chunk body");
        }
        if &header[4..] == b"IEND" {
            return if length == 0 && end == bytes.len() {
                Ok(())
            } else {
                Err("trailing data after IEND")
            };
        }
        offset = end;
    }
}

fn strict_decoder(bytes: &[u8]) -> png::Decoder<Cursor<&[u8]>> {
    let mut options = png::DecodeOptions::default();
    options.set_ignore_adler32(false);
    options.set_ignore_crc(false);
    options.set_skip_ancillary_crc_failures(false);
    let mut decoder = png::Decoder::new_with_options(Cursor::new(bytes), options);
    decoder.set_limits(png::Limits {
        bytes: MAX_PNG_BYTES,
    });
    decoder
}

pub(super) fn validate_input_png(
    bytes: &[u8],
    width_px: u32,
    height_px: u32,
) -> Result<(), InferenceError> {
    let bad = |msg: &str| InferenceError::InvalidInput(msg.into());
    if width_px == 0 || height_px == 0 {
        return Err(bad("frame dimensions must be non-zero"));
    }
    if u64::from(width_px)
        .checked_mul(u64::from(height_px))
        .is_none_or(|n| n > MAX_PIXELS)
    {
        return Err(bad("frame pixel count exceeds limit"));
    }
    check_png_stream(bytes).map_err(bad)?;
    let mut reader = strict_decoder(bytes)
        .read_info()
        .map_err(|e| bad(&format!("decode input PNG header: {e}")))?;
    if reader.info().animation_control.is_some() {
        return Err(bad("animated PNG input is not supported"));
    }
    if (reader.info().width, reader.info().height) != (width_px, height_px) {
        return Err(bad("input PNG dimensions do not match frame metadata"));
    }
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| bad("input PNG output buffer overflow"))?;
    let mut buf = vec![0u8; buf_size];
    reader
        .next_frame(&mut buf)
        .map_err(|e| bad(&format!("decode input PNG frame: {e}")))?;
    reader
        .finish()
        .map_err(|e| bad(&format!("finish input PNG stream: {e}")))?;
    Ok(())
}

fn validate_unit_parity(expected: DepthKind, unit: DepthUnit) -> Result<(), InferenceError> {
    if expected != unit.kind() {
        return Err(InferenceError::Protocol(match expected {
            DepthKind::Relative => "relative depth must not carry metric bounds".into(),
            DepthKind::Metric => "metric depth request received non-metric output".into(),
        }));
    }
    unit.validate()
}

pub(super) fn validate_depth_response(
    output: &Output,
    expected_w: u32,
    expected_h: u32,
    expected_kind: DepthKind,
) -> Result<ValidatedDepth, InferenceError> {
    let proto = |msg: &str| InferenceError::Protocol(msg.into());
    let Output::EstimateDepth {
        depth_png,
        unit,
        width_px,
        height_px,
    } = output
    else {
        return Err(proto("expected estimate-depth output"));
    };
    if (*width_px, *height_px) != (expected_w, expected_h) {
        return Err(proto("depth output metadata dimensions mismatch input"));
    }
    validate_unit_parity(expected_kind, *unit)?;
    check_png_stream(depth_png).map_err(proto)?;
    let mut reader = strict_decoder(depth_png)
        .read_info()
        .map_err(|e| proto(&format!("decode depth PNG header: {e}")))?;
    if reader.info().animation_control.is_some() {
        return Err(proto("animated depth PNG is not supported"));
    }
    if reader.info().trns.is_some() {
        return Err(proto("depth PNG must not carry tRNS transparency chunk"));
    }
    if (reader.info().width, reader.info().height) != (expected_w, expected_h) {
        return Err(proto("depth PNG dimensions do not match input frame"));
    }
    let (color_type, bit_depth) = (reader.info().color_type, reader.info().bit_depth);
    let sample_bytes = match (color_type, bit_depth) {
        (png::ColorType::Grayscale, png::BitDepth::Eight) => 1usize,
        (png::ColorType::Grayscale, png::BitDepth::Sixteen) => 2usize,
        _ => {
            return Err(proto("depth PNG must be 8-bit or 16-bit grayscale"));
        }
    };
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| proto("depth buffer size overflow"))?;
    let mut decoded = vec![0u8; buf_size];
    let info = reader
        .next_frame(&mut decoded)
        .map_err(|e| proto(&format!("decode depth PNG frame: {e}")))?;
    reader
        .finish()
        .map_err(|e| proto(&format!("finish depth PNG stream: {e}")))?;
    let (normalized_depth, min_normalized, max_normalized) = decode_samples(
        &decoded,
        info.line_size,
        expected_w,
        expected_h,
        sample_bytes,
    )?;
    Ok(ValidatedDepth {
        depth_png: depth_png.clone(),
        bit_depth,
        normalized_depth,
        unit: *unit,
        min_normalized,
        max_normalized,
    })
}

fn decode_samples(
    decoded: &[u8],
    line_size: usize,
    w: u32,
    h: u32,
    sample_bytes: usize,
) -> Result<(Vec<f32>, f32, f32), InferenceError> {
    let expected_row = (w as usize) * sample_bytes;
    if line_size < expected_row {
        return Err(InferenceError::Protocol(
            "depth row stride smaller than expected".into(),
        ));
    }
    let total = (w as usize) * (h as usize);
    let mut out = Vec::with_capacity(total);
    let mut min_val = 1.0_f32;
    let mut max_val = 0.0_f32;
    for y in 0..h as usize {
        let row = y * line_size;
        for x in 0..w as usize {
            let off = row + x * sample_bytes;
            let norm = if sample_bytes == 1 {
                f32::from(decoded[off]) / 255.0
            } else {
                f32::from(u16::from_be_bytes([decoded[off], decoded[off + 1]])) / 65535.0
            };
            min_val = min_val.min(norm);
            max_val = max_val.max(norm);
            out.push(norm);
        }
    }
    Ok((out, min_val, max_val))
}
