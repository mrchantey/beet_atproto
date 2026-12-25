use crate::prelude::*;
use beet::prelude::*;

/// Configures a feed generator service: the public hostname the did:web
/// document points at, the service did, and the did of the account that
/// publishes the feed declaration records.
///
/// Route handlers resolve it through [`AncestorQuery`], so its [`FeedRoutes`]
/// and feeds nest anywhere beneath it:
///
/// ```html
/// <FeedGenerator hostname="feed.example.com" publisher_did="did:plc:pppppppppppppppppppppppp">
/// 	<FeedRoutes/>
/// 	<FeedDef rkey="whats-alf" {(ChronologicalFeed, PostFilter{contains:"alf"})}/>
/// </FeedGenerator>
/// ```
#[derive(Debug, Default, Clone, Component, Reflect)]
#[reflect(Component, Default)]
pub struct FeedGenerator {
	/// The public hostname, eg `feed.example.com`.
	pub hostname: SmolStr,
	/// The service did, `did:web:{hostname}` when unset.
	pub service_did: Option<SmolStr>,
	/// The did of the account publishing the feed records, eg `did:plc:z72i7hdynmk6r22z27h6tvur`.
	pub publisher_did: SmolStr,
}

impl FeedGenerator {
	/// A generator at `hostname` publishing as `publisher_did`, with the
	/// conventional `did:web:{hostname}` service did.
	pub fn new(
		hostname: impl Into<SmolStr>,
		publisher_did: impl Into<SmolStr>,
	) -> Self {
		Self {
			hostname: hostname.into(),
			service_did: None,
			publisher_did: publisher_did.into(),
		}
	}

	/// The collection a feed's declaration record lives in.
	pub const COLLECTION: Nsid = nsid!("app.bsky.feed.generator");

	/// The service did, defaulting to `did:web:{hostname}`.
	pub fn service_did(&self) -> SmolStr {
		self.service_did
			.clone()
			.unwrap_or_else(|| format!("did:web:{}", self.hostname).into())
	}

	/// The address of the feed declared at `rkey`, ie
	/// `at://{publisher}/app.bsky.feed.generator/{rkey}`.
	pub fn feed_uri(&self, rkey: &str) -> Result<AtUri> {
		AtUri::new(
			Did::parse(&self.publisher_did)?,
			Self::COLLECTION,
			Rkey::parse(rkey)?,
		)
		.xok()
	}

	/// Override the service did, eg for a did:plc service.
	pub fn with_service_did(mut self, service_did: impl Into<SmolStr>) -> Self {
		self.service_did = Some(service_did.into());
		self
	}

	/// The xrpc routes a feed generator serves, attached as
	/// [`OnSpawn::insert_child`] effects so a `children!` feed set beside them
	/// is not clobbered:
	///
	/// ```rust
	/// # use beet::prelude::*;
	/// # use beet_atproto_feed::prelude::*;
	/// let mut world = (AsyncPlugin, RouterPlugin).into_world();
	/// world.spawn((Router::with_defaults(), children![(
	/// 	FeedGenerator::new("feed.example.com", "did:plc:pppppppppppppppppppppppp"),
	/// 	FeedGenerator::routes(),
	/// 	children![(
	/// 		FeedDef::new("whats-alf"),
	/// 		ChronologicalFeed,
	/// 		PostFilter::text_contains("alf"),
	/// 	)],
	/// )]));
	/// ```
	pub fn routes() -> impl Bundle {
		(
			OnSpawn::insert_child(route::new(
				"xrpc/app.bsky.feed.getFeedSkeleton",
				GetFeedSkeleton,
			)),
			OnSpawn::insert_child(route::new(
				"xrpc/app.bsky.feed.describeFeedGenerator",
				DescribeFeedGenerator,
			)),
			OnSpawn::insert_child(route::new(
				".well-known/did.json",
				WellKnownDid,
			)),
			OnSpawn::insert_child(route::new("xrpc/_health", XrpcHealth)),
		)
	}
}

/// `<FeedRoutes/>`, the [`FeedGenerator::routes`] of the generator it is
/// placed under.
#[template]
pub fn FeedRoutes() -> impl Bundle { FeedGenerator::routes() }

