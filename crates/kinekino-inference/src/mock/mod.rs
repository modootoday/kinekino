//! In-process `MockBackend`: deterministic outputs for every task (contract reference).
use crate::port::{
    Chunk, DepthKind, DepthUnit, InferenceBackend, InferenceCaps, InferenceError, InferenceKind,
    InferenceRequest, InferenceResponse, Output, Provenance, require_task,
};
use kinekino_core::port::Adapter;

#[derive(Debug, Clone)]
pub struct MockBackend {
    caps: InferenceCaps,
    /// Forced failure for error-path tests.
    pub fail_with: Option<InferenceError>,
}

impl Default for MockBackend {
    fn default() -> Self {
        Self {
            caps: InferenceCaps::all(),
            fail_with: None,
        }
    }
}

impl MockBackend {
    pub fn with_caps(caps: InferenceCaps) -> Self {
        Self {
            caps,
            fail_with: None,
        }
    }
}

impl Adapter for MockBackend {
    type Kind = InferenceKind;
    type Caps = InferenceCaps;
    fn kind(&self) -> InferenceKind {
        InferenceKind::Mock
    }
    fn capabilities(&self) -> InferenceCaps {
        self.caps
    }
}

/// Canonical outputs the HF mock-server fixtures also encode (schema parity tests).
pub fn reference_output(request: &InferenceRequest) -> Output {
    match request {
        InferenceRequest::Transcribe { .. } => Output::Transcribe {
            text: "hello world".into(),
            chunks: vec![
                Chunk {
                    start: 0.0,
                    end: 0.5,
                    text: "hello".into(),
                },
                Chunk {
                    start: 0.5,
                    end: 1.0,
                    text: "world".into(),
                },
            ],
        },
        InferenceRequest::Diarize { .. } => Output::Diarize {
            segments: vec![(0.0, 1.0, "SPEAKER_00".into())],
        },
        InferenceRequest::Ocr { .. } => Output::Ocr {
            text: "TITLE".into(),
        },
        InferenceRequest::SegmentSubject { image, .. } => Output::SegmentSubject {
            mask_png: mock_mask_png(image),
        },
        InferenceRequest::Generate { .. } => Output::Generate { text: "ok".into() },
        InferenceRequest::Embed { .. } => Output::Embed {
            vector: vec![0.25, 0.5, 0.25],
        },
        InferenceRequest::EstimateDepth {
            image, depth_kind, ..
        } => {
            let (depth_png, width_px, height_px) = mock_depth_png(image);
            let unit = match depth_kind {
                DepthKind::Relative => DepthUnit::Relative,
                DepthKind::Metric => DepthUnit::Metric {
                    min_meters: 0.5,
                    max_meters: 10.0,
                },
            };
            Output::EstimateDepth {
                depth_png,
                unit,
                width_px,
                height_px,
            }
        }
    }
}

fn decoded_dims_or_4x4(image: &[u8]) -> (u32, u32) {
    match png::Decoder::new(std::io::Cursor::new(image)).read_info() {
        Ok(reader)
            if reader.info().width > 0
                && reader.info().height > 0
                && u64::from(reader.info().width)
                    .checked_mul(u64::from(reader.info().height))
                    .is_some_and(|n| n <= 3840 * 2160) =>
        {
            (reader.info().width, reader.info().height)
        }
        _ => (4, 4),
    }
}

fn mock_depth_png(image: &[u8]) -> (Vec<u8>, u32, u32) {
    let (w, h) = decoded_dims_or_4x4(image);
    let mut pixels = Vec::with_capacity((w as usize) * (h as usize) * 2);
    for y in 0..h {
        for x in 0..w {
            let in_fg = if w >= 4 && h >= 4 {
                x >= w / 4 && x < (3 * w) / 4 && y >= h / 4 && y < (3 * h) / 4
            } else {
                x == 0 && y == 0
            };
            let val: u16 = if in_fg {
                49_152
            } else {
                let grad = ((u64::from(x) + u64::from(y)) * 28_000)
                    / u64::from((w + h).saturating_sub(2).max(1));
                grad.min(28_000) as u16
            };
            pixels.extend_from_slice(&val.to_be_bytes());
        }
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Sixteen);
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&pixels);
            let _ = writer.finish();
        }
    }
    (out, w, h)
}

fn mock_mask_png(image: &[u8]) -> Vec<u8> {
    let (w, h) = match png::Decoder::new(std::io::Cursor::new(image)).read_info() {
        Ok(reader)
            if reader.info().width > 0
                && reader.info().height > 0
                && u64::from(reader.info().width)
                    .checked_mul(u64::from(reader.info().height))
                    .is_some_and(|n| n <= 3840 * 2160) =>
        {
            (reader.info().width, reader.info().height)
        }
        _ => (4, 4),
    };
    let mut pixels = vec![0u8; (w as usize) * (h as usize)];
    if w >= 4 && h >= 4 {
        for y in (h / 4)..((3 * h) / 4) {
            for x in (w / 4)..((3 * w) / 4) {
                pixels[(y as usize) * (w as usize) + (x as usize)] = 255;
            }
        }
    } else if !pixels.is_empty() {
        pixels[0] = 255;
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&pixels);
            let _ = writer.finish();
        }
    }
    out
}

impl InferenceBackend for MockBackend {
    fn estimate_usd(&self, _request: &InferenceRequest) -> Option<f64> {
        Some(0.0)
    }

    fn run(
        &mut self,
        request: &InferenceRequest,
        cancel: &dyn Fn() -> bool,
    ) -> Result<InferenceResponse, InferenceError> {
        require_task(self.caps, request)?;
        if cancel() {
            return Err(InferenceError::Cancelled);
        }
        if let Some(e) = &self.fail_with {
            return Err(e.clone());
        }
        Ok(InferenceResponse {
            output: reference_output(request),
            provenance: Provenance {
                backend: "mock".into(),
                model: request.model().into(),
                provider: None,
                cost_estimate_usd: 0.0,
                fallback_from: None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port::Task;
    use kinekino_core::port::contract;

    #[test]
    fn mock_meets_contract() {
        let mut m = MockBackend::with_caps(InferenceCaps::of(&[Task::Generate]));
        contract::check_identity(&m, InferenceCaps::all());
        let r = InferenceRequest::Embed {
            model: "e".into(),
            text: "t".into(),
        };
        contract::check_unsupported("embed", m.run(&r, &|| false));
        let g = InferenceRequest::Generate {
            model: "g".into(),
            prompt: "p".into(),
        };
        assert_eq!(m.run(&g, &|| true), Err(InferenceError::Cancelled));
        assert_eq!(m.run(&g, &|| false).unwrap().output.task(), Task::Generate);
    }
}
