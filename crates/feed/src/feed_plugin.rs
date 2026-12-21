use crate::prelude::*;
use beet::prelude::*;

/// Registers the feed generator's reflectable types and its [`FeedRoutes`]
/// template, so an entry authors a [`FeedGenerator`] and its feeds by tag.
#[derive(Default)]
pub struct FeedPlugin;

impl Plugin for FeedPlugin {
	fn build(&self, app: &mut App) {
		app.install_types::<FeedRoutes>()
			.register_type::<FeedGenerator>()
			.register_type::<FeedDef>()
			.register_type::<ChronologicalFeed>()
			.register_type::<PostFilter>()
			.register_type::<Jetstream>()
			.register_type::<GetFeedSkeleton>()
			.register_type::<DescribeFeedGenerator>()
			.register_type::<WellKnownDid>()
			.register_type::<XrpcHealth>()
			.register_type::<Publish>();
	}
}
