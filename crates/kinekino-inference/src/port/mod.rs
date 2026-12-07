//! `InferenceBackend` port. Request/response shapes are identical for every adapter;
//! adapters differ only in `provenance`.
mod caps;
mod error;
pub mod local;
#[cfg(test)]
mod tests;

pub use caps::{InferenceCaps, InferenceKind, Task};
pub use error::InferenceError;

use kinekino_core::port::Adapter;
use serde::{Deserialize, Serialize};

/// Depth representation requested/returned by `EstimateDepth`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DepthKind {
    Relative,
    Metric,
}

/// Type-safe depth unit separation: relative depth NEVER carries meter bounds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DepthUnit {
    /// Dimensionless normalized depth/disparity in `[0.0, 1.0]` (never meters).
    Relative,
    /// Calibrated metric depth bounds in meters (`0.0 < min_meters <= max_meters`, finite).
    Metric { min_meters: f64, max_meters: f64 },
}

impl DepthUnit {
    pub fn kind(self) -> DepthKind {
        match self {
            Self::Relative => DepthKind::Relative,
            Self::Metric { .. } => DepthKind::Metric,
        }
    }

    pub fn validate(self) -> Result<(), InferenceError> {
        if let Self::Metric {
            min_meters,
            max_meters,
        } = self
            && (!min_meters.is_finite()
                || !max_meters.is_finite()
                || min_meters <= 0.0
                || min_meters > max_meters)
        {
            return Err(InferenceError::Protocol(
                "metric depth bounds must be finite with 0 < min_meters <= max_meters".into(),
            ));
        }
        Ok(())
    }
}

/// Typed task input. Media is passed as bytes of a cut segment/frame, never a whole video.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "task", rename_all = "snake_case")]
pub enum InferenceRequest {
    Transcribe {
        model: String,
        audio: Vec<u8>,
    },
    Diarize {
        model: String,
        audio: Vec<u8>,
    },
    Ocr {
        model: String,
        image: Vec<u8>,
    },
    SegmentSubject {
        model: String,
        image: Vec<u8>,
    },
    Generate {
        model: String,
        prompt: String,
    },
    Embed {
        model: String,
        text: String,
    },
    EstimateDepth {
        model: String,
        image: Vec<u8>,
        depth_kind: DepthKind,
    },
}

impl InferenceRequest {
    pub fn task(&self) -> Task {
        match self {
            Self::Transcribe { .. } => Task::Transcribe,
            Self::Diarize { .. } => Task::Diarize,
            Self::Ocr { .. } => Task::Ocr,
            Self::SegmentSubject { .. } => Task::SegmentSubject,
            Self::Generate { .. } => Task::Generate,
            Self::Embed { .. } => Task::Embed,
            Self::EstimateDepth { .. } => Task::EstimateDepth,
        }
    }
    pub fn model(&self) -> &str {
        match self {
            Self::Transcribe { model, .. }
            | Self::Diarize { model, .. }
            | Self::Ocr { model, .. }
            | Self::SegmentSubject { model, .. }
            | Self::Generate { model, .. }
            | Self::Embed { model, .. }
            | Self::EstimateDepth { model, .. } => model,
        }
    }
    /// Bytes that would leave the machine (consent and cost estimates use it).
    pub fn payload_len(&self) -> usize {
        match self {
            Self::Transcribe { audio, .. } | Self::Diarize { audio, .. } => audio.len(),
            Self::Ocr { image, .. }
            | Self::SegmentSubject { image, .. }
            | Self::EstimateDepth { image, .. } => image.len(),
            Self::Generate { prompt, .. } => prompt.len(),
            Self::Embed { text, .. } => text.len(),
        }
    }
}

/// Timestamped text span (seconds).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chunk {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "task", rename_all = "snake_case")]
pub enum Output {
    Transcribe {
        text: String,
        chunks: Vec<Chunk>,
    },
    Diarize {
        segments: Vec<(f64, f64, String)>,
    },
    Ocr {
        text: String,
    },
    SegmentSubject {
        mask_png: Vec<u8>,
    },
    Generate {
        text: String,
    },
    Embed {
        vector: Vec<f32>,
    },
    EstimateDepth {
        depth_png: Vec<u8>,
        unit: DepthUnit,
        width_px: u32,
        height_px: u32,
    },
}

impl Output {
    pub fn task(&self) -> Task {
        match self {
            Self::Transcribe { .. } => Task::Transcribe,
            Self::Diarize { .. } => Task::Diarize,
            Self::Ocr { .. } => Task::Ocr,
            Self::SegmentSubject { .. } => Task::SegmentSubject,
            Self::Generate { .. } => Task::Generate,
            Self::Embed { .. } => Task::Embed,
            Self::EstimateDepth { .. } => Task::EstimateDepth,
        }
    }
}

/// Recorded into `ai_provenance`; never carries secrets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    pub backend: String,
    pub model: String,
    pub provider: Option<String>,
    pub cost_estimate_usd: f64,
    /// Set when the registry fell back from the configured mode.
    pub fallback_from: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InferenceResponse {
    pub output: Output,
    pub provenance: Provenance,
}

/// The ai-context port. Calls run on a Jobs worker; `cancel` is checked between attempts.
pub trait InferenceBackend: Adapter<Kind = InferenceKind, Caps = InferenceCaps> {
    /// Cost estimate before the call; `None` means "unknown" and the guard asks the user.
    fn estimate_usd(&self, request: &InferenceRequest) -> Option<f64>;
    fn run(
        &mut self,
        request: &InferenceRequest,
        cancel: &dyn Fn() -> bool,
    ) -> Result<InferenceResponse, InferenceError>;
}

/// Rejects requests whose task the adapter does not declare.
pub fn require_task(caps: InferenceCaps, request: &InferenceRequest) -> Result<(), InferenceError> {
    let task = request.task();
    if caps.contains(task) {
        Ok(())
    } else {
        Err(InferenceError::Unsupported(task.name().into()))
    }
}
