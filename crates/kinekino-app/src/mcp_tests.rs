use super::*;

/// Fake API: `version` is read-only, `files.write` writes.
fn fake(request: Value) -> Value {
    let command = request["command"].as_str().unwrap_or_default();
    let data = match command {
        "capabilities" => json!({"commands": [
            {"command": "version", "status": "supported"},
            {"command": "files.write", "status": "supported"},
            {"command": "jobs.list", "status": "unsupported"},
        ]}),
        "schema" => json!({"request": {"properties": {"payload": {
            "type": "object", "additionalProperties": false, "properties": {}
        }}}}),
        _ => json!({"echo": request["payload"]}),
    };
    json!({"ok": true, "data": data, "request_id": request["context"]["request_id"]})
}

fn names(server: &mut Server) -> Vec<String> {
    let reply = server
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))
        .unwrap();
    reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn read_only_policy_hides_writes_and_unsupported() {
    let mut server = Server::new(McpSettings::default(), fake);
    assert_eq!(names(&mut server), ["version"]);
    let reply = server
        .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"files.write","arguments":{}}}))
        .unwrap();
    assert_eq!(reply["error"]["code"], -32602);
}

#[test]
fn writes_require_confirm_when_allowed() {
    let settings = McpSettings::default().set("allowed_tools", "all").unwrap();
    let mut server = Server::new(settings, fake);
    assert_eq!(names(&mut server), ["version", "files.write"]);
    let call = |args: Value| json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"files.write","arguments":args}});
    assert_eq!(
        server.handle(call(json!({"a":1}))).unwrap()["error"]["code"],
        -32602
    );
    let reply = server.handle(call(json!({"a":1,"confirm":true}))).unwrap();
    assert_eq!(reply["result"]["isError"], false);
    assert_eq!(
        reply["result"]["structuredContent"]["data"]["echo"],
        json!({"a":1})
    );
}

#[test]
fn protocol_basics() {
    let mut server = Server::new(McpSettings::default(), fake);
    let init = server
        .handle(json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}))
        .unwrap();
    assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
    assert!(
        server
            .handle(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .is_none()
    );
    assert_eq!(
        server
            .handle(json!({"jsonrpc":"2.0","id":9,"method":"nope"}))
            .unwrap()["error"]["code"],
        -32601
    );
    let mut out = Vec::new();
    server
        .serve(
            &b"not json\n\n{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"ping\"}\n"[..],
            &mut out,
        )
        .unwrap();
    let lines: Vec<Value> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["error"]["code"], -32700);
    assert_eq!(lines[1], json!({"jsonrpc":"2.0","id":5,"result":{}}));
}

#[test]
fn settings_keys() {
    assert!(McpSettings::default().set("enabled", "yes").is_err());
    assert!(McpSettings::default().set("allowed_tools", "some").is_err());
    assert!(
        McpSettings::default()
            .set("enabled", "true")
            .unwrap()
            .enabled
    );
    assert!(is_read_only("reviews.playback.status") && !is_read_only("subtitles.convert"));
}

#[test]
fn parse_serve_args_accepts_endpoint_and_timeout_and_rejects_invalid_flags() {
    let ep = "pipe:com.kinekino.player.v1.1.0000000000000001.0123456789abcdef0123456789abcdef";
    let plain = parse_serve_args(&crate::Args::new(["mcp", "serve"])).unwrap();
    assert_eq!(plain.endpoint, None);
    assert_eq!(plain.transport_timeout.as_millis(), 5000);

    let with_ep = parse_serve_args(&crate::Args::new(["mcp", "serve", "--endpoint", ep])).unwrap();
    assert_eq!(with_ep.endpoint.as_deref(), Some(ep));
    assert_eq!(with_ep.transport_timeout.as_millis(), 5000);

    let with_timeout = parse_serve_args(&crate::Args::new([
        "mcp",
        "serve",
        "--endpoint",
        ep,
        "--transport-timeout-ms",
        "1500",
    ]))
    .unwrap();
    assert_eq!(with_timeout.endpoint.as_deref(), Some(ep));
    assert_eq!(with_timeout.transport_timeout.as_millis(), 1500);

    for bad in [
        vec!["mcp", "nope"],
        vec!["mcp", "serve", "--transport-timeout-ms", "1500"],
        vec!["mcp", "serve", "--endpoint"],
        vec![
            "mcp",
            "serve",
            "--endpoint",
            "--transport-timeout-ms",
            "1500",
        ],
        vec!["mcp", "serve", "--endpoint", "not-a-valid-endpoint"],
        vec!["mcp", "serve", "--endpoint", ep, "--endpoint", ep],
        vec![
            "mcp",
            "serve",
            "--endpoint",
            ep,
            "--transport-timeout-ms",
            "100",
            "--transport-timeout-ms",
            "200",
        ],
        vec![
            "mcp",
            "serve",
            "--endpoint",
            ep,
            "--transport-timeout-ms",
            "9",
        ],
        vec![
            "mcp",
            "serve",
            "--endpoint",
            ep,
            "--transport-timeout-ms",
            "30001",
        ],
        vec![
            "mcp",
            "serve",
            "--endpoint",
            ep,
            "--transport-timeout-ms",
            "abc",
        ],
        vec!["mcp", "serve", "--unknown"],
    ] {
        assert!(parse_serve_args(&crate::Args::new(bad)).is_err());
    }
}

