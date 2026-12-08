//! In-process and explicit-endpoint execution for the MCP surface: shares the same validation
//! and transport path as `kinekino --input -`.
use super::{Request, Response, execute_local, invalid};
use kinekino_player::application::api::ApplicationClient;
use kinekino_player::infrastructure::local_host::{EndpointClient, TransportOptions};
use std::time::Duration;

/// Parses an optional `--transport-timeout-ms` value (`10..=30000` ms, default 5000 ms).
pub fn parse_transport_timeout_ms(raw: Option<&str>) -> Result<Duration, String> {
    super::transport_timeout::parse_ms(raw).map_err(|error| error.message)
}

/// Validates explicit endpoint syntax and transport options before entering the MCP loop.
pub fn validate_endpoint(endpoint: &str, timeout: Duration) -> Result<(), String> {
    kinekino_platform::install();
    EndpointClient::new(endpoint, TransportOptions { timeout })
        .map(|_| ())
        .map_err(|error| error.message)
}

/// Executes one request JSON (`{"command", "context", "payload"}`) and returns the response JSON.
pub fn execute_value(request: serde_json::Value) -> serde_json::Value {
    let response = match serde_json::from_value::<Request>(request) {
        Ok(request) => match request.validate() {
            Ok(()) => execute_local(&[], request),
            Err(error) => Response::failure("mcp".into(), error),
        },
        Err(_) => Response::failure(
            "mcp".into(),
            invalid("Invalid request JSON or unknown field"),
        ),
    };
    serde_json::to_value(&response).unwrap_or_default()
}

/// Executes one request JSON against an explicit local host endpoint.
/// Never falls back silently to in-process execution.
pub fn execute_endpoint_value(
    endpoint: &str,
    timeout: Duration,
    request: serde_json::Value,
) -> serde_json::Value {
    kinekino_platform::install();
    let response = match serde_json::from_value::<Request>(request) {
        Ok(request) => match request.validate() {
            Ok(()) => {
                let req_id = request.context.request_id.clone();
                match EndpointClient::new(endpoint, TransportOptions { timeout }) {
                    Ok(client) => client.execute(request),
                    Err(error) => Response::failure(req_id, error),
                }
            }
            Err(error) => Response::failure("mcp".into(), error),
        },
        Err(_) => Response::failure(
            "mcp".into(),
            invalid("Invalid request JSON or unknown field"),
        ),
    };
    serde_json::to_value(&response).unwrap_or_default()
}
