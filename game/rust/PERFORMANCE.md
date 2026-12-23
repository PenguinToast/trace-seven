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

On December 22 the release server used a single opening, authenticated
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
| Smart | TypeScript | 19.196 | 14.451 | 12.835 | 4.671 | 4.763 | 7.183 |
| Smart | Rust | 5.725 | 7.386 | 3.018 | 2.123 | 2.581 | 3.490 |
| Manual | TypeScript | 19.174 | 15.627 | 11.999 | 4.363 | 4.469 | 7.479 |
| Manual | Rust | 5.501 | 6.870 | 3.263 | 1.996 | 2.297 | 3.723 |

Median warm delivery was 1.85× faster in Smart and 1.95× faster in manual.
The clients checked recovery for both seats and downloaded both replays.
The next table gives median milliseconds and total bytes for six games
including opening and terminal positions. Relation size includes the step
table, auxiliary storage and indexes. It excludes the account, room and
match tables, WAL and backups.

| Timing | Server | Restart | Recovery | Log seek | Replay | Frames | Relation |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 514.947 | 36.464 | 22.410 | 38.276 | 432,335 | 884,736 |
| Smart | Rust | 72.680 | 11.681 | 2.085 | 19.523 | 165,508 | 540,672 |
| Manual | TypeScript | 516.894 | 31.486 | 19.297 | 27.582 | 325,730 | 786,432 |
| Manual | Rust | 67.613 | 11.045 | 1.781 | 13.536 | 141,905 | 540,672 |

Frame payloads fell by 61.7% in Smart and 56.4% in manual. Physical space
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

### Incremental checks

On this checkout, after a warm check from `game/rust/` with
`cargo check --locked --offline -j2 -p trace7-server`, touching
`cards/src/borealis/identity.rs` took 2.52 seconds to recheck the cards,
rules, live and server crates. A subsequent no-change check took 0.13 seconds.
This measures dependency invalidation from an unchanged source file. Linking,
a semantic change and a clean build can each cost more.
