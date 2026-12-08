use super::*;
use std::cell::RefCell;

#[test]
fn range_losses_need_explicit_approval_and_empty_range_never_publishes() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let executor = fixture.executor();
    let mut payload = fixture.payload();
    payload["range"]["in_us"] = serde_json::json!("1500001");
    let prepared = executor
        .prepare("subtitles.export_range", payload.clone(), None, &store)
        .unwrap();
    let error = executor
        .execute(&prepared, &store, &Control::live())
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::NeedsInput);
    assert!(
        error.details["losses"]
            .as_array()
            .is_some_and(|items| !items.is_empty())
    );
    assert!(!fixture.0.join("out.vtt").exists());
    payload["allow_loss"] = serde_json::json!(true);
    let prepared = executor
        .prepare("subtitles.export_range", payload, None, &store)
        .unwrap();
    executor
        .execute(&prepared, &store, &Control::live())
        .unwrap();
    let empty = Fixture::new();
    let store = empty.store();
    let mut payload = empty.payload();
    payload["range"] = serde_json::json!({"in_us":"9000000","out_us":"10000000"});
    let prepared = executor
        .prepare("subtitles.export_range", payload, None, &store)
        .unwrap();
    assert_eq!(
        executor
            .execute(&prepared, &store, &Control::live())
            .unwrap_err()
            .code,
        ErrorCode::InvalidArgument
    );
    assert!(!empty.0.join("out.vtt").exists());
}

#[test]
fn publication_cancel_cas_preserves_existing_coordinator_winner_for_range_jobs() {
    use crate::application::request_cancel;
    use crate::domain::CancelDisposition;
    use std::sync::{Mutex, mpsc};
    struct Paused {
        inner: SubtitleJobExecutor,
        arrived: mpsc::Sender<()>,
        release: Mutex<mpsc::Receiver<()>>,
        after: bool,
    }
    struct Gate<'a> {
        inner: &'a dyn ExecutionControl,
        owner: &'a Paused,
    }
    impl ExecutionControl for Gate<'_> {
        fn cancellation_requested(&self) -> bool {
            self.inner.cancellation_requested()
        }
        fn deadline(&self) -> Instant {
            self.inner.deadline()
        }
        fn begin_verification(&self) -> Result<(), ApiError> {
            self.inner.begin_verification()
        }
        fn reserve_publication(&self) -> Result<(), ApiError> {
            if self.owner.after {
                self.inner.reserve_publication()?;
            }
            self.owner
                .arrived
                .send(())
                .map_err(|_| ApiError::new(ErrorCode::Internal, "fixture observer gone"))?;
            self.owner
                .release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(15))
                .map_err(|_| ApiError::new(ErrorCode::Timeout, "fixture release watchdog"))?;
            if !self.owner.after {
                self.inner.reserve_publication()?;
            }
            Ok(())
        }
    }
    impl JobExecutor for Paused {
        fn supports(&self, operation: &str) -> bool {
            self.inner.supports(operation)
        }
        fn prepare(
            &self,
            operation: &str,
            payload: Value,
            expected: Option<&str>,
            blobs: &dyn SourceBlobStore,
        ) -> Result<PreparedJobInput, ApiError> {
            self.inner.prepare(operation, payload, expected, blobs)
        }
        fn execute(
            &self,
            input: &PreparedJobInput,
            blobs: &dyn SourceBlobStore,
            control: &dyn ExecutionControl,
        ) -> Result<VerifiedJobOutput, ApiError> {
            self.inner.execute(
                input,
                blobs,
                &Gate {
                    inner: control,
                    owner: self,
                },
            )
        }
    }
    for after in [false, true] {
        let fixture = Fixture::new();
        let store = Arc::new(fixture.store());
        let executor = fixture.executor();
        let input = executor
            .prepare(
                "subtitles.export_range",
                fixture.payload(),
                None,
                store.as_ref(),
            )
            .unwrap();
        let id: JobId = format!("job-{:032x}", 1).try_into().unwrap();
        let job = JobRecord::queued(id.clone(), input).unwrap();
        store.admit(&job).unwrap();
        let (arrived, wait) = mpsc::channel();
        let (release, proceed) = mpsc::channel();
        let target = store.clone();
        let worker = std::thread::spawn(move || {
            run_queued(
                target.as_ref(),
                &Paused {
                    inner: executor,
                    arrived,
                    release: Mutex::new(proceed),
                    after,
                },
                target.as_ref(),
                &id,
                1,
            )
        });
        if let Err(error) = wait.recv_timeout(Duration::from_secs(15)) {
            drop(release);
            let result = worker.join();
            panic!("publication boundary missing: {error}; worker={result:?}");
        }
        let (_, disposition) = request_cancel(store.as_ref(), &job.job_id, 1).unwrap();
        assert_eq!(
            disposition,
            if after {
                CancelDisposition::PublicationInProgress
            } else {
                CancelDisposition::Requested
            }
        );
        release.send(()).unwrap();
        let result = worker.join().unwrap().unwrap();
        assert_eq!(
            result.state,
            if after {
                JobState::Completed
            } else {
                JobState::Cancelled
            }
        );
        assert_eq!(fixture.0.join("out.vtt").exists(), after);
    }
}

