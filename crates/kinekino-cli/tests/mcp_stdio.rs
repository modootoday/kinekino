//! Contract: `kinekino mcp serve` over real stdio (P9).
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn serve_args(settings: &Path, extra_args: &[&str], input: &str) -> (Option<i32>, Vec<Value>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kinekino"))
        .args(["mcp", "serve"])
        .args(extra_args)
        .env("KINEKINO_SETTINGS_FILE", settings)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let lines = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    (out.status.code(), lines)
}

fn serve(settings: &Path, input: &str) -> (Option<i32>, Vec<Value>) {
    serve_args(settings, &[], input)
}

#[test]
fn disabled_by_default_then_lists_and_calls_read_only_tools() {
    let dir = std::env::temp_dir().join(format!("kk-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("settings.json");

    let (code, lines) = serve(&file, "");
    assert_eq!(code, Some(2));
    assert!(
        lines[0]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("disabled")
            || lines[0].to_string().contains("disabled")
    );

    std::fs::write(&file, r#"{"mcp":{"enabled":true}}"#).unwrap();
    let input = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"version","arguments":{}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"subtitles.convert","arguments":{}}}),
    ]
    .map(|m| m.to_string() + "\n")
    .concat();
    let (code, lines) = serve(&file, &input);
    assert_eq!(code, Some(0));
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "kinekino");
    let tools: Vec<&str> = lines[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    // Schema snapshot of the default (read-only) tool surface.
    assert_eq!(
        tools,
        ["version", "capabilities", "schema", "subtitles.speakers"]
    );
    for tool in lines[1]["result"]["tools"].as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
    }
    assert_eq!(lines[2]["result"]["isError"], false);
    assert_eq!(lines[2]["result"]["structuredContent"]["ok"], true);
    assert_eq!(lines[3]["error"]["code"], -32602);
    let _ = std::fs::remove_dir_all(&dir);
}

