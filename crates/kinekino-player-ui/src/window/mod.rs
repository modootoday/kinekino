//! The OS window: Meari's prepared native driver hosting the player document with libmpv frames.
use crate::controller::{Controller, Effect, Engine};
use crate::session::Session;
use crate::texture::{Latched, VideoTexture};
pub mod actions;
mod canvas;
mod caption;
mod context;
mod drop;
mod edges;
mod nochild;
#[cfg(any(windows, all(unix, not(target_os = "macos"))))]
mod presence;
mod renderer;
mod typing;
use actions::{PortRefusal, WindowOps};
use meari::application::host_callbacks::PendingCallback;
use meari_native::application::WindowOptions;
use meari_native::application::window_actions::{ActionError, WindowAction};
use meari_native::application::window_lifecycle::{
    CleanupProgress, CleanupRequest, CompletionSignal, NativeChild,
};
use meari_native::domain::window_lifecycle::LifecycleLimits;
use meari_native::infrastructure::native_host::{
    ChildWindowHost, CloseDecision, CloseRequest, HostEffects, HostLifecycle, HostStamp, HostTurn,
    IntentAdmission, NativeDocumentHandle, NativeHostRuntime, NativeWindowHost,
};
use meari_native::infrastructure::window as meari_win;
use meari_win::{NativeWindowDriver, NativeWindowPreparation};
use nochild::NoChild;
use renderer::window_title;
pub use renderer::{HostError, RendererChoice, RendererReport};
use std::cell::RefCell;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::ModifiersState;
use winit::window::WindowId;

const TICK: Duration = Duration::from_millis(16);
const POLL: Duration = Duration::from_millis(250);
const SMOKE_LIMIT: Duration = Duration::from_secs(20);

#[derive(Debug, Default, Clone)]
pub struct Options {
    pub smoke: bool,
    pub capture: Option<PathBuf>,
    pub mockup: Option<crate::session::Mockup>,
    pub renderer: RendererChoice,
    pub initial_media: Option<PathBuf>,
    pub expect_media: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
}
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub frames: u64,
    pub uploads: u64,
    pub captured: bool,
    pub remounts: u32,
    pub renderer: RendererReport,
}

struct Shared<E: Engine> {
    controller: Controller<E>,
    session: Session,
    handle: NativeDocumentHandle,
    texture: VideoTexture,
    effects: Vec<Effect>,
    dirty: bool,
    listing: u64,
    ready: bool,
    capture: Option<PathBuf>,
    captured: bool,
    failure: Option<String>,
    focus: typing::FocusTracker,
}

impl<E: Engine> Shared<E> {
    fn run(&mut self, command: crate::session::Command) {
        if let Some(effect) = self.controller.apply(command) {
            self.effects.push(effect);
        }
        self.dirty = true;
    }

    fn collect(&mut self) {
        let handle = self.handle.clone();
        match handle.try_with(|doc| self.session.commands(doc)) {
            Ok(Ok(commands)) => {
                for command in commands {
                    self.run(command);
                }
            }
            Ok(Err(e)) => self.failure = Some(e),
            Err(e) => self.failure = Some(e.to_string()),
        }
    }

    /// Readiness is consumed when read, so it is latched until the next commit uses it.
    fn due(&mut self) -> bool {
        let has_stage = crate::texture::active_video_id(&self.controller.view).is_some();
        if has_stage && !self.ready {
            self.ready = self.controller.engine.frame_ready().unwrap_or(false);
        }
        self.dirty
            || self.capture.is_some()
            || self.texture.has_pending_studio(&self.controller.view)
            || (has_stage && (self.ready || self.texture.uploads() == 0))
    }

    fn fits(&self) -> bool {
        self.session.fits(&self.controller.view)
    }

