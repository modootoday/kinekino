//! Shared RAII scratch directory, file availability probing, PNG container validation,
//! and subprocess runner.

use crate::port::{PackExecSpec, PackRunner};
use kinekino_core::port::registry::Availability;
use kinekino_inference::InferenceError;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MAX_PNG_BYTES: usize = 64 * 1024 * 1024;
const MAX_PIXELS: u64 = 3840 * 2160;

pub struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    pub fn create(work_dir: &Path, prefix: &str, seq: u64) -> Result<Self, InferenceError> {
        let path = work_dir.join(format!("{prefix}-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&path)
            .map_err(|e| InferenceError::Unavailable(format!("work dir: {e}")))?;
        Ok(Self { path })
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

/// Lightweight PNG container & IHDR bounds check (rejects non-PNG, APNG `acTL`, 0x0, `>4K`,
/// truncated chunks, or trailing bytes after `IEND`) before spawning any subprocess.
pub(crate) fn validate_png_container(bytes: &[u8]) -> Result<(u32, u32), &'static str> {
    if bytes.len() > MAX_PNG_BYTES || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("invalid PNG header or byte limit");
    }
    let mut offset = 8usize;
    let mut dims: Option<(u32, u32)> = None;
    let mut seen_idat = false;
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
            dims = Some((w, h));
        } else if tag == b"acTL" {
            return Err("animated PNG is not supported");
        } else if tag == b"IDAT" {
            seen_idat = true;
        } else if tag == b"IEND" {
            return if length == 0 && end == bytes.len() && seen_idat {
                dims.ok_or("missing IHDR")
            } else {
                Err("malformed PNG IEND or missing IDAT")
            };
        }
        offset = end;
    }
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
