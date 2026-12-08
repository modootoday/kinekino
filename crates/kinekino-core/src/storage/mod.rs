//! Atomic complete-file publication and filesystem error mapping (`Class::Contract`).
pub mod publication;
#[cfg(test)]
mod tests;

pub use publication::{io_error, publish, publish_before, publish_guarded};
