# Rust backend

The [launcher](../../play) defaults to the native Rust server and rules
engine. The browser build uses Node. Neither Node nor Bun is required by
the running Rust server. The hybrid server remains available for
comparison and for saves and card interactions still awaiting migration.
The Kubernetes release still launches TypeScript.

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
| `./play` or `TRACE7_BACKEND=native ./play` | Optimized Rust server and game engine, no Bun |
| `TRACE7_BACKEND=native-dev ./play` | Incremental Rust development build |
| `TRACE7_BACKEND=rust ./play` | Optimized Rust listener and Node worker |
| `TRACE7_BACKEND=rust-dev ./play` | Incremental hybrid development build |
| `TRACE7_BACKEND=rust TRACE7_STORAGE_FORMAT=json ./play` | Hybrid writer using v3 compressed JSON |
| `TRACE7_BACKEND=typescript ./play` | Reference listener on a v3-only database |

From `game/rust/`, run `cargo build --locked -p trace7-server` for an
incremental native build. This includes notification support. For a
hybrid-only binary and the matching worker codec, use
`cargo build --locked --no-default-features -p trace7-server -p trace7-codec`.
The launcher sets the runtime selector as well.

## Native server

The [native dispatcher](server/src/native.rs) supports local play with one
process or multiple replicas. Public startup remains disabled. [Rooms](server/src/native/rooms.rs)
and [matches](server/src/native/matches.rs) share the socket transaction and
command receipt. The server authenticates a session, locks the current row on
writes and checks a seat-scoped offer before applying a decision. Publication
follows commit. Rewinds reissue offers on a new branch. Seat projections come
from the authenticated position. Spectator views apply the current viewing
grant to those projections. Signed choices are issued only for live play.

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
  cards, puzzle listings, comments, recording and publication, bug reports,
  admin directories and authorized admin spectating and playback.
  The [campaign selector](server/src/native/rooms/campaign.rs)
  supports Second Shift, including journal branches. Guided lessons use
  [server-controlled scripts](server/src/native/matches/lessons.rs).
  [Built-in puzzles](server/src/native/rooms/puzzle.rs) use pinned definitions.
  The server keeps solver progress and checks a demonstration against the
  legal choices in a fresh position. Community attempts pin a published
  edition to the solver. [The socket comparison](checkPuzzles.mjs)
  reports each of the 54 bundled puzzles separately. It checks openings,
  demonstrations, player moves, scorecards, replay and undo. Pass
  `--strict` to fail on unsupported starting positions too.
* The [puzzle editor](server/src/native/matches/puzzles/solution/author.rs)
  replays the supplied line from a fresh setup. It binds choices to the
  displayed position and verifies recorded moves against the current menu.
  The publication check repeats verification on the locked draft and
  checks all lines before rotating an edition. The editor and demonstration
  player resolve [grouped decisions](server/src/native/matches/puzzles/solution/bundle.rs)
  against the original menu. A selected copy uses a zone, one-based slot
  and the visible print. The author’s transient keys never enter a published
  line. The [Archives planner](server/src/native/matches/plan/archives.rs)
  verifies a signed private menu, including the exact replacement tool and
  price. Every pick resolves through normal access windows. The rest of
  the plan expires when an interruption needs a new decision.
  Run `./postgres run node --experimental-strip-types rust/checkAuthor.mjs --debug`
  from `game/` to check the private editor and publication grants.
* The registry defines 2,494 of 2,709 prints across all editions, including
  all 187 identities, every agenda and program, and all 75 System Gateway prints.
  Of 120 Skirmish lists, 74 register and all 1,218 compatible pairings
  open. The 21 distinct story setups and nine lesson openings match
  TypeScript. The signed WebSocket suite admits and solves 40 of the 54
  published puzzles. The remaining lists and puzzles need additional cards.
  Registration, opening comparisons and complete gameplay are distinct
  checks. See [parity coverage](MANUAL.md) for what each exercises.
* The [Heist dealer](heist/src) owns edition 23 routes, opponents, kits,
  equipment and placements. The comparison covers 570 routes through HQ
  (2,280 briefings), including private Corp deals and pinned starting cards.
  They also compare scouting reports, responses and trial offers.
  [Opening comparisons](heist/openings.mjs) run the real engines through
  mulligans on a separate set of 384 deals, with both seats compared.
  The combined parity check requires all 384 deals to open and compares
  1,728 seat views.
  The [socket check](checkHeist.mjs) exercises setup and recovery on a
  private database. The server validates a continuation against the
  latest signed position. Further deals can still require missing prints.
* Two local Rust processes can share a PostgreSQL database. They coordinate
  room membership, table revisions, retries, reconnects and revocations.
  The [replica check](checkReplicas.mjs) exercises races over real sockets,
  including replay link rotation and revocation on another process.
  Public hosting remains gated.
  Unsupported actions fail locally. The native process never shells out to Bun.
* [Schema setup](database/src/native.rs) prepares fresh local databases and
  verifies existing migration checksums. The three [native tables](database/native.sql)
  isolate new rooms, matches and steps. On managed databases installation
  and DML grants are separate owner operations. Build the [owner command](database/src/bin/trace7-init.rs)
  with `cargo build --locked --release -p trace7-database --bin trace7-init`
  from this directory. It requires an owner `DATABASE_URL` and the name of
  an existing, unprivileged login in `GAME_RUNTIME_ROLE`. It targets the
  public schema, verifies the original 25 migrations, installs missing
  migrations and records the native schema as version 26. The game process
  uses its own runtime credentials. Never provide owner credentials to it.
  Keep the signing key, match records, owner metadata and frames in the same
  backup. Standalone games and offline tools require a local socket or
  loopback. The [managed endpoint](database/src/config/endpoint.rs) also
  accepts a private service for the owner and public runtime. It checks
  every address before connecting and pins the resolved addresses. This
  transport requires a trusted private network. TLS is unsupported and
  a request for it fails closed.
