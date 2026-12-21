use crate::prelude::*;
use beet::prelude::*;

/// Registers the client's reflectable types, so an entry authors a
/// [`FeedReader`] and binds a page to its [`FeedStatus`].
#[derive(Default)]
pub struct ClientPlugin;

impl Plugin for ClientPlugin {
	fn build(&self, app: &mut App) {
		app.register_type::<FeedReader>()
			.register_type::<FeedSource>()
			.register_type::<FeedStatus>();
	}
}
