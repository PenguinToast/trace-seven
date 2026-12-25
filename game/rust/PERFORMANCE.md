# What gets faster in Rust

## Native engine

The [two-seat benchmark](matchBench.mjs) runs the Rust engine in the
server process. Node drives two WebSocket clients, checks the same deal
after restart and times recovery, log reads and replay delivery. The
paired results below record earlier comparisons. To compare new changes,
run the same commands on each revision under similar load.

From `game/`, build the release server and use the checkout’s private
PostgreSQL cluster.

```sh
cargo build --manifest-path rust/Cargo.toml --locked --release -p trace7-server
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/matchBench.mjs 6 100 smart --board
env -u DATABASE_URL -u TEST_DATABASE_URL ./postgres run node --experimental-strip-types rust/matchBench.mjs 6 100 manual --board
```

### Reading a long game · December 25, 2026

Twelve pairs of runs alternated the order of release 311 and the updated
reader after a warm-up pair. Fresh local Rust processes opened PostgreSQL
14 clones of the same two-player Starter game. Both builds used the same
compiler and release profile. Timings include WebSocket delivery and JSON
decoding. The replay restoration row also includes the browser decoder.
They exclude screen rendering.

Both seats watched the saved opening. Each of the next 40 moves waited
for both boards and the sender's receipt. A clone at decision 270 supplied
the logs and rewind history. The seek requested revision 248 with 247 as
context after loading the recent log. A rewind to step 11 required the
other player's approval. Another clone added a concession for replay.

| Local median (ms) | Release 311 | Updated reader |
| --- | ---: | ---: |
| First watch, both seats | 6.50 | 6.26 |
| Live update, both seats and receipt | 7.37 | 7.65 |
| Watch at decision 270 | 7.87 | 7.72 |
| Recent log, 64 steps | 18.24 | 9.98 |
| Earlier log, 207 steps | 46.07 | 25.36 |
| Seek one log step | 4.01 | 2.85 |
| All structured log captions | 51.66 | 26.12 |
| Rewind history | 41.72 | 16.15 |
| Propose rewind | 11.98 | 11.34 |
| Approve rewind | 14.27 | 12.93 |
| Seat replay, gzip v3 | 64.67 | 38.28 |
| Seat replay including restoration | 92.31 | 64.68 |

Both viewers' boards, log entries, history, decoded replays and rewind
results matched. The history, replay and log reads improved in all 12
pairs. Live update timings had a small mixed change. Across 480 moves per
build the median rose 0.28 ms and p95 fell from 11.32 to 11.06 ms. First
watch p95 fell from 7.48 to 6.69 ms. These measurements do not predict
production network latency.

### Paired Starter games with parent deltas

On December 23 the release server used a single opening, authenticated
parent-relative patches, a causal journal and an in-memory cache. The
native schema sets `toast_tuple_target` to 4,096 bytes on `native_steps`.
These are end-to-end measurements of the two implementations, including
their databases and transports. They do not isolate the effect of a codec.

The original comparison used six process pairs per mode, with two signed
WebSocket clients per server and a disposable PostgreSQL schema. The
TypeScript implementation ran on Bun. Rust ran the rules in the release
server. Fresh openings used the same room, deck and ready requests with
independent shuffles. For restart and moves the two servers reopened the
same deal. The starting server alternated between pairs. The script
compared decision seats, phase, turn, installed cards, counters, hands,
discards and scores before continuing.

The board policy installed cards, took credits, rezzed cards when available
and ran undefended centrals. Each pair played 100 moves and conceded.
Ready runs from the last ready request through inspection and both watches.
Opening resume measures both watches after a restart. The first three timing
columns are medians of six games. Each warm column uses 480 moves per row,
excluding the first 20 moves per game. Ack ends when the sender receives
confirmation. Delivery ends when the acknowledgement and both updated seats
have arrived. Timings are in milliseconds and exclude browser rendering.

| Timing | Server | Ready to first board | Opening resume | First move | Warm ack | Warm delivery | Warm p95 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 17.979 | 12.859 | 11.331 | 3.849 | 3.913 | 5.494 |
| Smart | Rust | 5.105 | 6.607 | 2.704 | 1.873 | 2.289 | 3.150 |
| Manual | TypeScript | 18.337 | 13.108 | 11.432 | 3.304 | 3.372 | 5.708 |
| Manual | Rust | 4.994 | 6.592 | 2.667 | 1.578 | 1.860 | 2.583 |

Median warm delivery was 1.71× faster in Smart and 1.81× faster in manual.
The clients checked recovery for both seats and downloaded both replays.
The next table gives median milliseconds and total bytes for six games
including opening and terminal positions. Relation size includes the step
table, auxiliary storage and indexes. It excludes the account, room and
match tables, WAL and backups.