#[test]
fn read_only_policy_includes_host_read_commands_and_excludes_writes() {
    fn fake_host(request: Value) -> Value {
        let command = request["command"].as_str().unwrap_or_default();
        let data = match command {
            "capabilities" => json!({"commands": [
                {"command": "version", "status": "supported"},
                {"command": "capabilities", "status": "supported"},
                {"command": "schema", "status": "supported"},
                {"command": "jobs.list", "status": "supported"},
                {"command": "jobs.get", "status": "supported"},
                {"command": "jobs.watch", "status": "supported"},
                {"command": "jobs.submit", "status": "supported"},
                {"command": "jobs.cancel", "status": "supported"},
                {"command": "jobs.retry", "status": "supported"},
                {"command": "execution.list", "status": "supported"},
                {"command": "execution.peek", "status": "supported"},
                {"command": "execution.submission.inspect", "status": "supported"},
                {"command": "execution.submit", "status": "supported"},
                {"command": "execution.cancel", "status": "supported"},
                {"command": "execution.acknowledge", "status": "supported"},
                {"command": "reviews.read_text_asset", "status": "supported"},
                {"command": "episodes.inspect_resolution", "status": "supported"},
                {"command": "playback.engine", "status": "supported"},
                {"command": "playback.transition.observe", "status": "supported"},
                {"command": "segments.export_list", "status": "supported"},
                {"command": "segments.export_peek", "status": "supported"},
                {"command": "segments.export_consume", "status": "supported"},
                {"command": "subtitles.speakers", "status": "supported"},
                {"command": "subtitles.edit_speakers", "status": "supported"},
                {"command": "proposals.inspect_output_review_target", "status": "supported"},
                {"command": "proposals.inspect_source_context", "status": "supported"},
                {"command": "catalog.search", "status": "experimental"}
            ]}),
            "schema" => json!({"request": {"properties": {"payload": {
                "type": "object", "additionalProperties": false, "properties": {}
            }}}}),
            _ => json!({"echo": request["payload"]}),
        };
        json!({"ok": true, "data": data, "request_id": request["context"]["request_id"]})
    }

    let mut server = Server::new(McpSettings::default(), fake_host);
    let reply = server
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))
        .unwrap();
    let tools = reply["result"]["tools"].as_array().unwrap();
    let listed: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        listed,
        [
            "version",
            "capabilities",
            "schema",
            "jobs.list",
            "jobs.get",
            "jobs.watch",
            "execution.list",
            "execution.peek",
            "execution.submission.inspect",
            "reviews.read_text_asset",
            "episodes.inspect_resolution",
            "playback.engine",
            "playback.transition.observe",
            "segments.export_list",
            "segments.export_peek",
            "subtitles.speakers",
            "proposals.inspect_output_review_target",
            "proposals.inspect_source_context",
        ]
    );
    for tool in tools {
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{tool}");
    }
    for blocked in [
        "jobs.submit",
        "jobs.cancel",
        "execution.submit",
        "execution.cancel",
        "catalog.search",
    ] {
        let reply = server
            .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":blocked,"arguments":{}}}))
            .unwrap();
        assert_eq!(reply["error"]["code"], -32602, "{blocked}: {reply}");
    }
}

