//! OS-neutral DevTools protocol session port shared between browser adapters and observers
//! (ADR 20261109071720 decision 2).
use super::error::PortResult;
use serde_json::Value;
use std::path::Path;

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

/// Full OS-neutral browser session port driving a provider worker (ADR 20261109071720).
pub trait BrowserSessionPort: BrowserProtocolSession + Send {
    /// Navigates the page target to `url`.
    fn navigate(&mut self, url: &str) -> PortResult<()>;
    /// Evaluates a JavaScript expression in the page and returns its JSON value.
    fn eval_json(&mut self, script: &str) -> PortResult<Value>;
    /// Identifies the running browser engine version string.
    fn engine_version(&self) -> String;
    /// Closes the browser session and releases its child process.
    fn close(self: Box<Self>) -> PortResult<()>;
}

/// Factory that validates engine capabilities and launches a [`BrowserSessionPort`]
/// for a provider profile directory (ADR 20261109071720 decisions 2–3).
pub trait BrowserSessionFactory: Send + Sync {
    fn launch(&self, profile_root: &Path) -> PortResult<Box<dyn BrowserSessionPort>>;
}
