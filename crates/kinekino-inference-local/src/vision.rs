//! Local segmentation and depth backends + composite `LocalPackBackend` registration.
//! Deterministic fixtures verify port contracts without downloading weights or billing.
//! Live real-model benchmarks require explicit owner approval (`measurement_prep::start_measurement`).

use crate::pack_process::{
    ProcessPackRunner, ScratchDir, model_file_name, probe_files, require_files,
    validate_png_container,
};
use crate::port::{PackExecSpec, PackRunner};
use crate::whisper::{WhisperCliBackend, WhisperConfig};
use kinekino_core::port::Adapter;
use kinekino_core::port::registry::{Availability, Role};
use kinekino_inference::port::local::{LocalPackBackend, LocalTaskAdapter};
use kinekino_inference::port::{Output, require_task};
use kinekino_inference::registry::{InferenceRegistry, register_local_pack};
use kinekino_inference::{
    DepthKind, DepthUnit, InferenceBackend, InferenceCaps, InferenceError, InferenceKind,
    InferenceRequest, InferenceResponse, Provenance, Task,
};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct LocalVisionConfig {
    pub program: PathBuf,
    pub model: PathBuf,
    pub timeout: Duration,
    pub work_dir: PathBuf,
    pub metric_bounds: Option<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LocalPackConfig {
    pub whisper: Option<WhisperConfig>,
    pub segment: Option<LocalVisionConfig>,
    pub depth: Option<LocalVisionConfig>,
}

pub struct LocalSegmentBackend {
    config: LocalVisionConfig,
    model_name: String,
    runner: Box<dyn PackRunner>,
}

impl LocalSegmentBackend {
    pub fn new(config: LocalVisionConfig) -> Self {
        Self::with_runner(config, Box::new(ProcessPackRunner))
    }

    pub fn with_runner(config: LocalVisionConfig, runner: Box<dyn PackRunner>) -> Self {
        let model_name = model_file_name(&config.model);
        Self {
            config,
            model_name,
            runner,
        }
    }

    pub fn availability(config: &LocalVisionConfig) -> Availability {
        probe_files("local-segment", &config.program, &config.model)
    }
}

impl Adapter for LocalSegmentBackend {
    type Kind = InferenceKind;
    type Caps = InferenceCaps;

    fn kind(&self) -> InferenceKind {
        InferenceKind::LocalPack
    }

    fn capabilities(&self) -> InferenceCaps {
        InferenceCaps::of(&[Task::SegmentSubject])
    }
}

impl LocalTaskAdapter for LocalSegmentBackend {
    fn task(&self) -> Task {
        Task::SegmentSubject
    }

    fn backend_id(&self) -> &str {
        "local-pack/segment"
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
        let InferenceRequest::SegmentSubject { image, .. } = request else {
            return Err(InferenceError::Unsupported(request.task().name().into()));
        };
        let (out_png, _) = run_vision_pack(
            &self.config,
            &*self.runner,
            VisionRun {
                label: "local-segment",
                prefix: "segment",
                image,
                extra_args: &[],
            },
            cancel,
        )?;
        validate_png_container(&out_png)
            .map_err(|m| InferenceError::Protocol(format!("segment output PNG: {m}")))?;
        Ok(Output::SegmentSubject { mask_png: out_png })
    }
}

impl InferenceBackend for LocalSegmentBackend {
    fn estimate_usd(&self, _request: &InferenceRequest) -> Option<f64> {
        Some(0.0)
    }

    fn run(
        &mut self,
        request: &InferenceRequest,
        cancel: &dyn Fn() -> bool,
    ) -> Result<InferenceResponse, InferenceError> {
        require_task(self.capabilities(), request)?;
        let output = LocalTaskAdapter::run(self, request, cancel)?;
        Ok(InferenceResponse {
            output,
            provenance: Provenance {
                backend: "local-pack/segment".into(),
                model: self.model_name.clone(),
                provider: None,
                cost_estimate_usd: 0.0,
                fallback_from: None,
            },
        })
    }
}

pub struct LocalDepthBackend {
    config: LocalVisionConfig,
    model_name: String,
    runner: Box<dyn PackRunner>,
}

impl LocalDepthBackend {
    pub fn new(config: LocalVisionConfig) -> Self {
        Self::with_runner(config, Box::new(ProcessPackRunner))
    }

    pub fn with_runner(config: LocalVisionConfig, runner: Box<dyn PackRunner>) -> Self {
        let model_name = model_file_name(&config.model);
        Self {
            config,
            model_name,
            runner,
        }
    }

    pub fn availability(config: &LocalVisionConfig) -> Availability {
        probe_files("local-depth", &config.program, &config.model)
    }
}

impl Adapter for LocalDepthBackend {
    type Kind = InferenceKind;
    type Caps = InferenceCaps;

    fn kind(&self) -> InferenceKind {
        InferenceKind::LocalPack
    }

    fn capabilities(&self) -> InferenceCaps {
        InferenceCaps::of(&[Task::EstimateDepth])
    }
}

impl LocalTaskAdapter for LocalDepthBackend {
    fn task(&self) -> Task {
        Task::EstimateDepth
    }

    fn backend_id(&self) -> &str {
        "local-pack/depth"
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
        let InferenceRequest::EstimateDepth {
            image, depth_kind, ..
        } = request
        else {
            return Err(InferenceError::Unsupported(request.task().name().into()));
        };
        let kind_arg = match depth_kind {
            DepthKind::Relative => "relative",
            DepthKind::Metric => "metric",
        };
        let (depth_png, unit_from_meta) = run_vision_pack(
            &self.config,
            &*self.runner,
            VisionRun {
                label: "local-depth",
                prefix: "depth",
                image,
                extra_args: &["--depth-kind", kind_arg],
            },
            cancel,
        )?;
        let (width_px, height_px) = validate_png_container(&depth_png)
            .map_err(|m| InferenceError::Protocol(format!("depth output PNG: {m}")))?;
        let unit = match unit_from_meta {
            Some(unit) => unit,
            None => match depth_kind {
                DepthKind::Relative => DepthUnit::Relative,
                DepthKind::Metric => match self.config.metric_bounds {
                    Some((min_meters, max_meters)) => DepthUnit::Metric {
                        min_meters,
                        max_meters,
                    },
                    None => {
                        return Err(InferenceError::Protocol(
                            "metric depth metadata missing".into(),
                        ));
                    }
                },
            },
        };
        unit.validate()?;
        if unit.kind() != *depth_kind {
            return Err(InferenceError::Protocol(match depth_kind {
                DepthKind::Relative => "relative depth must not carry metric bounds".into(),
                DepthKind::Metric => "metric depth request received non-metric output".into(),
            }));
        }
        Ok(Output::EstimateDepth {
            depth_png,
            unit,
            width_px,
            height_px,
        })
    }
}

impl InferenceBackend for LocalDepthBackend {
    fn estimate_usd(&self, _request: &InferenceRequest) -> Option<f64> {
        Some(0.0)
    }

    fn run(
        &mut self,
        request: &InferenceRequest,
        cancel: &dyn Fn() -> bool,
    ) -> Result<InferenceResponse, InferenceError> {
        require_task(self.capabilities(), request)?;
        let output = LocalTaskAdapter::run(self, request, cancel)?;
        Ok(InferenceResponse {
            output,
            provenance: Provenance {
                backend: "local-pack/depth".into(),
                model: self.model_name.clone(),
                provider: None,
                cost_estimate_usd: 0.0,
                fallback_from: None,
            },
        })
    }
}

struct VisionRun<'a> {
    label: &'a str,
    prefix: &'a str,
    image: &'a [u8],
    extra_args: &'a [&'a str],
}

