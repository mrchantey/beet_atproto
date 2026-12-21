# Run a feed generator

In this tutorial we will build the service behind a custom Bluesky feed: it subscribes to the live firehose, keeps the posts it likes, and serves them as a feed skeleton over HTTP. By the end you will have a working feed you can read from the client you built in the [previous tutorial](./client.md).

Everything up to the final section runs with no Bluesky account. The last section publishes the feed so it appears in the Bluesky app, and that step alone needs an account and a public hostname.

If *skeleton*, *DID* or *Jetstream* are new, start with the [AT Protocol overview](./README.md).

## Set up

These crates are pre-release and unpublished, so the scenes run from a checkout of this repository, with beet's checked out beside it, as the [client tutorial](./client.md) sets up. Every scene runs through `just cli`, this repository's beet binary, the stock runner plus the types defined here.

## Write the generator

Create `examples/hello_generator/main.bsx` with this:

```html
<CallOnReady {(HttpServer{port:8337}, Jetstream)}>
	<Router {FeedGenerator{hostname:"example.com", publisher_did:"did:plc:pppppppppppppppppppppppp"}}>
		<FeedRoutes/>
		<FeedDef rkey="whats-alf" {(ChronologicalFeed, PostFilter{contains:"alf"})}/>
	</Router>
</CallOnReady>
```

That is the whole service. Read it from the inside out:

- `PostFilter{contains:"alf"}` decides what belongs in the feed. This is your algorithm.
- `ChronologicalFeed` decides what a page looks like: newest first, cursor paginated, over the posts the filter kept. Swapping in your own means providing an `Action<FeedQuery, FeedSkeleton>` instead.
- `<FeedDef rkey="whats-alf">` names the feed. This is the rkey, the tail of the feed's at:// uri.
- `<FeedRoutes/>` attaches the four endpoints the network expects: `getFeedSkeleton`, `describeFeedGenerator`, the DID document at `/.well-known/did.json`, and a health probe.
- `Jetstream` subscribes to a public firehose instance and routes post creates and deletes into every feed's index. It rides the server, so it connects when the server starts and closes when it stops.

The `FeedGenerator` fields are the two identities involved: the `hostname` serving the feed (which becomes `did:web:example.com`), and the `publisher_did` of the account that will publish it. Placeholders are fine while you are local, so long as they are well formed (`did:plc:` and 24 base32 characters, or `did:web:` and a host); the publishing section swaps in real ones.

## Run it

```sh
just cli --entry=examples/hello_generator
```

The process connects to the firehose and serves on port 8337. In another terminal, ask it what it is:

```sh
curl -s localhost:8337/xrpc/_health
curl -s localhost:8337/.well-known/did.json
curl -s localhost:8337/xrpc/app.bsky.feed.describeFeedGenerator
```

```text
{"version":"0.1.0"}
{"@context":["https://www.w3.org/ns/did/v1"],"id":"did:web:example.com","service":[{"id":"#bsky_fg","serviceEndpoint":"https://example.com","type":"BskyFeedGenerator"}]}
{"did":"did:web:example.com","feeds":[{"uri":"at://did:plc:pppppppppppppppppppppppp/app.bsky.feed.generator/whats-alf"}]}
```

Then ask for the feed itself:

```sh
curl -s 'localhost:8337/xrpc/app.bsky.feed.getFeedSkeleton?feed=at://did:plc:pppppppppppppppppppppppp/app.bsky.feed.generator/whats-alf&limit=3'
```

```text
{"cursor":"1785896267179618::bafyreia7sodws7p4ab...","feed":[{"post":"at://did:plc:7kvekkdjojz3vbcqko6w6hup/app.bsky.feed.post/3msce352qwc2n"},...]}
```

Real accounts, real posts, seconds old. Note what is *not* in that response: no text, no authors, no counts. A skeleton is uris and a cursor, and that is the entire contract.

Pass that cursor back as `&cursor=...` and you get the next page, with no overlap. Ask for a feed that does not exist and you get the protocol's error shape, `{"error":"UnsupportedAlgorithm",...}` with a 400, which is what the network expects when it probes you.

