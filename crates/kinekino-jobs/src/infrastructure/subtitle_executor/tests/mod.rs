use super::*;
use crate::{
    application::{JobStore, SourceBlobStore, run_queued},
    domain::{JobId, JobRecord, JobState},
    infrastructure::JobFiles,
};
use kinekino_subtitles::application::{convert, export_range, storage::SubtitleStorage};
use std::{
    fs::{self, File, OpenOptions},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};
const SOURCE: &str =
    "1\n00:00:01,000 --> 00:00:02,000\n한국어\n\n2\n00:00:03,000 --> 00:00:04,000\n日本語\n";

// Synthetic rooted-path adapter for this fixture only; not a production security proof.
struct Paths {
    bad_readback: bool,
}
impl RootedJobPaths for Paths {
    fn root(&self, path: &Path) -> Result<(PathBuf, Vec<File>), ApiError> {
        Ok((
            path.canonicalize()
                .map_err(kinekino_core::file_publication::io_error)?,
            vec![self.directory(path)?],
        ))
    }
    fn directory(&self, path: &Path) -> Result<File, ApiError> {
        OpenOptions::new()
            .read(true)
            .share_mode(3)
            .custom_flags(0x02000000)
            .open(path)
            .map_err(kinekino_core::file_publication::io_error)
    }
    fn file(&self, path: &Path) -> Result<File, ApiError> {
        let file = if self.bad_readback && path.file_name().is_some_and(|name| name == "out.vtt") {
            path.with_file_name("wrong-bytes.txt")
        } else {
            path.to_path_buf()
        };
        OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(file)
            .map_err(kinekino_core::file_publication::io_error)
    }
    fn lock(&self, path: &Path) -> Result<File, ApiError> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(path)
            .map_err(kinekino_core::file_publication::io_error)
    }
}
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let parent = std::env::temp_dir();
        let path = parent.join(format!(
            "media-range-job-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        fs::create_dir(path.join("store")).unwrap();
        assert_eq!(
            path.canonicalize().unwrap().parent(),
            Some(parent.canonicalize().unwrap().as_path())
        );
        fs::write(path.join("source.srt"), SOURCE).unwrap();
        fs::write(path.join("wrong-bytes.txt"), "wrong").unwrap();
        Self(path)
    }
    fn store(&self) -> JobFiles {
        JobFiles::open(
            &self.0.join("store"),
            Arc::new(Paths {
                bad_readback: false,
            }),
        )
        .unwrap()
    }
    fn payload(&self) -> Value {
        serde_json::json!({"input_path":self.0.join("source.srt"),"output_path":self.0.join("out.vtt"),"input_format":"srt","output_format":"vtt","range":{"in_us":"1500000","out_us":"3500000"}})
    }
    fn executor(&self) -> SubtitleJobExecutor {
        SubtitleJobExecutor::new(Arc::new(Paths {
            bad_readback: false,
        }))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
struct Control {
    cancel: bool,
    deadline: Instant,
    reserve_error: Option<ErrorCode>,
    expire_on_reserve: bool,
    reserves: AtomicUsize,
    verifies: AtomicUsize,
}
impl Control {
    fn live() -> Self {
        Self {
            cancel: false,
            deadline: Instant::now() + Duration::from_secs(5),
            reserve_error: None,
            expire_on_reserve: false,
            reserves: AtomicUsize::new(0),
            verifies: AtomicUsize::new(0),
        }
    }
}
impl ExecutionControl for Control {
    fn cancellation_requested(&self) -> bool {
        self.cancel
    }
    fn deadline(&self) -> Instant {
        if self.expire_on_reserve && self.reserves.load(Ordering::SeqCst) > 0 {
            Instant::now() - Duration::from_millis(1)
        } else {
            self.deadline
        }
    }
    fn reserve_publication(&self) -> Result<(), ApiError> {
        self.reserves.fetch_add(1, Ordering::SeqCst);
        if let Some(code) = self.reserve_error {
            Err(ApiError::new(code, "injected publication gate"))
        } else {
            Ok(())
        }
    }
    fn begin_verification(&self) -> Result<(), ApiError> {
        self.verifies.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}
struct Oracle<'a> {
    source: &'a str,
    output: RefCell<Option<String>>,
}
impl SubtitleStorage for Oracle<'_> {
    fn read_utf8(&self, _: &str) -> Result<String, ApiError> {
        Ok(self.source.into())
    }
    fn publish_new(&self, _: &str, text: &str) -> Result<(), ApiError> {
        *self.output.borrow_mut() = Some(text.into());
        Ok(())
    }
}

#[test]
fn range_job_reuses_synchronous_bytes_receipt_and_verified_snapshot() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let executor = fixture.executor();
    let payload = fixture.payload();
    let prepared = executor
        .prepare(
            "subtitles.export_range",
            payload.clone(),
            Some(&digest(SOURCE.as_bytes())),
            &store,
        )
        .unwrap();
    assert_eq!(store.read_utf8(&prepared.source).unwrap(), SOURCE);
    let oracle = Oracle {
        source: SOURCE,
        output: RefCell::new(None),
    };
    let expected = export_range::execute(&oracle, &payload).unwrap();
    let control = Control::live();
    let actual = executor.execute(&prepared, &store, &control).unwrap();
    let bytes = fs::read(fixture.0.join("out.vtt")).unwrap();
    assert_eq!(bytes, oracle.output.into_inner().unwrap().as_bytes());
    assert_eq!(actual.receipt, expected);
    assert_eq!(actual.sha256, digest(&bytes));
    assert_eq!(actual.bytes.0, bytes.len() as u64);
    assert_eq!(actual.receipt["cue_count"], 2);
    assert!(
        String::from_utf8(bytes)
            .unwrap()
            .contains("00:00:00.000 --> 00:00:00.500")
    );
    assert_eq!(
        fs::read_to_string(fixture.0.join("source.srt")).unwrap(),
        SOURCE
    );
    assert_eq!(control.reserves.load(Ordering::SeqCst), 1);
    assert_eq!(control.verifies.load(Ordering::SeqCst), 1);
}

