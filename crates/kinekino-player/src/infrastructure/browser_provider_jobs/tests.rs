use super::*;
use crate::{
    application::{
        api::{PlayerSdk, Request, RequestContext},
        catalog::CatalogParser,
    },
    infrastructure::{
        local_host::{LocalHost, TransportOptions},
        subtitle_files::SubtitleFiles,
    },
};
use kinekino_core::{
    port::{
        PortResult,
        browser_protocol::{
            BrowserProtocolEvent, BrowserProtocolSession, BrowserSessionFactory, BrowserSessionPort,
        },
    },
    source::document::{
        CatalogError, CatalogPage, Entry as PageEntry, ErrorKind, PageLocation, Provenance,
        RawDocument,
    },
};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};

struct FakeSession {
    events: VecDeque<BrowserProtocolEvent>,
    last_url: String,
}
impl BrowserProtocolSession for FakeSession {
    fn call(&mut self, _: Option<&str>, method: &str, _: Value) -> PortResult<Value> {
        match method {
            "Page.getFrameTree" => Ok(json!({
                "frameTree": { "frame": { "id": "root", "loaderId": "l1", "url": "https://catalog.example.test/airing" } }
            })),
            _ => Ok(json!({})),
        }
    }
    fn drain_protocol_events(&mut self) -> Vec<BrowserProtocolEvent> {
        self.events.drain(..).collect()
    }
    fn set_auto_attach(&mut self, _: bool) -> PortResult<()> {
        Ok(())
    }
}
impl BrowserSessionPort for FakeSession {
    fn navigate(&mut self, url: &str) -> PortResult<()> {
        self.last_url = url.to_owned();
        self.events.push_back(BrowserProtocolEvent {
            session: None,
            method: "Page.frameNavigated".into(),
            params: json!({ "frame": { "id": "root", "loaderId": "l2", "url": url } }),
        });
        Ok(())
    }
    fn eval_json(&mut self, _: &str) -> PortResult<Value> {
        Ok(json!({
            "url": self.last_url,
            "html": "<html><body><h1>Fixture</h1><a href='/c/alpha'>Alpha</a></body></html>"
        }))
    }
    fn engine_version(&self) -> String {
        "fake-cdp/1".into()
    }
    fn close(self: Box<Self>) -> PortResult<()> {
        Ok(())
    }
}
struct FakeFactory;
impl BrowserSessionFactory for FakeFactory {
    fn launch(&self, _: &Path) -> PortResult<Box<dyn BrowserSessionPort>> {
        Ok(Box::new(FakeSession {
            events: VecDeque::new(),
            last_url: String::new(),
        }))
    }
}
struct TestCatalogParser;
impl CatalogParser for TestCatalogParser {
    fn revision(&self) -> &str {
        "test-parser/1"
    }
    fn parse(&self, _: &RawDocument) -> Result<CatalogPage, CatalogError> {
        Err(CatalogError::new(
            ErrorKind::UnsupportedContent,
            "test parser handles dom only",
        ))
    }
    fn parse_html(
        &self,
        location: &PageLocation,
        _html: &str,
        provenance: Provenance,
    ) -> Result<CatalogPage, CatalogError> {
        let target = location.resolve("/c/alpha")?;
        Ok(CatalogPage {
            title: "Fixture".into(),
            series: None,
            entries: vec![PageEntry {
                id: target.stable_id(),
                title: "Alpha".into(),
                url: target.as_str().to_owned(),
            }],
            next_page: None,
            provenance,
        })
    }
}

#[test]
fn provider_jobs_host_protocol_executes_catalog_search_and_shuts_down() {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let base = std::env::temp_dir().join(format!(
        "kk-prov-proto-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let (jobs_root, catalog_root, profile_root) = (
        base.join("jobs"),
        base.join("catalog"),
        base.join("profile"),
    );
    fs::create_dir_all(&jobs_root).unwrap();
    fs::create_dir_all(&catalog_root).unwrap();
    fs::create_dir_all(&profile_root).unwrap();

    let host = ProviderJobsHost::start_retaining_protocol_with_parser(
        &jobs_root,
        &catalog_root,
        &profile_root,
        Arc::new(FakeFactory),
        Arc::new(TestCatalogParser),
    )
    .unwrap_or_else(|e| panic!("start_retaining_protocol failed: {:?}", e.error()));

    let marker: Value =
        serde_json::from_slice(&fs::read(profile_root.join("provider-profile.json")).unwrap())
            .unwrap();
    assert_eq!(marker["engine"], "protocol-provider");

    let sdk = Arc::new(
        PlayerSdk::new(SubtitleFiles)
            .with_jobs(host.jobs())
            .with_catalog(host.catalog()),
    );
    let local = LocalHost::start(sdk.clone(), TransportOptions::default()).unwrap();
    let submit = sdk.execute(Request {
        command: "jobs.submit".into(),
        context: RequestContext {
            api_version: "1".into(),
            request_id: "p1".into(),
            idempotency_key: Some("k-proto-1".into()),
            expected_revision: None,
            timeout_ms: None,
        },
        payload: json!({
            "operation": "catalog.search",
            "parameters": { "category": "airing" },
            "execution_timeout_ms": "30000"
        }),
    });
    assert!(submit.ok, "{submit:?}");
    let job_id = submit.data.unwrap()["job"]["job_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let deadline = Instant::now() + Duration::from_secs(30);
    let state = loop {
        let get = sdk.execute(Request {
            context: RequestContext::default(),
            command: "jobs.get".into(),
            payload: json!({ "job_id": job_id }),
        });
        assert!(get.ok, "{get:?}");
        let state = get.data.unwrap()["state"].as_str().unwrap().to_owned();
        if state == "completed" || state == "failed" || Instant::now() >= deadline {
            break state;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(state, "completed");

    drop(local);
    drop(sdk);
    let shutdown_deadline = Instant::now() + Duration::from_secs(30);
    let mut pending = host.begin_shutdown(shutdown_deadline);
    let complete = loop {
        match pending.poll(shutdown_deadline) {
            ProviderShutdownOutcome::Complete(done) => break done,
            ProviderShutdownOutcome::Pending(next) => {
                pending = next;
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    };
    assert!(complete.errors.first().is_none());
    let receipt = complete.receipt.unwrap();
    assert!(receipt.browser_worker_exited);
    assert_eq!(receipt.jobs.completed_total, 1);
    let _ = fs::remove_dir_all(&base);
}
