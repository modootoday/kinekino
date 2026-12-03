//! DevTools protocol pass-through (ADR 20261109071720 decision 2).
//!
//! The browser provider reads network responses, response bodies, frames and child targets,
//! which the rest of the port does not carry. An adapter offers this only when it really
//! passes protocol calls through, and declares [`super::Capability::ProtocolSession`].

use kinekino_core::port::browser_protocol::{BrowserProtocolEvent, BrowserProtocolSession};
use kinekino_core::port::{ErrorCode, PortError, PortResult};

/// One protocol event, with the child session it came from when auto-attach is on.
#[derive(Debug, Clone, PartialEq)]
pub struct ProtocolEvent {
    pub session: Option<String>,
    pub method: String,
    pub params: serde_json::Value,
}

/// A DevTools protocol session on the engine's page target.
pub trait ProtocolSession {
    /// Sends `method` with JSON `params` to the page (`session: None`) or to an attached
    /// child session, and returns the result object.
    fn call(
        &mut self,
        session: Option<&str>,
        method: &str,
        params: serde_json::Value,
    ) -> super::EngineResult<serde_json::Value>;
    /// Drains protocol events observed since the last call.
    fn drain_protocol_events(&mut self) -> Vec<ProtocolEvent>;
    /// Attaches to child targets (frames, workers) as they appear, paused until resumed by
    /// the caller, so their events carry a session id.
    fn set_auto_attach(&mut self, on: bool) -> super::EngineResult<()>;
}

/// Adapts any [`ProtocolSession`] to the core [`BrowserProtocolSession`] port.
pub struct CoreProtocolBridge<'a, T: ProtocolSession + ?Sized>(pub &'a mut T);

fn map_engine_error(err: super::EngineError) -> PortError {
    let code = match err {
        super::EngineError::Unsupported(_) => ErrorCode::Unsupported,
        super::EngineError::Launch(_) => ErrorCode::Unavailable,
        super::EngineError::Call(_) => ErrorCode::Io,
    };
    PortError::new(code, err.to_string())
}

impl<T: ProtocolSession + ?Sized> BrowserProtocolSession for CoreProtocolBridge<'_, T> {
    fn call(
        &mut self,
        session: Option<&str>,
        method: &str,
        params: serde_json::Value,
    ) -> PortResult<serde_json::Value> {
        self.0
            .call(session, method, params)
            .map_err(map_engine_error)
    }

    fn drain_protocol_events(&mut self) -> Vec<BrowserProtocolEvent> {
        self.0
            .drain_protocol_events()
            .into_iter()
            .map(|e| BrowserProtocolEvent {
                session: e.session,
                method: e.method,
                params: e.params,
            })
            .collect()
    }

    fn set_auto_attach(&mut self, on: bool) -> PortResult<()> {
        self.0.set_auto_attach(on).map_err(map_engine_error)
    }
}
