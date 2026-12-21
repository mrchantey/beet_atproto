# beet_atproto

An AT Protocol (Bluesky) toolkit for the [beet](https://github.com/mrchantey/beet) engine: what beet does not use yet, one crate per concern under `crates/` (see Crate layout below) re-exported by the root `beet_atproto` facade crate.

## Context

This repository builds on Beet, which sits beside it at `../beet`. Before working here, read `../beet/AGENTS.md` whole and the descriptions of Beet's skills, `../beet/.agents/skills/*/SKILL.md`, and follow them, and every skill that applies, as if working in Beet, as Beet's own instructions build on the global ones. This file holds only what differs here, and wins where the two conflict.

What differs from Beet's conventions:

- Depend on the `beet` facade, never the individual beet crates: external `#[action]`/`#[template]` macro expansions emit `beet::` paths, which only resolve against the facade.
- Tests use `#[beet::test]` and `beet::test_main!()`, the facade re-exports of the beet_core harness. Lib crates gate the `test_main!` invocation behind `#[cfg(test)]` so plain builds do not need the facade's `testing` feature.
- Direct bevy paths go through `beet::exports::bevy`.

## Crate layout

The protocol's core lives in beet, each piece behind its crate's `atproto` feature: the primitives, `AtprotoRecord` and `Provenance` in `beet_core`; the `Pds` family, the converge, `XrpcPds`, the `AtprotoAuth` seam, did and handle resolution, `<AtprotoAccount/>`, `FeedPost`, `RichText` and the `AppView` client in `beet_net`; the handle block and its probe in `beet_infra`. Their words are those crates' module docs. Nothing new is built here that beet will use; what stays is what no beet use needs yet, each upstreamed the same way when one arrives:

- `crates/client` (`beet_atproto_client`): `FeedReader`, polling a feed into a thread, and `FeedFollow`, keeping it free of repeats; the posts it hydrates come through `beet_net`'s `AppView`.
- `crates/feed` (`beet_atproto_feed`): the feed generator. Its `PublishFeed` still speaks `createSession` and `putRecord` itself, and moves onto beet's `Pds` and `AppPassword` when it is upstreamed.
- `crates/shared` (`beet_atproto_shared`): the `getFeedSkeleton` shapes the two share.

## Commands

- `just test`: the workspace crates native suites, and each example scene loading under `BeetAtprotoPlugin`
- `just test-live`: live network tests against public Bluesky infrastructure (writes are beet's: `beet_net`'s `atproto` module docs carry the throwaway account runbook)
- `just build-wasm`: wasm builds of the lib crates
- `just cli --entry=examples/feed_generator serve`: serve a whats-alf feed on 8337
- `just cli --entry=examples/client`: read it (or Bluesky's published whats-hot fallback) on 8338

Every example is a scene served by `just cli`, this repository's `beet-atproto` binary (`src/main.rs`, the `cli` feature): the stock runner plus `BeetAtprotoPlugin`, so a tag defined here resolves. The tutorials in `examples/*.md`, starting at `examples/README.md`, build up to them.
