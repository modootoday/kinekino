//! The OS window: Meari's native driver (winit + softbuffer) hosting the settings
//! document. The same code runs on every OS; only winit/blitz pick the backend.
use crate::session::{HostControl, Session};
use kinekino_core::platform::settings_window::{SettingsWindowPort, WindowReply};
use meari::application::host_callbacks::PendingCallback;
use meari::domain::Value as MeariValue;
use meari_native::application::{Renderer, WindowOptions};
use meari_native::domain::widgets::Action;
use meari_native::infrastructure::native_host::{
    CloseDecision, CloseRequest, HostEffects, HostLifecycle, HostStamp, HostTurn, IntentAdmission,
    NativeDocumentHandle, NativeHostRuntime, NativeWindowHost,
};
use meari_native::infrastructure::window::NativeWindowDriver;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::window::WindowId;

/// Settings window adapter used by `kinekino settings gui` on all OSes.
#[derive(Debug, Default, Clone, Copy)]
pub struct MeariSettingsWindow;

#[derive(Debug)]
pub struct HostError(String);
impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for HostError {}

/// Work the UI loop hands to the host's next document turn.
#[derive(Default)]
struct Pending {
    props: Option<BTreeMap<String, MeariValue>>,
    reset: bool,
    capture: Option<PathBuf>,
    /// Caption minimize/maximize clicks to apply on the shell after collect.
    host: Vec<HostControl>,
}

struct Shared {
    session: Session,
    handle: NativeDocumentHandle,
    outbox: VecDeque<String>,
    pending: Pending,
    failure: Option<String>,
    captured: bool,
}

struct Host(Rc<RefCell<Shared>>);

fn is_escape(key: &KeyEvent) -> bool {
    matches!(key.physical_key, PhysicalKey::Code(KeyCode::Escape))
        || matches!(key.logical_key, Key::Named(NamedKey::Escape))
        || matches!(key.key_without_modifiers, Key::Named(NamedKey::Escape))
}

impl Shared {
    /// Collects clicks since the last turn; reset/min/max are local, the rest go out.
    fn collect(&mut self) {
        let handle = self.handle.clone();
        match handle.try_with(|doc| {
            let messages = self.session.messages(doc)?;
            let host = self.session.host_controls(doc)?;
            let choice_changed = self.session.refresh_choices(doc)?;
            Ok::<_, String>((messages, host, choice_changed))
        }) {
            Ok(Ok((messages, host, choice_changed))) => {
                for message in messages {
                    if message.contains(r#""op":"reset""#) {
                        self.pending.reset = true;
                    } else {
                        self.outbox.push_back(message);
                    }
                }
                self.pending.host.extend(host);
                if choice_changed && self.pending.props.is_none() {
                    self.pending.props = Some(self.session.props());
                }
            }
            Ok(Err(e)) => self.failure = Some(e),
            Err(e) => self.failure = Some(e.to_string()),
        }
    }
    /// Applies queued props/reset/capture in one synchronous document commit.
    fn commit(&mut self, stamp: &HostStamp) -> Result<HostEffects, HostError> {
        if self.pending.props.is_none() && !self.pending.reset && self.pending.capture.is_none() {
            return Ok(HostEffects::default());
        }
        let mut pending = std::mem::take(&mut self.pending);
        if pending.reset {
            self.session.reset_choices();
            if pending.props.is_none() {
                pending.props = Some(self.session.props());
            }
        }
        let session = &self.session;
        let (captured, receipt) = self
            .handle
            .try_reproject(stamp, |doc| -> Result<bool, String> {
                if let Some(props) = pending.props {
                    doc.update_module_props(props)?;
                }
                if pending.reset {
                    session.reset(doc)?;
                }
                Session::guard_hidden_focus(doc);
                match pending.capture {
                    Some(path) => {
                        let viewport = doc.viewport.clone();
                        let rgba = doc.renderer.rasterize(&viewport)?;
                        crate::write_png(&path, viewport.width, viewport.height, &rgba)?;
                        Ok(true)
                    }
                    None => Ok(false),
                }
            })
            .map_err(|e| HostError(format!("{e:?}")))?;
        self.captured |= captured;
        Ok(HostEffects {
            committed: Some(receipt),
            redraw: true,
        })
    }
}

