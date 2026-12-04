//! Strict local PNG admission, decoding, and Gray8/RGBA8 encoding helpers for projection packaging.
use crate::{
    application::api::{ApiError, ErrorCode},
    domain::frame_capture::{MAX_FRAME_PIXELS, MAX_FRAME_PNG_BYTES},
    infrastructure::content_digest,
};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

pub(super) fn check_png_stream(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.len() as u64 > MAX_FRAME_PNG_BYTES || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("Invalid PNG header or byte budget exceeded");
    }
    let mut offset = 8usize;
    loop {
        let header = bytes
            .get(offset..offset.checked_add(8).ok_or("PNG offset overflow")?)
            .ok_or("Truncated PNG chunk header")?;
        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        let end = offset
            .checked_add(length)
            .and_then(|n| n.checked_add(12))
            .ok_or("PNG chunk length overflow")?;
        if end > bytes.len() {
            return Err("Truncated PNG chunk body");
        }
        if &header[4..] == b"IEND" {
            return if length == 0 && end == bytes.len() {
                Ok(())
            } else {
                Err("Trailing data after PNG IEND or non-empty IEND")
            };
        }
        offset = end;
    }
}

pub(super) fn strict_png_decoder(bytes: &[u8]) -> png::Decoder<Cursor<&[u8]>> {
    let mut options = png::DecodeOptions::default();
    options.set_ignore_adler32(false);
    options.set_ignore_crc(false);
    options.set_skip_ancillary_crc_failures(false);
    let mut decoder = png::Decoder::new_with_options(Cursor::new(bytes), options);
    decoder.set_limits(png::Limits {
        bytes: MAX_FRAME_PNG_BYTES as usize,
    });
    decoder
}

pub(super) fn read_verified_png(
    path_str: &str,
    expected_sha: Option<&str>,
    label: &str,
) -> Result<(Vec<u8>, String), ApiError> {
    let meta = Path::new(path_str)
        .symlink_metadata()
        .map_err(kinekino_core::file_publication::io_error)?;
    if meta.file_type().is_symlink() {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            format!("{label} symlinks are unsupported"),
        ));
    }
    let canonical = Path::new(path_str)
        .canonicalize()
        .map_err(kinekino_core::file_publication::io_error)?;
    if canonical.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            format!("{label} network paths are unsupported"),
        ));
    }
    let file = File::open(canonical).map_err(kinekino_core::file_publication::io_error)?;
    if !file
        .metadata()
        .map_err(kinekino_core::file_publication::io_error)?
        .is_file()
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            format!("{label} must be a regular PNG file"),
        ));
    }
    let mut bytes = Vec::new();
    file.take(MAX_FRAME_PNG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(kinekino_core::file_publication::io_error)?;
    if bytes.len() as u64 > MAX_FRAME_PNG_BYTES {
        return Err(ApiError::new(
            ErrorCode::ResourceExhausted,
            format!("{label} exceeds byte budget"),
        ));
    }
    let (_, sha) = content_digest::sha256(&mut Cursor::new(&bytes), MAX_FRAME_PNG_BYTES)?;
    if let Some(expected) = expected_sha
        && sha != expected
    {
        return Err(ApiError::new(
            ErrorCode::RevisionConflict,
            format!("{label} no longer matches expected SHA256"),
        ));
    }
    Ok((bytes, sha))
}

pub(super) fn ensure_new_output_dir(output_dir: &str) -> Result<(), ApiError> {
    let path = Path::new(output_dir);
    if path.symlink_metadata().is_ok() {
        return Err(ApiError::new(
            ErrorCode::RevisionConflict,
            "Output directory already exists; choose a new directory",
        ));
    }
    let parent = path
        .parent()
        .ok_or_else(|| {
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Output directory must have an existing parent directory",
            )
        })?
        .canonicalize()
        .map_err(kinekino_core::file_publication::io_error)?;
    if parent.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Network output directories are unsupported",
        ));
    }
    Ok(())
}

pub(super) fn transcode_to_rgba8_png(bytes: &[u8], w: u32, h: u32) -> Result<Vec<u8>, ApiError> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| ApiError::new(ErrorCode::InvalidArgument, format!("Decode RGB PNG: {e}")))?;
    let rgba = img.to_rgba8();
    if rgba.dimensions() != (w, h) || u64::from(w) * u64::from(h) > MAX_FRAME_PIXELS {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Decoded RGB dimensions mismatch",
        ));
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc
            .write_header()
            .map_err(|_| ApiError::new(ErrorCode::Internal, "PNG header write failed"))?;
        writer
            .write_image_data(rgba.as_raw())
            .map_err(|_| ApiError::new(ErrorCode::Internal, "PNG pixel write failed"))?;
        writer
            .finish()
            .map_err(|_| ApiError::new(ErrorCode::Internal, "PNG finish failed"))?;
    }
    Ok(out)
}