* The [retention worker](server/src/native/matches/retention.rs) closes
  expired rewind windows, preserves eligible results and removes recordings
  that reach their deadlines. The [admission checks](server/src/native/matches/quota.rs)
  apply hosted limits under both owners’ locks. Local games have no hosted
  quota. A hosted decision leaves space for consent and another move when
  reopening a completed game. Concession remains available at the limit.
* The [release ledger](server/src/native/releases.rs) assigns each published
  change to a build once. Local preview does not claim changes. The
  [mail service](server/src/native/account/mail.rs) can use Resend or SES
  for verification. Report delivery requires Resend and a fixed support
  address. Hosted HTTPS requests to fixed providers support a CONNECT
  proxy. The test capture URL is restricted to local development.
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
| Storage | [timeline](server/src/native/matches/timeline.rs), [checkpoint](live/src/manual/save.rs) | Verify each link from a full position to the selected step. Keep the signing key, room metadata and ancestry together. |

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

[The timeline](server/src/native/matches/timeline/storage.rs) records the
authoritative game, timing settings, timestamp, actor, command and its
arguments. The [resolution journal](rules/src/activity.rs) records effects
as they happen. Each entry has a sequence number, its parent when present,
and a distinct invocation of a rule or physical card. The [task stack](rules/src/activity/stack.rs)
keeps that context across interruptions and saved prompts. A source can
trash itself and still cause a draw. The mandatory draw has a separate
rule origin even if both draws happen during the same command.

Normal deals record actual draws. Puzzle placement creates no draw events.
Hosted payments and payouts identify their funding card and balance at
the debit, even if a reaction refills or trashes it. The journal preserves
separate effects that cancel within a decision. It includes runs, accesses,
plays, installs, trash, counter changes, scores, tags, bad publicity,
damage and subroutine resolutions. Rez and derez each have their own event
even if both happen in one decision. Access events keep the position, origin
and audience at resolution. Steals retain the actual zone independently of
the attacked server. A score-area exchange cannot become a forfeit.
Damage losses are recorded in sampled order.
The original grip handles are visible only to the Runner and in an authorized
full replay. Break events keep selected indices and the number of live subroutines before reactions. For an authorized
finished game, [scorecards](server/src/native/matches/timeline/storage/totals.rs)
fold these events, basic actions and each step’s run history over the
authenticated branch. Changing branches invalidates the previous request.

[Seat boards](server/src/native/matches/board.rs), spectator views, action
captions, logs, receipts and replays are derived on demand. Resolve
references against the authenticated parent while the targets are still
present. Apply [visibility](server/src/native/matches/events.rs) at the
historical step. Learning a card later cannot unmask an earlier access.
Frames omit rendered boards, per-seat card lists, captions, menus and signed
choice keys. Rebuildable seek data includes log and event counts per seat
and the local references needed to continue a pending play across a
checkpoint. Only a seat that saw a play can link back to its caption.
The private journal identifiers stay inside the authenticated history.

[Serde](live/src/manual/save.rs) encodes typed state as named CBOR maps.
[The frame codec](live/src/manual/save/step.rs) stores the opening as a
full zlib checkpoint. Each [binary patch](live/src/manual/save/patch.rs)
copies ranges from its actual parent and inserts changed bytes. Small
patches stay uncompressed. Larger patches use raw DEFLATE when it saves
space. The writer checkpoints again after at most 16 consecutive patches
or sooner for large replacements. Count physical links along the branch.
Revision numbers can skip after a rewind, vote or settings change.

The T7R tags 3 and 4 distinguish full positions and patches. Both include
the decoded length, an HMAC and the logical parent, even at a checkpoint.
The HMAC binds the match, seed, formats, step, type, length and body.
A patch also authenticates the exact parent signature. The decoder checks
these before expansion and enforces 2 MiB limits on the body, decompressed
patch and resulting position. A seek fetches the chain in one bounded SQL
query. A cold seek decodes the requested game and its immediate parent.
At a checkpoint, fetch the parent and its bounded patch chain too.
Log pages authenticate the branch and materialize the opening, requested
boards and immediate context. The [playback stream](server/src/native/matches/playback/stream.rs)
reuses the previous game and its projections while making a v3 replay. It enforces the
32 MiB expanded size limit during traversal.
Discarded experimental Rust formats have no reader. Start new native
games when switching from a build that wrote those tables.

[Restoration](rules/src/state.rs) binds physical handles and the random
stream to the original seed and counter. A live resume validates the
suspended instructions and generates a new menu. Playback reads state
without executing the old decisions or generating moves. [Print
IDs](catalog/src/lib.rs) use stable names on disk and small integers in
memory. Treat changes to visibility as format changes when they would
reinterpret a recorded disclosure.

Readers ignore unfamiliar optional fields. Give a new optional field
a Serde default if it may be absent. Require a capability bit or a new
envelope for mandatory semantics. Bits 0 and 1 mark puzzle and mission
objectives. Bit 2 protects an interrupted order of triggered abilities.
Bit 3 protects an answer waiting for the other player to pass priority.
The browser continues to use JSON. Protect database access and backups
separately from frame authentication.

From `game/`, run the isolated socket and restart check against the checkout's
private PostgreSQL cluster. The harness uses a temporary schema and strips
Bun and Node from the server's PATH. The client uses Node.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked -p trace7-server --features native
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node rust/nativeTest.mjs
node --experimental-strip-types rust/heist/check.mjs
node --experimental-strip-types rust/heist/openings.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkReplicas.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkTimeline.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkImport.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkLessons.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkPuzzles.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkAuthor.mjs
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
