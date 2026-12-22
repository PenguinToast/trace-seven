# What gets faster in Rust

## Native server, including PostgreSQL

On a local Apple M3 Max, median time from sending a move to receiving the
acknowledgement and both seat updates fell from **3.47 ms to 1.75 ms** with
default timing. P95 fell from 5.20 ms to 2.47 ms. Serial throughput rose
from 276 to 548 moves/s. The [paired socket driver](matchBench.mjs) uses two
authenticated WebSockets and isolated PostgreSQL schemas with normal commits.
The Rust process contains its own engine. Bun runs the TypeScript reference.

| Elapsed time in ms | TypeScript, smart | Rust, smart | TypeScript, manual | Rust, manual |
| --- | ---: | ---: | ---: | ---: |
| Final ready request, median | 16.57 | 4.31 | 16.19 | 4.45 |
| First two-seat watch, median | 1.39 | 0.95 | 1.22 | 0.92 |
| Final ready through inspection and both boards, median | 19.10 | 6.35 | 18.64 | 6.34 |
| Reopen both boards after restart, median | 13.37 | 6.23 | 13.75 | 5.75 |
| First move, median | 11.65 | 2.53 | 11.19 | 2.45 |
| Warm move through acknowledgement, median | 3.38 | 1.57 | 3.06 | 1.38 |
| Warm move through both deliveries, median | 3.47 | 1.75 | 3.10 | 1.55 |
| Warm move through both deliveries, p95 | 5.20 | 2.47 | 5.02 | 1.99 |

Each column used six fresh processes for creation, with the order of the
two implementations alternating. Each server first dealt its own random game
through the lobby. Both then restarted on identical Starter registrations and
the same seed within each pair. The warm sample excludes the first 20 of
100 decisions in each pair, leaving 480 per column. Each game ended with a
separate concession. The driver compares hands, discard, deck count, credits,
clicks, score, priority, run server, phase, actions taken and final step counts.

The default sample included 384 credits, 114 turn endings, 60 discard
selections, 12 runs and 12 passes. The manual sample included 442 passes,
86 credits and 11 runs. These are short, serial, mostly uncontested games.
The native server has fewer presentation details and different automation.
These numbers do not establish full rules parity, production capacity,
concurrent latency or performance in complex runs.

### Storage per game

| Mean frame payload for 102 positions | TypeScript v3 | Rust T7G with opening dictionary |
| --- | ---: | ---: |
| Default smart timing | 67,507 B | 64,237 B |
| Manual timing | 50,540 B | 63,959 B |

The counts sum `octet_length(frame)` for the opening, moves and concession.
They exclude row overhead, metadata, indexes, TOAST and WAL. The [new native
writer](live/src/manual/save.rs) stores named CBOR maps and uses the opening
as its immutable compression dictionary. A prior run storing independently
compressed checkpoints averaged 344,881 B with smart timing and 346,599 B
with manual timing. The dictionary cut that by about 81%. It also keeps
random access bounded to two frames. Against the TypeScript deltas, native
payloads were 5% smaller for smart timing and 27% larger for manual timing.
The TS delta format is particularly compact for a series of passes.

