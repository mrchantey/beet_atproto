use crate::prelude::*;
use beet::prelude::*;

/// Polls a feed for the life of the entity and appends every new post to
/// its [`ThreadRecords`], so a page renders a thread rather than talking to
/// the network itself. Rides a [`Thread`], requiring its records and a
/// [`FeedStatus`] for the pages to show:
///
/// ```html
/// <Thread name="bluesky feed" {FeedReader{source:FeedSource::Skeleton{host:"http://localhost:8337", feed:"at://.."}}}/>
/// ```
///
/// It is [`Loading`] until its first poll lands or fails, so a one-shot
/// render (`--server=cli`) shows the posts rather than `connecting..`.
///
/// A source that cannot be reached is reported and retried, so a generator
/// that has not booted yet, or a network blip, never ends the loop. With a
/// [`fallback`](Self::fallback) the first failure switches to reading that
/// published feed instead.
#[derive(Debug, Clone, PartialEq, Component, Reflect)]
#[reflect(Component, Default)]
#[require(FeedStatus, ThreadRecords, Loading = Loading::InFlight)]
#[component(on_add = hook_ext::entity_hook(|entity| {
	entity.queue_async_local(FeedReader::follow);
}))]
pub struct FeedReader {
	/// Where the posts come from.
	pub source: FeedSource,
	/// A published feed's at uri read instead once [`Self::source`] cannot
	/// be reached, so a reader stands on its own. `None` insists on the
	/// source.
	#[reflect(default)]
	pub fallback: Option<SmolStr>,
	/// The AppView hydrating the posts.
	#[reflect(default)]
	pub appview: AppView,
	/// The page size, and so the most posts one poll can add.
	pub limit: usize,
	/// How long to wait between polls.
	pub poll: Duration,
}

impl Default for FeedReader {
	fn default() -> Self {
		Self {
			source: default(),
			fallback: None,
			appview: default(),
			limit: 30,
			poll: Duration::from_secs(10),
		}
	}
}

/// Where a [`FeedReader`]'s posts come from.
#[derive(Debug, Clone, PartialEq, Reflect)]
#[reflect(Default)]
pub enum FeedSource {
	/// A feed generator's skeleton, hydrated post by post through the
	/// AppView, since the AppView proxies only a generator with a published
	/// declaration record, which a local one lacks.
	Skeleton {
		/// The generator's origin, ie `http://localhost:8337`.
		host: SmolStr,
		/// The feed's at uri.
		feed: SmolStr,
	},
	/// A published feed, hydrated by the AppView in one call.
	AppViewFeed {
		/// The feed's at uri.
		feed: SmolStr,
	},
}

/// Bluesky's own published `whats-hot`.
impl Default for FeedSource {
	fn default() -> Self {
		Self::AppViewFeed {
			feed: AppView::DISCOVER_FEED.into(),
		}
	}
}

impl FeedSource {
	/// A one line description, for the log and a page's status line.
	pub fn label(&self) -> String {
		match self {
			Self::Skeleton { host, feed } => format!("{feed} via {host}"),
			Self::AppViewFeed { feed } => format!("{feed} via the appview"),
		}
	}
}

/// A [`FeedReader`]'s state in one line, bound into a page. A feed can be
/// empty for several undramatic reasons, the generator not up yet or no post
/// matching its filter, and a terminal ui owns the screen a warning would be
/// logged to, so the state is renderable, not just logged.
#[derive(Debug, Default, Clone, PartialEq, Component, Reflect)]
#[reflect(Component, Default)]
pub struct FeedStatus {
	/// The state, ie `following .. · 12 posts`.
	pub text: String,
}

impl FeedReader {
	/// Poll the feed for the life of the entity, appending each new tail and
	/// publishing what happened to its [`FeedStatus`].
	async fn follow(entity: AsyncEntity) -> Result {
		let reader = entity.get_cloned::<FeedReader>().await?;
		info!("following {}", reader.source.label());
		set_status(
			&entity,
			format!("connecting to {}…", reader.source.label()),
		)
		.await?;
		// the live source, which an unreachable one may hand to the fallback
		let mut source = reader.source.clone();
		let mut fallback = reader.fallback.clone();
		let mut follow = FeedFollow::default();
		// set when a pass swapped the source, so the replacement is read at
		// once rather than after an idle poll
		let mut switched = false;
		let mut loaded = false;
		loop {
			let status = match reader.fetch_new(&source, &mut follow).await {
				// a feed with no matching post yet looks identical to a broken
				// one on screen, so the two are spelled out apart
				Ok(posts) => match append_posts(&entity, posts).await? {
					0 => format!(
						"connected to {}, no matching post yet. Is the generator \
						 ingesting, and is its filter common enough?",
						source.label()
					),
					total => {
						format!("following {} · {total} posts", source.label())
					}
				},
				Err(err) => {
					warn!("feed fetch failed: {err}");
					match fallback.take() {
						Some(feed) => {
							source = FeedSource::AppViewFeed { feed };
							switched = true;
							info!(
								"source unreachable, reading {}",
								source.label()
							);
							format!(
								"cannot reach {}, reading {} instead",
								reader.source.label(),
								source.label()
							)
						}
						None => format!(
							"cannot reach {}, retrying every {:?}: {}",
							source.label(),
							reader.poll,
							// a transport error renders with a trailing newline
							err.to_string().trim()
						),
					}
				}
			};
			set_status(&entity, status).await?;
			// the first answer, or failure, of the source read last is what a
			// settled render shows, a swap to the fallback reading it first
			if !switched && !loaded {
				Loading::clear(&entity).await?;
				loaded = true;
			}
			if !core::mem::take(&mut switched) {
				time_ext::sleep(reader.poll).await;
			}
			if !entity.is_alive().await {
				return Ok(());
			}
		}
	}