/// An xrpc error response: `{"error": ..., "message": ...}` with the given
/// status, the wire shape `@atproto/xrpc-server` emits.
pub fn xrpc_error(
	status: StatusCode,
	error: &str,
	message: impl AsRef<str>,
) -> Response {
	Response::from_status_body(
		status,
		serde_json::json!({"error": error, "message": message.as_ref()})
			.to_string(),
		MediaType::Json,
	)
}

/// `GET /xrpc/app.bsky.feed.getFeedSkeleton?feed=<at-uri>&limit=..&cursor=..`
///
/// Validates the feed at uri against the ancestor [`FeedGenerator`], finds the
/// matching [`FeedDef`] entity beneath it, and calls its
/// `Action<FeedQuery, FeedSkeleton>`. Caller auth is not checked, matching the
/// reference implementation's behavior for feeds that are not user specific.
#[action(exchange)]
#[derive(Debug, Default, Clone, Component, Reflect)]
#[reflect(Component, Default)]
pub async fn GetFeedSkeleton(
	cx: ActionContext<RequestParts>,
) -> Result<Response> {
	let world = cx.world();
	let caller = cx.caller.clone();
	let parts = cx.take();
	// params: feed (required at uri), limit (1..=100, default 50), cursor
	let Some(feed_param) = parts.get_param("feed") else {
		return xrpc_error(
			StatusCode::BAD_REQUEST,
			"InvalidRequest",
			"missing feed param",
		)
		.xok();
	};
	let Ok(feed_uri) = AtUri::parse(feed_param) else {
		return xrpc_error(
			StatusCode::BAD_REQUEST,
			"InvalidRequest",
			format!("invalid feed uri: {feed_param}"),
		)
		.xok();
	};
	let limit = parts
		.get_param("limit")
		.and_then(|limit| limit.parse::<usize>().ok())
		.unwrap_or(DEFAULT_FEED_LIMIT)
		.clamp(1, 100);
	let cursor = match parts.get_param("cursor") {
		Some(cursor) => match FeedCursor::parse(cursor) {
			Ok(cursor) => Some(cursor),
			Err(_) => {
				return xrpc_error(
					StatusCode::BAD_REQUEST,
					"InvalidRequest",
					"malformed cursor",
				)
				.xok();
			}
		},
		None => None,
	};
	// resolve the generator config and the addressed feed entity
	let feed_entity = caller
		.with_state::<(
			AncestorQuery<&FeedGenerator>,
			Query<(Entity, &FeedDef)>,
		), Result<Option<Entity>>>(move |entity, (generators, feeds)| {
			let generator_entity = generators.get_entity(entity)?;
			let config = generators.get(entity)?;
			if feed_uri.did().as_str() != config.publisher_did
				|| *feed_uri.collection() != FeedGenerator::COLLECTION
			{
				return None.xok();
			}
			feeds
				.iter()
				.filter(|(_, def)| def.rkey == feed_uri.rkey().as_str())
				.find(|(feed_entity, _)| {
					generators.get_entity(*feed_entity).ok()
						== Some(generator_entity)
				})
				.map(|(feed_entity, _)| feed_entity)
				.xok()
		})
		.await??;
	let Some(feed_entity) = feed_entity else {
		return xrpc_error(
			StatusCode::BAD_REQUEST,
			"UnsupportedAlgorithm",
			"Unsupported algorithm",
		)
		.xok();
	};
	let skeleton = world
		.entity(feed_entity)
		.call::<FeedQuery, FeedSkeleton>(FeedQuery { limit, cursor })
		.await?;
	Response::with_json(&skeleton)
}

/// `GET /xrpc/app.bsky.feed.describeFeedGenerator`
///
/// Lists every [`FeedDef`] under this generator as its declaration uri.
#[action(exchange)]
#[derive(Debug, Default, Clone, Component, Reflect)]
#[reflect(Component, Default)]
pub fn DescribeFeedGenerator(
	cx: In<ActionContext<RequestParts>>,
	generators: AncestorQuery<&FeedGenerator>,
	feeds: Query<(Entity, &FeedDef)>,
) -> Result<Response> {
	let generator_entity = generators.get_entity(cx.id())?;
	let config = generators.get(cx.id())?;
	let feed_uris = feeds
		.iter()
		.filter(|(feed_entity, _)| {
			generators.get_entity(*feed_entity).ok() == Some(generator_entity)
		})
		.map(|(_, def)| {
			config
				.feed_uri(&def.rkey)
				.map(|uri| serde_json::json!({ "uri": uri.to_string() }))
		})
		.collect::<Result<Vec<_>>>()?;
	Response::with_json(&serde_json::json!({
		"did": config.service_did(),
		"feeds": feed_uris,
	}))
}

