use beet::prelude::*;

/// The uris of a feed already shown, so a poll appends only the new tail.
///
/// Feed skeletons and `getFeed` pages arrive newest first; polling with a fixed
/// limit re-reads posts already seen, so [`Self::unseen`] filters them out and
/// hands back the remainder oldest first, ready to append to a chronological
/// transcript.
#[derive(Debug, Default, Clone)]
pub struct FeedFollow {
	seen: HashSet<AtUri>,
}

impl FeedFollow {
	/// The uris of `newest_first` not yet seen, returned oldest first and
	/// marked as seen.
	pub fn unseen(
		&mut self,
		newest_first: impl IntoIterator<Item = AtUri>,
	) -> Vec<AtUri> {
		newest_first
			.into_iter()
			.filter(|uri| self.seen.insert(uri.clone()))
			.collect::<Vec<_>>()
			.into_iter()
			.rev()
			.collect()
	}
}

#[cfg(test)]
mod test {
	use crate::prelude::*;
	use beet::prelude::*;

	fn uris(rkeys: &[&str]) -> Vec<AtUri> {
		rkeys
			.iter()
			.map(|rkey| {
				AtUri::parse(&format!(
					"at://did:plc:hnv7bd4gtxrf7iigjo22qukp/app.bsky.feed.post/{rkey}"
				))
				.unwrap()
			})
			.collect()
	}

	#[beet::test]
	fn follows_only_the_new_tail() {
		let mut follow = FeedFollow::default();
		// a newest-first page comes back oldest-first, ready to append
		follow
			.unseen(uris(&["3l3c", "3l3b", "3l3a"]))
			.xpect_eq(uris(&["3l3a", "3l3b", "3l3c"]));
		// the next poll overlaps: only the two new heads survive
		follow
			.unseen(uris(&["3l3e", "3l3d", "3l3c", "3l3b"]))
			.xpect_eq(uris(&["3l3d", "3l3e"]));
		// a poll with nothing new appends nothing
		follow
			.unseen(uris(&["3l3e", "3l3d"]))
			.is_empty()
			.xpect_true();
	}
}
