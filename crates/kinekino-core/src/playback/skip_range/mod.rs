//! User-marked item skip-range policy and storage ports/adapters.
pub mod file;
pub mod range;
pub mod store;
#[cfg(test)]
mod tests;

pub use file::{FileSkipRangeStore, default_skip_ranges_file};
pub use range::SkipRange;
pub use store::{MemorySkipRangeStore, SkipRangeStore, check_skip_range_store};
