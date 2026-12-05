//! `Embed` executor contract tests: deterministic `MockBackend` normalization (`||v||_2 == 1.0`),
//! protocol rejection of invalid vectors without charging `CostGuard`, and pre-call gates.

use kinekino_core::port::Adapter;
use kinekino_inference::executor::{AiJob, EmbedError, embed};
use kinekino_inference::mock::MockBackend;
use kinekino_inference::port::Output;
use kinekino_inference::settings::Budget;
use kinekino_inference::{
    Consent, ConsentScope, CostGuard, InferenceBackend, InferenceCaps, InferenceError,
    InferenceKind, InferenceRequest, InferenceResponse, Task,
};
use std::cell::Cell;
use std::rc::Rc;

const MODEL: &str = "mock/embed";

struct Recording {
    inner: MockBackend,
    kind: InferenceKind,
    estimate: Option<f64>,
    cost: f64,
    fail_with: Option<InferenceError>,
    override_output: Option<Output>,
    calls: Rc<Cell<usize>>,
    seen: Vec<InferenceRequest>,
}

impl Recording {
    fn new(inner: MockBackend) -> Self {
        Self {
            inner,
            kind: InferenceKind::Mock,
            estimate: Some(0.01),
            cost: 0.01,
            fail_with: None,
            override_output: None,
            calls: Rc::new(Cell::new(0)),
            seen: Vec::new(),
        }
    }
}

impl Adapter for Recording {
    type Kind = InferenceKind;
    type Caps = InferenceCaps;

    fn kind(&self) -> InferenceKind {
        self.kind
    }

    fn capabilities(&self) -> InferenceCaps {
        self.inner.capabilities()
    }
}

impl InferenceBackend for Recording {
    fn estimate_usd(&self, _request: &InferenceRequest) -> Option<f64> {
        self.estimate
    }

    fn run(
        &mut self,
        request: &InferenceRequest,
        cancel: &dyn Fn() -> bool,
    ) -> Result<InferenceResponse, InferenceError> {
        self.calls.set(self.calls.get() + 1);
        self.seen.push(request.clone());
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        let mut response = self.inner.run(request, cancel)?;
        if let Some(output) = self.override_output.take() {
            response.output = output;
        }
        response.provenance.cost_estimate_usd = self.cost;
        Ok(response)
    }
}

