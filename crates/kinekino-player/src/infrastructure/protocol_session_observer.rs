//! OS-neutral browser provider observer backed by `kinekino_core::port::browser_protocol::BrowserProtocolSession`
//! (ADR 20261109071720 decision 2).
//!
//! Drives network, frame, child-target and response-body observation through the core port
//! so the same observer logic runs on Windows WebView2, Linux Chrome/CDP and in-process fakes.
use crate::application::{
    api::{ApiError, ErrorCode},
    browser_network::{MAX_RESPONSE_BYTES, NetworkEvent, ProtocolSession, decode},
};
use crate::domain::api_values::DecimalU64;
use kinekino_core::port::PortError;
use kinekino_core::port::browser_protocol::BrowserProtocolSession;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// CDP events observed by the provider. Any other event emitted by the engine is ignored.
pub const PROVIDER_EVENTS: &[&str] = &[
    "Target.attachedToTarget",
    "Target.detachedFromTarget",
    "Page.frameAttached",
    "Page.frameNavigated",
    "Page.frameDetached",
    "Network.requestWillBeSent",
    "Network.requestWillBeSentExtraInfo",
    "Network.responseReceived",
    "Network.loadingFinished",
    "Network.loadingFailed",
];

/// One decoded protocol observation tagged with the session it arrived on.
#[derive(Clone)]
pub struct ObservedProtocolEvent {
    pub received_unix_ms: DecimalU64,
    pub session: ProtocolSession,
    pub event: NetworkEvent,
}

/// Drives `Page`, `Network`, `Target` auto-attach and `Network.getResponseBody` over any
/// [`BrowserProtocolSession`].
#[derive(Debug, Default)]
pub struct ProtocolSessionObserver {
    started: bool,
    attached_children: BTreeSet<String>,
}

impl ProtocolSessionObserver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Enables `Page` and `Network` on the root page session, fetches the initial frame tree,
    /// and turns on paused child-target auto-attach.
    pub fn start(
        &mut self,
        session: &mut dyn BrowserProtocolSession,
        now_unix_ms: DecimalU64,
    ) -> Result<Vec<ObservedProtocolEvent>, ApiError> {
        session
            .call(None, "Page.enable", json!({}))
            .map_err(|e| engine_err("Page.enable", e))?;
        session
            .call(None, "Network.enable", json!({}))
            .map_err(|e| engine_err("Network.enable", e))?;
        let frame_tree = session
            .call(None, "Page.getFrameTree", json!({}))
            .map_err(|e| engine_err("Page.getFrameTree", e))?;
        session
            .set_auto_attach(true)
            .map_err(|e| engine_err("Target.setAutoAttach", e))?;
        self.started = true;

        let mut out = Vec::new();
        if let Some(event) = decode_frame_tree(&frame_tree)? {
            out.push(ObservedProtocolEvent {
                received_unix_ms: now_unix_ms,
                session: ProtocolSession::Default,
                event,
            });
        }
        Ok(out)
    }

    /// Drains queued protocol events, decodes provider events, and initializes any newly
    /// attached child targets before resuming them.
    pub fn poll(
        &mut self,
        session: &mut dyn BrowserProtocolSession,
        now_unix_ms: DecimalU64,
    ) -> Result<Vec<ObservedProtocolEvent>, ApiError> {
        let raw_events = session.drain_protocol_events();
        let mut observed = Vec::new();
        for raw in raw_events {
            if !PROVIDER_EVENTS.contains(&raw.method.as_str()) {
                continue;
            }
            let session_id = map_session(raw.session.as_deref())?;
            let json_text = serde_json::to_string(&raw.params).map_err(|e| {
                ApiError::new(
                    ErrorCode::EngineFailed,
                    format!("Protocol event serialization failed: {e}"),
                )
            })?;
            let event = decode(&raw.method, &json_text)?;
            self.handle_target_lifecycle(session, now_unix_ms, &event, &mut observed)?;
            observed.push(ObservedProtocolEvent {
                received_unix_ms: now_unix_ms,
                session: session_id,
                event,
            });
        }
        Ok(observed)
    }

    /// Reads a response body through `Network.getResponseBody` on the target session.
    /// Returns `Ok(None)` if the body is unavailable or exceeds `MAX_RESPONSE_BYTES`.
    pub fn read_response_body(
        &self,
        session: &mut dyn BrowserProtocolSession,
        target: &ProtocolSession,
        request_id: &str,
    ) -> Result<Option<String>, ApiError> {
        let child_id = match target {
            ProtocolSession::Default => None,
            ProtocolSession::Target(id) => Some(id.as_str()),
            ProtocolSession::Unavailable => return Ok(None),
        };
        let value = match session.call(
            child_id,
            "Network.getResponseBody",
            json!({ "requestId": request_id }),
        ) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };
        let encoded = serde_json::to_string(&value).map_err(|e| {
            ApiError::new(
                ErrorCode::EngineFailed,
                format!("Response body serialization failed: {e}"),
            )
        })?;
        if encoded.len() > MAX_RESPONSE_BYTES.saturating_mul(2) {
            return Ok(None);
        }
        Ok(Some(encoded))
    }

    /// Disables auto-attach and clears tracked child sessions.
    pub fn stop(&mut self, session: &mut dyn BrowserProtocolSession) -> Result<(), ApiError> {
        if self.started {
            session
                .set_auto_attach(false)
                .map_err(|e| engine_err("Target.setAutoAttach(false)", e))?;
            self.started = false;
        }
        self.attached_children.clear();
        Ok(())
    }

    /// Currently attached child target session IDs.
    pub fn attached_children(&self) -> &BTreeSet<String> {
        &self.attached_children
    }

    fn handle_target_lifecycle(
        &mut self,
        session: &mut dyn BrowserProtocolSession,
        now_unix_ms: DecimalU64,
        event: &NetworkEvent,
        observed: &mut Vec<ObservedProtocolEvent>,
    ) -> Result<(), ApiError> {
        match event {
            NetworkEvent::TargetAttached {
                session_id,
                waiting_for_debugger,
                ..
            } => {
                if self.attached_children.insert(session_id.clone()) {
                    let child = Some(session_id.as_str());
                    let _ = session.call(child, "Page.enable", json!({}));
                    let _ = session.call(child, "Network.enable", json!({}));
                    if let Ok(tree) = session.call(child, "Page.getFrameTree", json!({}))
                        && let Some(frame_event) = decode_frame_tree(&tree)?
                    {
                        observed.push(ObservedProtocolEvent {
                            received_unix_ms: now_unix_ms,
                            session: ProtocolSession::Target(session_id.clone()),
                            event: frame_event,
                        });
                    }
                    if *waiting_for_debugger {
                        session
                            .call(child, "Runtime.runIfWaitingForDebugger", json!({}))
                            .map_err(|e| engine_err("Runtime.runIfWaitingForDebugger", e))?;
                    }
                }
            }
            NetworkEvent::TargetDetached { session_id, .. } => {
                self.attached_children.remove(session_id);
            }
            _ => {}
        }
        Ok(())
    }
}

