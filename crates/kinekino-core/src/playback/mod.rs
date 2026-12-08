//! Playback context (P1 #32): OS-neutral commands, the backend port that platform adapters
//! (Windows native surface, Unix mpv IPC) implement, and resume policy (#9).
pub mod backend;
pub mod control;
pub mod prefs;
pub mod resume;
pub mod session;
pub mod skip_range;
pub mod surface;

pub use backend::{BackendStatus, FakeBackend, PlaybackBackend, check_backend};
pub use control::{MAX_SEEK_US, PlaybackControl};
pub use prefs::{
    FilePlayerPrefsStore, MemoryPlayerPrefsStore, PlayerPrefs, PlayerPrefsStore,
    check_player_prefs_store, default_player_prefs_file,
};
pub use resume::{
    FileResumeStore, MemoryResumeStore, ResumeKey, ResumePoint, ResumePolicy, ResumeStore,
    check_resume_store, default_resume_file,
};
pub use session::ResumingPlayback;
pub use skip_range::{
    FileSkipRangeStore, MemorySkipRangeStore, SkipRange, SkipRangeStore, check_skip_range_store,
    default_skip_ranges_file,
};
pub use surface::{FakeSurface, RgbaFrame, VideoSurface, check_surface};
