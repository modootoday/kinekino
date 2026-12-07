//! OS-neutral `BrowserProviderPort` / `BrowserProviderOwner` implementation driven by
//! [`BrowserSessionFactory`] and [`ProtocolSessionObserver`] (ADR 20261109071720).
#[cfg(test)]
mod tests;

use crate::application::{
    api::{ApiError, ErrorCode},
    browser_provider::*,
};
use crate::domain::api_values::DecimalU64;
use crate::infrastructure::protocol_session_observer::ProtocolSessionObserver;
use kinekino_core::port::browser_protocol::{BrowserSessionFactory, BrowserSessionPort};
use kinekino_core::port::{ErrorCode as PortErrorCode, PortError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_PROTOCOL_COMMANDS: usize = 64;

enum Command {
    Start(BrowserTicket),
    Navigate(BrowserTicket, String),
    Cancel(BrowserTicket),
}

struct Shared {
    works: Vec<BrowserWork>,
    host: BrowserHostSnapshot,
    next_generation: u64,
}

struct Handle {
    shared: Arc<Mutex<Shared>>,
    commands: mpsc::SyncSender<Command>,
    shutdown: Arc<AtomicBool>,
    session_id: String,
}

/// OS-neutral browser provider host backed by any [`BrowserSessionFactory`]
/// (e.g. `CdpSessionFactory` on Linux Chrome/CDP or an in-process fake in tests).
pub struct ProtocolBrowserHost {
    handle: Arc<Handle>,
}

impl ProtocolBrowserHost {
    pub fn start(
        profile_root: &Path,
        factory: Arc<dyn BrowserSessionFactory>,
    ) -> Result<Self, ApiError> {
        if !profile_root.is_absolute() || !profile_root.is_dir() {
            return Err(err(
                ErrorCode::InvalidArgument,
                "Browser profile must be an existing absolute directory",
            ));
        }
        static SESSIONS: AtomicU64 = AtomicU64::new(1);
        let session_id = format!(
            "protocol-browser-{}-{}-{}",
            std::process::id(),
            now_ms().0,
            SESSIONS.fetch_add(1, Ordering::Relaxed)
        );
        let shared = Arc::new(Mutex::new(Shared {
            works: Vec::new(),
            next_generation: 1,
            host: BrowserHostSnapshot {
                state: BrowserHostState::Starting,
                worker_exited: false,
                failure: None,
            },
        }));
        let shutdown = Arc::new(AtomicBool::new(false));
        let (commands, receiver) = mpsc::sync_channel(MAX_PROTOCOL_COMMANDS);
        let handle = Arc::new(Handle {
            shared: Arc::clone(&shared),
            commands,
            shutdown: Arc::clone(&shutdown),
            session_id,
        });
        let profile = profile_root.to_path_buf();
        std::thread::Builder::new()
            .name("browser-provider-protocol".into())
            .spawn(move || run_worker(profile, factory, shared, shutdown, receiver))
            .map_err(|_| {
                err(
                    ErrorCode::EngineFailed,
                    "Protocol browser worker failed to start",
                )
            })?;
        Ok(Self { handle })
    }

    pub fn port(&self) -> Arc<dyn BrowserProviderPort> {
        self.handle.clone()
    }

    pub fn owner(&self) -> Arc<dyn BrowserProviderOwner> {
        self.handle.clone()
    }
}

impl Drop for ProtocolBrowserHost {
    fn drop(&mut self) {
        self.handle.shutdown.store(true, Ordering::Release);
    }
}

fn err(code: ErrorCode, message: impl Into<String>) -> ApiError {
    ApiError::new(code, message.into())
}

fn map_port_error(e: PortError) -> ApiError {
    let code = match e.code {
        PortErrorCode::Unsupported => ErrorCode::Unsupported,
        PortErrorCode::Unavailable => ErrorCode::NeedsInput,
        PortErrorCode::InvalidInput => ErrorCode::InvalidArgument,
        PortErrorCode::Timeout => ErrorCode::Timeout,
        _ => ErrorCode::EngineFailed,
    };
    ApiError::new(code, e.message)
}

pub(super) fn now_ms() -> DecimalU64 {
    DecimalU64(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
    )
}

fn find_work<'a>(
    state: &'a mut Shared,
    ticket: &BrowserTicket,
) -> Result<&'a mut BrowserWork, ApiError> {
    state
        .works
        .iter_mut()
        .find(|w| w.snapshot().ticket == *ticket)
        .ok_or_else(|| err(ErrorCode::NotFound, "Browser ticket not found"))
}

