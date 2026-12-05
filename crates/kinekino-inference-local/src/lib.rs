//! Local-pack adapters: whisper.cpp CLI (`whisper-cli -oj`) and local segmentation/depth
//! contracts behind `InferenceBackend` + `LocalPackBackend`.
//!
//! What deterministic fixtures prove: adapter identity, capability/registry selection, pre-call
//! WAV/PNG/model/binary admission (0 invocations), post-call protocol checks (0 ledger entries),
//! `$0.0` ledger accounting, `LocalPack` consent exemption, RAII scratch cleanup & recovery.
//!
//! What deterministic fixtures CANNOT prove: real binary CLI compatibility, real model weights
//! latency/VRAM/WER/mask IoU/depth accuracy, or human visual quality acceptance (`Unreviewed`
//! preserved; live benchmarks gated behind owner approval in `measurement_prep::start_measurement`).
mod measurement_prep;
mod pack_process;
pub mod port;
mod vision;
mod whisper;

pub use measurement_prep::{
    FIXTURE_DURATION_SECS, FIXTURE_SAMPLE_RATE, MeasuredValue, MeasurementItem, MeasurementRecord,
    MeasurementStatus, PROCEDURE_STEPS, PrepReport, WavInfo, assess_prep, blank_record,
    format_fixture_wav, inspect_wav, required_measurement_items, start_measurement,
};
pub use pack_process::ProcessPackRunner;
pub use port::{PackExecSpec, PackRunner};
pub use vision::{
    LocalDepthBackend, LocalPackConfig, LocalSegmentBackend, LocalVisionConfig, build_local_pack,
    probe_all_local_packs, probe_local_pack, register_local_packs,
};
pub use whisper::{
    LOCAL_CAPS, WhisperCliBackend, WhisperConfig, parse_whisper_json, register_whisper_cli,
};
