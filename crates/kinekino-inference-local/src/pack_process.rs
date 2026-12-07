//! Shared RAII scratch directory, file availability probing, PNG container validation,
//! and subprocess runner.

use crate::port::{PackExecSpec, PackRunner};
use kinekino_core::port::registry::Availability;
use kinekino_inference::InferenceError;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const MAX_PNG_BYTES: usize = 64 * 1024 * 1024;
const MAX_PIXELS: u64 = 3840 * 2160;
static NEXT_SCRATCH_ID: AtomicU64 = AtomicU64::new(1);

pub struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    pub fn create(work_dir: &Path, prefix: &str) -> Result<Self, InferenceError> {
        std::fs::create_dir_all(work_dir)
            .map_err(|e| InferenceError::Unavailable(format!("work dir: {e}")))?;
        let pid = std::process::id();
        loop {
            let seq = NEXT_SCRATCH_ID.fetch_add(1, Ordering::Relaxed);
            let path = work_dir.join(format!("{prefix}-{pid}-{seq}"));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(InferenceError::Unavailable(format!("work dir: {e}"))),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub fn model_file_name(model: &Path) -> String {
    model
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn probe_files(label: &str, program: &Path, model: &Path) -> Availability {
    if !program.is_file() {
        Availability::Missing(format!("{label} not found: {}", program.display()))
    } else if !model.is_file() {
        Availability::Missing(format!("model not found: {}", model.display()))
    } else {
        Availability::Available
    }
}

pub fn require_files(label: &str, program: &Path, model: &Path) -> Result<(), InferenceError> {
    match probe_files(label, program, model) {
        Availability::Available => Ok(()),
        Availability::Missing(reason) => Err(InferenceError::Unavailable(reason)),
    }
}

fn ieee_crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn valid_ihdr_format(body: &[u8]) -> bool {
    let bit_depth = body[8];
    let color_type = body[9];
    let compression = body[10];
    let filter = body[11];
    let interlace = body[12];
    let depth_ok = match color_type {
        0 => matches!(bit_depth, 1 | 2 | 4 | 8 | 16),
        2 | 4 | 6 => matches!(bit_depth, 8 | 16),
        3 => matches!(bit_depth, 1 | 2 | 4 | 8),
        _ => false,
    };
    depth_ok && compression == 0 && filter == 0 && interlace <= 1
}

/// Lightweight PNG container, CRC-32, IHDR, and IDAT zlib header check (rejects non-PNG,
/// APNG `acTL`, 0x0, `>4K`, bad chunk CRCs, invalid IHDR, empty/non-zlib IDAT, or trailing
/// bytes after `IEND`) before spawning any subprocess.
pub(crate) fn validate_png_container(bytes: &[u8]) -> Result<(u32, u32), &'static str> {
    if bytes.len() > MAX_PNG_BYTES || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("invalid PNG header or byte limit");
    }
    let mut offset = 8usize;
    let mut dims: Option<(u32, u32)> = None;
    let mut idat_bytes = 0usize;
    let mut zlib_head = [0u8; 2];
    let mut zlib_head_len = 0usize;
    loop {
        let header = bytes
            .get(offset..offset.checked_add(8).ok_or("offset overflow")?)
            .ok_or("truncated PNG chunk")?;
        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        let tag = &header[4..8];
        let body_start = offset + 8;
        let body_end = body_start.checked_add(length).ok_or("chunk overflow")?;
        let end = body_end.checked_add(4).ok_or("chunk crc overflow")?;
        if end > bytes.len() {
            return Err("truncated PNG chunk body");
        }
        let expected_crc = u32::from_be_bytes([
            bytes[body_end],
            bytes[body_end + 1],
            bytes[body_end + 2],
            bytes[body_end + 3],
        ]);
        if ieee_crc32(&bytes[offset + 4..body_end]) != expected_crc {
            return Err("PNG chunk CRC mismatch");
        }
        let body = &bytes[body_start..body_end];
        if dims.is_none() {
            if tag != b"IHDR" || length != 13 {
                return Err("missing or malformed IHDR");
            }
            let w = u32::from_be_bytes([body[0], body[1], body[2], body[3]]);
            let h = u32::from_be_bytes([body[4], body[5], body[6], body[7]]);
            if w == 0
                || h == 0
                || u64::from(w)
                    .checked_mul(u64::from(h))
                    .is_none_or(|n| n > MAX_PIXELS)
            {
                return Err("PNG dimensions out of range");
            }
            if !valid_ihdr_format(body) {
                return Err("invalid PNG IHDR format");
            }
            dims = Some((w, h));
        } else if tag == b"IHDR" {
            return Err("duplicate PNG IHDR");
        } else if tag == b"acTL" {
            return Err("animated PNG is not supported");
        } else if tag == b"IDAT" {
            idat_bytes = idat_bytes.saturating_add(body.len());
            for &b in body {
                if zlib_head_len < 2 {
                    zlib_head[zlib_head_len] = b;
                    zlib_head_len += 1;
                } else {
                    break;
                }
            }
        } else if tag == b"IEND" {
            if length != 0 || end != bytes.len() || idat_bytes == 0 || zlib_head_len < 2 {
                return Err("malformed PNG IEND or missing IDAT");
            }
            let (cmf, flg) = (zlib_head[0], zlib_head[1]);
            if (cmf & 0x0f) != 8
                || (cmf >> 4) > 7
                || !(u16::from(cmf) * 256 + u16::from(flg)).is_multiple_of(31)
            {
                return Err("invalid PNG IDAT zlib header");
            }
            return dims.ok_or("missing IHDR");
        }
        offset = end;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WavMeta {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub data_bytes: u64,
}

/// Validates a RIFF/WAVE container via chunk walking (`fmt ` >= 16B PCM/IEEE-float, `data`
/// within buffer bounds, supporting pre-`fmt ` metadata chunks such as `JUNK`).
pub(crate) fn validate_wav_container(bytes: &[u8]) -> Result<WavMeta, &'static str> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("expected RIFF/WAVE header");
    }
    let mut offset = 12usize;
    let mut fmt: Option<(u16, u32, u16)> = None;
    let mut data_bytes: Option<u64> = None;
    while offset < bytes.len() {
        let hdr = bytes
            .get(offset..offset.checked_add(8).ok_or("offset overflow")?)
            .ok_or("truncated WAV chunk")?;
        let id = &hdr[0..4];
        let size = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        let payload_start = offset + 8;
        let payload_end = payload_start
            .checked_add(size)
            .ok_or("WAV chunk overflow")?;
        if payload_end > bytes.len() {
            return Err("truncated WAV chunk payload");
        }
        let payload = &bytes[payload_start..payload_end];
        if id == b"fmt " {
            if fmt.is_some() {
                return Err("duplicate fmt chunk");
            }
            if payload.len() < 16 {
                return Err("truncated fmt chunk");
            }
            let audio_format = u16::from_le_bytes([payload[0], payload[1]]);
            let channels = u16::from_le_bytes([payload[2], payload[3]]);
            let sample_rate = u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]);
            let bits_per_sample = u16::from_le_bytes([payload[14], payload[15]]);
            if !(audio_format == 1 || audio_format == 3)
                || channels == 0
                || sample_rate == 0
                || bits_per_sample == 0
                || !bits_per_sample.is_multiple_of(8)
            {
                return Err("invalid WAV fmt parameters");
            }
            fmt = Some((channels, sample_rate, bits_per_sample));
        } else if id == b"data" {
            if data_bytes.is_some() {
                return Err("duplicate data chunk");
            }
            data_bytes = Some(size as u64);
        }
        let padded_end = payload_end.checked_add(size & 1).ok_or("offset overflow")?;
        offset = if padded_end <= bytes.len() {
            padded_end
        } else {
            payload_end
        };
    }
    let (channels, sample_rate, bits_per_sample) = fmt.ok_or("missing fmt chunk")?;
    let data_bytes = data_bytes.ok_or("missing data chunk")?;
    Ok(WavMeta {
        sample_rate,
        channels,
        bits_per_sample,
        data_bytes,
    })
}

