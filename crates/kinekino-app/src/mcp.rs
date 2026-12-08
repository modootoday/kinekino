//! `kinekino mcp serve`: a minimal MCP server over stdio (newline-delimited JSON-RPC 2.0).
//!
//! Tools are the commands that `capabilities` reports as supported; each tool's input schema is
//! the request `payload` schema from `schema` plus supported `RequestContext` fields. Calls run
//! either in process (`kinekino --input -`) or against an explicit `--endpoint` local host.
//! Hand-written instead of the `rmcp` crate to keep the dependency graph small (P9 plan note).
//! Policy comes from the `mcp` settings section.
use kinekino_core::port::{ErrorCode, PortError, PortResult};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::io::{BufRead, Write};
use std::time::Duration;

/// Protocol revisions this server speaks; the newest is offered when the client asks for another.
pub const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// Commands whose action only reads state.
const READ_ACTIONS: [&str; 23] = [
    "version",
    "capabilities",
    "schema",
    "inspect",
    "list",
    "status",
    "get",
    "search",
    "read",
    "read_raw",
    "decisions",
    "output_decisions",
    "watch",
    "peek",
    "read_text_asset",
    "engine",
    "observe",
    "export_list",
    "export_peek",
    "inspect_resolution",
    "speakers",
    "inspect_output_review_target",
    "inspect_source_context",
];

const CONTEXT_FIELDS: [&str; 3] = ["idempotency_key", "expected_revision", "timeout_ms"];

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AllowedTools {
    #[default]
    ReadOnly,
    All,
}

/// `settings.mcp`: off by default, read-only tools by default, confirmation for writes.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct McpSettings {
    pub enabled: bool,
    pub allowed_tools: AllowedTools,
    pub confirm_destructive: bool,
}

impl Default for McpSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            allowed_tools: AllowedTools::ReadOnly,
            confirm_destructive: true,
        }
    }
}

impl McpSettings {
    pub fn set(mut self, key: &str, raw: &str) -> Result<Self, String> {
        let flag = || match raw {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(format!("{key}: expected true|false")),
        };
        match key {
            "enabled" => self.enabled = flag()?,
            "confirm_destructive" => self.confirm_destructive = flag()?,
            "allowed_tools" => {
                self.allowed_tools = serde_json::from_value(json!(raw))
                    .map_err(|_| format!("{key}: expected read_only|all"))?
            }
            other => return Err(format!("mcp.{other}: unknown key")),
        }
        Ok(self)
    }
}

pub fn is_read_only(command: &str) -> bool {
    let action = command.rsplit('.').next().unwrap_or(command);
    READ_ACTIONS.contains(&action)
}

/// Executes one API request JSON and returns the response JSON.
pub type Execute = Box<dyn FnMut(Value) -> Value>;