| Timing | Server | Restart | Recovery | Log seek | Replay | Frames | Relation |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 488.195 | 34.788 | 20.095 | 35.299 | 435,688 | 884,736 |
| Smart | Rust | 65.191 | 10.958 | 1.844 | 20.033 | 164,131 | 540,672 |
| Manual | TypeScript | 481.069 | 32.134 | 18.940 | 27.036 | 323,210 | 786,432 |
| Manual | Rust | 64.164 | 10.270 | 1.595 | 12.427 | 141,254 | 540,672 |

Frame payloads fell by 62.3% in Smart and 56.3% in manual. Physical space
fell by 38.9% and 31.2%. Short isolated tables magnify page allocation
costs. These local results cover a narrow two-player workload. They do
not predict production capacity or AI performance. Separate benchmark runs
use different deals, so compare the two servers within each run.

### Isolating a blocked writer

The [lock regression](checkContention.mjs) holds a real PostgreSQL lock,
submits ten contending writes from separate clients, then submits a legal
move on another table. The harness releases the lock after verifying the
unrelated commit and both private deliveries, or after a 1.5 s deadline.
It also checks the retry receipt, revision, stale writes and seat disclosure.
The account and receipt cases use one authenticated owner across tabs.
The ten-table variants spread the same owner's writes across ten games.

On the local Mac, each TypeScript case had one waiter in PostgreSQL and
stalled in the server queue. The earlier Rust build occupied all eight game
leases with blocked writers. [Local admission](server/src/native/admission.rs)
now queues by authenticated owner and verified match before acquiring a
lease. Each Rust case had one waiter in PostgreSQL and the unrelated move
committed and reached both seats while the lock was still held. The SQL
locks still enforce correctness across replicas.

| Held lock | Tables competing | TypeScript (ms) | Rust before admission (ms) | Rust with admission (ms) |
| --- | ---: | ---: | ---: | ---: |
| Match row | 1 | 1569.1 | 1523.5 | 6.7 |
| Account | 1 | 1533.6 | 1514.2 | 12.2 |
| Retry receipt | 1 | 1535.2 | 1543.4 | 8.4 |
| Account | 10 | 1585.6 | 1548.2 | 6.3 |
| Retry receipt | 10 | 1574.1 | 1529.5 | 5.6 |

