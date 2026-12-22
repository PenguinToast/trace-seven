# Rust backend

The [launcher](../../play) defaults to a Rust listener and Rust save codec
with a Node compatibility worker running the existing TypeScript game.
Use this mode for existing saves, Heist and full card coverage. Both local
Rust modes start without Bun. The independent native engine is opt-in during
migration. The Kubernetes release still launches TypeScript.

See the [performance comparison](PERFORMANCE.md) for measurements of cold
loads, two-seat delivery and persistence. The [engine checks](MANUAL.md)
explain which parts of each decision were compared. Run the
[coverage report](catalog/COVERAGE.md) to see which decks and scenarios
load. The [bot comparison](AI.md) tracks completed games by matchup.

## Local play

Run from the repository root with a current stable Rust toolchain, SQLite
development headers and PostgreSQL. The [game setup](../README.md#start)
covers the assets. Node generates build-time browser data. A built native
binary needs the game files and PostgreSQL at runtime. Start it from
`game/` with `DATABASE_URL` configured or use the local `./postgres run` wrapper.

| Command | Use |
| --- | --- |
| `TRACE7_BACKEND=native ./play` | Optimized Rust server and game engine, no Bun |
| `TRACE7_BACKEND=native-dev ./play` | Incremental Rust development build |
| `./play` or `TRACE7_BACKEND=rust ./play` | Optimized Rust listener and Node worker |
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

* Start with Starter or Boosted. A native match requires an executable
  [definition](cards/src/lib.rs) for every print in both decks. Knowing a title
  in the [catalog](catalog/src/lib.rs) lets players name it, independently
  of whether the native implementation can play it. [Timing](server/src/native/matches/timing.rs)
  handles manual windows, hold, stop policies and automatic passes.
  The [bot](server/src/native/matches/bot.rs) makes decisions from its own
  projection. Its strategy differs from the TypeScript planner. Some
  shortcut plans, paid abilities, timing, prompts, event and animation
  metadata are still incomplete.
* The native server covers local accounts, room play, Skirmish, chat, scoped
  spectating, rematches, undo and consent, logs, replays, match history, player
  cards, puzzle listings and comments, private draft setup, bug reports,
  admin directories and authorized admin spectating and playback.
  The [campaign selector](server/src/native/rooms/campaign.rs)
  supports Second Shift, including journal branches. Guided lessons use
  [server-controlled scripts](server/src/native/matches/lessons.rs).
  [Built-in puzzles](server/src/native/rooms/puzzle.rs) use pinned definitions.
  The server keeps solver progress and checks a demonstration against the
  legal choices in a fresh position. Community attempts pin a published
  edition to the solver. Only nine of the 54 bundled puzzles currently
  admit a complete solution through the native socket checks.
* Registry coverage currently includes 234 of 2,709 prints across all editions,
  including all 75 System Gateway prints. Of 120 Skirmish lists, 24 register.
  The 21 distinct campaign setups and nine guided lesson openings pass the
  comparison against TypeScript. These checks cover the deal. Gameplay,
  public logs, bot strategy and arbitrary interactions need further comparison.
  Heist, most constructed and historical decks, full puzzle authoring,
  external delivery and cross-replica coordination still need work.
  Unsupported actions fail locally. The native process never shells out to Bun.
* [Schema setup](database/src/native.rs) prepares fresh local databases and
  verifies existing migration checksums. The three [native tables](database/native.sql)
  isolate new rooms, matches and steps. On managed databases installation
  and DML grants are separate owner operations. No hosted cutover is implied.
  Keep the signing key, match records, owner metadata and frames in the same
  backup. Native PostgreSQL connections are limited to a local socket or
  loopback without TLS.
* Completed legacy games support read-only final boards, logs, history and
  authorized seat replays. Full-information playback requires both consent and
  the original recorded facts. No completed legacy game is reopened for play.

### Where to change native behavior

| Area | Source | Invariant |
| --- | --- | --- |
| Connection and session lifecycle | [peer](server/src/native/peer.rs), [registry](server/src/native/registry.rs) | Process commands from a socket in order. Authorize each observer delivery anew. |
| Requests and retries | [dispatch](server/src/native/commands.rs), [receipts](server/src/native/receipts.rs) | Commit state and the retry receipt in one transaction. |
| Legal commands and plans | [shared command crate](command/src/lib.rs), [native choices](server/src/native/matches/plan.rs) | Check revision, branch, seat, target and all supplied options before publishing a result. |
| Rules | [controller](live/src/manual.rs), [rules](rules/src/lib.rs), [cards](cards/src/lib.rs) | Interpret the signed action. Advance through automatic windows before saving. |
| Player data | [projection](server/src/native/matches/board.rs), [other perspectives](server/src/native/matches/perspective.rs) | Filter by seat before adding private timing controls or hints. |
| Storage | [timeline](server/src/native/matches/timeline.rs), [checkpoint](live/src/manual/save.rs) | Verify the opening and selected step. Keep the room metadata, signing key and entire branch together. |

For a controller change, run the [differential driver](MANUAL.md#server-boundary).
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
rule implementation. The opening is an independent zlib frame (T7R v1).
Later positions use fast DEFLATE (T7R v2) with the final 32 KiB of the
authenticated opening bytes as a preset dictionary. A direct seek reads the
opening and the selected step in one query, with no intervening decisions.
A branch scan reuses the same dictionary throughout. Keep the original
opening byte-for-byte when copying or pruning. Its signature is part of
every v2 step's authentication. The reader also accepts independent v1
steps. Compression and inflation are bounded to 2 MiB per position.

[Restoration](rules/src/state.rs) rebinds the deterministic stream with the
seed and random counter. Suspended prompts and effect queues are typed
data. [Print IDs](catalog/src/lib.rs) use stable string names on disk and
compact integer indices in memory. The loader verifies an HMAC over the
envelope, match, seed, registration formats, step, length and compressed bytes
before inflation. Protect database access and backups separately.

Older readers ignore unfamiliar optional fields. Add a Serde default for
a new field if older frames can omit it. Gate new mandatory semantics via
the `requires` mask or a new envelope. Bits 0 and 1 require support for
puzzle and mission objectives respectively. Preserve aliases or migrate records
before renaming persisted fields, variants or card identifiers. The browser
protocol continues to use JSON.

From `game/`, run the isolated socket and restart check against the checkout's
private PostgreSQL cluster. The harness uses a temporary schema and strips
Bun and Node from the server's PATH. The client uses Node.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked -p trace7-server --features native
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node rust/nativeTest.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkImport.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkLessons.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkPuzzles.mjs
```

The lesson check covers the authored sequence of choices and separate
campaign path selection through sockets. The puzzle check skips unsupported
definitions, verifies admitted solutions and checks concurrent retries,
rewind, retention and solver counts. Pass `--strict` to require every puzzle.

## Hybrid saves

The paired hybrid writer defaults to T7 v4 CBOR with fast compression.
The [archive](archive/README.md) also reads v3 JSON and v5 Postcard, including
mixed branches. `TRACE7_STORAGE_FORMAT=json|cbor|postcard` selects future
hybrid writes. Changing it cannot convert existing rows. Once any paired
writer saves binary data, use a Rust reader for all replicas and maintenance.
New native matches always use the separate checkpoint format above.

To read binary saves in a standalone Node tool, set `TRACE7_NODE_CODEC`
to the matching [Rust addon](codec/src/lib.rs). The launcher sets this for
its worker automatically. From `game/` on macOS, run the following after
a release build. Use `.so` on Linux.

```sh
env -u DATABASE_URL TRACE7_NODE_CODEC="$PWD/rust/target/release/libtrace7_codec.dylib" npm run check:saves
```

Build `trace7-server` and `trace7-codec` in the same profile and directory
before starting a compatibility server by hand. Restart it whenever the
interface changes. Keep the Rust reader for databases containing binary saves.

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
* The worker uses [Node-API](codec/src/lib.rs) for binary save encoding
  and decoding. The Rust [record](record/src/lib.rs) and [archive](archive/README.md)
  crates handle the digest, delta language, compression and audience masks.
  The worker still runs the TypeScript match, projection, event processing,
  accounts, rooms, puzzles and jobs.
* The former Bun FFI adapters in [engine](engine/src/lib.rs) and other
  crates are retained for reference comparisons. They do not run in the
  Node compatibility worker. The native engine and server work directly
  with typed Rust values. Each game stays with a single implementation.
* The [recovery CLI](live/src/checkpoint.rs) handles ordered legacy branches.
  Each input has a signed little-endian 32-bit revision, parent and byte count
  before each T7 frame. The opening parent is -1. Use `trace7-live` for a
  summary or `trace7-live runner 2` for a projected step. Authorize the
  reader before exposing that data.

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
TRACE7_NODE_CODEC="$PWD/rust/target/release/libtrace7_codec.dylib" TRACE7_BACKEND=rust \
TRACE7_SERVER="$PWD/rust/target/release/trace7-server" ./postgres run \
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

The [earlier calculation library](engine/src/lib.rs) for Bun is separate
from the [native engine](rules/src/lib.rs). The following commands check
the legacy worker's FFI adapters. On Linux replace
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
