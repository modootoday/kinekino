//! OS-neutral DevTools protocol session port shared between browser adapters and observers
//! (ADR 20261109071720 decision 2).
use super::error::PortResult;
use serde_json::Value;

/// One protocol event, tagged with the child session ID when auto-attach is active.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowserProtocolEvent {
    pub session: Option<String>,
    pub method: String,
    pub params: Value,
}

/// Port-level DevTools protocol session on a browser page target.
pub trait BrowserProtocolSession {
    /// Sends `method` with JSON `params` to the page (`session: None`) or an attached child.
    fn call(&mut self, session: Option<&str>, method: &str, params: Value) -> PortResult<Value>;
    /// Drains protocol events observed since the last call.
    fn drain_protocol_events(&mut self) -> Vec<BrowserProtocolEvent>;
    /// Toggles paused auto-attach for child targets (frames, workers).
    fn set_auto_attach(&mut self, on: bool) -> PortResult<()>;
}