fn map_session(raw: Option<&str>) -> Result<ProtocolSession, ApiError> {
    match raw {
        None | Some("") => Ok(ProtocolSession::Default),
        Some(id) => ProtocolSession::from_observed(Some(id)),
    }
}

fn decode_frame_tree(value: &Value) -> Result<Option<NetworkEvent>, ApiError> {
    if value.get("frameTree").is_none() {
        return Ok(None);
    }
    let text = serde_json::to_string(value).map_err(|e| {
        ApiError::new(
            ErrorCode::EngineFailed,
            format!("FrameTree serialization failed: {e}"),
        )
    })?;
    decode("Page.getFrameTree", &text).map(Some)
}

fn engine_err(method: &str, err: PortError) -> ApiError {
    ApiError::new(
        ErrorCode::EngineFailed,
        format!("ProtocolSession {method} failed: {err}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use kinekino_core::port::browser_protocol::BrowserProtocolEvent;
    use kinekino_core::port::{ErrorCode as PortErrorCode, PortResult};
    use std::collections::VecDeque;

    #[derive(Default)]
    struct FakeProtocolSession {
        calls: Vec<(Option<String>, String, Value)>,
        auto_attach_history: Vec<bool>,
        queued_events: VecDeque<BrowserProtocolEvent>,
        body_response: Option<PortResult<Value>>,
    }

    impl BrowserProtocolSession for FakeProtocolSession {
        fn call(
            &mut self,
            session: Option<&str>,
            method: &str,
            params: Value,
        ) -> PortResult<Value> {
            self.calls
                .push((session.map(str::to_owned), method.to_owned(), params));
            match method {
                "Page.getFrameTree" => Ok(json!({
                    "frameTree": {
                        "frame": {
                            "id": if session.is_some() { "child-frame" } else { "root-frame" },
                            "loaderId": "loader-1",
                            "url": "https://example.invalid/watch"
                        }
                    }
                })),
                "Network.getResponseBody" => self
                    .body_response
                    .take()
                    .unwrap_or_else(|| Ok(json!({ "body": "#EXTM3U", "base64Encoded": false }))),
                _ => Ok(json!({})),
            }
        }

        fn drain_protocol_events(&mut self) -> Vec<BrowserProtocolEvent> {
            self.queued_events.drain(..).collect()
        }

        fn set_auto_attach(&mut self, on: bool) -> PortResult<()> {
            self.auto_attach_history.push(on);
            Ok(())
        }
    }

    fn ts(ms: u64) -> DecimalU64 {
        DecimalU64(ms)
    }

    #[test]
    fn start_enables_page_network_frame_tree_and_auto_attach() {
        let mut fake = FakeProtocolSession::default();
        let mut obs = ProtocolSessionObserver::new();
        let initial = obs.start(&mut fake, ts(1000)).unwrap();
        assert_eq!(fake.auto_attach_history, vec![true]);
        let methods: Vec<&str> = fake.calls.iter().map(|(_, m, _)| m.as_str()).collect();
        assert_eq!(
            methods,
            ["Page.enable", "Network.enable", "Page.getFrameTree"]
        );
        assert_eq!(initial.len(), 1);
        assert_eq!(initial[0].session, ProtocolSession::Default);
        assert!(matches!(initial[0].event, NetworkEvent::FrameTree { .. }));

        obs.stop(&mut fake).unwrap();
        assert_eq!(fake.auto_attach_history, vec![true, false]);
    }

    #[test]
    fn poll_initializes_paused_child_target_and_forwards_events() {
        let mut fake = FakeProtocolSession::default();
        let mut obs = ProtocolSessionObserver::new();
        obs.start(&mut fake, ts(1000)).unwrap();
        fake.calls.clear();

        fake.queued_events.push_back(BrowserProtocolEvent {
            session: None,
            method: "Runtime.consoleAPICalled".into(),
            params: json!({}),
        });
        fake.queued_events.push_back(BrowserProtocolEvent {
            session: None,
            method: "Target.attachedToTarget".into(),
            params: json!({
                "sessionId": "child-sess-1",
                "targetInfo": {
                    "targetId": "target-1",
                    "type": "iframe",
                    "title": "",
                    "url": "https://example.invalid/embed"
                },
                "waitingForDebugger": true
            }),
        });
        fake.queued_events.push_back(BrowserProtocolEvent {
            session: Some("child-sess-1".into()),
            method: "Network.responseReceived".into(),
            params: json!({
                "requestId": "req-1",
                "loaderId": "loader-1",
                "type": "XHR",
                "response": {
                    "url": "https://example.invalid/playlist.m3u8",
                    "status": 200,
                    "mimeType": "application/vnd.apple.mpegurl"
                }
            }),
        });
        fake.queued_events.push_back(BrowserProtocolEvent {
            session: None,
            method: "Target.detachedFromTarget".into(),
            params: json!({ "sessionId": "child-sess-1", "targetId": "target-1" }),
        });

        let events = obs.poll(&mut fake, ts(2000)).unwrap();
        // Child initialization emitted FrameTree + TargetAttached + Response + TargetDetached
        assert_eq!(events.len(), 4);
        assert!(obs.attached_children().is_empty());

        let child_calls: Vec<(Option<&str>, &str)> = fake
            .calls
            .iter()
            .map(|(s, m, _)| (s.as_deref(), m.as_str()))
            .collect();
        assert_eq!(
            child_calls,
            [
                (Some("child-sess-1"), "Page.enable"),
                (Some("child-sess-1"), "Network.enable"),
                (Some("child-sess-1"), "Page.getFrameTree"),
                (Some("child-sess-1"), "Runtime.runIfWaitingForDebugger"),
            ]
        );
        assert_eq!(
            events[2].session,
            ProtocolSession::Target("child-sess-1".into())
        );
        assert!(matches!(events[2].event, NetworkEvent::Response { .. }));
    }

    #[test]
    fn read_response_body_routes_to_session_and_handles_unavailable() {
        let mut fake = FakeProtocolSession::default();
        let obs = ProtocolSessionObserver::new();
        let body = obs
            .read_response_body(&mut fake, &ProtocolSession::Target("c1".into()), "req-42")
            .unwrap()
            .expect("body present");
        assert!(body.contains("#EXTM3U"));
        assert_eq!(fake.calls[0].0.as_deref(), Some("c1"));
        assert_eq!(fake.calls[0].1, "Network.getResponseBody");

        fake.body_response = Some(Err(PortError::new(PortErrorCode::Io, "evicted")));
        assert_eq!(
            obs.read_response_body(&mut fake, &ProtocolSession::Default, "req-43")
                .unwrap(),
            None
        );
        assert_eq!(
            obs.read_response_body(&mut fake, &ProtocolSession::Unavailable, "req-44")
                .unwrap(),
            None
        );
    }
}