fn job(model: &'static str, confirmed: bool) -> AiJob<'static> {
    AiJob {
        project: "p",
        job: "j",
        month: "2026-12",
        model,
        confirmed,
    }
}

fn granted() -> Consent {
    let mut c = Consent::default();
    c.grant(ConsentScope::Project, "p", "j");
    c
}

fn ledger_len(guard: &CostGuard) -> usize {
    guard.to_jsonl().lines().count()
}

fn l2_norm(v: &[f32]) -> f64 {
    v.iter()
        .map(|&x| f64::from(x) * f64::from(x))
        .sum::<f64>()
        .sqrt()
}

#[test]
fn mock_embed_normalizes_vector_and_records_provenance_and_spend() {
    assert!(InferenceCaps::all().contains(Task::Embed));
    assert_eq!(Task::Embed.name(), "embed");

    let mut backend = Recording::new(MockBackend::default());
    let mut guard = CostGuard::new(Budget::default());
    let outcome = embed(
        &mut backend,
        &mut guard,
        &granted(),
        &job(MODEL, true),
        "hello world",
        &|| false,
    )
    .expect("mock embed succeeds");

    let expected_raw_norm = (0.25_f64 * 0.25 + 0.5 * 0.5 + 0.25 * 0.25).sqrt();
    assert!((outcome.raw_norm - expected_raw_norm).abs() < 1e-9);
    assert_eq!(outcome.vector.len(), 3);
    assert!((l2_norm(&outcome.vector) - 1.0).abs() < 1e-5);
    assert!((outcome.vector[0] - (0.25 / expected_raw_norm) as f32).abs() < 1e-6);
    assert!((outcome.vector[1] - (0.5 / expected_raw_norm) as f32).abs() < 1e-6);
    assert!((outcome.vector[2] - (0.25 / expected_raw_norm) as f32).abs() < 1e-6);
    assert_eq!(outcome.spend.provenance.len(), 1);
    assert!((outcome.spend.cost_usd - 0.01).abs() < 1e-9);
    assert_eq!(backend.calls.get(), 1);
    assert_eq!(ledger_len(&guard), 1);
    assert_eq!(
        backend.seen,
        vec![InferenceRequest::Embed {
            model: MODEL.into(),
            text: "hello world".into(),
        }]
    );

    let mut unit_backend = Recording::new(MockBackend::default());
    unit_backend.override_output = Some(Output::Embed {
        vector: vec![0.6, 0.8],
    });
    let mut unit_guard = CostGuard::new(Budget::default());
    let unit = embed(
        &mut unit_backend,
        &mut unit_guard,
        &granted(),
        &job(MODEL, true),
        "unit",
        &|| false,
    )
    .unwrap();
    assert!((unit.raw_norm - 1.0).abs() < 1e-6);
    assert!((unit.vector[0] - 0.6).abs() < 1e-6);
    assert!((unit.vector[1] - 0.8).abs() < 1e-6);

    // f64 norm computation avoids spurious f32 overflow on large finite components.
    let mut large_backend = Recording::new(MockBackend::default());
    large_backend.override_output = Some(Output::Embed {
        vector: vec![f32::MAX, f32::MAX],
    });
    let mut large_guard = CostGuard::new(Budget::default());
    let large = embed(
        &mut large_backend,
        &mut large_guard,
        &granted(),
        &job(MODEL, true),
        "large",
        &|| false,
    )
    .unwrap();
    assert!((l2_norm(&large.vector) - 1.0).abs() < 1e-5);
}

#[test]
fn invalid_vectors_fail_protocol_without_charging_ledger() {
    let invalid_outputs = [
        Output::Embed { vector: vec![] },
        Output::Embed {
            vector: vec![0.0, 0.0, 0.0],
        },
        Output::Embed {
            vector: vec![-0.0, 0.0],
        },
        Output::Embed {
            vector: vec![f32::NAN, 1.0],
        },
        Output::Embed {
            vector: vec![f32::INFINITY, 1.0],
        },
        Output::Embed {
            vector: vec![f32::NEG_INFINITY, 1.0],
        },
        Output::Generate {
            text: "wrong".into(),
        },
    ];
    for output in invalid_outputs {
        let mut backend = Recording::new(MockBackend::default());
        backend.override_output = Some(output);
        let mut guard = CostGuard::new(Budget::default());
        let err = embed(
            &mut backend,
            &mut guard,
            &granted(),
            &job(MODEL, true),
            "sample",
            &|| false,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            EmbedError::Failed(InferenceError::Protocol(_))
        ));
        assert_eq!(backend.calls.get(), 1);
        assert_eq!(ledger_len(&guard), 0);
    }
}