fn run_vision_pack(
    config: &LocalVisionConfig,
    runner: &dyn PackRunner,
    run: VisionRun<'_>,
    cancel: &dyn Fn() -> bool,
) -> Result<(Vec<u8>, Option<DepthUnit>), InferenceError> {
    validate_png_container(run.image)
        .map_err(|m| InferenceError::InvalidInput(format!("input PNG: {m}")))?;
    if cancel() {
        return Err(InferenceError::Cancelled);
    }
    require_files(run.label, &config.program, &config.model)?;
    let scratch = ScratchDir::create(&config.work_dir, run.prefix)?;
    run_vision_in_dir(
        scratch.path(),
        config,
        runner,
        run.label,
        run.image,
        run.extra_args,
        cancel,
    )
}

fn run_vision_in_dir(
    dir: &Path,
    config: &LocalVisionConfig,
    runner: &dyn PackRunner,
    label: &str,
    image: &[u8],
    extra_args: &[&str],
    cancel: &dyn Fn() -> bool,
) -> Result<(Vec<u8>, Option<DepthUnit>), InferenceError> {
    let in_png = dir.join("in.png");
    let out_png = dir.join("out.png");
    std::fs::write(&in_png, image)
        .map_err(|e| InferenceError::Unavailable(format!("write png: {e}")))?;
    let mut args: Vec<OsString> = vec![
        "-m".into(),
        config.model.as_os_str().to_os_string(),
        "-i".into(),
        in_png.as_os_str().to_os_string(),
        "-o".into(),
        out_png.as_os_str().to_os_string(),
    ];
    for a in extra_args {
        args.push((*a).into());
    }
    let spec = PackExecSpec {
        label: label.into(),
        program: config.program.clone(),
        model: config.model.clone(),
        args,
        timeout: config.timeout,
    };
    runner.run_in(dir, &spec, cancel)?;
    let bytes = std::fs::read(&out_png)
        .map_err(|e| InferenceError::Protocol(format!("{label} out.png missing: {e}")))?;
    let meta_path = dir.join("meta.json");
    let meta = if meta_path.is_file() {
        let raw = std::fs::read_to_string(&meta_path)
            .map_err(|e| InferenceError::Protocol(format!("{label} meta.json unreadable: {e}")))?;
        let unit: DepthUnit = serde_json::from_str(&raw)
            .map_err(|e| InferenceError::Protocol(format!("{label} meta.json invalid: {e}")))?;
        Some(unit)
    } else {
        None
    };
    Ok((bytes, meta))
}

