# Checking complete manual games

Run the following from `game/`. The [probe](manualParity.mjs) starts two
in-memory TypeScript games and the Rust verifier. It needs Bun and Cargo.
It never opens a database, starts a server or reads saved games.

```sh
cargo build --locked --manifest-path rust/Cargo.toml -p trace7-entropy
cargo build --locked --manifest-path bench/rust/Cargo.toml --bin trace7-sim
./with-bun bun --no-env-file --no-install rust/manualParity.mjs --debug
```

The default pool plays one synthetic deal for each of six registered pairs.
It uses matching starter and boosted decks, then Built and Mirror each against
Conduit and Docklands. `--games N` repeats the rotation with a different deal
per game. `--pool starter` and `--pool gateway` use the same order as the
[reference trace generator](../bench/rust/oracle.ts). Use a fresh synthetic
`--seed` to sample more paths. Keep the seed and absolute `--start` index
to reproduce the same shuffle and decisions.

## Engine timing

The [paired benchmark](live/engineBench.mjs) checks full manual games before
replaying the choices in each runtime. Use a release executable. The four
positional arguments before the policy select games, timed samples, passes
per sample and seed. Set samples to zero for correctness checks alone.

```sh
cargo build --release --locked --manifest-path rust/Cargo.toml -p trace7-live --features manual --bin trace7-engine-bench
./with-bun bun --no-env-file --no-install rust/live/engineBench.mjs 16 10 2 controller-v1 random
./with-bun bun --no-env-file --no-install rust/live/engineBench.mjs 16 10 2 controller-v1 hard
```

The timings separate opening from updates and running the rules from
also projecting both manual views. The chooser runs before the timers.
The Rust and TypeScript engines consume local revision and index commands.
The signed reference checks every selected action. This benchmark omits
network credentials, full presentation fields, database work and transport.

### Restart at every decision

Building the same driver with the `checkpoint` feature uses the authenticated opening dictionary for a full
serialize, authenticate, deserialize and rebind before the next decision
during untimed preflight. This verifies the RNG stream, saved continuations
and regenerated menus against both TypeScript seat projections. Use zero
timing samples. The two runs below matched 10,074 Hard-policy and 6,256
random decisions, including the final results and chance positions.

```sh
cargo build --release --locked --manifest-path rust/Cargo.toml -p trace7-live --features checkpoint --bin trace7-engine-bench
./with-bun bun --no-env-file --no-install rust/live/engineBench.mjs 12 0 1 controller-v1 hard
./with-bun bun --no-env-file --no-install rust/live/engineBench.mjs 12 0 1 controller-v1 random
```

### Preparing manual replays

Add `record` for a separate comparison that also prepares both outbound
messages and a compressed replay row for each opening, move and result.

```sh
./with-bun bun --no-env-file --no-install rust/live/engineBench.mjs 16 8 1 controller-v1 random record
./with-bun bun --no-env-file --no-install rust/live/engineBench.mjs 16 8 1 controller-v1 hard record
```

The [native path](live/src/bin/engine-bench/record.rs) merges two
seat-specific views into [observable facts](live/src/manual/facts.rs).
It reopens every new Postcard row as the head of its branch in the
untimed verification pass. [The TypeScript check](live/manualRecord.mjs)
compares that result against `captureFacts` on the same pair of wire
boards, then reconstructs each seat independently with `projectFacts`.

Only the trusted controller can see both seats. The resulting rows
contain manual menus and private hands. They are temporary benchmark
data and use a smaller schema than browser replays. They have no live
engine image and cannot resume a suspended game. Never put them in a
player database. See [measurements](PERFORMANCE.md) for the tested scope.

## Broader checks

Use release builds for a longer check. `--verify` selects the executable
that runs `verify -`. By default the script finds each artifact in its
Cargo target directory and respects `CARGO_TARGET_DIR`.

```sh
cargo build --release --locked --manifest-path rust/Cargo.toml -p trace7-entropy
cargo build --release --locked --manifest-path bench/rust/Cargo.toml --bin trace7-sim
./with-bun bun --no-env-file --no-install rust/manualParity.mjs --pool standard --seed rust-live-ref-1
./with-bun bun --no-env-file --no-install rust/manualParity.mjs --pool varied --seed rust-live-ref-1
./with-bun bun --no-env-file --no-install rust/manualParity.mjs --pool standard --seed rust-live-ref-2 --start 49 --games 1 --verify bench/rust/target/release/trace7-sim
```

