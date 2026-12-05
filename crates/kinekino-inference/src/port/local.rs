//! Composite local-pack adapter interface (`LocalTaskAdapter` + `LocalPackBackend`).
//! Allows multiple task-specific local adapters (ASR, segmentation, depth, embed) to compose
//! under a single `InferenceKind::LocalPack` registration in [`crate::registry::InferenceRegistry`].

use crate::port::{
    InferenceBackend, InferenceCaps, InferenceError, InferenceKind, InferenceRequest,
    InferenceResponse, Output, Provenance, Task,
};
use kinekino_core::port::Adapter;
use kinekino_core::port::registry::Availability;

/// Task-specific local pack adapter composed into [`LocalPackBackend`].
pub trait LocalTaskAdapter {
    fn task(&self) -> Task;
    fn backend_id(&self) -> &str;
    fn model_name(&self) -> &str;
    fn availability(&self) -> Availability;
    fn run(
        &mut self,
        request: &InferenceRequest,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Output, InferenceError>;
}

/// Composes one [`LocalTaskAdapter`] per [`Task`] under `InferenceKind::LocalPack`.
pub struct LocalPackBackend {
    adapters: Vec<Box<dyn LocalTaskAdapter>>,
    caps: InferenceCaps,
}

impl LocalPackBackend {
    pub fn new(adapters: Vec<Box<dyn LocalTaskAdapter>>) -> Result<Self, InferenceError> {
        let mut tasks = Vec::with_capacity(adapters.len());
        for adapter in &adapters {
            let task = adapter.task();
            if tasks.contains(&task) {
                return Err(InferenceError::InvalidInput(format!(
                    "duplicate local adapter for task {}",
                    task.name()
                )));
            }
            tasks.push(task);
        }
        Ok(Self {
            adapters,
            caps: InferenceCaps::of(&tasks),
        })
    }

    pub fn availability(&self) -> Availability {
        if self.adapters.is_empty() {
            return Availability::Missing("no local adapters configured".into());
        }
        let missing: Vec<String> = self
            .adapters
            .iter()
            .filter_map(|a| match a.availability() {
                Availability::Available => None,
                Availability::Missing(reason) => Some(reason),
            })
            .collect();
        if missing.is_empty() {
            Availability::Available
        } else {
            Availability::Missing(missing.join("; "))
        }
    }
}

impl Adapter for LocalPackBackend {
    type Kind = InferenceKind;
    type Caps = InferenceCaps;

    fn kind(&self) -> InferenceKind {
        InferenceKind::LocalPack
    }

    fn capabilities(&self) -> InferenceCaps {
        self.caps
    }
}

impl InferenceBackend for LocalPackBackend {
    fn estimate_usd(&self, _request: &InferenceRequest) -> Option<f64> {
        Some(0.0)
    }

