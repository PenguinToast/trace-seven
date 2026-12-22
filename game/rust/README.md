# Rust backend

The native server runs HTTP, WebSockets, the game engine and PostgreSQL
transactions in a single Rust process. Use it locally for current-format
matches. During the migration the hybrid worker remains available for games
outside that coverage. The Kubernetes release still launches TypeScript.

See the [performance comparison](PERFORMANCE.md) for measurements of cold
loads, two-seat delivery and persistence. The [engine checks](MANUAL.md)
explain which parts of each decision were compared.

## Local play

Run from the repository root with a current stable Rust toolchain, SQLite
development headers and PostgreSQL. The [game setup](../README.md#start)
covers the assets. Node generates build-time browser data. A built native
binary needs the game files and PostgreSQL at runtime. Start it from
`game/` with `DATABASE_URL` configured or use the local `./postgres run` wrapper.

| Command | Use |
| --- | --- |
| `./play` or `TRACE7_BACKEND=native ./play` | Optimized Rust server and game engine, no Bun |
| `TRACE7_BACKEND=native-dev ./play` | Incremental Rust development build |
| `TRACE7_BACKEND=rust ./play` | Optimized Rust listener with the current Bun application |
| `TRACE7_BACKEND=rust-dev ./play` | Incremental hybrid development build |
| `TRACE7_BACKEND=rust TRACE7_STORAGE_FORMAT=json ./play` | Hybrid writer using v3 compressed JSON |
| `TRACE7_BACKEND=typescript ./play` | Reference listener on a v3-only database |

The launcher selects the Cargo features. For an incremental server build
from `game/rust/`, run `cargo build --locked -p trace7-server --features native`.
A plain workspace build without the feature still produces the hybrid listener
for the worker comparison suite.

## Native server

The [native dispatcher](server/src/native.rs) handles local single-server
play. It rejects public and multi-active startup. [Rooms](server/src/native/rooms.rs)
and [matches](server/src/native/matches.rs) share the socket transaction and
command receipt. The server authenticates a session, locks the current row on
writes and checks a seat-scoped offer before applying a decision. Publication
follows commit. Rewinds reissue offers on a new branch. The two saved
projections keep private hands and menu terms separate from spectators.

* Use Starter, Boosted, System Gateway, Core, Startup, Standard or Open
  decks from the 613-design simulator catalog. [Automatic passes](server/src/native/matches/timing.rs)
  cover empty windows. Manual timing, hold and individual paid-window policies
  survive restarts. The smart policy conservatively pauses for more bluffs and
  paid abilities than TypeScript. Custom payment and program prompts differ. The [bot](server/src/native/matches/bot.rs) makes
  decisions from its own projection. Its strategy differs from the TypeScript
  planner. Some advanced shortcut plans, prompts, unavailable-action details,
  event and animation metadata are still incomplete.
* The native server covers local accounts, room play, Skirmish, chat, scoped
  spectating, rematches, undo and consent, logs, replays, match history, player
  cards, puzzle listings and comments, private draft setup, bug reports and
  admin directories. Historical and Unlimited decks, story and Heist,
  challenge play, solution recording, public puzzle publication, admin
  playback and spectating, external delivery and cross-replica coordination
  still need work.
  Unsupported actions fail locally. The native process never shells out to Bun.
* [Schema setup](database/src/native.rs) prepares fresh local databases and
  verifies existing migration checksums. The three [native tables](database/native.sql)
  isolate new rooms, matches and steps. On managed databases installation
  and DML grants are separate owner operations. No hosted cutover is implied.
  Keep the signing key, match records, owner metadata and frames in the same
  backup. The native PostgreSQL client currently requires a local non-TLS connection.
* Completed legacy games support read-only final boards, logs, history and
  authorized seat replays. Full-information playback requires both consent and
  the original recorded facts. No completed legacy game is reopened for play.

### Where to change native behavior

| Area | Source | Invariant |
| --- | --- | --- |
| Connection and session lifecycle | [peer](server/src/native/peer.rs), [registry](server/src/native/registry.rs) | Process commands from a socket in order. Authorize each observer delivery anew. |
| Requests and retries | [dispatch](server/src/native/commands.rs), [receipts](server/src/native/receipts.rs) | Commit state and the retry receipt in one transaction. |
| Legal commands and plans | [shared command crate](command/src/lib.rs), [native choices](server/src/native/matches/plan.rs) | Check revision, branch, seat, target and all supplied options before publishing a result. |
| Rules | [controller](live/src/manual.rs), [simulator](../bench/rust/src/game.rs) | Interpret the signed action. Advance through automatic windows before saving. |
| Player data | [projection](server/src/native/matches/board.rs), [other perspectives](server/src/native/matches/perspective.rs) | Filter by seat before adding private timing controls or hints. |
| Storage | [timeline](server/src/native/matches/timeline.rs), [checkpoint](live/src/manual/save.rs) | Verify the opening and selected step. Keep the room metadata, signing key and entire branch together. |

For a controller change, run the [differential driver](MANUAL.md#restart-at-every-decision).
For changes to a server operation, use the [socket checks below](#native-checkpoint-format)
and the affected tests under `tests/server`. A test that creates games by calling the
TypeScript match store directly exercises legacy tables. Use a socket client to create
a native game, or use the offline importer to test a supported transfer.

### Existing live games

A normal native startup creates the destination tables and leaves live games
in the original store alone. To move supported local games, take a backup,
stop both servers, then run these commands from `game/` with the native
release binary. Check the preview count before applying. Keep the original
server stopped after a transfer or the two copies can diverge.

```sh
env -u DATABASE_URL ./postgres run rust/target/release/trace7-server --check-active
env -u DATABASE_URL ./postgres run rust/target/release/trace7-server --import-active
```

The [importer](server/src/native/matches/import.rs) takes the exclusive writer lock and rolls back each preview
transaction. Applying writes one verified branch and room atomically per game
and skips IDs already copied. No original room, match or step is changed.
Currently only ordinary two-account rooms with matching formats, manual
windows and an unbranched opening through at most the first discard prompt
are eligible. [Verification](live/src/manual/import.rs) checks every position,
including private draw order, card IDs, the chance stream, pending choices and
their scope. The next native revision supersedes old commands. Unsupported
games remain in the source database and require the hybrid server. No automatic
cross-server synchronization exists.

### Native checkpoint format

[The codec](live/src/manual/save.rs) serializes typed state directly as
named CBOR maps through Serde. The same frame holds immutable seat views and
a decision annotation, so a recording does not depend on executing an older
rule implementation. The opening is an independent zlib frame (T7G v1).
Later positions use fast DEFLATE (T7G v2) with the final 32 KiB of the
authenticated opening bytes as a preset dictionary. A direct seek reads the
opening and the selected step in one query, with no intervening decisions.
A branch scan reuses the same dictionary throughout. Keep the original
opening byte-for-byte when copying or pruning. Its signature is part of
every v2 step's authentication. The reader also accepts independent v1
steps. Compression and inflation are bounded to 2 MiB per position.

The RNG resumes from the original seed and recorded
counter. [Continuations](../bench/rust/src/reactions/callbacks.rs) use a
closed set of names. The loader verifies an HMAC over the format, match,
seed, registration formats, step, length and compressed bytes before inflation.
The MAC provides integrity. Protect database access and backups separately.

New optional fields need a default when an older frame lacks them. Older
readers skip unfamiliar fields. Use a required feature bit or a new version
when skipping a field would change the rules. Renaming fields or callback
names requires aliases or an explicit migration. Changed numeric print
ordering fails closed and needs a registry migration. The browser protocol
continues to use JSON.

From `game/`, run the isolated socket and restart check against the checkout's
private PostgreSQL cluster. The harness uses a temporary schema and strips
Bun and Node from the server's PATH. The client uses Node.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked -p trace7-server --features native
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node rust/nativeTest.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkImport.mjs
```

## Hybrid saves

The paired hybrid writer defaults to T7 v4 CBOR with fast compression.
The [archive](archive/README.md) also reads v3 JSON and v5 Postcard, including
mixed branches. `TRACE7_STORAGE_FORMAT=json|cbor|postcard` selects future
hybrid writes. Changing it cannot convert existing rows. Once any paired
writer saves binary data, use a Rust reader for all replicas and maintenance.
New native matches always use the separate checkpoint format above.

To check playable saves with the native reader on this Mac, run from
`game/` after building the release workspace. Use `.so` on Linux. The
ordinary `npm run check:saves` uses Node and only handles v3 databases.

```sh
env -u DATABASE_URL TRACE7_NATIVE_ARCHIVE="$PWD/rust/target/release/libtrace7_archive.dylib" \
  ./with-bun ./postgres run bun --no-env-file --no-install server/checkSaves.ts
```

The hybrid server locates its libraries beside the executable. Build the whole
workspace before launching it manually. Rebuild and restart after a native
interface change. A lone `cargo run -p trace7-server` can leave an incompatible
engine library in the output directory. Use the same target directory and
profile for all components.

## Where a hybrid request runs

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
* [record](record/src/lib.rs) and [archive](archive/README.md) write T7 JSON,
  CBOR or Postcard recordings and read mixed histories. All three share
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
checksum and offer. The worker delegates binary reads to Rust. CBOR maps preserve named fields across compatible upgrades.

### Remaining TypeScript

In the hybrid configuration the Bun worker still owns Match, continuations,
projection, orchestration, live account and room services, cluster events and
jobs. Its rules ports and recording library are independently usable. The
native server selects the in-process interpreter at startup. It does not
mix controllers within a live game.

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
cargo test --workspace --locked --features trace7-server/native-push
cargo clippy --workspace --all-targets --locked --features trace7-server/native-push -- -D warnings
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