Without a count each expanded pool plays its first round of generated
[training matchups](../bench/neural/decks.ts). A failed game remains in
the totals. `prompts` counts every TypeScript menu, `decisions` counts
menus with alternatives and `offers` counts individual signed options.
`prefixSteps` counts transitions whose successor matched in Rust. A pass
requires one checked menu per prompt plus a terminal state for each deal.
The verifier stops comparing that deal at its first discrepancy. A rules
mismatch, an unsupported action or a game unfinished after 6,000 prompts
fails the command. Reported deal and step indices start at zero.

These seeds exercise paths that exposed rules differences during migration.
The first two commands covered 161 Standard and 271 varied games, with
279,253 prompts and 644,991 signed options. The last command reproduces
the public card naming menu. Use index 69 with the same second seed for
an interrupted Archives encounter. Matchup generation can change as
the deck pool evolves.

On this branch, the Rust interpreter also completed 864 games across both
seeds and both expanded pools. It matched 546,241 prompts, 547,105 states
and 162,947 chance samples. The second sweep checked normalized actions.
Only the first 432 games counted in the signature comparison. A separate
Game Over test added the missing identity choice after those sweeps.
The [controller check](live/check.mjs) first matched 30 complete registered
games with 17,231 prompts and 37,927 options. These samples don't establish
parity for untested decks or custom scenarios.

### Checking the standalone controller

From `game/`, run the following after changing serving code or seat visibility.
Each game runs three times in the Rust executable. The first pass checks
the acting view and final random counter. The next two pass the same moves
with output limited to the Corp and Runner respectively. The waiting view
must retain the player's own hand while omitting the other seat's decision.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked -p trace7-live --features manual
./with-bun bun --no-env-file --no-install rust/live/check.mjs 6
./with-bun bun --no-env-file --no-install rust/live/check.mjs 12 standard rust-live-ref-1
./with-bun bun --no-env-file --no-install rust/live/check.mjs 12 varied rust-live-ref-1
```

These runs compared 18,921 prompts and 42,537 options across six built-in
matchups and 24 games with submitted registrations. The normalized view
checks the emitted board and action fields. It omits browser-specific
details including display copy, receipts, opaque handles and animations.
Submitting decks to the manual controller only supports the 613-design
base catalog. The online deck validator also accepts historical editions.

## What this checks

1. Both seats use manual windows. A full [Match](../engine/match.ts) has a
   random scope and private key per deal. A headless oracle uses its own
   offline credentials. Before every choice their acting seats, phases,
   windows and ordered actions must agree apart from the credentials.
2. [Native entropy](../engine/nativeEntropy.ts) signs the original private
   offer terms independently, checks every generated key and resolves the
   selected key to its unique index. The first choice also checks rejection
   of the offline key. Both TypeScript games apply their own signed keys.
3. The [Rust simulator](../bench/rust/src/verify.rs) independently deals
   and advances the game. Its input is the oracle's normalized menu, chosen
   index, chance tape and selected state and acting-seat fields. It checks
   the generated menu before applying the index, then checks the successor
   and terminal state. This private synthetic trace stays in the pipe.
   Credentials and match secrets stay in the checking process.

This covers ordinary two-player manual games. It excludes Smart Timing,
bundled plans, controls, undo, saves, alternate scenarios, UI text and
full spectator or player views. Use the [standalone check](live/check.mjs)
for the local manual controller and [server parity](parity.mjs) for the
live engine bindings. Neural policy tensors are a separate check.
The simulator indexes the base catalog while the current TypeScript tensor
encoder indexes the expanded catalog. Matching rules alone cannot validate
policy inputs or a checkpoint.

## Using a simulator result

Validate both registrations and their pairing before expanding the lists.
For a live choice, authenticate the actor and current offer, including
scope, branch, generation and price. Resolve the signed key against that
decision and require matching ordered menus before taking the corresponding
native action. An index by itself carries no authorization.

[`Game::apply`](../bench/rust/src/game.rs) can change state before an
unsupported nested effect returns an error. Discard the candidate on error
or divergence. Restore from the last confirmed live position. A successful
apply can still produce a different successor. Keep the independent checks
and the existing saved-game representation.