#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessPackRunner;

impl PackRunner for ProcessPackRunner {
    fn run_in(
        &self,
        _dir: &Path,
        spec: &PackExecSpec,
        cancel: &dyn Fn() -> bool,
    ) -> Result<(), InferenceError> {
        require_files(&spec.label, &spec.program, &spec.model)?;
        let mut child = Command::new(&spec.program)
            .args(&spec.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| InferenceError::Unavailable(format!("spawn {}: {e}", spec.label)))?;
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child
                .try_wait()
                .map_err(|e| InferenceError::Unavailable(format!("wait: {e}")))?
            {
                break status;
            }
            let stop = if cancel() {
                Some(InferenceError::Cancelled)
            } else if started.elapsed() >= spec.timeout {
                Some(InferenceError::Timeout(format!(
                    "{} after {:?}",
                    spec.label, spec.timeout
                )))
            } else {
                None
            };
            if let Some(err) = stop {
                let _ = child.kill();
                let _ = child.wait();
                return Err(err);
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        if !status.success() {
            let mut stderr = String::new();
            if let Some(mut pipe) = child.stderr.take() {
                let _ = std::io::Read::read_to_string(&mut pipe, &mut stderr);
            }
            let tail: String = stderr.lines().rev().take(3).collect::<Vec<_>>().join(" | ");
            return Err(InferenceError::Unavailable(format!(
                "{} exited {status}: {tail}",
                spec.label
            )));
        }
        Ok(())
    }
}