    fn commit(&mut self, stamp: &HostStamp) -> Result<HostEffects, HostError> {
        // New playlist rows need a remount (`advance`); old-shape props would be refused.
        if !self.due() || !self.session.fits(&self.controller.view) {
            return Ok(HostEffects::default());
        }
        let props = self.take_commit_props();
        let capture = self.capture.take();
        let shown = self.controller.view.browse_listing;
        let fresh = std::mem::replace(&mut self.listing, shown) != shown;
        let video_target = crate::texture::active_video_id(&self.controller.view);
        let ready = std::mem::take(&mut self.ready);
        let (texture, engine) = (&mut self.texture, &mut self.controller.engine);
        let (session, view, focus) = (&mut self.session, &self.controller.view, &mut self.focus);
        let dirty = &mut self.dirty;
        let (captured, receipt) = self
            .handle
            .try_reproject(stamp, |doc| -> Result<bool, String> {
                if let Some(props) = props {
                    session.sync_studio_inputs(doc, view);
                    doc.update_module_props(props)?;
                }
                *dirty |= typing::sync_focus(doc, view, focus);
                if fresh {
                    typing::to_top(doc);
                }
                texture.sync_studio(doc, view)?;
                if let Some(target) = video_target {
                    let mut surface = Latched {
                        inner: engine,
                        ready,
                    };
                    texture
                        .upload_at(doc, &mut surface, target)
                        .map_err(|e| e.message)?;
                }
                match capture {
                    Some(path) => {
                        actions::capture_png(doc, &path)?;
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

struct Host<E: Engine>(Rc<RefCell<Shared<E>>>);

impl<E: Engine> NativeWindowHost for Host<E> {
    type Error = HostError;
    type CloseCheckpoint = ();
    fn admit_callback(&mut self, _: &HostStamp, _: &PendingCallback) -> IntentAdmission<HostError> {
        IntentAdmission::Rejected(HostError("player window has no host callbacks".into()))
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

struct App<E: Engine> {
    driver: NativeWindowDriver,
    shared: Rc<RefCell<Shared<E>>>,
    smoke: Option<Instant>,
    capture: Option<PathBuf>,
    next_poll: Instant,
    request: u64,
    modifiers: ModifiersState,
    frames: u64,
    remount: bool,
    closing: bool,
    capturing: bool,
    /// The player's window (first window event); on X11 its raw id is the X window.
    window_id: Option<WindowId>,
    renderer_status: Option<meari_win::WindowRendererStatus>,
    #[cfg(all(unix, not(target_os = "macos")))]
    x11: Option<crate::window::actions::x11::X11>,
    shown_title: String,
    initial_open: bool,
    expect_media: bool,
    /// The OS frame was turned off; the app caption row is the title bar.
    undecorated: bool,
    /// An edge drag in progress: direction, start rectangle and start pointer (screen).
    #[cfg(all(unix, not(target_os = "macos")))]
    resizing: Option<(u32, edges::Rect, (i32, i32))>,
    /// The last rectangle sent during the drag (no repeat requests for an unmoved pointer).
    #[cfg(all(unix, not(target_os = "macos")))]
    resized_to: Option<edges::Rect>,
    /// Last press on the caption row, for double-click maximize.
    caption_press: Option<Instant>,
    canvas_drag: canvas::CanvasDrag,
    #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
    presence: presence::Presence,
}

impl<E: Engine> WindowOps for App<E> {
    fn port(&mut self, effect: &Effect) -> Result<(), PortRefusal> {
        let action = match *effect {
            Effect::Minimize => WindowAction::SetMinimized(true),
            Effect::Maximize(on) => WindowAction::SetMaximized(on),
            Effect::Fullscreen(on) => WindowAction::SetFullscreen(on),
            _ => return Ok(()),
        };
        self.window(action)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    fn fallback(&mut self, effect: &Effect) -> Option<Result<(), String>> {
        let (x11, id) = (self.x11.as_ref()?, self.window_id?);
        let window = u32::try_from(id.into_raw()).ok()?;
        Some(match *effect {
            Effect::Minimize => x11.minimize(window),
            Effect::Maximize(on) => x11.set_maximized(window, on),
            Effect::Fullscreen(on) => x11.set_fullscreen(window, on),
            _ => Ok(()),
        })
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    fn fallback(&mut self, _: &Effect) -> Option<Result<(), String>> {
        None
    }
}

impl<E: Engine> App<E> {
    /// Off X11 the OS drives the edge drag (Meari's `BeginResize`, winit
    /// `drag_resize_window`): Windows and Wayland. macOS reports `Unsupported`.
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    fn begin_resize(&mut self, press: (f64, f64)) -> bool {
        self.begin_os_resize(press)
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    fn follow_resize(&mut self, _: &WindowEvent) -> bool {
        false
    }

    fn window(&mut self, action: WindowAction) -> Result<(), PortRefusal> {
        let refusal = |e: ActionError| match e {
            ActionError::Unsupported => PortRefusal::Unsupported,
            e => PortRefusal::Other(e.to_string()),
        };
        let Some(port) = self.driver.window_actions() else {
            return Err(PortRefusal::Unsupported);
        };
        let snapshot = match port.snapshot() {
            Ok(s) => s,
            Err(ActionError::NotReady) => return Ok(()),
            Err(e) => return Err(refusal(e)),
        };
        if !snapshot.capabilities.supports(action) {
            return Err(PortRefusal::Unsupported);
        }
        self.request += 1;
        let id = NonZeroU64::new(self.request)
            .ok_or_else(|| PortRefusal::Other("window request counter".into()))?;
        port.request(snapshot.scope, id, action)
            .map(|_| ())
            .map_err(refusal)
    }

    /// The window manager's view of maximize/fullscreen where Meari's port has none (X11).
    #[cfg(all(unix, not(target_os = "macos")))]
    fn observe_fallback(&mut self) -> Option<(bool, bool)> {
        let (x11, id) = (self.x11.as_ref()?, self.window_id?);
        let window = u32::try_from(id.into_raw()).ok()?;
        x11.observe(window)
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    fn observe_fallback(&mut self) -> Option<(bool, bool)> {
        None
    }

    /// Mirrors the OS-observed maximize/fullscreen state into the view.
    fn observe(&mut self, poll: bool) {
        let snapshot = self.driver.window_actions().and_then(|p| p.snapshot().ok());
        let ported = snapshot.and_then(|s| {
            Some((
                s.observed.maximized?,
                s.observed.borderless_monitor_coverage?,
            ))
        });
        let Some((maximized, fullscreen)) =
            ported.or_else(|| poll.then(|| self.observe_fallback()).flatten())
        else {
            return;
        };
        let mut shared = self.shared.borrow_mut();
        let view = &mut shared.controller.view;
        if (maximized, fullscreen) != (view.maximized, view.fullscreen) {
            view.maximized = maximized;
            view.fullscreen = fullscreen;
            shared.dirty = true;
        }
    }

    fn advance(&mut self) -> Result<(), String> {
        let wake = self.driver.wake_handle();
        if let Some(f) = self.driver.last_submission() {
            self.frames = self.frames.max(f.ticket.scene_generation);
        }
        let effects = std::mem::take(&mut self.shared.borrow_mut().effects);
        // A playlist opened from the browse view brings new rows: remount.
        if !self.shared.borrow().fits() {
            (self.remount, self.closing) = (true, true);
        }
        for effect in effects {
            match effect {
                Effect::Minimize | Effect::Maximize(_) | Effect::Fullscreen(_) => {
                    if let Err(e) = crate::window::actions::perform(self, &effect) {
                        eprintln!("{{\"warning\":\"window action failed\",\"detail\":{e:?}}}");
                    }
                    // Re-read the window manager state soon after a request.
                    self.next_poll = Instant::now() + TICK * 4;
                }
                Effect::Close => self.closing = true,
                Effect::PickFile => {
                    let (picked, took) = crate::window::actions::pick_video();
                    let picked = self
                        .shared
                        .borrow_mut()
                        .controller
                        .picked(picked.as_deref(), took);
                    if picked {
                        self.opened();
                    }
                }
                Effect::PickStudioFile(req) => {
                    let picked = actions::pick_studio_file(&req);
                    let mut shared = self.shared.borrow_mut();
                    if shared
                        .controller
                        .studio_file_picked(req.purpose, picked.as_deref())
                    {
                        shared.dirty = true;
                    }
                }
            }
        }
        let poll = Instant::now() >= self.next_poll;
        #[cfg(all(unix, not(target_os = "macos")))]
        self.presence.step(self.x11.as_ref(), self.window_id);
        #[cfg(windows)]
        self.presence.step_win32(self.window_id);
        self.observe(poll);
        self.sync_title();
        {
            let mut shared = self.shared.borrow_mut();
            if shared.controller.idle(Instant::now()) {
                shared.dirty = true;
            }
        }
        if self.shared.borrow().controller.is_opening()
            || self.shared.borrow().controller.view.studio.busy
            || Instant::now() >= self.next_poll
        {
            self.next_poll = Instant::now() + POLL;
            let mut shared = self.shared.borrow_mut();
            if shared.controller.poll() {
                shared.dirty = true;
            }
        }
        self.check_smoke()?;
        if self.closing {
            wake.request_close().map_err(|e| e.to_string())?;
        } else if self.shared.borrow_mut().due() {
            wake.wake().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn tick(&mut self, event_loop: &dyn ActiveEventLoop) {
        if let Some(status) = self.driver.renderer_status() {
            self.renderer_status = Some(status);
        }
        if self.shared.borrow().handle.lifecycle() == HostLifecycle::Closed {
            event_loop.exit();
            return;
        }
        if let Err(e) = self.advance() {
            self.shared.borrow_mut().failure = Some(e);
        }
        if self.shared.borrow().failure.is_some() {
            event_loop.exit();
        }
    }
}

impl<E: Engine> ApplicationHandler for App<E> {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.driver.can_create_surfaces(event_loop);
        if std::mem::take(&mut self.initial_open) {
            self.shared.borrow_mut().controller.begin_staged();
        }
        self.tick(event_loop);
    }
    fn destroy_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.driver.destroy_surfaces(event_loop);
    }
    fn window_event(&mut self, event_loop: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.window_id.get_or_insert(id);
        if !self.undecorated {
            self.undecorate();
        }
        if self.follow_resize(&event) || self.drop_event(event_loop, &event) {
            self.tick(event_loop);
            return;
        }
        if self.pointer_press(&event) || self.canvas_event(&event) {
            self.tick(event_loop);
            return;
        }
        if matches!(event, WindowEvent::SurfaceResized(_)) {
            // A new box size re-renders the frame at that size on the next commit.
            self.shared.borrow_mut().dirty = true;
        }
        if matches!(
            event,
            WindowEvent::PointerMoved { .. }
                | WindowEvent::PointerButton { .. }
                | WindowEvent::KeyboardInput { .. }
                | WindowEvent::Ime(..)
                | WindowEvent::MouseWheel { .. }
        ) {
            let mut shared = self.shared.borrow_mut();
            if shared.controller.input(Instant::now()) {
                shared.dirty = true;
            }
        }
        match &event {
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::Ime(ime) => self.shared.borrow_mut().on_ime(ime),
            WindowEvent::Focused(false) => self.shared.borrow_mut().clear_ime(),
            WindowEvent::KeyboardInput { event: key, .. }
                if self
                    .shared
                    .borrow_mut()
                    .suppress_key(self.modifiers, key.into()) =>
            {
                self.tick(event_loop);
                return;
            }
            _ => {}
        }
        self.driver.window_event(event_loop, id, event);
        self.shared.borrow_mut().sync_ime_blur();
        self.tick(event_loop);
    }
    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.driver.proxy_wake_up(event_loop);
        self.tick(event_loop);
    }
    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.driver.about_to_wait(event_loop);
        #[cfg(all(unix, not(target_os = "macos")))]
        self.step_resize();
        self.tick(event_loop);
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + TICK));
    }
}

pub fn run<E: Engine>(mut controller: Controller<E>, options: Options) -> Result<Report, String> {
    let viewport = crate::session::resolve_viewport(options.width, options.height)?;
    let mut initial_open = options.initial_media.as_deref().is_some_and(|p| {
        controller.stage_open(p);
        true
    });
    let mut controller = Some(controller);
    let mut report = Report::default();
    let mut event_loop = blitz_shell::create_default_event_loop();
    let mut capture = options.capture.clone();
    loop {
        let mut current = controller.take().ok_or("player controller lost")?;
        let (session, document) =
            Session::mount_with_viewport(&current.view, options.mockup.as_ref(), viewport.clone())?;
        current.remounted();
        let handle = NativeDocumentHandle::new(document, 1).map_err(|e| e.to_string())?;
        let preparation = NativeWindowPreparation::<NoChild>::new(
            &event_loop,
            handle.clone(),
            LifecycleLimits::new(1, Duration::from_secs(2)).map_err(|e| format!("{e:?}"))?,
            WindowOptions {
                title: window_title(&current.view.title),
            },
            None,
        )
        .map_err(|e| format!("{e:?}"))?
        .with_renderer(options.renderer.to_meari())
        .map_err(|e| renderer::format_renderer_error(options.renderer, format!("{e:?}")))?;
        let shared = Rc::new(RefCell::new(Shared {
            controller: current,
            session,
            handle: handle.clone(),
            texture: VideoTexture::default(),
            effects: Vec::new(),
            dirty: false,
            listing: 0,
            ready: false,
            capture: None,
            captured: false,
            failure: None,
            focus: typing::FocusTracker::default(),
        }));
        let runtime = Rc::new(RefCell::new(NativeHostRuntime::new(
            handle,
            ChildWindowHost::new(Host(shared.clone()), preparation.children()),
        )));
        let driver = preparation
            .attach(runtime)
            .map_err(|e| format!("player window attach: {:?}", e.problem))?;
        let mut app = App {
            driver,
            shared: shared.clone(),
            smoke: options.smoke.then(Instant::now),
            capture: capture.take(),
            next_poll: Instant::now(),
            request: 0,
            modifiers: ModifiersState::default(),
            frames: 0,
            remount: false,
            closing: false,
            capturing: false,
            window_id: None,
            renderer_status: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            x11: crate::window::actions::x11::X11::connect(),
            shown_title: String::new(),
            initial_open: std::mem::take(&mut initial_open),
            expect_media: options.expect_media,
            undecorated: false,
            #[cfg(all(unix, not(target_os = "macos")))]
            resizing: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            resized_to: None,
            caption_press: None,
            canvas_drag: Default::default(),
            #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
            presence: presence::Presence::default(),
        };
        winit::event_loop::run_on_demand::EventLoopExtRunOnDemand::run_app_on_demand(
            &mut event_loop,
            &mut app,
        )
        .map_err(|e| e.to_string())?;
        let remount = app.remount;
        report.frames += app.frames;
        let renderer_status = app.driver.renderer_status().or(app.renderer_status.take());
        let present_errs = app.driver.presentation_errors();
        report.renderer = RendererReport::from_status(options.renderer, renderer_status);
        drop(app);
        let mut shared = Rc::try_unwrap(shared)
            .map_err(|_| "player window state still shared")?
            .into_inner();
        if let Some(e) = shared.failure {
            return Err(e);
        }
        if let Some(e) = report
            .renderer
            .error
            .take()
            .or_else(|| present_errs.into_iter().next())
        {
            return Err(renderer::format_renderer_error(options.renderer, e));
        }
        report.uploads += shared.texture.uploads();
        report.captured |= shared.captured;
        if !remount {
            shared.controller.save_resume();
            return Ok(report);
        }
        report.remounts += 1;
        controller = Some(shared.controller);
    }
}
