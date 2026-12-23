# Two-player socket comparison

Run from `game/` with PostgreSQL tools on `PATH`, the reference Bun runtime,
Node with TypeScript stripping, and release builds of `trace7-server` and
`trace7-init`. Leave all PostgreSQL connection settings unset. The driver
starts a new, private cluster for each lane. It uses a dedicated runtime
role and a Unix socket in a temporary directory. No existing database is
used. The two servers listen only on loopback.

```sh
./with-bun node --experimental-strip-types bench/socketThroughput.mjs \
  --games=2 --smoke
./with-bun node --experimental-strip-types bench/socketThroughput.mjs \
  --games=1,8,32,128 --timing=smart,manual --rounds=2 \
  --warmup=4 --moves=10 --resume=4 --out=/tmp/trace7-socket.json
```

Set `CARGO_TARGET_DIR` to the directory containing `release/` to select a
particular pair of Rust binaries. The output file must be new. Smoke mode
runs the same checks without reporting timings. Two rounds reverse the
order of TypeScript and Rust on the same seeds. Run comparisons on a quiet
machine, including a quiet database volume.

## What the driver exercises

* Each match has a separate pair of signed accounts, one socket per owner.
  The clients send proxied requests with distinct synthetic addresses under
  the public-origin configuration. The normal rate limits apply.
* The reference match store deals fixed starter decks using the game index
  as the seed suffix. Rust imports only revision zero before timing starts.
  Each engine then plays its own game, including the private timing settings.
  Import can bump the Rust revision, so both lanes check their own revision,
  branch and owner pushes independently. The comparison requires matching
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
  stay up. The initial deal, account setup and import are outside the timers.

## Reading the output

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
can round short intervals to zero. Inspect both rounds and their sample
counts before interpreting tails. Missing responses, divergent games or
incomplete stages fail the comparison.