pub struct Server {
    settings: McpSettings,
    execute: Execute,
    counter: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServeOptions {
    pub endpoint: Option<String>,
    pub transport_timeout: Duration,
}

fn request(command: &str, id: String, context_extra: Map<String, Value>, payload: Value) -> Value {
    let mut context = Map::new();
    context.insert("request_id".into(), json!(id));
    context.insert("api_version".into(), json!("1"));
    for (k, v) in context_extra {
        context.insert(k, v);
    }
    json!({"command": command, "context": Value::Object(context), "payload": payload})
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn host_error_message(response: &Value, fallback: &str) -> String {
    response["error"]["message"]
        .as_str()
        .filter(|m| !m.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

fn push_required(input: &mut Value, field: &str) {
    match input["required"].as_array_mut() {
        Some(required) => {
            if !required.iter().any(|item| item == field) {
                required.push(json!(field));
            }
        }
        None => input["required"] = json!([field]),
    }
}

fn supported_context_fields(
    schema: &Value,
    payload_props: Option<&Map<String, Value>>,
) -> Vec<(&'static str, Value, bool)> {
    let Some(ctx_props) =
        schema["data"]["request"]["properties"]["context"]["properties"].as_object()
    else {
        return Vec::new();
    };
    let required = schema["data"]["request"]["properties"]["context"]["required"].as_array();
    let mut fields = Vec::new();
    for name in CONTEXT_FIELDS {
        let Some(field_schema) = ctx_props.get(name) else {
            continue;
        };
        if field_schema.get("type") == Some(&json!("null")) {
            continue;
        }
        if payload_props.is_some_and(|props| props.contains_key(name)) {
            continue;
        }
        let is_required = required.is_some_and(|req| req.iter().any(|item| item == name));
        fields.push((name, field_schema.clone(), is_required));
    }
    fields
}

impl Server {
    pub fn new(settings: McpSettings, execute: impl FnMut(Value) -> Value + 'static) -> Self {
        Self {
            settings,
            execute: Box::new(execute),
            counter: 0,
        }
    }

    fn call(&mut self, command: &str, payload: Value) -> Value {
        self.call_with_context(command, Map::new(), payload)
    }

    fn call_with_context(
        &mut self,
        command: &str,
        context_extra: Map<String, Value>,
        payload: Value,
    ) -> Value {
        self.counter += 1;
        let req = request(
            command,
            format!("mcp-{}", self.counter),
            context_extra,
            payload,
        );
        (self.execute)(req)
    }

    fn allowed(&self, command: &str) -> bool {
        self.settings.allowed_tools == AllowedTools::All || is_read_only(command)
    }

    fn needs_confirm(&self, command: &str) -> bool {
        self.settings.confirm_destructive && !is_read_only(command)
    }

    /// Supported, policy-allowed commands in capability order; fails closed on host errors.
    fn commands(&mut self) -> Result<Vec<String>, (i64, String)> {
        let caps = self.call("capabilities", json!({}));
        if caps["ok"] != json!(true) {
            return Err((
                -32603,
                host_error_message(&caps, "Host capabilities query failed"),
            ));
        }
        Ok(caps["data"]["commands"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["status"] == "supported")
            .filter_map(|c| c["command"].as_str().map(str::to_owned))
            .filter(|c| self.allowed(c))
            .collect())
    }

    fn fetch_schema(&mut self, command: &str) -> Result<Value, (i64, String)> {
        let schema = self.call("schema", json!({ "command": command }));
        if schema["ok"] != json!(true) {
            return Err((
                -32603,
                host_error_message(&schema, "Host schema query failed"),
            ));
        }
        Ok(schema)
    }

    fn tool(&mut self, command: &str) -> Result<Value, (i64, String)> {
        let schema = self.fetch_schema(command)?;
        let mut input = schema["data"]["request"]["properties"]["payload"].clone();
        if !input.is_object() {
            input = json!({"type": "object"});
        } else if input.get("type").is_none() {
            input["type"] = json!("object");
        }
        let payload_props = input.get("properties").and_then(Value::as_object).cloned();
        for (field, field_schema, is_required) in
            supported_context_fields(&schema, payload_props.as_ref())
        {
            input["properties"][field] = field_schema;
            if is_required {
                push_required(&mut input, field);
            }
        }
        if self.needs_confirm(command) {
            input["properties"]["confirm"] = json!({
                "const": true,
                "description": "Required: confirms a call that writes files or state"
            });
            push_required(&mut input, "confirm");
        }
        let read_only = is_read_only(command);
        Ok(json!({
            "name": command,
            "description": format!("kinekino `{command}` (see `kinekino schema`)"),
            "inputSchema": input,
            "annotations": {"readOnlyHint": read_only, "destructiveHint": !read_only, "openWorldHint": false},
        }))
    }

    fn tools_call(&mut self, params: &Value) -> Result<Value, (i64, String)> {
        let name = params["name"]
            .as_str()
            .ok_or((-32602, "tools/call needs name".to_owned()))?;
        let commands = self.commands()?;
        if !commands.iter().any(|c| c == name) {
            return Err((-32602, "Unknown or disallowed tool".to_owned()));
        }
        let mut payload = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if !payload.is_object() {
            return Err((-32602, "arguments must be an object".to_owned()));
        }
        if self.needs_confirm(name) {
            if payload.get("confirm") != Some(&json!(true)) {
                return Err((
                    -32602,
                    "This tool writes; pass \"confirm\": true".to_owned(),
                ));
            }
            if let Some(obj) = payload.as_object_mut() {
                obj.remove("confirm");
            }
        }
        let schema = self.fetch_schema(name)?;
        let payload_props =
            schema["data"]["request"]["properties"]["payload"]["properties"].as_object();
        let context_fields = supported_context_fields(&schema, payload_props);
        let mut context_extra = Map::new();
        if let Some(obj) = payload.as_object_mut() {
            for (field, _, _) in context_fields {
                if let Some(value) = obj.remove(field) {
                    context_extra.insert(field.to_owned(), value);
                }
            }
        }
        let response = self.call_with_context(name, context_extra, payload);
        let ok = response["ok"] == json!(true);
        Ok(json!({
            "content": [{"type": "text", "text": response.to_string()}],
            "structuredContent": response,
            "isError": !ok,
        }))
    }

    /// Handles one JSON-RPC message; notifications produce no reply.
    pub fn handle(&mut self, message: Value) -> Option<Value> {
        let id = message.get("id").cloned()?;
        let method = message["method"].as_str().unwrap_or_default().to_owned();
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let result = match method.as_str() {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let version = PROTOCOL_VERSIONS
                    .iter()
                    .find(|v| **v == asked)
                    .unwrap_or(&PROTOCOL_VERSIONS[0]);
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "kinekino", "version": env!("CARGO_PKG_VERSION")},
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => self.commands().and_then(|cmds| {
                cmds.iter()
                    .map(|c| self.tool(c))
                    .collect::<Result<Vec<Value>, _>>()
                    .map(|tools| json!({ "tools": tools }))
            }),
            "tools/call" => self.tools_call(&params),
            "" => Err((-32600, "Invalid request".to_owned())),
            _ => Err((-32601, "Method not found".to_owned())),
        };
        Some(match result {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err((code, message)) => rpc_error(id, code, &message),
        })
    }

    /// Reads newline-delimited messages until EOF.
    pub fn serve(&mut self, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let reply = match serde_json::from_str::<Value>(&line) {
                Ok(message) if message.is_object() => self.handle(message),
                Ok(_) => Some(rpc_error(Value::Null, -32600, "Invalid request")),
                Err(_) => Some(rpc_error(Value::Null, -32700, "Parse error")),
            };
            if let Some(reply) = reply {
                writeln!(output, "{reply}")?;
                output.flush()?;
            }
        }
        Ok(())
    }
}

fn invalid_usage(message: impl Into<String>) -> PortError {
    PortError::new(ErrorCode::InvalidInput, message)
}

pub fn parse_serve_args(args: &crate::Args) -> PortResult<ServeOptions> {
    if args.get(1) != Some("serve") {
        return Err(invalid_usage(
            "usage: kinekino mcp serve [--endpoint <endpoint> [--transport-timeout-ms <10..30000>]]",
        ));
    }
    let mut endpoint: Option<String> = None;
    let mut raw_timeout: Option<&str> = None;
    let mut index = 2;
    while let Some(arg) = args.get(index) {
        match arg {
            "--endpoint" => {
                if endpoint.is_some() {
                    return Err(invalid_usage("Duplicate --endpoint option"));
                }
                index += 1;
                let value = args
                    .get(index)
                    .filter(|v| !v.starts_with("--"))
                    .ok_or_else(|| invalid_usage("--endpoint requires a value"))?;
                endpoint = Some(value.to_owned());
            }
            "--transport-timeout-ms" => {
                if raw_timeout.is_some() {
                    return Err(invalid_usage("Duplicate --transport-timeout-ms option"));
                }
                index += 1;
                let value = args
                    .get(index)
                    .filter(|v| !v.starts_with("--"))
                    .ok_or_else(|| invalid_usage("--transport-timeout-ms requires a value"))?;
                raw_timeout = Some(value);
            }
            _ => {
                return Err(invalid_usage(
                    "usage: kinekino mcp serve [--endpoint <endpoint> [--transport-timeout-ms <10..30000>]]",
                ));
            }
        }
        index += 1;
    }
    if raw_timeout.is_some() && endpoint.is_none() {
        return Err(invalid_usage("Transport timeout requires --endpoint"));
    }
    let transport_timeout =
        kinekino_host::parse_transport_timeout_ms(raw_timeout).map_err(invalid_usage)?;
    if let Some(ep) = endpoint.as_deref() {
        kinekino_host::validate_endpoint(ep, transport_timeout).map_err(invalid_usage)?;
    }
    Ok(ServeOptions {
        endpoint,
        transport_timeout,
    })
}

/// `mcp serve`: refuses unless `settings.mcp.enabled` is true.
pub fn run(args: &crate::Args, env: &crate::Env) -> PortResult<()> {
    let options = parse_serve_args(args)?;
    let settings = crate::settings::mcp(&crate::settings::load(env)?)?;
    if !settings.enabled {
        return Err(PortError::new(
            ErrorCode::InvalidInput,
            "MCP is disabled; run `kinekino settings set mcp.enabled true`",
        ));
    }
    let stdin = std::io::stdin();
    let mut server = match options.endpoint {
        Some(endpoint) => {
            let timeout = options.transport_timeout;
            Server::new(settings, move |req| {
                kinekino_host::execute_endpoint_value(&endpoint, timeout, req)
            })
        }
        None => Server::new(settings, kinekino_host::execute_value),
    };
    server
        .serve(stdin.lock(), std::io::stdout().lock())
        .map_err(|e| PortError::new(ErrorCode::Io, e.to_string()))
}

#[cfg(test)]
#[path = "mcp_tests.rs"]
mod tests;
