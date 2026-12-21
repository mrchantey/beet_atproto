//! Each example entry loads under this repository's binary's plugins, the
//! feed generator's routes answer in process with no firehose dial, and the
//! client renders against an AppView in process.
beet::test_main!();

use beet::exports::bevy::app::ScheduleRunnerPlugin;
use beet::exports::bevy::ecs::system::RunSystemOnce;
use beet::net::prelude::sockets::SocketClosedNotify;
use beet::prelude::entry_build::load_entry_owned;
use beet::prelude::*;
use beet_atproto::prelude::*;

/// Load `markup` as an entry does, under this repository's binary's plugins,
/// held inert so no server starts, failing on any tag or spread nothing
/// registers.
fn load(markup: &str) -> App {
	let mut app = App::new();
	app.add_plugins((BeetPlugins, BeetAtprotoPlugin));
	BsxParser::spawn_checked(app.world_mut(), markup).unwrap();
	app.world_mut().flush();
	app
}

/// [`load`] `markup`, the app dropped once it has.
fn loads(markup: &str) { drop(load(markup)); }

#[beet::test]
fn feed_generator_loads() {
	loads(include_str!("../examples/feed_generator/main.bsx"));
}

#[beet::test]
fn client_loads() { loads(include_str!("../examples/client/main.bsx")); }

#[beet::test]
fn feed_layout_loads() {
	loads(include_str!("../examples/client/templates/FeedLayout.bsx"));
}

/// Every scene the tutorials and the README have a reader write loads.
#[beet::test]
fn tutorial_scenes_load() {
	for doc in [
		include_str!("../README.md"),
		include_str!("../examples/client.md"),
		include_str!("../examples/feed_generator.md"),
	] {
		let blocks = doc.split("```html\n").skip(1).collect::<Vec<_>>();
		blocks.is_empty().xpect_false();
		for block in blocks {
			loads(block.split("```").next().unwrap());
		}
	}
}

/// A flag overrides the field it binds, its absence leaving the scene's own.
#[beet::test]
fn feed_generator_binds_its_flags() {
	for (args, hostname, filter) in [
		("", "example.com", "alf"),
		(
			"--hostname=feed.example.org --filter=bevy",
			"feed.example.org",
			"bevy",
		),
	] {
		let mut app = App::new();
		app.add_plugins((BeetPlugins, BeetAtprotoPlugin))
			.insert_resource(LaunchParams::parse(args));
		BsxParser::spawn_checked(
			app.world_mut(),
			include_str!("../examples/feed_generator/main.bsx"),
		)
		.unwrap();
		app.update();
		let world = app.world_mut();
		world.query_once::<&FeedGenerator>()[0]
			.hostname
			.as_str()
			.xpect_eq(hostname);
		world.query_once::<&PostFilter>()[0]
			.contains
			.as_deref()
			.xpect_eq(Some(filter));
	}
}

/// The scene's xrpc routes answer over a seeded index: the router serving
/// them is the `serve` route's, which never started, so nothing dialed.
#[beet::test(timeout_ms = 10000)]
async fn feed_generator_serves_a_seeded_index() {
	let mut app = load(include_str!("../examples/feed_generator/main.bsx"));
	let world = app.world_mut();
	let (feed, router) = world
		.run_system_once(
			|feeds: Query<Entity, With<FeedDef>>,
			 routers: Query<(Entity, &ChildOf), With<Router>>,
			 servers: Query<(), With<Jetstream>>| {
				let router = routers
					.iter()
					.find(|(_, parent)| servers.contains(parent.parent()))
					.map(|(entity, _)| entity)
					.unwrap();
				(feeds.single().unwrap(), router)
			},
		)
		.unwrap();
	world
		.get_mut::<PostIndex>(feed)
		.unwrap()
		.insert(IndexedPost {
			uri: "at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/app.bsky.feed.post/1"
				.into(),
			cid: "cid1".into(),
			indexed_at_us: 100,
		});
	world
		.entity_mut(router)
		.exchange(Request::get("xrpc/app.bsky.feed.describeFeedGenerator"))
		.await
		.unwrap_str()
		.await
		.xpect_contains("app.bsky.feed.generator/whats-alf");
	world
		.entity_mut(router)
		.exchange(Request::get(
			"xrpc/app.bsky.feed.getFeedSkeleton?feed=at://did:plc:pppppppppppppppppppppppp/app.bsky.feed.generator/whats-alf",
		))
		.await
		.unwrap_str()
		.await
		.xpect_contains("app.bsky.feed.post/1");
	// the dial loop's first act, so its absence is no dial
	world
		.query_filtered::<(), With<SocketClosedNotify>>()
		.iter(world)
		.count()
		.xpect_eq(0);
}

