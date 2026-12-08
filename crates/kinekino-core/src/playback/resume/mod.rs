//! Playback resume policy, key normalization, and storage ports/adapters.
pub mod file;
pub mod key;
pub mod policy;
pub mod store;

pub use file::{FileResumeStore, default_resume_file};
pub use key::ResumeKey;
pub use policy::{ResumePoint, ResumePolicy};
pub use store::{MemoryResumeStore, ResumeStore, check_resume_store};