#[test]
fn pre_call_gates_make_zero_calls() {
    for empty_model in ["", "   "] {
        let mut b = Recording::new(MockBackend::default());
        let mut g = CostGuard::new(Budget::default());
        let err = embed(
            &mut b,
            &mut g,
            &granted(),
            &job(empty_model, true),
            "hello",
            &|| false,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            EmbedError::Failed(InferenceError::Unsupported(_))
        ));
        assert_eq!(b.calls.get(), 0);
        assert_eq!(ledger_len(&g), 0);
    }

    let mut no_cap = Recording::new(MockBackend::with_caps(InferenceCaps::of(&[
        Task::Transcribe,
    ])));
    let mut g = CostGuard::new(Budget::default());
    let err = embed(
        &mut no_cap,
        &mut g,
        &granted(),
        &job(MODEL, true),
        "hello",
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        EmbedError::Failed(InferenceError::Unsupported(_))
    ));
    assert_eq!(no_cap.calls.get(), 0);
    assert_eq!(ledger_len(&g), 0);

    for empty_text in ["", " \n\t "] {
        let mut b = Recording::new(MockBackend::default());
        let mut g = CostGuard::new(Budget::default());
        let err = embed(
            &mut b,
            &mut g,
            &granted(),
            &job(MODEL, true),
            empty_text,
            &|| false,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            EmbedError::Failed(InferenceError::InvalidInput(_))
        ));
        assert_eq!(b.calls.get(), 0);
        assert_eq!(ledger_len(&g), 0);
    }

    for kind in [InferenceKind::Mock, InferenceKind::HfCloud] {
        let mut b = Recording::new(MockBackend::default());
        b.kind = kind;
        let mut g = CostGuard::new(Budget::default());
        let err = embed(
            &mut b,
            &mut g,
            &Consent::default(),
            &job(MODEL, true),
            "hello",
            &|| false,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            EmbedError::Failed(InferenceError::ConsentRequired(_))
        ));
        assert_eq!(b.calls.get(), 0);
        assert_eq!(ledger_len(&g), 0);
    }

    let mut local = Recording::new(MockBackend::default());
    local.kind = InferenceKind::LocalPack;
    local.cost = 0.0;
    local.estimate = Some(0.0);
    let mut g = CostGuard::new(Budget::default());
    assert!(
        embed(
            &mut local,
            &mut g,
            &Consent::default(),
            &job(MODEL, false),
            "local text",
            &|| false,
        )
        .is_ok()
    );
    assert_eq!(local.calls.get(), 1);

    let mut cancelled = Recording::new(MockBackend::default());
    let mut g = CostGuard::new(Budget::default());
    let err = embed(
        &mut cancelled,
        &mut g,
        &granted(),
        &job(MODEL, true),
        "hello",
        &|| true,
    )
    .unwrap_err();
    assert_eq!(err, EmbedError::Failed(InferenceError::Cancelled));
    assert_eq!(cancelled.calls.get(), 0);
    assert_eq!(ledger_len(&g), 0);

    let mut unknown_cost = Recording::new(MockBackend::default());
    unknown_cost.estimate = None;
    let mut g = CostGuard::new(Budget::default());
    let err = embed(
        &mut unknown_cost,
        &mut g,
        &granted(),
        &job(MODEL, false),
        "hello",
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(err, EmbedError::NeedsConfirm { .. }));
    assert_eq!(unknown_cost.calls.get(), 0);
    assert_eq!(ledger_len(&g), 0);

    let mut over_cap = Recording::new(MockBackend::default());
    over_cap.estimate = Some(100.0);
    let mut g = CostGuard::new(Budget {
        monthly_usd: 1.0,
        ..Budget::default()
    });
    let err = embed(
        &mut over_cap,
        &mut g,
        &granted(),
        &job(MODEL, true),
        "hello",
        &|| false,
    )
    .unwrap_err();
    assert!(matches!(err, EmbedError::Failed(InferenceError::Budget(_))));
    assert_eq!(over_cap.calls.get(), 0);
    assert_eq!(ledger_len(&g), 0);
}

#[test]
fn backend_errors_propagate_uncharged() {
    for failure in [
        InferenceError::Unavailable("down".into()),
        InferenceError::RateLimited("429".into()),
        InferenceError::Timeout("slow".into()),
        InferenceError::Auth("401".into()),
        InferenceError::Budget("402".into()),
        InferenceError::Cancelled,
        InferenceError::InvalidInput("bad".into()),
    ] {
        let mut b = Recording::new(MockBackend::default());
        b.fail_with = Some(failure.clone());
        let mut g = CostGuard::new(Budget::default());
        let err = embed(
            &mut b,
            &mut g,
            &granted(),
            &job(MODEL, true),
            "hello",
            &|| false,
        )
        .unwrap_err();
        assert_eq!(err, EmbedError::Failed(failure));
        assert_eq!(b.calls.get(), 1);
        assert_eq!(ledger_len(&g), 0);
    }
}
