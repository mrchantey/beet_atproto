//! The reading half of a feed: [`FeedFollow`](prelude::FeedFollow), polling a
//! feed without repeats. Hydrating its uris into posts is beet's `AppView`.
// the harness main for `cargo test --lib`; cfg gated so a plain build does not
// need the facade's `testing` feature
#[cfg(test)]
beet::test_main!();

mod feed_follow;

/// Exports the most commonly used items.
pub mod prelude {
	pub use crate::feed_follow::*;
	pub use beet_atproto_shared::prelude::*;
}