#[test]
fn convert_defaults_and_execution_remain_equal_to_existing_use_case() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let executor = fixture.executor();
    let mut payload = fixture.payload();
    payload.as_object_mut().unwrap().remove("range");
    let typed: convert::ConvertSubtitles = serde_json::from_value(payload.clone()).unwrap();
    assert_eq!(
        executor
            .normalize_parameters("subtitles.convert", payload.clone())
            .unwrap(),
        serde_json::to_value(typed).unwrap()
    );
    let prepared = executor
        .prepare("subtitles.convert", payload.clone(), None, &store)
        .unwrap();
    let oracle = Oracle {
        source: SOURCE,
        output: RefCell::new(None),
    };
    let expected = convert::execute(&oracle, &payload).unwrap();
    let actual = executor
        .execute(&prepared, &store, &Control::live())
        .unwrap();
    assert_eq!(actual.receipt, expected);
    assert_eq!(
        fs::read_to_string(fixture.0.join("out.vtt")).unwrap(),
        oracle.output.into_inner().unwrap()
    );
}

#[test]
fn source_mismatch_preserves_captured_blob_and_does_not_publish() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let executor = fixture.executor();
    assert_eq!(
        executor
            .prepare(
                "subtitles.export_range",
                fixture.payload(),
                Some(&"f".repeat(64)),
                &store
            )
            .unwrap_err()
            .code,
        ErrorCode::SourceExpired
    );
    let prepared = executor
        .prepare("subtitles.export_range", fixture.payload(), None, &store)
        .unwrap();
    fs::write(
        fixture.0.join("source.srt"),
        SOURCE.replace("日本語", "changed"),
    )
    .unwrap();
    assert_eq!(
        executor
            .execute(&prepared, &store, &Control::live())
            .unwrap_err()
            .code,
        ErrorCode::SourceExpired
    );
    assert_eq!(store.read_utf8(&prepared.source).unwrap(), SOURCE);
    assert!(!fixture.0.join("out.vtt").exists());
}

#[test]
fn cancellation_and_deadline_stop_before_or_at_publication_without_output() {
    for phase in 0..4 {
        let fixture = Fixture::new();
        let store = fixture.store();
        let executor = fixture.executor();
        let prepared = executor
            .prepare("subtitles.export_range", fixture.payload(), None, &store)
            .unwrap();
        let mut control = Control::live();
        match phase {
            0 => control.cancel = true,
            1 => control.deadline = Instant::now() - Duration::from_millis(1),
            2 => control.reserve_error = Some(ErrorCode::Cancelled),
            _ => control.expire_on_reserve = true,
        }
        let code = executor
            .execute(&prepared, &store, &control)
            .unwrap_err()
            .code;
        assert_eq!(
            code,
            if phase == 0 || phase == 2 {
                ErrorCode::Cancelled
            } else {
                ErrorCode::Timeout
            }
        );
        assert_eq!(
            control.reserves.load(Ordering::SeqCst),
            if phase < 2 { 0 } else { 1 }
        );
        assert_eq!(control.verifies.load(Ordering::SeqCst), 0);
        assert!(!fixture.0.join("out.vtt").exists());
        assert_eq!(
            fs::read_to_string(fixture.0.join("source.srt")).unwrap(),
            SOURCE
        );
    }
}

#[test]
fn no_overwrite_and_failed_readback_preserve_existing_or_published_file() {
    for bad_readback in [false, true] {
        let fixture = Fixture::new();
        let store = fixture.store();
        let executor = SubtitleJobExecutor::new(Arc::new(Paths { bad_readback }));
        let prepared = executor
            .prepare("subtitles.export_range", fixture.payload(), None, &store)
            .unwrap();
        if !bad_readback {
            fs::write(fixture.0.join("out.vtt"), "existing").unwrap();
        }
        let error = executor
            .execute(&prepared, &store, &Control::live())
            .unwrap_err();
        assert_eq!(
            error.code,
            if bad_readback {
                ErrorCode::EngineFailed
            } else {
                ErrorCode::RevisionConflict
            }
        );
        let output = fs::read_to_string(fixture.0.join("out.vtt")).unwrap();
        if bad_readback {
            assert!(output.starts_with("WEBVTT"));
        } else {
            assert_eq!(output, "existing");
        }
    }
}

mod range_and_jobs;