fn rpc_lines(requests: &[Value]) -> String {
    requests.iter().map(|m| m.to_string() + "\n").collect()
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
fn mcp_serve_rejects_bad_endpoint_flags_and_fails_closed_on_dead_endpoint() {
    let dir = std::env::temp_dir().join(format!("kk-mcp-bad-flags-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let settings = dir.join("settings.json");
    std::fs::write(&settings, r#"{"mcp":{"enabled":true}}"#).unwrap();

    let valid_ep =
        "pipe:com.kinekino.player.v1.999999.0000000000000001.0123456789abcdef0123456789abcdef";
    for bad in [
        vec!["--transport-timeout-ms", "1000"],
        vec!["--endpoint", "bad-endpoint"],
        vec!["--endpoint", valid_ep, "--transport-timeout-ms", "9"],
        vec!["--unknown"],
    ] {
        let (code, _) = serve_args(&settings, &bad, "");
        assert_eq!(code, Some(2), "args={bad:?}");
    }

    let input = rpc_lines(&[
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    ]);
    let (code, lines) = serve_args(
        &settings,
        &["--endpoint", valid_ep, "--transport-timeout-ms", "50"],
        &input,
    );
    assert_eq!(code, Some(0));
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1]["error"]["code"], -32603, "{}", lines[1]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_serve_with_endpoint_exposes_job_and_execution_hosts_with_guards() {
    let base = std::env::temp_dir().join(format!("kk-mcp-host-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (job_root, work_dir) = (base.join("jobs"), base.join("work"));
    std::fs::create_dir_all(&job_root).unwrap();
    std::fs::create_dir_all(&work_dir).unwrap();
    let settings = base.join("settings.json");
    std::fs::write(&settings, r#"{"mcp":{"enabled":true}}"#).unwrap();
    std::fs::write(
        work_dir.join("in.srt"),
        "1\n00:00:01,000 --> 00:00:02,000\nHello MCP\n\n",
    )
    .unwrap();

    let mut job_host = Command::new(env!("CARGO_BIN_EXE_kinekino"))
        .args(["--serve-jobs", "--job-root"])
        .arg(&job_root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut job_lines = BufReader::new(job_host.stdout.take().unwrap()).lines();
    let ready: Value = serde_json::from_str(&job_lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(ready["event"], "job_host_ready", "{ready}");
    let job_ep = ready["endpoint"].as_str().unwrap().to_owned();

    // 1. Default read_only against live --serve-jobs
    let ro_input = rpc_lines(&[
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"jobs.list","arguments":{}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"jobs.submit","arguments":{}}}),
    ]);
    let (code, lines) = serve_args(
        &settings,
        &["--endpoint", &job_ep, "--transport-timeout-ms", "15000"],
        &ro_input,
    );
    assert_eq!(code, Some(0));
    let tools: Vec<&str> = lines[0]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(tools.contains(&"jobs.get"), "{tools:?}");
    assert!(tools.contains(&"jobs.list"), "{tools:?}");
    assert!(tools.contains(&"jobs.watch"), "{tools:?}");
    assert!(!tools.contains(&"jobs.submit"), "{tools:?}");
    assert!(!tools.contains(&"jobs.cancel"), "{tools:?}");
    assert!(!tools.contains(&"jobs.retry"), "{tools:?}");
    assert_eq!(lines[1]["result"]["isError"], false, "{}", lines[1]);
    assert_eq!(lines[1]["result"]["structuredContent"]["ok"], true);
    assert_eq!(lines[2]["error"]["code"], -32602, "{}", lines[2]);

    // 2. allowed_tools=all still requires confirm:true and forwards idempotency_key
    std::fs::write(
        &settings,
        r#"{"mcp":{"enabled":true,"allowed_tools":"all"}}"#,
    )
    .unwrap();
    let rw_input = rpc_lines(&[
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"jobs.submit","arguments":{"idempotency_key":"mcp-k1","operation":"subtitles.convert","parameters":{"input_path":work_dir.join("in.srt"),"output_path":work_dir.join("out.vtt"),"input_format":"srt","output_format":"vtt"}}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"jobs.submit","arguments":{"confirm":true,"idempotency_key":"mcp-k1","operation":"subtitles.convert","parameters":{"input_path":work_dir.join("in.srt"),"output_path":work_dir.join("out.vtt"),"input_format":"srt","output_format":"vtt"}}}}),
    ]);
    let (code, lines) = serve_args(
        &settings,
        &["--endpoint", &job_ep, "--transport-timeout-ms", "15000"],
        &rw_input,
    );
    assert_eq!(code, Some(0));
    let submit_tool = lines[0]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "jobs.submit")
        .unwrap();
    let submit_req = submit_tool["inputSchema"]["required"].as_array().unwrap();
    assert!(submit_req.iter().any(|r| r == "confirm"));
    assert!(submit_req.iter().any(|r| r == "idempotency_key"));
    assert_eq!(lines[1]["error"]["code"], -32602, "{}", lines[1]);
    assert_eq!(lines[2]["result"]["isError"], false, "{}", lines[2]);
    let job_id = lines[2]["result"]["structuredContent"]["data"]["job"]["job_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let deadline = Instant::now() + Duration::from_secs(20);
    let state = loop {
        let (_, get_lines) = serve_args(
            &settings,
            &["--endpoint", &job_ep, "--transport-timeout-ms", "15000"],
            &rpc_lines(&[
                json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"jobs.get","arguments":{"job_id":job_id}}}),
            ]),
        );
        let state = get_lines[0]["result"]["structuredContent"]["data"]["state"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if state == "completed" || Instant::now() > deadline {
            break state;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(state, "completed");
    assert!(
        std::fs::read_to_string(work_dir.join("out.vtt"))
            .unwrap()
            .starts_with("WEBVTT")
    );

    drop(job_host.stdin.take());
    assert!(job_host.wait().unwrap().success());

    // 3. Live --serve-execution host
    let tool = base.join(format!("tool{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_kinekino"), &tool).unwrap();
    let tool_sha = sha256_hex(&tool);
    let tool_arg = tool.to_str().unwrap();
    let mut exec_host = Command::new(env!("CARGO_BIN_EXE_kinekino"))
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
        .spawn()
        .unwrap();
    let mut exec_lines = BufReader::new(exec_host.stdout.take().unwrap()).lines();
    let exec_ready: Value = serde_json::from_str(&exec_lines.next().unwrap().unwrap()).unwrap();
    let exec_ep = exec_ready["endpoint"].as_str().unwrap().to_owned();

    std::fs::write(&settings, r#"{"mcp":{"enabled":true}}"#).unwrap();
    let exec_ro = rpc_lines(&[
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"execution.list","arguments":{}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"execution.submit","arguments":{}}}),
    ]);
    let (code, lines) = serve_args(
        &settings,
        &["--endpoint", &exec_ep, "--transport-timeout-ms", "15000"],
        &exec_ro,
    );
    assert_eq!(code, Some(0));
    let exec_tools: Vec<&str> = lines[0]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(exec_tools.contains(&"execution.list"), "{exec_tools:?}");
    assert!(exec_tools.contains(&"execution.peek"), "{exec_tools:?}");
    assert!(
        exec_tools.contains(&"execution.submission.inspect"),
        "{exec_tools:?}"
    );
    assert!(!exec_tools.contains(&"execution.submit"), "{exec_tools:?}");
    assert!(!exec_tools.contains(&"execution.cancel"), "{exec_tools:?}");
    assert!(
        !exec_tools.contains(&"execution.acknowledge"),
        "{exec_tools:?}"
    );
    assert_eq!(lines[1]["result"]["isError"], false, "{}", lines[1]);
    assert_eq!(lines[2]["error"]["code"], -32602, "{}", lines[2]);

    std::fs::write(
        &settings,
        r#"{"mcp":{"enabled":true,"allowed_tools":"all"}}"#,
    )
    .unwrap();
    let exec_rw = rpc_lines(&[
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"execution.submit","arguments":{"request":{"context":{"api_version":"1","request_id":"inner-1"},"command":"version","payload":{}},"submission":null}}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"execution.submit","arguments":{"confirm":true,"request":{"context":{"api_version":"1","request_id":"inner-1"},"command":"version","payload":{}},"submission":null}}}),
    ]);
    let (code, lines) = serve_args(
        &settings,
        &["--endpoint", &exec_ep, "--transport-timeout-ms", "15000"],
        &exec_rw,
    );
    assert_eq!(code, Some(0));
    assert_eq!(lines[0]["error"]["code"], -32602, "{}", lines[0]);
    assert_eq!(lines[1]["result"]["isError"], false, "{}", lines[1]);
    assert_eq!(lines[1]["result"]["structuredContent"]["ok"], true);
    let op = lines[1]["result"]["structuredContent"]["data"]["operation"].clone();

    let deadline = Instant::now() + Duration::from_secs(20);
    let phase = loop {
        let (_, peek_lines) = serve_args(
            &settings,
            &["--endpoint", &exec_ep, "--transport-timeout-ms", "15000"],
            &rpc_lines(&[
                json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"execution.peek","arguments":{"operation":op}}}),
            ]),
        );
        let state = &peek_lines[0]["result"]["structuredContent"]["data"]["state"];
        let phase = state["phase"].as_str().unwrap_or_default().to_owned();
        if phase == "terminal" || Instant::now() > deadline {
            assert_eq!(state["response"]["ok"], true, "{state}");
            break phase;
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    assert_eq!(phase, "terminal");

    let (_, ack_lines) = serve_args(
        &settings,
        &["--endpoint", &exec_ep, "--transport-timeout-ms", "15000"],
        &rpc_lines(&[
            json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"execution.acknowledge","arguments":{"confirm":true,"operation":op}}}),
        ]),
    );
    assert_eq!(ack_lines[0]["result"]["isError"], false, "{}", ack_lines[0]);

    drop(exec_host.stdin.take());
    assert!(exec_host.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(&base);
}
