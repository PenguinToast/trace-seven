# Trace Seven

An unofficial implementation of Null Signal Games’ Netrunner with an original rules engine, the Second Shift campaign, AI opponents and multiplayer.

## Play locally

Building this game requires the [private source collection](game/ASSETS.md) or a complete local copy matching [the lockfile](game/assets.lock.json). A public clone contains the code and the file inventory. Install Python 3.10+, stable Rust, SQLite development headers, Node.js 22.13+, npm 10+ and PostgreSQL. Run `./play` from the repository root and open [Trace Seven](http://127.0.0.1:4310).

The first launch uses npm to build the browser assets. The server runs without Node or Bun. Use `TRACE7_BACKEND=native-dev ./play` for faster incremental builds. See [native coverage](game/rust/README.md#native-server) for the current limits and supported decks. Native games have separate storage.

Local saves and generated builds stay out of Git. See [setup](game/README.md#start) and [backups](game/README.md#postgresql-and-backups) for details.

Start with [Learn to play](game/PLAY.md#learn-to-play). Try [faction sparring](game/SPARRING.md) in Standard, Startup or Eternal, or choose a [Reboot preconstructed deck](game/REBOOT.md#preconstructed-decks). See [formats](game/FORMATS.md) for earlier card pools and lists.

The [player guide](game/PLAY.md) covers building decks, multiplayer, replays and settings. The [board guide](game/CONTROLS.md) covers timing, payments and [keyboard shortcuts](game/CONTROLS.md#keyboard-shortcuts).

## Work on the game

- Start with the [shared implementation paths](game/README.md#shared-implementation-paths) and [code map](game/README.md#where-to-make-changes).
- Follow the guides for [card rules](game/engine/cards/README.md), [decisions and saves](game/REPLAY.md), [AI](game/AI.md), [translations](game/TERMINOLOGY.md), [loading](game/COLD_LOAD.md) and [motion](game/ui/table/MOTION.md).
- Choose [checks by area](game/CHECKS.md#choose-checks) and read the [release guidelines](game/README.md#writing-whats-new).
- [Card library](library/README.md) and [reference index](reference/README.md) supply card data, artwork, rules and rulings for the build. The library also includes [Worlds decklists](library/meta-decks/README.md).

For remote play, follow the [hosting and security guide](game/SECURITY.md). Keep the local launcher and database off the network.

## License

Trace Seven’s original source code is licensed under the [GNU Affero General Public License, version 3 only](LICENSE) (`AGPL-3.0-only`). The [source repository](https://github.com/PenguinToast/trace-seven) contains the code and build scripts. When operating a modified version over a network, offer users its corresponding source as described in section 13.

The code license does not grant rights to Netrunner, names and trademarks, card text, illustrations, recordings, translations, rulings, reference collections or other separately supplied assets. The asset inventory identifies files by hash. It grants no permission to download, redistribute or publicly serve them. See [notices](game/NOTICES.md), [library sources](library/README.md) and [references](reference/README.md) for attribution and separate terms.