fn available_local_packs(config: &LocalPackConfig) -> LocalPackConfig {
    LocalPackConfig {
        whisper: config
            .whisper
            .as_ref()
            .filter(|w| WhisperCliBackend::availability(w) == Availability::Available)
            .cloned(),
        segment: config
            .segment
            .as_ref()
            .filter(|s| LocalSegmentBackend::availability(s) == Availability::Available)
            .cloned(),
        depth: config
            .depth
            .as_ref()
            .filter(|d| LocalDepthBackend::availability(d) == Availability::Available)
            .cloned(),
    }
}

fn configured_tasks(config: &LocalPackConfig) -> Vec<Task> {
    let mut tasks = Vec::new();
    if config.whisper.is_some() {
        tasks.push(Task::Transcribe);
    }
    if config.segment.is_some() {
        tasks.push(Task::SegmentSubject);
    }
    if config.depth.is_some() {
        tasks.push(Task::EstimateDepth);
    }
    tasks
}

pub fn probe_local_pack(config: &LocalPackConfig) -> Availability {
    let mut any = false;
    let mut any_available = false;
    let mut missing = Vec::new();
    let mut check = |avail: Availability| {
        any = true;
        match avail {
            Availability::Available => any_available = true,
            Availability::Missing(r) => missing.push(r),
        }
    };
    if let Some(w) = &config.whisper {
        check(WhisperCliBackend::availability(w));
    }
    if let Some(s) = &config.segment {
        check(LocalSegmentBackend::availability(s));
    }
    if let Some(d) = &config.depth {
        check(LocalDepthBackend::availability(d));
    }
    if !any {
        Availability::Missing("no local packs configured".into())
    } else if any_available {
        Availability::Available
    } else {
        Availability::Missing(missing.join("; "))
    }
}

pub fn probe_all_local_packs(config: &LocalPackConfig) -> Availability {
    let mut any = false;
    let mut missing = Vec::new();
    let mut check = |avail: Availability| {
        any = true;
        if let Availability::Missing(r) = avail {
            missing.push(r);
        }
    };
    if let Some(w) = &config.whisper {
        check(WhisperCliBackend::availability(w));
    }
    if let Some(s) = &config.segment {
        check(LocalSegmentBackend::availability(s));
    }
    if let Some(d) = &config.depth {
        check(LocalDepthBackend::availability(d));
    }
    if !any {
        Availability::Missing("no local packs configured".into())
    } else if missing.is_empty() {
        Availability::Available
    } else {
        Availability::Missing(missing.join("; "))
    }
}

pub fn build_local_pack(config: &LocalPackConfig) -> Result<LocalPackBackend, InferenceError> {
    if configured_tasks(config).is_empty() {
        return Err(InferenceError::InvalidInput(
            "no local packs configured".into(),
        ));
    }
    let mut adapters: Vec<Box<dyn LocalTaskAdapter>> = Vec::new();
    if let Some(w) = &config.whisper {
        adapters.push(Box::new(WhisperCliBackend::new(w.clone())));
    }
    if let Some(s) = &config.segment {
        adapters.push(Box::new(LocalSegmentBackend::new(s.clone())));
    }
    if let Some(d) = &config.depth {
        adapters.push(Box::new(LocalDepthBackend::new(d.clone())));
    }
    LocalPackBackend::new(adapters)
}

pub fn register_local_packs(reg: &mut InferenceRegistry, config: LocalPackConfig) {
    let avail = available_local_packs(&config);
    let active = if configured_tasks(&avail).is_empty() {
        config
    } else {
        avail
    };
    let caps = InferenceCaps::of(&configured_tasks(&active));
    let probe_cfg = active.clone();
    register_local_pack(
        reg,
        caps,
        Role::Fallback,
        move || probe_all_local_packs(&probe_cfg),
        move |_settings| build_local_pack(&active),
    );
}