	/// The posts added since the last poll, oldest first. `source` is apart
	/// from [`Self::source`], which holds only the configured one.
	async fn fetch_new(
		&self,
		source: &FeedSource,
		follow: &mut FeedFollow,
	) -> Result<Vec<PostView>> {
		match source {
			FeedSource::Skeleton { host, feed } => {
				let skeleton = Request::get(format!(
					"{host}/xrpc/app.bsky.feed.getFeedSkeleton?feed={feed}&limit={}",
					self.limit
				))
				.send()
				.await?
				.into_result()
				.await?
				.json::<FeedSkeleton>()
				.await?;
				// only the uris not shown are worth hydrating, and a malformed
				// one names no post
				let uris = follow.unseen(
					skeleton
						.feed
						.into_iter()
						.filter_map(|post| AtUri::parse(&post.post).ok()),
				);
				self.appview.get_posts(&uris).await
			}
			FeedSource::AppViewFeed { feed } => {
				let page =
					self.appview.get_feed(feed, self.limit, None).await?;
				// already hydrated, so the dedup keeps each post beside its uri
				let unseen = follow
					.unseen(page.feed.iter().map(|item| item.post.uri.clone()))
					.into_iter()
					.collect::<HashSet<_>>();
				page.feed
					.into_iter()
					.rev()
					.map(|item| item.post)
					.filter(|post| unseen.contains(&post.uri))
					.collect::<Vec<_>>()
					.xok()
			}
		}
	}
}

/// Publish the reader's state for the pages to render.
async fn set_status(entity: &AsyncEntity, text: String) -> Result {
	entity
		.with(move |mut entity| {
			if let Some(mut status) = entity.get_mut::<FeedStatus>() {
				status.text = text;
			}
		})
		.await?;
	Ok(())
}

/// Append hydrated posts to the thread's records oldest first, so its order
/// stays chronological. Each author becomes an [`Actor`] keyed by did, so a
/// prolific poster keeps one identity across polls, and each post's body
/// carries its uri, handle, counts and creation time beside its text. Returns
/// the thread's total, which tells an empty feed from a working one.
async fn append_posts(
	entity: &AsyncEntity,
	posts: Vec<PostView>,
) -> Result<usize> {
	let count = posts.len();
	let total = entity
		.with(move |mut entity| -> Result<usize> {
			let thread = entity
				.get::<Thread>()
				.ok_or_else(|| bevyhow!("a feed reader rides a thread"))?
				.id();
			let mut records =
				entity.get_mut::<ThreadRecords>().ok_or_else(|| {
					bevyhow!("a feed reader's thread has no records")
				})?;
			for post in posts {
				let author = resolve_actor(&mut records, &post.author)?;
				let mut body = Map::default();
				body.insert("text", post.record.text);
				body.insert("uri", post.uri.to_string());
				body.insert("handle", post.author.handle.as_str());
				body.insert("likes", post.like_count);
				body.insert("reposts", post.repost_count);
				body.insert("created_at", post.record.created_at);
				records.upsert_post(Post::new(
					author,
					thread,
					PostKind::Text,
					PostStatus::Completed,
					body,
				));
			}
			records.authored_posts().count().xok()
		})
		.await??;
	if count > 0 {
		info!("appended {count} posts");
	}
	Ok(total)
}

/// The records' actor for this account, minted on first sight with its did
/// as id, the one account identity that never changes.
fn resolve_actor(
	records: &mut ThreadRecords,
	author: &ProfileViewBasic,
) -> Result<ActorId> {
	let id = ActorId::parse(author.did.as_str())?;
	if records.actor(&id).is_err() {
		records.insert_actor(Actor::new_with_id(
			id.clone(),
			author.label(),
			ActorKind::Agent,
		));
	}
	id.xok()
}

#[cfg(test)]
mod test {
	use crate::prelude::*;
	use beet::prelude::*;

	/// The reader authors from markup, its source a reflected variant.
	#[beet::test]
	fn source_labels() {
		FeedSource::Skeleton {
			host: "http://localhost:8337".into(),
			feed: "at://x".into(),
		}
		.label()
		.xpect_eq("at://x via http://localhost:8337");
		FeedSource::default()
			.label()
			.xpect_contains("via the appview");
	}
}