/// `GET /.well-known/did.json`
///
/// The did:web document pointing the network at this service, or 404 when the
/// service did does not end with the configured hostname (reference parity).
#[action(exchange)]
#[derive(Debug, Default, Clone, Component, Reflect)]
#[reflect(Component, Default)]
pub fn WellKnownDid(
	cx: In<ActionContext<RequestParts>>,
	generators: AncestorQuery<&FeedGenerator>,
) -> Result<Response> {
	let config = generators.get(cx.id())?;
	let service_did = config.service_did();
	if !service_did.ends_with(config.hostname.as_str()) {
		return Response::from_status(StatusCode::NOT_FOUND).xok();
	}
	Response::with_json(&serde_json::json!({
		"@context": ["https://www.w3.org/ns/did/v1"],
		"id": service_did,
		"service": [{
			"id": "#bsky_fg",
			"type": "BskyFeedGenerator",
			"serviceEndpoint": format!("https://{}", config.hostname),
		}],
	}))
}

/// `GET /xrpc/_health`, the conventional feed generator liveness probe.
#[action(exchange)]
#[derive(Debug, Default, Clone, Component, Reflect)]
#[reflect(Component, Default)]
pub fn XrpcHealth(_cx: In<ActionContext<RequestParts>>) -> Result<Response> {
	Response::with_json(
		&serde_json::json!({"version": env!("CARGO_PKG_VERSION")}),
	)
}

#[cfg(test)]
mod test {
	use crate::prelude::*;
	use beet::exports::bevy::ecs::system::RunSystemOnce;
	use beet::prelude::*;

	const FEED_URI: &str = "at://did:plc:pppppppppppppppppppppppp/app.bsky.feed.generator/whats-alf";

	fn test_tree() -> impl Bundle {
		(Router::with_defaults(), children![(
			FeedGenerator::new(
				"feed.example.com",
				"did:plc:pppppppppppppppppppppppp",
			),
			FeedGenerator::routes(),
			children![(
				FeedDef::new("whats-alf"),
				ChronologicalFeed,
				PostFilter::text_contains("alf"),
			)],
		)])
	}

	/// Spawn the tree and seed the feed's index with three posts.
	fn seeded_world() -> (World, Entity) {
		let mut world = (AsyncPlugin, RouterPlugin).into_world();
		let root = world.spawn(test_tree()).flush();
		let feed = world
			.run_system_once(|query: Query<Entity, With<FeedDef>>| -> Entity {
				query.single().unwrap()
			})
			.unwrap();
		let mut index = world.get_mut::<PostIndex>(feed).unwrap();
		for (rkey, cid, time) in
			[("1", "cid1", 100), ("2", "cid2", 300), ("3", "cid3", 200)]
		{
			index.insert(IndexedPost {
				uri: format!(
					"at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/app.bsky.feed.post/{rkey}"
				)
				.into(),
				cid: cid.into(),
				indexed_at_us: time,
			});
		}
		(world, root)
	}

	#[beet::test(timeout_ms = 10000)]
	async fn serves_feed_skeleton() {
		let (mut world, root) = seeded_world();
		let response = world
			.entity_mut(root)
			.exchange(Request::get(format!(
				"xrpc/app.bsky.feed.getFeedSkeleton?feed={FEED_URI}"
			)))
			.await;
		response.status().xpect_eq(StatusCode::OK);
		let skeleton = response.json::<FeedSkeleton>().await.unwrap();
		skeleton
			.feed
			.iter()
			.map(|post| post.post.as_str())
			.collect::<Vec<_>>()
			.xpect_eq(vec![
				"at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/app.bsky.feed.post/2",
				"at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/app.bsky.feed.post/3",
				"at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/app.bsky.feed.post/1",
			]);
		skeleton.cursor.unwrap().xpect_eq("100::cid1");
	}

