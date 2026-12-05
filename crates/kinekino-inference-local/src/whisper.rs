use crate::pack_process::{
    ProcessPackRunner, ScratchDir, model_file_name, probe_files, require_files,
};
use crate::port::{PackExecSpec, PackRunner};
use kinekino_core::port::Adapter;
use kinekino_core::port::registry::{Availability, Registration, Role};
use kinekino_inference::port::local::LocalTaskAdapter;
use kinekino_inference::port::{Output, require_task};
use kinekino_inference::registry::{DynInference, InferenceRegistry, everywhere};
use kinekino_inference::{
    Chunk, InferenceBackend, InferenceCaps, InferenceError, InferenceKind, InferenceRequest,
    InferenceResponse, InferenceSettings, Provenance, Task,
};
use serde_json::Value;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const LOCAL_CAPS: InferenceCaps = InferenceCaps::of(&[Task::Transcribe]);

#[derive(Debug, Clone, PartialEq)]
pub struct WhisperConfig {
    /// `whisper-cli` executable.
    pub program: PathBuf,
    /// ggml model file (`ggml-large-v3-turbo.bin` by default pack).
    pub model: PathBuf,
    /// Spoken language or `auto`.
    pub language: String,
    pub threads: u32,
    pub timeout: Duration,
    /// Scratch directory for the WAV cut and JSON output (one subdir per call).
    pub work_dir: PathBuf,
}

pub struct WhisperCliBackend {
    config: WhisperConfig,
    model_name: String,
    runner: Box<dyn PackRunner>,
    calls: u64,
}

impl fmt::Debug for WhisperCliBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WhisperCliBackend")
            .field("config", &self.config)
            .field("calls", &self.calls)
            .finish()
    }
}

impl WhisperCliBackend {
    pub fn new(config: WhisperConfig) -> Self {
        Self::with_runner(config, Box::new(ProcessPackRunner))
    }

    pub fn with_runner(config: WhisperConfig, runner: Box<dyn PackRunner>) -> Self {
        let model_name = model_file_name(&config.model);
        Self {
            config,
            model_name,
            runner,
            calls: 0,
        }
    }

    pub fn availability(config: &WhisperConfig) -> Availability {
        probe_files("whisper-cli", &config.program, &config.model)
    }

    fn invoke(
        &mut self,
        audio: &[u8],
        cancel: &dyn Fn() -> bool,
    ) -> Result<Output, InferenceError> {
        require_files("whisper-cli", &self.config.program, &self.config.model)?;
        self.calls += 1;
        let scratch = ScratchDir::create(&self.config.work_dir, "whisper", self.calls)?;
        self.invoke_in(scratch.path(), audio, cancel)
    }

    fn invoke_in(
        &self,
        dir: &Path,
        audio: &[u8],
        cancel: &dyn Fn() -> bool,
    ) -> Result<Output, InferenceError> {
        let wav = dir.join("in.wav");
        std::fs::write(&wav, audio)
            .map_err(|e| InferenceError::Unavailable(format!("write wav: {e}")))?;
        let stem = dir.join("out");
        let c = &self.config;
        let args: Vec<OsString> = vec![
            "-m".into(),
            c.model.as_os_str().to_os_string(),
            "-f".into(),
            wav.as_os_str().to_os_string(),
            "-l".into(),
            c.language.clone().into(),
            "-t".into(),
            c.threads.max(1).to_string().into(),
            "-oj".into(),
            "-np".into(),
            "-of".into(),
            stem.as_os_str().to_os_string(),
        ];
        let spec = PackExecSpec {
            label: "whisper-cli".into(),
            program: c.program.clone(),
            model: c.model.clone(),
            args,
            timeout: c.timeout,
        };
        self.runner.run_in(dir, &spec, cancel)?;
        let json = std::fs::read_to_string(stem.with_extension("json"))
            .map_err(|e| InferenceError::Protocol(format!("whisper-cli json missing: {e}")))?;
        parse_whisper_json(&json)
    }
}

