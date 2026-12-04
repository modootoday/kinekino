use super::*;
use kinekino_core::port::browser_protocol::{BrowserProtocolEvent, BrowserProtocolSession};
use serde_json::{Value, json};
use std::collections::VecDeque;

struct FakeSession {
    events: VecDeque<BrowserProtocolEvent>,
    last_url: String,
}

impl BrowserProtocolSession for FakeSession {
    fn call(
        &mut self,
        _session: Option<&str>,
        method: &str,
        _params: Value,
    ) -> kinekino_core::port::PortResult<Value> {
        match method {
            "Page.getFrameTree" => Ok(json!({
                "frameTree": {
                    "frame": {
                        "id": "root",
                        "loaderId": "l1",
                        "url": "https://example.invalid/watch"
                    }
                }
            })),
            _ => Ok(json!({})),
        }
    }

    fn drain_protocol_events(&mut self) -> Vec<BrowserProtocolEvent> {
        self.events.drain(..).collect()
    }

    fn set_auto_attach(&mut self, _on: bool) -> kinekino_core::port::PortResult<()> {
        Ok(())
    }
}

impl BrowserSessionPort for FakeSession {
    fn navigate(&mut self, url: &str) -> kinekino_core::port::PortResult<()> {
        self.last_url = url.to_owned();
        self.events.push_back(BrowserProtocolEvent {
            session: None,
            method: "Page.frameNavigated".into(),
            params: json!({
                "frame": {
                    "id": "root",
                    "loaderId": "l2",
                    "url": url
                }
            }),
        });
        Ok(())
    }

    fn eval_json(&mut self, _script: &str) -> kinekino_core::port::PortResult<Value> {
        Ok(json!({
            "url": self.last_url,
            "html": "<html><body><h1>Fixture</h1></body></html>"
        }))
    }

    fn engine_version(&self) -> String {
        "fake-cdp/1".into()
    }

    fn close(self: Box<Self>) -> kinekino_core::port::PortResult<()> {
        Ok(())
    }
}

struct FakeFactory {
    fail: bool,
}

impl BrowserSessionFactory for FakeFactory {
    fn launch(
        &self,
        _profile_root: &Path,
    ) -> kinekino_core::port::PortResult<Box<dyn BrowserSessionPort>> {
        if self.fail {
            return Err(PortError::new(
                PortErrorCode::Unsupported,
                "no capable browser engine: chrome-cdp not available",
            ));
        }
        Ok(Box::new(FakeSession {
            events: VecDeque::new(),
            last_url: String::new(),
        }))
    }
}

fn wait_ready(owner: &dyn BrowserProviderOwner) -> BrowserHostSnapshot {
    for _ in 0..200 {
        let snap = owner.shutdown_snapshot().unwrap();
        if snap.state != BrowserHostState::Starting {
            return snap;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("protocol browser host stayed Starting");
}

#[test]
fn protocol_browser_host_captures_document_and_shuts_down_cleanly() {
    let dir = std::env::temp_dir().join(format!(
        "kk-proto-provider-{}-{}",
        std::process::id(),
        now_ms().0
    ));
    std::fs::create_dir_all(&dir).unwrap();

    let host = ProtocolBrowserHost::start(&dir, Arc::new(FakeFactory { fail: false })).unwrap();
    let owner = host.owner();
    let port = host.port();
    assert_eq!(wait_ready(owner.as_ref()).state, BrowserHostState::Ready);

    let request = ValidatedBrowserRequest::new(BrowserRequest {
        request_id: "proto-req-1".into(),
        operation: BrowserOperation::ReadCatalog,
        url: "https://catalog.example.test/방영중".into(),
        timeout_ms: DecimalU64(10_000),
        blocking_enabled: false,
    })
    .unwrap();
    let ticket = port.try_start(request).unwrap();

    let snap = (0..200)
        .find_map(|_| match port.poll(&ticket) {
            Ok(s) if s.state.terminal() => Some(s),
            Ok(_) => {
                std::thread::sleep(Duration::from_millis(10));
                None
            }
            Err(e) if e.code == ErrorCode::ResourceExhausted => {
                std::thread::sleep(Duration::from_millis(5));
                None
            }
            Err(e) => panic!("unexpected poll error: {e:?}"),
        })
        .expect("work reached terminal state");
    assert_eq!(snap.state, BrowserWorkState::Succeeded);
    let doc = snap.document.expect("captured document");
    assert_eq!(
        doc.final_url,
        "https://catalog.example.test/%EB%B0%A9%EC%98%81%EC%A4%91"
    );
    assert!(std::str::from_utf8(&doc.body).unwrap().contains("Fixture"));

    port.release(&ticket).unwrap();
    owner.request_shutdown().unwrap();
    let exited = (0..200).any(|_| {
        if owner.shutdown_snapshot().unwrap().worker_exited {
            true
        } else {
            std::thread::sleep(Duration::from_millis(10));
            false
        }
    });
    assert!(exited, "worker exited cleanly on shutdown");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn protocol_browser_host_surfaces_unsupported_engine_launch_failure() {
    let dir = std::env::temp_dir().join(format!(
        "kk-proto-provider-fail-{}-{}",
        std::process::id(),
        now_ms().0
    ));
    std::fs::create_dir_all(&dir).unwrap();

    let host = ProtocolBrowserHost::start(&dir, Arc::new(FakeFactory { fail: true })).unwrap();
    let owner = host.owner();
    let snap = wait_ready(owner.as_ref());
    assert_eq!(snap.state, BrowserHostState::Failed);
    assert!(snap.worker_exited);
    let err = snap.failure.expect("failure recorded");
    assert_eq!(err.code, ErrorCode::Unsupported);
    let _ = std::fs::remove_dir_all(&dir);
}
