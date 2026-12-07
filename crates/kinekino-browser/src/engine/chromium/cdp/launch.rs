//! Launch settings for installed Google Chrome; path override via KINEKINO_CHROME_PATH.
use crate::engine::port::{EngineError, EngineResult};
use crate::engine::select::SystemAvailability;
use chromiumoxide::BrowserConfig;
use std::path::PathBuf;
use std::time::Duration;

const CDP_LAUNCH_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct CdpLaunch {
    pub headless: bool,
    pub profile_dir: PathBuf,
    pub window: (u32, u32),
    /// `--app=<url>` chromeless app window (headed only).
    pub app_url: Option<String>,
}

impl CdpLaunch {
    pub fn executable() -> PathBuf {
        SystemAvailability::chrome_executable()
    }

    pub(super) fn config(&self) -> EngineResult<BrowserConfig> {
        let mut b = BrowserConfig::builder()
            .chrome_executable(Self::executable())
            .user_data_dir(&self.profile_dir)
            .window_size(self.window.0, self.window.1)
            .launch_timeout(CDP_LAUNCH_TIMEOUT)
            .arg("autoplay-policy=no-user-gesture-required");
        b = if self.headless {
            b.new_headless_mode().arg("disable-gpu")
        } else {
            // Headed: no device-metrics emulation, so the viewport follows the real
            // window size (required when the window is embedded and resized).
            b.with_head().viewport(None)
        };
        if let Some(url) = &self.app_url {
            b = b.arg(format!("app={url}"));
        }
        b.build().map_err(EngineError::Launch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_launch(headless: bool) -> CdpLaunch {
        CdpLaunch {
            headless,
            profile_dir: PathBuf::from("test-profile"),
            window: (800, 600),
            app_url: None,
        }
    }

    fn parse_launch_timeout_secs(debug: &str) -> u64 {
        let marker = "launch_timeout: ";
        let rest = debug
            .split_once(marker)
            .map(|(_, r)| r)
            .expect("launch_timeout field in BrowserConfig debug output");
        let token = rest.split([',', '}']).next().unwrap().trim();
        if let Some(secs) = token.strip_suffix('s') {
            if let Some(ms) = secs.strip_suffix('m') {
                return ms.parse::<u64>().unwrap_or(0) / 1000;
            }
            return secs.parse::<f64>().expect("numeric launch_timeout seconds") as u64;
        }
        panic!("unexpected launch_timeout debug format: {token}");
    }

    #[test]
    fn headless_config_sets_extended_timeout_disable_gpu_and_preserves_sandbox() {
        let cfg = sample_launch(true).config().expect("build headless config");
        let debug = format!("{cfg:?}");
        assert!(
            parse_launch_timeout_secs(&debug) >= Duration::from_secs(60).as_secs(),
            "expected launch_timeout >= 60s, got debug: {debug}"
        );
        assert!(
            debug.contains("key: \"disable-gpu\""),
            "expected --disable-gpu arg in headless mode, got debug: {debug}"
        );
        assert!(
            debug.contains("sandbox: true"),
            "expected sandbox preserved, got debug: {debug}"
        );
        assert!(
            !debug.contains("no-sandbox"),
            "must not pass --no-sandbox, got debug: {debug}"
        );
    }

    #[test]
    fn headed_config_omits_disable_gpu_and_preserves_sandbox() {
        let cfg = sample_launch(false).config().expect("build headed config");
        let debug = format!("{cfg:?}");
        assert!(
            parse_launch_timeout_secs(&debug) >= Duration::from_secs(60).as_secs(),
            "expected launch_timeout >= 60s, got debug: {debug}"
        );
        assert!(
            !debug.contains("disable-gpu"),
            "headed mode should not force disable-gpu, got debug: {debug}"
        );
        assert!(
            debug.contains("sandbox: true"),
            "expected sandbox preserved, got debug: {debug}"
        );
    }
}