/// Parses whisper.cpp `-oj` output: `transcription[].offsets.{from,to}` (ms) and `text`.
pub fn parse_whisper_json(json: &str) -> Result<Output, InferenceError> {
    let bad = |m: &str| InferenceError::Protocol(format!("whisper json: {m}"));
    let doc: Value = serde_json::from_str(json).map_err(|e| bad(&e.to_string()))?;
    let items = doc["transcription"]
        .as_array()
        .ok_or_else(|| bad("no transcription array"))?;
    let mut chunks = Vec::with_capacity(items.len());
    for item in items {
        let ms = |k: &str| {
            item["offsets"][k]
                .as_f64()
                .ok_or_else(|| bad("offsets missing"))
        };
        let (start, end) = (ms("from")? / 1000.0, ms("to")? / 1000.0);
        if end < start {
            return Err(bad("offset end before start"));
        }
        let text = item["text"]
            .as_str()
            .ok_or_else(|| bad("text missing"))?
            .trim();
        if !text.is_empty() {
            chunks.push(Chunk {
                start,
                end,
                text: text.into(),
            });
        }
    }
    let text = chunks
        .iter()
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    Ok(Output::Transcribe { text, chunks })
}

impl Adapter for WhisperCliBackend {
    type Kind = InferenceKind;
    type Caps = InferenceCaps;
    fn kind(&self) -> InferenceKind {
        InferenceKind::LocalPack
    }
    fn capabilities(&self) -> InferenceCaps {
        LOCAL_CAPS
    }
}

impl LocalTaskAdapter for WhisperCliBackend {
    fn task(&self) -> Task {
        Task::Transcribe
    }

    fn backend_id(&self) -> &str {
        "local-pack/whisper.cpp"
    }

    fn model_name(&self) -> &str {
        &self.model_name
    }

    fn availability(&self) -> Availability {
        Self::availability(&self.config)
    }

    fn run(
        &mut self,
        request: &InferenceRequest,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Output, InferenceError> {
        let InferenceRequest::Transcribe { audio, .. } = request else {
            return Err(InferenceError::Unsupported(request.task().name().into()));
        };
        if audio.len() < 44
            || &audio[..4] != b"RIFF"
            || &audio[8..12] != b"WAVE"
            || &audio[12..16] != b"fmt "
        {
            return Err(InferenceError::InvalidInput(
                "expected a WAV segment".into(),
            ));
        }
        if cancel() {
            return Err(InferenceError::Cancelled);
        }
        self.invoke(audio, cancel)
    }
}

impl InferenceBackend for WhisperCliBackend {
    /// Local compute is free; the guard still records a $0 ledger line.
    fn estimate_usd(&self, _request: &InferenceRequest) -> Option<f64> {
        Some(0.0)
    }

    fn run(
        &mut self,
        request: &InferenceRequest,
        cancel: &dyn Fn() -> bool,
    ) -> Result<InferenceResponse, InferenceError> {
        require_task(LOCAL_CAPS, request)?;
        let output = LocalTaskAdapter::run(self, request, cancel)?;
        Ok(InferenceResponse {
            output,
            provenance: Provenance {
                backend: "local-pack/whisper.cpp".into(),
                model: self.model_name.clone(),
                provider: None,
                cost_estimate_usd: 0.0,
                fallback_from: None,
            },
        })
    }
}

/// Registers the whisper.cpp pack as the local fallback on every OS.
pub fn register_whisper_cli(reg: &mut InferenceRegistry, config: WhisperConfig) {
    let probe = config.clone();
    reg.register(Registration::new(
        InferenceKind::LocalPack,
        LOCAL_CAPS,
        everywhere(Role::Fallback),
        move || WhisperCliBackend::availability(&probe),
        move |_cfg: &InferenceSettings| {
            Ok(Box::new(WhisperCliBackend::new(config.clone())) as Box<DynInference>)
        },
    ));
}