#[test]
fn host_write_tools_require_confirm_and_forward_supported_context_fields() {
    use std::cell::RefCell;
    use std::rc::Rc;

    let seen: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
    let seen_exec = Rc::clone(&seen);
    let exec = move |request: Value| -> Value {
        let command = request["command"].as_str().unwrap_or_default().to_owned();
        if !matches!(command.as_str(), "capabilities" | "schema") {
            seen_exec.borrow_mut().push(request.clone());
        }
        let data = match command.as_str() {
            "capabilities" => json!({"commands": [
                {"command": "jobs.submit", "status": "supported"},
                {"command": "jobs.retry", "status": "supported"},
                {"command": "production.capture_frame", "status": "supported"},
            ]}),
            "schema" => {
                let target = request["payload"]["command"].as_str().unwrap_or_default();
                let mut ctx = json!({
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["request_id", "api_version"],
                    "properties": {
                        "request_id": {"type": "string"},
                        "api_version": {"const": "1"},
                        "expected_revision": {"type": "null"},
                        "idempotency_key": {"type": "null"},
                        "timeout_ms": {"type": "null"}
                    }
                });
                match target {
                    "jobs.submit" => {
                        ctx["properties"]["idempotency_key"] =
                            json!({"type": "string", "minLength": 1, "maxLength": 128});
                        ctx["required"] = json!(["request_id", "api_version", "idempotency_key"]);
                    }
                    "jobs.retry" => {
                        ctx["properties"]["expected_revision"] =
                            json!({"type": "string", "pattern": "^[0-9]+$"});
                        ctx["required"] = json!(["request_id", "api_version", "expected_revision"]);
                    }
                    "production.capture_frame" => {
                        ctx["properties"]["timeout_ms"] =
                            json!({"type": ["integer", "null"], "minimum": 1});
                    }
                    _ => {}
                }
                json!({"request": {"properties": {
                    "context": ctx,
                    "payload": {
                        "type": "object",
                        "additionalProperties": false,
                        "properties": {"job_id": {"type": "string"}},
                        "required": []
                    }
                }}})
            }
            _ => json!({"ok": true}),
        };
        json!({"ok": true, "data": data, "request_id": request["context"]["request_id"]})
    };

    let settings = McpSettings::default().set("allowed_tools", "all").unwrap();
    let mut server = Server::new(settings, exec);
    let list = server
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))
        .unwrap();
    let tools = list["result"]["tools"].as_array().unwrap();
    let submit_tool = tools.iter().find(|t| t["name"] == "jobs.submit").unwrap();
    assert!(submit_tool["inputSchema"]["properties"]["confirm"].is_object());
    assert!(submit_tool["inputSchema"]["properties"]["idempotency_key"].is_object());
    assert!(
        submit_tool["inputSchema"]["properties"]
            .get("expected_revision")
            .is_none()
    );
    let submit_req = submit_tool["inputSchema"]["required"].as_array().unwrap();
    assert!(submit_req.iter().any(|r| r == "confirm"));
    assert!(submit_req.iter().any(|r| r == "idempotency_key"));

    let capture_tool = tools
        .iter()
        .find(|t| t["name"] == "production.capture_frame")
        .unwrap();
    assert!(capture_tool["inputSchema"]["properties"]["timeout_ms"].is_object());
    let capture_req = capture_tool["inputSchema"]["required"].as_array().unwrap();
    assert!(!capture_req.iter().any(|r| r == "timeout_ms"));

    let missing_confirm = server
        .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"jobs.submit","arguments":{"idempotency_key":"k1"}}}))
        .unwrap();
    assert_eq!(missing_confirm["error"]["code"], -32602);

    let ok_submit = server
        .handle(json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"jobs.submit","arguments":{"confirm":true,"idempotency_key":"k1","job_id":"job-1"}}}))
        .unwrap();
    assert_eq!(ok_submit["result"]["isError"], false);

    let ok_retry = server
        .handle(json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"jobs.retry","arguments":{"confirm":true,"expected_revision":"7","job_id":"job-1"}}}))
        .unwrap();
    assert_eq!(ok_retry["result"]["isError"], false);

    let recorded = seen.borrow();
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[0]["context"]["idempotency_key"], "k1");
    assert_eq!(recorded[0]["payload"], json!({"job_id": "job-1"}));
    assert_eq!(recorded[1]["context"]["expected_revision"], "7");
    assert_eq!(recorded[1]["payload"], json!({"job_id": "job-1"}));
}

#[test]
fn tools_list_fails_closed_when_capabilities_fails() {
    fn failing(request: Value) -> Value {
        json!({
            "ok": false,
            "data": null,
            "error": {"code": "not_found", "message": "Endpoint unavailable"},
            "request_id": request["context"]["request_id"]
        })
    }

    let mut server = Server::new(McpSettings::default(), failing);
    let list_reply = server
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))
        .unwrap();
    assert_eq!(list_reply["error"]["code"], -32603, "{list_reply}");
    assert!(list_reply.get("result").is_none(), "{list_reply}");

    let call_reply = server
        .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"version","arguments":{}}}))
        .unwrap();
    assert_eq!(call_reply["error"]["code"], -32603, "{call_reply}");
}
