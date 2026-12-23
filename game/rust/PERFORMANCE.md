# What gets faster in Rust

## Native engine

The current Rust engine runs in the server process. Only use results from
this implementation when evaluating the migration. The earlier training
prototype had a different card interpreter and save representation. Its
measurements have been retired.

From `game/`, build with `cargo build --manifest-path rust/Cargo.toml
--locked --release -p trace7-server --features native`. Run the
[two-seat benchmark](matchBench.mjs) on a private PostgreSQL cluster.
Bun starts the TypeScript reference only. Node drives the WebSocket clients.

```sh
env -u DATABASE_URL -u TEST_DATABASE_URL ./with-bun ./postgres run node --experimental-strip-types rust/matchBench.mjs 6 100 smart --board
env -u DATABASE_URL -u TEST_DATABASE_URL ./with-bun ./postgres run node --experimental-strip-types rust/matchBench.mjs 6 100 manual --board
```

### Paired games with the causal journal

The December 22 run used the release binary with the engine journal, an
authenticated parent delta per decision and a full checkpoint after at most
16 deltas. The native schema sets `toast_tuple_target` to 4,096 bytes on
`native_steps`. No other PostgreSQL settings were changed. Both timing modes
used six pairs of 100 moves. The two clients checked both live boards and
the downloaded replays. The workload and timing boundaries are described below.

| Timing | Server | Ready to first board | Opening resume | First move | Warm ack | Warm delivery | Warm p95 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 19.137 | 14.132 | 11.513 | 4.822 | 4.879 | 7.468 |
| Smart | Rust | 4.656 | 11.484 | 2.890 | 2.244 | 2.606 | 4.263 |
| Manual | TypeScript | 19.488 | 14.827 | 11.908 | 4.105 | 4.159 | 6.840 |
| Manual | Rust | 5.104 | 9.748 | 2.835 | 1.913 | 2.160 | 3.030 |

Warm delivery was 1.87× faster in Smart and 1.93× faster in manual.
The next table gives median milliseconds and **total bytes for six games**
including opening and terminal positions. The relation column includes
the step table, its auxiliary storage and indexes. It excludes the account,
room and match tables, WAL and backups.

| Timing | Server | Restart | Recovery | Log seek | Replay | Frames | Relation |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 547.285 | 37.731 | 20.901 | 35.065 | 426,580 | 884,736 |
| Smart | Rust | 81.268 | 14.383 | 2.280 | 18.816 | 189,244 | 565,248 |
| Manual | TypeScript | 572.777 | 36.414 | 20.315 | 28.094 | 322,767 | 786,432 |
| Manual | Rust | 76.105 | 12.888 | 1.893 | 13.184 | 172,034 | 548,864 |

The frame payloads fell by 55.6% and 46.7%. Physical space fell by 36.1%
and 30.2%. A prior six-pair run at PostgreSQL's default threshold saved
3.7% of step storage in Smart and used 2.1% more in manual. The diagnostic
showed a smaller main heap with several checkpoints just above 2 KiB per
game. Keeping these inline reduced auxiliary storage. PostgreSQL can still
move larger values out of line. Separate runs use different deals, and
short isolated tables magnify page allocation costs. Recheck with long
histories in a shared database before forecasting production capacity.

### Local paired Starter games

