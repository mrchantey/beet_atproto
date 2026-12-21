# Read a feed

In this tutorial we will read Bluesky feeds with a beet scene. By the end you will have printed a live feed to your terminal, then pointed the same scene at a feed of your own.

No account, no API key, no signup. Bluesky's AppView answers reads to anyone, and that is the whole first half of this tutorial. If the words *AppView*, *skeleton* or *at:// uri* are new, read the [AT Protocol overview](./README.md) first, it takes ten minutes.

## Set up

These crates are pre-release and unpublished, so the scenes run from a checkout of this repository, with beet's checked out beside it:

```sh
git clone https://github.com/mrchantey/beet
git clone https://github.com/mrchantey/beet_atproto
cd beet_atproto
```

Every scene here runs through `just cli`, this repository's beet binary. It is the stock beet runner plus the types this repository defines, such as `FeedReader`, which the stock `beet` cannot know. The first run builds it, which takes a while.

## Read a real feed

Create `examples/hello_feed/main.bsx` with this:

```html
<CallOnReady {HttpServer{port:8338}}>
	<Router>
		<Route path="/" {FixedPage}>
			<p>{$entity:feed/FeedStatus.text}</p>
			<ThreadView newest_first=true {ThreadRef($entity:feed)}/>
		</Route>
	</Router>
	<Thread bx:ref="feed" {FeedReader}/>
</CallOnReady>
```

Read it from the bottom up:

- `<Thread bx:ref="feed">` is a thread of posts, named `feed` so the page can find it.
- `FeedReader` polls a feed and appends every new post to the thread's records, the posts loaded so far. With no source named it reads `whats-hot`, Bluesky's own Discover feed, a stable published feed handy for demos.
- The route `/` is a page: a status line bound to the reader's `FeedStatus`, then a `ThreadView` of the thread, newest post on top.
- `<CallOnReady {HttpServer{port:8338}}>` is what runs it: on load it renders the page once to your terminal and exits.

## Run it

```sh
just cli --entry=examples/hello_feed
```

It serves the page on port 8338. Open http://localhost:8338 in a browser, or ask for it as markdown from another terminal:

```sh
curl -H 'accept: text/markdown' localhost:8338
```

You will see whatever the network is talking about right now, the status line first, then each post its author and text, newest on top:

```text
following at://did:plc:z72i7hdynmk6r22z27h6tvur/app.bsky.feed.generator/whats-hot via the appview · 30 posts

For the Love of Missy

When it's Monday but you're an unemployed freeloader.

biftechnoir

Lance Henriksen was one of three actors to be killed by a Terminator, an Alien, and a Predator.
```

The status line reads `connecting to ..` until the first page lands, a second or two. An account may have no display name, in which case its handle stands in, and a post of only an image has no text. You will see all of these in any real feed.

## Why that was one call, and yours will be two

Reading `whats-hot` was one call to the AppView, `getFeed`, which did two jobs at once. It asked the feed's generator *which* posts are in the feed, then hydrated those uris into posts with authors and counts. The AppView can only do that for feeds with a published declaration record, though. A generator running on your laptop has none, so for your own feed the reader does both halves itself:

1. ask your generator for a **skeleton**, a page of at:// uris
2. ask the AppView what those uris **are**

That is exactly what the AppView was doing on your behalf. Run through the [feed generator tutorial](./feed_generator.md) in another terminal first, then name your generator as the reader's source:

```html
<Thread bx:ref="feed" {FeedReader{source:FeedSource::Skeleton{host:"http://localhost:8337", feed:"at://did:plc:pppppppppppppppppppppppp/app.bsky.feed.generator/whats-alf"}}}/>
```

Restart it and fetch the page again. Same shape of output, but every post is one your own filter chose, and the status line reads `via http://localhost:8337`. A generator that is not running says so there, `cannot reach ..`, and the reader keeps retrying rather than quietly reading something else. To have it fall back to a published feed instead, name one with `fallback:"at://.."`.

Two details worth knowing. The AppView hydrates at most 25 uris per call, as the lexicon allows, so the reader batches. It also silently drops posts that have since been deleted, so a hydrated page can be shorter than the skeleton that produced it. That is correct behavior, not an error.

## Polling without repeats

A feed endpoint always hands back the newest page, so polling it means seeing the same posts again and again. The reader remembers what it has shown, through `FeedFollow`, and appends only what is new. Every `poll` it asks again, ten seconds by default, `FeedReader{poll:"2s", ..}` for a busier feed.

## One page, three surfaces

The page you wrote is not terminal shaped. The full example beside this file, `examples/client`, serves the same page from one router to a browser on 8338, a live terminal UI that tails new posts, or stdout once, chosen by `--server` alone:

```sh
just cli --entry=examples/client --server=tui
just cli --entry=examples/client --server=cli
```

The one-shot waits for the reader's first poll to land before it renders, so it prints posts rather than the `connecting..` status.

Next, [Run a feed generator](./feed_generator.md) builds the other half: the service that decides what belongs in a feed.