impl NativeWindowHost for Host {
    type Error = HostError;
    type CloseCheckpoint = ();
    fn admit_callback(&mut self, _: &HostStamp, _: &PendingCallback) -> IntentAdmission<HostError> {
        IntentAdmission::Rejected(HostError("settings window has no host callbacks".into()))
    }
    fn after_dispatch(&mut self, turn: HostTurn) -> Result<HostEffects, HostError> {
        let mut shared = self.0.borrow_mut();
        shared.collect();
        shared.commit(&turn.stamp)
    }
    fn close(&mut self, _: CloseRequest<()>) -> CloseDecision<(), HostError> {
        CloseDecision::HostCleanupComplete { checkpoint: () }
    }
}

/// Smoke steps: wait for the first frame, apply the invalid batch, report and close.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Smoke {
    Off,
    FirstFrame,
    Applied(u64),
    Reported,
}

/// Returns whether an Escape key press should close/cancel in the Settings window.
pub fn should_handle_escape(ime_composing: bool, pressed_escape: bool) -> bool {
    !ime_composing && pressed_escape
}

struct App<'a> {
    driver: NativeWindowDriver,
    shared: Rc<RefCell<Shared>>,
    on_message: &'a mut dyn FnMut(&str) -> WindowReply,
    smoke: Smoke,
    closing: Option<PathBuf>,
    /// OS frame turned off; the product caption is the title bar.
    undecorated: bool,
    /// Active IME preedit composition state (suppresses Escape close while composing).
    ime_composing: bool,
    /// Last press on the caption row, for double-click maximize.
    caption_press: Option<Instant>,
    /// Caption maximize state against what the window manager reports.
    maximize: crate::MaximizeFollow,
}