From `game/` with prebuilt browser files and a quiet machine, use the following.
Native socket and restart correctness can also be [checked independently](README.md#native-server).

```sh
cargo build --manifest-path rust/Cargo.toml -p trace7-server --features native --release --locked
for timing in smart manual; do
  env -u DATABASE_URL -u TEST_DATABASE_URL ./with-bun ./postgres run node --experimental-strip-types rust/matchBench.mjs 6 100 "$timing"
done
```

## Interpreting the earlier benchmarks

The native manual interpreter with both projections, wire messages and a
replay-only save was 2.87–3.21× faster. The hybrid worker used 16% less CPU
per update. Earlier hybrid socket comparisons did not show a consistent gain.
Each section measures a different path and the ratios cannot be multiplied.

Use **named CBOR maps with fast DEFLATE** for new durable data. The
[checkpoint](live/src/manual/save.rs) serializes Rust state directly. Hybrid
T7 v4 uses a separate CBOR representation of the existing replay delta.
Postcard is retained as a reader and an explicit writer option. It performed
similarly on these deltas, but changing a positional struct cannot reliably
skip unfamiliar fields. In the four-game hybrid storage probe, fast CBOR
used 582,750 bytes, fast Postcard 582,995 and the original compressed JSON
691,729. These sizes describe the hybrid delta format, not the independent
full native checkpoints.

## Standalone engine

[The driver](live/engineBench.mjs) captures complete games in an unmodified
TypeScript Match. It compares the native acting and waiting views, all
emitted action fields and their order, decision owner, selected action,
outcome, reason, turn, revision and random counter. It checks the local
TypeScript command against the original selected action at each step.
The [Rust interpreter](live/src/manual.rs) runs in-process in a separate
release executable with no Bun calls in the timed loop.

Each workload has 16 games, two deals for each of six built-in pairings
and four constructed matchups. Both runtimes get two warmups, then 10
paired samples, each replaying the corpus twice. Starting order alternates.
Times are medians in microseconds per game opening or decision. The speed
column uses the median of the ten paired ratios.

| Work | TypeScript µs | Rust µs | Paired speedup |
| --- | ---: | ---: | ---: |
| Random, deal and menu | 238.36 | 19.03 | 13.09× |
| Random, apply and next menu | 24.31 | 1.13 | 21.72× |
| Random, deal and two views | 283.03 | 41.19 | 7.07× |
| Random, apply and two views | 63.82 | 18.45 | 3.45× |
| Hard, deal and menu | 262.07 | 22.27 | 11.72× |
| Hard, apply and next menu | 41.98 | 1.26 | 33.69× |
| Hard, deal and two views | 307.88 | 44.12 | 7.00× |
| Hard, apply and two views | 105.49 | 24.55 | 4.27× |

Hard generated 13,157 decisions and 43,823 options outside the timers.
The paired update speedups ranged from 32.22× to 35.37× for decisions
and 3.99× to 4.61× with both views. Its command trace SHA-256 starts with
`d48138dcf284908a`.

Random play covered 8,480 decisions and 18,437 options. Paired update
speedups ranged from 19.72× to 23.32× for decisions and 3.18× to 3.65×
with projections. The command trace SHA-256 starts with `e0c317c868d1d556`.

Both implementations use revision and index keys locally. Signing, decision
selection, process startup, pipe I/O, persistence and comparisons are outside
the timers. Rust validates constructed deck bytes on opening. TypeScript
starts with prepared lists. The two-view timings include both initial seats
and every nonterminal update. Rust emits the normalized manual view.
TypeScript computes additional presentation fields. The [manual interpreter](MANUAL.md)
supports a subset of cards and timing options. These tests establish
throughput on the checked games, with no extrapolation to unsupported cards,
full UI projections or the AI planner.

### Including replay preparation

The [recording run](MANUAL.md#preparing-manual-replays) uses the same
32 deals and command hashes as above. It times each engine applying
the move, projecting each seat, serializing both messages and combining
the views into audience-filtered facts. It includes the full position
hash, delta and compressed bytes for every revision. TypeScript writes
v3. Rust writes fast Postcard in the same process as the engine. The
Rust writer still indexes a JSON representation of the merged facts.
Two warmups preceded eight alternating pairs of one pass per runtime.

| Work | TypeScript µs | Rust µs | Paired speedup |
| --- | ---: | ---: | ---: |
| Random opening | 400.09 | 84.88 | 5.05× |
| Random update | 131.36 | 46.26 | 2.87× |
| Hard opening | 438.41 | 86.91 | 5.10× |
| Hard update | 187.42 | 58.06 | 3.21× |

Per-pair update speedups ranged from 2.71× to 4.14× on random games
and 2.83× to 3.53× on Hard games. The verification pass reopened all
21,669 rows, including the 32 openings. It checked the playback metadata
and state and compared each Rust merge and both resulting seat projections
with the TypeScript visibility functions applied to the same wire boards.

This compares two implementations of a smaller manual replay contract.
The TypeScript side also computes UI fields and normalizes them through
the oracle. The Rust side omits some display details and uses explicit
nulls for absent options. Both record only the outcome at terminal.
Neither side writes a resumable engine image. In particular, some native
[suspended effects](../bench/rust/src/reactions.rs) still hold function
pointers. They need stable identifiers before they can be restored across
processes or builds. The timing excludes the browser's full log, two
additional perspectives, network credentials, SQL and socket I/O.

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
./with-bun bun --no-env-file --no-install rust/live/engineBench.mjs 16 10 2 controller-v1 random
./with-bun bun --no-env-file --no-install rust/live/engineBench.mjs 16 10 2 controller-v1 hard
./with-bun bun --no-env-file --no-install rust/live/engineBench.mjs 16 8 1 controller-v1 random record
./with-bun bun --no-env-file --no-install rust/live/engineBench.mjs 16 8 1 controller-v1 hard record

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
