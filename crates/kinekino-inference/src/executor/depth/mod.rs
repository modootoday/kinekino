//! Single-frame 2.5D depth estimation executor (`EstimateDepth` port).
mod validate;

use super::AiJob;
use super::step::{self, Spend, Stop};
use crate::budget::CostGuard;
use crate::consent::Consent;
use crate::port::{DepthKind, DepthUnit, InferenceBackend, InferenceError, InferenceRequest, Task};
use validate::{validate_depth_response, validate_input_png};

#[derive(Debug, Clone, PartialEq)]
pub struct DepthFrame<'a> {
    pub png: &'a [u8],
    pub width_px: u32,
    pub height_px: u32,
    pub source_pts_us: u64,
    pub depth_kind: DepthKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DepthOutcome {
    pub depth_png: Vec<u8>,
    pub bit_depth: png::BitDepth,
    pub normalized_depth: Vec<f32>,
    pub width_px: u32,
    pub height_px: u32,
    pub source_pts_us: u64,
    pub unit: DepthUnit,
    pub min_normalized: f32,
    pub max_normalized: f32,
    pub spend: Spend,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DepthError {
    NeedsConfirm { reason: String },
    Failed(InferenceError),
}

impl From<Stop> for DepthError {
    fn from(stop: Stop) -> Self {
        match stop {
            Stop::Confirm(reason) => Self::NeedsConfirm { reason },
            Stop::Error(error) => Self::Failed(error),
        }
    }
}

pub fn estimate_depth(
    backend: &mut dyn InferenceBackend,
    guard: &mut CostGuard,
    consent: &Consent,
    job: &AiJob<'_>,
    frame: &DepthFrame<'_>,
    cancel: &dyn Fn() -> bool,
) -> Result<DepthOutcome, DepthError> {
    if job.model.trim().is_empty() {
        return Err(DepthError::Failed(InferenceError::Unsupported(
            "model id must not be empty".into(),
        )));
    }
    if !backend.capabilities().contains(Task::EstimateDepth) {
        return Err(DepthError::Failed(InferenceError::Unsupported(
            Task::EstimateDepth.name().into(),
        )));
    }
    validate_input_png(frame.png, frame.width_px, frame.height_px).map_err(DepthError::Failed)?;
    step::consent(backend, consent, job).map_err(DepthError::Failed)?;

    let request = InferenceRequest::EstimateDepth {
        model: job.model.into(),
        image: frame.png.to_vec(),
        depth_kind: frame.depth_kind,
    };
    let (response, validated) =
        step::call_and_validate(backend, guard, job, &request, cancel, |response| {
            validate_depth_response(
                &response.output,
                frame.width_px,
                frame.height_px,
                frame.depth_kind,
            )
        })?;

    let mut spend = Spend::default();
    spend.add(response.provenance);
    Ok(DepthOutcome {
        depth_png: validated.depth_png,
        bit_depth: validated.bit_depth,
        normalized_depth: validated.normalized_depth,
        width_px: frame.width_px,
        height_px: frame.height_px,
        source_pts_us: frame.source_pts_us,
        unit: validated.unit,
        min_normalized: validated.min_normalized,
        max_normalized: validated.max_normalized,
        spend,
    })
}
