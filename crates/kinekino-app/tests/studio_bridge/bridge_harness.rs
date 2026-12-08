use kinekino_core::playback::{FakeSurface, RgbaFrame, VideoSurface};
use kinekino_core::port::error::PortResult;
use kinekino_player_ui::{Controller, Engine, StudioView};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct NoopEngine(FakeSurface);

impl VideoSurface for NoopEngine {
    fn frame_ready(&mut self) -> PortResult<bool> {
        self.0.frame_ready()
    }
    fn render(&mut self, frame: &mut RgbaFrame) -> PortResult<()> {
        self.0.render(frame)
    }
}

impl Engine for NoopEngine {
    fn begin_load(&mut self, _: &str, _: f64) -> PortResult<()> {
        Ok(())
    }
    fn load_ready(&mut self) -> PortResult<bool> {
        Ok(true)
    }
    fn command(&mut self, _: &[&str]) -> PortResult<()> {
        Ok(())
    }
    fn property(&mut self, _: &str) -> Option<f64> {
        None
    }
}

pub(super) fn settle(c: &mut Controller<NoopEngine>) {
    let _ = std::mem::size_of::<StudioView>();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        c.poll();
        if !c.view.studio.busy {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "studio bridge worker did not settle within 15s"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}
