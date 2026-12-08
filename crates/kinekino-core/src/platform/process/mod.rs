//! Process-family ownership port (ADR 0006). One OS adapter per OS implements
//! [`ProcessOwnership`]; domain crates reach it only through [`super::OsPolicy::process`].
//!
//! The port exposes what the OS can really guarantee via [`ProcessCapabilities`]. Windows Job
//! Objects and POSIX process groups differ, and callers/tests compare against the capability
//! instead of assuming Windows semantics.
pub mod ownership;
pub mod pipe;
pub mod sandbox;
#[cfg(test)]
mod tests;

pub use ownership::*;
pub use pipe::*;
pub use sandbox::*;
