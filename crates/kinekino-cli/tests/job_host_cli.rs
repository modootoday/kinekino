//! Explicit `--serve-jobs` host plus `--endpoint` clients on every OS (plan P5).
//! The OS transport is chosen by the platform adapter; this test only uses the CLI surface.
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_kinekino"))
}

fn call(extra: &[&str], request: &Value) -> Value {
    let mut child = bin()
        .args(["--input", "-"])
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())
        .unwrap();
    serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap()
}

fn submit(endpoint: &str, id: &str, key: &str, dir: &Path) -> Value {
    let request = json!({"command":"jobs.submit","context":{"api_version":"1","request_id":id,"idempotency_key":key},
        "payload":{"operation":"subtitles.convert","parameters":{"input_path":dir.join("in.srt"),"output_path":dir.join("out.vtt"),"input_format":"srt","output_format":"vtt"}}});
    call(&["--endpoint", endpoint], &request)
}

#[test]
fn serve_jobs_runs_subtitle_job_and_stops_on_stdin_eof() {
    let base = std::env::temp_dir().join(format!("kk-jobhost-{}", std::process::id()));
    let (root, dir) = (base.join("jobs"), base.join("work"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("in.srt"),
        "1\n00:00:01,000 --> 00:00:02,000\nHello\n\n",
    )
    .unwrap();
    let mut host = bin()
        .args(["--serve-jobs", "--job-root"])
        .arg(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(host.stdout.take().unwrap()).lines();
    let ready: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(ready["event"], "job_host_ready", "{ready}");
    let endpoint = ready["endpoint"].as_str().unwrap().to_owned();

    let first = submit(&endpoint, "s1", "k1", &dir);
    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(first["data"]["created"], true);
    let job_id = first["data"]["job"]["job_id"].as_str().unwrap().to_owned();
    let replay = submit(&endpoint, "s2", "k1", &dir);
    assert_eq!(replay["data"]["created"], false, "{replay}");
    assert_eq!(replay["data"]["job"]["job_id"], job_id.as_str());

    let get = json!({"command":"jobs.get","context":{"api_version":"1","request_id":"g"},"payload":{"job_id":job_id}});
    let deadline = Instant::now() + Duration::from_secs(20);
    let state = loop {
        let got = call(&["--endpoint", &endpoint], &get);
        let state = got["data"]["state"].as_str().unwrap_or_default().to_owned();
        if state == "completed" || Instant::now() > deadline {
            break state;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(state, "completed");
    let vtt = std::fs::read_to_string(dir.join("out.vtt")).unwrap();
    assert!(vtt.starts_with("WEBVTT"), "{vtt}");

    drop(host.stdin.take());
    let stopped: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(stopped["event"], "job_host_stopped", "{stopped}");
    assert_eq!(stopped["receipt"]["completed_total"], 1);
    assert!(host.wait().unwrap().success());

    let root_arg = root.to_str().unwrap();
    let list = call(
        &["--job-root", root_arg],
        &json!({"command":"jobs.list","context":{"api_version":"1","request_id":"l"},"payload":{}}),
    );
    assert_eq!(list["data"]["jobs"][0]["job_id"], job_id.as_str(), "{list}");
    let _ = std::fs::remove_dir_all(&base);
}

fn sha256_hex(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path).unwrap();
    let digest = Sha256::digest(&bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

#[test]
fn serve_execution_emits_ready_serves_capabilities_and_stops_on_stdin_eof() {
    let base = std::env::temp_dir().join(format!("kk-exec-host-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let tool = base.join(format!("tool{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_kinekino"), &tool).unwrap();
    let tool_sha = sha256_hex(&tool);
    let tool_arg = tool.to_str().unwrap();

    let mut host = bin()
        .args([
            "--serve-execution",
            "--frame-ffmpeg",
            tool_arg,
            "--frame-ffmpeg-sha256",
            &tool_sha,
            "--frame-ffprobe",
            tool_arg,
            "--frame-ffprobe-sha256",
            &tool_sha,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut lines = BufReader::new(host.stdout.take().unwrap()).lines();
    let ready_line = match lines.next() {
        Some(Ok(line)) => line,
        other => {
            let mut err = String::new();
            let _ = std::io::Read::read_to_string(&mut host.stderr.take().unwrap(), &mut err);
            let status = host.wait().unwrap();
            panic!("execution host did not emit ready ({other:?}); status={status}; stderr={err}");
        }
    };
    let ready: Value = serde_json::from_str(&ready_line).unwrap();
    assert_eq!(ready["host"], "execution", "{ready}");
    assert_eq!(ready["automatic_retry"], false);
    assert_eq!(ready["quality_approved"], false);
    let endpoint = ready["endpoint"].as_str().unwrap().to_owned();
    assert!(!endpoint.is_empty());

    let caps = call(
        &["--endpoint", &endpoint],
        &json!({"command":"capabilities","context":{"api_version":"1","request_id":"exec-caps"},"payload":{}}),
    );
    assert_eq!(caps["ok"], true, "{caps}");
    assert_eq!(caps["data"]["host_protocol"], "execution-host/1", "{caps}");

    let list = call(
        &["--endpoint", &endpoint],
        &json!({"command":"execution.list","context":{"api_version":"1","request_id":"exec-list"},"payload":{}}),
    );
    assert_eq!(list["ok"], true, "{list}");

    drop(host.stdin.take());
    let status = host.wait().unwrap();
    assert!(status.success(), "execution host exited with {status}");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn serve_execution_rejects_unpinned_startup_with_structured_error() {
    let output = bin().args(["--serve-execution"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let response: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(response["ok"], false, "{response}");
    assert_eq!(response["error"]["code"], "invalid_argument", "{response}");
}

#[test]
fn serve_review_rejects_missing_or_tampered_config_with_structured_error() {
    let output = bin().args(["--serve-review"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let response: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(response["ok"], false, "{response}");
    assert_eq!(response["error"]["code"], "invalid_argument", "{response}");

    let base = std::env::temp_dir().join(format!("kk-review-host-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let cfg = base.join("review.json");
    std::fs::write(&cfg, "{}").unwrap();
    let wrong_sha = "0".repeat(64);
    let output = bin()
        .args([
            "--serve-review",
            "--review-host-config",
            cfg.to_str().unwrap(),
            "--review-host-config-sha256",
            &wrong_sha,
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let response: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(response["ok"], false, "{response}");
    let _ = std::fs::remove_dir_all(&base);
}