impl App<'_> {
    fn undecorate_once(&mut self) {
        if self.undecorated {
            return;
        }
        let done = self
            .shared
            .borrow()
            .handle
            .try_with(crate::caption::undecorate)
            .unwrap_or(false);
        self.undecorated = done;
    }

    /// Applies queued caption min/max via the shell provider (host-local).
    fn apply_host(&mut self) {
        let host = std::mem::take(&mut self.shared.borrow_mut().pending.host);
        if host.is_empty() {
            return;
        }
        let mut maximized = None;
        let _ = self.shared.borrow().handle.try_with(|doc| {
            let shell = &doc.renderer.document.shell_provider;
            for control in &host {
                match control {
                    HostControl::Minimize => shell.set_window_minimized(true),
                    HostControl::Maximize => {
                        let on = !shell.is_window_maximized();
                        shell.set_window_maximized(on);
                        maximized = Some(on);
                    }
                }
            }
        });
        if let Some(on) = maximized {
            self.maximize.requested(on, Instant::now());
            self.sync_maximized(on);
        }
    }

    /// After a resize or move, shows the state the window manager reports (it may have
    /// maximized or restored the window itself).
    fn handle_escape(&mut self) {
        let handle = self.shared.borrow().handle.clone();
        let target_path = handle
            .try_with(|doc| crate::session::path_of(doc, Session::escape_target_id(doc)))
            .ok()
            .and_then(Result::ok);
        if let Some(path) = target_path {
            let _ = handle.dispatch_action(Action::Activate { path });
            self.shared.borrow_mut().collect();
        }
    }

    fn follow_window(&mut self, event: &WindowEvent) {
        if !matches!(
            event,
            WindowEvent::SurfaceResized(_) | WindowEvent::Moved(_)
        ) {
            return;
        }
        let reported = self
            .shared
            .borrow()
            .handle
            .try_with(|doc| doc.renderer.document.shell_provider.is_window_maximized());
        if let Ok(reported) = reported
            && let Some(on) = self.maximize.observed(reported, Instant::now())
        {
            self.sync_maximized(on);
        }
    }

    /// Mirrors the maximize state in the caption icon/label with a full prop commit.
    fn sync_maximized(&mut self, on: bool) {
        let mut shared = self.shared.borrow_mut();
        if shared.session.set_maximized(on) {
            shared.pending.props = Some(shared.session.props());
        }
    }

    fn caption_pointer(&mut self, event: &WindowEvent) -> bool {
        let WindowEvent::PointerButton {
            state: ElementState::Pressed,
            position,
            primary: true,
            button,
            ..
        } = event
        else {
            return false;
        };
        if button.clone().mouse_button() != Some(MouseButton::Left) {
            return false;
        }
        let (x, y) = (position.x, position.y);
        let mut last = self.caption_press;
        let press = self
            .shared
            .borrow()
            .handle
            .try_with(|doc| crate::caption::press(doc, x, y, &mut last))
            .unwrap_or(crate::caption::Press::Ignored);
        self.caption_press = last;
        match press {
            crate::caption::Press::Ignored => false,
            crate::caption::Press::Drag => true,
            // The window manager may report the new state only later (X11), so the
            // caption follows the requested state.
            crate::caption::Press::Maximize(on) => {
                self.maximize.requested(on, Instant::now());
                self.sync_maximized(on);
                true
            }
        }
    }

    fn send(&mut self, message: &str) -> Result<(), String> {
        let reply = (self.on_message)(message);
        let mut shared = self.shared.borrow_mut();
        if let Some(json) = reply.json.as_deref() {
            let body: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
            let (page, errors): (Option<Value>, Vec<String>) = match body["op"].as_str() {
                Some("dialog") => {
                    shared.session.dismiss_dialog();
                    (None, Vec::new())
                }
                _ if body["ok"] == false => (
                    None,
                    body["errors"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|e| e.as_str().map(str::to_owned))
                        .collect(),
                ),
                _ => (body.get("page").cloned(), Vec::new()),
            };
            let props = shared.session.update_props(page, &errors);
            shared.pending.props = Some(props);
        }
        if reply.close {
            if let Some(path) = reply.capture_png {
                shared.pending.capture = Some(path.clone());
                self.closing = Some(path);
            } else {
                self.closing = Some(PathBuf::new());
            }
        }
        Ok(())
    }

    fn tick(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.shared.borrow().handle.lifecycle() == HostLifecycle::Closed {
            event_loop.exit();
            return;
        }
        self.apply_host();
        if let Err(e) = self.advance() {
            self.shared.borrow_mut().failure = Some(e);
        }
        let shared = self.shared.borrow();
        if shared.failure.is_some() || shared.handle.lifecycle() == HostLifecycle::Closed {
            event_loop.exit();
        }
    }

    fn advance(&mut self) -> Result<(), String> {
        let wake = self.driver.wake_handle();
        let frame = self
            .driver
            .last_submission()
            .map(|f| f.ticket.scene_generation);
        match self.smoke {
            Smoke::FirstFrame if frame.is_some() => {
                self.send(&format!(
                    r#"{{"op":"apply","edits":{}}}"#,
                    crate::SMOKE_EDITS
                ))?;
                self.smoke = Smoke::Applied(frame.unwrap_or_default());
            }
            Smoke::Applied(first) if frame.is_some_and(|f| f > first) => {
                let report = {
                    let shared = self.shared.borrow();
                    shared
                        .handle
                        .try_with(|doc| shared.session.rendered(doc))
                        .map_err(|e| e.to_string())?
                };
                let mut ready = report;
                ready["op"] = "ready".into();
                self.send(&ready.to_string())?;
                self.smoke = Smoke::Reported;
            }
            _ => (),
        }
        loop {
            let next = self.shared.borrow_mut().outbox.pop_front();
            let Some(message) = next else { break };
            self.send(&message)?;
        }
        let shared = self.shared.borrow();
        let queued = shared.pending.props.is_some()
            || shared.pending.reset
            || shared.pending.capture.is_some();
        drop(shared);
        if queued {
            wake.wake().map_err(|e| e.to_string())?;
        } else if let Some(path) = &self.closing
            && (path.as_os_str().is_empty() || self.shared.borrow().captured)
        {
            wake.request_close().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

impl ApplicationHandler for App<'_> {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.driver.can_create_surfaces(event_loop);
        self.undecorate_once();
        self.tick(event_loop);
    }
    fn destroy_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.driver.destroy_surfaces(event_loop);
    }
    fn window_event(&mut self, event_loop: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.undecorate_once();
        match &event {
            WindowEvent::Ime(ime) => {
                self.ime_composing =
                    matches!(ime, winit::event::Ime::Preedit(s, _) if !s.is_empty());
            }
            WindowEvent::Focused(false) => self.ime_composing = false,
            WindowEvent::KeyboardInput { event: key, .. }
                if key.state == ElementState::Pressed
                    && !key.repeat
                    && should_handle_escape(self.ime_composing, is_escape(key)) =>
            {
                self.handle_escape();
                self.tick(event_loop);
                return;
            }
            _ => {}
        }
        if self.caption_pointer(&event) {
            self.tick(event_loop);
            return;
        }
        self.follow_window(&event);
        self.driver.window_event(event_loop, id, event);
        self.tick(event_loop);
    }
    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.driver.proxy_wake_up(event_loop);
        self.tick(event_loop);
    }
    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.tick(event_loop);
    }
}