impl Handle {
    fn state(&self) -> Result<MutexGuard<'_, Shared>, ApiError> {
        self.shared.try_lock().map_err(|f| match f {
            std::sync::TryLockError::WouldBlock => {
                err(ErrorCode::ResourceExhausted, "Browser state is busy")
            }
            std::sync::TryLockError::Poisoned(_) => {
                err(ErrorCode::Internal, "Browser state lock is poisoned")
            }
        })
    }

    fn send(&self, command: Command) -> Result<(), ApiError> {
        self.commands.try_send(command).map_err(|f| match f {
            mpsc::TrySendError::Full(_) => err(
                ErrorCode::ResourceExhausted,
                "Browser command queue is full",
            ),
            mpsc::TrySendError::Disconnected(_) => err(
                ErrorCode::EngineFailed,
                "Browser worker command channel is closed",
            ),
        })
    }
}

impl BrowserProviderPort for Handle {
    fn try_start(&self, request: ValidatedBrowserRequest) -> Result<BrowserTicket, ApiError> {
        let mut state = self.state()?;
        if self.shutdown.load(Ordering::Acquire) || state.host.state != BrowserHostState::Ready {
            return Err(err(ErrorCode::NeedsInput, "Browser host is not ready"));
        }
        if state.works.len() >= MAX_RETAINED_TICKETS
            || state.works.iter().any(|w| !w.snapshot().state.terminal())
        {
            return Err(err(
                ErrorCode::ResourceExhausted,
                "Browser provider already has active or unreleased work",
            ));
        }
        let ticket = BrowserTicket::new(
            self.session_id.clone(),
            request.request().request_id.clone(),
            state.next_generation,
        )
        .map_err(|_| err(ErrorCode::Internal, "Browser ticket identity failed"))?;
        let next = state
            .next_generation
            .checked_add(1)
            .ok_or_else(|| err(ErrorCode::ResourceExhausted, "Browser generation exhausted"))?;
        let work = BrowserWork::new(ticket.clone(), request)?;
        self.send(Command::Start(ticket.clone()))?;
        state.works.push(work);
        state.next_generation = next;
        Ok(ticket)
    }

    fn poll(&self, ticket: &BrowserTicket) -> Result<BrowserSnapshot, ApiError> {
        let mut state = self.state()?;
        Ok(find_work(&mut state, ticket)?.snapshot())
    }

    fn cancel(&self, ticket: &BrowserTicket) -> Result<CancelDisposition, ApiError> {
        let mut state = self.state()?;
        let work = find_work(&mut state, ticket)?;
        let snapshot = work.snapshot();
        if snapshot.state.terminal() {
            return Ok(CancelDisposition::AlreadyTerminal);
        }
        if snapshot.state == BrowserWorkState::Cancelling {
            return Ok(CancelDisposition::AlreadyRequested);
        }
        self.send(Command::Cancel(ticket.clone()))?;
        Ok(work.cancel())
    }

    fn navigate(
        &self,
        ticket: &BrowserTicket,
        expected_document_generation: u64,
        url: &str,
    ) -> Result<(), ApiError> {
        let mut state = self.state()?;
        let work = find_work(&mut state, ticket)?;
        let mut candidate = work.clone();
        candidate.reserve_navigation(expected_document_generation, url)?;
        self.send(Command::Navigate(ticket.clone(), url.to_owned()))?;
        *work = candidate;
        Ok(())
    }

