//! Text embedding executor (`Embed` port): validates model/capability/text, consent, cost guard,
//! cancel, and L2-normalizes returned vectors without charging `CostGuard` on invalid output.

use super::AiJob;
use super::step::{self, Spend, Stop};
use crate::budget::CostGuard;
use crate::consent::Consent;
use crate::port::{InferenceBackend, InferenceError, InferenceRequest, Output, Task};

#[derive(Debug, Clone, PartialEq)]
pub struct EmbedOutcome {
    pub vector: Vec<f32>,
    pub raw_norm: f64,
    pub spend: Spend,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EmbedError {
    NeedsConfirm { reason: String },
    Failed(InferenceError),
}

impl From<Stop> for EmbedError {
    fn from(stop: Stop) -> Self {
        match stop {
            Stop::Confirm(reason) => Self::NeedsConfirm { reason },
            Stop::Error(error) => Self::Failed(error),
        }
    }
}

pub fn embed(
    backend: &mut dyn InferenceBackend,
    guard: &mut CostGuard,
    consent: &Consent,
    job: &AiJob<'_>,
    text: &str,
    cancel: &dyn Fn() -> bool,
) -> Result<EmbedOutcome, EmbedError> {
    if job.model.trim().is_empty() {
        return Err(EmbedError::Failed(InferenceError::Unsupported(
            "model id must not be empty".into(),
        )));
    }
    if !backend.capabilities().contains(Task::Embed) {
        return Err(EmbedError::Failed(InferenceError::Unsupported(
            Task::Embed.name().into(),
        )));
    }
    if text.trim().is_empty() {
        return Err(EmbedError::Failed(InferenceError::InvalidInput(
            "embed text must not be empty".into(),
        )));
    }
    step::consent(backend, consent, job).map_err(EmbedError::Failed)?;

    let request = InferenceRequest::Embed {
        model: job.model.into(),
        text: text.into(),
    };
    let (response, (vector, raw_norm)) =
        step::call_and_validate(backend, guard, job, &request, cancel, |response| {
            validate_embed_output(&response.output)
        })?;

    let mut spend = Spend::default();
    spend.add(response.provenance);
    Ok(EmbedOutcome {
        vector,
        raw_norm,
        spend,
    })
}

fn validate_embed_output(output: &Output) -> Result<(Vec<f32>, f64), InferenceError> {
    let Output::Embed { vector } = output else {
        return Err(InferenceError::Protocol(format!(
            "expected embed output, got {}",
            output.task().name()
        )));
    };
    if vector.is_empty() {
        return Err(InferenceError::Protocol(
            "embed vector must not be empty".into(),
        ));
    }
    if vector.iter().any(|v| !v.is_finite()) {
        return Err(InferenceError::Protocol(
            "embed vector contains non-finite element".into(),
        ));
    }
    let norm_sq: f64 = vector.iter().map(|&v| f64::from(v) * f64::from(v)).sum();
    let raw_norm = norm_sq.sqrt();
    if !raw_norm.is_finite() || raw_norm <= 0.0 {
        return Err(InferenceError::Protocol(
            "embed vector norm must be finite and positive".into(),
        ));
    }
    let normalized: Vec<f32> = vector
        .iter()
        .map(|&v| (f64::from(v) / raw_norm) as f32)
        .collect();
    if normalized.iter().any(|v| !v.is_finite()) {
        return Err(InferenceError::Protocol(
            "normalized embed vector contains non-finite element".into(),
        ));
    }
    Ok((normalized, raw_norm))
}
