//! This repository's beet binary: the stock runner plus [`BeetAtprotoPlugin`].
//!
//! The stock `beet` binary serves any entry whose tags it can resolve, which is
//! every type beet itself registers. A tag defined in THIS repository is one no
//! beet build can know, so the repository that defines it builds the binary
//! that runs it.
//!
//! Run it through the justfile, which threads the feature flag:
//!
//! ```sh
//! just cli --entry=examples/feed_generator
//! ```
use beet::prelude::*;
use beet_atproto::prelude::*;

fn main() -> AppExit {
	App::new()
		.add_plugins((
			BeetPlugins,
			BeetAtprotoPlugin,
			LaunchPlugin,
			// this binary's compiled surface, spawned before the entry loads so
			// its `<RequireCfg/>` verifies against it
			|app: &mut App| {
				app.world_mut()
					.spawn(crate_registration!().with_skip_prefix());
			},
		))
		.run()
}