pub(super) fn decode_mask_alpha(
    bytes: &[u8],
    expected_w: u32,
    expected_h: u32,
) -> Result<Vec<u8>, ApiError> {
    check_png_stream(bytes).map_err(|msg| ApiError::new(ErrorCode::InvalidArgument, msg))?;
    let mut reader = strict_png_decoder(bytes)
        .read_info()
        .map_err(|e| ApiError::new(ErrorCode::InvalidArgument, format!("Decode mask PNG: {e}")))?;
    if (reader.info().width, reader.info().height) != (expected_w, expected_h) {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Source mask dimensions differ from RGB frame",
        ));
    }
    if reader.info().animation_control.is_some() || reader.info().trns.is_some() {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Mask PNG must be static without APNG or tRNS chunks",
        ));
    }
    let (stride, offset) = match (reader.info().color_type, reader.info().bit_depth) {
        (png::ColorType::Grayscale, png::BitDepth::Eight) => (1, 0),
        (png::ColorType::GrayscaleAlpha, png::BitDepth::Eight) => (2, 1),
        (png::ColorType::Rgba, png::BitDepth::Eight) => (4, 3),
        _ => {
            return Err(ApiError::new(
                ErrorCode::InvalidArgument,
                "Mask PNG must be 8-bit grayscale or alpha-bearing format",
            ));
        }
    };
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| ApiError::new(ErrorCode::InvalidArgument, "Mask buffer overflow"))?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).map_err(|e| {
        ApiError::new(
            ErrorCode::InvalidArgument,
            format!("Decode mask frame: {e}"),
        )
    })?;
    reader.finish().map_err(|e| {
        ApiError::new(
            ErrorCode::InvalidArgument,
            format!("Finish mask PNG stream: {e}"),
        )
    })?;
    if info.line_size < (expected_w as usize) * stride {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Mask PNG row stride smaller than expected",
        ));
    }
    let mut out = Vec::with_capacity((expected_w as usize) * (expected_h as usize));
    for y in 0..expected_h as usize {
        let row = y * info.line_size;
        for x in 0..expected_w as usize {
            out.push(buf[row + x * stride + offset]);
        }
    }
    Ok(out)
}

pub(super) fn decode_depth_png(
    bytes: &[u8],
    expected_w: u32,
    expected_h: u32,
) -> Result<Vec<f32>, ApiError> {
    check_png_stream(bytes).map_err(|msg| ApiError::new(ErrorCode::InvalidArgument, msg))?;
    let mut reader = strict_png_decoder(bytes)
        .read_info()
        .map_err(|e| ApiError::new(ErrorCode::InvalidArgument, format!("Decode depth PNG: {e}")))?;
    if (reader.info().width, reader.info().height) != (expected_w, expected_h)
        || reader.info().animation_control.is_some()
        || reader.info().trns.is_some()
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Depth PNG dimensions mismatch or carry unsupported chunks",
        ));
    }
    let sample_bytes = match (reader.info().color_type, reader.info().bit_depth) {
        (png::ColorType::Grayscale, png::BitDepth::Eight) => 1usize,
        (png::ColorType::Grayscale, png::BitDepth::Sixteen) => 2usize,
        _ => {
            return Err(ApiError::new(
                ErrorCode::InvalidArgument,
                "Depth PNG must be 8-bit or 16-bit grayscale",
            ));
        }
    };
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| ApiError::new(ErrorCode::InvalidArgument, "Depth buffer overflow"))?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).map_err(|e| {
        ApiError::new(
            ErrorCode::InvalidArgument,
            format!("Decode depth frame: {e}"),
        )
    })?;
    reader.finish().map_err(|e| {
        ApiError::new(
            ErrorCode::InvalidArgument,
            format!("Finish depth PNG stream: {e}"),
        )
    })?;
    if info.line_size < (expected_w as usize) * sample_bytes {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Depth PNG row stride smaller than expected",
        ));
    }
    let mut out = Vec::with_capacity((expected_w as usize) * (expected_h as usize));
    for y in 0..expected_h as usize {
        let row = y * info.line_size;
        for x in 0..expected_w as usize {
            let off = row + x * sample_bytes;
            let norm = if sample_bytes == 1 {
                f32::from(buf[off]) / 255.0
            } else {
                f32::from(u16::from_be_bytes([buf[off], buf[off + 1]])) / 65535.0
            };
            out.push(norm);
        }
    }
    Ok(out)
}

pub(super) fn encode_gray8_png(pixels: &[u8], w: u32, h: u32) -> Result<Vec<u8>, ApiError> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc
            .write_header()
            .map_err(|_| ApiError::new(ErrorCode::Internal, "Gray8 header write failed"))?;
        writer
            .write_image_data(pixels)
            .map_err(|_| ApiError::new(ErrorCode::Internal, "Gray8 write failed"))?;
        writer
            .finish()
            .map_err(|_| ApiError::new(ErrorCode::Internal, "Gray8 finish failed"))?;
    }
    Ok(out)
}