The paired measurements below used the first parent-delta writer. They
predate the change to storing commands and draw and payment events. A cold
seek now needs the parent position to derive decision captions and changes.
See [the journal comparison](#commands-and-historical-visibility) below for the later build.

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

| Timing | Server | Ready | Opening resume | First move | Warm ack | Warm delivery | Warm p95 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 19.147 | 15.544 | 12.798 | 5.472 | 5.554 | 13.527 |
| Smart | Rust | 5.172 | 11.858 | 3.334 | 2.332 | 2.717 | 7.597 |
| Manual | TypeScript | 19.908 | 14.026 | 11.884 | 3.761 | 3.853 | 6.251 |
| Manual | Rust | 5.494 | 9.332 | 2.822 | 1.635 | 1.854 | 2.569 |

Median warm delivery was 2.04× faster with Smart timing and 2.08× faster
with manual timing. These local two-player games exercise a narrow set of
actions. Throughput under contention and results on constructed decks may differ.

### Checkpoints and database space

[Native steps](README.md#native-checkpoint-format) store the game and
historical facts as authenticated deltas against the parent. This replaces
the experimental writer that saved both seat boards and used the opening
as a compression dictionary. The TypeScript reference uses compressed deltas.

| Timing | Server | Frame bytes | Table bytes | Index bytes | Total bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 71,301 | 132,437 | 16,384 | 148,821 |
| Smart | Rust | 27,250 | 88,747 | 16,384 | 105,131 |
| Manual | TypeScript | 53,832 | 114,688 | 16,384 | 131,072 |
| Manual | Rust | 26,432 | 92,843 | 16,384 | 109,227 |

Numbers are arithmetic means over six separate step relations, rounded to
whole bytes. Each has 102 rows including the opening and concession. Frame
bytes sum `octet_length(frame)`. The other columns are PostgreSQL’s
`pg_table_size`, `pg_indexes_size` and `pg_total_relation_size` for
`native_steps` or `steps`. These include allocated pages and TOAST overhead.
They exclude accounts, other tables, WAL and backups. Small relations are
sensitive to page rounding. Against TypeScript, frame payloads fell by
61.8% in Smart and 50.9% in manual. Allocated space fell by 29.4%
and 16.7% respectively.

### Recovery and playback

Each time is a median in milliseconds over six games. Restart covers shutdown
and boot. Recovery measures both watches over newly authenticated sockets
after 100 moves. Log measures both clients requesting the same random step
in the last quarter with its parent. Replay measures both complete v3
downloads after concession. Client expansion and verification are untimed.

| Timing | Server | Restart | Recovery | Log | Replay |
| --- | --- | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 544.967 | 38.614 | 20.927 | 36.803 |
| Smart | Rust | 73.366 | 14.262 | 1.749 | 12.712 |
| Manual | TypeScript | 514.864 | 33.997 | 18.959 | 26.553 |
| Manual | Rust | 69.758 | 12.570 | 1.671 | 9.698 |

The harness compares both private boards and signed menus before and after
restart, checks every replay position against live gameplay facts and
verifies that reads leave the revision rows untouched. The separate
[timeline check](checkTimeline.mjs) covers private access, rewind branches,
stale keys and tamper refusal.

To isolate database and codec costs from sockets, run the [direct timeline
test](server/src/native/matches/timeline/tests.rs) with this checkout’s
private PostgreSQL instance running, from `game/rust/`.

```sh
cargo test --locked --release -p trace7-server --features native --bin trace7-server -- native::matches::timeline::tests::random_seeks_restore_both_seats_across_rewind_and_reject_damaged_deltas --ignored --exact --nocapture
```

One seeded Boosted run stored 96 patches and six full positions over
102 rows including a fork. Payloads totaled 28,575 bytes and the relation
used 122,880 bytes. From a loaded head, 100 transactions including move
resolution, projection, step insert, match update and commit took a median
of 187 µs and a p95 of 345 µs. Shuffled reads of all 102 positions in a
single transaction took a median of 172 µs and a p95 of 243 µs. Each read
started without a decoded parent. This is a warm local database measurement.
The test checked both seat views, public visibility, menus, decision facts,
and recovery on both sides of the fork.

### Commands and historical visibility

A second release run used the 969-print engine and the command journal.
It used the same six-pair protocol per mode and fresh Starter deals.
Local compilation overlapped the run. Compare the two servers within
each row pair. The absolute times are sensitive to machine load.

| Timing | Server | Ready | Opening resume | First move | Warm ack | Warm delivery | Warm p95 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 47.991 | 42.188 | 34.882 | 13.383 | 13.513 | 55.649 |
| Smart | Rust | 17.481 | 36.179 | 19.377 | 7.265 | 8.231 | 32.455 |
| Manual | TypeScript | 25.921 | 37.106 | 22.345 | 7.990 | 8.091 | 27.830 |
| Manual | Rust | 4.216 | 18.497 | 8.337 | 3.899 | 4.439 | 24.978 |

Warm delivery was 1.64× faster with Smart timing and 1.82× faster with
manual timing. Both clients recovered their menus and boards, and the
downloaded replays matched the live positions.

| Timing | Server | Restart | Recovery | Log | Replay | Frame bytes | Table bytes | Total with indexes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Smart | TypeScript | 1423.885 | 78.930 | 46.535 | 86.306 | 71,476 | 131,072 | 147,456 |
| Smart | Rust | 123.693 | 26.874 | 5.643 | 23.739 | 26,331 | 95,573 | 111,957 |
| Manual | TypeScript | 1041.846 | 59.214 | 34.131 | 44.951 | 53,306 | 114,688 | 131,072 |
| Manual | Rust | 121.382 | 21.934 | 3.649 | 19.249 | 24,370 | 87,381 | 103,765 |

The Rust move histories used 63.2% fewer frame bytes in Smart and 54.3%
fewer in manual. The PostgreSQL step relations used 24.1% and 20.8% less
space including indexes. Each comparison includes all 102 rows. These
samples measure the whole path and cannot isolate the cost of a serializer
from the effects of the server, game engine or database access pattern.

The release seek test on the same 969-print engine wrote 100 moves and
restored 102 positions in shuffled order, including a fork and six full
checkpoints. Each seek restored both seats. Five fresh-schema runs during
parallel builds had a median of the per-run medians of 1.749 ms for a
committed write and 1.047 ms per seek. The individual medians ranged from
1.175 to 2.153 ms and 0.980 to 1.462 ms respectively. Payloads were
26,636–26,658 bytes and each step relation occupied 122,880 bytes with
indexes. Concurrent compilation makes the latency results unsuitable for
comparison with an idle host.

### Incremental checks

On this checkout, after a warm check from `game/rust/` with
`cargo check --locked --offline -j2 -p trace7-server --features native`, touching
`cards/src/borealis/identity.rs` took 2.52 seconds to recheck the cards,
rules, live and server crates. A subsequent no-change check took 0.13 seconds.
This measures dependency invalidation from an unchanged source file. Linking,
a semantic change and a clean build can each cost more.

## Earlier worker and storage comparisons

These sections measure the original TypeScript server and Bun FFI experiments.
They isolate codec choices and the cost of crossing a runtime boundary.
They predate the Node compatibility worker and independent Rust rules.

## Live worker CPU

[The worker comparison](workerBench.mjs) replays 681 signed moves in four
full games. It includes the live effects, all four views, menu, recovery
state, checksum, recording and synchronous calls into Rust. It excludes
AI planning, networking, database transactions and background threads.
Two fresh processes per variant ran in forward and reverse order. Each
process warmed up once and then replayed the four games four times.
All six warmup digests over the views and saved position hashes matched
(`9622936c4e451ee4` prefix). Every emitted row had the expected version.

Cells give the median of eight per-pass averages in microseconds of CPU
on the calling thread. Each column is summarized independently. The
opening includes the initial save. Total update includes all three stages.

| Worker | Opening | Apply move | Project views | Prepare and encode save | Total update |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original TypeScript | 980 | 310 | 232 | 1,296 | 1,839 |
| Rust + worker v3 | 908 | 312 | 234 | 975 | 1,529 |
| Rust + worker Postcard | 880 | 332 | 235 | 976 | 1,542 |

The hybrid saved about 0.30 ms of CPU per move, mostly in recording.
The per-pass ranges overlap (1.74–2.75 ms original, 1.43–1.89 ms v3,
1.35–1.84 ms Postcard). The difference between Rust formats is small.
Preparing and encoding saves still accounted for about 63% of the
Postcard update. This includes collecting facts from all the boards,
capturing the engine and computing the offer before the Rust writer
receives the merged position. Those steps are the next place to profile.

## Two live players

[The socket benchmark](benchmark.mjs) compares the original TypeScript
server at `d0f8d3714`, this branch's Rust listener and Bun worker using v3,
and the same combination writing a binary format. The input for each
matchup is a seeded Hard game with fresh move signatures, rewinds and
replay. The opening is stored by TypeScript in v3 in every case. The
benchmark checks the binary prefix on every retained subsequent step
of each binary run.

Opening measures both players receiving their first board after connecting.
Move latency ends after acknowledgement and delivery to **both** seats,
including commit. The timings exclude AI choice, browser downloads and
rendering. Cells show median / p95 in milliseconds. Counts are per variant.

### Starter decks

Six groups covered every starting order, with three deals per process.
All three variants returned the same two-seat board digest, starting with
`26f650fdeb8afd48`. Six cold observations make the p95 the slowest sample.
This earlier CBOR trial used a TypeScript decoder for individual rows.
The current worker delegates all binary decoding to Rust.

| Operation | Count | Original | Rust + worker v3 | Rust + worker CBOR |
| --- | ---: | ---: | ---: | ---: |
| First watch per process | 6 | 13.141 / 13.245 | 13.342 / 14.121 | 13.724 / 24.636 |
| All openings | 18 | 2.676 / 13.245 | 3.116 / 14.121 | 3.124 / 24.636 |
| First move | 18 | 3.139 / 12.616 | 2.995 / 12.786 | 3.100 / 24.149 |
| Early move | 1,440 | 4.865 / 7.855 | 4.320 / 6.565 | 4.210 / 7.049 |
| Late move | 2,160 | 5.176 / 8.153 | 4.591 / 6.915 | 4.596 / 7.214 |
| Undo | 180 | 5.937 / 8.568 | 5.767 / 7.597 | 5.860 / 9.225 |
| Replay after undo | 180 | 5.141 / 8.148 | 5.228 / 6.280 | 5.176 / 6.777 |
| Terminal | 18 | 5.926 / 8.926 | 5.454 / 7.616 | 5.723 / 10.595 |

Median early and late moves got about 11% faster with v3. With CBOR they
took 13% and 11% less time than the original. Median openings were around
0.44 ms slower. Repeating one deal reduces noise but gives limited evidence
about other decks. The extra 0.005 ms on late moves between the two Rust
variants is too small to interpret as a difference.

### Worlds decks

With fast Postcard enabled, two pairs in opposite starting orders played
three deals per process. Both implementations returned the same digest
starting with `3e4f16bd16939834`. This trial ran under higher machine
load than the starter games. The hybrid was slower across the board.

| Operation | Count | Original | Rust + worker Postcard |
| --- | ---: | ---: | ---: |
| All openings | 6 | 3.949 / 14.360 | 8.374 / 23.989 |
| First move | 6 | 3.414 / 14.288 | 6.899 / 28.328 |
| Early move | 480 | 4.697 / 8.876 | 6.735 / 17.445 |
| Late move | 1,920 | 4.864 / 8.846 | 5.680 / 14.830 |
| Undo | 162 | 5.432 / 8.912 | 7.376 / 20.342 |
| Replay after undo | 162 | 4.882 / 9.222 | 6.111 / 14.836 |
| Terminal | 6 | 5.395 / 6.623 | 7.308 / 21.647 |

A second trial added Rust v3 and ran all six permutations with a fresh
process per deal. Every digest matched again. All openings are cold in
this table. The machine became heavily loaded during groups two to four.
The original server alone varied from 4.620 to 26.066 ms for the median
early move across groups. Even the opening, before any binary step is
written, was much slower in the Postcard arm. This trial cannot separate
the effect of the codec from scheduling delays.

| Operation | Count | Original | Rust + worker v3 | Rust + worker Postcard |
| --- | ---: | ---: | ---: | ---: |
| Opening | 6 | 19.585 / 26.374 | 20.191 / 59.104 | 26.615 / 148.785 |
| First move | 6 | 16.834 / 28.572 | 15.771 / 43.905 | 24.226 / 124.879 |
| Early move | 480 | 8.679 / 58.068 | 6.286 / 15.365 | 9.481 / 118.009 |
| Late move | 1,920 | 7.773 / 136.616 | 6.678 / 29.110 | 8.845 / 80.977 |
| Undo | 162 | 8.411 / 159.973 | 8.069 / 37.321 | 11.509 / 138.896 |
| Replay after undo | 162 | 7.125 / 171.888 | 7.460 / 33.144 | 9.565 / 98.073 |
| Terminal | 6 | 9.619 / 201.843 | 9.390 / 204.629 | 11.487 / 34.592 |

## Save representation

The [capture](captureStorage.mjs) uses 16 completed Hard games with full
engine images and four projections. The 3,534 positions comprise four
built-in games and 12 varied unlimited pairings. Each writer receives the
same parent and complete position. The existing v3 baseline is already
a compressed delta. The [binary writer](record/src/encoding.rs) emits
typed Postcard or definite-length CBOR directly from the indexed
position while computing that same delta. [Postcard](archive/src/native.rs)
uses Serde derives for a fixed header with a 32-byte digest and optional
16-byte offer, a patch enum and typed values for open-ended card facts.
The reader consumes each enum before allocating children. A future change
to an enum's order or header layout requires a new envelope version.
Frequent keys use a fixed 224-entry dictionary selected
on the first four games. In the other 12 games, fast Postcard reduced payloads
from 2,475,358 to 2,020,005 bytes, a comparable 18% reduction.

The [native benchmark](record/src/bin/storage-bench.rs) verifies every
position with MatchHistory, then checks recovery and projected playback
on homogeneous and interleaved branches. The [worker check](checkStorage.mjs)
compares decoded headers, hashes, edits and reconstructed private states
while alternating formats in both directions. It also compacts each
branch, checks that the engine image and live offer are gone and compares
the retained facts. The Rust decoders feed the shared worker bridge and keep the
original canonical JSON SHA-256 and audience checks. The envelope changes
the encoding of the delta on disk. Bun still supplies a JSON position to
the native writer.

The table shows median / p95 microseconds per position from nine rotating
whole-corpus passes. The p95 is the slowest pass. It includes occasional
scheduling delays on this shared laptop. Encoding includes indexing,
canonicalization, hashing, delta creation and compression. It excludes
Bun stringification, FFI and disk access. All read columns use the native
reader. Recovery materializes and checks the final position per branch.
Playback checks all displayed positions and projects the Corp board.
The TypeScript reference supplies captured bytes for the first row.

| Writer and zlib level | Frame bytes | Encode | Recover | Playback |
| --- | ---: | ---: | ---: | ---: |
| TypeScript JSON 6 | 3,167,087 | — | 31.27 / 36.64 | 66.09 / 101.57 |
| Rust JSON 6 | 3,166,758 | 88.99 / 94.08 | 31.53 / 39.13 | 66.35 / 90.94 |
| Rust JSON 1 | 4,181,337 | 73.27 / 81.24 | 30.18 / 35.29 | 64.98 / 73.58 |
| Rust CBOR raw | 4,331,467 | 69.98 / 104.30 | 18.53 / 28.46 | 51.74 / 126.51 |
| Rust CBOR 1 | 2,616,730 | 78.08 / 169.11 | 19.90 / 66.12 | 53.65 / 89.99 |
| Rust CBOR 6 | 2,367,400 | 90.11 / 109.70 | 22.25 / 23.16 | 56.36 / 58.83 |
| Rust Postcard raw | 4,512,123 | 70.27 / 75.24 | 18.34 / 36.69 | 52.30 / 68.76 |
| Rust Postcard 1 | 2,603,000 | 74.88 / 95.71 | 20.14 / 26.39 | 54.55 / 138.35 |
| Rust Postcard 6 | 2,326,167 | 93.13 / 198.48 | 23.15 / 39.95 | 57.10 / 67.90 |

Dropping JSON compression to level 1 saved 16 µs per position but grew
the payloads by 32%. With compression held at level 1, Postcard costs
about 2 µs more to encode than JSON and saves 38% of the bytes. At level
6 Postcard saves 27% of the original bytes but writes slightly slower.
Raw binaries decode fastest and occupy more space than v3. The two
fast binary codecs are within 0.6% on payload size and around 1% on
median recovery time. These measurements give little reason to prefer a
custom CBOR implementation over the Rust schema.

### Writer CPU including Bun

[The paired writer check](record/check.mjs) starts with the same merged
positions and compares the TypeScript writer to the Rust library in the
same process. It includes Bun stringification, native calls and buffer
copies. Each trial ran two warmups and seven alternating pairs across
685 positions. The table gives median calling-thread CPU in milliseconds
per complete pass. Each Rust variant has its own TypeScript baseline.

| Rust variant | TypeScript ms | Rust ms | TypeScript bytes | Rust bytes |
| --- | ---: | ---: | ---: | ---: |
| JSON 6 | 219.77 | 143.45 | 691,647 | 691,590 |
| Postcard 1 | 232.43 | 140.87 | 691,647 | 582,995 |

Both Rust writers used less CPU than TypeScript in every pair. Most of
the CPU improvement was already available with the Rust v3 writer.

### PostgreSQL

[The SQL benchmark](benchStorage.mjs) uses a logged disposable steps
table with the existing primary key and frame column. Synthetic IDs are
24 characters. Side, key and report metadata are null. PostgreSQL 14.17
used 8 KiB pages, pglz, fsync and synchronous commits over a local Unix
socket. Nine rotations give 31,806 individual transactions and 144 branch
reads per variant. Each branch has 35–460 rows. Reads use the server's
64-row batches in a repeatable-read transaction. Every byte is compared
after retrieval. Output sizes are median physical totals including heap,
maps, indexes and TOAST. Timing cells give median / p95 milliseconds.
These measurements exclude codec work, other tables, replication and
remote network latency.

| Writer and zlib level | Physical bytes | Append and commit | Warm branch read |
| --- | ---: | ---: | ---: |
| TypeScript JSON 6 | 3,899,392 | 0.084 / 0.325 | 0.937 / 2.376 |
| Rust JSON 6 | 3,899,392 | 0.087 / 0.391 | 0.859 / 1.817 |
| Rust JSON 1 | 5,029,888 | 0.086 / 0.594 | 1.070 / 3.456 |
| Rust CBOR raw | 4,284,416 | 0.083 / 0.406 | 1.097 / 2.680 |
| Rust CBOR 1 | 3,325,952 | 0.079 / 0.686 | 0.922 / 6.162 |
| Rust CBOR 6 | 3,047,424 | 0.076 / 0.249 | 0.786 / 1.884 |
| Rust Postcard raw | 4,292,608 | 0.090 / 0.521 | 1.260 / 15.145 |
| Rust Postcard 1 | 3,301,376 | 0.080 / 0.282 | 0.847 / 9.063 |
| Rust Postcard 6 | 3,006,464 | 0.086 / 0.349 | 0.816 / 1.936 |

The strongest database result is space. Fast Postcard used 15.3% less,
and level 6 used 22.9% less. Concurrent load rose during this test.
Warm read p95 was substantially worse for the fast binary variants.
Do not infer a consistent transaction latency improvement from these runs.

## Reproduce locally

Run from `game/` after local setup. The manual engine and the storage driver
are opt-in Cargo features to keep them out of normal incremental builds.
The database tests use this checkout's private PostgreSQL. Create a new
capture directory on every run. It contains complete game states.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked --workspace \
  --features trace7-live/manual,trace7-record/bench-codecs

dir=$(mktemp -d)
./with-bun bun --no-env-file --no-install rust/captureStorage.mjs "$dir" --expanded
rust/target/release/trace7-storage-bench "$dir" 9
./with-bun bun --no-env-file --no-install rust/checkStorage.mjs "$dir"
unset DATABASE_URL TEST_DATABASE_URL
./with-bun ./postgres run node --experimental-strip-types rust/benchStorage.mjs "$dir" 9

# Point REFERENCE at the pre-migration game/ directory with matching
# dependencies, catalog, generated media manifest and browser files.
./with-bun bun --no-env-file --no-install bench/engineTiming.mjs capture > "$dir/signed.json"
worker() {
  ./with-bun bun --no-env-file --no-install rust/workerBench.mjs "$dir/signed.json" "$1"
}
native() (
  lib="$PWD/rust/target/release" # On Linux use .so below
  export TRACE7_WORKER=1 TRACE7_STORAGE_FORMAT="$1"
  export TRACE7_NATIVE_ENGINE="$lib/libtrace7_engine.dylib"
  export TRACE7_NATIVE_ENTROPY="$lib/libtrace7_entropy.dylib"
  export TRACE7_NATIVE_ARCHIVE="$lib/libtrace7_archive.dylib"
  export TRACE7_NATIVE_RECORD="$lib/libtrace7_record.dylib"
  if [ "$2" = writer ]; then
    ./with-bun bun --no-env-file --no-install rust/record/check.mjs "$dir/signed.json"
  else
    worker "$PWD"
  fi
)
native postcard writer
native json writer
worker "$REFERENCE"
native json worker
native postcard worker
native postcard worker
native json worker
worker "$REFERENCE"

./with-bun ./postgres run node --experimental-strip-types rust/benchmark.mjs \
  --reference "$REFERENCE" --codec packed-fast
ARCHIVE_BENCH_WORLDS=1 ./with-bun ./postgres run node --experimental-strip-types rust/benchmark.mjs \
  --reference "$REFERENCE" --codec native-fast --two-way --pairs 2
ARCHIVE_BENCH_WORLDS=1 ./with-bun ./postgres run node --experimental-strip-types rust/benchmark.mjs \
  --reference "$REFERENCE" --codec native-fast --rounds 1
```

The storage benchmark names CBOR files `packed*.bin` and Postcard files
`native*.bin`. `--codec native-fast` selects the ordinary opt-in Postcard
writer. Raw and alternative compression modes require `bench-codecs` and
a disposable test server. A normal workspace build omits those benchmark
binaries. See the [local server options](README.md#local-play) before
using an opt-in database.
