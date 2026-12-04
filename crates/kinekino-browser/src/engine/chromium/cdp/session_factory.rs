//! OS-neutral [`BrowserSessionFactory`] backed by `CdpEngine` and capability selection
//! (ADR 20261109071720 decisions 2–3).
use super::{CdpEngine, CdpLaunch};
use crate::engine::port::Capability::{
    Eval, ProtocolSession, RequestInterception, ScriptInjection,
};
use crate::engine::port::{
    BrowserEngine, CapabilitySet, CoreProtocolBridge, EngineError, EngineKind,
};
use crate::engine::select::{Availability, Platform, SystemAvailability, select};
use kinekino_core::port::browser_protocol::{
    BrowserProtocolEvent, BrowserProtocolSession, BrowserSessionFactory, BrowserSessionPort,
};
use kinekino_core::port::{ErrorCode, PortError, PortResult};
use serde_json::Value;
use std::path::Path;

/// Capabilities the provider requires from a Chromium engine (ADR 20261109071720 decision 3).
pub const PROVIDER_CAPABILITIES: CapabilitySet =
    CapabilitySet::of(&[ProtocolSession, RequestInterception, ScriptInjection, Eval]);

fn map_engine_error(err: EngineError) -> PortError {
    let code = match err {
        EngineError::Unsupported(_) => ErrorCode::Unsupported,
        EngineError::Launch(_) => ErrorCode::Unavailable,
        EngineError::Call(_) => ErrorCode::Io,
    };
    PortError::new(code, err.to_string())
}

/// Launches an installed Chrome CDP session after checking the engine capability matrix.
/// Fails with [`ErrorCode::Unsupported`] naming the missing engine/capabilities rather than
/// falling back to another engine family.
#[derive(Debug, Clone, Copy)]
pub struct CdpSessionFactory {
    pub headless: bool,
}

impl Default for CdpSessionFactory {
    fn default() -> Self {
        Self { headless: true }
    }
}

impl CdpSessionFactory {
    pub fn headless() -> Self {
        Self { headless: true }
    }

    /// Runs the platform capability selector for provider jobs.
    pub fn check_platform(
        platform: Platform,
        availability: &dyn Availability,
    ) -> PortResult<EngineKind> {
        let sel = select(platform, PROVIDER_CAPABILITIES, availability)
            .map_err(|e| PortError::new(ErrorCode::Unsupported, e.to_string()))?;
        Ok(sel.kind)
    }
}

impl BrowserSessionFactory for CdpSessionFactory {
    fn launch(&self, profile_root: &Path) -> PortResult<Box<dyn BrowserSessionPort>> {
        let availability = SystemAvailability;
        if self.headless {
            if !availability.is_available(EngineKind::ChromeCdp) {
                return Err(PortError::new(
                    ErrorCode::Unsupported,
                    format!(
                        "no capable browser engine: chrome-cdp not available (requires {PROVIDER_CAPABILITIES})"
                    ),
                ));
            }
        } else {
            Self::check_platform(Platform::current(), &availability)?;
        }
        let engine = CdpEngine::launch(&CdpLaunch {
            headless: self.headless,
            profile_dir: profile_root.to_path_buf(),
            window: (1280, 720),
            app_url: None,
        })
        .map_err(map_engine_error)?;
        Ok(Box::new(CdpBrowserSession {
            engine,
            version: "chrome-cdp".into(),
        }))
    }
}

struct CdpBrowserSession {
    engine: CdpEngine,
    version: String,
}

impl BrowserProtocolSession for CdpBrowserSession {
    fn call(&mut self, session: Option<&str>, method: &str, params: Value) -> PortResult<Value> {
        CoreProtocolBridge(&mut self.engine).call(session, method, params)
    }

    fn drain_protocol_events(&mut self) -> Vec<BrowserProtocolEvent> {
        CoreProtocolBridge(&mut self.engine).drain_protocol_events()
    }

    fn set_auto_attach(&mut self, on: bool) -> PortResult<()> {
        CoreProtocolBridge(&mut self.engine).set_auto_attach(on)
    }
}

impl BrowserSessionPort for CdpBrowserSession {
    fn navigate(&mut self, url: &str) -> PortResult<()> {
        self.engine.navigate(url).map_err(map_engine_error)
    }

    fn eval_json(&mut self, script: &str) -> PortResult<Value> {
        self.engine.eval(script).map_err(map_engine_error)
    }

    fn engine_version(&self) -> String {
        self.version.clone()
    }

    fn close(self: Box<Self>) -> PortResult<()> {
        self.engine.close().map_err(map_engine_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedAvailability {
        chrome: bool,
        cef: bool,
    }

    impl Availability for FixedAvailability {
        fn is_available(&self, kind: EngineKind) -> bool {
            match kind {
                EngineKind::SystemChrome | EngineKind::ChromeCdp => self.chrome,
                EngineKind::Cef => self.cef,
                EngineKind::WebView2 => false,
            }
        }
    }

    #[test]
    fn linux_x11_selects_system_chrome_for_provider_and_refuses_when_missing() {
        let with_chrome = FixedAvailability {
            chrome: true,
            cef: true,
        };
        assert_eq!(
            CdpSessionFactory::check_platform(Platform::LinuxX11, &with_chrome).unwrap(),
            EngineKind::SystemChrome
        );

        let cef_only = FixedAvailability {
            chrome: false,
            cef: true,
        };
        let err = CdpSessionFactory::check_platform(Platform::LinuxX11, &cef_only).unwrap_err();
        assert_eq!(err.code, ErrorCode::Unsupported);
        assert!(err.message.contains("system-chrome"), "{}", err.message);
        assert!(err.message.contains("cef"), "{}", err.message);

        let unsupported_err =
            CdpSessionFactory::check_platform(Platform::Unsupported, &with_chrome).unwrap_err();
        assert_eq!(unsupported_err.code, ErrorCode::Unsupported);
    }
}