#[test]
fn capability_and_idempotency_are_operation_specific_without_duplicate_publication() {
    use crate::{
        application::{GetJob, JobIdentitySource, SubmitJob},
        infrastructure::WorkerHost,
    };
    struct Ids(std::sync::atomic::AtomicU64);
    impl JobIdentitySource for Ids {
        fn next(&self) -> Result<JobId, ApiError> {
            Ok(
                format!("job-{:032x}", self.0.fetch_add(1, Ordering::SeqCst))
                    .try_into()
                    .unwrap(),
            )
        }
    }
    let fixture = Fixture::new();
    let store = Arc::new(fixture.store());
    let host = WorkerHost::start(
        store.clone(),
        Arc::new(fixture.executor()),
        store.clone(),
        Arc::new(Ids(std::sync::atomic::AtomicU64::new(1))),
    )
    .unwrap();
    let client = host.client();
    assert_eq!(
        client.capability().operations,
        vec![
            "subtitles.convert",
            "subtitles.export_range",
            "subtitles.from_transcript"
        ]
    );
    let mut convert = fixture.payload();
    convert.as_object_mut().unwrap().remove("range");
    let submit = |operation: &str, parameters: Value| SubmitJob {
        operation: operation.into(),
        parameters,
        expected_source_sha256: None,
        execution_timeout_ms: DecimalU64(30000),
    };
    let first = client
        .submit(submit("subtitles.convert", convert.clone()), "shared-key")
        .unwrap();
    let duplicate = client
        .submit(submit("subtitles.convert", convert), "shared-key")
        .unwrap();
    assert!(!duplicate.created);
    assert_eq!(first.job.job_id, duplicate.job.job_id);
    assert_eq!(
        client
            .submit(
                submit("subtitles.export_range", fixture.payload()),
                "shared-key"
            )
            .unwrap_err()
            .code,
        ErrorCode::RevisionConflict
    );
    let mut range = fixture.payload();
    range["output_path"] = serde_json::json!(fixture.0.join("range-output.vtt"));
    let first = client
        .submit(submit("subtitles.export_range", range.clone()), "range-key")
        .unwrap();
    let same = client
        .submit(submit("subtitles.export_range", range.clone()), "range-key")
        .unwrap();
    assert!(!same.created);
    assert_eq!(same.job.job_id, first.job.job_id);
    range["range"]["out_us"] = serde_json::json!("3600000");
    assert_eq!(
        client
            .submit(submit("subtitles.export_range", range), "range-key")
            .unwrap_err()
            .code,
        ErrorCode::RevisionConflict
    );
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let job = client
            .get(GetJob {
                job_id: first.job.job_id.clone(),
            })
            .unwrap();
        if job.state == JobState::Completed {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "range job did not complete: {:?}",
            job.state
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    host.shutdown().unwrap();
    let events = store.read_events(0, 200).unwrap().events;
    assert_eq!(
        events
            .iter()
            .filter(|event| event.job.state == JobState::Queued)
            .count(),
        2
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| event.job.state == JobState::Completed)
            .count(),
        2
    );
}

#[test]
fn vtt_to_srt_range_job_matches_original_typed_use_case() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let executor = fixture.executor();
    let source = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n한국어\n\n00:00:03.000 --> 00:00:04.000\n日本語\n";
    let input = fixture.0.join("source.vtt");
    fs::write(&input, source).unwrap();
    let mut payload = fixture.payload();
    payload["input_path"] = serde_json::json!(input);
    payload["input_format"] = serde_json::json!("vtt");
    payload["output_path"] = serde_json::json!(fixture.0.join("out.srt"));
    payload["output_format"] = serde_json::json!("srt");
    payload["allow_loss"] = serde_json::json!(true);
    let oracle = Oracle {
        source,
        output: RefCell::new(None),
    };
    let expected = export_range::execute(&oracle, &payload).unwrap();
    let prepared = executor
        .prepare("subtitles.export_range", payload, None, &store)
        .unwrap();
    let result = executor
        .execute(&prepared, &store, &Control::live())
        .unwrap();
    assert_eq!(result.receipt, expected);
    assert_eq!(
        fs::read_to_string(fixture.0.join("out.srt")).unwrap(),
        oracle.output.into_inner().unwrap()
    );
    assert_eq!(fs::read_to_string(input).unwrap(), source);
}

#[test]
fn operation_contracts_remain_distinct_and_unknown_operations_are_not_supported() {
    let fixture = Fixture::new();
    let executor = fixture.executor();
    let payload = fixture.payload();
    assert_eq!(
        executor
            .normalize_parameters("subtitles.convert", payload.clone())
            .unwrap_err()
            .code,
        ErrorCode::InvalidArgument
    );
    let mut missing = payload.clone();
    missing.as_object_mut().unwrap().remove("range");
    assert_eq!(
        executor
            .normalize_parameters("subtitles.export_range", missing)
            .unwrap_err()
            .code,
        ErrorCode::InvalidArgument
    );
    let mut extra = payload;
    extra["unknown"] = serde_json::json!(true);
    assert_eq!(
        executor
            .normalize_parameters("subtitles.export_range", extra)
            .unwrap_err()
            .code,
        ErrorCode::InvalidArgument
    );
    assert!(!executor.supports("subtitles.detect"));
    assert_eq!(
        executor.execution_timeout_limit_ms("subtitles.detect"),
        None
    );
    assert_eq!(
        executor.execution_timeout_limit_ms("subtitles.convert"),
        Some(120000)
    );
    assert_eq!(
        executor.execution_timeout_limit_ms("subtitles.export_range"),
        Some(120000)
    );
}