/// The client entry renders the posts its reader hydrates, its generator and
/// AppView both [`in_process_appview`], loaded from a package as a launch
/// loads it, its servers held inert.
#[beet::test(timeout_ms = 20000)]
async fn client_renders_against_an_in_process_appview() {
	let origin = in_process_appview();
	let markup = include_str!("../examples/client/main.bsx")
		.replace("http://localhost:8337", &origin)
		.replace(
			"FeedReader{",
			&format!("FeedReader{{appview:AppView{{host:\"{origin}\"}}, "),
		);
	let store = BlobStore::temp();
	for (path, text) in [
		(fwd_path!("main.bsx"), markup.as_str()),
		(
			fwd_path!("templates/FeedLayout.bsx"),
			include_str!("../examples/client/templates/FeedLayout.bsx"),
		),
	] {
		store.insert(&path, text.to_string()).await.unwrap();
	}
	let mut app = App::new();
	app.add_plugins((BeetPlugins, BeetAtprotoPlugin));
	// the binary's surface, as `main` spawns it, for the entry's `<RequireCfg/>`
	app.world_mut()
		.spawn(crate_registration!().with_skip_prefix());
	load_entry_owned(
		app.world_mut(),
		ResolvedEntry::source(store, fwd_path!("main.bsx")),
	)
	.await
	.unwrap();
	// the reader is `Loading` until its first page lands, which a settle
	// waits on as a one-shot render (`--server=cli`) does
	TemplatePending::settle_owned(app.world_mut()).await;
	let world = app.world_mut();
	let router = world
		.query_filtered::<Entity, With<Router>>()
		.single(world)
		.unwrap();
	let page = world
		.entity_mut(router)
		.exchange(Request::get("/").with_accept(MediaType::Markdown))
		.await
		.unwrap_str()
		.await;
	page.clone().xpect_contains(&format!("via {origin}"));
	// the skeleton's order, newest on top, a missing display name its handle
	page.xpect_contains(
		"Alf\n\nalf is back\n\nmelmac.example.com\n\nno cats on melmac",
	);
}

/// A feed generator and AppView in one, answering the fixtures on a thread
/// and port of its own, its origin returned.
fn in_process_appview() -> String {
	let store = BlobStore::temp();
	for (path, body) in [
		(
			fwd_path!("xrpc/app.bsky.feed.getFeedSkeleton"),
			include_str!("fixtures/get_feed_skeleton.json"),
		),
		(
			fwd_path!("xrpc/app.bsky.feed.getPosts"),
			include_str!("fixtures/get_posts.json"),
		),
	] {
		async_ext::block_on(store.insert(&path, body)).unwrap();
	}
	let (mut server, on_spawn) =
		HttpServer::bind_loopback(HttpServer::start_mini_on);
	// leave the process-global loopback port to whoever owns it
	server.canonical = false;
	let origin = server.local_url();
	std::thread::spawn(move || {
		App::new()
			.add_plugins((
				MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(
					Duration::from_millis(1),
				)),
				RouterPlugin,
			))
			.spawn((server, on_spawn, store, children![(
				Router::default(),
				children![
					ServeBlobs {
						prefix: "appview".into(),
						cache: default(),
						write: false,
					}
					.into_snippet_bundle()
				]
			)]))
			.run();
	});
	format!("{origin}/appview")
}
