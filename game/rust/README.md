# Rust backend

The [launcher](../../play) starts the Rust server, engine and AI in one
process. Node builds the browser, runs build-time ruling tests and drives
synthetic native sessions.

See the [performance comparison](PERFORMANCE.md) for measurements of cold
loads, two-seat delivery and persistence. The [engine checks](MANUAL.md)
explain which parts of each decision were compared. Run the
[coverage report](catalog/COVERAGE.md) to see which decks and scenarios
load. The [bot comparison](AI.md) tracks completed games by matchup.
The [development checks](#development-and-parity) cover the native crates
and the browser’s handling of native decisions.
[Decision ownership](DECISIONS.md) traces the path from a legal move to a
signed offer, a policy input or a recorded command. The
[card behavior review](CARD-REVIEW.md) follows individual effects through
payments, interrupts, restore and the AI, including remaining exceptions.
The [sampling guide](sampling/README.md) covers in-memory self-play,
seat-limited training features and reproducible throughput measurements.

## Local play

Run from the repository root with a current stable Rust toolchain, SQLite
development headers and PostgreSQL. Run `./assets sync` from the root
before using Cargo directly. Catalog builds need the [pinned card data](../ASSETS.md).
Cargo builds the server without Node. A built native
binary needs the game files and PostgreSQL at runtime. Start it from
`game/` with `DATABASE_URL` configured or use the local `./postgres run` wrapper.

The browser build checks the [trusted allowlist](assets/browser.json)
against the source for the inline opening script and style, routes, locales
and Heist art. To check it separately, run
`node --experimental-strip-types rust/asset-config.ts --check` from `game/`.
After an intentional change, rerun with `--write` and review the diff.
The CSP hashes come directly from [openingShell.ts](../openingShell.ts).

| Command | Use |
| --- | --- |
| `./play` or `TRACE7_BACKEND=native ./play` | Optimized Rust server and game engine |
| `TRACE7_BACKEND=native-dev ./play` | Incremental Rust development build |

From `game/rust/`, run `cargo build --locked -p trace7-server` for an
incremental build with notification support. The production image enables
metrics as well. Dependencies and the game compile separately. The standard
development profile omits debug information for third-party dependencies.

## Rust builds across worktrees

The [mise configuration](../../mise.toml) pins Rust and Kache. Start a shell
in the checkout and run `./play` at the root or use Cargo directly in
`game/rust/`. Check reuse with `kache stats`.
If a session predates the setup, check `rustc -V` and `echo "$RUSTC_WRAPPER"`.
Open a fresh shell in the worktree if the version or wrapper is stale.

On the Mac laptop, zsh loads a reviewed copy of [the Codex worktree
hook](codex-mise.zsh) from `~/.config/trace7/codex-mise.zsh` before mise
activation. It checks Git registration under `~/.codex/worktrees/*/netrunner`
and compares `mise.toml`, [mise.lock](../../mise.lock) and [kache.toml](kache.toml)
with the trusted, committed files on `main` in `~/workspace/personal/netrunner`.
Matching worktrees get file-specific trust in a separate mise state directory.
Editing `mise.toml` invalidates the hash. Review any differences before
granting trust. Keep the installed hook outside the worktree so a branch
cannot change the code making that decision.

For manual setup with mise activated, review the files first, then run
these commands from the repository root.

```sh
mise trust mise.toml
mise install --locked
kache doctor --probe
```

Keep `game/rust/target` private to each worktree. The [local cache](kache.toml)
shares compiled outputs and coordinates matching builds. Kache can seed
private incremental state for later edits. Build scripts run locally so
generated card data comes from the current checkout. On macOS the store
lives in the user's temporary directory so sandboxed agents can share it.
The OS can reclaim it. The 4 GiB budget applies to the store only. Kache
can evict cache entries below 18 GiB free. The configuration disables
cleanup of Cargo's shared incremental directory, including when a developer
alternates between wrapped and ordinary Cargo builds.

Release CI pins the same compiler and verifies the Linux Kache download
against the lockfile. Its [builder cache](../deploy/README.md) shares a
locked volume with the existing Cargo target. CI sends incremental units
straight to rustc with their original Cargo arguments. Other units use
a local Kache store with a 512 MiB target. Below 16.5 GiB free, every
unit goes straight to rustc.

### Disposable experiments

Use the regular worktree target for repeated builds and `./play`. For a
one-off experiment on macOS or Linux, run the foreground command with
[scratch.py](../bench/scratch.py). Set `RESULTS_PARENT` to an existing,
durable directory outside the checkout, such as this task's artifact folder.
From `game/rust`, for example, compare identical policies on one deal.

```sh
python3 -B ../bench/scratch.py "${RESULTS_PARENT:?}" sh -ec '
  git rev-parse HEAD > "$TRACE7_RESULTS/revision.txt"
  python3 -B ai/paired/run.py ai --seed smoke --corp adv-hb --runner adv-anarch \
    --output "$TRACE7_RESULTS/deals.jsonl" > "$TRACE7_RESULTS/summary.txt"
'
```

Each invocation prints two new paths. Write reports directly to
`$TRACE7_RESULTS`. Keep the baseline and candidate revisions, any local
changes needed to reproduce the run, settings, seeds, outcomes and failures.
Check that the reports are readable and complete. If a tool mixes results
with progress logs, extract the results before the command exits. Keep the
only copy of any unverified output outside scratch.

Use `$TRACE7_SCRATCH` for temporary sources, binaries and verbose logs.
The paired driver always builds in its own temporary target. For other
one-off Cargo builds, put `--cargo` before `"$RESULTS_PARENT"` to direct
Cargo output and intermediates into scratch and disable incremental builds
for that command. Without that option Cargo keeps its usual target. Both
modes preserve the configured compiler wrapper, cache location and `TMPDIR`.

The helper removes only its new scratch directory when the command exits,
including on failure. It leaves scratch and reports an error if workers
remain in the command's process group. Detached workers and other sessions
can escape that check. Never share scratch, detach jobs, start `./play` or
put reusable baselines, checkpoints, saves or registered worktrees there.
If interrupted before cleanup, verify that all consumers have finished and
remove only the recorded disposable directory. On other platforms, create
unique directories and apply the same ownership and retention rules manually.

## Building a native image

From the repository root with the media inputs available, use BuildKit to
select the Rust target in the [shared Dockerfile](../deploy/Dockerfile).

```sh
docker buildx build --load -f game/deploy/Dockerfile --target native-runtime \
  -t trace7-native:local .
```

The default `runtime` target uses Rust. Node builds the browser, checks
the allowlist and runs the [ruling assertions](../rulingChecks.mjs) used
by the card inspector. The [release checks](../deploy/README.md) run
the Rust rules, AI, server, database and recovery suites in `native-tests`.
The `browser-tests` target exercises the generated site and packed media.
A separate `native-client` image contains the [external Node probe](../deploy/check-native.mjs).

The final image runs `/usr/local/bin/trace7-server` as UID 1000 with native
push and metrics support. It omits the JavaScript toolchain, npm dependencies
and server sources. `GAME_COMMIT_SHA` stamps the browser manifest and
`GAME_RELEASE_NUMBER` identifies the release. Omit them for a local image.

The image expects PostgreSQL via `DATABASE_URL` and the existing media
service via the read-only redirect index (`TRACE7_MEDIA_MODE=r2`).
It listens on loopback, so any local proxy must share its network
namespace. For a managed database, use the separate `trace7-init`
command in the image with owner credentials as described below. Start
the game with a separate unprivileged login. Building the target performs
no database initialization, publication or deployment.

BuildKit retains Cargo downloads and incremental artifacts between builds.
The release compiler defaults to four jobs alongside the browser build.
The test compiler uses two jobs. After compilation, unit and recovery
tests run alongside the private PostgreSQL suite.
Set `--build-arg CARGO_BUILD_JOBS=N` to adjust parallelism. From `game/`,
`node --experimental-strip-types deploy/check-packaging.mjs` checks the
source paths for browser builds, the external client and Rust targets,
including embedded SQL and catalog data.

## Native server

The [native dispatcher](server/src/native.rs) supports local and hosted play with one
process or multiple replicas. [Rooms](server/src/native/rooms.rs)
and [matches](server/src/native/matches.rs) share the socket transaction and
command receipt. The server authenticates a session, locks the current row on
writes and checks a seat-scoped offer before applying a decision. Publication
follows commit. The acting socket delivers its queued board before the
success receipt releases the controls. On a stale move or rewind, the server
refreshes the watched seat through the authorized watch path and rejects
the request without replaying it. Rewinds reissue offers on a new branch.
Seat projections come from the authenticated position. Spectator views
apply the current viewing grant to those projections. Signed choices are
issued only for live play.

Each [game connection](server/src/native/pool.rs) serves one operation.
Idle tables and sockets hold no lease. A replica uses eight game connections
and a separate pool of four account connections. Before acquiring a lease,
[writers](server/src/native/admission.rs) wait in order by authenticated
owner, then by table when the server has verified that relationship.
Opponent timers join the same table queue. A request cannot reserve an
arbitrary table by supplying its ID. Admission is local to a process.
PostgreSQL still protects receipts and revisions across replicas.

[Archive reads](server/src/native/archive.rs) share at most two of the
game connections. While folding a long branch, yield between frames when
a time slice expires. Release a runtime worker for final compression.
A separate two-permit budget limits opponent planning, and the planner
relinquishes its lease before thinking. These limits keep a single hot
table or a replay burst from occupying every connection. Unrelated games
can still queue when independent writers saturate the pool.

The [delivery envelope](server/src/native/matches/delivery.rs) pairs each
seat snapshot with its authenticated destination. The socket checks the
owner and account status before opening it. Replicas receive routing
metadata only. Subscription updates have to prove current access again.

The [room directory](server/src/native/rooms/directory.rs) subscribes a
socket to changes in online status for the seats it can see. A reconnect
in a private room can therefore refresh the other player without making
every unrelated socket reread its lobby. Inspections also watch for
presence changes. The replica hint only schedules work. The directory
rechecks visibility and presence before sending an update. When a replica
disappears, the remaining listeners refresh the whole directory.

Each replica tracks [viewer presence](server/src/native/audience.rs) by
account and connection. Tabs following the same game, invitation or public
alias count once across replicas. Only seats receive watcher names in the
directory or on the board. Spectator chat permissions are checked separately
for the waiting room, live game and each rematch.

The [presence tests](server/src/native/audience/tests/presence.rs) read
directory snapshots in order. Replicas can combine rapid roster changes
into one snapshot, so tests wait for each expected count before changing
the roster again. They check individual seat and viewer events separately,
including changes made while a replica is delayed.

* A native match requires an executable
  [definition](cards/src/lib.rs) for every print in both decks. Knowing a title
  in the [catalog](catalog/src/lib.rs) lets players name it, independently
  of whether the native implementation can play it. [Timing](server/src/native/matches/timing.rs)
  handles manual windows, hold, stop policies and automatic passes.
  The [bot](server/src/native/matches/bot.rs) makes decisions from its own
  [seat observation](rules/src/observation.rs). [Policy memory](ai/src/lib.rs)
  belongs to the active branch and commits with the chosen move. The bot
  plans outside the database lock. An intervening move invalidates that plan.
  Some decisions still differ from the TypeScript planner. Parity checks cover selected interactions, prompts,
  replay data and event order. They cannot establish equivalence for every
  combination of paid abilities, reactions and animation cues.
* The native server covers local accounts, room play, Skirmish, chat, scoped
  spectating, rematches, undo and consent, logs, replays, match history, player
  cards, puzzle listings, comments, recording and publication, bug reports,
  admin directories and authorized admin spectating and playback.
  The [campaign selector](server/src/native/rooms/campaign.rs)
  supports Second Shift, including journal branches. Early story archives
  can recover branch choices from their recorded decks. Guided lessons use
  [server-controlled scripts](server/src/native/matches/lessons.rs). A
  saved guide must still match its course, seed and chapter. Only the
  learner in lesson mode can receive the teaching view of the other hand.
  In Skirmish the player can inspect the fixed opponent list at any
  difficulty. Only a fixed Hard practice bot sees the player's list.
  [Solo integration tests](server/src/native/matches/transcript/tests/transactions/history/recording/shortcuts/solo)
  exercise the actual server commands on isolated PostgreSQL schemas,
  including the move queue, pace changes, rewinds and cross-replica delivery.
  [Built-in puzzles](server/src/native/rooms/puzzle.rs) use pinned definitions.
  The server keeps solver progress and checks a demonstration against the
  legal choices in a fresh position. Community attempts pin a published
  edition to the solver. [The socket comparison](checkPuzzles.mjs)
  reports each of the 54 bundled puzzles separately. It checks openings,
  demonstrations, player moves, scorecards, replay and undo. For choices
  with a private mode, the offline native editor replays the authored
  prefix. Only a matching ordered public menu can bind a recording value
  to a live button. Every published
  puzzle must open and complete. The [native catalog CLI](server/src/native/puzzles/catalog.rs)
  accepts `trace7-server puzzle check [file.json]`, `puzzle export id` and
  `puzzle import file.json`. Only import and export require a database.
  See [puzzle authoring](../PUZZLES.md) for local commands.
* The [puzzle editor](server/src/native/matches/puzzles/solution/author.rs)
  replays the supplied line from a fresh setup. It binds each button to
  the game state, acting seat and terms of one legal offer. The
  [recorder](server/src/native/matches/puzzles/solution/menu/record.rs)
  converts that offer and the submitted plan to a portable command. The
  script reader must resolve it to the same choice. Reordering buttons
  or translating a caption leaves the command unchanged.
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
* The registry defines all 2,709 prints, including 187 identities. All 120
  Skirmish lists register and all 3,357 compatible pairings open. The 21
  distinct story setups and nine lesson openings check the authored inventory.
  [The coverage check](coverage.mjs) fails on a missing print, unrecognized
  format, invalid list or failed opening when run with `--require-all`.
  [Gameplay comparisons](MANUAL.md) exercise both seats after decisions.
* The [Heist dealer](heist/src) owns edition 23 routes, opponents, kits,
  equipment and placements. The comparison covers 570 routes through HQ
  (2,280 briefings), including private Corp deals and pinned starting cards.
  They also compare scouting reports, responses and trial offers.
  [Opening comparisons](heist/openings.mjs) run the native engine through
  mulligans on 384 deals, with placement and privacy checks on both seats.
  The combined parity check requires all 384 deals to open and compares
  1,728 seat views.
  The [socket check](checkHeist.mjs) exercises setup and recovery on a
  private database. The server validates a continuation against the
  latest signed position. [Database tests](server/src/native/matches/heist/tests.rs)
  follow the same deal over four raids, including rewinds, trial rewards,
  missed deadlines and retired recordings. A game in progress resumes under
  current rules. If an authenticated pending decision can no longer be
  resolved, only the owner can view the paused raid and concede. The server
  still rejects damaged frames and invalid signatures.
* Two local Rust processes can share a PostgreSQL database. They coordinate
  room membership, table revisions, retries, reconnects and revocations.
  The [replica check](checkReplicas.mjs) exercises races over real sockets,
  including replay link rotation and revocation on another process.
  The [hosted check](checkHosted.mjs) creates a private PostgreSQL cluster
  and tests repeat initialization, old ledger refusal, restricted grants,
  rollback refusal, proxy admission, signup and session revocation. It
  dumps a live guest game and checks the original signed choice on a restore.
  The [release workflow](../../.github/workflows/production.yml) checks
  a fresh native installation, ledger and restricted grants. An [external client](../deploy/check-native.mjs) resumes
  guest games across two replicas of the built Rust image in both directions
  before publication.
* The `native-metrics` feature adds [OpenTelemetry](server/src/native/metrics.rs).
  Configure the full OTLP/HTTP endpoints independently with
  `OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` and `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`.
  Cumulative metrics use protobuf. Sampled traces use JSON, bounded queues
  and a restricted set of operation names. Gameplay counts are published
  only after the command succeeds. A canceled HTTP request closes in-flight
  timing spans at disconnection. A later account commit cannot change the
  reported duration. Slow commits can trigger a bounded read-only query
  for wait categories. The probe never inspects statement text. Release
  builds retain first-party line tables. [Server diagnostics](server/src/diagnostic.rs)
  bound the stack and rate of reports, strip addresses and build paths,
  and exclude panic payloads and arbitrary database error strings. See [monitoring](../monitoring/README.md)
  for collector and dashboard configuration.
* [Schema setup](database/src/native.rs) prepares fresh local databases and
  validates existing native stores. The [schema](database/sql/baseline.sql)
  includes native rooms, matches, steps, authenticated archives and views.
  Build the [owner command](database/src/bin/trace7-init.rs) with
  `cargo build --locked --release -p trace7-database --bin trace7-init`
  from this directory. It takes the owner `DATABASE_URL` and the name of
  an existing unprivileged login in `GAME_RUNTIME_ROLE`. The owner checks
  the public schema, [published ledger](database/sql/ledger.tsv) and grants
  in one transaction. Schema 29 is the baseline. [Schema 30](database/sql/native_summary.sql)
  adds directory summaries on every match write and fills older rows after
  releasing the schema lock. Runtime credentials allow reads, guest claims,
  Heist abandonment and replay grants. Only the owner can replace a signed payload.
  Never supply the owner's credentials to the game.
  Keep the signing key, match records, owner metadata and frames in the same
  backup. Standalone games and offline tools require a local socket or
  loopback. The [managed endpoint](database/src/config/endpoint.rs) also
  accepts a private service for the owner and public runtime. It checks
  every address before connecting and pins the resolved addresses. This
  transport requires a trusted private network. TLS is unsupported and
  a request for it fails closed.
* The [retention worker](server/src/native/matches/retention.rs) closes
  expired rewind windows after authenticating the completed branch. It
  retains the result and removes the recording at its separate deadline.
  [Waiting rooms](server/src/native/rooms/activity.rs) expire after a day
  without seat activity. A deal transfers that clock to the match, and a
  rematch starts a new waiting period. A sweep skips locked rooms and
  grants undated rooms one grace period. A committed deletion refreshes
  previews and waiting chat on every replica.
  [Transient cleanup](server/src/native/receipts/cleanup.rs) retires
  expired records in bounded batches. Signed start guards have their own
  deadlines so eviction of a retry receipt cannot create a second game.
  The [admission checks](server/src/native/matches/quota.rs)
  apply hosted limits under both owners’ locks. Local games have no hosted
  quota. A hosted decision leaves space for consent and another move when
  reopening a completed game. Concession remains available at the limit.
* [Account tests](server/src/native/account/tests) use the HTTP listener's
  cookie policy, a local verification mailbox and signed test proofs. The
  PostgreSQL tests open real socket sessions on isolated replicas to check
  recovery, concurrent saves, expiry and guest claims. Membership checks
  apply to pushed boards as well as requests. When an administrator follows
  a game, each replica checks the roles of its observers before publishing
  the board. If the check fails twice, affected sockets reconnect.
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
| Player data | [visibility](rules/src/visibility.rs), [browser protocol](view/src/view/mod.rs), [signed offers](server/src/native/matches/board.rs), [other perspectives](server/src/native/matches/perspective.rs) | Filter by seat before adding private timing controls or hints. |
| Storage | [timeline](server/src/native/matches/timeline.rs), [checkpoint](live/src/manual/save.rs) | Verify each link from a full position to the selected step. Keep the signing key, room metadata and ancestry together. |

For a controller change, run the [differential driver](MANUAL.md#server-boundary).
For server operations, run the affected Rust tests and [socket checks](#native-checkpoint-format).
The [client harness](../tests/server/testServer.ts) starts the release
`trace7-server` from the Cargo target directory or uses the binary specified
by `TRACE7_SERVER`. [Exercise installation and recovery](checkHosted.mjs) on
a disposable database after changing schema adoption or managed grants.

### Checking native saves

Before switching releases, check whether the candidate binary can resume
current decisions and every point players may still rewind to. Use the
candidate `GAME_RELEASE_NUMBER` and the same database and signing key as
the server. For the local cluster, run the following command from `game/`.

```sh
env -u DATABASE_URL ./postgres run rust/target/release/trace7-server --check-saves
```

The [checker](server/src/native/matches/timeline/storage/preflight.rs)
takes a read-only snapshot of each selected branch. It authenticates the
chain and loads playable decisions with current rules, including outstanding
payments. It skips permanently closed matches and discarded branches. It
never runs a recorded move again. Stop writers for a single cutoff across
all games.

The JSON summary counts one result per checked game. `refreshed` means
at least one playable decision came from a different numbered release and
can be resumed. `unchanged` covers other compatible games, including local
recordings without release numbers. Both counts use newly computed offers.
Neither compares rendered menus. A nonzero `blocked` count sets exit status
1. A database or configuration failure sets status 2. The command prints
no game identifiers, player data, or raw errors. Server diagnostics also
use bounded error categories, operation context and SQLSTATE when available,
omitting query text, browser input and credentials.

### Existing live games

Rust runs every playable match from a signed native checkpoint. The live
server has no first-resume conversion, background copy or fallback writer.
When live and historical IDs overlap, the live game controls access. An
expired or unauthorized game cannot be opened through its archive.

* [Recordings](server/src/native/recordings.rs) preserve the original
  document, seat owners, puzzle edition and author, decisions, move keys,
  revision links, reported steps and empty markers. The signed Postcard
  payload covers every retained fork. The [projection](server/src/native/matches/legacy.rs)
  can show the authorized history even when a game lacks a resumable
  position. It never invents a hidden choice, move or result.
* [Shared links](server/src/native/matches/legacy/sharing.rs) keep the original
  branch, issuing seat, perspective and guest setting. The first change
  writes the current grants separately. Revocation cannot reveal an older
  key, and a live copy always takes precedence over its historical grants.
* [Reported positions](server/src/native/reports/position.rs) use the common
  retained ancestry after a rewind. Previously pinned forks remain available
  to authorized administrators. The stored report fixes the exact cursor.
* [Solo rematches](server/src/native/rooms/result.rs) check the seat and
  both saved deck registrations, then deal a fresh game. A closed room
  cannot be brought back through a recording. The original summary stays
  intact when a guest signs up or a player abandons a retired Heist route.
* [Verification](server/src/native/recordings/verify.rs) runs with the managed
  runtime role, `PUBLIC_ORIGIN` and `GAME_MULTI_ACTIVE=1`. Use
  `trace7-server --check-archives` to check the signatures, frame ancestry,
  retained revisions and report markers. Also run `--check-saves` for live
  decisions. Neither command is a substitute for a tested recovery copy.

#### Upgrading an existing database

For a current managed database, the initializer checks all 29 published
entries and the minimum runtime. A compatible release can restart while
another replica serves. Standalone stores must be empty or complete.
An incomplete restore fails before any signing key can be generated.

Use [the archived conversion tools](../deploy/README.md#older-backups) on
an isolated copy of an older backup. The current release has no converter.
After conversion, [verify recovery](../deploy/README.md#native-database-recovery)
before bringing any restored copy into service.

### Which rules apply

A match pins the [catalog](catalog/src/pool.rs), including the public
naming pool and any format announced by the room. A solo pair of Standard
lists and a Standard room have different naming scopes. Preserve that
distinction at deal, restore and rewind. Recorded
puzzle solutions use the author's catalog pin. New attempts use the current
catalog.

Every live decision uses the current gameplay rules. Resuming or accepting
a rewind refreshes the available offers. The previous signature cannot
authorize a changed cost or effect. A committed payment keeps its source,
price and progress. The reader rejects an incompatible unfinished contract
before another debit. Smart timing chooses from the same rules and keeps
its preferences private. A change of settings never replays a prior pass.

The [payment planner](rules/src/pay/accounts.rs) first checks which sources
can cover the bill. It compares their [spending restrictions](cards/src/bonuses.rs)
to spend narrower credits first. A recurring Current stays available across
runs, so it competes with other recurring sources. If spending one credit
instead of another would give up different uses, the player chooses the
split. For a secret wager the amount stays hidden until the guess. The
Runner settles the bill before receiving any winnings.

Collect simultaneous reactions before applying timing policy. Each eligible
copy in a server root contributes a separate [instruction](rules/src/triggers.rs).
Keep the event and its subject attached through ordering and restore. A
manual player can choose between two copies even when both pay the same amount.

For [psi](rules/src/psi.rs) and [traces](rules/src/trace.rs), a payment
reaction can interrupt the contest between the debit and the reveal. The
saved continuation keeps the bids and their cause. Resume finishes the
reaction before disclosing the bids, without charging either seat again.
For a series of Corp installs, validate the remaining picks and selected
copies against the [card's instructions](cards/src/orders.rs). Keep an
already chosen count even when a later effect changes credits or points.

For [ice subroutines that install cards](rules/src/run/targets.rs), use
the same destination quotes for choosing a card and choosing its server.
Recompute them after each row. An earlier install can exhaust a turn limit,
and a tax on the only legal server can make a card unaffordable. Skip a
row with no legal installs. An older mandatory prompt can continue without
installing only if every target has become unavailable.

Each decision can suspend more work, for example when one subroutine
copies another. The [effect resolver](rules/src/effects.rs) limits automatic
steps between returns to earlier callers. Only reaching a new minimum stack
depth resets the limit. A restored chain can therefore unwind in full,
while a loop that keeps replacing its own work still stops.

For [Runner installs](rules/src/runner/install.rs), only programs need room
before placement. Resolve other installs before checking the rig's memory
limit. Leaving the grip can reduce capacity and the installed card can
restore it. If the rig is still over capacity, resume the mandatory trash
choice with the install and its costs already committed.

[Scoring](rules/src/corp/scoring.rs) distinguishes points, forfeiture and
agenda abilities. A card added as points may be forfeited unless its
definition forbids it. Word on the Street is the exception in this pool.
Its `Scoring::forfeitable` flag follows the copy across exchanges independently
of its point value. A live replacement such as Reboot Bowstring can pay a
mandatory additional cost without granting a forfeiture trigger or discount.
Only printed agendas supply agenda abilities in the score area. When
[placing agenda counters](rules/src/corp/scoring.rs) from a pending score
or steal ability, check that the same copy is still in the original score
area. An exchange keeps counters already hosted on the agendas. The pending
placement cannot follow the card across zones
([CR 1.13.13 and 9.1.4](https://rules.nullsignal.games/)).
Paying a Corp trash cost preserves the card's visibility in Archives, including
when the Corp pays with a random hidden card from HQ.
[Rez costs](rules/src/corp/rez.rs) reserve distinct cards for a printed
payment and any mandatory random trash. Carry that obligation through a
suspended selection. For a [discounted rez](rules/src/corp_extra/orders.rs),
filter targets with `discounted_rez_cost` and pass the quoted price to
`begin_rez`. Affordability can depend on an optional exchange. The Corp
chooses the payment before revealing the card, even when the credit price
falls to zero and a printed additional cost remains. Record the granting
effect's reduction separately from any subsequent forfeiture on the same
receipt. Carry the unused part of a split install discount into this same
quote. Use `rez_minimum_for` with the installed copy so a forfeit never
pays for mandatory extra credits such as the fee per live subroutine.
Use `rez_free` for a full waiver. It checks whether the card can
be rezzed, skips payment and attributes the full printed price to the
grant without applying taxes or discounts.

When an [install effect](rules/src/corp_extra/orders/install.rs)
waives only credits, check the remaining costs after installation. If HQ
is empty under Hacktivist Meeting, Ob leaves the new non-ice card installed
and reveals it without rezzing it. [Remembered passes](rules/src/turn_pass.rs) check
thresholds derived from the public pool so a stop cannot identify a hidden root.

For [run abilities](rules/src/runner/routes.rs), distinguish whether a
server satisfies the printed condition from whether a run can start.
An unvisited central can qualify even when further runs are prohibited.
The paid action then carries a warning and an empty list of destinations.
A card can also name the destination by its mark, a previous choice or
selected ice. Keep the original choices, including on a restored prompt.
If a prohibition blocks that destination, show the reason and **Continue
without running**. Keep completed effects and costs and skip the run toll.
When a follow-up fails, let the enclosing run finish its remaining
reactions and resume its suspended effects. Only an actual toll can
produce a payment refusal.

Use the [card facts](cards/src/behavior.rs) that match the instruction.
`tagged` includes effects such as Paparazzi even at zero tags.
`effective_tags` counts additional tags such as MCA Informant's.
`removable_tags` counts only physical counters. A cost requires the full
number of counters. A removal effect takes up to the available number and
continues at zero. Record one signed 32-bit change for the actual loss and
skip reactions when nothing moved. Physical totals use checked 16-bit
unsigned counts. AI forecasts adjust counters separately from the public
modifiers so an additional tag survives a projected payment. See
[tag status](rules/src/tags.rs) and the [play evaluator](rules/src/play.rs).
The same ordered restrictions drive live offers and forecasts. Only the
live evaluator has a complete position. A missing premise leaves a
forecast uncertain, and a known failure blocks the play even when a
different premise is unknown. Only a grant can waive additional costs.

For [breaks](rules/src/terms/encounter.rs), keep the printed
[`BreakLimit`](cards/src/ice.rs) through funding and use
`BreakRate::capacity` to price a selection. An exact purchase keeps its
count, including 255. A disabled interface has zero capacity.
An ability that breaks any number covers the eligible rows in a single
activation. The browser's conventional quote of 999 for that ability
expands for larger encounters. The signed targets are still individual
row identities. A [paid break](rules/src/run/breakers.rs) also belongs
to a particular encounter. Suspend its interaction state across a nested
encounter. When the target disappears, end that interaction without
substituting the next row or repeating a committed payment.

A [forced encounter](rules/src/run/forced.rs) with ice in HQ or R&D
exposes a temporary face. Use that face for strength, counters and
subroutines. Its saved, private link identifies the physical card for
zone changes, even across an interrupted cost. A trash moves only that
copy, records its original zone and retires the temporary face. Closing
the access updates the suspended breach, so players keep the rest of
their paid window. Never publish the link or look up a movement target
by title or position in the central server.

Forced encounters and separately fired subroutines inherit the timing of
the underlying run. [Movement](rules/src/run/reroute.rs) cannot give the
Runner a new position after reaching the server, even when success was
suppressed, or outside a run (CR 6.2.5 and 6.2.8). Keep any issued server
choice valid across recovery. Skip the movement and its event, then resolve
independent instructions such as derezzing the ice or offering a paid
jack-out. Declining or preventing that exit resumes the original breach.

Only installed Corp cards can be derezzed. A temporary encounter activates
ice subroutines without creating a valid derez target. When spending power,
resolve the card's costs before testing the target and strength again.
Record the amount spent even on failure, and link any derez to that check.
The card definition supplies the remaining effects, including those that
apply when the check fails.

Ordinary replay and rewind previews read authenticated historical positions.
They do not re-execute commands. Knowledge, the actual effects, their causes,
the selected cards and branch come from that step. Current display code
calculates strength, hand limits, modifiers and captions from those facts.
A corrected calculation can change a displayed value without changing a
recorded break, winner or disclosure. The one-time TypeScript converter and
the puzzle solution validator do execute inputs.

Native history, replay and detailed log reads select the requested branch
from an ordered scan of revision and parent numbers. The reader follows
parents from the requested head, skipping abandoned revisions, then
authenticates the entire selected chain in forward order. A short page
limits board construction. An invalid signature or broken parent link
anywhere on the selected branch still fails the read.

A seat replay builds just the authorized seat. Rewind history uses the
journal for labels and receipts, requesting a seat board for the result
when needed. Both carry that seat's event and log numbering between
successive positions, using saved offsets on a cold seek. Public and full
views still combine both seats. Detailed logs build deltas directly from
the preceding compact board and retain only the page being sent.

### Auditing retained games

These offline tools compare **pre-conversion exports**. Use a private
restored schema 28 database or an existing frozen corpus. The exporter
expects original tables. Run `--check-archives` on current installations.

Run the [archive comparison](archive/README.md#checking-a-typescript-replay-snapshot)
on a private read-only export. It checks every retained fork, including
off-head revisions. Expired games without frames count separately. Check
that the number of entries, retained revisions and expired records agree
with the export. A copied historical omission should remain visible in
playback. See [known event differences](MANUAL.md) for
the distinction between playing back an old log and making a new move.

An additional offline check follows each head back to its opening and
attempts to execute that line with the current rules. Use the expanded
headers only for this check. From `game/rust` with a read-only PostgreSQL
client configured for the source database, choose a fresh private directory
outside the checkout and run

```sh
python3 -B ../maintenance/export-replays.py --audit --psql "$PSQL" "$REPLAY_AUDIT_DIR"
export REPLAY_AUDIT_DIR
cargo test --release --locked --offline -p trace7-server --features replay-audit \
  audit_recordings -- --ignored --nocapture < "$REPLAY_AUDIT_DIR/manifest"
```

The test reports a failed run when any head differs. Keep the unfiltered
test log, inspect failures and save its one JSON result per ordinal to
a private `audit.jsonl` file. Before relying on the totals, run

```sh
node archive/checkReplayAudit.mjs "$REPLAY_AUDIT_DIR/manifest" \
  "$REPLAY_AUDIT_DIR/audit.jsonl" > "$REPLAY_AUDIT_DIR/playback-only"
```

This [inventory check](archive/checkReplayAudit.mjs) fails on missing or
duplicate results, unreadable records, failed checkpoints, unexpected
diagnostics or an exhausted search. A successful check prints a summary
to stderr. Every ordinal in `playback-only` must pass both archive checks
before being counted as playable. Use that file as their input for a
targeted rerun. For release verification run both checks over the complete
manifest, including all branches. A playback check says nothing about live
recovery. The reconstruction never replaces a saved command or game state.

The exporter reads each batch together. Use a stationary copy for a single
point in time. Both exports contain private game information. The expanded
version also needs the original match ID for checking the scope of saved
commands. Keep exports and diagnostics out of source control and remove
them after review.

* A checkpoint line exercises the live converter's game-state checks,
  including the original deck, entropy stream, payments, pending decisions
  and physical copies. The separate cutover rehearsal must still verify
  seat ownership, room data, bot memory, puzzle progress, rewards, timing
  preferences and writing and reopening the native records.
* For playback-only lines, retry recorded choices against legal offers on
  the current branch. A surviving seed determines the shuffle. If it was
  erased, the audit can use a recorded permutation after checking the exact
  inventory. Random HQ access and damage can use recorded, eligible copies
  from the previous position. A printed name cannot replace an existing
  handle. The next answer can identify an explicit stop for funding, program
  review, ordering, a single remaining target or a paid break. The stop
  never authorizes payment or supplies the choice. For a break the identity
  includes the active ice and its live row, even if just one row is left.
  A movement pass and a separate destination require two decisions.
  Both movement and the next inward window use the same old phase name.
  A queued approach, cleared ice and one fewer position on the same
  server distinguish the inward stop. A paid play on a click menu can
  likewise identify a combined response window. Rebuild the menu and
  validate the actual play on its own step. If an order names an already
  bound copy, stop at the group containing that copy. Successful-run
  reactions can finish before the player orders breach effects.
  A disabled start preview may correspond to an ordinary paid window
  when the exact source has no effect to resolve.
* Follow [each compatible continuation](server/src/native/matches/replay_audit/recover/audit/continuation.rs)
  through every remaining revision and the final outcome. Keep separate
  pending choices, bindings for physical copies and chance evidence. Check
  both credit balances, tags, bad publicity and the displayed run budget
  where recorded. A later destination, legal target, deck order or payment
  can eliminate an earlier alternative. If the recording retains a pair
  of passes but omits a queued early answer, retain compatible previews
  alongside the ordinary pass. Each must match both positions.
* Some older Smart recordings include a mandatory trash within an operation.
  [The offline reader](server/src/native/matches/replay_audit/recover/audit/bindings/forced.rs)
  requires one legal target and fresh play, trash and resolution events
  bound to the same physical operation and installation. It works without
  the caption. The live server still asks the player to confirm the loss.
* A random HQ reveal can contain the same print several times. Reserve
  the physical copies identified by subsequent transfers, and fill
  unused slots from distinct eligible copies. Check the whole reveal
  against the journal. An unpicked card must also match.
* An immediate installation can remove a selected copy in the same move
  as the shuffle. Reconcile the remaining deck around each legal selection
  and check the resulting installation. Guessing that the selected card
  was shuffled to the top can exclude the actual physical copy. An identical
  title in a later draw cannot recover an erased handle.
* `compatiblePaths` counts histories reaching the result after a split.
  `survivingSiblings` gives the largest number of surviving alternatives
  from one predecessor at each split revision. A single survivor at that
  revision can coexist with several survivors of a different decision.
  These are counts within the supported decoder. `discardedPaths` includes
  unsupported transitions as well as direct contradictions. A single
  surviving history cannot certify the original command. After a split,
  `reconstruction` is `one-survivor` if one complete path remains or
  `plausible` if there are several.
* When counting every combination would exceed 64 concurrent paths or
  16,384 additional transitions, try a depth-first search under the same
  bounds. Revisit deferred alternatives when a later position contradicts
  a choice. Only a complete path with the recorded outcome can succeed.
  Mark that result `witness-only` and omit the count of possible histories.
  An exhausted search still fails verification.
* `witnessSearches`, `witnessDraws` and `witnessPreviews` describe one
  complete legal history chosen after validating the final outcome. Prefer
  the history that required fewer of those reconstructions.
  Those markers distinguish searches by title, returns of interchangeable
  draws and missing queued answers from ordinary recorded play.
* Some TypeScript install commands retained the full price before ice
  replacement. Some paid breaks recorded a zero price. The audit flags
  these separately as `tsPreRemovalInstallPrice` and `tsCallbackBreakPrice`.
  Check the selected copies, affected rows and corresponding debit before
  attributing a difference to the recording. Neither path changes a live
  offer or edits the original history.
* A recorded rules error can also prevent reproduction. For example, the
  TypeScript implementation of Climactic Showdown attributed the Corp's
  trash to the Runner, which could give Epiphany Analytica a power counter.
  [The current rule](rules/src/test_support/board/rig_audit/targets.rs)
  keeps the Corp as the actor. An older TypeScript advancement check also
  read the printed permission directly, even when Hush disabled it. The
  TypeScript fix in `454b6bca3` uses `canAdvance`. Playback preserves the
  recorded counters in both cases. Some early MirrorMorph games forced
  the credit on a third distinct action that ended the turn. Today's
  rules allow the Corp to decline. To recover that payment, require a
  fresh receipt from the correct identity, the balance change and the
  transition to the next turn. Preferences cannot answer this question.
* A delayed bypass can survive removal of its source. A TypeScript
  recording may skip that question entirely. Count a compatible
  decline in `tsOmittedBypasses` only after finding the next break on
  that very ice with the clicks still unspent and checking the successor.
  The count identifies a skipped offer. It cannot prove player intent.
* A failed run initiated by Hannah Wheels still gives the Runner a tag
  after Biawak trashes her. The old TypeScript reaction checked for a
  remaining source and could lose that delayed penalty. The native
  [run-end regression](rules/src/test_support/board/equipment_audit/runner_outcomes.rs)
  keeps the cause through removal. A historical board retains its actual
  tag count.
* A successful reconstruction after compaction cannot prove the original
  random stream, a hidden choice or an unrecorded interruption. Inspect
  the first mismatch before attributing a fault to either engine. Never
  use a reconstructed position to resume a player's game. Production
  builds exclude the [offline chance inputs](rules/src/replay_audit.rs).
  Compare [archived playback](archive/README.md) separately. That check
  covers retained branches without executing the moves under today's rules.

#### Rollout replay results

The [case report](REPLAY-AUDIT.md) traces each of the 25 earlier
differences through the end of the game or the first confirmed
historical rules error. The new export contains 10,533 recordings
and 330 expired entries. On this same data, the prior checker
reached 10,507 heads. The additional stop involved two groups of
draws during damage. The repaired binding validates each group in
order against the deck and the physical copies available at the hit.

| Information retained in the new export | Recordings | Reached the head |
| --- | ---: | ---: |
| Game checkpoints | 945 | 945 |
| Playback only, with a seed | 2,887 | 2,887 |
| Playback only, recorded outcomes without a seed | 6,701 | 6,696 |
| Total | 10,533 | 10,528 |

All five differences were historical TypeScript errors. The [archive
checks](archive/README.md#rollout-verification) passed on every recording.
A separate check of those five matched all 1,417 revisions and 4,251
audience views in both readers. No game needed a change to stored history.

Of the compatible reconstructions, 1,846 allowed multiple full paths
and seven used a complete path without exhaustively counting the
alternatives. The checker flagged 46 pre-removal prices, three zero
break quotes and one omitted bypass question. All of those histories
reached the head.

##### Earlier export

| Saved information | Retained games | Reached the head |
| --- | ---: | ---: |
| Game checkpoints | 945 | 945 |
| Playback only, with a seed | 2,879 | 2,879 |
| Playback only, recorded outcomes without a seed | 6,694 | 6,669 |
| Total | 10,518 | 10,493 |

The previous checker reached 10,386 heads on this same export. Of its
132 stops, 93 were ambiguous. All 93 now have a complete compatible
history. At the original disputed move, later evidence narrowed five to
one alternative, a rules fix removed one split and 87 still had a tie.
Those ties were 61 selections, 18 order choices and eight installations.
Only four of the 93 had one surviving path for the entire game. An
earlier [post-backfill](../maintenance/release281/README.md#finished-recordings-without-a-catalog-pin)
export had 94 ambiguous games out of 10,512 retained recordings. Use
the same inventory when comparing two implementations.

Across the entire export, 1,842 histories allowed multiple complete
paths. Another seven had a complete witness without an exhaustive
count. The separate price checks flagged 46 recordings with the
pre-removal install price and three with a zero break quote. All reached
the head after checking the actual payments.

For the 25 stops on that export, the first difference was an offer in seven, an
acting seat in four, a phase in three, credits in three, power counters
in three, a card in hand or discard in three, tags in one and turn in
one. A targeted rerun verified all 6,594 revisions and 20,287 audience
views of these games in both archive readers. Keep their actual results
and historical disclosure. The audit never updates a recording.

### Native checkpoint format

[The timeline](server/src/native/matches/timeline/storage.rs) records the
authoritative game, timing settings, timestamp, actor, command and its
arguments. The [resolution journal](rules/src/activity.rs) records effects
as they happen. Every entry has an immutable `EventId`, an optional explicit
parent event and the originating invocation of a rule or physical card.
A revision supplies a fresh ID range even when a rewind repeats a command.
Callers retain the reference returned by the mutation for related events,
triggers, payment receipts and outcomes. Siblings share their parent. The [task stack](rules/src/activity/stack.rs)
keeps that context across interruptions and saved prompts. A source can
trash itself and still cause a draw. The mandatory draw has a separate
rule origin even if both draws happen during the same command.

The [disclosure policy](server/src/native/matches/receipts/disclosure.rs)
decides separately whether the viewer can know the cause, the purchased
card and the bank. A title alone cannot authorize a physical handle or an
activation key. A visible slot can also be anonymous. For example, capture
the [source of a counter placement](rules/src/corp/upgrades.rs) when the
counters move. A facedown installation may supply its slot without naming
the card or exposing a private activation. Receipts, captions and terminal
results use the same disclosure policy.

### Who may see a position

A requested perspective is untrusted input. Check it once at the access
boundary, then carry the permission with the data. The raw controller,
journal and database reader remain privileged. Code consuming a rendered
message, replay or bot input should have no reference to any of them.

Only [account authentication](server/src/native/account.rs) can construct
a production socket identity. Its claims can be read through a shared
reference. Recheck the session at the transaction boundary since revocation
can occur after the handshake. A publisher can ask for a sealed notification
destined for a seat. It cannot use that request to obtain the player's
read grant. The [receiving socket](server/src/native/peer.rs) supplies
the authenticated destination when it opens the notification.

The [timeline](server/src/native/matches/timeline.rs) keeps the signed frame,
both seat boards, masks and observer histories together. For live delivery
it also checks the [source of the projection](live/src/manual/save.rs).
That transaction-local token binds controls, deck order and pointer targets
to the same game instance and decision. A parallel load or a fork gets a
different token, even when the two decisions have the same number. Restore
issues a fresh token after authenticating the recorded step. No token is
stored or sent to a client.

| Reader | Authority | Failure this prevents |
| --- | --- | --- |
| Player | [Player](server/src/native/matches/delivery.rs) binds the authenticated owner to a match and seat. A push uses the same seat for its owner and snapshot. | Selecting another seat, pairing a current grant with a different authenticated frame, or returning a full hand via a paused game |
| Spectator or moderator | [Watch](server/src/native/matches/spectator.rs) follows current invitation checks. A [moderator](server/src/native/admin.rs) has a separate membership check. | Treating a requested perspective as permission, including after invitation revocation |
| Replay | [Linked](server/src/native/matches/links.rs) binds link, branch and grant. [Projected](server/src/native/matches/timeline/projection.rs) has a private constructor and carries the audience into [playback](server/src/native/matches/playback/stream.rs). | Joining recordings that share a board orientation but have different permissions |
| Card and payment receipts | [Disclosure](server/src/native/matches/receipts/disclosure.rs) grants a handle for an event subject separately from its cause and bank. | Linking a public installation back to its previous hand position or revealing a different invocation of the same print |
| Offline comparison | [Recovery](archive/src/project.rs) exposes only the checkpoint fields needed for conversion. It cannot be serialized as a board. | Sending private recovery references to a viewer or using a masked reference as physical identity |

The [seat renderer](view/src/view/mod.rs) and archive reader share the
[visibility crate](visibility/src/lib.rs). A Runner board already has
canonical HQ order, anonymous backs and temporary references when it leaves
the renderer. Keep the one-way map from this exact board for late controls.
It covers both the focus card and the signed options that refer to it.
A public card name does not imply that its position or previous handle
is public. Keep the original order for the owner and authenticated recovery.

When the Corp can see the Runner's entire grip, the [seat inventory](rules/src/visibility.rs)
orders those cards by print name and breaks ties with the opaque copy
handle. The Corp board and its typed observation use the same order.
For a public spectator, [verify each copy](archive/src/seat.rs) against
the corresponding sorted copy of the owner's hand. Older recordings
require the exact original order for verification. Sort their disclosed
faces only after that check. Neither path changes the owner's hand or
the handles used to select a card.

When the Corp reveals a copy and then chooses where to install it, carry
that reveal in the [pending effect](rules/src/corp_extra/dividends.rs).
Pass the same copy to [`install_revealed`](rules/src/corp/install.rs) so
the Runner remembers it through replacement and payment choices. The card
stays unrezzed. A shared destination menu or a matching card title alone
does not grant that knowledge.

A [hand inspection](rules/src/visibility.rs) also exposes order through its
menu. Sort eligible faces before issuing actions and observations. Keep
distinct physical selections internally. [Policy observations](rules/src/observation/board.rs)
and puzzle demonstrations use the same disclosure rules. They cannot
reconstruct an opponent's hand by joining cards to an ordered menu.

When observer histories diverge, public links start from the
references shared by both seats. A [read-only board](server/src/native/matches/perspective/read_only.rs)
also limits the allowed fields on nested cards and player objects so a new
control does not automatically reach followers or replay viewers.

When adding a source or a new nested field, test two deals that differ only
in the concealed fact. Compare the entire unauthorized projection including
references, receipt counts and hints. Check the entitled seat separately.
Keep the audience of an access on the suspended instruction through restore.
Flipping a card or moving it into faceup Archives later cannot expand that
audience.

Use [settlement](rules/src/activity/settlement.rs) to connect each debit
to the result it bought. Payment observers still receive the exact account
event that triggered them. Announce a result only after it commits. For
example, a secret bid can span two prompts and a lethal additional cost can
prevent a play from being announced at all. A new viewer never needs to
search for a matching price, caption or subsequent effect to find the owner.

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
authenticated branch. The verified head cache keeps running counts in memory.
A rewind can carry those counts forward from its authenticated target.
A game with a verified prefix can include totals immediately when it ends.
A missing prefix marks totals pending until an authorized request or the
retention worker scans the recording.
The completed scorecard is bound to its branch. A rewind clears it, and a
delayed request cannot write to a new branch.

The engine distinguishes a win, a simultaneous agenda-point draw and a
game still in progress. A draw ends play, enables replay and counts for
both players in the multiplayer record. Neither seat earns a win, a puzzle
solve or a victory reward. The server checks the result against the signed
head when restoring play and clears it when a rewind reopens the table.

[Seat boards](server/src/native/matches/board.rs), spectator views, action
captions, logs, receipts and replays are derived on demand. Resolve
references against the authenticated parent while the targets are still
present. Apply [visibility](server/src/native/matches/events.rs) at the
historical step. Learning a card later cannot unmask an earlier access.
Frames omit rendered boards, per-seat card lists, captions, menus and signed
choice keys. Rebuildable seek data includes log and event counts per seat
and the local references needed to continue a pending play across a
checkpoint. Only a seat that saw a play can link back to its caption.
The server translates internal IDs into opaque, domain-separated handles
for events the viewer may see. Log and event counts only position a
window. They cannot identify a parent, play or winning effect.
A private look or hidden R&D access can advance only one seat’s history.
[Observer cursors](server/src/native/matches/timeline/observers.rs) begin
at the first such split. They preserve continuous event and log numbering
for public and authorized full replay, including across a rewind. A hidden
action leaves no placeholder for another viewer.

[Serde](live/src/manual/save.rs) encodes typed state as named CBOR maps.
[The frame codec](live/src/manual/save/step.rs) stores the opening as a
full zlib checkpoint. Each [binary patch](live/src/manual/save/patch.rs)
copies ranges from its actual parent and inserts changed bytes. Small
patches stay uncompressed. Larger patches use raw DEFLATE when it saves
space. Normal games have one full opening. The safety bound on a single
chain is 4,096 consecutive deltas. Count physical links along the branch.
Revision numbers can skip after a rewind, vote or settings change.

The T7R tags 3 and 4 distinguish full positions and patches. Both include
the decoded length, an HMAC and the logical parent, even at a checkpoint.
The HMAC binds the match, seed, formats, step, type, length and body.
A patch also authenticates the exact parent signature. The decoder checks
these before expansion and enforces 2 MiB limits on the body, decompressed
patch and resulting position. A seek fetches the chain in one bounded SQL
query. A cold seek decodes the requested game and its immediate parent.
At a checkpoint, fetch the parent and its bounded patch chain too.
A [disposable cache](server/src/native/matches/timeline/storage/cache.rs)
keeps up to 128 recently authenticated frame pairs within a 16 MiB budget.
A lookup checks the game, epoch, branch, head and stored bytes before reuse.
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
Render a queued or interrupted [answer](view/src/view/pending.rs) for the
deciding seat from its saved question and selection. The current prompt can
belong to a different ability, and the original choice may no longer be
available. Keep the notice private and use a neutral caption if the
original label cannot be recovered. Check the caption again after reopening.
The browser continues to use JSON. Protect database access and backups
separately from frame authentication.

From `game/`, build the browser with `npm run build` if its files are
missing or stale. Run the socket and restart checks against the checkout's
private PostgreSQL cluster. Node drives the clients. The Rust server runs
on loopback in a disposable schema.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked -p trace7-server
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node rust/nativeTest.mjs
node --experimental-strip-types rust/heist/check.mjs
node --experimental-strip-types rust/heist/openings.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkReplicas.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkTimeline.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkResume.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkTiming.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkLessons.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkPuzzles.mjs
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/checkAuthor.mjs
```

For changes to request admission, database pools, replay scheduling or
opponent workers, build the matching release `trace7-init` as well. Run the
[blocked writer regression](PERFORMANCE.md#isolating-a-blocked-writer) and
[mixed load check](PERFORMANCE.md#replay-reconnect-and-opponent-load).
Both create private local clusters. Use the [socket driver](../bench/socketThroughput/README.md)
for latency, throughput, CPU and memory measurements across table counts.

The puzzle check also installs a virus, runs R&D, and spends its last
counter on one row of a newly rezzed sentry. Pass `--browser` to
`checkPuzzles.mjs` to select the row and submit the payment in the served
Chromium client. This checks the actual WebSocket command against the
source encoder, catching stale bundles that send array indexes. See the
[Playwright setup](../CHECKS.md#responsive-ui-checks) for external installations.
Use `--debug` with the corresponding debug server.

The lesson check covers the authored sequence of choices and separate
campaign path selection through sockets. The puzzle check requires every
published solution and checks concurrent retries, rewind, retention and
solver counts. For the managed-database drill, build `trace7-init` alongside
`trace7-server` and run `node rust/checkHosted.mjs` from `game/` with
PostgreSQL tools on `PATH` and database connection variables unset.
Add `--debug` to use the development binaries or `--init-only` to check
schema initialization and privileges without starting game servers.

## Development and parity

From `game/rust/`, check the crates touched by a change. For a release
candidate, include the full server feature set.

```sh
cargo fmt --all -- --check
cargo test --locked --workspace --features trace7-server/native-metrics
cargo clippy --locked --workspace --all-targets --features trace7-server/native-metrics -- -D warnings
cargo build --locked --release -p trace7-server --features native-metrics
```

From `game/`, run [the comparison driver](checkParity.mjs) with
`node rust/checkParity.mjs`. It checks the runtime dependency graph,
[catalog coverage](coverage.mjs), scripted decisions, print fixtures,
Heist openings and shared definitions. The [rules guide](MANUAL.md)
explains what each probe compares and how to run it separately.
[The graph check](checkEngineDeps.mjs) rejects a runtime
`serde_json` path from the rules, including paths enabled by the server's
production features. Build-time catalog readers and the browser presentation
adapter operate outside that graph.

The [decision driver](server/src/native/matches/timeline/reference.rs)
plays scripts against live offers, then plays them again through saved
positions. The two runs must agree on every wire field, including signed
choices, event links and viewer-specific receipts. The [field inventory](rules/projection.mjs)
checks each top-level field against the browser contract. Set
`TRACE7_FIELD_COVERAGE=1` to inspect omitted, empty and populated values.
The socket checks above exercise credentials, signed controls, and restart.
Compare the [AI separately](AI.md). A registered print or completed game
alone cannot establish policy or ruling parity.