	#[beet::test(timeout_ms = 10000)]
	async fn paginates_with_cursor() {
		let (mut world, root) = seeded_world();
		let first = world
			.entity_mut(root)
			.exchange(Request::get(format!(
				"xrpc/app.bsky.feed.getFeedSkeleton?feed={FEED_URI}&limit=2"
			)))
			.await
			.json::<FeedSkeleton>()
			.await
			.unwrap();
		first.feed.len().xpect_eq(2);
		let second = world
			.entity_mut(root)
			.exchange(Request::get(format!(
				"xrpc/app.bsky.feed.getFeedSkeleton?feed={FEED_URI}&limit=2&cursor={}",
				first.cursor.unwrap()
			)))
			.await
			.json::<FeedSkeleton>()
			.await
			.unwrap();
		second.feed.len().xpect_eq(1);
		second.feed[0].post.xpect_eq(
			"at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/app.bsky.feed.post/1",
		);
	}

	#[beet::test(timeout_ms = 10000)]
	async fn rejects_unsupported_algorithms() {
		let (mut world, root) = seeded_world();
		for feed in [
			// unknown rkey
			"at://did:plc:pppppppppppppppppppppppp/app.bsky.feed.generator/nope",
			// wrong publisher
			"at://did:plc:oooooooooooooooooooooooo/app.bsky.feed.generator/whats-alf",
			// wrong collection
			"at://did:plc:pppppppppppppppppppppppp/app.bsky.feed.post/whats-alf",
		] {
			let response = world
				.entity_mut(root)
				.exchange(Request::get(format!(
					"xrpc/app.bsky.feed.getFeedSkeleton?feed={feed}"
				)))
				.await;
			response.status().xpect_eq(StatusCode::BAD_REQUEST);
			response
				.text()
				.await
				.unwrap()
				.xpect_contains("UnsupportedAlgorithm");
		}
	}

	#[beet::test(timeout_ms = 10000)]
	async fn rejects_invalid_requests() {
		let (mut world, root) = seeded_world();
		let missing = world
			.entity_mut(root)
			.exchange(Request::get("xrpc/app.bsky.feed.getFeedSkeleton"))
			.await;
		missing.status().xpect_eq(StatusCode::BAD_REQUEST);
		missing
			.text()
			.await
			.unwrap()
			.xpect_contains("InvalidRequest");

		let malformed_cursor = world
			.entity_mut(root)
			.exchange(Request::get(format!(
				"xrpc/app.bsky.feed.getFeedSkeleton?feed={FEED_URI}&cursor=abc"
			)))
			.await;
		malformed_cursor.status().xpect_eq(StatusCode::BAD_REQUEST);
		malformed_cursor
			.text()
			.await
			.unwrap()
			.xpect_contains("malformed cursor");
	}

	#[beet::test(timeout_ms = 10000)]
	async fn describes_feeds() {
		let (mut world, root) = seeded_world();
		let body = world
			.entity_mut(root)
			.exchange(Request::get("xrpc/app.bsky.feed.describeFeedGenerator"))
			.await
			.unwrap_str()
			.await;
		body.xpect_contains("did:web:feed.example.com")
			.xpect_contains(FEED_URI);
	}

	#[beet::test(timeout_ms = 10000)]
	async fn serves_did_document() {
		let (mut world, root) = seeded_world();
		let body = world
			.entity_mut(root)
			.exchange(Request::get(".well-known/did.json"))
			.await
			.unwrap_str()
			.await;
		body.xpect_contains("\"id\":\"did:web:feed.example.com\"")
			.xpect_contains("BskyFeedGenerator")
			.xpect_contains("https://feed.example.com");
	}

	#[beet::test(timeout_ms = 10000)]
	async fn hides_did_document_on_foreign_service_did() {
		let mut world = (AsyncPlugin, RouterPlugin).into_world();
		let root = world
			.spawn((Router::with_defaults(), children![(
				FeedGenerator::new(
					"feed.example.com",
					"did:plc:pppppppppppppppppppppppp"
				)
				.with_service_did("did:web:other.com"),
				FeedGenerator::routes(),
			)]))
			.flush();
		world
			.entity_mut(root)
			.exchange(Request::get(".well-known/did.json"))
			.await
			.status()
			.xpect_eq(StatusCode::NOT_FOUND);
	}

	#[beet::test(timeout_ms = 10000)]
	async fn reports_health() {
		let (mut world, root) = seeded_world();
		world
			.entity_mut(root)
			.exchange(Request::get("xrpc/_health"))
			.await
			.unwrap_str()
			.await
			.xpect_contains("version");
	}
}