fn other(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

impl SettingsWindowPort for MeariSettingsWindow {
    fn run(
        &self,
        title: &str,
        smoke: bool,
        on_message: &mut dyn FnMut(&str) -> WindowReply,
    ) -> io::Result<()> {
        self.run_with_size(title, smoke, None, None, on_message)
    }

    fn run_with_size(
        &self,
        title: &str,
        smoke: bool,
        width: Option<u32>,
        height: Option<u32>,
        on_message: &mut dyn FnMut(&str) -> WindowReply,
    ) -> io::Result<()> {
        let viewport = crate::session::resolve_viewport(width, height).map_err(other)?;
        let reply = on_message(r#"{"op":"page"}"#);
        let body: Value =
            serde_json::from_str(reply.json.as_deref().unwrap_or("null")).map_err(other)?;
        let Some(page) = body.get("page").cloned() else {
            // No page model (e.g. unreadable config): report like the page would and stop.
            let errors = body["errors"].clone();
            if smoke {
                on_message(&serde_json::json!({"op":"ready","rendered":0,"dialog":false,"errors_shown":errors}).to_string());
            }
            return Err(other(format!("settings page unavailable: {errors}")));
        };
        let (session, document) = Session::mount_with_viewport(page, viewport).map_err(other)?;
        let handle = NativeDocumentHandle::new(document, 1).map_err(other)?;
        let shared = Rc::new(RefCell::new(Shared {
            session,
            handle: handle.clone(),
            outbox: VecDeque::new(),
            pending: Pending::default(),
            failure: None,
            captured: false,
        }));
        let runtime = Rc::new(RefCell::new(NativeHostRuntime::new(
            handle,
            Host(shared.clone()),
        )));
        let mut event_loop = blitz_shell::create_default_event_loop();
        let driver = NativeWindowDriver::attach(
            &event_loop,
            runtime,
            WindowOptions {
                title: title.into(),
            },
        )
        .map_err(other)?;
        let mut app = App {
            driver,
            shared: shared.clone(),
            on_message,
            smoke: if smoke { Smoke::FirstFrame } else { Smoke::Off },
            closing: None,
            undecorated: false,
            ime_composing: false,
            caption_press: None,
            maximize: crate::MaximizeFollow::default(),
        };
        // `run_app` needs a 'static handler; the borrowed `on_message` callback needs on-demand.
        winit::event_loop::run_on_demand::EventLoopExtRunOnDemand::run_app_on_demand(
            &mut event_loop,
            &mut app,
        )
        .map_err(other)?;
        let failure = shared.borrow_mut().failure.take();
        failure.map_or(Ok(()), |e| Err(other(e)))
    }
}