The feed fills within seconds, which is generous of it: `contains` is a plain case insensitive substring match, so `alf` also catches *half*, *Ralf* and *alfabeto*. Your algorithm is being literal. Tightening it past what a scene can say is a filter written in Rust, `PostFilter::new`, any closure over the event and the record, inserted by a component of your own:

```rust
PostFilter::new(|_, post| {
	post.text
		.to_lowercase()
		.split_whitespace()
		.any(|word| word == "alf")
})
```

That is the honest whats-alf, and the feed goes quiet for a long while. Keep the substring filter for now, so the next step has posts to show.

## Read it with your client

Leave the generator running and go back to the [client tutorial](./client.md)'s second scene, the one reading a skeleton and hydrating it. Its source already names `http://localhost:8337` and the `whats-alf` feed, so:

```sh
just cli --entry=examples/hello_feed
```

prints your own feed, in full, with authors and post text. That is the complete loop: your filter chose the posts, your service served the uris, and the public AppView filled in the rest. Nobody had to authenticate.

## Publish it to a real account

This last step is optional, and the only one needing an account. Publishing writes a small record to your repo saying "this feed exists and this service answers for it". Once it is there, the feed appears in the Bluesky app and the AppView will proxy it for anyone.

Two things must be true first:

1. Your generator answers **https** at a public hostname. That hostname *is* its identity, because the network resolves `did:web:yourhost.com` by fetching `https://yourhost.com/.well-known/did.json`, which your service already serves. A tunnel is plenty for a first run.
2. You have an **app password**, from Settings > Privacy and Security in the Bluesky app. Never your account password. Revoke it afterwards if you like.

The full example beside this file, `examples/feed_generator`, is your generator grown into a command line: `serve` is the service you just ran, and `publish` writes the declaration record. Its `--hostname`, `--publisher` and `--filter` flags bind the scene's fields, so serve it at the real hostname and confirm `https://yourhost.com/.well-known/did.json` loads from the open internet:

```sh
just cli --entry=examples/feed_generator --hostname=yourhost.com --publisher=<your-did> serve
```

Publishing reads the app password from `BSKY_APP_PASSWORD`, never from a flag, so it stays out of your shell history. Set it in the environment, or seal it into this directory's `secrets.toml`, which the scene's `<Secrets/>` loads on every run:

```sh
just cli --entry=examples/feed_generator secrets/set BSKY_APP_PASSWORD
```

Then publish once:

```sh
just cli --entry=examples/feed_generator --hostname=yourhost.com --publisher=<your-did> \
	publish --handle=you.bsky.social --display-name="What's Alf" --description="posts about alf"
```

```text
published at://did:plc:your-account-did/app.bsky.feed.generator/whats-alf
the feed now appears in the Bluesky app under Feeds
```

Open the Bluesky app and the feed is under Feeds, served by the process on your machine. Re-running `publish` updates the display name and description in place, and `PublishFeed::unpublish` deletes the record, removing the feed.

The neat closing test is to read your published feed back through the *official* path, using the client's first scene with your new uri as its source, `FeedReader{source:FeedSource::AppViewFeed{feed:"at://.."}}`. That request goes to the AppView, which resolves your declaration record, calls your laptop for the skeleton, hydrates it, and hands it back. Every arrow in the protocol, exercised once.

## What you have built

You have run a piece of social infrastructure. It is a filter over a firehose with four HTTP endpoints, and the reason that is enough is the protocol's central split: curation is separate from storage and indexing, so a feed generator never stores a post or serves its text.

Some directions from here:

- **A better algorithm.** `PostFilter::new` takes any closure over the event and the record, and any `Action<FeedQuery, FeedSkeleton>` can replace `ChronologicalFeed` entirely. Ranking, sampling and per-feed state are all just Rust.
- **Several feeds at once.** Add more `<FeedDef>`s, each with its own filter and rkey. They share the one firehose connection.
- **Persistence.** `PostIndex` is in memory, like the reference kit's default, so a restart starts the feed over. A durable store is the natural next step for anything long-lived.
