//! Single-frame subject segmentation executor (`adr:kinekino/20261108211212` & `adr:kinekino/20261204142149`).
use super::AiJob;
use super::step::{self, Spend, Stop};
use crate::budget::CostGuard;
use crate::consent::Consent;
use crate::port::{InferenceBackend, InferenceError, InferenceRequest, Output, Task};
use std::collections::{BTreeMap, VecDeque};
use std::io::Cursor;

const MAX_PNG_BYTES: usize = 64 * 1024 * 1024;
const MAX_PIXELS: u64 = 3840 * 2160;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MaskPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentFrame<'a> {
    pub png: &'a [u8],
    pub width_px: u32,
    pub height_px: u32,
    pub source_pts_us: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentOutcome {
    pub mask_png: Vec<u8>,
    pub width_px: u32,
    pub height_px: u32,
    pub source_pts_us: u64,
    /// Factual fraction of pixels with foreground value > 0 in `0.0..=1.0`, never confidence.
    pub coverage: f64,
    pub polygon_px: Option<Vec<MaskPoint>>,
    pub spend: Spend,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SegmentError {
    NeedsConfirm { reason: String },
    Failed(InferenceError),
}

impl From<Stop> for SegmentError {
    fn from(stop: Stop) -> Self {
        match stop {
            Stop::Confirm(reason) => Self::NeedsConfirm { reason },
            Stop::Error(error) => Self::Failed(error),
        }
    }
}

struct ValidatedMask {
    mask_png: Vec<u8>,
    coverage: f64,
    polygon_px: Option<Vec<MaskPoint>>,
}

pub fn segment_frame(
    backend: &mut dyn InferenceBackend,
    guard: &mut CostGuard,
    consent: &Consent,
    job: &AiJob<'_>,
    frame: &SegmentFrame<'_>,
    cancel: &dyn Fn() -> bool,
) -> Result<SegmentOutcome, SegmentError> {
    if job.model.trim().is_empty() {
        return Err(SegmentError::Failed(InferenceError::Unsupported(
            "model id must not be empty".into(),
        )));
    }
    if !backend.capabilities().contains(Task::SegmentSubject) {
        return Err(SegmentError::Failed(InferenceError::Unsupported(
            Task::SegmentSubject.name().into(),
        )));
    }
    validate_input_png(frame.png, frame.width_px, frame.height_px).map_err(SegmentError::Failed)?;
    step::consent(backend, consent, job).map_err(SegmentError::Failed)?;

    let request = InferenceRequest::SegmentSubject {
        model: job.model.into(),
        image: frame.png.to_vec(),
    };
    let (response, validated) =
        step::call_and_validate(backend, guard, job, &request, cancel, |response| {
            validate_mask_response(&response.output, frame.width_px, frame.height_px)
        })?;

    let mut spend = Spend::default();
    spend.add(response.provenance);
    Ok(SegmentOutcome {
        mask_png: validated.mask_png,
        width_px: frame.width_px,
        height_px: frame.height_px,
        source_pts_us: frame.source_pts_us,
        coverage: validated.coverage,
        polygon_px: validated.polygon_px,
        spend,
    })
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

fn validate_input_png(bytes: &[u8], width_px: u32, height_px: u32) -> Result<(), InferenceError> {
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

fn validate_mask_response(
    output: &Output,
    width_px: u32,
    height_px: u32,
) -> Result<ValidatedMask, InferenceError> {
    let proto = |msg: &str| InferenceError::Protocol(msg.into());
    let Output::SegmentSubject { mask_png } = output else {
        return Err(proto("expected segment-subject output"));
    };
    check_png_stream(mask_png).map_err(proto)?;
    let mut reader = strict_decoder(mask_png)
        .read_info()
        .map_err(|e| proto(&format!("decode mask PNG header: {e}")))?;
    if reader.info().animation_control.is_some() {
        return Err(proto("animated mask PNG is not supported"));
    }
    if reader.info().trns.is_some() {
        return Err(proto("mask PNG must not carry tRNS transparency chunk"));
    }
    if (reader.info().width, reader.info().height) != (width_px, height_px) {
        return Err(proto("mask PNG dimensions do not match input frame"));
    }
    let (color_type, bit_depth) = (reader.info().color_type, reader.info().bit_depth);
    let (stride, alpha_offset) = match (color_type, bit_depth) {
        (png::ColorType::Grayscale, png::BitDepth::Eight) => (1usize, 0usize),
        (png::ColorType::GrayscaleAlpha, png::BitDepth::Eight) => (2usize, 1usize),
        (png::ColorType::Rgba, png::BitDepth::Eight) => (4usize, 3usize),
        _ => {
            return Err(proto(
                "mask PNG must be 8-bit grayscale or alpha-bearing format",
            ));
        }
    };
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| proto("mask buffer size overflow"))?;
    let mut decoded = vec![0u8; buf_size];
    let info = reader
        .next_frame(&mut decoded)
        .map_err(|e| proto(&format!("decode mask PNG frame: {e}")))?;
    reader
        .finish()
        .map_err(|e| proto(&format!("finish mask PNG stream: {e}")))?;

    let expected_row = (width_px as usize) * stride;
    if info.line_size < expected_row {
        return Err(proto("mask row stride smaller than expected"));
    }
    let total = (width_px as usize) * (height_px as usize);
    let mut alpha = Vec::with_capacity(total);
    let mut fg_count = 0usize;
    for y in 0..height_px as usize {
        let row_start = y * info.line_size;
        for x in 0..width_px as usize {
            let val = decoded[row_start + x * stride + alpha_offset];
            if val > 0 {
                fg_count += 1;
            }
            alpha.push(val);
        }
    }

    let coverage = fg_count as f64 / total as f64;
    let polygon_px = extract_polygon_px(&alpha, width_px, height_px);
    Ok(ValidatedMask {
        mask_png: mask_png.clone(),
        coverage,
        polygon_px,
    })
}

/// Extracts outer pixel-corner contour `[0..=w, 0..=h]` of the largest 4-connected foreground (`> 0`) component.
pub fn extract_polygon_px(alpha: &[u8], width_px: u32, height_px: u32) -> Option<Vec<MaskPoint>> {
    let (w, h) = (width_px as usize, height_px as usize);
    if w == 0 || h == 0 || alpha.len() != w * h {
        return None;
    }
    let best = largest_component(alpha, w, h)?;
    if best.iter().all(|&b| b) {
        return Some(vec![
            MaskPoint { x: 0, y: 0 },
            MaskPoint {
                x: width_px as i32,
                y: 0,
            },
            MaskPoint {
                x: width_px as i32,
                y: height_px as i32,
            },
            MaskPoint {
                x: 0,
                y: height_px as i32,
            },
        ]);
    }
    trace_outer_contour(&best, w, h)
}

fn largest_component(alpha: &[u8], w: usize, h: usize) -> Option<Vec<bool>> {
    let mut visited = vec![false; w * h];
    let mut best_cells: Vec<usize> = Vec::new();
    let mut queue = VecDeque::new();
    for start in 0..w * h {
        if alpha[start] == 0 || visited[start] {
            continue;
        }
        visited[start] = true;
        queue.push_back(start);
        let mut cells = Vec::new();
        while let Some(idx) = queue.pop_front() {
            cells.push(idx);
            let (x, y) = (idx % w, idx / w);
            let neighbors = [
                (x > 0).then(|| idx - 1),
                (x + 1 < w).then(|| idx + 1),
                (y > 0).then(|| idx - w),
                (y + 1 < h).then(|| idx + w),
            ];
            for n in neighbors.into_iter().flatten() {
                if alpha[n] > 0 && !visited[n] {
                    visited[n] = true;
                    queue.push_back(n);
                }
            }
        }
        if cells.len() > best_cells.len() {
            best_cells = cells;
        }
    }
    if best_cells.is_empty() {
        return None;
    }
    let mut mask = vec![false; w * h];
    for idx in best_cells {
        mask[idx] = true;
    }
    Some(mask)
}

fn trace_outer_contour(comp: &[bool], w: usize, h: usize) -> Option<Vec<MaskPoint>> {
    type GridPoint = (i32, i32);
    type OutEdges = Vec<(u8, GridPoint)>;
    // Directed boundary edges around foreground cells: dir 0=Right, 1=Down, 2=Left, 3=Up.
    let mut outgoing: BTreeMap<GridPoint, OutEdges> = BTreeMap::new();
    let mut add = |from: GridPoint, dir: u8, to: GridPoint| {
        outgoing.entry(from).or_default().push((dir, to));
    };
    for y in 0..h {
        for x in 0..w {
            if !comp[y * w + x] {
                continue;
            }
            let (ix, iy) = (x as i32, y as i32);
            if y == 0 || !comp[(y - 1) * w + x] {
                add((ix, iy), 0, (ix + 1, iy));
            }
            if x + 1 == w || !comp[y * w + x + 1] {
                add((ix + 1, iy), 1, (ix + 1, iy + 1));
            }
            if y + 1 == h || !comp[(y + 1) * w + x] {
                add((ix + 1, iy + 1), 2, (ix, iy + 1));
            }
            if x == 0 || !comp[y * w + x - 1] {
                add((ix, iy + 1), 3, (ix, iy));
            }
        }
    }
    // Start at topmost-leftmost boundary vertex, always guaranteed on the outer perimeter.
    let (&(sx, sy), _) = outgoing.iter().min_by_key(|&((x, y), _)| (*y, *x))?;
    let start = (sx, sy);
    let mut cur = start;
    let mut prev_dir = 3u8; // Arriving upward into top-left corner favors Right (dir 0).
    let mut raw = Vec::new();
    let max_steps = w * h * 4 + 4;
    for _ in 0..max_steps {
        let edges = outgoing.get_mut(&cur)?;
        let pref = [
            (prev_dir + 3) % 4,
            prev_dir,
            (prev_dir + 1) % 4,
            (prev_dir + 2) % 4,
        ];
        let pos = pref
            .iter()
            .find_map(|d| edges.iter().position(|(ed, _)| ed == d))?;
        let (dir, next) = edges.remove(pos);
        raw.push(MaskPoint { x: cur.0, y: cur.1 });
        cur = next;
        prev_dir = dir;
        if cur == start {
            break;
        }
    }
    if cur != start || raw.len() < 4 {
        return None;
    }
    Some(simplify_collinear(raw))
}

fn simplify_collinear(pts: Vec<MaskPoint>) -> Vec<MaskPoint> {
    let mut out: Vec<MaskPoint> = Vec::with_capacity(pts.len());
    let n = pts.len();
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];
        let dx1 = i64::from(curr.x - prev.x);
        let dy1 = i64::from(curr.y - prev.y);
        let dx2 = i64::from(next.x - curr.x);
        let dy2 = i64::from(next.y - curr.y);
        if (dx1 * dy2 - dy1 * dx2 != 0 || dx1 * dx2 + dy1 * dy2 < 0)
            && out.last().copied() != Some(curr)
        {
            out.push(curr);
        }
    }
    if out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    out
}
