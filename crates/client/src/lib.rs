//! The reading half of a feed: [`FeedReader`](prelude::FeedReader) polling a
//! feed into a thread, and [`FeedFollow`](prelude::FeedFollow) keeping it
//! free of repeats. Hydrating its uris into posts is beet's `AppView`.
// the harness main for `cargo test --lib`; cfg gated so a plain build does not
// need the facade's `testing` feature
#[cfg(test)]
beet::test_main!();

mod client_plugin;
mod feed_follow;
mod feed_reader;

/// Exports the most commonly used items.
pub mod prelude {
	pub use crate::client_plugin::*;
	pub use crate::feed_follow::*;
	pub use crate::feed_reader::*;
	pub use beet_atproto_shared::prelude::*;
}