    fn release(&self, ticket: &BrowserTicket) -> Result<(), ApiError> {
        let mut state = self.state()?;
        let pos = state
            .works
            .iter()
            .position(|w| w.snapshot().ticket == *ticket)
            .ok_or_else(|| err(ErrorCode::NotFound, "Browser ticket not found"))?;
        if !state.works[pos].snapshot().state.terminal() {
            return Err(err(
                ErrorCode::RevisionConflict,
                "Active browser work cannot be released before reaching a terminal state",
            ));
        }
        state.works.remove(pos);
        Ok(())
    }
}

impl BrowserProviderOwner for Handle {
    fn request_shutdown(&self) -> Result<(), ApiError> {
        self.shutdown.store(true, Ordering::Release);
        if let Ok(mut state) = self.shared.lock()
            && !state.host.worker_exited
        {
            state.host.state = BrowserHostState::Stopping;
        }
        Ok(())
    }

    fn shutdown_snapshot(&self) -> Result<BrowserHostSnapshot, ApiError> {
        let state = self
            .shared
            .lock()
            .map_err(|_| err(ErrorCode::Internal, "Browser state lock is poisoned"))?;
        Ok(state.host.clone())
    }
}

fn run_worker(
    profile: PathBuf,
    factory: Arc<dyn BrowserSessionFactory>,
    shared: Arc<Mutex<Shared>>,
    shutdown: Arc<AtomicBool>,
    receiver: mpsc::Receiver<Command>,
) {
    let mut session = match factory.launch(&profile) {
        Ok(s) => s,
        Err(port_err) => {
            if let Ok(mut state) = shared.lock() {
                state.host.state = BrowserHostState::Failed;
                state.host.failure = Some(Arc::new(map_port_error(port_err)));
                state.host.worker_exited = true;
            }
            return;
        }
    };

    let mut observer = ProtocolSessionObserver::new();
    if let Err(start_err) = observer.start(session.as_mut(), now_ms()) {
        let _ = session.close();
        if let Ok(mut state) = shared.lock() {
            state.host.state = BrowserHostState::Failed;
            state.host.failure = Some(Arc::new(start_err));
            state.host.worker_exited = true;
        }
        return;
    }

    if let Ok(mut state) = shared.lock() {
        state.host.state = BrowserHostState::Ready;
    }

    let mut active_ticket: Option<BrowserTicket> = None;
    while !shutdown.load(Ordering::Acquire) {
        match receiver.recv_timeout(Duration::from_millis(20)) {
            Ok(Command::Start(ticket)) => {
                active_ticket = Some(ticket.clone());
                handle_start(&shared, session.as_mut(), &mut observer, &ticket);
            }
            Ok(Command::Navigate(ticket, url)) => {
                handle_navigate(&shared, session.as_mut(), &mut observer, &ticket, &url);
            }
            Ok(Command::Cancel(ticket)) => {
                apply_event(&shared, &ticket, BrowserEvent::Cancelled);
                if active_ticket.as_ref() == Some(&ticket) {
                    active_ticket = None;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Some(ticket) = active_ticket.as_ref() {
                    poll_observer(&shared, session.as_mut(), &mut observer, ticket);
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    let _ = observer.stop(session.as_mut());
    let _ = session.close();
    if let Ok(mut state) = shared.lock() {
        state.host.state = BrowserHostState::Stopped;
        state.host.worker_exited = true;
    }
}

fn blocked_url_patterns() -> Vec<String> {
    let mut urls = Vec::new();
    for line in crate::infrastructure::adblock::RULES.lines() {
        let trimmed = line.trim();
        if let Some(host) = trimmed.strip_prefix("||").and_then(|s| s.strip_suffix('^'))
            && !host.is_empty()
        {
            urls.push(format!("*://{host}/*"));
            urls.push(format!("*://*.{host}/*"));
        }
    }
    urls
}

fn handle_start(
    shared: &Arc<Mutex<Shared>>,
    session: &mut dyn BrowserSessionPort,
    observer: &mut ProtocolSessionObserver,
    ticket: &BrowserTicket,
) {
    let (url, blocking_enabled) = {
        let Ok(state) = shared.lock() else {
            return;
        };
        let Some(work) = state.works.iter().find(|w| w.snapshot().ticket == *ticket) else {
            return;
        };
        let req = work.request().request();
        (req.url.clone(), req.blocking_enabled)
    };

    if blocking_enabled {
        let patterns = blocked_url_patterns();
        if let Err(e) = session.call(
            None,
            "Network.setBlockedURLs",
            serde_json::json!({ "urls": patterns }),
        ) {
            apply_event(shared, ticket, BrowserEvent::Failed(map_port_error(e)));
            return;
        }
    }

    apply_event(
        shared,
        ticket,
        BrowserEvent::Started {
            engine_version: session.engine_version(),
            blocking_installed: blocking_enabled,
        },
    );

    if let Err(e) = session.navigate(&url) {
        apply_event(shared, ticket, BrowserEvent::Failed(map_port_error(e)));
        return;
    }
    apply_event(
        shared,
        ticket,
        BrowserEvent::Navigated {
            url: url.clone(),
            document_generation: 1,
        },
    );
    poll_observer(shared, session, observer, ticket);
    capture_document(shared, session, ticket, &url, 1);
}

fn handle_navigate(
    shared: &Arc<Mutex<Shared>>,
    session: &mut dyn BrowserSessionPort,
    observer: &mut ProtocolSessionObserver,
    ticket: &BrowserTicket,
    url: &str,
) {
    let next_gen = {
        let Ok(state) = shared.lock() else {
            return;
        };
        state
            .works
            .iter()
            .find(|w| w.snapshot().ticket == *ticket)
            .map(|w| w.snapshot().document_generation.0.saturating_add(1))
            .unwrap_or(1)
    };
    if let Err(e) = session.navigate(url) {
        apply_event(shared, ticket, BrowserEvent::Failed(map_port_error(e)));
        return;
    }
    apply_event(
        shared,
        ticket,
        BrowserEvent::Navigated {
            url: url.to_owned(),
            document_generation: next_gen,
        },
    );
    poll_observer(shared, session, observer, ticket);
    capture_document(shared, session, ticket, url, next_gen);
}

fn poll_observer(
    shared: &Arc<Mutex<Shared>>,
    session: &mut dyn BrowserSessionPort,
    observer: &mut ProtocolSessionObserver,
    ticket: &BrowserTicket,
) {
    if let Ok(events) = observer.poll(session, now_ms()) {
        for ev in events {
            apply_event(
                shared,
                ticket,
                BrowserEvent::NetworkObservedAt {
                    session: ev.session,
                    event: ev.event,
                    received_unix_ms: ev.received_unix_ms,
                },
            );
        }
    }
}

fn capture_document(
    shared: &Arc<Mutex<Shared>>,
    session: &mut dyn BrowserSessionPort,
    ticket: &BrowserTicket,
    fallback_url: &str,
    generation: u64,
) {
    let script = "(() => ({ url: String(location.href || ''), html: String(document.documentElement ? document.documentElement.outerHTML : '') }))()";
    match session.eval_json(script) {
        Ok(val) => {
            let final_url = val
                .get("url")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(fallback_url)
                .to_owned();
            let html = val
                .get("html")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .as_bytes()
                .to_vec();
            let doc = BrowserDocument {
                kind: CaptureKind::DomSnapshot,
                final_url,
                document_generation: DecimalU64(generation),
                observed_unix_ms: now_ms(),
                body: Arc::from(html),
                response: None,
            };
            apply_event(shared, ticket, BrowserEvent::DocumentReady(doc));
        }
        Err(e) => {
            apply_event(shared, ticket, BrowserEvent::Failed(map_port_error(e)));
        }
    }
}

fn apply_event(shared: &Arc<Mutex<Shared>>, ticket: &BrowserTicket, event: BrowserEvent) {
    if let Ok(mut state) = shared.lock()
        && let Some(work) = state
            .works
            .iter_mut()
            .find(|w| w.snapshot().ticket == *ticket)
    {
        let _ = work.apply(ticket, event);
    }
}
