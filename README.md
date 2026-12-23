# Trace Seven

An unofficial implementation of Null Signal Games’ Netrunner with an original rules engine, the Second Shift campaign, AI opponents and multiplayer.

## Play locally

This migration branch launches the Rust server and engine by default. Install stable Rust, SQLite development headers, Node.js 22.13+, npm 10+ and PostgreSQL. Run `./play` from the repository root and open [Trace Seven](http://127.0.0.1:4310).

The first launch uses npm to build the browser assets. The server runs without Node or Bun. Use `TRACE7_BACKEND=native-dev ./play` for faster incremental builds. See [native coverage](game/rust/README.md#native-server) for the current limits and supported decks. Native games have separate storage. To run the full TypeScript game on Node or reopen a game from that backend, use `TRACE7_BACKEND=rust ./play`.

Local saves and generated builds stay out of Git. See [setup](game/README.md#start) and [backups](game/README.md#postgresql-and-backups) for details.

Start with [Learn to play](game/PLAY.md#learn-to-play). Try [faction sparring](game/SPARRING.md) in Standard, Startup or Eternal, or choose a [Reboot preconstructed deck](game/REBOOT.md#preconstructed-decks). See [formats](game/FORMATS.md) for earlier card pools and lists.

The [player guide](game/PLAY.md) covers building decks, multiplayer, replays and settings. The [board guide](game/CONTROLS.md) covers timing, payments and [keyboard shortcuts](game/CONTROLS.md#keyboard-shortcuts).

## Work on the game

- Start with the [shared implementation paths](game/README.md#shared-implementation-paths) and [code map](game/README.md#where-to-make-changes).
- Follow the guides for [card rules](game/engine/cards/README.md), [decisions and saves](game/REPLAY.md), [AI](game/AI.md), [translations](game/TERMINOLOGY.md), [loading](game/COLD_LOAD.md) and [motion](game/ui/table/MOTION.md).
- Choose [checks by area](game/CHECKS.md#choose-checks) and read the [release guidelines](game/README.md#writing-whats-new).
- [Card library](library/README.md) and [reference index](reference/README.md) supply card data, artwork, rules and rulings for the build. The library also includes [Worlds decklists](library/meta-decks/README.md).

For remote play, follow the [hosting and security guide](game/SECURITY.md). Keep the local launcher and database off the network.