    fn run(
        &mut self,
        request: &InferenceRequest,
        cancel: &dyn Fn() -> bool,
    ) -> Result<InferenceResponse, InferenceError> {
        crate::port::require_task(self.caps, request)?;
        if cancel() {
            return Err(InferenceError::Cancelled);
        }
        let task = request.task();
        let adapter = self
            .adapters
            .iter_mut()
            .find(|a| a.task() == task)
            .ok_or_else(|| InferenceError::Unsupported(task.name().into()))?;
        if let Availability::Missing(reason) = adapter.availability() {
            return Err(InferenceError::Unavailable(reason));
        }
        let output = adapter.run(request, cancel)?;
        if output.task() != task {
            return Err(InferenceError::Protocol(format!(
                "expected {} output, got {}",
                task.name(),
                output.task().name()
            )));
        }
        Ok(InferenceResponse {
            output,
            provenance: Provenance {
                backend: adapter.backend_id().into(),
                model: adapter.model_name().into(),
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
    use crate::port::DepthUnit;
    use crate::registry::{inference_registry, register_local_pack};
    use kinekino_core::port::registry::{Policy, Role};
    use kinekino_core::port::{OsId, TargetPlatform, contract};

    struct StubTaskAdapter {
        task: Task,
        id: &'static str,
        model: &'static str,
        available: Availability,
        wrong_output: bool,
    }

    impl LocalTaskAdapter for StubTaskAdapter {
        fn task(&self) -> Task {
            self.task
        }
        fn backend_id(&self) -> &str {
            self.id
        }
        fn model_name(&self) -> &str {
            self.model
        }
        fn availability(&self) -> Availability {
            self.available.clone()
        }
        fn run(
            &mut self,
            _request: &InferenceRequest,
            cancel: &dyn Fn() -> bool,
        ) -> Result<Output, InferenceError> {
            if cancel() {
                return Err(InferenceError::Cancelled);
            }
            if self.wrong_output {
                return Ok(Output::Generate {
                    text: "wrong".into(),
                });
            }
            Ok(match self.task {
                Task::SegmentSubject => Output::SegmentSubject {
                    mask_png: vec![1, 2],
                },
                Task::EstimateDepth => Output::EstimateDepth {
                    depth_png: vec![3, 4],
                    unit: DepthUnit::Relative,
                    width_px: 2,
                    height_px: 2,
                },
                _ => Output::Embed {
                    vector: vec![0.6, 0.8],
                },
            })
        }
    }

    #[test]
    fn local_pack_backend_composes_tasks_and_enforces_contracts() {
        let duplicate = LocalPackBackend::new(vec![
            Box::new(StubTaskAdapter {
                task: Task::SegmentSubject,
                id: "local-pack/a",
                model: "a.bin",
                available: Availability::Available,
                wrong_output: false,
            }),
            Box::new(StubTaskAdapter {
                task: Task::SegmentSubject,
                id: "local-pack/b",
                model: "b.bin",
                available: Availability::Available,
                wrong_output: false,
            }),
        ]);
        assert!(matches!(duplicate, Err(InferenceError::InvalidInput(_))));

        let mut backend = LocalPackBackend::new(vec![
            Box::new(StubTaskAdapter {
                task: Task::SegmentSubject,
                id: "local-pack/segment",
                model: "seg.onnx",
                available: Availability::Available,
                wrong_output: false,
            }),
            Box::new(StubTaskAdapter {
                task: Task::EstimateDepth,
                id: "local-pack/depth",
                model: "depth.onnx",
                available: Availability::Available,
                wrong_output: false,
            }),
        ])
        .unwrap();

        contract::check_identity(&backend, InferenceCaps::all());
        assert_eq!(backend.kind(), InferenceKind::LocalPack);
        assert_eq!(backend.availability(), Availability::Available);
        assert_eq!(
            backend.estimate_usd(&InferenceRequest::Embed {
                model: "m".into(),
                text: "t".into()
            }),
            Some(0.0)
        );
        contract::check_unsupported(
            "embed",
            backend.run(
                &InferenceRequest::Embed {
                    model: "m".into(),
                    text: "t".into(),
                },
                &|| false,
            ),
        );

        let seg_req = InferenceRequest::SegmentSubject {
            model: "seg".into(),
            image: vec![1],
        };
        assert_eq!(
            backend.run(&seg_req, &|| true),
            Err(InferenceError::Cancelled)
        );
        let resp = backend.run(&seg_req, &|| false).unwrap();
        assert_eq!(resp.provenance.backend, "local-pack/segment");
        assert_eq!(resp.provenance.model, "seg.onnx");
        assert_eq!(resp.provenance.cost_estimate_usd, 0.0);
        assert_eq!(resp.output.task(), Task::SegmentSubject);

        let mut missing = LocalPackBackend::new(vec![Box::new(StubTaskAdapter {
            task: Task::SegmentSubject,
            id: "local-pack/segment",
            model: "seg.onnx",
            available: Availability::Missing("model missing".into()),
            wrong_output: false,
        })])
        .unwrap();
        assert!(matches!(
            missing.availability(),
            Availability::Missing(m) if m.contains("model missing")
        ));
        assert!(matches!(
            missing.run(&seg_req, &|| false),
            Err(InferenceError::Unavailable(m)) if m.contains("model missing")
        ));

        let mut wrong = LocalPackBackend::new(vec![Box::new(StubTaskAdapter {
            task: Task::SegmentSubject,
            id: "local-pack/segment",
            model: "seg.onnx",
            available: Availability::Available,
            wrong_output: true,
        })])
        .unwrap();
        assert!(matches!(
            wrong.run(&seg_req, &|| false),
            Err(InferenceError::Protocol(_))
        ));

        let mut reg = inference_registry();
        let caps = InferenceCaps::of(&[Task::SegmentSubject, Task::EstimateDepth]);
        register_local_pack(
            &mut reg,
            caps,
            Role::Fallback,
            || Availability::Available,
            move |_cfg| {
                LocalPackBackend::new(vec![Box::new(StubTaskAdapter {
                    task: Task::SegmentSubject,
                    id: "local-pack/segment",
                    model: "seg.onnx",
                    available: Availability::Available,
                    wrong_output: false,
                })])
            },
        );
        let d = reg.explain(
            TargetPlatform {
                os: OsId::Linux,
                display: None,
            },
            caps,
            Policy::Only(InferenceKind::LocalPack),
        );
        assert_eq!(d.selected.map(|s| s.kind), Some(InferenceKind::LocalPack));
    }
}
