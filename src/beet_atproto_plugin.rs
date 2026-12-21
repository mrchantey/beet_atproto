use beet::prelude::*;

/// Registers every type this repository's enabled crates define, so an entry
/// resolves them by tag.
#[derive(Default)]
pub struct BeetAtprotoPlugin;

impl Plugin for BeetAtprotoPlugin {
	#[allow(unused_variables)]
	fn build(&self, app: &mut App) {
		#[cfg(feature = "client")]
		app.install_types::<crate::client::prelude::ClientPlugin>();
		#[cfg(feature = "feed")]
		app.install_types::<crate::feed::prelude::FeedPlugin>();
	}
}
