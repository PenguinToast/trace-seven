# Native training simulator

This is an offline workbench. Use the [TypeScript arena](../neural/README.md) for full-pool learning and for all strength measurements. The native vector and benchmark commands currently accept the starter and boosted identities, formats and cards. They do not replace the complete engine. The reference trace command also supports arbitrary valid paired lists, including the varied research pool. The native catalog loads all printed designs from `data/cards.json` without consulting a ban list. A catalog entry or a legal play quote alone says nothing about whether its effect has been implemented.

## Reproduce the checks

Run in `game/` with Rust 2024, Python 3.10+ and Bun or Node with TypeScript stripping. Generated traces include privileged information. Keep them under the ignored `.neural` folder. The examples use PowerShell 7. On other platforms use the release binary without the `.exe` suffix.

```powershell
$manifest = 'bench/rust/Cargo.toml'
$sim = 'bench/rust/target/release/trace7-sim.exe'
New-Item -ItemType Directory -Force .neural | Out-Null
cargo test --locked --manifest-path $manifest
cargo clippy --locked --all-targets --manifest-path $manifest -- -D warnings
cargo build --locked --release --manifest-path $manifest
node --experimental-strip-types --test bench/rust/oracle.test.ts
python -B -m unittest discover -s bench/rust -p "test_*.py"
bun bench/rust/oracle.ts --mode random --games 96 --seed train-smoke-a --pool starter | Out-File -Encoding utf8 .neural/trace.jsonl
& $sim verify .neural/trace.jsonl
bun bench/rust/bench.ts --mode random --games 1024 --warmup 16 --parallel 32 --seed hold-d --output .neural/workload.json
& $sim bench .neural/workload.json
python -B bench/rust/vector.py .neural/workload.json --exe $sim
```

The referee and native game expose manual windows for both seats. Smart Timing shortcuts, undo, logging for players and replay reconstruction stay out of the native simulation. Run `--mode economy` for draws, discards and turn windows or `--mode runs` for repeated attacks on centrals. Random play uses a deterministic choice stream independent of the engine's HMAC chance stream. `oracle.ts --start N --games 1` isolates a single deal without changing its seed. Use `--decks PATH` with the two registrations in Corp then Runner order to override the built-in pool.

The verifier compares ordered private piles, public resources, active and acting seats, projected hidden zones, board counters, run state, prompt focus, legal options, sample domains and results, and terminal outcomes. It applies the reference index only after checking the independently generated menu. Options are compared by game semantics, including copy locations and costs, excluding generated keys, text, UI hints and replay fields. An incomplete trace, unknown effect or discrepancy exits nonzero. Prefix coverage counts a transition only once the next state agrees. Do not splice a prefix into training or silently substitute a fallback action.

## Evidence on the development PC

The three randomized starter/boosted suites used seeds `train-smoke-a` (96), `audit-b` (128) and `audit-c` (192). All 416 games completed with 200,431 matching menus, 200,847 state comparisons and 48,988 chance samples. We used divergences on these suites to guide development. These are regression results.

A separate 1,024-game random workload with manual timing, both registrations, 32 lanes and 16 warmup games matched 501,826 prompts, 118,324 prompts offering multiple options, 1,118,567 legal actions, 566 Corp wins, 458 Runner wins and digest `1454830323`. The digest covers the sequence of deal, seat, number of options and selected index. This faster check is weaker than full differential replay.

| Path | Seconds | Games/s | Decisions with alternatives/s |
| --- | ---: | ---: | ---: |
| Headless TypeScript in Bun | 50.54 | 20.3 | 2,341 |
| Native release, packed rows in process | 0.301 | 3,403 | 393,199 |
| Native release with synchronous Python driver | 3.40 | 301 | 34,789 |

Timings are individual runs with concurrent training on this PC. The first two time a warmed loop. The Python measurement includes launching the native process and transferring the observations and full menu, with the random controller reading only seat and menu size. The model callback also decodes the rows. None of the three runs included neural inference, training, search or a strength test. The current PPO learners still use the full TypeScript engine and a different timing policy.

## Player boundary

`vector.py` exposes `run(workload, exe, policy)`. A callback receives a list of acting seats and returns one pair of a zero-based menu index and updated memory per row. Each seat receives only its observation, legal options, both sorted registrations with identities, and its own prior memory. Numeric card IDs are one-based in sorted print-ID order. Zero means hidden or absent. The driver keeps unrelated games and the two seats' recurrent states separate, including when lanes are refilled.

`src/batch.rs` defines the compact observation layout and fixed-width legal options. The schema differs from the Python PPO encoder. It includes both seats' public totals, visible hand and discard entries, scored cards, knowledge from an ongoing breach, active plays and choices, run and encounter state, rig and servers in order. The player can retain history through the callback. It must never receive a game seed, a lane or deal identifier, a hidden stack offset or the referee trace. In particular, searching the stack for a breaker offers the candidates sorted by print ID. The internal copy index stays private. Keep model training on the established encoder until these observations, memory and mechanics are validated for the intended pool.

The binary pipe has a six-word header, terminal pairs, six-word row descriptors, and contiguous observation then action arrays. Words are little endian 32-bit integers. See `src/vector.rs` and `vector.py`. Return one unsigned index per row. The last frame has zero active rows. Invalid index vectors are rejected before any state advances. Unimplemented transitions invalidate the batch. A vector game that reaches 6,000 prompts without a result fails the workload.

## Expansion criteria

Keep the TypeScript engine authoritative. Add effects with focused trigger, targeting, cost, timing and visibility checks. Then exercise both ordinary and adversarial decks against the trace generator, including all paths for delayed effects, replacements and movement between hidden zones. Repeat on new seeds and compare end-to-end rollout throughput with the same policies and timing. Starter coverage cannot establish parity for other identities, arbitrary card combinations or future sets.
