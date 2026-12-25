# Two-player socket benchmark

Run from `game/` with PostgreSQL tools on `PATH`,
Node with TypeScript stripping, Cargo and release builds of `trace7-server` and
`trace7-init`. Leave all PostgreSQL connection settings unset. The driver
starts a new, private cluster for each trial. It uses a dedicated runtime
role and a Unix socket in a temporary directory. No existing database is
used. The server listens only on loopback.

```sh
node --experimental-strip-types bench/socketThroughput.mjs \
  --games=2 --smoke
node --experimental-strip-types bench/socketThroughput.mjs \
  --games=1,8,32,128 --timing=smart,manual --rounds=2 \
  --warmup=4 --moves=10 --resume=4 --out=/tmp/trace7-socket.json
```

Set `CARGO_TARGET_DIR` to the directory containing `release/` to select a
particular pair of Rust binaries. The output file must be new. Smoke mode
runs the same checks without reporting timings. Set `--rounds=2` or higher
to compare each trial with the first run of the same seeds, timing mode and
game count. Run the benchmark on a quiet machine and database volume.

## What the driver exercises

* Each match has a separate pair of signed accounts, one socket per owner.
  The clients send proxied requests with distinct synthetic addresses under
  the public-origin configuration. The normal rate limits apply.
* Each trial uses the same starter decks and seeds in its own database.
  The [Rust fixture](../../rust/seeded.mjs) runs a test-only Cargo helper
  before measurement. It writes revision zero with the normal Rust recorder.
  Use a checkout matching the Rust binaries. Each trial checks the
  revision, branch and owner pushes. Repeated trials require matching
  action terms and state after every command, including resources, hands,
  discards, scores, servers, rig, run and turn. These hashes check a narrow
  workload. Full view and rule parity have separate tests.
* Both players keep their opening hands. The policy takes credits, ends
  turns and selects discards. When it reaches the Runner turn it runs an
  undefended Archives on the first click while below three agenda points.
  Manual priority adds explicit passes. The same command count can cover
  different amounts of gameplay across timing modes.
* The steady segment starts after the warmup. The server then restarts
  against the same database. All clients sign in again and watch both
  boards, then issue one synchronized move per match and a resumed segment.
  This is a cold **application** restart. PostgreSQL and the OS page cache
  stay up. The initial deal and account setup are outside the timers.

## Reading the output

The JSON file includes `config`, `host` and one record per trial in `runs`.
Each stage reports completed transactions per wall second, errors, skipped
transactions and nearest-rank p50, p95, p99 and maximum latencies in ms.
A move starts immediately before sending the command. `ack` measures the
reply. `corp` and `runner` measure the respective decoded owner pushes.
`both` is the slower of the two and `complete` includes the reply too.
There is one move in flight per game. Throughput includes the driver's
selection, decoding and comparison work. Actor counts distinguish who sent
the command from who received a board.

`rejoin` counts matched pairs of authenticated watches per second. Its
latencies include connecting, authenticating and receiving the watch for
each seat. The reconnect wave admits six pairs at a time to respect the
handshake cap. The next move wave uses the full concurrency. `restartMs`
includes closing the old sockets, process shutdown and startup.

CPU time is reported separately for the client driver and server process.
Server samples use `ps` before and after each stage if available. RSS values
are those endpoints in KiB. They exclude PostgreSQL, and the CPU timer
can round short intervals to zero. Inspect all rounds and their sample
counts before interpreting tails. Missing responses, divergent games or
incomplete stages fail the benchmark.
