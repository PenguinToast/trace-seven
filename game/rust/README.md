# Rust backend

This branch runs a Rust listener and a private Bun application worker. It is an
intermediate migration. Keep Bun and the existing PostgreSQL schema available.
The Kubernetes release still launches the TypeScript server.

See the [performance comparison](PERFORMANCE.md) for standalone engine,
two-seat WebSocket and PostgreSQL timings, including a binary alternative
to compressed JSON. Each measures a different portion of a move.

## Local play

From the repository root run `./play`. Use a current stable Rust toolchain
with Cargo and edition 2024 support, SQLite development headers, Node, Bun
and PostgreSQL. The [game setup](../README.md#start) covers the game assets
and database. On macOS the command line tools provide SQLite. On Debian
install `libsqlite3-dev` and `pkg-config`.

| Command | Use |
| --- | --- |
| `./play` | Build the optimized workspace and start the Rust listener |
| `TRACE7_BACKEND=rust-dev ./play` | Iterate on one crate with quick incremental builds |
| `TRACE7_STORAGE_FORMAT=postcard ./play` | Opt in to Rust Postcard writes and retained replay compaction |
| `TRACE7_BACKEND=typescript ./play` | Run the original listener on a v3-only database |

Existing v3 rows and branches remain readable. The default writer still
uses v3 so a benchmark or development restart won't change a database's
format. After opting in, always run the Rust reader against that database,
including on every replica and for maintenance. Clearing the option only
affects future writes. Standalone TypeScript cannot read Postcard rows.
The browser replay format is unchanged. No migration or backfill runs
at startup.

To check playable saves with the native reader on this Mac, run from
`game/` after building the release workspace. Use `.so` on Linux. The
ordinary `npm run check:saves` uses Node and only handles v3 databases.

```sh
env -u DATABASE_URL TRACE7_NATIVE_ARCHIVE="$PWD/rust/target/release/libtrace7_archive.dylib" \
  ./with-bun ./postgres run bun --no-env-file --no-install server/checkSaves.ts
```

The server locates its libraries beside the executable. Build the whole
workspace before launching it manually. Rebuild and restart after a native
interface change. A lone `cargo run -p trace7-server` can leave an incompatible
engine library in the output directory. Use the same target directory and
profile for all components.

## Where a request runs

* [server](server/src/main.rs) owns TCP, HTTP, upgrades, bounded WebSocket
  queues, admission and shutdown. [network](network/src/lib.rs) checks
  host, proxy, origin and client identity. [assets](assets/src/lib.rs)
  handles local files, immutable bundles, byte ranges and CDN redirects.
  The asset build reads the game's route and opening-script allowlists.
  [Account routing](server/src/http) checks the origin, parses cookies,
  handles anonymous bootstrap and binds credentials to the configured
  origin. The [primary reader](database/src/auth.rs) can check guest claims
  and refresh an identity. Account writes, renewal or an overlapping
  account operation use the ordered application queue.
* [The worker pipe](server/src/bridge.rs) multiplexes ordered commands,
  account requests and database results. Each little-endian header contains
  a 32-bit payload length, 32-bit request or peer ID and one type byte.
  The wire body of a board passes through as bytes. No second port is open.
  The shared [socket queue](../server/socketQueue.ts) preserves per-peer
  ordering across live and archive work. On failure, request receipts
  control retries. The listener never resubmits an unacknowledged move.
* [database](database/src/lib.rs) handles room defaults, push status, puzzle
  listings, community puzzles, drafts, stats and comments. It pages open
  games and unfiltered history from the stored summaries. Text search and
  chapter lookup retain their existing indexes in the worker. The first
  byte of a successful, fully projected read marks a complete socket
  message. The worker removes that internal marker and sends the bytes.
  Comment creation and deletion, draft deletion and [opponent pace](database/src/pace.rs)
  use a single PostgreSQL transaction for authorization, duplicate detection,
  mutation, receipt and notification. A pace change updates the match under
  a row lock and copies unrelated JSON values verbatim. The originating
  worker publishes the new pace before replying. Other replicas receive
  the committed notification. The worker rechecks the socket before commit.
  Unsupported connection options including TLS use the
  existing database path. An oversized read can be retried there. A write
  with an uncertain commit status must go through receipt recovery.
* [formats](formats/src/lib.rs) validates submitted decks and rechecks the
  waiting seat's registration before a deal. Its Serde reader borrows print
  IDs and rejects duplicate counts. [Historical rules](formats/src/history.rs)
  use the saved pool and list IDs, including MWL, Eternal and Reboot.
  Archived designs and pool membership load on demand. The worker checks
  server limits and executable cards and produces localized errors.
  The [comparison](formats/parity.mjs) covers 191 pool and list pairings,
  including 2,399 accepted cases, 1,143 rejected lists and nine invalid
  input shapes. A legal deck can include effects that still run in Bun.
* [engine](engine/src/lib.rs) checks [submitted moves](engine/src/board_move.rs),
  sequences [turns](engine/src/flow.rs), [runs](engine/src/run/mod.rs)
  and [priority](engine/src/priority.rs), and orders pending abilities.
  It computes draws and point thresholds, credit allocation, program and ice
  installs, breaker plans, access costs, damage, prevention, tags and bad
  publicity. [Shared card rules](engine/src/cards/mod.rs) include selection,
  ordering, sabotage, printed modes, hosted credit payouts, trace and psi
  contests. [Basic actions](engine/src/actions) update clicks, payment
  balances, advancement, purge and action counts. The rez path also
  checks additional costs and ice allowances. [Outcome checks](engine/src/outcomes)
  resolve both scores, simultaneous wins, retained servers, run termination
  and progress for 13 story missions. Special scoring modifiers still call
  their card handlers. [Branch rules](engine/src/timeline.rs) check consent,
  puzzle restarts and takebacks. [Appending a move](engine/src/timeline/append.rs)
  advances the revision, free rewind window and puzzle opening together.
  Only events visible to the player can pause an automated opponent.
  [Command rules](engine/src/timeline/command.rs)
  check current revisions, capacity reservations, rematch votes and replay
  sharing. The store locks the affected rows and checks exact proposal IDs
  and parent links. The [AI](../AI.md) searches central server responses,
  funding options and routes through multiple pieces of ice.
  [Entropy](entropy/src/lib.rs) shares the deterministic random stream,
  opening deals and mulligans with the manual interpreter. It implements
  copy handles, shuffling, offer authentication and choice verification.
* [record](record/src/lib.rs) and [archive](archive/README.md) write T7 v3
  or Postcard recordings and read mixed histories. Both envelopes share
  the digest, delta language and audience masks. No rows are rewritten
  at startup. Moving four full seat views across the bridge for
  merging cost more than merging in the worker. The writer takes one merged
  record. [Scorecards](record/src/scores.rs) advance both seats' counters
  from new events. Each branch retains its own immutable counters. The
  existing transaction stores the same JSON at the finish. See
  [saved matches](../REPLAY.md) for interoperability checks.

### Engine boundary

The worker re-enters Rust after each effect that can change legality. It
passes current facts and stable indices into the offer. The Rust functions
never retain pointers to a hand, ability, or option across calls. The
[worker bindings](../engine/native.ts) check array bounds before passing
numeric slices. [The Rust adapter](engine/src/wire.rs) owns the unsafe
conversions. Pure rules accept slices or typed inputs. Keep player-facing
messages and opaque handles outside these calculations.

The recording reader handles older branches and validates the expanded
position before projection. Preserve that check when changing the codec.
Postcard uses typed Serde records, with compact binary fields for the
checksum and offer. The worker delegates binary reads to Rust. The
CBOR writer is available only in the storage experiments.

### Remaining TypeScript

The live Match object, generator continuations, card registry and most printed
effects, projection construction, AI policy, lessons, missions and puzzle
orchestration still run in TypeScript. So do OAuth, credential writes,
room management, most transactions including saved game commits, cluster
notifications and background jobs. The reference server, browser and Node
tests can run without native libraries. The separate Rust interpreter runs
manual windows. It cannot recover arbitrary effect stacks or generate the
complete browser contract, so the HTTP listener does not direct live matches
to it.

## Running without a JavaScript runtime

The [live crate](live/src/lib.rs) has two native entry points. Run the
commands below in `game/rust/`. Both executables work without Bun or Node.
Their input and output can contain private cards. Use only trusted local
drivers and synthetic fixtures.

```sh
cargo build --release --locked -p trace7-live --features manual
printf 'corp 0.0\nrunner 1.1\n' | target/release/trace7-manual built conduit example
target/release/trace7-manual --seat runner --decks example < inputs.txt
target/release/trace7-live < branch.t7
target/release/trace7-live runner 2 < branch.t7
```

* [ManualMatch](live/src/manual.rs) owns the game, pending effects, choices
  and randomness. Use a built-in pairing or `--decks` to read a single
  JSON line containing two registrations in `[corp, runner]` order. Both
  lists must pass the rules for Starter, Boosted, System Gateway, Core,
  Startup, Standard or Open NSG. The two teaching formats require their
  respective published lists on both sides. See [manual parity](MANUAL.md)
  for coverage and known limits of this interpreter.
* Each command supplies a seat and a zero-based `revision.index`. The first
  example keeps the Corp hand and redraws the Runner hand. A failed action
  discards the candidate, including payments. By default the controller
  receives the normalized acting view. With `--seat` it receives one seat's
  view throughout, including the waiting board without the opponent's offer.
  The controller knows the seed and supplies both players' inputs. Keep
  this interface private. The local index carries no network authority.
* [Recovery](live/src/checkpoint.rs) consumes an ordered branch, with a
  signed little-endian 32-bit revision, parent and byte count before each
  original T7 frame. The opening parent is -1. With no arguments the
  command outputs a summary. A seat name selects its authorized projection,
  optionally at an earlier revision. A caller must authorize the viewer
  before invoking this API. Playable checkpoints resolve the physical
  card links, hidden piles, balances, timing and suspended choice owners.
  Resuming the random stream requires binding the seed and both
  registrations to the saved fingerprint.
  Recovering an engine image does not yet resume its suspended callbacks.

To compare a standalone binary against the reference, run the following
from `game/`. The controller launches Rust with an empty environment and
compares the supplied acting-view fields, all menu indices, winner, turn,
win condition and random counter for every deal.

```sh
cargo test --manifest-path rust/Cargo.toml --release --locked -p trace7-live --features manual
./with-bun bun --no-env-file --no-install rust/live/check.mjs 30
./with-bun bun --no-env-file --no-install rust/live/check.mjs 12 standard rust-live-ref-1
```

## Development and parity

Run from `game/`. Each crate builds independently. The dev profile omits
dependency debug info, release builds cache incremental work, and the game
does not build training binaries. Build outputs stay under `rust/target`.

```sh
cd rust
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --release --locked
cd ..
./with-bun bun --no-env-file --no-install rust/parity.mjs --expanded
# Compare against a separate, unmodified checkout with the same fixture set.
./with-bun bun --no-env-file --no-install rust/parity.mjs --expanded --reference /path/to/original/game
TRACE7_SERVER="$PWD/rust/target/release/trace7-server" ./with-bun ./postgres run \
  node --experimental-strip-types --test --test-concurrency=3 --import ./tests/auditGameplay.ts 'tests/server/*.test.ts'
```

[Parity](parity.mjs) runs Hard AI independently in each implementation and
checks a fixed trace in both. It hashes initial boards, move results and
all four perspectives for full games. Manual headless games check the acting
seat. The 500-decision limit measures a prefix for games that reach it.
Use the [area checks](../CHECKS.md#choose-checks) for cards and modes outside
this sample. Server tests launch the selected executable for socket tests.
Tests that call a TypeScript domain function directly still exercise that
function.

The native engine can also be used directly in Bun. On Linux replace
`.dylib` with `.so`. Set these variables only for the worker under test.

```sh
lib=$PWD/rust/target/release
TRACE7_NATIVE_ENGINE="$lib/libtrace7_engine.dylib" \
TRACE7_NATIVE_ENTROPY="$lib/libtrace7_entropy.dylib" \
TRACE7_NATIVE_ARCHIVE="$lib/libtrace7_archive.dylib" \
TRACE7_NATIVE_RECORD="$lib/libtrace7_record.dylib" \
  ./with-bun bun test tests/engine/turnDiscard.test.ts tests/matches/eventTurns.test.ts
./with-bun bun bench/paymentParity.mjs "$lib/libtrace7_engine.dylib"
TRACE7_NATIVE_ENGINE="$lib/libtrace7_engine.dylib" ./with-bun bun rust/formats/parity.mjs
```

### Measuring a change

Build the release workspace. Run the [paired benchmark](benchmark.mjs)
from `game/` with an idle local PostgreSQL server. The default uses the
TypeScript fallback in this checkout. To use the original server, pass
`--reference /path/to/original/game` pointing at a checkout with its own
dependencies and built browser files.

```sh
./with-bun ./postgres run node --experimental-strip-types rust/benchmark.mjs
```

The benchmark alternates the starting order across four pairs. Each
process watches three freshly seeded matches, plays both seats, rewinds
and replays moves with new credentials and finishes the game. It checks
the normalized digest and sample counts before reporting median and p95
milliseconds. Cold numbers cover round one in each process. The overall
numbers include all rounds. Opening measures delivery of both watched
boards after connecting. It excludes browser rendering and asset downloads.

For balanced three-way comparisons against the unmodified server and
both write formats, see [measured results and commands](PERFORMANCE.md).

#### Earlier comparison of `6a8d6c470` with `d0f8d37146`

On Apple silicon with Bun 1.4.4, Rust 1.97.0 and the same local PostgreSQL
instance, four pairs produced the same two-seat digest
(`26f650fdeb8afd48` prefix). Times below are milliseconds from the client
through commit and delivery, except for opening which only watches the
stored game. Each row gives the sample count per implementation.

| Operation | Samples | Original median | Rust + worker median | Original p95 | Rust + worker p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| First watch in each process | 4 | 13.85 | 13.23 | 14.22 | 14.04 |
| All openings | 12 | 2.80 | 3.28 | 14.22 | 14.04 |
| First move | 12 | 2.87 | 2.90 | 13.23 | 15.66 |
| Early move | 960 | 4.70 | 4.36 | 7.12 | 6.56 |
| Late move | 1,440 | 5.22 | 4.70 | 7.92 | 7.99 |
| Undo | 120 | 5.92 | 5.88 | 9.31 | 9.01 |
| Replay after undo | 120 | 5.29 | 5.26 | 7.17 | 8.78 |

Openings varied across runs. Four cold samples and one deterministic
matchup cannot establish a startup or production gain. The strongest
improvement here is median move latency. Late-move p95 was flat and the
tail after undo was slower. For isolated CPU and byte comparisons, see the
[archive benchmark](archive/README.md) and [writer check](record/check.mjs).

A later four-pair check under heavy concurrent load matched the same
two-seat digest. The median for the first watch rose from 172 to 259 ms.
Early and late move medians fell from 23.5 to 15.0 and 22.7 to 16.6 ms.
Their p95 times rose from 174 to 317 and 143 to 327 ms. The machine load
changed during this run and the worker was under development. Repeat on an
idle machine with fixed builds before drawing conclusions about speed.

To isolate worker CPU, a separate run replayed the four full games from
`bench/engineTiming.mjs capture` in the original and hybrid servers. Each
used two Bun processes in A–B–B–A order. Each process warmed up once and
replayed four times. The warmup hashes of all four perspectives agreed
(`605aa5edba8e4fa2` prefix). Median CPU times from `process.cpuUsage()`
over eight samples per implementation include the engine, projections and
`archiveStep` with the fixed build label `bench`. They exclude PostgreSQL,
AI planning and transport.

| Work across four games | Original | Rust + worker |
| --- | ---: | ---: |
| Four deals, initial boards and saves | 6.95 ms | 6.30 ms |
| 681 moves, board updates and saves | 2,145 ms | 1,912 ms |
| All 685 compressed frames | 691,666 bytes | 691,552 bytes |

Update CPU varied from 1,686 to 2,611 ms in the original and from 1,543
to 2,077 ms with Rust. These samples overlap. Both writers in this
earlier comparison used the same JSON format.

With a warm development target, touching `engine/src/flow.rs` rebuilt
only `trace7-engine` in 1.33 s locally. The next unchanged workspace
build took 0.14 s. These exclude browser bundling and process startup.
