# What gets faster in Rust

## Native engine

The current Rust engine runs in the server process. Only use results from
this implementation when evaluating the migration. The earlier training
prototype had a different card interpreter and save representation. Its
measurements have been retired.

From `game/`, build with `cargo build --manifest-path rust/Cargo.toml
--locked --release -p trace7-server`. Run the
[two-seat benchmark](matchBench.mjs) on a private PostgreSQL cluster.
Bun starts the TypeScript reference only. Node drives the WebSocket clients.

```sh
env -u DATABASE_URL -u TEST_DATABASE_URL ./with-bun ./postgres run node --experimental-strip-types rust/matchBench.mjs 6 100 smart --board
env -u DATABASE_URL -u TEST_DATABASE_URL ./with-bun ./postgres run node --experimental-strip-types rust/matchBench.mjs 6 100 manual --board
```

### Paired Starter games with parent deltas

On December 23 the release server used a single opening, authenticated
parent-relative patches, a causal journal and an in-memory cache. The
native schema sets `toast_tuple_target` to 4,096 bytes on `native_steps`.
These are end-to-end measurements of the two implementations, including
their databases and transports. They do not isolate the effect of a codec.

Each mode used six process pairs with two signed WebSocket clients per server
and a disposable PostgreSQL schema. The reference is the TypeScript game on
Bun. Rust runs the independent rules in the release server. Fresh openings
use the same room, deck and ready requests with independent shuffles. For
restart and moves the two servers reopen the same deal. The starting server
alternates between pairs. The script compares decision seats, phase, turn,
installed cards, counters, hands, discards and scores before continuing.

The board policy installs cards, takes credits, rezzes cards when available
and runs undefended centrals. Each pair plays 100 moves and concedes.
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