Each number is one send-to-slower-seat sample. The harness imposed the
stall, so these times establish isolation only. The automated assertion is
about ordering against lock release. Eight *independent* slow transactions
can still saturate a pool. Monitor admission, lease and lock waits separately
in [Commands](../monitoring/README.md#database-contention).

For the lock and mixed-load checks, build the release server above and the
initializer below. Run from `game/` with PostgreSQL tools on `PATH` and
connection settings unset. Each check creates a private local cluster.

```sh
cargo build --manifest-path rust/Cargo.toml --locked --release -p trace7-database --bin trace7-init
env -u DATABASE_URL -u TEST_DATABASE_URL node --experimental-strip-types rust/checkContention.mjs
```

In a separate [instrumented run](../monitoring/README.md#check-contention-metrics-locally)
the loopback collector received all seven duration histograms. Across
five cases, 32 of 71 write admissions exceeded 10 ms. None of the 489 game
pool waits or checkouts did. Both ten-table cases had nine admission waits
over 10 ms and one blocked database writer. The unrelated move reached
both seats in 1.6–8.3 ms. Counts include stale requests and retries.
The stages overlap, so summing their durations would overstate latency.

### Replay, reconnect and opponent load

The [mixed workload](checkMixedLoad.mjs) uses a fresh local PostgreSQL
cluster for each run. It times 72 foreground moves after 12
warmups. It repeats the same sequence during six concurrent downloads
of a 182-position replay, three requests from a paused reader, a cold
reconnect 180 steps deep, a Hard opponent turn and 72 moves at another
table with six spectators. Both games, all six readers and the opponent
made progress during foreground play. The paused socket resumes afterward.
The test verifies the two hands on reconnect, a choice signed before
restart, spectator masking, identical replays and immutable saved rows.

```sh
env -u DATABASE_URL -u TEST_DATABASE_URL node --experimental-strip-types rust/checkMixedLoad.mjs --pairs 2
```

In the original comparison, the first pair ran TypeScript first and the
second ran Rust first. Times are milliseconds to the slower seat. With
72 observations p99 equals the maximum. CPU includes server work through
the end of the concurrent batch.
RSS is the server process at the end of that batch, excluding PostgreSQL.

| Pair | Server | Idle p95 | Loaded p50 | Loaded p95 | Loaded max | Loaded moves/s | Cold rejoin | CPU ms | RSS MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | TypeScript | 6.45 | 8.82 | 23.83 | 31.08 | 90.66 | 36.59 | 1,220 | 414 |
| 1 | Rust | 3.33 | 2.29 | 12.43 | 24.40 | 299.66 | 24.64 | 410 | 89 |
| 2 | Rust | 2.17 | 2.42 | 5.21 | 49.74 | 269.27 | 48.87 | 440 | 89 |
| 2 | TypeScript | 4.54 | 6.64 | 18.32 | 25.19 | 113.16 | 34.40 | 1,100 | 402 |

Rust delivered 2.38–3.31 times as many foreground moves per second in
these two pairs. The last active replay reader finished after 81–90 ms
on Rust and 195–204 ms on TypeScript. The worst Rust delay and cold
reconnect were slower in the second pair. Both samples are from a shared
development Mac with variable background activity. Treat them as a
reproduction workload and check queue, pool and lock spans on the target
hardware before setting latency objectives.

### Concurrent games and reconnects

The [socket driver](../bench/socketThroughput/README.md) starts the Rust
server on a disposable PostgreSQL cluster with two authenticated owners
per table. After four warmup moves per game it measures ten more, restarts
the application, reconnects the owners and measures the first move and
four subsequent moves. The database and operating system caches stay warm.
Six pairs reconnect at a time to respect handshake limits. All tables
participate in each move wave.

The historical comparison matched all 676 paired gameplay traces in both
run orders. Across both servers, 25,688 moves produced 25,688
acknowledgements and 51,376 owner updates. All 1,352 pairs rejoined.
There were no failures or skipped commands. This comparison covered
selected actions and board facts in early starter-deck games. It did
not cover every payload field or every deck.

Each cell lists **TypeScript / Rust**. Warm throughput divides the total
number of completed moves by the combined wall time of the two warm
segments. The p95 ranges show each order's result in milliseconds to the
slower seat. Rejoin includes sign-in and receiving both boards.

| Mode | Tables | Warm moves/s | Warm p95 | Rejoin p95 | First move p95 | Resumed p95 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Smart | 1 | 118 / 386 | 6.4–31.3 / 2.6–5.6 | 31.2–75.5 / 12.3–22.8 | 16.4–22.6 / 3.4–5.4 | 8.1–9.8 / 3.5–4.3 |
| Smart | 8 | 270 / 2,097 | 32.0–39.9 / 4.1–4.8 | 82.1–85.4 / 19.2–22.8 | 46.8–50.2 / 6.4–7.5 | 30.3–33.9 / 5.0–5.3 |
| Smart | 32 | 278 / 2,123 | 105–286 / 18.8–21.9 | 87.1–88.9 / 20.4–25.6 | 138–158 / 16.1–16.2 | 117–183 / 15.2–17.5 |
| Smart | 128 | 161 / 1,561 | 872–2,287 / 90.0–215 | 330–341 / 37.1–40.2 | 727–892 / 79.1–98.4 | 994–1,139 / 64.3–78.1 |
| Manual | 1 | 208 / 158 | 6.3–7.6 / 2.2–19.7 | 36.9–37.4 / 11.4–20.8 | 13.6–15.0 / 3.4–9.2 | 6.6–7.4 / 2.8–7.1 |
| Manual | 8 | 242 / 1,529 | 41.4–60.6 / 4.6–13.4 | 76.5–83.0 / 19.9–61.7 | 39.2–53.0 / 4.7–8.0 | 43.0–46.8 / 4.3–6.1 |
| Manual | 32 | 372 / 1,968 | 102–111 / 16.9–25.2 | 83.3–85.3 / 24.8–27.4 | 91.6–103 / 16.6–28.0 | 87.9–125 / 11.9–22.3 |
| Manual | 128 | 251 / 2,100 | 545–622 / 64.9–83.3 | 301–303 / 26.4–36.2 | 539–684 / 50.3–57.2 | 581–689 / 59.3–61.4 |

At 128 tables the game pool had eight connections. The server processes
used the following resources during the warm segment. CPU time per move
excludes the client and PostgreSQL. RSS is the higher of the two readings
at the end of each segment, so transient peaks can be higher.

| Mode | Server | p50 ms | p99 ms | Maximum ms | CPU ms/move | RSS MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 690–758 | 893–2,334 | 895–2,337 | 5.25 | 487 |
| Smart | Rust | 61.7–83.7 | 93.4–223 | 98.6–264 | 0.89 | 128 |
| Manual | TypeScript | 471–531 | 554–639 | 557–643 | 3.74 | 559 |
| Manual | Rust | 52.1–64.7 | 69.5–91.1 | 73.1–95.8 | 0.77 | 135 |

The first run exposed excess work during reconnect. Every login or last
logout woke all signed-in lobbies, including rooms that hid that person.
Subscribing each directory to visible seats reduced Rust server CPU per
pair at 128 games from 158 to 6.45 ms in Smart and from 190 to 5.59 ms
in Manual. Reconnect throughput rose from 8.2 to 220.5 pairs/s and from
5.3 to 274.2 pairs/s respectively.

The Mac had 14 logical cores and concurrent development work. One-minute
load varied from 9.6 to 21.1 during the second comparison. Take special
care with a single table, where the p95 of ten moves is the slowest move.
The two single-table Manual runs gave Rust 571.5 and 91.7 moves/s.
The two-round aggregate was slower than TypeScript for that case.
In four separate alternating runs with 48 warm moves per game, all
four traces matched and Rust completed each warm segment faster.
The median rates were 251 moves/s for TypeScript and 491 for Rust.
Rust still had one 22.7 ms outlier. The original delay remains unexplained.
These local measurements cover the presence fix, before the additional
checks that bind a live frame to a game instance.

#### Verification with live frame checks enabled

Repeating just the 128-table workloads in both orders on the final release
build matched all 512 paired traces and completed 19,456 commands across
both engines without errors or skipped commands. Each cell again lists
**TypeScript / Rust**, with latencies in milliseconds to the slower seat.
Compare servers within this run. Host load differed between experiments.

| Mode | Warm moves/s | Warm p95 | Rejoin p95 | First move p95 | Resumed p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Smart | 239 / 2,460 | 594–600 / 60.7–81.3 | 283–1,004 / 21.2–22.6 | 620–2,287 / 57.5–66.4 | 604–828 / 52.5–54.1 |
| Manual | 283 / 2,474 | 505–528 / 77.8–87.1 | 277–283 / 21.9–22.6 | 410–467 / 45.4–48.7 | 482–519 / 44.0–52.8 |

The same release also passed the five blocked-writer cases again. The
unrelated move reached both owners in 1.8–3.8 ms before lock release.

### Checkpoint interval on a fork

A second release-mode PostgreSQL experiment compared two encodings of
the same history. It appended 352 moves, rewound from 256 to 165, and
retained both branches. Each run verified the recovered states and
authorized replay. The relation included 354 rows and their indexes.
Timings below are milliseconds. See the ignored server test
`checkpoint_policy_comparison` for the workload.

| Policy | Full records | Payload bytes | Relation bytes | Append + commit | Cold resume | Warm resume | Random seek p95 | Rewind | Replay |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Opening only | 1 | 74,820 | 163,840 | 0.389 | 1.234 | 0.362 | 1.067 | 1.331 | 23.935 |
| Full after 16 patches | 22 | 130,996 | 237,568 | 0.290 | 0.485 | 0.339 | 0.386 | 1.393 | 24.300 |

Random seeks covered every revision once in shuffled order. The other
columns report medians for 352 appends with a loaded parent and 20 samples
per read operation. The single opening saved 31% of physical space here.
Cold recovery and random seeks cost more. The live server keeps a bounded,
disposable cache of authenticated materialized heads. Longer histories
and production disk latency can change these tradeoffs.

### Complete games in memory

The [sampling harness](sampling/README.md) runs Hard against Hard with
the production rules. On December 23 we compared the release build at
`ef1ee1319` with the optimized engine and policy. Each cell is the median
of three runs of the same 96 seeded games with Smart timing, alternating
which binary ran first. Both binaries used the same compiler and features.
This measures game simulation and decision making. Model inference,
database writes, socket delivery and browser rendering are outside the timer.

| Decks | Workers | Before, games/s | After, games/s | After, decisions/s |
| --- | ---: | ---: | ---: | ---: |
| Starter | 1 | 45.3 | 77.4 | 15,338 |
| Starter | 4 | 156.7 | 268.9 | 53,295 |
| Varied | 1 | 52.7 | 90.9 | 22,131 |
| Varied | 4 | 168.6 | 310.7 | 75,659 |

With one worker and varied decks, the median time spent applying moves
and preparing the next menu fell from 307 to 161 ms per 96 games.
Observation construction fell from 321 to 179 ms. AI decisions fell
from 1,142 to 668 ms and still dominated the total. Host load and thermal
conditions affect these local results, particularly at four workers.

A separate `--audit` run checked both timing modes and both deck sets
at one and four workers. For each workload the original and optimized
binaries agreed on the schedule, typed choices, automatic pass counts,
journal, next policy memory, draw counts and outcomes. Compare these
hashes before and after an optimization on a fixed rules and policy
revision. Intentional rule or policy corrections can change a trajectory.

### Incremental checks

On this checkout, after a warm check from `game/rust/` with
`cargo check --locked --offline -j2 -p trace7-server`, touching
`cards/src/borealis/identity.rs` took 2.52 seconds to recheck the cards,
rules, live and server crates. A subsequent no-change check took 0.13 seconds.
This measures dependency invalidation from an unchanged source file. Linking,
a semantic change and a clean build can each cost more.
