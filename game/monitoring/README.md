# Trace Seven in Grafana

Use the **Health**, **Commands**, **Traces**, **PostgreSQL** and **Gameplay** links to follow the same time range across dashboards. Filters are local to each dashboard. Expand a section to load its detail panels. [Production monitoring](../README.md#production-monitoring) covers collector setup and publishing.

## Is the game working?

Start with [Service health](https://grafana.home.penguintoast.net/d/trace7-overview). The first three rows show status at the **end** of the selected range. HTTP errors, queue p95 and command p95 cover the preceding five minutes. A green HTTPS probe alone says little about gameplay. Check that the public guest probe got a WebSocket hello from the expected release and both workloads are ready.

| Symptom | Investigate |
| --- | --- |
| Unknown status or gaps | **Telemetry** requires a connection sample from at least one replica within 90 seconds. **Gameplay feed** requires a fresh skirmish counter on every replica with fresh connection data. An idle replica still exports zero. Check **WebSocket connections** for sample age by replica. Replica labels use the release number and first eight characters of the instance ID. |
| Moves feel slow | Compare queue wait with **all commands** on the p95 chart and check the five-minute outcome counts alongside it. The percentiles cannot be added. Open **Commands** to compare individual reads and writes, then expand **Queue and failures** for backlog and occupancy. |
| A command is slow after leaving the socket queue | Expand **Database contention** in **Service health**, then select the release in **Commands**. Compare [admission, connection and lock waits](#database-contention) with commit time. |
| Requests are missing in Tempo | **Trace delivery** in **Telemetry checks** turns amber if the oldest pending batch is at least two minutes old and red on a failed or stale poll. Open **Traces** to check losses even when the most recent poll caught up. |
| Players cannot connect | Check upgrades before looking at hello outcomes. A refusal at the origin, rate or capacity check never becomes a command. The guest probe contributes regular upgrades and closes. |
| Frequent disconnects | Compare closes with upgrades and rollout times. Look for hello or heartbeat timeouts, frame limits and send backpressure. An abnormal close alone does not identify the cause. |
| A saved board opens without controls | Open **Commands**, select the serving release and expand **Save recovery**. Failed verification can leave a recording readable even when play cannot resume. |
| A player reports a crash or a broken replay | Find the [browser error](#browser-errors) in Tempo. Match the player and game, then resolve the JavaScript frames against the browser release. |
| Slow or restarting pods | Compare CPU use with the fraction of time all runnable tasks were stalled. Check memory against the container limit and recent OOM events. These panels cover game, proxy and database containers and omit source samples 90 seconds old or older. |
| Problems after rollout | Compare Public release with the releases serving requests and sockets. Open sockets count connections, including spectators and extra tabs. |
| Database size grows | Open **PostgreSQL**. Compare **Allocation and live data** with **Storage change · 24h**. Sort **Table storage at range end** by **24h change** to find growing files. |
| Low disk space or stale backups | In **PostgreSQL**, compare **PostgreSQL disk available** and **Time since verified backup** with **Database and backup checks**. Disk samples expire after 15 minutes. |

The five-minute HTTP error percentage excludes health checks so probes cannot dilute player traffic. It includes 5xx responses and aborted requests, turns amber at 1% and red at 5%, and stays blank without traffic. The long-term HTTP rollups include probes. Disk free turns amber below 20% and red below 10%. Home Assistant sends push notifications for sustained critical conditions. The [critical notifications runbook](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/trace7/monitoring.md#critical-notifications) lists the paging thresholds and delivery settings.

### Rust startup and health

The [Rust server](../rust/server/src/main.rs) binds its socket before initialization
and waits for the application to signal readiness before serving requests.
Check the startup diagnostic on stderr if this stalls. Startup includes
database setup, the signing key, the public cutover guard where applicable
and the cluster listener in multi-active mode. A successful `GET /healthz`
returns `ok` without querying PostgreSQL. Use the public guest WebSocket
probe to check the expected release and hello path. Check a real command
and its commit separately when investigating writes. Collector availability
does not gate startup.

### Connections and retention

`trace7_websocket_upgrades_total` counts accepted and refused handshakes that reach the server. Capacity means all pending hello slots were occupied. Protocol includes interrupted handshakes. `trace7_websocket_closes_total` assigns one reason per accepted connection. Local limits and timeouts take priority over the observed close class. Close capacity refers to the per-socket or process frame limit. The server exports neither raw codes nor close text.

The **Long-term trends** section of Service health uses five-minute service rollups. All other panels, including gameplay, depend on raw Prometheus retention.

### Did a player lose a live board?

Use **Service health → WebSocket closes per minute** to choose a time range. Run the
[recovery summary](socket_recovery.py) from the repository root in a POSIX
shell with SSH access to the mini. Replace these UTC times with the start
and exclusive end of the incident.

```sh
ssh -T penguintoast-mini python3 -B - 2026-12-25T22:15:00Z 2026-12-25T22:22:00Z < game/monitoring/socket_recovery.py
```

On the Windows desktop, use a WSL shell for the trusted SSH host entry.
The script runs on the mini and reads its private [Tempo search API](https://grafana.com/docs/tempo/latest/api_docs/#searching-traces).
Only aggregate JSON comes back over SSH. Keep the endpoint private. The
script splits full searches into shorter time ranges and stops if it cannot
obtain complete search results. Check [trace delivery](#is-tempo-caught-up)
for upstream gaps before interpreting counts.

`closes_by_state` counts sockets, including normal exits. Only `playing`
identifies a player on a live board. In `playing`, read each UTC minute and
close reason separately. Keep planned `restart` and `normal` apart from
`abnormal`, `heartbeat_timeout` and other interruptions. Multiple closes can
belong to a single tab. Missing counts are zero. A separate row with
`page_exit: true` means the browser sent `pagehide` before the close. That
can mean navigation, reload, tab closure or entry into the back/forward cache.
The browser clears the flag on `pageshow`. Absence of the signal is inconclusive.

| Outcome | Evidence seen by the end of follow-up |
| --- | --- |
| `same_board` | The same tab acknowledged a server-authorized revision on the same verified match, possibly after several reconnects. |
| `reconnected_only` | A replacement socket connected, but there is no confirmed return to this board. The tab may have opened another match. |
| `no_link` | No linked replacement was observed. Closing a tab, reloading, returning later or losing telemetry can all give this result. |
| `unknown` | The observation period is too short, evidence is missing or the link is ambiguous. |

The four outcomes add up to the playing closes. `with_pending` counts the
subset with pending server work at close. `hidden` counts tabs last seen
in the background. `recent_visible` counts tabs last seen in the foreground
that acknowledged a fresh revision within the prior minute. A visibility
change alone does not reset this clock. A player may be thinking for longer,
and a visible tab can be unattended. `within_10s` and `over_10s` split board
returns with a measured browser delay. The timing covers the entire
interruption through board acknowledgement, including any intermediate
reconnects. A hello only times its own connection. Board recovery alone
cannot confirm a pending write. Check [receipt retries](#rejected-writes-and-reconnects)
separately.

The search follows `ws.close` to `ws.reconnect` across releases and replicas
using the previous socket link. It starts looking 90 seconds early because a
browser can recover before the old server notices a loss. It follows returns
until `observed_until` (now or one hour past the end, whichever comes first).
Add `--through 2026-12-26T02:00:00Z` after the end time to look longer, up to
one day from the start. Allow two minutes of follow-up plus 90 seconds for
delivery before interpreting missing returns. Rerun after a backlog clears.
`unlinked_reconnect_spans` counts reconnect records missing a usable previous
socket in the wider search. Older releases and dropped or filtered traces
can leave gaps. Unobserved returns cannot establish player failure rates.

### Which games showed signs of an interruption?

Add `--impact` to the [same report](socket_recovery.py). Choose a short
incident interval and allow time for a delayed return. For example, to
check ten minutes with another hour of follow-up, run from the repository
root in a POSIX shell.

```sh
ssh -T penguintoast-mini python3 -B - --impact 2026-12-27T01:00:00Z 2026-12-27T01:10:00Z --through 2026-12-27T02:10:00Z < game/monitoring/socket_recovery.py
```

The mini queries only the named Trace Seven spans, excluding synthetic
traffic. It groups verified game IDs in memory. The output contains
counts and UTC windows. Never copy the underlying IDs, reporter hashes,
frame locations or socket keys into an incident summary or metric label.

Read `impact.games_with_signals` as distinct games with at least one
signal in `by_signal`. Each row counts events, distinct games and distinct
game/cause pairs. The cause is a triage hint. The report uses the operation
and failure category for commands, the close reason for interruptions and
the source, exception class and first code location for browser errors.
Several signatures can have one underlying defect. One game can appear
in several rows, including in `games_by_outcome`. **Do not add the rows.**

| Evidence | How to read it |
| --- | --- |
| `stale_episodes` | Group rejected moves, rewinds and answers on one socket, game and requested position with at most 90 seconds between attempts. A confirmed refresh breaks the streak. `no_observed_progress` means the loaded revision and branch also stayed fixed. `server_changed` means the game changed while the request stayed stale. Neither proves a frozen tab. Check each group’s recovery after its last attempt. Older `reporter_only_repeat` groups can span tabs. |
| `committed_boards` | Only exceptional `ws.board` observations for the writer. The game still had no acknowledgement after five seconds (`waiting`), the connection ended (`closed`), the player navigated away (`left`) or a late receipt arrived (`recovered`). These phases can overlap. One game, sending socket, operation and expected revision count once in `observed`. An ordinary prompt receipt generates no such write trace. |
| `refresh_signals` | Stale refreshes use `operation=watch`. A `current` acknowledgement may document a board already held by the browser. Refreshes do not count as committed writes. |
| `committed_delivery_error` and `committed_reply_error` | The first is an explicit server delivery failure after commit. The second is a match decode or reply exception on the **same trace** as a committed play command. A pushed board, a separate decode notice or a later React exception cannot be assigned to a write by proximity. A reply error does not establish what happened to the board. |
| `other_observations` and `unattributed` | Keep other commands, browser routes outside a match, receipt replays and background job failures separate. A verified decode notice can concern a read-only recording. Missing game or socket evidence prevents some joins. Never promote a lookup digest to a verified game. |

For each stale episode or observed commit, `same_socket` or
`reconnected` requires an acknowledgement of the expected or newer
revision in the same game. A reconnect must follow an unambiguous
predecessor chain to a playing or finished board. The timing buckets
measure time to the observed receipt from the last stale command or
from the start of the writer’s wait. Reconnect spans use server event
times here, unlike the browser interruption clock in `playing`. A board
acknowledgement does not verify visual paint, foreground attention or
payment of another queued move.

`left_before_ack` ends the observation on navigation. `unknown` means
insufficient or ambiguous evidence. Allow 120 seconds of follow-up plus
90 seconds for trace delivery before `follow_up_pending` can become
`not_confirmed`. **No receipt observed is not a confirmed failure.**
Recheck the same window with a later `--through` after
[checking lag and drops](#is-tempo-caught-up). A 90-second lookback helps
pair browser reports and collapse prior waiting signals. A late receipt
can be the first signal seen. Window edges can split an episode.

Trace selection favors failures. Normal successes are sampled and omit
reproduction keys. Old clients, missing collector fields, browser reporting
limits and dropped traces can leave gaps. Never divide these counts by
`sampled_commits` or interpret an empty report as zero player impact.
For traffic use [command counters](#rejected-writes-and-reconnects).
Record [offline rules reproductions](../CHECKS.md#choose-checks),
[bot strategy comparisons](../rust/AI.md#comparing-native-policies)
and CI failures caught before deployment separately from live evidence.
A long simulation alone does not show that a player was stuck.

## WebSocket commands by operation

[Commands and recovery](https://grafana.home.penguintoast.net/d/trace7-commands) opens on the last six hours. **Release** filters the entire dashboard. **Operation** narrows the two charts at the top and the table. Queue and recovery measurements cover all operations on the selected releases.

Compare **Operation p95 · 5m · 20+ samples** with **Samples by operation · 5m**. Both use the same rolling five minutes even when you zoom. For rewind spikes, select `history` when a player opens the picker, `rewind` when a rewind is requested and `log` when the client loads the new branch. A `move` can also undo a decision. Compare `watch` and `replay` with engine restores to separate opening a board from watching a recording.

`trace7_websocket_operation_duration_seconds` covers the same dequeued work as the command histogram in Service health. Its `path` label comes from the server's command allowlist, plus `hello` and `invalid`. Requests that fail before command policy accepts an operation count as `invalid`. The histogram pools outcomes to keep the scrape small. Check **Queue and failures** for unsuccessful commands by kind and **Service health** for total counts by outcome.

The chart shows p95 only for operations with at least 20 observations in five minutes. **Operations over the selected range** applies the same minimum to the whole selection. For quieter operations, use **Samples**, **Mean** and the counts strictly above **250 ms** and **500 ms**. The slower calls appear in both counts. Widen the range to compare more observations. A missing percentile for a row with traffic is expected.

The per-operation histogram has extra boundaries at 25, 75, 150, 200 and 350 ms. A 379 ms request falls in the 350–500 ms bucket. Prometheus interpolates within that bucket, so even a well-sampled percentile is an estimate. Windows spanning releases use only boundaries shared by the contributing series. The highest finite boundary is 5 seconds per operation and 15 seconds for the service histogram.

### History and log reconstruction

Expand **History and log reconstruction** to compare time and archive steps per successful read. The release filter applies. The operation filter above it only affects command panels. The `history` reader builds the rewind picker, `log` reads the full log and `log_page` reads a page. These are internal calls shared across viewer types. A command can use more than one reader.

Rust reads authenticated parent chains and reports successful native
history and log reconstruction under `outcome="cold"`. Use the step count
and elapsed time to compare reads. The [live head cache](../rust/server/src/native/matches/timeline/storage/cache.rs)
serves a different purpose. A successful live restore from that cache
does not imply a cached log page.

The [reconstruction counters](../rust/server/src/native/metrics/observe.rs)
`trace7_reconstruction_requests_total`, `trace7_reconstruction_steps_total`
and `trace7_reconstruction_seconds_total` share the `path` and `outcome`
labels. The [reader](../rust/server/src/native/matches/timeline.rs)
counts the full authenticated path, including the opening and ancestors
outside the requested page. A short page can require a long read. Compare
steps per read with time per read at a similar depth. Reconstruction ends
before reply delivery. Count a `replay` request in the operation histogram.

#### TypeScript archive caches

For historical comparisons, the retired server could reuse a timeline,
page cursor or verified position. Its `cached` and `incremental` reads
appear in older windows. See the [original cache budgets](https://github.com/PenguinToast/trace-seven/blob/e4fa1f8a4bb7c3ce829a0b7a81874d517c6153ce/game/monitoring/README.md#typescript-archive-caches).

### Queue and failures

Compare **Waits over 100 ms** with **Slow move commands** in the same five minutes. The first counts frames waiting for socket order or a queue. The second counts time handling a move after dequeue. A move over 500 ms is also counted above 250 ms. Wait p95 needs 20 frames per queue in that window. Counts remain useful for quieter periods. Check **Queue occupancy by replica** to see whether gameplay, archive reads or both are busy. The **Operation** filter does not change these panels.

The Rust server runs archive reads in process. See [Rust queue occupancy](#rust-queue-occupancy) and [Rust request spans](#rust-request-spans) for its timing and failure fields.

Compare `ws.queue_wait` with `ws.admission`. The first measures waiting
behind earlier work on the socket. Each replica admits [two archive
reads](../rust/server/src/native/archive.rs) before they compete for a
game database connection. Check `trace7_admission_wait_seconds{component="archive"}`
and `db.pool_wait` separately.

#### Opening results

1. On table entry the [client](../ui/table/Review.tsx) sends `watch` before starting new archive reads. Previously queued frames on that socket still run in order. The result dialog defers the board’s log until the player opens Final board.
2. **Totals** normally come from the finished game. For `totalsPending`,
   [`matchTotals`](../rust/server/src/native/matches.rs) checks the current
   branch. If its scorecard is missing, the [totals reader](../rust/server/src/native/matches/timeline/storage/totals.rs)
   reconstructs it from the verified branch.
3. **Economy** and playback can still request a recording. Compare `replay`
   timing with `watch` and `matchTotals` before attributing a slow result to
   a particular read.

### Save recovery

`trace7_restores_total` counts live engine requests, including repeated reads, rewinds and attempts inside rolled-back transactions. One command may request the engine several times.

Rust reports `cached` after validating the recorded revision and its parent
against the database. It still opens and verifies the saved game.
`cold` loads the authenticated chain. Both successful paths contribute to
`trace7_restore_duration_seconds`. Separate them with the `path` label.
An unsuccessful restore counts as `error`. Inspect `game.restore`,
`db.archive_read` and `game.recover` on the request trace.

## Request traces in Grafana

### Browser errors

Open **Commands and recovery → Queue and failures → Failures and queue errors**
for the report rate by selected release. In Grafana Explore, select Tempo and run

```traceql
{ resource.service.name = "trace7" && name = "browser.error" && status = error }
```

1. Check `route`, `source` and `error_type`. Filter by `span.user_id` or
   `span.match_id` using the [same IDs as a bug report](#reproducing-a-failure).
   A live socket supplies the coded user ID. A game and its replays share
   one ID. The server verifies that it served that game to this socket.
   Otherwise only the 20-digit hexadecimal `match_lookup` is available.
2. For a retained game, an administrator can open
   `/admin#replay=GAME_ID&step=N`. Use `replay_step` when present or omit
   `&step=N`. This zero-based bookmark can lag playback. It is separate from
   the board revision. Automatic reports do not pin a branch or extend
   retention. Imported local replay files have no verified game ID.
3. For a failure while handling a specific reply, inspect its parent
   `ws.command`. A pushed board can instead link to its verified
   `boardDecodeFailure` notification. An otherwise unsampled command
   contributes a brief summary and queue wait marked with `truncated=1` on
   the command. Its original outcome still describes the server operation.
   The child timestamp is when the server received the report. A later
   render, a promise rejection or an unrelated exception stands alone.
4. [Resolve the browser frames](../COLD_LOAD.md#resolve-a-browser-error)
   using `frame1.module`, `frame1.line`, `frame1.column` through frame 5.
   A browser tab can outlive the release identified by the server.

The game needs `native-metrics` and an OTLP trace endpoint. Both the cloud
buffer and home puller must accept the browser identity fields. The client
reports up to four distinct game-code failures per page. Disconnected and
startup errors use a same-origin, credential-free POST to `/browser-error`
without a player ID. The socket can match one of its last eight replies
once, within 30 seconds. Neither transport accepts client trace or user IDs.
The browser sends no free-form error text, URL, access key, board or chat.
No click history, browser storage, session recording or third-party SDK is
used for reporting. Errors before the main script runs and failures without
recognized game frames are invisible.

`sum(increase(trace7_browser_errors_total[1h]))` counts accepted reports,
including those dropped at export. No user, match or code location becomes
a metric label. The transports share a 1 KiB body limit and per-process
budgets of four per address with one replenished every 30 seconds and eight
overall with one replenished every 15 seconds. At most four browser errors
enter each trace batch. These counts cannot estimate affected players.

### Native Rust server

With `native-metrics`, inspect `operation`, `outcome`, `rejection`, `error_type`
and `write_result`. A failed delivery can follow a successful commit.
Failed roots carry a fixed `exception.type` and `exception.message`. A known
PostgreSQL SQLSTATE can appear as `exception.code`. [Failed commands](#reproducing-a-failure)
can identify the reporter, game, requested position and the board the server
actually loaded. The exporter omits credentials, raw owner keys, request bodies,
signed actions, SQL text, raw exceptions, card data and filesystem paths.
Successful command roots omit reproduction keys unless delivery failed
after commit. Backend child spans and metric labels carry no reproduction
keys. The separate [board observations](#which-games-showed-signs-of-an-interruption)
use private socket keys and verified game IDs.

For failed WebSocket handshakes inspect `operation=hello`. The `rejection`
field distinguishes `protocol`, `origin`, `session`, `missing_guest`,
`invalid_guest`, `claimed` and `rate_limit`. Pool and account query failures
are database errors. Failure to issue a connection token is an internal
error. The browser still receives the same session and reconnect messages.

Read `exception.stacktrace` then `exception.stacktrace.2` through `.8` in
order. [Native diagnostics](../rust/server/src/diagnostic.rs) keep up to
128 application frames in chunks of at most 2,048 bytes. Match the dotted
module and `(native:line:column)` to the serving release. A plain `(native)`
means no source coordinates were available. A process resolves symbols for
up to 12 failures per five seconds. Over budget it keeps the call site when
available. The trace exporter allocates 192 KiB per batch for stack fields,
prioritizing the first part of each diagnostic. Check `stack_incomplete=1`
for missing detail. The parser examines at most 64 KiB of stack input.
The [SQLSTATE filter](../rust/database/src/native.rs) accepts a fixed list of
runtime error codes. A setup failure can have a separate startup code.

For local failures, inspect the serving process's stderr. Startup errors
include a fixed diagnostic and a setup hint when available. Untraced command
and database faults and server panics have separate limits of four reports
per process per five seconds each. The panic hook discards the panic payload
even with `RUST_BACKTRACE` enabled. A missing trace can reflect a dropped
batch or a disabled exporter. The local diagnostic stream covers untraced
operations and does not duplicate every failed upload.

#### Rust queue occupancy

The Rust server orders commands within each socket. `trace7_queue_waiting`
counts admitted frames until dispatch or cancellation, split by `work="game"`
and `work="archive"`. On `ws.queue_wait`, `queue_depth` counts frames already
waiting in that lane when the request arrived. `blocked_by=socket` points
to a pending predecessor on the same socket and `blocked_by_operation`
names the allowlisted operation. `blocked_by=idle` means that socket had
no predecessor. Other sockets may still be busy.

Game and archive work can overlap. For game occupancy, sum the rate of
`trace7_queue_busy_seconds_total` by replica excluding `work="archive"`.
Inspect archive activity separately. Each lane accrues at most one busy
second per second, including database waits. Concurrent jobs in that lane share the
time equally. A 100% rate means some job was always active. Check waiting
frames and latency to determine whether work is backing up. Bot pacing
timers contribute no busy time. Handled command and bot errors appear in
their respective outcomes. Unhandled job failures, including failed
background maintenance, increment `trace7_queue_errors_total`.

#### Database contention

Open **Service health → Database contention** for all Rust replicas. Use
**Commands and recovery → Database contention** to select a release and
compare replicas. The Operation filter affects only the operation panels.

The [permit metrics](../rust/server/src/native/metrics/contention.rs) expose
`trace7_pool_waiting` and `trace7_pool_in_use` by `component`.
`trace7_pool_capacity` reports the local limit where one exists.

| Component | What a waiting request needs | What an active permit covers |
| --- | --- | --- |
| `write` | Its turn behind writes from the same owner, then the same confirmed table where applicable | [Local admission](../rust/server/src/native/admission.rs) through checkout and dispatch, including commit or rollback. Prepared AI moves join the table after planning. There is no global write limit. |
| `archive` | One of two concurrent [archive reader slots](../rust/server/src/native/archive.rs) | The admitted archive operation, including its wait for a game connection |
| `game` | One of eight [database slots](../rust/server/src/native/pool.rs) | Connection setup if needed, then the leased connection until release |
| `account` | One of four separate account database slots | Account connection setup and lease |

Each limit applies per replica. A write can hold its admission permit and
a game connection simultaneously. A queued archive read can wait for
admission without tying up a connection. Do not sum active permits across
components to count requests. Cancellation removes a waiter even when
the request never gets a slot.

Use **Where time is spent** to decide which trace span to inspect. The p95
lines need at least 20 observations in five minutes. Percentiles from
different stages do not add up. **Waits over 100 ms** counts individual
stages, including short waits missed by a gauge sample. One request can
contribute more than once.

| Trace span | Metric | Interpretation |
| --- | --- | --- |
| `ws.queue_wait` | `trace7_websocket_queue_wait_seconds` | Before dispatch. Check for an earlier request on that socket. |
| `ws.admission` | `trace7_admission_wait_seconds` | Local ordering or archive capacity, after dispatch. Check write and archive separately. |
| `db.pool_wait` | `trace7_pool_wait_seconds` | Time to obtain a game or account database slot. Check concurrent occupancy on that replica. |
| `db.connect` | `trace7_database_connect_seconds` | Opening a physical connection, including failed attempts. Reused connections have no observation. |
| `db.lock` | `trace7_database_lock_seconds` | A lock-taking game query, including its database round trip. Correlate with competing writes and PostgreSQL wait events. |
| `db.commit` | `trace7_postgres_commit_duration_seconds` | Commit round trip. Check the [slow commit sample](#slow-game-commits) for database wait evidence. |

`trace7_pool_acquire_seconds` measures successful checkout from the initial
request through a usable connection. It includes slot wait and any connect
time. `trace7_pool_acquire_errors_total` counts checkout failures. A slow
failed connection can appear under both connection problems.

**Waiting requests** turns amber for current waiters and red when at least
six samples on the same replica and component are all positive over the
last two minutes. **Busiest resource** turns amber at 80% and red at 100%.
A full pool with no waiting requests can be healthy. A failed checkout in
the last five minutes turns **Failed checkouts** red. Missing samples stay
blank. These are dashboard indicators. Paging is configured separately in
the infrastructure repository.

For an alert rule, evaluate sustained waiting by replica and component.
Require a recent sample and use the existing scrape health alert for gaps.
Check failures and slow commands before changing database or admission limits.

```promql
(min_over_time(trace7_pool_waiting{job="trace7-game",cluster="trace7-production"}[2m]) > 0)
and (count_over_time(trace7_pool_waiting{job="trace7-game",cluster="trace7-production"}[2m]) >= 6)
and (time() - timestamp(trace7_pool_waiting{job="trace7-game",cluster="trace7-production"}) < 90)
```

#### Check contention metrics locally

Run as an unprivileged user from `game/` with Node, Rust, PostgreSQL tools
and `pg_config` on `PATH`. Unset `DATABASE_URL`, `TEST_DATABASE_URL`,
`PGHOST`, `PGHOSTADDR`, `PGSERVICE` and `PGDATA`. Build the server, initializer
and metrics reader in the same Cargo target directory.

```sh
(cd rust && cargo build --locked --release -p trace7-server --features native-metrics --bin trace7-server)
(cd rust && cargo build --locked --release -p trace7-database --bin trace7-init)
(cd rust && cargo build --locked --release -p trace7-server --features native-metrics --example contention_metrics)
node --experimental-strip-types rust/checkContention.mjs rust --metrics
```

The fixture uses a disposable database and a loopback OTLP receiver.
Each case reports histogram counts, total milliseconds and observations
over 10 and 100 ms since the preceding sample. The first sample excludes
fixture startup. Counts cover the whole case, including additional socket
connections, the unrelated game and stale retries. The diagnostic waits for
the ten-second export outside timed requests. Keep the explicit `rust`
argument when omitting `--metrics` for a timing-only run. No trace records
or raw exports are written.

#### Rust collector health

Configure the full OTLP/HTTP URLs independently in
`OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` and `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`.
Keep credentials, query strings and URL fragments out of these URLs.
The [exporter](../rust/server/src/native/metrics/export.rs) sends cumulative
protobuf metrics at startup and every ten seconds, with a two-second
timeout. Traces use JSON. Neither exporter follows redirects or retries
a batch. The server accepts HTTP 200 responses with at most 4,096 bytes
of acknowledgement data. A partial rejection counts as failure.

Metric delivery failures and recovery appear on stderr when the status
changes. The next successful batch includes cumulative totals since
startup. Trace delivery uses `trace7_trace_export_traces_total` with
`outcome="sent"`, `"failed"` or `"dropped"`. Lost traces cannot be
reconstructed from metrics.
Storage probes run at most once every five minutes. Failures count as
maintenance errors and leave the last successful sizes visible for up to
ten minutes from measurement.

#### Rust request spans

Within a write's `db.transaction`, inspect `ws.authorize`, `db.receipt`,
`ws.dispatch` and `db.commit`. During dispatch, compare `game.apply`,
`game.project` and `game.encode` with database waits. After commit,
`ws.publish` covers publishing the update. The [socket handler](../rust/server/src/native/peer.rs)
processes queued boards and updates subscriptions before `ws.reply`
measures encoding and enqueueing the reply. Network delivery continues independently. For HTTP
account routes inspect `auth.queue_wait` (including connection acquisition),
`auth.rate_limit`, authentication and session steps. Neither credentials nor
addresses are included. History and log reads run in the server process.
Follow `db.transaction` → `ws.dispatch` →
`game.reconstruct` and inspect `reader` and `steps`. Each read verifies
the saved branch. The cache for active heads is separate from these reads.

### Finding a request in Tempo

In [Grafana Explore](https://grafana.home.penguintoast.net/explore), select **Tempo** and run `{ resource.service.name = "trace7" }`. Narrow the time range to the spike and check the resource version. Exclude operator smoke tests with `{ resource.service.name = "trace7" && span.trace7.synthetic = nil }`. Count distinct trace IDs over a stated interval. A batch can include many traces, a trace can contain many spans, and a puller restart can replay an acknowledged batch.

| Question | What to inspect |
| --- | --- |
| Was the queue responsible? | The `ws.command` root includes `ws.queue_wait`. A `blocked_by=socket` wait follows an earlier request on the same socket. Check `blocked_by_operation` when present. Other sockets can be busy even if this one was idle. |
| Was the request rejected? | Check `operation`, `kind`, `outcome`, `error_type` and `rejection`. The [server](../rust/server/src/native/metrics.rs) distinguishes validation, database and internal failures. A rejected write can roll back without a server error. |
| Did the write take effect? | Look for `write_result` of `committed`, `replayed`, `rolled_back` or `unconfirmed`. Inspect `ws.publish` and `ws.reply`. A committed write can have a delivery failure. A separate `boardDecodeFailure` can arrive after a successful command. |
| Which history read was slow? | Expand `game.reconstruct` and compare `reader` and `steps` with time spent in `db.timeline`, `db.archive_read` and `game.expand`. Nested durations overlap. |
| Which HTTP request was slow? | Check method, route group, [operation](../rust/server/src/http/account.rs), status class and `status_code`. An aborted request has no response code. |
| Was account work waiting? | Compare `auth.queue_wait`, including pool acquisition, with `auth.rate_limit`, `db.session`, `db.lock` and transaction timings. Check password, Google exchange and email steps separately. |

To find slow API calls in Tempo, use `{ resource.service.name = "trace7" && name = "http.request" && span.route = "api" && duration > 250ms }`. Add `&& span.operation = "login"` inside the braces to narrow the search. Account work can continue after a disconnect. A child marked `incomplete=1` ends at the disconnect and shows only the elapsed portion. Do not infer a rollback from a closed socket.

The [infrastructure trace contract](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/trace7/monitoring.md#traces) covers typed diagnostic fields and child spans. Use the matching release and time window in **Commands and recovery** when detailed spans are unavailable.

The [release build](../deploy/Dockerfile) runs the Rust [trace tests](../rust/server/src/native/metrics/trace/tests.rs)
and the [server export test](../rust/server/src/native/testdb/hosting/telemetry.rs).
The latter uses real requests, a private PostgreSQL schema and a loopback
OTLP receiver. From `game/` with database settings unset, run

```sh
(cd rust && cargo test --locked -p trace7-server --features native-metrics --bin trace7-server native::metrics::trace::)
RUST_MIN_STACK=8388608 ./postgres run cargo test --manifest-path rust/Cargo.toml --locked -p trace7-server --features native-metrics --bin trace7-server -- native::testdb::hosting::telemetry:: --ignored
```

The database fixture uses the checkout's `.postgres` socket. In a disposable
checkout, stop the cluster you started with `./postgres stop` when finished.

### Rejected writes and reconnects

In **Commands and recovery → Queue and failures**, compare **Rejected writes by reason** with **Failures and queue errors**. The counter runs independently of trace export. Multiple rejected attempts can belong to one player action. This Explore query groups the last hour’s rejections by operation and reason.

```promql
sum by (path, reason) (
  increase(trace7_websocket_write_rejections_total{job="trace7-game",cluster="trace7-production"}[1h] anchored)
) > 0
```

The [counter](../rust/server/src/native/metrics.rs) separates `move`, `solo`, `rewind` and `abandonHeist`. Less frequent operations and reasons outside each operation's fixed list use `other`. For individual attempts, search Tempo for `{ resource.service.name = "trace7" && name = "ws.command" && span.kind = "write" && span.outcome = "rejected" }`. Inspect `operation`, `rejection` and `error_type`. Checks without a specific rejection code use `validation`. A rejected solo start can have `solo_mode` even when no match exists. Browser decoding failures count under the read operation `boardDecodeFailure` and have their own [diagnostic](#reproducing-a-failure).

To check recoveries, replace the outcome condition with `(span.reconnect = "retry" || span.write_result = "replayed")`. A retry with `write_result=committed` applied the request after reconnect. A replay returned a saved receipt. Successful command retries omit player and match identifiers. Check [live board recovery](#did-a-player-lose-a-live-board) separately.

### Slow game commits

In **Commands and recovery → Queue and failures**, compare **Slow database commits** with **Slow move commands**. The commit histogram measures each game write's wait for PostgreSQL to acknowledge `COMMIT`, including bot turns and failed commit attempts. Reads, receipt replays, account transactions, maintenance and writes rolled back before commit stay out. The histogram has no per-operation labels. In Explore, subtract the 100 ms bucket from the total to count longer waits over a window.

```promql
sum(increase(trace7_postgres_commit_duration_seconds_count{job="trace7-game",cluster="trace7-production"}[1h] anchored)
  - ignoring (le) increase(trace7_postgres_commit_duration_seconds_bucket{job="trace7-game",cluster="trace7-production",le="0.1"}[1h] anchored))
```

With tracing enabled, a game commit taking at least 100 ms selects its enclosing request or background job for export. Search Tempo for `{ resource.service.name = "trace7" && span.slow_commit = 1 }` and inspect the `db.commit` child. Its duration includes the network round trip and time waiting for the game runtime to resume. The server acknowledges the commit without waiting for the probe.

The [Rust observer](../rust/server/src/native/metrics/trace/probe.rs) opens
one independent read-only connection per traced server on demand after
a commit reaches 100 ms. It samples `pg_stat_get_activity` for the same
database, role, PostgreSQL server incarnation and writer process. The
statement timeout is 150 ms. Connection setup and the query share a 300 ms
deadline. An overlapping probe returns `busy` immediately. After a timeout
or failure, the observer discards its connection and can reconnect on the
next slow commit. The first slow commit may finish while the connection is
opening, leaving a `pending` sample. Only allowlisted built-in wait names
can appear. An omitted wait name is inconclusive.

| `commit_probe` | Interpretation |
| --- | --- |
| `active` | PostgreSQL was still processing this commit. `server_us` gives its age at sampling. Check `wait_event_type` and `wait_event` for a built-in wait such as `IO` and `WALSync`. A single sample cannot establish how long that wait lasted. |
| `finished` | PostgreSQL had already returned to idle. Compare its elapsed `server_us` with the span duration to investigate response delivery or runtime scheduling. |
| `other` | No matching commit was visible to the probe. |
| `late`, `pending` | The write returned before the timer ran or before the observer finished, respectively. |
| `busy`, `unavailable` | Another probe was in flight or the observation failed, respectively. |

`probe_lag_us` measures how late the game ran the timer. `probe_elapsed_us` covers the sample query and any observer reconnection. The trace excludes SQL, backend IDs and observer errors. Check `write_result` separately for the transaction outcome.

When the probe times out, match the timestamp and statement in the PostgreSQL log to the writer or observer before counting a failed write. Compare the interval with checkpoint start and end times, storage latency and other requests on the same replica. A game thread that accepts new requests while a commit waits was still scheduling work.

### Reproducing a failure

Search for failing roots with `{ resource.service.name = "trace7" && span.trace7.synthetic = nil && (span.outcome = "error" || span.outcome = "rejected" || span.outcome = "disconnected" || span.delivery_failure = 1 || (status = error && (name = "game.job" || name = "http.request"))) }`. Narrow to a command with `&& span.operation = "move"`. A disconnected command with no dispatch step may have been queued when the socket closed. Check the write result before assuming a retry is safe.

#### Rust reports and recorded positions

In a read-only operator session, bind the report number to `$1`.

```sql
SELECT created_at, reporter, context->>'release' AS release,
       context#>>'{position,match}' AS match_id,
       context#>>'{position,branch}' AS branch,
       context#>>'{position,step}' AS step
FROM bug_reports WHERE id = $1;
```

In Tempo, start a few minutes **before** submission. The report form can
refer to an earlier board. Substitute the returned game and reporter keys
in this TraceQL query. Omit the reporter condition to include both seats.

```traceql
{ resource.service.name = "trace7" && name = "ws.command" && span.match_id = "GAME_ID" && span.user_id = "REPORTER" }
```

* `match_id` is the verified game ID from a seat lookup or an authorized
  watch on the socket. Before verification, a well-formed requested ID only
  yields `match_lookup`, the first 20 hex digits of its SHA-256 digest.
  A room invitation or a replay key can look exactly like a game ID.
* Rust uses `bug_reports.reporter` for `user_id`. This is the lowercase hex
  SHA-256 of the UTF-8 string `bug-report:` followed by the authenticated
  owner. Guest owner values can sign retry receipts. A registered player
  can retain a former guest owner. Keep raw owners out of both paths.
* Compare `requested_revision` and `requested_branch` against
  `match_revision` and `match_branch` before the command changed the game.
  Use `native_steps.id = match_id` and `native_steps.rev = match_head` to
  locate a retained native checkpoint. A revision can change without a new
  step. Check `rewind_to` and any recognized `move_action` control.
* Confirm the operation, release, write result and delivery status.
  A committed command can fail during delivery. A trace can cover another
  tab on the same seat. A nearby timestamp alone cannot identify a game.
  Neither a successful command nor an absent trace proves what the player
  saw. Earlier Rust releases lack these keys.

A live board can be saved correctly and still fail in the browser. Follow
`trace7_websocket_operation_duration_seconds_count{path="boardDecodeFailure"}`
by release and inspect the client rejection in Tempo.

```traceql
{ name = "ws.command" && span.operation = "boardDecodeFailure" && span.rejection = "client_decode" && span.delivery_failure = 1 }
```

The browser sends the match ID and revision once per connection if a board
push or watch reply fails to decode. This includes read-only recordings
opened with a watch. The server counts the first report matching one of
that socket's four most recent board stamps. It acknowledges other notices
without counting them as board failures. This confirms an attempted delivery.
The client reports the failure, and a successful move can precede it.
Reproduce the named revision through the live decoder and reopen it in a
fresh browser. The game can advance while the tab still shows the older
position. The browser sends no log, exception, card data or action key in
the notice. Older builds and disconnected clients can miss this signal.

To watch for reports separately from errors, follow
`trace7_websocket_operation_duration_seconds_count{path="reportBug"}`
by release. Verify new records in `bug_reports`. Attempts include retries
and rejected submissions. Never use individual keys as Prometheus labels.

### Sampling and delivery

Decisions use completed timings. The game selects every command with a handler error, over 250 ms of handling or over 100 ms of queue wait, plus every validated `history`, `log` and `rewind` request. It selects every rejected or disconnected recognized game operation, failed post-commit delivery, reconnect retry and receipt replay. A game commit of at least 100 ms also selects the enclosing command or job.

For automatic opponent turns, `game.job` reports database or pool failures as `database` and decision or application failures as `opponent`. If the socket disconnects or the session expires, the server cancels the timer and discards uncommitted game events. Cancellation alone generates no error span. Check `ws.close` and `ws.reconnect` for connection recovery. A socket can own timers for several games, so its last visible board cannot identify which timer was cancelled.

The game also selects socket closes, linked reconnects and exceptional
board acknowledgements for the
[recovery summary](#did-a-player-lose-a-live-board). Older clients can lack
the board acknowledgements and reconnect links needed for attribution.

The game selects all 5xx and aborted HTTP requests and non-health HTTP requests over 250 ms. Other health probes are skipped. Rust keeps one example per quick hello rejection reason per batch while capacity allows. Malformed command rejections and HTTP 4xx responses have a 1% sample rate. Other traffic has a 0.5% sample rate. Use Prometheus for traffic volume and percentiles because these traces deliberately favor slower requests.

Set the full `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`, a lowercase UUID `POD_UID`,
positive `GAME_RELEASE_NUMBER` and `deployment.environment.name=production`
in `OTEL_RESOURCE_ATTRIBUTES`. The metrics endpoint is independent.
Only failed commands carry command reproduction details. Private connection
traces can include socket correlation keys and verified match IDs.
Keep credentials, headers, raw commands, SQL and private
links out of traces. Inspect a trace before sharing it.

Each request can contribute up to 32 spans. A `truncated=1` root indicates omitted child spans. Every five seconds the exporter can send one batch of up to 256 spans (512 KiB). Ordinary samples leave 64 spans free. Rejected or disconnected writes, retries, replays and slow commits can use the first 32 of those. The last 32 are reserved for errors and failed deliveries. At most one batch can be in flight while the next fills. Full queues discard whole traces. Exports have a 1.8-second deadline and no retries.

During a rolling restart, the exporter stays up until the last WebSocket
closes and the HTTP tasks finish. That lets the retiring server report
late close handshakes and the final connection count. Traces and metrics
flush in parallel for up to 400 ms within the six-second shutdown deadline.
If the deadline expires or the collector stalls, the last observations
can still be missing. Check the new server’s signed reconnects and board
acknowledgements when assessing player impact.

### Is Tempo caught up?

Open [Trace delivery](https://grafana.home.penguintoast.net/d/trace7-traces) at the time of the incident. The first row shows the last poll at the end of the range. The second row counts observed events over the whole range. Game totals include all releases because the mini shares a single delivery cursor. Check a real trace in Explore after each rollout.

| What you see | How to interpret it |
| --- | --- |
| Failed, stale or unknown | Inspect **Pull failures** and **Time since source status**. The mini polls every 15 seconds and Prometheus scrapes every 30 seconds. After 90 seconds without fresh status the backlog gauges go blank. A missing age is unknown even if the source reported a batch count. |
| Growing backlog | Check **Oldest pending** and **Limited polls** together. Age measures time since enqueue in the cloud. The two-minute amber and ten-minute red thresholds are visual cues. **Any limit** counts each blocked poll once, even if several budgets ran low. Older polls can show a wait without a reason. The mini resumes with the whole batch when it has enough credit. |
| Spans arriving faster than the refill | Compare the five-minute accepted rate with the current refill of about 91 spans/minute. An 8,192-span burst supports short spikes. The budget counts examined spans and reserves 512 up front. Accepted spans exclude filtered and rejected spans. This chart cannot measure the remaining balance. |
| Gaps despite an OK poll | Expand **Game exports and delivery failures**. Export issues count sampled traces. Batch loss counts whole batches discarded or missed. Span loss counts individual spans filtered or rejected. These totals have different units and cannot be added. Some source restarts lose data without an observable sequence gap. |

Game export success means the cloud collector acknowledged the batch. Accepted spans count Tempo acknowledgements recorded in the mini’s checkpoint. A retry after a crash can redeliver the same IDs. The cloud buffer can retain already delivered batches. Its size measures neither pending bytes nor Tempo disk usage.

The [puller runbook](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/kubernetes/apps/trace7-monitoring/probes/README.md#diagnose-lag-on-the-raw-prometheus) covers storage checks and budget changes. The reference line uses the configured 131,072 spans/day even on historical ranges. Update it if that limit changes. Byte and fetch budgets also refill continuously. Producer sampling remains independent.

## PostgreSQL storage and backups

[PostgreSQL](https://grafana.home.penguintoast.net/d/trace7-postgres) opens on the last day. Check **Storage sample** before comparing row estimates with file sizes.

- **PostgreSQL disk available** and **Disk free** show the space available for writes on the volume. WAL and other files affect this headroom. Space PostgreSQL can reuse internally is already allocated on disk.
- **Allocation and live data** compares database files with estimated live rows. Replay steps are a subset of live game data. Indexes, system catalogs and overhead also contribute to allocation.
- **Reusable space and dead rows** separates free space within each table and its out-of-line storage (TOAST) from old row versions that vacuum can reclaim.
- **Storage change · 24h** subtracts yesterday’s reading from each current reading. Disk consumed uses the drop in available bytes, so a positive value means less headroom. Missing endpoints and volume resizes leave gaps in the affected series. Allow a day of history for new metrics. A burst of WAL or a cleanup can make one day's change a poor forecast.
- **Table storage at range end** shows each table’s allocation and its change since yesterday, including indexes and TOAST. Live, reusable and dead bytes exclude indexes. File sizes come from `trace7_postgres_bytes`. The database total excludes WAL and external backups. A dash means the source lacks a measurement for that table. Move the range end to inspect an earlier snapshot.
- **PostgreSQL memory and file cache** splits container usage into working set and inactive file pages. The kernel can reclaim cache under pressure. The working set may still include active file cache.
- **PostgreSQL memory pressure · 5m** measures how often memory contention blocked work. The time when all active tasks stalled is included in the time when at least one stalled. Look for sustained pressure alongside rising database latency. Both charts use the worker’s independent samples and omit readings older than 90 seconds.

The [infrastructure sampler](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/trace7/monitoring.md#investigate-postgresql-storage) runs [pgstattuple_approx](https://www.postgresql.org/docs/16/pgstattuple.html) every 15 minutes using the backup identity. The game needs no monitoring grants. The PostgreSQL dashboard sums the `heap` and `toast` components of `trace7_postgres_pgstattuple_*` from `job="trace7-probes"`. The replay series tracks `native_steps`. Historical ranges also count `steps` until its retirement. These measurements exclude indexes. Live and reusable estimates use the visibility and free space maps and can change after vacuum.

If the estimates disappear, check **Database and backup checks** for gaps or a stale storage sample. In Explore, check `up{job="trace7-probes",cluster="trace7-production"}` and `trace7_postgres_pgstattuple_sample_fresh`. A failed scrape or a sample older than 35 minutes leaves a gap. Daily growth requires fresh readings at both ends. For longer trends, use the long-term Prometheus data source in Explore. It receives the probe metrics every five minutes.

Each instrumented game replica samples database and table file sizes after cleanup at most once every five minutes, including indexes. To inspect native storage in Explore, query `trace7_postgres_bytes{job="trace7-game",cluster="trace7-production",component=~"native_(steps|matches|rooms|bootstrap|archives)"}`. Compare the latest value by component across replicas using `max`. Summing replicas would count the same files repeatedly. The exporter drops file sizes older than ten minutes. Panels take the maximum across replicas at each endpoint and exclude replica samples older than 90 seconds.

### Storage checks during the Rust rollout

The game publishes file sizes. A separate infrastructure probe publishes
live, dead and reusable row estimates. The **Storage sample** check compares
the two sources for `native_steps`, `native_matches`, `native_rooms`,
`native_bootstrap` and `native_archives`. A recently reported file with no corresponding
live estimate makes the sample **Stale or partial**. Aggregate estimates have gaps until
the sampler covers the tables. The per-table view still shows the available
file sizes and individual estimates.

1. Before schema 29, confirm the infrastructure sampler can handle both
   versions. Resolve optional tables with `to_regclass`. Use the same labels
   for the heap and its TOAST data.
2. After retirement, verify that the game reports 16 table sizes plus the
   database total. The `steps`, `decisions`, `matches` and `rooms` components
   disappear once earlier replicas expire. The `archived_matches` view uses
   the existing `native_archives` heap. The sampler must skip the retired
   `puzzle_snapshots` table too.
3. Compare `trace7_postgres_bytes` by `component` with
   `trace7_postgres_pgstattuple_approx_live_tuple_bytes` by `table` in
   Explore. Allow a full 15-minute probe cycle. Check series presence even
   for empty tables. Byte values differ because file sizes include indexes
   and free space.
4. Check the **PostgreSQL** and **Service health** dashboards for a fresh
   sample, then verify `native_steps` and `native_archives` under **Table
   storage at range end**. Archives contain whole games and rooms. They
   count toward live data and stay outside the replay steps series.
   **Storage change · 24h** spans the removal of duplicate storage for the
   first day and requires fresh samples at both endpoints.

## What are players and bots experiencing?

[Gameplay and AI](https://grafana.home.penguintoast.net/d/trace7-game) opens on the last day across all releases. **Release** filters by the build that emitted the event. A match can start on one build and finish on another. Use the table filters and sort by sample size before comparing results.

The [gameplay counters](../rust/server/src/native/metrics/game.rs) group starts by mode alone. First finishes use the difficulty at the finish. [Unfinished Adaptive games](../rust/server/src/native/matches/bot.rs) resume at Medium, so their finishes can count toward Medium on a later build. Previously completed results retain their original difficulty. **AI difficulty** filters AI failures, skirmish results, think time and workload. Select `neural` for experimental admin skirmishes. The **Neural policy** section always shows this difficulty.

| Measure | What counts |
| --- | --- |
| Starts and finishes | New tables and first finishes within the window. A finish can come from an earlier start. Reopening a finished game preserves its original result in telemetry. Lesson free play remains a lesson. |
| AI win rate | Bot wins divided by non-conceded skirmish finishes for each AI seat and selected difficulty. Concessions appear separately. A cohort with only concessions has no win rate. |
| Faction win rate | Corp wins divided by non-conceded finishes with both factions known. Skirmish pools difficulties and AI seats. Multiplayer has its own rows. Both pool deck formats and card pool versions. |
| Decisions and runs | Committed choices and run outcomes, including branches later rewound. Multiple choices can belong to a single click action. Remotes share one category. |
| Match time and rounds | Wall time through first finish, including time offline, and Corp turns begun. Both include concessions. |
| AI workload | `trace7_ai_attempts_total` counts unscripted choices, including attempts that never commit. The separate think-time histogram excludes pacing, queue wait and storage. Pauses can also come from quota or database failures. |
| First endings | Heist distinguishes project scored, job complete, bonus secured and lockdown. Older builds grouped these under alternate. |

Production win rates reflect the people, decks and formats actually played. Player skill, repeated games by one player, rewinds, early concessions and small samples can all affect them. Use controlled self-play to investigate a suspected imbalance.

### Did the latest Neural policy load?

Expand **Neural policy** in Gameplay and AI. **Neural weights by replica**
shows replicas with a revision sample less than 90 seconds old at the end
of the range. Compare `trace7_neural_revision_timestamp_seconds` with the
manifest revision. A zero means the replica has no loaded policy. An absent
row can mean stale telemetry. Check the release filter and the Gameplay feed.

**Check age** measures the time since `trace7_neural_last_success_timestamp_seconds`.
The server checks every five minutes, including when a revision stays unchanged.
No successful check leaves the cell empty. The process counters
`trace7_neural_loads_total` and `trace7_neural_failures_total` count successful
installations and failed checks since startup. A failure leaves an already
loaded policy in service. Investigate increasing failures or check ages over
ten minutes even if a revision is present.

## Missing data and estimates

The game starts a best-effort OTLP export before serving requests, then exports every 10 seconds. Bounded histogram streams start with zero count, sum and buckets. Rust constructs [empty histogram series](../rust/server/src/native/metrics.rs) directly. Startup never waits for monitoring. Requests before Prometheus sees the baseline, work after the last export before a crash and old releases without a baseline can still be undercounted. There is no backfill.

Histogram queries use [anchored range selectors](https://prometheus.io/docs/prometheus/latest/querying/basics/#anchored) on each series before combining replicas. They use observed endpoint differences with counter reset handling, so the bucket, sum and count changes share the same sampling convention. The endpoints are scrape observations, not exact request timestamps. Other counters using ordinary [increase](https://prometheus.io/docs/prometheus/latest/querying/functions/#increase) can still have fractional estimates because Prometheus extrapolates to the window edges. Displayed counts are rounded. Medians and p95 use bucket interpolation.

### Scrape budget

The [exporter](../rust/server/src/native/metrics/otlp.rs) groups HTTP latency by route and status class. Use `trace7_http_requests_total` for counts by method. Keep command outcomes on the coarse histogram. The operation histogram uses only [allowlisted command names](../rust/server/src/native/metrics.rs), `hello` and `invalid`. Keep raw URLs, player and match IDs, card names and error messages out of metric labels.

Before adding a command, label, bucket or replica, run the [collector
test](../rust/server/src/native/metrics/tests/collector.rs) from `game/rust`.
It populates every [storage component](../rust/server/src/native/metrics/storage.rs)
and budgets for two replicas plus 200 samples of headroom.

```sh
cargo test --locked -p trace7-server --features native-metrics two_native_replicas_fit_the_prometheus_rollout_limit -- --nocapture
```

Count each counter or gauge series once. For each histogram series, count
the finite buckets, the overflow bucket, the sum and the count. One more
WebSocket operation currently costs 17 samples per replica.

Check the live peak against the [raw Prometheus scrape limit](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/kubernetes/apps/prometheus/raw-prometheus.yml). In Grafana Explore, select the raw Prometheus data source and run this during or just after a rollout.

```promql
max_over_time(scrape_samples_post_metric_relabeling{cluster="trace7-production",job="trace7-game"}[10m])
```

During the release 279 rollout, Prometheus counted 3,013 samples after filtering in steady state and 6,013 while the two releases overlapped. The previous limit of 6,000 dropped six complete scrapes. The 7,000 limit leaves room for 987 more samples at that peak.

With 16 storage components plus the database total, the native exporter
budget is **3,348 raw samples per replica**. Neural accounts for 52 of these,
including 32 think-time histogram samples and 12 skirmish finish cohorts.
Two replicas use 6,696 samples. Allow another 200 for collector overhead,
leaving 104 below the limit.
During rollout, verify actual series counts and response size with the
collector, especially while an earlier release is present.

Compare the peak with `up{cluster="trace7-production",job="trace7-game"}` over the same interval. Check the 2 MiB response limit separately. A third process identity during the collector’s 90-second expiry interval can exceed the sample budget.

## Verify after rollout

Dashboard publication and game deployment run independently. A dashboard receipt confirms that Grafana serves the definitions. Update the [raw scrape](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/kubernetes/apps/prometheus/raw-prometheus.yml) before the [collector](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/trace7/kubernetes/otel-collector.yaml). The game owns metric types and bounded label values. The collector keeps a single list of game label names. New `trace7_` metrics can reuse them. Reserve `trace7_container_` and `trace7_postgres_filesystem_` for the worker and disk receivers. Size the scrape for overlapping releases because exceeding a scrape limit drops the entire response. Select a window covering the new release.

1. Confirm the serving release, fresh connection samples and green Gameplay feed and Storage sample in Service health. Check upgrades and closes around a reconnect.
2. In Gameplay and AI, select that release. After a few scrapes, start a skirmish, play a few turns and finish it. Check for a start, choices, AI timing and a first finish. Conceding should only add to the concession column in the AI results table.
3. In Commands and recovery, select the same release. Check queue occupancy during play. Reopen an active save and compare `cached` and `cold` in **Restore attempts**. Open its rewind picker across several scrapes. Look for `history` in the operations table and compare steps and duration in **History and log reconstruction**.
4. If the release is visible but no gameplay data arrives, inspect `trace7_matches_started_total{job="trace7-game",cluster="trace7-production"}` in Explore. Check the collector’s shared label list, the `service_version` label and the scrape sample count.
5. In **Traces**, check that recent polls succeeded, backlog clears and the accepted span count advances during sampled traffic. Inspect the loss totals for the rollout window and find a real request from the serving release in Tempo.

For a Rust rollout, confirm `trace7_pool_capacity` on each new replica with
`component="account"`, `"game"` and `"archive"`. Verify that the collector
preserves `component` and that the previous release still has queue and
command data. Confirm the two-minute pressure indicator clears after a
backlog drains. Check both [scrape limits](#scrape-budget) during overlap.

## Refactor the dashboards

Put one JSON definition per dashboard directly in the [dashboards directory](dashboards/). CI publishes the complete set to the **Trace Seven** folder. Add a file to create a dashboard, or remove it to retire that dashboard. To keep a dashboard's URL when moving panels or renaming its file, keep its `uid`. Removing all definitions deliberately clears the managed set. Keep the directory's tracked `.gitattributes` file so CI can verify that checkout succeeded.

Give each dashboard a unique title and a unique UID starting with `trace7-` (40 characters maximum). Use lowercase ASCII letters, digits, underscores and hyphens for filenames and UIDs. Start filenames and UID suffixes with a letter or digit. Filenames, including `.json`, can be up to 120 characters. Dashboard links use `/d/<uid>` for a dashboard in the same set.

The publisher discovers the dashboards on each run. Each file can have up to 48 panels including rows and 128 KiB of UTF-8 JSON. All source files plus their filenames share a 400 KiB budget to fit the publication and rollback data in Kubernetes. Run `python3 -B game/monitoring/publish_dashboards.py check` before pushing. A successful CI receipt covers the exact filenames and contents and reports Grafana's version for each file.

Keep each collapsed row’s panels inside its `panels` array. Each results table uses one instant query and Grafana’s grouping-to-matrix transformation. Keep one numeric value per row and column pair when editing a table. [Grafana transformation reference](https://grafana.com/docs/grafana/latest/visualizations/panels-visualizations/query-transform-data/transform-data/#grouping-to-matrix)
