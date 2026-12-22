# Native training simulator

This is an offline workbench. Use the [TypeScript arena](../neural/README.md) for full-pool learning and for all strength measurements. Native policy, vector and benchmark commands require exact registered decklists, including quantities. They accept matching starter or boosted pairs and System Gateway Built or Mirror against Conduit or Docklands. The [audited mixed-deck experiment](#audited-mixed-deck-rollouts) and reference trace command also support arbitrary valid paired lists, including the varied research pool. The native catalog loads all printed designs from `data/cards.json` without consulting a ban list. A catalog entry or a legal play quote alone says nothing about whether its effect has been implemented.

[E666](../neural/study.md#e666--resume-split-installs-and-release-hosted-cards-through-the-existing-rules)
covers Biawak's optional forfeit during split installs and shared
host removal during Companion upkeep. [E669](../neural/study.md#e669--share-the-additional-rez-payment-and-finish-hosted-publicity)
checks the additional costs for Bloop, Valentão and Piranhas through
the same continuation used by normal approach and Ob. Keep the
independent verifier enabled. Run `node --import ./bench/rust/listener_preload.ts bench/rust/split_rez.mjs EXE`
from game/ with a listener-audit build for the 19 payment prefixes.

### Copied inward installation

When Mycoweb copies Brân, retain Brân's physical position while
choosing a replacement. Keep the run cursor with the attacked
server. Run `cargo test --locked --offline --lib mycoweb` and
see [E1464](../neural/study.md#e1464-keep-the-source-of-a-copied-inward-install-through-replacement)
for the TypeScript cases. The running comparison still uses its
original pinned executables.

## Expanded catalogue probe

For E1181–82, E1185, E1190, the income probes, E1422 and E1426, use a separate Cargo target directory and build with
`cargo build --offline --locked --features catalog-probe`. Only the
`catalog-replay WORKLOAD SEEDS BREAKERS [VANILLA [REBOOT [INCOME [CONDITIONAL [DRAW [CAPACITY]]]]]]` subcommand opts in. It accepts
the pinned 22 fixed numeric breakers exported by
`../neural/offline/catalog_subset.ts --catalog` (supply the expanded
game directory before the flag). The Rust engine uses dense internal
indices and translates the observation to the 2,653-print schema.
The ordinary training commands retain the original registry.
The optional VANILLA argument is the authenticated output from
`../neural/offline/catalog_vanilla.ts EXPANDED_GAME --catalog`.
This adds 14 ice prints with shared printed subroutines, one agenda
and five identities without additional runtime abilities.
For the legal E1190 decks supply both extensions. REBOOT is the
authenticated output from `../neural/offline/catalog_reboot.ts
EXPANDED_GAME --catalog`. Private searches sort the combined
catalogue by engine print ID and retain stack order for equal IDs.

From the operator game directory, run
`python PATH_TO_NEURAL/catalog_replay.py EXE EXPANDED_GAME` with the
CPU training interpreter and Bun on PATH. Add `--scenarios` for ten
synthetic Reboot fixtures kept out of learning. For fresh legal
Unlimited self-play, set `CUDA_VISIBLE_DEVICES=-1` and run
`python PATH_TO_NEURAL/catalog_rollout.py EXE EXPANDED_GAME`.
Add `--vanilla` to either harness to select the E1185 cohort. It
includes 15 legal registrations and, with `--scenarios` in replay
only, five synthetic Reboot cases. Use `--reboot` instead for 16
legal scripted games or 15 legal self-play games on the same two
registered lists. Repeat with `--prefix e1190-b` for fresh seeds.
The rollout harness
uses the local E1100 parent and checks every transcript against
TypeScript before exercising the optimizer in memory. See the
[study](../neural/study.md) for scope and prerequisites. An
unregistered design still requires the TypeScript engine.

### Ordered income and optional draws

Use the same CPU environment with Bun 1.4.4 on PATH and
`CUDA_VISIBLE_DEVICES=-1`. From operator game/ run
`python PATH_TO_NEURAL/income_replay.py EXE` for E1325,
add `--conditional` for E1328 or `--draw` for E1334. Each mode
loads its earlier manifests in order. The harness stages the
pinned 3dff21768 TypeScript engine, validates the registrations
and checks every selected index and packed observation through
the terminal result. It also verifies fresh neural play with both
TypeScript encoders and rejects a changed payout.

The INCOME, CONDITIONAL and DRAW manifests add five, four and two
prints respectively. The opt-in registry then admits 677 of 2,653
prints. Active training retains its original registry. Corp start
matches the listeners once. Check hand sizes, counters and board
conditions when each pending instruction resolves. E1334 runs both
orders of CDO Portfolio and Nootropics Campaign. With equal hand
sizes, accepting the Portfolio draw first enables one extra credit.
With two more cards in HQ than the grip, it enables a second draw
prompt. Neither optional draw replaces the mandatory draw.

### Passive modifiers and two-round alternatives

The optional seventh manifest, CAPACITY, brings the registry to
697 prints. With the same E1334 build and environment run
`python PATH_TO_NEURAL/capacity_replay.py EXE`. Check the active
sources for hand limits, link and memory on both seats in Unlimited
and Reboot. Reject a modified MU bonus. The eight new identities
have live modifiers and cannot pass the empty-identity test for
Direct Access. The tagged branch of Communalink Rollout is tested
separately from the untagged Reboot fixture.

With the private E1415 checkpoint also available, run
`python PATH_TO_NEURAL/capacity_lines.py EXE`. This exercises
two complete native trajectories per registration using the E1415
sampler and recurrent state. Both TS paths must agree on both
trajectories before training. Only the ordinary games enter PPO.
The alternative contributes a single comparison over two rounds.
The demonstration update stays in memory and creates no checkpoint.
The locked GPU worker still uses the original 613 prints.

## Current menu replay

E1066 adds a separate `menu-probe WORKLOAD SEEDS` command for the
current TypeScript rules. It requires the explicit replay seed array.
The training and ordinary replay commands retain their original rules.
Use the current main checkout alongside the research tree. From research
game/ build the actor and run the independent referee, for example

```sh
cargo build --manifest-path bench/rust/Cargo.toml --release --locked --bin trace7-sim
python -IB bench/neural/menu_probe.py --candidate ../../netrunner/game --exe "$SIM" --bun "$BUN" --arm a --round 0
```

Set SIM to the built executable and BUN to the pinned Bun executable.
Repeat with arm b round 39 and arm a round 20. Each round has 432
games. Use `--survey` to list every failing seed and exit nonzero
on any mismatch. Use `--frozen` to measure the old rules against
the same referee. This probe pins the 613 training prints and checks
the public naming sets for Standard, Open, Starter and Boosted. Inspect
`menu_probe.py --candidate MAIN/game --membership` before updating the
mask. Coverage of these openings does not establish historical format
support or permission to change an ongoing run's referee.

## How to add a reaction

When migrating an event family, bind the entire printed listener list with
[`listeners!`](src/reactions/registry.rs). Check the owner's side, card type and
presence of a match-time condition. Keep a card's intrinsic effects separate
from listeners for the same event. Use the [install example](#e95a--install-routing-and-alternate-order-checks)
when the listener can observe the other side. A missing or duplicate binding
must be detected before a deal can depend on it. The registry test checks
the generated snapshot against TypeScript, including currently banned prints.

Use [steal](src/reactions/steal.rs) as a worked example. In one exhaustive
match, associate each listener with its allowed source, match-time facts
and handler. Keep the access server distinct from the attacked server.
Collect the live cards before persistent copies. If an effect is delayed,
retain its identity even when its public path changes. A root that sees
its own trash uses `Source::removed_root`. A later trigger from the discard
pile needs an explicit `discardTriggers` entry.

`Window::prepare` checks every queued source against its own event, which
can differ from the window's name. It keeps the first trash subject for
each physical source with `oncePerTrash`. This applies before either seat
chooses, even when only one effect matches. This check cannot detect an
omitted match or an incorrect condition on an otherwise valid card.
Keep the independent TypeScript replay before training.

For ordering regressions, add a legal opening to an existing probe family
or register a new family in [the differential suite](reaction_suite.ts).
Read its `orderCoverage` summary alongside failures. A pair appears in
`both` when each print was chosen first in a verified menu containing
both. Inspect `missing` for one-sided examples and `duplicates` for
same-print cases that require tests of physical copy identity. A family
absent from this summary has no observed same-event pair in the suite.
The suite follows newly observed pairs on alternate branches until it
has checked both first choices for each distinct pair or found an error.
With `--listeners` a missing firing also fails the suite. Read
`listenerCoverage.registrations.untracked` for events outside that check.

Use the [shared dispatcher](src/reactions.rs) for effects that can overlap, including effects that are usually singletons. The [matching and ordering rules](#e78--shared-manual-reaction-windows) follow the TypeScript referee in [engine/reactions.ts](../../engine/reactions.ts). Regenerate the [listener index](reactions_registry.ts) after a declaration changes. The index identifies potential matches. The event collector checks the zone, visibility, active text and conditions. Record both owners before calling `start`. Give the handler the original physical source and check its targets when it resolves.

| How control returns | Example |
| --- | --- |
| A handler calls `resume` once, after its final prompt | Both players' [turn reactions](src/game.rs) |
| A nested instruction restores its caller's phase and seat before the next instruction | [Purge](src/rig/hosts.rs), followed by damage or movement |
| An interrupt waits for the same priority window to return | [Encounter](src/encounter/entry.rs), including a forced encounter inside another |
| An entire run or operation must finish first | `after_effect` on the originating frame for Alarm Clock or Plutus |
| Rezzing ice opens a decision | Use [open_ice_prompt](src/approach.rs) and return through the active rez frame. If the decision installs a card, give the [install window](src/servers/installs.rs) the return to rez. |
| A decision uses money, counters or a card that will move | Store the required snapshot in a typed continuation, as for scoring, stealing or [run end](src/rig/run_end.rs) |
| A listener matches several subjects at once | Call `push_installed` for each occurrence. Resolve the original subject with `target_site` in the [rez handler](src/servers/roots/rez.rs). |
| A run stops inside an effect that still owes reactions | Keep `stop_requested` through the interrupted [pass](src/encounter/pass.rs) or success window. Enter run end once it drains. |
| An install can create another install | Match the [parent](src/servers/installs.rs) first. Let the child finish both owners' reactions before resuming the parent. |
| An operation rezzes a card | Transfer completion to [the rez window](src/effects/rez.rs). Resolve the original installation again after both owners return. |
| An event blanks identities | Check [active text](src/identity.rs) for abilities and modifiers. Keep the registered prints, counters and first occurrences. The generated `emptyIdentities` field covers only definitions with no properties. Check all other effects before expanding `can_blank`. |
| Paying for an installed run can trash its source | Carry the original installation through [tag and toll payment](src/rig.rs). The ability still starts the run if paid. Only that live copy can replace the breach. |
| A run event continues after an attempt | Return through [after_run_attempt](src/effects.rs) on a declined or unaffordable toll too. Only an actual run emits run-end reactions. |
| A hosted program blanks ice | Check the [host's current text](src/rig/hosts.rs) at match and resolution. Account for external bonuses separately from the host's text. |
| The Runner chooses a Corp card to trash | Check the [active run restriction](src/run/trash.rs) before paying or moving a direct target. An instruction may still offer all choices. Title protection requires a visible target and the run restriction expires before run-end reactions. |
| A draw may be interrupted | Pass its completion function to [draw::then](src/rig/draw.rs) so both paths return to the same instruction. |
| A card can prevent pending damage | Use [prevention priority](src/encounter/prevention.rs). Offer paid prevention again if the other player changes the amount. Match damage and trash reactions only for the resulting hit. |
| A breach forces an encounter | Call [from_access](src/encounter.rs). Use the normal encounter interpreter. Preserve the breached server, the attacked server and the accessed card separately. |

Only the top frame can resume. Use `current` to identify that frame. `resolving` also sees suspended parents. A stale order selection must leave the menu intact. Verify both orders where possible, including loss of a source, a changed target and interruption by the other seat. The menu and compact input for each seat must match TypeScript. Keep the full game verifier enabled even after an event family passes its targeted probes.

Some paths still stop for TypeScript recovery, including nested damage, simultaneous hardware costs, some nonbasic installations and combined Runner and Corp trash effects. In training the unit of acceptance is an independently verified **whole game**. Never silently skip a decision or drop an unsupported deal.

## Reproduce the checks

Run in `game/` with Rust 2024, Python 3.10+ and Bun or Node with TypeScript stripping. Generated traces include privileged information. Keep them under the ignored `.neural` folder. The examples use PowerShell 7. On other platforms use the release binary without the `.exe` suffix.

```powershell
$manifest = 'bench/rust/Cargo.toml'
$sim = 'bench/rust/target/release/trace7-sim.exe'
New-Item -ItemType Directory -Force .neural | Out-Null
cargo test --locked --manifest-path $manifest
cargo clippy --locked --all-targets --manifest-path $manifest -- -D warnings
cargo build --locked --release --manifest-path $manifest
node --experimental-strip-types bench/rust/reaction_suite.ts --verify $sim
node --experimental-strip-types --test bench/rust/oracle.test.ts
python -B -m unittest discover -s bench/rust -p "test_*.py"
bun bench/rust/oracle.ts --mode random --games 96 --seed train-smoke-a --pool starter | Out-File -Encoding utf8 .neural/trace.jsonl
& $sim verify .neural/trace.jsonl
bun bench/rust/bench.ts --mode random --games 1024 --warmup 16 --parallel 32 --seed hold-d --output .neural/workload.json
& $sim bench .neural/workload.json
python -B bench/rust/vector.py .neural/workload.json --exe $sim
bun bench/rust/oracle.ts --pool gateway --mode random --seed gateway-b --games 128 | Out-File -Encoding utf8 .neural/gateway.jsonl
& $sim verify .neural/gateway.jsonl
bun bench/rust/bench.ts --pool gateway --mode random --seed native-gateway-speed --games 256 --warmup 16 --parallel 32 --output .neural/gateway.json
& $sim bench .neural/gateway.json
python -B bench/rust/vector.py .neural/gateway.json --exe $sim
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

### System Gateway and wider probes

The four Gateway pairings matched all 92,978 menus, 93,138 state comparisons, 22,282 chance samples and 160 outcomes across seeds `gateway-a` (32 games) and `gateway-b` (128 games). The separate 256-game benchmark reproduced 147,489 prompts, 34,236 decisions with alternatives, 330,350 options, 114 Corp wins, 142 Runner wins and digest `4263571276`. Bun took 20.40 seconds, native Rust .118 seconds and the synchronous Python driver 1.22 seconds. Those are approximately 13, 2,178 and 210 games/s. Other CPU and GPU work overlapped these runs. Both benchmark paths use the same manual timing and seeded random controller.

To isolate installation, generate a trace with `bun bench/rust/install_probe.ts` and run `verify` on it. Synthetic six-card Corp lists put every target into HQ on turn one. All 247 installable Corp designs were exercised in 433 prefixes of 29 steps, with all 12,557 menus matching. The verifier deliberately exits 1 on truncated games. Require zero mismatches, zero unsupported actions, all 433 truncations and equal prefix and total step counts here. This does not test all rez, access, damage or scoring abilities.

The mixed-pool development traces used `oracle.ts --mode random --seed port-a --games 96 --limit 80` with `--pool standard` and `--pool varied`. Matching transitions rose from 867/7,673 to 3,021/7,673 in Standard and from 817/7,680 to 3,023/7,680 in varied. The latter version matched to the trace limit in 21 games and stopped explicitly in 171. Remaining stops include 66 rez effects, 45 Runner installs and 35 other card effects. A zero discrepancy count before stopping cannot establish correctness beyond those prefixes. The broader work includes conditional identity prompts, dynamic ice costs, an expanded breaker and rig implementation, and suspended effects. Keep incomplete cards and combinations outside the vector gate.

## Player boundary

`vector.py` exposes `run(workload, exe, policy)`. A callback receives a list of acting seats and returns one pair of a zero-based menu index and updated memory per row. Each seat receives only its observation, legal options, both sorted registrations with identities, and its own prior memory. Numeric card IDs are one-based in sorted print-ID order. Zero means hidden or absent. The driver keeps unrelated games and the two seats' recurrent states separate, including when lanes are refilled.

`src/batch.rs` defines the compact observation layout and fixed-width legal options. The schema differs from the Python PPO encoder. It includes both seats' public totals, visible hand and discard entries, scored cards, knowledge from an ongoing breach, active plays and choices, run and encounter state, rig and servers in order. The player can retain history through the callback. It must never receive a game seed, a lane or deal identifier, a hidden stack offset or the referee trace. In particular, searching the stack for a breaker offers the candidates sorted by print ID. The internal copy index stays private. Keep model training on the established encoder until these observations, memory and mechanics are validated for the intended pool.

The binary pipe has a six-word header, terminal pairs, six-word row descriptors, and contiguous observation then action arrays. Words are little endian 32-bit integers. See `src/vector.rs` and `vector.py`. Return one unsigned index per row. The last frame has zero active rows. Invalid index vectors are rejected before any state advances. Unimplemented transitions invalidate the batch. A vector game that reaches 6,000 prompts without a result fails the workload.

The final three observation words give the current Runner hand limit, points scored by the Corp this turn, and whether the Runner has used the identity trigger this turn. Those features distinguish the cost and reward conditions in the Gateway decks. Check the snapshot that generated any stored observations before decoding the suffix.

## Expansion criteria

Keep the TypeScript engine authoritative. Add effects with focused trigger, targeting, cost, timing and visibility checks. Then exercise both ordinary and adversarial decks against the trace generator, including all paths for delayed effects, replacements and movement between hidden zones. Repeat on new seeds and compare end-to-end rollout throughput with the same policies and timing. Starter coverage cannot establish parity for other identities, arbitrary card combinations or future sets.

### Wider Runner and Corp checks

`node --experimental-strip-types bench/rust/runner_probe.ts --verify $sim` tests all 188 installable Runner designs on validated Open lists with ordinary shuffled openings. It plays through the installation to the next Runner decision. It reports unreachable targets separately and exits 1 if any probe stops early. Use repeated `--card ID` arguments to narrow the test or omit `--verify` to emit oracle JSONL. Run `node --experimental-strip-types --test bench/rust/runner_probe.test.ts` to check setup coverage, including the 13 designs that require ice. All 188 were reachable. Of the 4,975 actions, 4,406 matched, with 50 complete prefixes, 138 explicit unsupported stops and zero discrepancies. These prefixes do not establish ability support.

The next round added Corp paid windows and start effects, several root abilities including Moon Pool and Spin Doctor, paid Runner abilities, additional run events and guarded identity triggers. The same 192 mixed-pool traces now match 4,095/7,673 Standard and 4,029/7,680 varied actions. There were no differences up to the stops. Of the 149 unsupported stops, 45 were Runner installs, 26 card effects, 19 root rez effects and 17 ice rez effects. The other 43 traces hit the 80-step cutoff. Keep this broader pool outside the native learner. The previous 576 complete traces and all 433 Corp installation prefixes passed again.

## Manual policy and PPO parity

Use `policy` for a policy/value experiment on supported pairs. It drives the same manual timing in both engines, including prompts with a single legal choice. The Rust process emits one little-endian frame per batch. The header gives magic `0x37545003`, payload bytes, active rows and terminals. Each terminal gives a deal number, winning side and step count. Each active descriptor gives a deal number and word count followed by that seat's int16 row. All header/descriptor fields and returned menu indices are uint32. The Python driver strips routing fields and results before inference, rejects hidden labels and retains separate recurrent memory per seat and deal.

The `manual-compact-2` checkpoint has a distinct schema. It uses the v2 model architecture and a subset of the features. It retains both registrations, visible faces and counters, prompts by phase/window, ordered server rows, legal card and destination pointers, access information and the acting seat's previous choice. It omits prompt text, additional fact rows, inferred history and most action previews. A language-independent mode code replaces the label hash. See `tensor.ts` for the reference built from the acting projection. The verifier checks every emitted word. Never treat this as full v2 observation parity.

```powershell
node --experimental-strip-types bench/rust/bench.ts --pool gateway --mode random --seed native-cpu-a --games 4 --parallel 3 --output .neural/tensor-small.json
node --experimental-strip-types bench/rust/tensor_probe.ts --workload .neural/tensor-small.json --exe $sim
python -B bench/neural/native.py .neural/tensor-small.json .neural/native-cpu-a --exe $sim --width 32 --depth 1 --epochs 1 --batch 128
python -B bench/neural/native.py .neural/tensor-small.json .neural/ref-cpu-a --reference --runtime bun --width 32 --depth 1 --epochs 1 --batch 128
node --experimental-strip-types bench/rust/tensor_probe.ts --workload .neural/native-cpu-a/0000.json --choices .neural/native-cpu-a/0000.choices.json --exe $sim
```

Prior timings and neural results in this section used the first compact profile. The trace verifier treats historical tensor traces with no `tensorProfile` as version one and reports counts for each profile. It rejects unknown profiles. Live drivers require the new stream magic and cannot load older compact checkpoints even with `--transfer`. Regenerate with `--tensors` to check version two.

Two text choices could previously encode identically, including the three locations Muse can install from. In the new profile, otherwise identical choice rows get their ordinal within the group in action word 21 and prior-action word 17 (zero-based). This uses only the public menu order. It does not tell the policy the meaning of that order. On port-e Standard deal 17 the first 241 decisions matched in the new profile, including the three distinct options at step 212 and the remembered choice.

Use new output directories. With zero epochs the script measures rollout only. `--checkpoint PATH --transfer` explicitly initializes from full v2 weights, retaining the original teacher ancestry. Each invocation starts fresh AdamW state. To test the 4090 add `--device cuda --bf16 --cuda-graphs`. Measure both engines with the same flags and compare trajectory hashes before interpreting throughput.

With 48 games each at 16 slots, seeds `tensor-s` for starter and `tensor-g` for Gateway, the two manual implementations agreed on 52,148 prompts, 12,307 decisions with alternatives, 116,270 menu entries and all outcomes. The test caught hidden Archives orientation and the visible counter left on Overclock after run credits expire. The four-game CPU experiment then matched all 3,476 on-policy steps and 741 decisions with alternatives. All 76 model tensors and the optimizer moment tensors were identical after one PPO epoch. This is a consistency test. The established full-pool learning curves and opponent panels still use the TS referee.

### Bypass forced passes

For a separate training profile add `--forced-passes` to **both** native.py invocations. The rule engine still visits every priority window. A sole legal Continue runs locally, without a policy sample or memory update. A choice between passing and any other action always goes to the policy. This changes the recurrent history, previous-action feature and sample stream. Keep the two checkpoint profiles separate. The pass profile uses header magic `0x37545004` and a fourth terminal word counting the bypassed passes. Replaying a saved choices file uses the setting in the accompanying workload.

On the same 96 random deals the two engines matched all retained tensors and outcomes. Automatic passes removed 36,861 of 52,148 inference calls (70.7%) and kept every one of the 12,307 decisions with alternatives. In a separate four-game training run, native and TS matched the trajectory hash, 721 model rows, 2,049 bypassed passes, 600 voluntary decisions and PPO metrics.

To time larger policies, repeat the paired commands with both 32,768-game checkpoints, `--transfer --forced-passes`, 64 games, 32 slots, Gateway and `--seed parity-n1` on the workload generator, omitting training epochs. Both engines matched trajectory hashes, including 12,144 choices and 48 Corp wins with Scratch and 23,919 choices and 34 Corp wins with imitation. Native read time fell from 9.36 to .35 s with Scratch and 11.77 to .61 s with imitation. Total rollout time was 12.32 vs 23.18 s (native vs Bun) for Scratch and 32.10 vs 30.88 s for imitation. These CPU measurements overlapped training and builds. Inference on the imitation run alone varied from 18.43 to 30.54 s. Do not infer a reliable end-to-end speedup from these timings or interpret symmetric self-play seat counts as a strength comparison.

### Longer mixed-pool replay

Additional work on Runner draw interruptions, equipment, paid abilities, ice, optional rez choices, agenda scoring and access effects brought the 188-design Runner install check to 105 matching prefixes and 83 explicit stops (4,626/4,975 actions). The audit does not enable these designs in the native player. The same 433 Corp prefixes and the 576 complete starter, boosted and Gateway games still passed.

Replace the short trace generation settings with `--seed port-d --limit 320 --games 96` to test beyond the first 80 prompts. Use `--mode random` separately with `--pool standard` and `--pool varied`. These tests exposed Hoshiko's access-dependent flip and an ordering prompt with Envelopment and Svyatogor. Rust now tracks access separately from run success. Unsupported simultaneous turn-start triggers stop before payouts. The shorter Standard trace also exposed Petty Cash in Archives. Its replay restores the click, removes the card from the game and still uses the first action.

| Seed | Pool | Matched actions | Completed games | Reached cutoff | Unsupported | Mismatched |
|---|---|---:|---:|---:|---:|---:|
| port-a | Standard | 5,202/7,673 | 0 | 38 | 58 | 0 |
| port-a | Varied | 4,721/7,680 | 0 | 34 | 62 | 0 |
| port-d | Standard | 6,606/28,991 | 2 | 2 | 92 | 0 |
| port-d | Varied | 8,117/28,723 | 2 | 7 | 87 | 0 |

Only four of the 192 longer deals completed. Supported prefixes include early games and setup choices. No coverage statistic here estimates the fraction of complete constructed matches a policy can play.

### Branching at an individual choice

Use `--pick STEP=INDEX` on a single random trace to test an alternative action, with zero-based step and menu indices. The seeded chooser handles all other steps. The oracle rejects duplicate, out-of-range and unreached picks. For example, accepting Ob during a Mavirus ability suspends the purge while the Corp searches, shuffles and installs. Declining a search target after accepting Ob still shuffles R&D.

```powershell
bun bench/rust/oracle.ts --mode random --seed port-d --pool standard --start 76 --pick 12=0 --limit 18 | Out-File -Encoding utf8 .neural/mavirus.jsonl
& $sim verify .neural/mavirus.jsonl
```

Expect exit 1 at this deliberate cutoff. Inspect `prefixSteps`, `truncated`, `unsupported`, `mismatched` and the first stop for each game in `stops`. Seven alternative paths through identity and card choices agreed for all 634 steps. Longer traces caught Wage Workers leaving play during the third install and an accessed HQ card that had to stay visible during Tao's swap. Payouts now check the surviving sources at completion. The Runner loses the access view when the breach ends.

This round also covers more printed events, operations, expend abilities, hosted programs, tag reactions, rez effects and ordering at turn start. The Runner install check reached 122/188 complete prefixes including all 13 hosted cases, 66 unsupported, 4,707/4,975 actions and zero differences. The 576 registered games, 433 Corp installation prefixes, both 96-deal tensor profiles and four neural replay games passed again.

| Seed | Pool | Matched actions | Completed games | Reached cutoff | Unsupported | Mismatched |
|---|---|---:|---:|---:|---:|---:|
| port-a | Standard | 6,888/7,673 | 0 | 72 | 24 | 0 |
| port-a | Varied | 6,638/7,680 | 0 | 69 | 27 | 0 |
| port-d | Standard | 17,544/28,991 | 6 | 25 | 65 | 0 |
| port-d | Varied | 17,750/28,723 | 7 | 29 | 60 | 0 |

Of the 125 longer stops, 42 occurred when installing Runner cards, 19 during rez and six during Pinhole Threading. The engine stops at unsupported rules. No constructed matchup has been added to the learner based on prefixes.

A subsequent independent screen (`port-e`, 96 deals per pool, 1,500-prompt cap) exposed eight new differences, including simultaneous Runner reactions and identity counters. Keep this screen separate from the earlier development counts.

### Native GPU rollout comparison

Use the same `native.py` pair as above, `--device cuda --bf16 --cuda-graphs --transfer --forced-passes`, the 32,768-game weights and `--pool gateway --mode random --seed manual-graph-d --games 256 --parallel 192 --warmup 16` for the workload generator. The neural pilots replace its random move generator. Both processes used one simulator worker. The programs started in reverse order for the second lane.

| Learner | Engine | Games/s | Voluntary decisions/s | Read seconds | Inference seconds | Arena seconds | Process wall seconds |
|---|---|---:|---:|---:|---:|---:|---:|
| Scratch | Bun | 6.29 | 1,214 | 27.50 | 11.49 | 40.72 | 44.56 |
| Scratch | Rust | 56.99 | 11,005 | .84 | 2.56 | 4.49 | 8.47 |
| Imitation | Bun | 4.68 | 1,846 | 34.73 | 16.95 | 54.67 | 58.66 |
| Imitation | Rust | 37.97 | 14,965 | 1.39 | 3.71 | 6.74 | 10.75 |

Rates use arena time, with no PPO. Wall time includes imports, loading the model and writing results. The two engines had identical trajectory hashes per learner. Scratch made 49,435 voluntary decisions across 224,570 prompts and won 192 games as Corp. Imitation made 100,898 across 194,318 and won 153 as Corp. Inference time varied despite identical trajectories. These are single paired measurements on a shared desktop, with other CPU work in progress. Do not extrapolate them to a 16-worker full-pool training job.

### Rechecking full games after the third mixed-pool screen

The next replay addressed simultaneous score, resource and tag triggers, Runner credits and counters, and timing of interruptions during an operation or encounter. Pinhole Threading keeps the attacked server separate from the accessed root. It exposes the card only after the Runner selects it and protects agendas. Tests include 49 alternative Drafter installation continuations and eight further Ansel and Scatter Field branches. All six original Pinhole decisions and four alternative agenda accesses now match. Both trigger orders with Precision Design and Project Ingatan match. The observation encoder now shares the verifier's run phase and includes public mark, hosted and counter information.

| Seed | Pool | Matched actions | Completed games | Reached cutoff | Unsupported | Mismatched |
|---|---|---:|---:|---:|---:|---:|
| port-a | Standard | 7,036/7,673 | 0 | 75 | 21 | 0 |
| port-a | Varied | 6,938/7,680 | 0 | 75 | 21 | 0 |
| port-d | Standard | 19,890/28,991 | 7 | 35 | 54 | 0 |
| port-d | Varied | 19,178/28,723 | 10 | 32 | 54 | 0 |
| port-e | Standard | 23,616/59,011 | 20 | 0 | 76 | 0 |
| port-e | Varied | 28,486/62,081 | 27 | 0 | 69 | 0 |

On this revision all 576 complete gated games, all 433 Corp installation prefixes and both compact tensor profiles matched again. The Runner probe reached 131/188 full prefixes (4,743 of 4,975 actions) with 57 explicit stops. Of the 192 long port-e games only 47 finished. Zero mismatches up to a stop does not establish support for an entire deck.

### Mixed decks and policy input checks

Use `--tensors` on the TS oracle to embed the compact observation and the prior action separately for each acting seat. The verifier checks all signed 16-bit words of the state, board and legal moves at comparable prompts. It includes the last decision before an unsupported step if the menu matches. A tensor mismatch fails the result while allowing the rules comparison to continue. Compare `differentTensors`, `tensorDifferences` and `firstTensor` separately from rules failures. A trace with no tensor data verifies only the rules.

```powershell
bun bench/rust/oracle.ts --tensors --mode random --games 96 --seed port-f --pool standard --limit 3000 | Out-File -Encoding utf8 .neural/standard-f.jsonl
& $sim verify .neural/standard-f.jsonl
```

Repeat with `--pool varied` and a separate file. A nonzero exit with a JSON report is expected if any game stops. Count unsupported actions, cutoffs and actual mismatches separately. Keep the exact per-seat deck prerequisites on the training interface while adding effects to the verifier.

The first 192 mixed port-e games with tensor validation found 3,425 differences despite matching game rules up to each stop. The fixes cover public identity counters, the destination of an install during a run and the visibility of ice subroutines in approach and movement. More coverage exposed an early refill of recurring credits. Both players get their start-window priority before the refill and the turn-start effects.

The next rules pass added trigger continuations through damage and sabotage, agenda recovery, optional power spending during breaches, Corp trash abilities and installs, ice encounters and operation choices. The revised port-e replay matched 67,905 tensors, 67,792 transitions and 78 complete games. It stopped at 113 unsupported actions and one step limit. On **fresh** port-f games the first build finished 49, explicitly stopped at 134 and diverged in nine. The first disagreements covered Corp income during a deck trash, a run fee offer, simultaneous success triggers, run-end tags, moving a hosted card, game-ending damage and a card leaving Archives during access. Once inspected, these deals are regression probes.

After the fixes the port-f replay matched 55,390 tensors and 55,252 transitions. It finished 20 of 96 Standard games and 34 of 96 varied games, with 138 explicit stops and zero disagreements. One later branch of a previously diverging game needed the opportunity to replace ice before choosing how to pay for its installation. Both port-e pools kept their previous coverage with zero disagreements. Port-a and port-d reached 14,060 and 40,814 actions respectively. The 576 gated games, 433 Corp installation prefixes and 131 of 188 Runner installation prefixes matched again. The other 57 Runner installs were explicit unsupported stops. Keep training gated until the combinations work throughout a game.

### Credits on installed cards and interrupted actions

For payment cases, generate each suite with the TypeScript engine and check the native report. Both use legal openings with valid registrations. The probes end at the decision following the target sequence. Expect exit code 1 and `truncated == games`, with `steps == prefixSteps == checkedTensors`, zero unsupported actions and zero differences.

```powershell
node --experimental-strip-types --test bench/rust/payment_probe.test.ts bench/rust/hosted_credit_probe.test.ts
bun bench/rust/payment_probe.ts --tensors | Out-File -Encoding utf8 .neural/payment.jsonl
& $sim verify .neural/payment.jsonl
bun bench/rust/hosted_credit_probe.ts --tensors | Out-File -Encoding utf8 .neural/hosted.jsonl
& $sim verify .neural/hosted.jsonl
```

Select an individual `--case` with `--split min|mix|max` for payments or `--branch use|pass` for hosted credits. All 33 payment and 36 hosted prefixes matched, including 5,042 policy inputs. They cover sources with different restrictions, repeated debits, optional and compulsory effects, and ordering two triggers from one payment. The Runner can choose the order before a depleted card leaves play. Additional checks exercise nested installs, replacement costs, current ice counters and the timing of scoring during other effects. All 433 Corp and 138 of 188 Runner installation prefixes matched. The other 50 Runner installs stopped explicitly (4,774/4,975 total Runner transitions matched).

The first pass through fresh port-g deals found five issues. These involved Editorial Division gaining bad publicity, removing virus counters, a turn-start refill, a crash when trashing a host during a program install, and the timing of an encounter counter in the policy input. One sequence now stops on a nested install and another on an unimplemented effect after the original problem. After the fixes these six suites are regression tests.

| Suite, 96 Standard + 96 varied | Completed by pool | Cutoff | Unsupported | Matched transitions | Matched tensors |
|---|---:|---:|---:|---:|---:|
| port-e | 50 + 53 | 1 | 88 | 81,290 | 81,378 |
| port-f | 33 + 45 | 0 | 114 | 71,116 | 71,230 |
| port-g | 36 + 30 | 0 | 126 | 64,776 | 64,902 |

No rules or tensor mismatches remained through those stops. Only 247/576 games finished. In particular, several encounter prevention, turn-start and rez choices are still unsupported. Keep arbitrary decks on the full referee. The separate 576 complete starter and Gateway regressions matched again.

On the Gateway benchmark above with seed `rust-e12`, the reference and both native revisions matched all counts, digest 1259351100 and 110 Corp wins in 256 games. The previous build, then this build twice, then the previous build took 145, 153, 157 and 141 ms. The added checks have a measurable cost in this small sample. This build ran at 1,632–1,670 games/s (220–225k voluntary choices/s). Bun took 23.03 s (11.1 games/s and 1,500 choices/s). These were warmed in-process random games during ongoing training, without model inference.

The next focused check revisited eleven games stopped by simultaneous identity and installed-card turn-start effects and five more stopped by Backstitching. Sable and installed effects now use a single sampled mark in either order. MuslihaT can interrupt either side of a credit trigger. All sixteen games reached the next decision with matching observations, nine finished, and seven stopped later on another unsupported interaction, including bypassing ice with Backstitching. These are follow-ups to the table, not additional games.

### More full-timing encounters, steals and payments

New cases include encounter entry and bypass order, Hush suppression, ice-dependent costs and strength, delayed or simultaneous rez and steal effects, and split payments after a steal. The verifier now retains the first rules and tensor disagreement **per game** with the trace index as well as the seed. Rejecting a listed action is a failure unless the simulator explicitly reports an unsupported or unimplemented interaction.

First contact with port-h caught a missing advancement counter at a Simulchip prompt, skipped Daeg/Hermes order and a spurious timing prompt after Send a Message. An older port-d game exposed an automatic pool debit in place of a Thule funding decision. After fixes the three complete port-h games matched, including an alternate trigger order. All three Penumbral Toolkit allocations on the port-d steal matched 139-step prefixes (use `--seed port-d --pool varied --start 32 --games 1 --mode random --limit 139 --pick 134=0 --tensors`, then choices 1 and 2).

| Suite | Finished Standard + varied | Cutoff | Unsupported | Matched transitions | Matched policy inputs |
|---|---:|---:|---:|---:|---:|
| port-e | 62 + 57 | 1 | 72 | 89,767 | 89,839 |
| port-f | 43 + 52 | 0 | 97 | 82,868 | 82,965 |
| port-g | 48 + 45 | 0 | 99 | 81,931 | 82,030 |
| port-h | 49 + 46 | 0 | 97 | 73,015 | 73,112 |

The same first six pools now finish 307/576, up from 247. Across all eight, 402/768 finished. The other 365 unsupported games and one cutoff are incomplete. Comparisons stop at the first unsupported action. Zero observed differences across 327,946 policy inputs do not establish full card coverage. Runner installation, play effects and rezzing are still common stopping points. All 576 unrestricted-length starter/Gateway regression games finished, the installation counts stayed at 433 and 138, and the 69 targeted payment prefixes still matched. Keep the general training and evaluation pool on TypeScript.

### Mixed-pool follow-up through port-i

The next pass covers additional ice and rez sacrifices, hosted Boomerang and Lampades activations, Nanuq, runner event selections and ordered triggers. New exercises include moving two revealed HQ cards without disclosing their former hand positions, choosing distinct titles to recycle, and offering both orders when a draw and a virus counter coincide. Generate the new traces with `--mode random --tensors --games 96 --seed port-i --limit 3000` separately for `--pool standard` and `--pool varied`.

The existing 768 games now finish 462 (up from 402), with 305 explicit stops and one cutoff. On first use of port-i, three positions diverged in rules or timing, and one further position had a policy counter mismatch. The fixes distinguish Runner-paid damage from Corp damage, apply tag-removal income only when the Runner removes the tags, restore GameNET income for actual credit losses and give Dewi a place in success order even when memory prevents flipping. The GameNET trace then reached an unsupported Piranhas cost. The other three finished. All five pairs of suites below are now regressions.

| Suite | Finished Standard + varied | Cutoff | Unsupported | Matched transitions | Matched policy inputs |
|---|---:|---:|---:|---:|---:|
| port-e | 68 + 62 | 1 | 61 | 93,803 | 93,864 |
| port-f | 52 + 59 | 0 | 81 | 89,835 | 89,916 |
| port-g | 57 + 55 | 0 | 80 | 90,303 | 90,383 |
| port-h | 56 + 53 | 0 | 83 | 80,489 | 80,572 |
| port-i | 56 + 54 | 0 | 82 | 79,020 | 79,102 |

All 433,837 compared inputs matched. There were 572 complete games of 960. A match through the last supported menu says nothing about the remainder of an interrupted trajectory. All 576 starter/Gateway regression games and 433 Corp installation probes passed. Runner install coverage rose to 141/188 (4,787/4,975 transitions). Keep the gate in place for arbitrary registrations. These checks measure execution and observation parity only.

### Ordering, draw interruptions and run events

The next pass added Corp operation chains with installation and recovery, Runner installs and resource triggers, first-draw interruptions during paid actions, events and success, and run timing including restricted accesses. The new port-j traces exposed three errors. Two Perfect Recall copies now offer an ordered reaction. Poison Vial no longer supplies an automatic break the engine does not offer. Audrey gains a counter only after ordinary trash reactions. Reuse all earlier traces after each correction. The new seeds became regression cases when used for debugging.

| Manual suite | Standard + varied completions | Step limits | Explicit stops | Applied transitions | Matched compact inputs |
|---|---:|---:|---:|---:|---:|
| port-e | 74 + 67 | 1 | 50 | 100,090 | 100,140 |
| port-f | 62 + 66 | 0 | 64 | 100,722 | 100,786 |
| port-g | 66 + 66 | 0 | 60 | 99,692 | 99,752 |
| port-h | 64 + 60 | 0 | 68 | 90,263 | 90,331 |
| port-i | 70 + 68 | 0 | 54 | 94,441 | 94,495 |
| port-j | 57 + 64 | 0 | 71 | 94,676 | 94,747 |

There were no reported state, menu, chance, winner or input differences over the supported prefixes. The previous five groups improved from 572 to 663 completions out of 960. Across all six groups Rust finished 784/1,152, stopped at 367 unsupported effects and reached one oracle limit. The verifier compared 580,251 inputs, including the last menu before each unsupported choice. All 576 starter and Gateway regressions and 433 Corp install probes still pass. Runner install probes match 146/188 complete prefixes and 4,807/4,975 transitions.

The fixed-list gate remains. Some event openings now work even where later choices still require TypeScript. Examples include a Corp stop requiring Shred payment, accepting the second run from Always Have a Backup Plan, a live Charm Offensive trash target and a forced Ganked encounter. Other explicit stops include nested triggers, optional installs, access replacements and still-unimplemented prints. Do not train by keeping only the games Rust happens to finish.

### Targeted plays, rez choices and the seventh mixed group

The two additional probe generators use shuffled Open decks, both registrations and ordinary player actions, including cards outside current Standard legality. Each generator accepts repeated `--card ID` arguments. Omit `--verify` to stream the reference JSONL. A check exits nonzero on a gap, so inspect its counts and first failure even for an expected unsupported interaction.

```powershell
node --experimental-strip-types bench/rust/play_probe.ts --tensors --verify $sim
node --experimental-strip-types bench/rust/rez_probe.ts --tensors --verify $sim
node --experimental-strip-types --test bench/rust/play_probe.test.ts bench/rust/rez_probe.test.ts
```

The play probes reached all 63 Runner events and 65 Corp operations, including six banned prints. The targeted paths include paying costs, preparing targets, scoring an agenda installed on a previous turn, and later windows for persistent effects. The rez probes reached 93 ice, 35 upgrades and 60 assets. These continue through rez choices and into the next decision with alternatives. Reaching the target in the oracle, matching that transition and completing the prefix are distinct checks.

| Oracle probe | Full prefixes | Unsupported | Matched transitions | Checked inputs |
|---|---:|---:|---:|---:|
| Event or operation | 92/128 | 36 | 4,383/4,788 | 4,419 |
| Rez | 144/188 | 44 | 4,436/4,745 | 4,480 |

Both comparisons had zero rule or input discrepancies. The probes identified missing Myoshu eligibility, Blueberry Diesel's ordering of stack positions, simultaneous install triggers from In the Groove and a missing hosted program in Bumi's rez prompt. The sixth-group regression set now finishes 871/1,152 games. The fresh `port-k` group added 64 Standard and 70 varied completions with 58 unsupported. After corrections all seven groups matched through 721,366 transitions and 721,703 model inputs. Rust completed 1,005/1,344, stopped explicitly in 337, and reached two oracle limits. The 576 starter and Gateway matches and 433 Corp installation prefixes passed. Runner installs reached 148/188 full prefixes, 4,815/4,975 matching transitions.

The verifier now reports `registeredGames` and `cardActions`. The former counts games per registered design regardless of copies. The latter counts selected, named plays, rezzes and activations in the full oracle trajectory and how often Rust also matched their successor state. The seven groups registered 532 designs. Across the three action categories, 477 distinct designs were selected, 442 matched at least once and 45,997 of 54,111 transitions matched. This excludes passive triggers, identities without named actions, and actions with no print in the menu. An early unsupported effect can prevent many later checks, including those for working cards. Keep the unrestricted training gate closed.

Additional native support covers paid and hosted installs, interrupted stack and heap reactions, temporary ice subtypes, replacement breaches, suspended damage during access, turn-start and encounter sequences, run taxes, and ordered Corp installation and rez effects. A returned card can cancel its pending trash trigger. A card hosted by Bling stays outside the grip for damage and hand size.

### Run interruptions and additional Corp effects

A Corp attempt to end a run can now pause for Shred or Lucky Charm. Preventing a subroutine resumes the remaining rows, so a second stop can still end the run. Voluntary withdrawals and disappearance of a server take separate paths. Focused opening sequences included both answers to each prompt, random HQ payment on an occupied root, and a success trigger that derezzes a previously revealed card. The verifier caught a missing random domain on payment and lost Runner memory of the derezzed card. Both sequences matched on replay after correction. Multiple ordered stop interrupts and some nested reactions remain unsupported.

| Probe | Full prefixes | Explicit stops | Matched transitions |
|---|---:|---:|---:|
| Runner installation | 153/188 | 35 | 4,835/4,975 |
| Rez | 180/188 | 8 | 4,675/4,745 |
| Event or operation | 101/128 | 27 | 4,455/4,788 |

The same seven mixed groups improved to 1,087/1,344 completions. The new `port-l` group finished 75 Standard and 78 varied games with 39 explicit stops. Across all eight groups Rust completed 1,240/1,536 games, stopped on 292 unsupported interactions and reached four step limits. All 869,705 verified transitions and 869,997 input comparisons agreed. The registered decks included 532 designs. Named play, rez or activation choices covered 478 distinct designs. Rust matched 454 at least once and 55,041 of 61,908 occurrences. All 576 starter and Gateway games and 433 Corp setup checks passed. These seeded workloads are regression checks. They do not test the frequency of these interactions under a learned policy.

### Complete games selected by frozen neural policies

The blind spot in the random tests was the mix of decisions. `policy_probe.ts` schedules the same registered games for both lanes before running Rust. Use the TypeScript driver to sample every action including manual timing. Save one complete list of action indices per game. Regenerate the referee tape from those choices, rejecting incomplete or overlong lists. Check the tape against the native verifier. Keep the tapes private because they include both hidden states. The compact input changes the deployment of each frozen policy, so these games measure simulator coverage only.

```powershell
$env:OMP_NUM_THREADS = '2'
& $env:BUN bench/rust/policy_probe.ts --per-pool 48 --seed policy-a | Set-Content -Encoding utf8 .neural/policy-a.json
foreach ($lane in 'scratch','imitation') {
  $dir = ".neural/policy-a-$lane"
  python -B bench/neural/native.py .neural/policy-a.json $dir --runtime $env:BUN --device cpu --checkpoint ".neural/long-d/$lane-065536.pt" --transfer --reference --epochs 0
  & $env:BUN bench/rust/policy_probe.ts --workload "$dir/0000.json" --choices "$dir/0000.choices.json" > "$dir/oracle.jsonl"
  bench/rust/target/release/trace7-sim.exe verify "$dir/oracle.jsonl"
}
```

Use PowerShell 7.4+ for byte-preserving redirection. A partial report exits nonzero. For each policy, 48 Standard and 48 varied pairings used seed 17 for sampling. The first comparison exposed a missing manual score-order prompt when Regenesis had no targets, and a payment during movement immediately after trashing the encountered ice. The latter had both the wrong run phase and a rejected grip payment. After corrections the verifier found zero state, choice, chance or input differences through each supported prefix.

| Workload | Completed | Unsupported | Step limit | Transitions | Input comparisons |
|---|---:|---:|---:|---:|---:|
| Scratch 65,536 | 70 | 26 | 0 | 84,296 | 84,322 |
| Imitation 65,536 | 73 | 23 | 0 | 62,413 | 62,436 |
| Random port-e through port-l | 1,403 | 129 | 4 | 945,207 | 945,336 |

Native rules now include more forced encounters, ice and runner equipment, paid or replacement breaches, agenda searches, event resolutions and ability ordering. The random traces registered 532 designs. Of the 478 with a named play, rez or activation, 464 were checked at least once and 59,288 of 61,908 action transitions matched. The 576 starter and Gateway games passed. Separate validated setup probes matched 433 Corp installations, 169 of 188 Runner installations, 188 of 188 rezzes and 128 of 128 plays of events and operations. The last two sets checked 4,745 and 4,788 inputs. Some nested actions, rare triggers and ordering combinations remain unsupported. Keep the full-pool gate closed.

### Full deck rotation and second frozen-policy sample

The next revision added simultaneous triggers, suspended payments, installs, damage and tag reactions, further identities, ice, rezzes, agenda effects and run-end continuations. Repeat the frozen-policy recipe above with `policy-a` and `policy-b`. To reconstruct the random suite, use `oracle.ts --mode random --tensors --limit 3000` for each row. Seeds for the first row range from `port-e` through `port-n` inclusive, each with both pools. The final four batches complete one Standard and three varied rotations including the initial 96 games per pool.

| Seed | Pool | First index | Games |
|---|---|---:|---:|
| port-e through port-n | standard and varied | 0 | 96 each |
| port-o | standard | 96 | 65 |
| port-o | varied | 96 | 175 |
| port-p | varied | 271 | 271 |
| port-q | varied | 542 | 271 |

| Workload | Completed | Unsupported | Step limit | Transitions | Input comparisons |
|---|---:|---:|---:|---:|---:|
| Scratch 65,536 | 192 | 0 | 0 | 200,308 | 200,308 |
| Imitation 65,536 | 192 | 0 | 0 | 141,627 | 141,627 |
| Random port-e through port-q | 2,674 | 24 | 4 | 1,741,109 | 1,741,133 |

No rule or tensor differences arose through the supported prefixes. All 613 playable designs appeared in these registrations. The random games selected at least one named play, activation or rez for 548 designs. All 548 had a matching transition, covering 108,116 of the oracle's 108,489 named selections. A matched transition measures the resulting state. Passive effects, other action branches and subsequent menu correctness need separate checks. All 188 Runner installation prefixes, 433 Corp installations, 188 rezzes, 128 event and operation plays and 576 starter and Gateway games matched.

This is development coverage. These deals informed the implementation. Unresolved stops include simultaneous installs, nested rezzes, Hush and access costs. Further review found risks around HQ movement during multiaccess and special identity timing. Retain the narrow native training gate and use independent traces before expanding it.

### HQ visibility, access fees and simultaneous effects

The next pass tracks Runner-visible HQ copies separately from the pool of future random targets. Steals, sabotage and installs rebase the indices. A previously seen copy stays known on installation. A regression swaps an unseen card with the top of R&D after a Poétri install and checks that the Runner's input stays identical. Added Détente hosting and returns by either player, Daniela's random grip costs, further rez effects, payment continuations, ordered triggers and install reactions. Four targeted Détente and four Daniela traces matched through all 612 steps including their action rows.

All 24 prior stops now reach a matching terminal. Replaying the entire port-e through port-q development set matched all 1,748,415 transitions and compact inputs, including 108,489 named actions. Of 2,702 games, 2,698 finished and four reached their trace limit. The two frozen-policy samples still match all 341,935 steps and the teaching and Gateway checks remain green.

The first fresh rotation used `--seed port-r --start 0` with 161 Standard and 271 varied games. Of 432 games, 417 matched through terminal state, six encountered unsupported effects and nine diverged on a rule check. Three input comparisons also differed, including a live ice subtype. A rules-complete game can still differ on a tensor. Keep the existing native workload gate. Resolve fresh disagreements, including simultaneous success, hosted cards, turn changes and ice interaction, before any expansion. Treat these games as development data once reviewed.

### Audited mixed-deck rollouts

`native.py --audit-workers N` uses a separate `shadow-policy` transport with its own frame ID. Ordinary native policy and vector commands still enforce the exact tested list pairs. The shadow command emits provisional frames. Always use the Python driver to validate outcomes before learning.

```powershell
bun bench/rust/policy_probe.ts --seed shadow-a --per-pool 48 | Set-Content -Encoding utf8 .neural/shadow-a.json
foreach ($lane in 'scratch','imitation') {
    python -B bench/neural/native.py .neural/shadow-a.json ".neural/check-$lane" --runtime bun --forced-passes --audit-workers 4 --transfer --checkpoint ".neural/long-d/$lane-065536.pt"
}
```

No optimizer runs by default. To exercise an update use a new output folder and add `--epochs 1`. `--forced-passes` resolves a single legal Continue locally. Every timing window with alternatives goes through the learner. Omitting the flag uses the same verifier and includes every forced Continue. Keep these profiles separate.

1. During rollout the driver hashes each seat's raw, unlabelled input in game order. Each item contains its byte length, its packed observation with ordered legal rows and the selected menu index. Length and index use four little-endian bytes each. The acting side and both registrations are part of the observation.
2. Explicitly unsupported or unimplemented actions retire only the affected slot. Retired games have no winner. Discard both trajectories and run the same registrations, deal index, game seed and per-seat sampling seeds from the beginning through TypeScript with fresh memory. Use the unchanged weights. Changing batch shape can affect numerical results, so record the original and replacement choices. When an audited shadow run explicitly sets `TRACE7_REPLAY_REJECTIONS=1`, a Rust rejection of a validated menu choice also retires that game. The driver reports these as rules defects. Default runs abort on these defects. Invalid indices, broken frames, observation failures and unfinished games remain fatal.
3. Independent Bun workers validate the registration pairs and replay every final choice from the initial deal using the manual TypeScript engine. Require one matching SHA-256 digest, deal ID, winner, step count and forced-pass count per game. Any illegal choice, disagreement or incomplete transcript stops the update before PPO. A successful batch records all evidence in the iteration's `.audit.json`. Only the final full trajectories enter the learner in deal and seat order.

This checks the actual learning inputs and sampled outcomes. It cannot establish full rules parity, identity of hidden state or correctness of unchosen branches. Continue to compare detailed referee traces independently. A deliberately altered digest blocked an eight-game CPU trial before saving. The unmodified trial matched the reference choices, rollout hash and updated model tensors. Replaying two deliberately retired deals in that trial also matched the original rollout hash.

### Mixed-deck audit results

In the first `shadow-a` CPU run the scratch comparison verified all 96 games after five restarts. The imitation run stopped on a wrong timing phase during an Ob installation with Tranquility Home Grid. After correcting the suspended window and several other card interactions, the same 96 scheduled deals per learner produced 192 verified outcomes. Of these, 188 completed in Rust and four were replayed entirely in TypeScript. The scratch run had 26,503 voluntary decisions and the imitation run had 39,788. These are transfer checks with both policies frozen at 65,536, using the compact input with single Continue bypass. The independent replay of all outcomes took 10.15 and 9.21 seconds respectively with four Bun processes, excluding rollout and recovery. This is a correctness check under concurrent load.

The detailed oracle suite now matches all 2,028,136 recorded transitions and inputs through `port-r`. That includes 3,130 terminal states and four capped games, plus 125,648 named selections across 552 designs. Both frozen-policy suites retained their prior matches. A fresh rotation with `--seed port-s` (161 Standard and 271 varied, starting at index zero) reached 414 matching terminal states. Four games showed rules discrepancies and 14 reached unsupported cases. Do not infer correctness for arbitrary games from the clean development run.

### Live ice and nested timing

Use `--live-ice` with `oracle.ts` or `native.py` to select `manual-compact-3`. Add `--forced-passes` to the policy driver to select `manual-compact-3-pass`. The default remains compact 2. Both encoders keep the same board addresses, menu order, wire dimensions and registered lists. A separate frame ID and checkpoint profile guard against mixing them. Only an explicit `--transfer` from a full v2 model can initialize a different profile. Skipping a sole Continue also skips the observation and recurrent update. Paid choices and the underlying timing windows remain in the game.

Compact 3 restores visible strength, the current ice, live subroutine counts and possible ends, explicit deck positions and links from pump and break actions. Selectable subroutines include public effect indicators. Use the approached physical copy to avoid identifying an unrelated piece after displacement. Unrezzed ice does not expose printed properties. Focus text, the full history features and many other previews remain absent. Refresh the small native rules table with `bun bench/rust/preview.ts` when the public templates change. The registry comparison test covers all 93 ice designs.

The updated engine handles the eighteen previous stops in `port-s`, including ordered Thunderbolt reactions, interrupted installs, credit timing, hidden HQ movements, Hush, NEXT Activation Command, identity blanking, Virtuoso's separate HQ breach and a suspended Zahya prompt across Aircheck. Replays through `port-s` now match all 2,297,849 transitions and compact 2 observations, with 3,562 terminal games and four trace caps. The 613 registered designs include 556 with named actions across 142,424 selections. The two frozen-policy suites also match all 341,935 steps.

For compact 3, replaying both saved policy suites and the `port-r` rotation matched 621,656 decisions in 816 games. Repeating the `shadow-a` command above with fresh folders and `--live-ice` exposed two further disagreements involving LEO after M.I.C. removal and a two-tag Cloud Eater trigger, plus a forced Boto encounter. After correction, new sampling verified 96/96 games in each lane without a restart, with 27,843 voluntary choices from Scratch and 45,836 from Imitation. A separate eight-game CPU PPO check matched the reference observation and action digest, sampled choices and losses.

Fresh `port-t` with the same 161 Standard and 271 varied registrations, `--live-ice` and a limit of 3,000 gave 420 matching finishes, seven unsupported stops and five rule differences. All 279,082 input comparisons before stopping matched. The ordinary native training gate remains restricted. Use independent audit for mixed lists. These replay sets measure rules coverage and do not measure model strength.

### Ordered reactions and tag payments

The twelve incomplete `port-t` games now match all 11,693 transitions through the winner. The changes cover ordered install and credit reactions, Corp public zone ordering across nested plays, returning hosted programs, additional Archives access and interrupted encounters. A Corp operation that removes tags can now pause for a Synapse install and resume the original payment or effect exactly once. Other checks cover forfeiting False Lead with fewer than two clicks and Nihilo Agent at turn start. Alternate TS choices exercise installations, payment ordering, declining optional effects and additional search branches.

The cumulative random suite through `port-t` matches 2,582,731 transitions and inputs in 3,994 terminal games and four capped traces. The 613 registered designs include 558 with named actions in 159,872 selections. Replaying both policy suites and the earlier 432 games with compact 3 still matches 621,656 steps.

Fresh `port-u` with the same scheduling recipe and compact 3 produced 415 matched finishes, 13 unsupported stops and four rule differences. All 288,658 inputs checked through those stopping points matched. Combinations of effects, especially simultaneous and interrupted actions, still require verification. Keep the native workload gate and independent audit.

### Verify completed games during rollout

Add `--stream-audit` to `native.py --audit-workers N` to replay each complete game in the first available reference worker. A retired game only enters the audit after it plays through from the beginning in TypeScript. Its original deal ID and new choices replace the provisional ones. Require all worker exits, submitted choices, input schedule and ordered replay evidence to match before entering PPO. With streaming, `audit_s` measures the final wait. Much of the verification work takes place during `native_s`. Compare total time as well.

The optional `--pump-gae` uses the same actor-credit experiment as the full learner. With eight deals from `policy_probe.ts --seed stream-a --per-pool 4`, compact 3, forced Continue bypass, that flag, two Bun workers and one CPU PPO epoch, streaming matched the sequential check on every choice, game digest, winner, policy parameter and optimizer tensor. Both counted 109 eligible windows among 1,178 voluntary Runner decisions.

### Replaying the policy protocol without inference

Set `TRACE7_POLICY_THREADS` to an integer from 1 to 64 (default 1) to parallelize the native policy transport. The pool is capped by active capacity. The caller handles one shard, assigns new deals in slot order and validates each entire response before dispatching any action. Workers reuse encoders. The caller drains small trailing batches locally. Game IDs, recurrent observation history and output ordering stay stable.

```powershell
python -B bench/rust/policy_bench.py .neural/check-scratch/0000.json --exe bench/rust/target/release/trace7-sim.exe --threads 1 2 4 6 --repeat 5
python -B bench/rust/policy_bench.py .neural/check-scratch/0000.json --exe bench/rust/target/release/trace7-sim.exe --threads 1 6 --repeat 2 --bun bun
```

Supply a complete audited iteration reproducible on the native engine with its adjacent choices and audit files. An untimed native pass checks every per-game digest. Timed passes check all terminal rows and the ordered frame hash, excluding only the runtime-specific magic number. The clock includes process launch, rules, observations, pipes, hashing and shutdown. Response construction, inference and learning are excluded. Warm rates use the middle 80% of requests. A decision requires multiple legal options. This distinction matters when many visits are forced.

On the 96-pair compact 3 `shadow-a` transcripts at 65,536 games with forced Continue bypass, Scratch made 27,843 choices in 106,079 rules steps, Imitation 45,836 in 82,985. Medians from five native repetitions per thread setting follow. Every frame and outcome agreed. Timings vary under concurrent training.

| Lane | Threads | Wall s | Games/s | Decisions/s | Warm decisions/s |
|---|---:|---:|---:|---:|---:|
| Scratch | 1 | 0.326 | 294 | 85,380 | 103,508 |
| Scratch | 2 | 0.272 | 353 | 102,364 | 135,886 |
| Scratch | 4 | 0.279 | 345 | 99,921 | 139,661 |
| Scratch | 6 | 0.262 | 367 | 106,351 | 151,455 |
| Imitation | 1 | 0.333 | 288 | 137,505 | 147,352 |
| Imitation | 2 | 0.260 | 370 | 176,573 | 200,010 |
| Imitation | 4 | 0.263 | 365 | 174,300 | 202,197 |
| Imitation | 6 | 0.250 | 384 | 183,398 | 214,466 |

A separate two-pass check interleaving Bun 1.4.4 with one and six Rust threads also matched. Single-process Bun took 25.08 and 26.02 seconds for Scratch and Imitation respectively (3.84 and 3.74 games/s, 1,112 and 1,783 decisions/s, 1,138 and 1,848 warm decisions/s). Six Rust threads took 0.274 and 0.279 seconds. These are replay speeds for the manual timing protocol. A full trainer also runs the policy, packs trajectories, verifies mixed games and learns.

### Multi-card reactions and full manual timing

Replays through `port-u` now match 2,876,421 transitions and neural inputs across 4,426 terminal games and four trace caps. All 613 printed designs appeared in registrations, and 559 appeared in 178,343 named selections. The 17 repaired games in the last rotation account for 12,892 decisions. Both prior policy suites and the independent compact 3 replays also passed.

New coverage includes alternative Plutus costs, interrupted damage, program replacement, suppression and restoration of active ice, simultaneous rewards, run restrictions and the exact timing of terminal damage. The Corp chooses how to order Méliès U and Adrian Seis before resolving the secret campus choice. The menu is the same for each private selection. Tucana and the stolen agenda can now resolve in either order for The Basalt Spire and Send a Message. Reversed-order and search branches were checked with the TypeScript oracle. Complex nested effects still have explicit unsupported paths, including simultaneous Airblade and Prana prevention. Retain the mixed-game audit.

### Visible subroutines and manual replay

`oracle.ts --subroutines` and `native.py --subroutines` select `manual-compact-4`. This includes the compact 3 live ice features. A serialized schedule sets both `live_ice` and `subroutines` to true. The wire adds 8 to the compact 2 header with independent offsets of 1 for sole Continue bypass and 2 for provisional play. Older observations, prompt histories and policy checkpoints keep their own profiles. Add the same flag to `profile_trial.py` to compare full, compact 3 and compact 4 under unchanged manual timing and isolated controls.

Zone 24 holds each visible subroutine with links to its ice and server, including changes during play. The new facts follow the existing faces. Rebuild the action offset before remembering that seat's selection. At 65,536, the TypeScript comparison with the full encoder matched 1,282,875 such rows in 189,064 manual prompts across 96 recorded games per learner. This includes validating both references on each side. For the archived workloads use `input_probe.py TRACE --games 96 --subroutines --runtime bun` without a checkpoint. No action values or hidden labels are needed to compare visible fields.

Through `port-v` the differential corpus reached 4,858 terminal games and four capped prefixes. All 3,164,205 transitions and policy inputs matched. The registrations used all 613 printed designs, with 561 occurring among 196,164 named selections. This includes the timing of the Synapse install before the Oracle Thinktank shuffle, simultaneous access rewards, paid install reactions, redirected runs and copied optional draw effects. A separate eight-game compact 4 check with forced Continue bypass matched all 2,566 voluntary decisions, resulting parameters and optimizer state between streaming and end-of-batch audits. Keep the referee active on mixed lists. The first fresh `port-w` check still retired six of 432 games, and a frozen Scratch policy exposed an expired boost after ice left play.

### Portable public captions

Use `--captions` for `manual-compact-5` in the oracle, native trainer and profile comparisons. It includes live ice and visible subroutines, with a wire offset of 12 from compact 2 before the independent bypass and provisional flags. The optional `-pass` profile omits sole Continue decisions. Preserve the profile when resuming a checkpoint. The compact encoder reconstructs historical UTF-16 codes from structured, visible choices. It uses the same codes for each player's own previous choice. Unknown templates leave the extra features neutral. Explicit action modes retain their existing encoding.

Rust and TypeScript share [the original compact vocabulary](compact_titles.json). Look up only the acting seat's visible print ID. Keep every existing entry fixed across title edits, translations and prompt changes. For a new print, add its ID in sorted order and verify that the previous mapping is unchanged before recording a new digest in `captions.test.ts`. Check both checkpoint compatibility and the native replay against the independent TypeScript referee. The full v2 encoder has used structured choice fields since E356. A frozen full checkpoint requires its original encoder.

On the first 12 Standard and 12 varied traces of the W check, excluding sole Continue, 23,227/24,603 offered captions, 4,545/4,929 chosen captions and 4,546/4,929 prompts matched the full encoder's English hashes. No formerly distinct rows merged. That measures representation coverage. Compare win rates separately on identical deals.

Through `port-w`, 5,290 terminal games and four capped prefixes matched all 3,438,987 transitions and policy inputs. Registrations included 613 designs and 561 appeared in 213,196 named selections. Regressions include Sisyphus re-encounters, boosts after ice leaves play, Slap Vandal payments, Azef and Ganked! timing and the extended Starlit Knight counter range. Both 65,536-game learners matched all 96 compact 4 audited games without recovery (28,104 Scratch and 40,296 Imitation voluntary decisions). Under compact 5 the same policies chose different lines. All 96 Scratch games passed natively and three Imitation games needed replay, so retain the independent oracle.

### Mixed-list policy audit

Through `port-x`, 5,722 terminal games and four prefixes match across 3,719,746 transitions and neural inputs. The six distinct failing lines from X and the compact 5 Imitation pilot now pass, including both Topan orders, regaining Winchester's final trace, competing Sacrifice Zone rewards, a memory limit reduction during a run, Tranquility before a free rez and a forced Event Horizon encounter. For loss of memory, keep offering programs that can still form a minimal set. Finish the batch including hosted children before Knickknack pays and draws.

With `--captions --forced-passes --stream-audit --audit-workers 3`, the 65,536 policies now both finish all 96 `shadow-a` games without recovery. Rollout hashes stayed identical to the earlier independent audit. A separate eight-game Scratch PPO test matched 1,998 voluntary actions, the per-game evidence, all weights and optimizer state between end-of-update verification and streaming verification.

Two interleaved replay repetitions of each lane used identical legal decisions, input hashes and results. Both training and the larger tests occupied this PC. Mean times and rates below are arithmetic means of the individual passes. The timing includes starting each simulator and exchanging the policy frames. Warm means the middle 80% of requests.

| Policy | Engine | Mean seconds | Games/s | Choices/s | Warm choices/s |
| --- | --- | ---: | ---: | ---: | ---: |
| Scratch | Bun | 41.48 | 2.33 | 629 | 659 |
| Scratch | Rust 1 thread | 0.52 | 183 | 49,318 | 53,390 |
| Scratch | Rust 6 threads | 0.30 | 316 | 85,232 | 103,843 |
| Imitation | Bun | 29.80 | 3.34 | 1,479 | 1,598 |
| Imitation | Rust 1 thread | 0.90 | 112 | 49,588 | 54,211 |
| Imitation | Rust 6 threads | 0.58 | 185 | 82,102 | 97,881 |

Run `policy_bench.py PATH/0000.json --exe EXE --threads 1 6 --repeat 2 --bun BUN` against each complete audit. These numbers exclude live inference, PPO and independent verification. The two Imitation six-thread passes alone ranged from 123 to 248 games/s. Continue to require the audit on wider registrations. In the first 108 of the 432 matchups at 98,304 the verifier detected a scoring difference in Scratch between two apparently legal games.

### Agenda scoring and wider policy checks

Use `node --experimental-strip-types bench/rust/score_probe.ts --verify EXE` to exercise legal scoring prefixes for all 59 printed agendas, including seven banned in Standard. The verifier checks each decision through the scripted follow-up. The first sweep stopped on eight unimplemented effects. After adding them the reference and Rust agree through all 3,941 steps. These cases include overadvancing, activating abilities on nine designs, redirecting runs, replacing attacked cards, a prevented successful run that still breaches, and paying out limited effects per copy. Scoring and stealing have different consequences. Test them separately.

Use `runner_install_probe.ts --verify EXE` the same way. All 16 prefixes matched across 2,104 transitions, including both orders of simultaneous effects. The 25 new regression games from the mixed registration sweep now agree through 25,094 transitions on the recorded lines. These include interrupted installations, gaining and losing subroutines, copied subroutines, access counts when HQ changes, income operations entering Archives and multiple Tsarevna restrictions in one run. Restrictions belong to physical copies so that a later ice at the same location does not inherit them.

Generate the whole mixed schedule with `policy_probe.ts --seed shadow-full --shards 4 --shard I` for I from 0 to 3. This chooses 432 pairs before play and interleaves the two pools. Each lane uses all four disjoint shards. At 98,304 training games a fresh sample from the corrected policies exposed another discrepancy outside the fixed regressions. A rezzed Tucana trashed during access must persist through that run. The verifier detected an illegal action number at step 863. Keep using the independent referee.

### Recovering a disputed native game

By default the streaming audit stops the update on the first disagreement. With `native.py --audit-workers 3 --stream-audit --repair-mismatches`, keep the provisional choices and referee evidence in `.disputed.json` and `.disputes.json`. Retry only well-formed transcript disagreements or a valid contradictory terminal, using the original registration, seed, ordinal, both fresh recurrent states and unchanged weights in TypeScript. Replace both complete seats together and replay them again with an independent strict worker. Check every other deal against its original evidence. A worker failure, changed schedule, malformed response, incorrect deal or failed retry still rejects the batch. Missing native effects already use a separate whole-game retry before this check.

For a regression test use the earlier mixed-deck binary on shard 3 of each 98,304 learner. Six explicitly unsupported games and two disputed native finishes were replaced across 216 games. The disputed games included an invalid action and a digest-only disagreement. Both final choice files, all 216 reference records and both complete rollout hashes matched a corrected native run with zero retries on that shard. This equality is a result on these CPU workloads. GPU batching can alter action sampling when a game is rerun individually.

### Ice and agenda theft

Run `node --experimental-strip-types bench/rust/ice_probe.ts --verify EXE` and `node --experimental-strip-types bench/rust/steal_probe.ts --extras --verify EXE` from the game directory. Each sweep uses the TypeScript rules to choose a legal prefix, including a request after the effect. Compare every available state, action menu, chance result and policy input on that line.

* All 93 ice, including three banned designs, matched through 4,872 transitions. There were 184 subroutines fired across 92 designs and a forced Tithe encounter from Kōnjin. Eight extra lines matched through 834 transitions, including preventing copied Tithe damage with Airblade and resuming the original encounter.
* All 59 agendas, including seven banned designs, matched through 69 prefixes and 2,657 transitions. Three lines declined a steal cost. An active Tucana trashed during access can trigger from Archives for the rest of this run. The checks include both trigger orders and the source location.
* Multiple swaps with Yagi–Uda can put the original physical copy back into play. Its new face-down slot must never identify it as the former encounter. Compare the Runner's observations across different private choices, including the prepared response. The TypeScript regression also checks the spectator. Fired and broken rows belong to the former ice.

The revised engine pair matched the accumulated 5,722 terminal games and four capped prefixes through 3,719,746 transitions and input checks. Across the 613 registered designs the fixed traces contain 230,660 named selections on 561 designs. Also replayed the previously audited 98,304 policies in compact 5 with forced Continue bypassed. All 432 Scratch games (409,605 steps, 131,331 voluntary choices) and 432 Imitation games (336,797 steps, 173,978 voluntary choices) now finish natively with the same reference outcomes and policy input hashes. These are recorded actions without new network inference. Keep verifying fresh trajectories before training. A registered design need not fire every effect or interact with every other card in those games.

### Direct Access and suspended identity text

Use `node --experimental-strip-types bench/rust/identity_probe.ts --tensors` and repeat with `--reactions`. Pipe the JSON lines into `EXE verify -` with byte-preserving redirection. The main probe pairs an ordinary run with the event on all 16 registrations containing Direct Access in rounds 0 through 7. The additional lines check damage with Âu Cơ and repeated tag opportunities with Reality Plus. Thirteen of the 36 prefixes originally stopped at the identity guard. All 2,180 transitions and observations now match, through the start of the next Corp turn.

Use `node bench/rust/identity_probe.ts --corps --tensors` to pair the same Zahya list with every Open Corp identity. For each Corp the two branches share a legal opening, steal on R&D and reach the next Corp turn. The 54 prefixes covered 3,284 menus and input tensors. The verifier reports an incomplete game for each deliberate cutoff. Require zero mismatches, tensor differences and unsupported cases, with all steps checked. The Rust HQ test also covers the starter-only Corp and both shuffle answers. Future identities still require a review of their listeners, modifiers and costs.

Suspending printed text can consume a first opportunity without granting its reward. For example, a second theft after the event does not grant Epiphany a counter. Optional once-per-turn abilities such as Ob can still be used afterwards. Hoshiko checks the fact that an access occurred at turn end, after the event has finished. The identity remains visible throughout. Other unverified combinations still require reference recovery.

### A Teia during a swap

Run `node --experimental-strip-types bench/rust/teia_probe.ts --verify EXE`. Use `--card tatu_bola --variant stack` without the verifier to emit one replay. The 17 cases previously stopped at three guards. After saving the interrupted run window and returning to it after the free install and any replacement decisions, all 1,079 transitions and input checks match. This includes returning to an approach after Mitra, returning to movement and granting Tatu-Bola's four credits only after the install, and the Runner's decision to jack out after Yagi-Uda. A declined first opportunity suppresses the repeat offer. Simultaneous grid reactions and forced encounters can still require a TypeScript retry. The accumulated mixed-pool set also matched through all 3,719,746 steps.

### Deep Dive outside a run

Use `node --experimental-strip-types bench/rust/dive_probe.ts --verify EXE`. Eight cases on unmodified training lists reached the old guard, including a choice with hardware already in play. The shared access resolver now handles theft, trash and associated payments. Like Détente, a single access outside a run must leave the run indicator absent. The second card costs a click and starts a separate access at index one. Only the exact copy left in place is excluded. Taking the first card shifts the remaining selectable slots. Return and shuffle only cards still set aside. All 578 transitions and observations in the eight prefixes matched, including declining the second access and taking two agendas. These probes end after the resolution and do not assert coverage of every access effect.

### Audited training replays with long Archives runs

To inspect one recorded training game with the original registrations, chance seed and action indices, run from the game directory. Use the full round file and final choices array. For example, the first game below is the Spree list in the initial mixed trial.

```sh
node --experimental-strip-types bench/rust/policy_probe.ts --workload RUN/scratch/0000.json --choices RUN/scratch/0000.choices.json --deal 109
```

Pipe the JSON lines to `EXE verify -` with byte-preserving redirection. Omit `--deal` to check the full round. For a profile that bypasses sole Continue, reconstruct those steps from the current TypeScript menu only. This checks every manual state, menu, chance transition and input with ordinary previous-action history. The separate streaming referee in `audit.ts` uses the actual neural history, where a bypassed Continue never enters memory. Use the original round file even for a game that required a retry. A retry subset has different local indices.

The first three rounds at 131,072 Scratch games completed 1,296 verified games. The fourth stopped before training when deal 416 exceeded the old limit of 6,000 transitions. On CPU the same deal and weights also reached that limit in TypeScript. By turn 42 it had offered 1,421 access decisions. The first 3,963 choices from that CPU rollout matched a repeat through the original cutoff. With a 24,000-step training safety limit the Runner won at 7,597 transitions, including 2,453 forced passes. The Rust replay matched all 7,597 steps, inputs and menus and 7,598 states. Evaluation limits remain unchanged. An incomplete rollout still fails the training update.

### Mixed self-play regressions

The revised binary replayed 15 affected games from the first three rounds to their recorded terminals across 14,263 transitions, menus and compact observations. These are the final independently checked choice arrays. Some of the first provisional indices no longer identify a legal move once an earlier menu is corrected. Retain both transcripts and compare fresh play separately.

* Keep pumped strength through interrupted resolution when ice trashes itself. Order the printed and threat pumps of Pressure Spike consistently. Finish the Seraph reward before priority. Hush suppresses entry text and strength bonuses on further ice while preserving printed subroutines.
* Offer the Corp the correct ordering of Working Prototype with Grubber and Bumi, including a targetless trigger. Preserve the trash order choice with Âu Cơ before finishing Hafrún or Anemone. Pay Daily Quest after the Runner's success abilities, including the entire Ngā decision.
* Spree offers moving an installed trojan in eligible priority windows, spends a counter after choosing the program and exposes only the legal ice on the attacked server. Use `node --experimental-strip-types bench/rust/spree_probe.ts --verify EXE`. Nine legal lines matched all 458 steps, including a repeated move, duplicate copies, unrezzed ice and bypass timing. More complex changes to live ice text or a nested encounter can still require recovery.

### Duplicate events during Gachapon

Event counters belong to the physical copy resolving in the play area. When Gachapon sets aside or removes another copy of the same design, reconstruct the counters solely at the resolving event's slot. On two Standard cases with Overclock and Spree, the former implementation disagreed on 12 of 50 observations each, first at step 29, despite agreeing on the rules. Both 50-step replays matched after the fix. The regression also checks a third copy removed before play. The second audited training trial retains its already frozen binary and uses the independent TypeScript referee for any affected deals.

### Run history in compact 6

Use `--run-history` with `oracle.ts` or `native.py` for `manual-compact-6`. This enables live ice, visible subroutines and captions as in compact 5. Workloads specify `run_history: true` alongside the three prerequisite options. Header magic starts at 0x37545013, with increments of one for bypass and two for provisional output. The menu and Corp inputs are unchanged.

The Runner gets the current turn's success flag and successful HQ, R&D and Archives flags in state fields 28–31. Server rows (zone 14) use fields 16 and 17 for observed visits and whether the Runner saw success, breach or access there this turn. A visit starts when a projected run target differs from the previous Runner observation. Redirects count. An observed breach can occur without success. Root rows (zone 16) use field 17 for turns since first seeing this installation in a consecutive sequence of Runner action menus. Installation handles are used only for matching, never as features. Each deal starts with empty history. The `-pass` profile omits sole Continue decisions from memory and previous actions. Expanded oracle traces include them.

Exercise both perspectives with `node --experimental-strip-types bench/rust/oracle.ts --pool starter --mode runs --run-history --games 2` piped to `trace7-sim verify -`. Use streaming replay for the exact bypass observations. The two-game concurrent policy test checks that history cannot move between games.

### Replaying recovered games

For a single verified compact 9 update, extract the numbered JSON
files together, including the ready marker, into an isolated directory.
From `game/` run the command that matches the failure.

    bun bench/rust/recoveries.ts --conflict PATH/0006.json --exe EXE
    bun bench/rust/recoveries.ts --conflict PATH/0026.json --invalid-choice --exe EXE
    bun bench/rust/recoveries.ts --retired PATH/0007.json --exe EXE

Use `--conflict` when both engines reached a terminal and disagreed on
observations, steps or the result. The check requires the original
referee receipt and the separate accepted receipt. It verifies the
saved inputs against the marker, replays each transcript through both
TypeScript observation paths and compares Rust at every step, including
automatic passes. Original choices that no longer form a complete TS
game fail this check.

Add `--invalid-choice` when the referee recorded an out-of-range
selection. Both TypeScript readers must reject the original at that
step and agree on the legal prefix. Compare Rust on the prefix plus
a diagnostic continuation using Continue or the first legal option.
Complete disputes still require their full terminal receipts. Check
the accepted replacement independently in either case.

Use `--retired` for an unfinished native game. Keep the exact prefix
and extend it in TypeScript with Continue or the first legal choice.
Only use that extension for diagnosis. Both commands also check the
accepted replacement. Neither writes trajectories or updates weights.

From `game/`, run `bun bench/rust/recoveries.ts --lane .neural/native-b/scratch --exe EXE` and repeat for Imitation. Add `--disputed` for games that originally finished in Rust but disagreed with TypeScript. The full set also contains games explicitly declined by the old binary. Check the recorded deal sets, replay each **accepted** choice sequence in TypeScript and require the original digest, result, step and automatic pass counts. Then compare the current binary with the expanded trace, including all automatic passes. Each line reports either success or the first unsupported operation or divergence. The final line sums coverage. A nonzero exit means at least one case remains unresolved or the evidence itself was invalid. Keep the original failed choices too. A corrected earlier menu can change the meaning of later indices.

The second training batch exposed interactions outside the earlier replay corpus. The corrections cover original rez restrictions and trigger order for Ob, Yákov and Laboratory, including no-target effects. Keep current encounter strength and hosted effects in sync after installation, bypass or trash. Preserve priority through the last click, damage, a tag removal, a shuffle and a delayed draw. Distinguish physical copies in Vera, the breached server from the attacked one in Perfect Recall, and the first and second Read-Write Share effects. Further simultaneous triggers and nested abilities can still require TypeScript. All of these changes apply to the offline simulator.

### Compact 7

Use `--corp-text` for `manual-compact-7`. Workloads include `corp_text: true` and all prerequisites through compact 6. Header flags add four to compact 6. The additional caption hashes encode the available credit withdrawal on Regolith Mining License, Mavirus's purge choice, the remaining Wall to Wall options and Key Performance Indicators' ordering choices. Preserve the selected action's revised caption in memory. Inputs come solely from the projected source, visible counters, prompt progress and legal options. Unknown templates keep the previous code. This profile leaves Runner observations unchanged. A 48-game comparison of the two implementations checked 39,542 transitions, legal menus and observation tensors. Targeted tests also cover rare prompts.

Use `--access-links` for `manual-compact-8`. This adds `access_links: true` to compact 6 with no Corp text. The magic starts at 0x3754501b with the same bypass and provisional increments. For a basic Runner steal, trash or leave, the projected focus must identify the same card instance as a visible HQ, Archives or server root face with the same print. Keep the synthetic access face even when redirecting. Keep the original link for R&D, unresolved copies, hidden identities and access tools. Update the action's site and position from its target if present, otherwise from the source. Retain this action for the next encoded prompt in that seat. No instance identifier enters the tensor.

For differential checks, pipe `bun bench/rust/oracle.ts --pool varied --seed e138-fresh-varied --mode random --games 96 --access-links` to `trace7-sim verify -`. Repeat with the Standard pool and `e138-fresh-standard`. To include the internal trigger trace, use the `listener-audit` Cargo feature, preload `bench/rust/listener_preload.ts` in Bun and pass `--listeners`.

### Replaying every accepted game

Use the [compact replay command](../neural/README.md#replay-all-accepted-manual-games) on the two native-b lanes. On the E48 release, all 6,912 accepted games reproduced their original TypeScript policy digests, terminal results and lengths. That covers 5,865,808 steps including automatic passes and 3,050,634 compact rows. The expanded TypeScript comparison also matched all 50,988 Scratch and 69,399 Imitation steps in the 122 recovered games. The original E40 run still needed those recoveries. Correcting and replaying the old choices cannot estimate the new error rate during live sampling.

The additional rule work covers the following interactions.

* Pending rez effects track the original installation and physical card. Recheck after trashes and derezzes before paying an effect, including during nested reactions. Preserve Barry Wong, Valentina and Ob interruptions, repeated score and steal triggers, and the correct agenda for Send a Message after Divested Trust.
* Encounter continuations account for Ganked!, Konjin, copied subroutines, Zato and the original ice's location. Hush suppresses the affected copy. Damage, tags and further prompts return to the appropriate continuation.
* Keep Argus Crackdown damage and a delayed Daily Quest payout in order. Separate the additional A Teia install from targets of Mitosis. Respect card-specific credits for Q-Loop and Paule's Café. Order Ghosttongue and Topan install damage as the player chooses.

For the next legal-play checks, use `oracle.ts --pool standard --seed port-y --start 161 --games 161 --mode random --corp-text --limit 6000` and repeat with `--pool varied --start 271 --games 271`. E47 passed 428 of the 432 games. Three games stopped explicitly and one menu differed. All four cases above and alternate trigger choices became regression tests. E48 matched all 106,285 Standard and 176,087 varied steps with no truncation. Complicated simultaneous triggers and nested abilities still require the independent referee.

The cumulative random corpus from port-e through port-y checked 4,002,118 steps in 6,154 complete games and four capped prefixes. All menus, transitions and compact tensors matched through those recorded steps. All 613 designs appeared in registrations. Logged play, rez and ability selections covered 562 designs across 248,029 actions. These measures count the actions actually taken. Identities and passive effects need separate tests. A capped prefix is never a training result.

### Same source, different occurrences

Run `node --experimental-strip-types bench/rust/rez_order_probe.ts --verify EXE`. The ten legal lines begin at the opening hand, choose either ordering and check the return to priority. The E48 binary diverged on all ten. The correction passed 764 steps including compact 7 tensors.

* When Lightning Laboratory rezzes two ice together, the same active Working Prototype can react to each. The two choices name the source and the individual ice, in selection order. Resolve both before Runner priority. Harvester and Echo are also tested in Rust. More complex mixtures of listeners require recovery.
* A low-threat Ablative Barrier still takes part in manual ordering. Check threat when resolving the effect.
* Echo offers an order even when the ice is not harmonic. Ordering Brasília first may derez Echo. A derezzed source no longer receives power.

The verifier now compares the public target of a repeated trigger. The previous comparison could check the source while overlooking a different subject. This exposed an additional mismatch for Hiram at step 1,615 of `port-t/154` in the varied pool. Use the Runner's public discard positions for simultaneous hardware trashes. Leave a private look at R&D out of the public menu. Compact 5 through 7 still use the same observation fields and distinguish options by menu position. The expanded rule comparison checks more detail than a compact policy digest.

### Archived queues for performance testing

`trace7-sim replay-policy WORKLOAD SEEDS` is a provisional binary stream for the [frozen throughput benchmark](../neural/README.md#frozen-queue-benchmark). The mode must be `policy`, with the marker seed `frozen-replay`. Supply one registration pair per game. SEEDS is a separate JSON array of full deal seeds. Consecutive ordinals within a prefix must increase by one. A new prefix may start at any ordinal, without revisiting a previous prefix. This keeps the chance stream independent of queue grouping and refill order. Both training commands reject this marker and embedded seed overrides.

### Mixed rez reactions during an approach

From `game/`, run `node --experimental-strip-types bench/rust/rez_mix_probe.ts --verify EXE`. The E51 simulator declined every one of these cases. E54 matched all 28 prefixes across 1,000 decisions including the compact 7 tensors, chance events and priority after the interrupted effects. It also matched all ten previous rez order cases and the 6,912 accepted native-b games. These probes exercise manual timing.

* Working Prototype and Cybersand Harvester may resolve before or after Wave. Accepting the search changes R&D's order even if the Corp chooses no card. Declining before searching leaves R&D untouched.
* Klevetnik and Ablative Barrier can suspend the same order while the Corp chooses a resource or an install destination. Counters on pending sources wait for the entire printed ability.
* Echo can join that queue. Preserve the physical source and the original harmonic condition when an earlier reaction opens a prompt. A pending source that left play cannot donate its ability to a replacement.

A new `port-z` run starting at indices 322 and 542 respectively matched 159 of 161 Standard games and 269 of 271 varied games on E54. One game stopped explicitly and three differed at a state or projection field. Passing the existing archive does not establish general parity.

### Cross-server rez and access payment regression cases

E55 matched all 161 Standard and 271 varied `port-z` games, including 290,462 tensor and menu comparisons. The same binary matched all 6,912 previously accepted native-b transcripts including 122 recoveries. Changes came from inspecting these failures, so this is regression evidence. The independent TypeScript referee remains enabled.

* A Grid at the attacked server can boost ice rezzed elsewhere by Send a Message. Offer only other rezzed ice as the cost. Resume the original breach when the choice resolves or no target exists. Multiple simultaneous reactions during this agenda are still guarded.
* Keep the accessed agenda in view during a split steal payment. A bad publicity credit prompt for that fee has no target, whereas a credit on a specific installed source still points to its source.
* Installing a known card from Archives with The Powers That Be may open the reveal prompt before the agenda finishes. Preserve the original scoring continuation and the order of any income.
* Plutus playing Petty Cash from Archives grants the bonus click after income, including after an optional Zwicky draw.

Across the E55 random tensor archives from `port-e` through `port-z`, 6,586 complete games and four capped prefixes agreed for 4,292,580 decisions. The registered lists contained all 613 designs. Play, rez and ability events exercised 562 different designs in 266,145 matched actions. Registration does not establish that every triggered ability and ordering has been tested.

### Grouped Laboratory reactions

E56 shares the rez queue between ordinary reactions and simultaneous ice rezzes. Freeze each matching physical source and affected ice when collecting the triggers. Both selected ice are active for both events. Recompute the menu after each choice so that only repeated triggers from the same source need a disambiguating subject. A replacement card in the old slot cannot inherit an effect.

Run `node --experimental-strip-types bench/rust/rez_order_probe.ts --case lab-mix --verify EXE`. The two target orders and 24 permutations per order matched all 48 TypeScript prefixes and 4,944 compact 7 decisions. With the default order and mixed approach suites, 86 prefixes and 6,708 decisions agreed. The E56 build also matched all 6,912 accepted native-b games. Continue to send unsupported mixtures of printed Laboratory reactions and other listeners to the referee.

### Interrupted breaks and pass effects

Two fresh native-c deals exposed gaps before the first Scratch update. E57 suppresses Vertigo's pass text with Hush attached and waits for Pichação's optional click before checking the Runner's remaining clicks. E58 checks the current ability budget before each additional break. Against Gold Farmer, paying first from the pool leaves the run credit for the second activation. Spending the run credit first can leave the ordinary credit exposed to a loss, ending the plan with a live subroutine.

E58 agreed with the referee on all 853 recorded steps of deal 150 and 1,145 of deal 257. The latter also agreed through step 1,154 with default choices after the recorded prefix. Five additional pass cases agreed through 230 choices and the 6,912 accepted native-b transcripts matched through 5,865,808 steps. These are regression checks. The new pilot reuses the original registrations, seeds, weights and updates from the start with a separate output directory.

### Fresh native-c2 reactions

E59 fixes a skipped choice when trashing Yákov to pay for Azef Protocol with Ob active. The Corp orders both effects before scoring can end the game. E60 uses the same pending payment when Envelopment trashes itself in Yákov's server. Both Azef orders matched two terminal referee traces with 2,312 total steps. Four Envelopment prefixes matched 3,323 steps, including a suspended rez. Counts include repeated openings.

For Vaporframe Fabricator, pay the access trash cost, switch to the Corp's eligible HQ installs and then restore Runner priority. The free install restricts the root at the attacked server while allowing ice. That case matched the full 1,516-step game. An install with further unsupported interruptions still goes to the referee. Each scored Sisyphus can prompt separately after passing ice. E59 matched both source orders and all nine combinations of decline, credits and HQ trash through the next movement choice. Those 18 scripted continuations share a prefix.

E60 matched all 6,912 native-b games again. In native-c2 the accepted trajectories for Scratch rounds 0 and 1 matched all 864 games. Later rounds include unsupported interactions and a menu discrepancy when rezzing Biawak. Continue verifying the entire independent TypeScript trace before every update.

### Mid-encounter installs and interruptions

* E61 removes Biawak's optional forfeit and its affordability discount while Hush is attached. A Corp that can cover the full cost still has the normal rez.
* E62 updates the current encounter's strength if Monkeywrench arrives after encounter entry. Losing a console to Anvil or F2P can require a program trash before resolving the next subroutine. Preserve temporary boosts and the original side through that choice. Negative maximum hand size from losing Marrow is checked at cleanup. Audrey's interruption after the ice leaves play shows movement.
* The access count shown during steal reactions remains fixed if Hermes returns another root to HQ. Recount when advancing to the next access.

The E62 verifier matched the complete, accepted replacement trajectories for all nine native-c2 disputes (8,299 steps). The same build replayed all 6,912 native-b games and 6,882 of 6,912 native-c2 games. Scratch had 11 explicit stops and Imitation 19. The combined check counted 11,552,224 matching steps with no mismatches or regressions. It returned a nonzero status because 30 games still need the referee. This replays accepted trajectories after fixes. It cannot estimate the unknown error rate of new Rust games.

### Install reactions during another choice

E64 resolves Cookbook before returning to the remaining Gachapon cards or Illumination installs and Lilypad before resuming World Tree. Arissana tracks the installed Muse even when its search changes rig order. A trojan found by Muse stays on its ice. A Teia can offer an install during Hybrid Release and finish any ice replacement before the score queue resumes. The guarded stops for competing reactions remain in place.

Four Cookbook and Lilypad prefixes matched 1,314 choices. Seven Muse branches matched 2,273 choices. Three complete Hybrid Release games matched 2,654 choices and an alternate acceptance matched its 492-choice prefix. Prefixes are tests only.

The strict E64 replay again completed all 6,912 accepted native-b games. It also completed 3,450 Scratch and 3,443 Imitation native-c2 games. The combined 13,805 completed games and 19 explicit stops covered 11,561,574 matching steps with zero mismatches or regressions. The command still exits nonzero on the six Scratch and thirteen Imitation stops. Keep the independent referee and whole-game recovery enabled.

### Rez interruptions and forced encounters

E65 preserves run initiation when Lightning Laboratory rezzes Hákarl or Anemone. A suspended Corp choice can cause damage, cancel a remaining trigger or return to the pending queue before Runner priority. Ob can finish an ordered asset rez with Working Prototype. A stolen Send a Message leaves the breach open through Bumi and Thunderbolt ordering, including the choice to trash a trojan. A Konjin encounter with Afshar uses the HQ break limit even while running another server.

The recorded Send a Message and Konjin games matched 3,852 steps, the opposite Bumi ordering another 1,522 and the alternate Afshar prefix 667. Four Ob and Laboratory games plus eleven related traces matched 9,161 steps. E65 passed 728 Rust tests and completed 13,813 of 13,824 archived native-b and native-c2 games. All 11,570,511 steps checked agreed. Three Scratch and eight Imitation games still stopped explicitly, so strict replay remains nonzero.

### Replaying both complete training archives

E66 resumes Flyswatter after purge reactions and Gourmand after The Class Act. Chisel can remove the ice after another copy has matched, including a Hostile Architecture damage interrupt. Check available memory before the next Companion when Paladin Poemu trashes a console. Preserve Padma’s charge ahead of SYNC, the Earth Station face across Argus damage, and which steal reactions have already resolved before Tucana. The accepted trajectories matched 13,821 of 13,824 games, leaving three explicit stops.

E67 orders both of Barry’s matches on Lightning Laboratory’s two ice, including a manual order choice when neither has an eligible install. Recheck the grip and affordability after the first install. Send a Message can retire a duplicate on the breached server if it remains in play. Vaporframe Fabricator can wait for an optional replacement. E67 disagreed on the run phase at that prompt. E68 preserves the breach and the accessed card in both representations. The 919-step reference game then agreed through terminal. All three extra Barry branches matched through their scripted 684-step cutoffs.

E68 passed 736 Rust tests. The strict replay of both lanes in native-b and native-c2 now completes all **13,824** accepted games including 180 recovered trajectories. The verifier matched 11,580,079 rule steps and 6,138,188 policy rows with no stops, disagreements or regressions. Reproduce with `python -B bench/neural/native_replay.py .neural/native-b/scratch .neural/native-b/imitation .neural/native-c2/scratch .neural/native-c2/imitation --exe EXE`. This checks the archives used for development. New games still require independent TypeScript verification and whole-game recovery.

### Two new full-pool rotations

Audit-d froze E67 and the two independent native-c2 round 7 checkpoints. Generate rotations with `policy_probe.ts --seed audit-d --round 11` and `--round 13`. Each has 432 deck pairs covering all 613 designs. Play both with `native.py` using the matching native-c2 policy, CPU FP32, 128 slots, decision seed 773, two audit workers, streaming verification and whole-game repair, compact 6 with forced-pass bypass, two iterations and zero PPO epochs. No checkpoint changed.

| Frozen E67 pilot | Games | Explicit stops | Disagreements | Eventually accepted | Steps | Policy inputs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch | 864 | 3 | 1 | 864 | 790,170 | 389,357 |
| Imitation | 864 | 7 | 3 | 864 | 682,172 | 424,714 |

14 of 1,728 initial games required recovery (0.81%). The four disagreements involved manual reaction ordering on Corp trash, a breaker pump surviving an early run end, memory after a trace trashes hardware, and multiple HQ trash reactions. Matching the winner and game length alone would have missed the pump error.

E69–72 add the missing install and trash ordering, including both orders for BANGUN with Tranquility Home Grid. The HQ batch queue collects an intrinsic match before listeners for that particular card, keeps each Archives slot distinct, and grants AU Co. a single counter for the batch. Lightning Laboratory joins the other run-start reactions after Runner effects. Resolve Cookbook before resuming success installs and order multiple Heliamphora copies over Archives. Recheck memory after hardware losses. Clear transient breaker strength on a stopped run. Preserve the Corp view of a broken, derezzed Ping without exposing the private state to the Runner. Resume suspended access after Envelopment trashes itself, allow Hush on Attini, and follow the passed Tatu-Bola to its new server after Sipa.

E71 still stopped in the second Sipa interaction in one game. E72 replayed the entire 1,176-step game and four alternate prefixes of 388 steps each. Strict replay across all accepted archives now agrees on 15,552 games, 13,052,421 steps and 6,952,259 policy inputs, including 194 previously recovered games. The release build passed 750 Rust tests and Clippy. Reproduce with `python -B bench/neural/native_replay.py .neural/audit-d/scratch .neural/audit-d/imitation .neural/native-b/scratch .neural/native-b/imitation .neural/native-c2/scratch .neural/native-c2/imitation --exe EXE`. These games informed development. Keep TypeScript verification for every new rollout. Unsupported interactions remain, including forced removal of nested ice and overlapping Sipa triggers.

### E73 · HQ discounts across turns

Pantograph can offer an install on a Corp score as well as a Runner steal. A successful HQ run discounts Penumbral Toolkit only during the same turn. Keep the HQ flag for Digital Rights Management next turn, and require a current Runner success for the install discount. E72 undercharged by two credits on step 53 of a targeted score trace. This changed the menu even when the Runner could pay full price.

Using the same initial Standard registrations and deal, E73 agreed with the TypeScript oracle on four 80-step prefixes, including all 320 menus and policy inputs. The fee was zero on an HQ run followed by a same-turn remote steal and two credits after an Archives run or a Corp score on the next turn. Rust tests also cover an unaffordable install after Pantograph gives one credit. All 751 tests and Clippy passed. The six archived training sets replayed all 15,552 games with no regressions. That archive alone did not expose this defect.

### E74 · Removing ice during a forced encounter

Preserve the outer encounter by physical instance when a nested target leaves play. Chisel removes the target before priority. Arruaceiras Crew leaves the displaced priority window open for both passes with no current ice. Restore the parent only after those passes, adjust a shortened approach, or resume the interrupted breach or movement. Keep explicit stops on unsupported interactions, including simultaneous Sisyphus reactions, a moved parent and nested Baklan derez.

Eight targeted Standard prefixes exercised Chisel and Crew under Konjin on the same or a different server, Ganked and Sisyphus Protocol. All 922 menus and compact-6 inputs agreed with TypeScript. E74 passed 753 Rust tests and Clippy. The 15,552 accepted games from the six training archives reproduced all 13,052,421 rule steps, including the 194 recoveries. New registrations can still find additional disagreements.

### E75 · Interruptions found by exchanging playsets

The [Scratch playset trial](../neural/study.md#exchanging-playsets-in-scratch-training) needed 36 TypeScript recovery games in 3,456 live games. Of those, 27 stopped in the native engine and nine differed during audit. E74 reproduced 21 of these 36 accepted trajectories. Replaying them led to the following changes.

* Resolve SYNC in the Corp run-start queue after Runner reactions. Recheck pending listeners by instance after a nested effect, including when Hákarl derezzes a subscription. Respect each run event's eligible server after redirection.
* Preserve ordering for Trieste, Bumi, Perfect Recall, Echo, Boto and Calvin. Support the first tag under Capacitor, forced Brân under Konjin, Mycoweb copying Karunā and Hush on Klevetnik, Akhet or Echo.
* Resolve Poétri's nested Tranquility choice before continuing the interrupted steal. A draw updates remaining accesses in HQ and R&D. Arissana can install Cupellation under Environmental Testing. Extract can pause for Ob before paying credits. Business As Usual can remove a virus counter from Corp ice before considering the Runner's rig.

The expanded TypeScript replay of all 36 replacements matched 34,520 steps. All 773 Rust tests and Clippy passed. The release binary matched six prior differential suites. Run the E72 replay command with `.neural/exchange-a-scratch/scratch` appended to the training lanes. All 19,008 accepted games matched across 16,174,010 rules steps and 8,463,543 policy inputs, including 230 prior recoveries. The archived deals guided these repairs. Measure failure rates on fresh games and retain independent TypeScript verification for every update. Explicit gaps include replacing existing ice inside some forced installs and overlapping Corp trash effects.

### E76 · Credit reactions when breaking multiple subroutines

A manual Boomerang activation marks each selected subroutine immediately. Emit the break effects once the activation ends, including the optional Done choice. The active player's reactions resolve first. During the Runner's turn this can put credits from The Tungsten Tailor or a complete break into the pool before Gold Farmer takes them. GameNET receives credits only for actual losses. Automatic breaks use the same activation boundaries.

Run `node --experimental-strip-types bench/rust/break_credit_probe.ts --verify EXE` on the legal Open deal. Test zero or one starting credit, then stop after one subroutine or break both. E75 failed all four branches during selection. E76 matched all 166 rule steps and compact-7 inputs. The release replay again matched 19,008 games and all 16,174,010 steps. All 775 Rust tests and Clippy passed.

### E77 · New deal rotations with frozen policies

Use the two Native-c2 policies at iteration 7 with `policy_probe.ts --seed audit-e --round N` for N = 17 and 23. Each rotation schedules 432 games with all 613 designs in the registrations. Use manual windows with forced passes, compact 6, CPU FP32, seed 1073, 128 slots and two streaming verifier workers. No optimizer updates. The E75s binary had the following results on these new games.

| Policy | Games | Explicit stops | Completed disagreements | Accepted steps after TS recovery |
| --- | ---: | ---: | ---: | ---: |
| Scratch | 864 | 5 | 2 | 785,912 |
| Imitation | 864 | 2 | 3 | 679,513 |

Two completed games had the same winner and length but different policy inputs. Replay the entire game whenever the verifier disagrees. The repairs cover interrupted Archives counts, order on trash and after Poétri installs a root, visibility of set-aside accesses, free rez and Runner installs, identity and hosted suppression, charge after breaking, and tag removal at the Corp end window. `passive_probe.ts` and `flux_probe.ts` accept `--verify EXE`. Their eight legal prefixes matched 609 steps. The 12 recovered games matched all 11,510 steps and tensors after the changes.

All 791 Rust tests and Clippy passed. The six original differential suites matched every supplied step. Append `.neural/audit-e/scratch .neural/audit-e/imitation` to the E75 archive replay. E77 matched 20,736 accepted transcripts including 242 recovered games, 17,639,435 steps and 9,261,748 policy inputs. This is regression coverage. An additional Open game already exposes a missing order choice when a trashed Hostile Architecture and Epiphany Analytica both match. Keep the independent verifier enabled.

### E78 · Shared manual reaction windows

`src/reactions.rs` follows the matching and resolution stages of `engine/reactions.ts`. The active player resolves all of their matches before the other seat sees its own menu. One instruction can collect several events into the same window. For example, the final activation of a breaker can emit both `break` and `fullBreak`. The two seats can have different sets of matches. Only the current seat's options enter the public action and tensor encoders.

1. Record occurrences and first-use conditions once. Append sources to a `Window` in event order, intrinsic first and then board order. Keep a match even when it currently has no legal target. A preceding effect can supply the target.
2. Start the window after matching both seats. Select a singleton automatically or ask for manual order. Remove the selection before running it. The selected handler looks up its current targets. A child order, damage prevention, draw, payment or installation can take multiple decisions.
3. Resume the parent after the child completes. `Window::new` uses an explicit completion callback. `Window::trash` also carries the interrupted access and its draw flag. `Window::interrupt` remembers the priority phase and side for handlers that restore them after a child prompt. Control returns to the saved depth before the calling handler continues. End the match immediately on a win.
4. Before presenting the remaining options, check whether their original physical sources are still valid. A new copy never gets a departed copy's pending ability. Repositioning an installed copy preserves its identity. A derez invalidates a match through a subsequent rez. The extra identifiers, derez counter and queue contents are referee data.

The initial migrations cover access trash payouts, completed break activations, ordered rez effects including grouped targets, advancement and both seats at run start. Source matching and the effects of individual cards still live with those rules. At this stage turn boundaries and parts of agenda and install handling still had separate queues. The subsequent migrations below replace them. Avoid adding a new two-card ordering state. Extend the shared mechanism and compare legal traces against TypeScript. Keep unsupported combinations explicit and keep end-to-end verification before training.

E78 passed 809 Rust tests, Clippy and 127 TypeScript tests. All six original replay suites matched. A further 166 targeted traces matched all 11,284 supplied steps. These include Hostile Architecture, simultaneous advancement, a run-start install with Padma and Masterwork, later breaker targets becoming available and each of the 57 resources while blanked. The E77 archive also matched all 20,736 games through the final result (17,639,435 steps, 9,261,748 policy inputs, 242 previously recovered games). These counts measure preservation and targeted coverage. Use new deals to estimate recovery frequency.

### E79 · Match a steal once for both players

When the Runner wins on points, stop before resolving any agenda triggers. Otherwise capture the stolen agenda, board and first-occurrence conditions before the Runner chooses an order. Both players' listeners belong to this same window. This replaces separate queues for the Runner, identity combinations, power, Vera, Phật and Divested Trust. The last child effect resumes the breach exactly once.

- A defensive ability matched on the attacked server follows its original ice through a Tao swap, even if the ice now protects another server.
- An optional effect such as Poétri can start with no installable card in HQ. A preceding effect may change its targets. Recheck costs and targets on resolution.
- A stolen-active agenda loses its pending intrinsic when it leaves the score area. A retained intrinsic such as Send a Message follows the physical copy into HQ. A persistent upgrade uses its pre-trash snapshot. After recovery it keeps the ability and loses the Archives reference.

Regenerate `bench/rust/reactions_registry.json` with `bun bench/rust/reactions_registry.ts` from `game/`. The snapshot lists intrinsic score, steal and trash abilities, active stolen text, listeners and conditions from all 613 printed definitions. The Rust index precomputes membership for the migrated families. The card handlers still implement conditions and effects. The snapshot test detects drift even for banned cards.

Run `node --experimental-strip-types bench/rust/steal_order_probe.ts --verify <exe>` for 93 legal prefixes, or add `--case 28` for Tao, `--case 84` for a returned agenda or `--case 92` for a returned upgrade. E78 stopped on 78 of the first 92 prefixes. E79 matched all 6,860 supplied steps and tensors, plus the E78 targeted traces and original six suites. These are deliberately short paths. Keep verifying full games, especially combinations involving nested installs and rez effects.

E79 passed 813 Rust tests, Clippy and 135 TypeScript checks. All 20,736 accepted archive games replayed without stops or mismatches (17,639,435 steps and 9,261,748 ordered policy inputs). This archive predates the new audit-f deals.

### E80 · Turn boundaries, HQ trash and nested rez

The Runner turn-end window freezes both seats, including opposing ice and used Laboratory copies. Lat and Supercorridor recheck equality at resolution. Amanuensis checks for tags just once at matching. A child draw, a tag or losing a listener resumes the remaining window. The active Corp still has its own turn queues. For the differential suite run `node --experimental-strip-types bench/rust/turn_end_probe.ts --verify <exe>`. All 25 cases matched, including 23 prefixes and two terminal Jeitinho results (2,599 steps and policy inputs).

Seven HQ trash paths now move the full batch before offering manual order. AU Co. matches once per instruction. Even an inert printed trash ability can occupy an order slot. Each callback resumes the saved operation, ice payment or follow-up selection. Rez listeners can return to the interrupted agenda or run after Send a Message and Lightning Laboratory. Chisel and Arruaceiras Crew check the run's trash restrictions, and Runner-selected trash updates strength during the encounter.

The fresh audit-f experiment used both frozen native-c2 0007 policies and new seeds 28 and 31, with a 432-game block per seed and policy, each playing both seats. Each lane used both lists and the mixed full-pool rotation, CPU inference, zero optimizer updates and joint recovery. The E78 first pass matched 860/864 Scratch and 857/864 Imitation games. The verifier caught seven explicit stops and four disagreements. All 1,728 eventually completed under verification (1,403,140 steps).

E80 reproduced 1,722 of those accepted transcripts, including the four Scratch recoveries and one Imitation recovery. The strict replayer aborted on an invalid archived move in Imitation block 1, deal 82. An isolated diagnostic excluded every diverging game, drained the remaining batch and checked every other digest and choice sequence. No new failures appeared. Six Imitation cases remain, including simultaneous installs, Hush, a forced encounter, a run-event toll and an incorrect rez price. This is a fixed-action regression result. Collect fresh rollouts to measure the generalization of any recovery reduction. Do not feed divergent trajectories into PPO.

E80 passed 821 Rust tests, Clippy, 142 TypeScript tests, the six original suites and the E78–79 probes. The separate 20,736-game archive again matched all 17,639,435 steps and 9,261,748 policy inputs, including the 242 earlier recoveries.

### E81 · Scoring and interrupted operations

Scoring records the installed turn and advancement count, pays the costs and checks for victory. A nonterminal award opens a single window for the printed ability and both seats' reactions. The source's zone matters. Word on the Street can contribute negative points from the Corp score area but can only listen while installed. A listener can match without a current target, such as Precision Design with empty Archives. Resolve it against the board left by earlier selections.

The frame saves the interrupted phase. During Big Deal, scoring can lead to an install, a free rez, a Runner decision or several rounds of ordering before the terminal operation finishes. Lamplighter can trash itself, trigger Ob and Yákov, and change the contents of its server. Resume only the original surviving matches. An immediate win ends these chains.

Run `node --experimental-strip-types bench/rust/score_order_probe.ts --verify <exe>`. Cases 25 and 26 exercise the same-turn Word cost before Azef's additional trash cost, including the flatline path. The probes observe physical sources, menus, visible state and policy tensors at each decision.

E81 matched 29 score traces (5,396 steps, five terminals), including the 11 Big Deal cases that previously stopped, and eight additional Ob and Yákov branches after Lamplighter (584 steps). All 823 Rust tests, Clippy, 148 TypeScript tests, the previous probes and six original suites passed. The 20,736-game archive matched every result, 17,639,435 steps and 9,261,748 policy inputs including the 242 earlier recoveries.

### E82 · Runner installation and live ice

A Runner installation has one owner and one matched window. Payment and replacement finish first. Then snapshot the entering card, identity, active listeners and delayed abilities. The owner can be a basic action, an event, a paid ability, an offer or another installation. In particular Muse can leave to make space for its child. The child never becomes the target of the outer Rigging Up, Arissana or Beta Build. The install frame captures pending printed counters separately from counters supplied by other effects, including Cookbook. A nested draw or damage choice resumes only the top installation.

Hosted cards affect a specific installation. Live ice subtype queries account for Chromatophores and gained subtypes without charging a second copy elsewhere. Suppression starts on the first resolved Hush, and ends when the last active copy leaves. Recalculate the host's own strength and rows, retaining external modifiers and the status of surviving printed subroutines. Konjin uses the ordinary encounter path and checks the physical parent on return. Forced encounters with Zato City Grid remain guarded.

A nested remote run checks its own fees. Preserve the completed run through the toll decision, apply the correct funding source and let other effects supply funds before the Runner selects the event. Further nesting with multiple outstanding run-end reactions still requires a separate migration.

All 833 Rust tests, Clippy and 148 TypeScript tests passed. The six original suites, previous probes, 433 installation prefixes (12,557 steps) and four new Cat's Cradle traces matched. The fixed replay matched all 1,728 audit-f games (1,403,140 steps and 772,639 policy inputs, including 11 recoveries) and all 20,736 earlier games (17,639,435 steps and 9,261,748 policy inputs, including 242 recoveries). These results establish regression coverage on accepted transcripts. Audit-g uses two new 432-game full-pool rotations (34 and 37) per frozen policy to check first-pass behavior.

### E83 · Nested runs

A new run can interrupt the last timing window of the previous one. Match the whole run-end window once, including the Corp and persistent abilities. Deferred snapshots such as Arissana and Boomerang follow active sources in the order the snapshots were created. Store each displaced run with its child, including its server, access count and expired run credits. Only the accepted new run spends funds. On return, update the restored view of the shared event balance and resume the existing window. A standalone breach like Virtuoso's has no run-end window of its own.

Use `node --experimental-strip-types bench/rust/run_end_probe.ts --verify <exe>`. E82 stopped on seven of 11 scenarios. An eighth, case 4, exposed an incorrect event balance in the policy tensor after paid trash in the nested run. E83 matched all 536 steps across the 11 cases, including a winning steal, a failed retried run, an active or trashed AMAZE Amusements and a declined retry. The 1,728 audit-f games and all 833 Rust tests, Clippy and 152 TypeScript tests passed.

E83 also matched all 20,736 earlier transcripts, including 242 previously recovered games, 17,639,435 steps and 9,261,748 compact policy inputs.

### E84 · Successful runs

Collect the Runner and Corp reactions at the same successful-run boundary. Resolve each side in manual order, including optional reactions with no current target. A disagreement on Manifold's bids schedules the end of the run after the remaining effects. A nested breach, a draw choice and the daily payout all return to the original window. Reject a stale selection before popping the order frame so a retry sees the same choices.

Use `node --experimental-strip-types bench/rust/success_probe.ts --verify <exe>`. The earlier build stopped at six Virtuoso orderings and paid Daily Quest early in four Manifold cases. The new simulator matched all 31 legal prefixes, including all 1,362 decisions and tensors. All 835 Rust tests, Clippy, 158 TypeScript tests, the six original suites and the 22,464 archived games passed, including all 253 prior recoveries. The archive contains 19,042,575 simulated steps and 10,034,387 compact policy inputs.

### E85 · Shared turn and purge windows

Runner and Corp turn start, action end and turn end each match both owners into one window. The old turn queues, separate order handlers, countdown lists and saved Alarm Clock queue are gone. A listener that starts a run or plays an operation registers a single return on its own frame. A nested instruction restores the saved phase and seat, and can look up the physical Runner source after other installations move. This keeps the mandatory draw, discard and next turn behind their last reaction.

Purge now removes counters before collecting both owners. Scored Cyberdex copies can order individually and pause for a draw. Heliamphora moves both sampled HQ cards in one trash instruction and uninstalls only after the trash reactions. A purge during an access keeps the original audience for the accessed card while the reaction order has no prompt focus. An ice that purges at encounter end finishes derezzing before movement.

Use `node --experimental-strip-types bench/rust/turn_probe.ts --verify <exe>`. E84 stopped on four Mercia and four Mavirus cases. E85b matched all 50 prefixes (2,782 decisions and policy inputs). The first build also exposed nine archive regressions. A faceup agenda installed by Bangun could match an end-of-turn ability without the necessary score counters. A new regression checks the distinction. E85b passed 843 Rust tests, Clippy, 165 TypeScript tests, the six original suites and all 22,464 archived games, including the nine regressions and all prior recoveries.

**Fresh audit-g** used E82b frozen before the changes, the last native-c2 policy per lineage and rotations 34 and 37. Each 432-game rotation included all 613 prints across the paired lists. With CPU inference and no updates, Scratch completed 864/864 directly (777,587 steps). Imitation completed 862/864 directly. TypeScript recovered deals 133 and 188 in rotation 37, giving 684,394 steps for the full Imitation set. No completed trajectory disagreed. These are coverage measurements. The replays of these deals on later builds are regression tests.

### E86 · Encounter, bypass and interrupted rez effects

Each encounter matches both owners before they act. The shared dispatcher orders the ice, the grid and the Runner's sources, including run events. Each selected instruction gets its own prevention window. Bypass and host removal retire only the innermost encounter's remaining matches. The generated index now includes printed encounter instructions. Copied and ordinary subroutines share the same row handler for the supported effects. A search and rez from Research or Tucana can pause for payment, Barry's install and a Wave search, then return to the original instruction.

Run `node --experimental-strip-types bench/rust/entry_probe.ts --verify <exe>` and repeat for `nested_probe.ts`. The earlier executable stopped on 14 of 20 entry cases and 13 of 17 nested cases. E86 matched all 1,105 and 924 steps respectively, including tensors. It also completed both audit-g recoveries, Tucana into Sleipnir and Barry with The Twinning, and Mycoweb copying M.I.C.'s second subroutine.

All 849 Rust tests, Clippy, 177 TypeScript tests, 251 ordering scenarios and the six original suites passed. All 24,192 archived games matched, including 255 previous recoveries, 20,504,556 steps and 10,845,455 compact policy inputs. This is regression coverage on fixed choices. It cannot establish native support for every reachable combination.

**Cost of the refactor.** Replay the first 864 native-b games per lineage at depth 864, 384 slots and four Rust threads through the simulator-only path of `native_queue.py`. Alternate E77 and E86 on identical choices, discard the first run per build and take the median of four warm runs per build. Dispatch, counts, bytes and expected trajectories agreed. Scratch took 4.999 vs 4.997 seconds, Imitation 4.988 vs 4.994. Both builds sustained approximately 173 games/s including driver, IPC and verification. Other local work was active, with individual runs spanning 4.61–7.52 seconds. The comparison suggests no large replay penalty. It excludes neural inference and learning.

### E87 · Breach and payment reactions

Match the actual breach after replacements. Beatriz grants her bonus during replacement, while Mercury, Eru, cards with power counters, a loaded or empty Cupellation and other breach listeners use the shared frame. The former breach queue, copied slot indexes and separate Rotary return flag are gone. A tag can interrupt play with a connection install and a Corp response. A newly installed listener must wait until the next breach.

For payments that need to interrupt an instruction, `credits::pay_then` finishes the allocation before opening a nested payment window. A hardware debit, first spend, empty source and Corp reaction can all belong to one instruction. Find the paying installation again by its physical instance after payment, then complete its effect before resuming the breach. Older breaker and access paths still have their own payment handling. On a lethal hit, preserve the timing of the suspended window before discarding the stack.

Run `node --experimental-strip-types bench/rust/breach_probe.ts --verify <exe>` and repeat for `forced_probe.ts`. E86 matched 10 of 24 breach scenarios and three of six forced encounters. E87b matched all 1,923 breach steps and 590 forced encounter steps, including the policy inputs. The forced cases cover Chisel and Capybara inside Konjin with an outer Zato left to resolve. A shared row classification now lets a selected Stick and Poke instruction survive removal of its ice, including a suspended damage reaction. The Thunderbolt granted row still stops explicitly.

All 850 Rust tests, Clippy, the six original suites, 281 ordering scenarios and all 24,192 archived games passed. The TypeScript suite passed 195 tests including the next movement probes. The archive still exercises all 255 prior recoveries with exact policy inputs and no unsupported games or disagreements.

### E88 · One pass window

An unrezzed pass, a replacement, a bypass and a completed ordinary encounter all match `passIce` once. A forced encounter never increments the count. The same frame now orders hosted programs, unhosted cards, active ice and scored agendas. No-target listeners stay orderable, and payment or a repeated encounter can change what another copy can do. Sisyphus retains only its per-copy turn limit outside the frame. After moving ice, follow the same installation to its new site. After removal, do not let a replacement inherit the old encounter.

Run `node --experimental-strip-types bench/rust/pass_probe.ts --verify <exe>`. On 16 legal scenarios the old build stopped on eight and silently diverged on two. Congratulations paid before the active Runner could decide on Pichação, and a grip too small for Phonêutria's tag incorrectly removed a Corp ordering choice. E88 matched all 1,151 actions and tensors including both orders of physical copies, Sipa's swap before Tatu-Bola, a click recovered before Vertigo, and two forced encounters paid from different sources.

All 850 Rust tests, Clippy, the six original suites, 297 ordering scenarios and the 24,192 archived games passed. The 195 TypeScript tests and all 12 languages were verified with the E87 probes.

### E89 · Grouped rez, trash and interrupted movement

The shared [reaction suite](reaction_suite.ts) runs 12 families from legal openings with manual timing. It checks 401 scenarios and 32,815 steps. For an individual case use `node --experimental-strip-types bench/rust/ob_window_probe.ts --case 5 --verify <exe>`. Omit `--verify` to emit a private oracle trace. The [common verifier](reaction_check.ts) checks exit status, terminal versus deliberately truncated results, complete menus and policy inputs. A matched prefix only certifies the decisions through its last recorded step.

* A printed rez, every matching listener and both owners enter one window. Laboratory can publish two targets, and the same listener can match both. Physical target identity survives derezzing, changes of index and loss of a public label. An internal ordinal distinguishes identical legal choices and stays out of the observation. The generated index now includes intrinsic rez text. Barry, Echo, Thunderbolt and Brasília use the same dispatch path.
* A trash receipt owns the original cost or reward. A nested Ob installation owns its own rez window through additional payment, order and any Runner install. A listener trashed while waiting loses its pending match. A card already resolving completes its instruction even if trashed. All 90 Ob cases cover both trigger orders, interrupted turn-start income, decline, failed searches and optional installs. Testing only the isolated rez would have missed eight wrong credit totals.
* Sabotage moves cards from HQ and R&D before resolving their trash receipts. One HQ identity trigger joins the eligible printed listeners. A suspended damage or event effect waits for the last receipt. Hush also suppresses ezaM's swap on its physical host. An ended run retains run-end timing through delayed choices.
* A stop inside a forced encounter closes live priority. The outer pass still owns the settled rows and any other costs. The four extended pass scenarios check both Sisyphus payments, declines and an HQ payment without another breaker window.

Audit H used the E86 binary and both native-c2 step 0007 policies, CPU inference, no updates, 432 games each on rotations 40 and 43 of seed `audit-h`. Every rotation covered all 613 designs. The independent referee accepted 864/864 Scratch and 861/864 Imitation games directly. One unsupported swap and two mismatches needed TypeScript recovery. Subsequent replay uses the accepted trajectories, so it measures parity on fixed actions rather than the rate of fresh native failures.

E89f passed 859 Rust tests, Clippy with warnings denied, strict TypeScript checks of the reaction suite, 205 workbench tests and the six original verification suites. The same release binary replayed 25,920 accepted trajectories across 21,948,198 steps and 11,648,988 policy inputs with zero stops or mismatches, including 258 previous recoveries. The first release candidate had failed two of those games. An order prompt had inherited run-end timing before the Ob search began. Reading the timing from its parent trash window fixed both.

For a fresh audit, build the input plan from the `--round` option of `policy_probe.ts`, using a new seed and checking the union of both identities and both card lists across all 432 pairs. Save the two specifications under `rounds`. Repeat for each frozen checkpoint in a separate empty output folder. For the compact 6 policies in H, the replay parameters were as follows.

```powershell
python -B bench/neural/native.py $plan $folder --checkpoint $checkpoint --exe $sim --runtime $bun --iterations 2 --parallel 128 --seed 1220 --audit-workers 2 --defer-hashes --stream-audit --repair-mismatches --joint-recovery --forced-passes --run-history --packed-rollout --device cpu --epochs 0
python -B bench/neural/native_replay.py $folder --exe $sim
```

Count `replayed` and `disputed` separately in each round's audit. Disputes are a subset of replays. Check the accepted deal indices as well as final totals. Preserve the first-pass transcripts so future engines can be checked on the original failing decisions.

**CPU comparison with E77.** Replay the first 864 native-b games per lane using `bench/neural/native_queue.py` with `--device cpu --games 864 --depths 864 --slots 384 --threads 4 --modes sim`. For the comparison we interleaved builds on the same prepared queues, warming each once and measuring four replays per build. Every run verified the expected endings and input hashes. Dispatch, voluntary choice counts and payload bytes agreed across builds. Scratch median wall time was 5.135 s before and 5.273 s after. Imitation was 6.035 s before and 5.306 s after. Individual observations ranged from 4.876 to 7.825 s during concurrent research work. There is no consistent direction across lanes. This measures fixed-action CPU replay only. It cannot establish an improvement in integrated training throughput.

### E90 · Resolving overlapping effects through their owning windows

**Fresh before changing the engine.** Audit I used the E89f binary with native-c2 step 0007 weights on CPU, no training, seed 1221, and two new 432-game rounds per lane. Generate the workloads with seed `audit-i` and round numbers 46 and 49, then use the Audit H command above. Each round includes all 613 designs across the registrations. Scratch needed two recoveries out of 864. Imitation needed five out of 864, including two disputes on games the simulator had finished. All seven games were recovered by the TypeScript referee. This direct acceptance rate of 1,721/1,728 reflects these policies, lists and seeds only. An unsupported stop can also mask an earlier disagreement. In one Scratch game, checking the entire transcript revealed a wrong credit total before a later rejected choice.

* Ordinary HQ installs match the new card's intrinsic instruction, identity and existing listeners. A facedown card can still own an intrinsic instruction. A conditional effect can appear in manual order even when it will do nothing. An earlier draw can change the choices on a bonus installation. That installation drains its own reactions first.
* Damage creates one trash receipt per physical copy in order, then a damage receipt. Each receipt uses identity and board order. Recovering one card updates remaining heap references. During access, a surviving trash listener tracks its physical installation. A rezzed listener that sees its own removal resolves from Archives after surviving listeners. A search or a prevention decision may interrupt this sequence.
* Damage prevention uses priority beginning with the active player. The two current designs are unique. The conditional Corp source can prevent once per hit. The Runner can spend again after the Corp acts. If no damage remains, skip damage sampling and damage reactions. Core, meat and unpreventable costs keep their own restrictions.
* A forced encounter during a breach uses the live ice resolver, including when R&D replaces the original breach. Completing or removing that ice resumes the access once. A stop instead ends the run. An instruction chosen before trashing the ice can use the post-payment piles. A self-trash row cannot remove a second card.
* Delayed effects retain their exact source or target where the rules require it. A run started by a program can retain the redirect after the program leaves play. A paid effect can place a fresh counter on a displaced card in Archives. The counter follows that copy through slot changes without disclosing a facedown print.

The targeted suites are [Corp installation](corp_install_probe.ts), [damage receipts](damage_window_probe.ts), [prevention](prevention_probe.ts) and [access encounters](access_encounter_probe.ts). Each starts with legal Open registrations, covers both sides' choices through resumption and supports the same `--case` and `--verify` options. The full [reaction suite](reaction_suite.ts) includes them all. Keep the referee gate on for new rollouts. Replay of accepted actions measures regression coverage and cannot measure how often a newly sampled policy will need recovery.

E90d passed the 16 reaction families (476 scenarios, 36,178 steps), the six original verification suites, 872 Rust tests, formatting, Clippy with warnings denied and strict TypeScript checking of the reaction suite. The workbench tests passed 207 cases. An intermediate build stopped in one archived game after a paid ability trashed the ice that supplied its instruction. The final build matched all 1,151 steps of that game and all 27,648 archived games in total, including 265 earlier recoveries. Across 23,388,247 steps and 12,444,385 policy inputs there were no unsupported stops or mismatches. These replays used the same release binary (SHA-256 `56ae45b2800e83f0633ff11634704bd1dd0a2b9af67b6953de92a51749e79d46`).

### E91 · Interrupted operation rezzes and changes to active ice text

Reanimation Protocol, Trust Operation, Eminent Domain and Unleash now transfer control to the same [effect continuation](src/effects/rez.rs). A rez can suspend on an ordering menu, a printed ability, a search, or a Runner decision. After the last reaction, locate the original physical target, check whether it remains rezzed and only then apply publicity, offer a subroutine or finish the instruction. A reveal when the rez fails can itself matter. Keep additional payment decisions and unsupported funding combinations gated.

The [operation probe](operation_rez_probe.ts) exercises two matching copies of Working Prototype, Stavka removing a pending or spent listener, Grubber on central and remote servers, Barry and Editorial Division. It checks both players' actions, the timing of publicity, the next credit click and the following response. The preceding release stopped on all 11 successful rezzes. The unaffordable control already matched.

Hush used to require a list of eligible ice or a guess from the English line count. The simulator now uses the resolved attachment at the relevant installation. The ice keeps its printed subroutines. A second copy of Hush changes neither the cached strength nor the active rows. Removing the last copy restores the text. This includes Rime's effect on a different ice protecting the same server and Bloop's restriction and cost. Gold Farmer tracks how many printed rows it already charged for in this encounter. A later break after the text returns can include a row broken while suppressed. Both ordinary moves and Spree use the same rehosting function. Nested encounters that cannot update a suspended outer modifier still stop for the referee.

The release build (SHA-256 `8f3d2ad1711efd00eea593cfac3acae41ea2977ee6f01ed569f7c44514104cb9`) matched all 488 scenarios in 17 families, including menus and policy inputs across 36,913 steps. All six original suites retained their expected complete games and deliberate prefixes. All 875 Rust tests, formatting, Clippy with warnings denied and strict TypeScript checking of the suite passed.

**Fresh versus replayed coverage.** Audit J uses native-c2 step 0007 on CPU, seed 1222, rotation 52 of `audit-j`, 432 pairs per policy. Use the [fresh coverage command](../neural/study.md#measuring-fresh-native-coverage) to recreate the workload. E90d passed 430 Scratch games directly, with two explicit stops and no disputes on completed games. The referee recovered both. The first stopped while rezzing Týr with several Working Prototypes in play. The second stopped on a Gold Farmer with Hush attached. A separate two-game TypeScript rollout from the original indices reproduced both stopped prefixes and all recovered actions. E90d stopped again after checking 557 and 484 decisions. E91c matched all 1,412 and 833, respectively. Replaying the complete accepted Scratch set through E91c matched 432/432 across 385,232 steps and 190,511 policy inputs.

E91c also replayed the same 27,648 archived games as E90d with no stops or disagreements. Including the separate Scratch J replay gives 28,080 games, 23,773,479 steps and 12,634,896 policy inputs. These totals include 267 games previously recovered by the referee.

### E92 · Returning from an install inside a run

The install window now owns the continuation when a placement interrupts approach, an encounter, or an Ob search. This removes two separate return fields on the Runner rig. Keep the original installation instance on the frame when a later rez depends on it. The Runner can decline or resolve a mill and draw before the Corp rezzes its replacement. Only then can the enclosing trash effect end the run. Tests exercise both choices and check the run phase, credits on the rezzed card, and the empty continuation stack after completion.

In the second half of Audit J, E90d directly matched 431 of 432 Imitation games. It stopped at decision 401 on deal 174 when an Event Horizon trash led to an Ob install with Lago Paranoá Shelter active. The referee recovered the game. The combined original first pass for J was 861/864 with no completed-game disputes. A separately sampled TypeScript reference for deal 174 reproduced the exact prefix and repaired actions. E92a verified all 624 decisions and policy inputs, including turn progression after the run. The updated engine also passed all 876 Rust tests, Clippy, the six original suites and the 488 reaction scenarios.

The final E92a release (SHA-256 `d568e081ca75e270723c7810c8185e7150643e1a864f85f190cb799276acfb82`) replayed 28,512/28,512 accepted games including all 268 previous recoveries. There were zero unsupported stops and zero mismatches across 24,108,340 steps and 12,840,530 policy inputs. The replay set consists of both lanes of audits J through D, both lanes of native-c2 and native-b, and the Scratch exchange-a run. Only the original fresh samples quantify first-pass coverage. Keep the independent referee enabled for all new learning runs.

### E93 · Ownership of a suspended reaction

The dispatcher represents selecting an occurrence, resolving it and waiting for
a complete effect as mutually exclusive states. A selection carries the physical
source and target across intervening prompts. Only a resolving frame can resume.
A matching phase can recur inside an operation or run. It cannot consume a pending
effect callback. Returning to ordinary action priority takes that callback once,
then the handler may finish its reaction.

Ice with a rez prompt now uses the interrupted phase and side of the active rez
window. The same handler works for single and simultaneous rezzes. In particular,
an install from a rez can lead to a replacement, a Grid payout or a Runner
reaction before the next rez listener runs. The install window returns control to
the original rez. The outer run-start window then hands priority back to the Runner.
Unknown parents and overlapping prompts still stop explicitly.

Run `node --experimental-strip-types bench/rust/rez_order_probe.ts --case lab-barrier --verify EXE`
for the twelve new cases, also included in `reaction_suite.ts`. Place the
Ablative Barrier effect before, between or after two Working Prototype occurrences.
Decline the install, replace the Grid, keep the Grid and gain credits, or keep it
and draw. Each line checks the return to initiation. E92a matched 207 steps
in four cases and 208 in eight before stopping. E93a matched all 2,556 steps.
It also matched all 4,944 steps in the 48 `lab-mix` permutations and all
764 steps in the ten default cases.

The release build (SHA-256 `722d7f7ee34b38b2436652b174005fe2c35858a34e61ecc8bd9c626e5d49ea18`)
matched all 500 scenarios in 18 families across 39,469 steps. It reproduced
the six original suites with the same complete games and deliberate prefixes.
All 879 Rust tests, formatting, Clippy with warnings denied and strict TypeScript
checking of the reaction suite passed. The same E92a replay set matched
28,512/28,512 games including all 268 previous recoveries. There were no
unsupported stops or disagreements in 24,108,340 steps and 12,840,530 policy
inputs. The replays use historical player choices and independent referee
results. Keep auditing whole games before accepting new training data.

**Fresh randomized games.** Run the following from `game/` with `$sim` set
to the release executable. Keep the seed separate for each pool. The traces
contain both players' private data and are streamed directly to the verifier.

```sh
for pool in standard varied; do
  node --experimental-strip-types bench/rust/oracle.ts --mode random --pool "$pool" \
    --seed "e93-fresh-$pool" --games 96 --corp-text | "$sim" verify -
done
```

Using the local Bun runtime for the same TypeScript oracle, Standard matched
96/96 across 59,460 decisions and varied matched 96/96 across 56,310. Every
ordered menu and compact input matched, with no stops, truncations or disputes.
These are random choices. The workload cannot measure the rate of rare
interactions under a trained policy or prove coverage of every combination.

### E94a · registered run-start dispatch

The native table binds all 13 printed `runStart` listeners and checks all
eight conditional registrations against the TypeScript snapshot when the
index first loads. A stale registration fails before dealing, even when the
affected card is absent from both lists. Card code still implements the
conditions. Keep the snapshot comparison test against the actual TypeScript
registry. A membership check alone cannot verify effect semantics.

Side Hustle's sixth run now uses the shared interruptible draw and returns
to the existing run-start window after The Class Act. Both orders with
Q-Loop used to stop on `e78run/341`. Run `run_start_probe.ts` with
`--case 64` and `--case 65` for the two prefixes. The combined reaction
suite now includes all 66 run-start cases, 3,983 steps and 12 observed
printed listener pairs, counting pairs of identical copies.

Release SHA-256 `a4119393a428d6c8a2bc9785358e52b353711ad76282c899f7265968e52b7ba3`
matched 566/566 scenarios over 43,452 steps and preserved all six historical
suite results. The 881 Rust tests, formatting, Clippy and focused TypeScript
checks passed. Repeating the fresh oracle above with `e94-fresh-$pool` matched
96/96 Standard and 95/96 varied games. The verifier stopped at step 407 of
`e94-fresh-varied/89` on a Hearts and Minds transfer from the Runner rig.
Every menu and tensor checked up to that boundary matched. Keep that game
out of native training until the whole trajectory passes.

### E95a · install routing and alternate order checks

The same registration function now checks `runStart` and `on.install`.
All 17 install listeners have match conditions. Their route includes the
source zone and the side installing a card. A Runner resource can respond
to a Corp install, including one made during a run. The 47 intrinsic install
effects stay separate. The original install frame consumes first-install
facts once. A reaction that installs another card opens a child window and
returns to the captured parent order. The Ob regression exercises Shelter,
The Class Act, free rez and run cleanup. The legal `corp_install_probe.ts`
case 7 exercises two Tranquility payouts and the delayed draw under A Teia.

Use the normal `reaction_suite.ts --verify EXE` command. Only verified
TypeScript menus contribute to `orderCoverage`. For every same-event pair
of different prints in an authored menu, count which print was actually
chosen with the other still present. A third choice proves neither order.
For each missing first choice, replay the registered lists, seed and legal
choices from the start. Require a matching SHA-256 of the entire prefix,
including the original menu and tensor with only the chosen index changed.
Then follow seeded legal choices through up to 24 further decisions. A
branch counts only after the native verifier agrees on the entire trace.
Generate this list once from the authored cases to bound the workload.

On release `9b106009746a5bf742126206e203ba5c7ae1286940806e5b269547d03a81000b`
the 567 authored scenarios matched over 43,507 steps. The added 15 branches
matched over another 1,485 steps. All 125 observed different-print pairs
across 16 events now have both first choices, up from 110. Nine duplicate
print pairs are reported separately. This measures observed menus only.
It does not cover all possible listener pairs or prove every order of a
menu with more than two options. Only the 30 listeners in these first two
families use the new checked dispatch tables so far.

E94a and E95a each matched the complete 28,512-game archive over 24,108,340
steps with 268 previous recoveries. E95a represents Hearts and Minds donors
on both sides and retains a visible zero after the last counter moves.
The `e94-fresh` deals all matched over 120,310 decisions, including varied
game 89. The next `e95-fresh` sample matched 96/96 Standard and 95/96 varied,
with a focus disagreement at step 518 of varied game 85. Keep checking
visible state even where compact observations omit a prompt field.

**E95c verification.** The Artist and Masterwork V37 now carry the installed
source slot to the equipment selection prompt. Their focused card includes
the counters on that copy. On varied game 85, the earlier offer lost an
advancement counter in the view despite a matching compact tensor.

Release SHA-256 `00a28f1c4f9d6da5e10aef536f17094cdb899e25853a7b7ec62058df7e8ccaaf`
passed all 582 scenarios over 44,992 steps. On both `e94-fresh` and
`e95-fresh` it matched 384/384 complete games and all 242,746 decisions.
These two samples include the two regressions used to make the fixes.
The same six historical oracle suites retained their expected lengths.
The 28,512-game archive replay matched every transcript again, including
268 previous recoveries, with no stops, disagreements or regressions across
24,108,340 steps and 12,840,530 policy inputs. Local checks passed for
885 Rust tests, 196 TypeScript tests, 4 Python tests, strict checking of
the suite, formatting and Clippy with warnings denied.

To replay either full regression from `game/`, stream the private trace
directly to the release verifier with the same manual timing and profile.

```sh
bun bench/rust/oracle.ts --mode random --pool varied --seed e94-fresh-varied --start 89 --games 1 --corp-text | "$sim" verify -
bun bench/rust/oracle.ts --mode random --pool varied --seed e95-fresh-varied --start 85 --games 1 --corp-text | "$sim" verify -
```

**E96a.** Rez joins install and run start in the checked dispatch tables.
The registration step accounts for all seven rez listeners and all five
matching predicates. A source in the rig, ice or a root can respond to a
different set of targets. The 29 intrinsic rez effects stay separate.
The Barry and Saci regression plays both orders and checks which cards
the Runner can pay for at resolution. This brings the typed bindings to
37 of 369 printed event listeners across three of 54 event families.
The shared window stack has wider coverage. Registration checks membership
and condition presence. Verifying the actual conditions still needs play.

Release SHA-256 `ab24f0a93512a44ec4a7663586449bd27aa89078f42d7fca44e9e85a2aae264f`
passed 888 Rust tests, formatting and Clippy with warnings denied. Strict
TypeScript checks and 15 tests passed. All 582 scenarios matched over
44,992 decisions, including both orders for 125 distinct pairs. The six
historical suites retained their expected lengths. Fresh manual games
matched the TypeScript referee on 96/96 Standard and 96/96 varied deals
(`e96-fresh-standard` and `e96-fresh-varied`, 122,365 steps combined).
The archive matched 28,512/28,512 games over 24,108,340 steps and 12,840,530
policy inputs, including 268 earlier recoveries.

### E97a · Check printed abilities before a window resolves

The generator now includes access and empty alongside the other six
intrinsic event families. It records persistent and discard listeners by
event, plus the six prints with a once-per-trash instruction. The index
covers 161 intrinsic effects, 369 listeners and 322 match-time conditions.
Twelve conditions belong only to intrinsic text, including the two
`selfTrash` conditions. A future print with both an intrinsic effect and
a listener of the same name needs a new key that distinguishes the two.
The current build rejects that ambiguity before a deal starts.

The shared dispatcher checks queued source and event pairs against that
index. This includes singletons, mixed instructions and both owners' queues.
A later sibling can still become invalid during resolution. Deduplication
keeps the first subject for each physical once-per-trash source. The
Archives path on a root that just saw its own removal follows the same
copy as neighboring cards move. An already discarded card needs separate
permission to observe another event. Delayed install listeners retain the
effect even when their heap slot moves.

The `listeners!` declaration emits the Rust enum and its checked bindings
from the same entries. All 20 steal listeners now use a single exhaustive
match. The choice of handler, eligibility and source zone stay together.
This covers 57 listeners across four event families with typed routing.
The remaining 312 still use family-specific logic. The general check
guards what the stack receives. It cannot see a valid reaction the caller
failed to submit, or prove a Rust handler has the right effect.

The release binary has SHA-256
`e560323fbcd0045e91514522abeee1aff323f5e6b34a97475d8e531433417170`.
All 894 Rust tests, formatting, Clippy with warnings denied, strict
TypeScript checking and 197 workbench tests passed. All 582 manual
scenarios matched over 44,992 steps, including both orders of 125 distinct
pairs. Six historical suites retained their expected lengths.
`e97-fresh-standard` and `e97-fresh-varied` matched 96/96 full games each,
including every ordered menu and compact observation over 62,151 and
58,833 steps respectively.

**Fixed-action replay cost.** Use the first 432 games of each native-b lane
with `native_queue.archive`, `plan_queues` and `execute` in CPU simulation
mode. Prepare once, use 384 slots and four threads, then alternate E96a and
E97a in reversed order on successive pairs. Exclude one warmup per build.
All six measured pairs per lane agreed on transcripts, dispatch, endings,
observation hashes and payload sizes. Wall times overlapped on a busy
machine. Median time rose 2.0% on Scratch and 1.1% on Imitation.

| Recorded choices | E96a seconds, median (range) | E97a seconds, median (range) |
|---|---:|---:|
| Scratch, 156,578 | 2.478 (2.359–2.641) | 2.526 (2.479–2.598) |
| Imitation, 162,255 | 2.484 (2.448–2.592) | 2.512 (2.445–2.576) |

This measures CPU simulation and transport on fixed choices. Inference,
action sampling, verification by a live referee and PPO are excluded.

**Independent checks.** The release matched 28,512/28,512 archived games
over 24,108,340 steps and 12,840,530 policy inputs, including 268 previous
recoveries. Audit L then ran fresh CPU self-play with both frozen compact
6 policies. TypeScript verified all 432 Scratch and 432 Imitation games on
the first pass, without a stop or dispute. Across 727,572 total steps
there were 350,482 voluntary decisions. Each lane's registrations covered
all 613 designs. A registration does not imply that every ability fired.

```sh
python -B bench/neural/native_coverage.py .neural/audit-l --exe .neural/progress-e97a.exe --runtime BUN --scratch .neural/native-c2/scratch/0007.pt --imitation .neural/native-c2/imitation/0007.pt --deals audit-l --rotations 56 --seed 1229
```

### E98 · Score windows and listener parity

The generated registry now drives eligibility and firing for all 21 score
listeners, separately from 44 printed score effects. Across five event
families the shared collectors cover 78 of 369 listener registrations.
291 registrations in 49 families still use domain collectors. A complete
registration table alone does not prove all effects run at the right time.

The optional listener audit compares ordered matches and fires on each
step and at termination. It includes silent singletons and repeated prints.
It compares prints, not physical copy IDs, and excludes intrinsic effects
and empty windows. Keep this omniscient trace out of policy inputs and
training builds.

```sh
cargo build --manifest-path bench/rust/Cargo.toml --release --features listener-audit
bun --preload ./bench/rust/listener_preload.ts bench/rust/reaction_suite.ts --listeners --verify EXE
bun --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --listeners --mode random --pool standard --seed e98-fresh-standard --games 96 --corp-text | EXE verify -
```

Repeat the last command with varied in both the pool and seed. Of 192 fresh
games, four originally agreed on choices but skipped the common window
during installs from operations. An explicit continuation now carries the
originating operation and exact installed copy through the nested prompts.
All 192 then matched over 127,180 actions and 395 matched windows. All
582 reaction scenarios matched over 44,992 actions and 689 windows.
The uninstrumented build replayed 29,376 archived games including 268
previous recoveries, matching 24,835,912 steps and 13,240,064 decisions.

### E99 · Payments and access during cloud self-play

An encounter now offers Ballista's Corp choice only while resolving
its subroutine. A nested Runner payment for Arruaceiras Crew keeps
control until the last contribution. The regression tries all three
credit splits and checks that the payment, trashed cards and hosted
credits settle once.

Poétri installations during multiaccess keep the remaining access
slots aligned with the original copies. Replacement trashes and
returns to HQ share the same index adjustment. Eligible new root cards
still need an inclusion decision. The access count changes between
accesses, after resolving the current card.

Corp ice installation uses the final depth after replacements. The
funding prompt lists feasible amounts from each active Cybersand
Harvester and commits all debits together. The unused part of a split
discount remains available for rez. Placement resumes without another
click or another pass through replacement trashes.

In the first Cloud A sample these two recovery paths appeared on
`cloud-a/0/0/233` and `cloud-a/2/0/320`. New legal branches on the
same deck pairs covered 8 Poétri sequences, 10 ordinary installs and
10 Reanimation Protocol sequences. The combined build matched all
4,747 actions, 4,747 compact inputs and 4,775 states. These are
prefix comparisons. The original move lists were unavailable.
All 582 reaction scenarios also matched, including 689 listener
windows. Reproduce the focused state tests with `cargo test --manifest-path
bench/rust/Cargo.toml --lib` and filters `ballista`, `poetri` and `cybersand`.

### E99 · Additional rez costs and passing ice

The first 384-game development run stopped once on
`e99-fresh-standard/145`. The Corp now chooses a liability before
allocating Mahkota credits and pays the chosen cost once funding
finishes. Bloop defers derezzing its target through the split.
Biawak's forfeiture changes the price before the credit allocation.
The original 1,780-step game and five alternative 711-step prefixes
matched their TypeScript menus and inputs.

The generated registry now checks the eight conditional `passIce`
listeners and the optional audit compares both matching and firing.
That brings the checked total to 86 of 369 registrations in six event
families. The reaction suite reports counts by print. All eight prints
fired in the 582 scenarios, with 50 pass triggers and 711 total listener
windows. Identical copies still share a print label.

Repeat the E98 listener commands with seeds `e99-fresh-standard` and
`e99-fresh-varied` and 192 games each. After the fixes these development
cases matched 384/384 complete games, 250,947 decisions and 806
listener windows. These cases informed fixes. Use new seeds for the
next independent measurement.

### E99f · Cloud decisions and nested continuations

The Cloud A TypeScript referee replaced two completed Imitation games.
Both issues involved effects whose sources changed during a run.
Swapping ice now updates the ongoing encounter's location bonuses
while preserving boosts and already broken rows. Removing Conduit
before access counts are locked removes its contribution from both
previews and actual accesses. Disputed game 105 matched all 949 steps
after repair. Game 214 matched its 300 legal steps. Its next recorded
choice was invalid in TypeScript. Keep alternative legal endings
separate from the original evidence.

Runner installs now suspend a matched window during console memory
selection and resume it after the minimum required programs leave play.
A delayed In the Groove choice belongs to the install, so an outer
event or paid ability can resume afterward. Encounter damage can return
to priority after removing the ice. Lethal damage preserves the correct
run phase. Printed trash subroutines share target selection across
normal, copied and detached encounters, including replacement ice
installed during payment.

The uninstrumented release replayed all 29,376 archived games
(24,835,912 steps) and the 3,024 available post-restart Cloud A games
(2,324,294 steps) without disagreements or stops. The cloud round
procedure is in [CLOUD.md](../neural/CLOUD.md). Also check the
provisional moves, since the accepted complete games have already had
their disputed paths replaced. See the focused Rust tests filtered by
`sipa_rebases`, `world_tree_may_remove`, `replacing_a_console`,
`delayed_install_modes` and `crew_hostile_damage`. Additional guards
remain, including memory overflow caused by detached trash and some
simultaneous damage reactions. Retain the TypeScript gate for training.

### E100 · Matching reactions across interrupted instructions

Use the E98 commands with the same source tree for both sides. The
private tape now checks 248 of 369 registered listeners. It covers run
start, passing ice, success, breach, run end, install, rez, score, steal,
turn start and turn end. Every tracked listener matched and fired in at
least one legal scenario. A specific match can still be canceled if its
source leaves play or another effect ends the game. The trace omits
intrinsic abilities, groups identical prints and stays out of the
player's observation and the ordinary release binary.

Run activations now pay their own click cost once before the server's
optional toll. An install matches both consoles before uniqueness and
memory cleanup. Only a surviving copy may resolve. A Corp install that
interrupts a subroutine or follows a split payment or Epiphany search
carries its caller through replacements. Collect both players' listeners
before giving either a choice. The active player goes first, then the
handler resumes the suspended instruction. The pending rez follows the
original installed copy even when a nested effect changes slots.

The first 768 games per pool with seed `e100-extra-fresh-POOL` found
nine discrepancies. Seven involved private listener traces, one involved
an extra steal action and one stopped during an unsupported install.
The traces exposed skipped install windows and a blank identity entering
the matched queue. Whistleblower now consumes duplicate names at the first
matching access, including when a prohibition prevents the steal.
When permitted the steal happens immediately. To replay an individual
failure, substitute the pool, game index and audit executable below.

| Pool | Indices |
| --- | --- |
| standard | 44, 129, 220 |
| varied | 204, 412, 444, 601, 732, 744 |

```sh
bun --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --mode random --pool POOL --seed e100-extra-fresh-POOL --games 1 --corp-text --listeners --start INDEX | EXE verify -
```

After repair, both releases matched all 811 legal scenarios across
62,448 decisions. The suite checked both first choices for 209 observed
pairs of distinct prints. The audit build checked 1,756 matched windows.
The following independent oracle runs used both Standard and varied
decks. Replace `POOL` with `standard` or `varied` and start at zero.

| Seed | Games per pool | Matched games | Decisions | Matched windows |
| --- | ---: | ---: | ---: | ---: |
| `e99-boundary-fresh-POOL` | 192 | 384 | 252,225 | 4,270 |
| `e100-extra-fresh-POOL` | 768 | 1,536 | 942,915 | 16,031 |
| `e100-followup-fresh-POOL` | 192 | 384 | 249,643 | 4,248 |

All 2,304 games matched through terminal, including every ordered menu
and policy tensor. Only the last row used new seeds after the repairs.
These are random full-timing games. Continue to check the actual policy
trajectories independently before training.

### E104 · Shared timing for encounters, swaps and interrupted draws

The generated registry now checks the side, printed kind and presence of
matching conditions for approach, encounter, bypass, damage, first draw,
action end and purge listeners. A card's printed encounter instruction
remains separate from its reactions. The private observer tracks which
sources matched before the first choice and which survived to fire.
Regenerate private traces when extending the observed events. Ordinary
policy inputs and the version 1 referee format have no listener data.

Damage prevention uses a priority loop. Both engines record the initial
eligible sources, then each use or decline. A paid interrupt can return
after another player acts. A conditional interrupt cannot fire twice.
Keep these counts separate from queued reactions. The registry checks
the paid flag. A standalone breach cannot use a run-only interrupt.

A swap now sends the incoming card through the shared installation
window. The interrupted run keeps its timing during identity and Grid
choices and any bonus replacement, then resumes the original caller.
An ice replacement during a subroutine settles temporary breaker boosts
at encounter end. A previously settled encounter cannot fire its effects
again when the Runner jacks out during movement.

Useful failures to replay with a `listener-audit` build follow. Include
the optional last argument on the second command to exercise the Runner
spending and regaining a click when all remote runs are prohibited. The
ordinary run restriction still applies after continuing without a run.

```sh
bun --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --mode random --pool standard --seed e103-new-fresh-standard --games 1 --start 142 --corp-text --listeners | EXE verify -
bun --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --mode random --pool varied --seed e104-final-fresh-varied --games 1 --start 76 --corp-text --listeners --pick 150=8 | EXE verify -
bun --preload ./bench/rust/listener_preload.ts bench/rust/reaction_suite.ts --listeners --verify EXE
```

For the training profile, repeat the listener suite with compact 9.
The harness replays the original choices from the opening, checks the
chance tape and every non-tensor field, then compares the ordered
actions, input bytes and listeners with Rust. Alternate orders inherit
the same profile. A failed comparison still exits nonzero and does
not count toward coverage. To check a single retained prompt, use
the second command. Both answers should link to a detached public
snapshot after the corresponding upgrade returns to HQ.

```sh
bun --preload ./bench/rust/listener_preload.ts bench/rust/reaction_suite.ts --listeners --current-links --verify EXE
bun --preload ./bench/rust/listener_preload.ts bench/rust/steal_order_probe.ts --case 92 --listeners --current-links --verify EXE
```

Append `--physical-orders` to the first command to try every untested
first option in each ordering menu encountered on the original paths.
The key includes the opening, preceding choices and complete ordered
menu. This catches duplicate copies and different targets of a single
trigger. When there is no distinct visible address, only the option
index is checked. Each alternative replays the prefix and follows up
to 24 further decisions. The sweep does not enumerate all permutations.

The following accepted trajectories caught regressions that short
scenarios missed. Replay with `policy_probe.ts --workload ROUND.json
--choices ROUND.choices.json --deal INDEX` and send the output to
`EXE verify -`. Keep the private workloads outside Git.

| Source | Lane | Round | Deal | Evidence |
| --- | --- | ---: | ---: | --- |
| Audit D | Imitation | 1 | 331 | Decline a replacement during a bonus install, return to movement |
| Cloud A | Imitation | 0 | 355 | Expire four temporary strength after removing ice during installation |
| Cloud A | Scratch | 6 | 21 | Expire one temporary strength on the correct copy of a breaker |

The E104 audit passed all 837 scenarios. It checked 63,794 choices,
1,971 queued windows and 14 damage prevention windows. All 287 tracked
registrations fired at least once across those scenarios. That leaves
82 of 369 printed registrations outside this check. Of the 222 pairs
offered together, 213 had distinct names and ran in both orders. Nine
had duplicate names.

For the random check, run the commands above without `--pick` or
`--start`, using `--games 192` and each pool's seed
`e104-final-fresh-standard` or `e104-final-fresh-varied`. All 384 games
matched the referee on 240,868 ordered menus and policy inputs and
241,252 states including terminal states. These are development
regressions after fixing a failing deal in the varied set.

### E105 · Server approach, tags and agenda installs

The server approach window collects the attacked server's active
listeners before checking the cost or private targets of each effect.
An ability can still appear in the ordering menu if resolving it does
nothing. Track the first approach separately for each server. A change
of position can leave other effects waiting. Trashing cards from HQ to
end a run also uses the shared trash order before the parent can finish.

Treat taking or removing several tags together as one event. Match
both sides before either makes a choice. Keep the original handler
suspended during a Connection install, and keep Corp and Runner
removals separate. Capacitor's encounter bonus follows the transition
between zero and positive tags, including changes made to pay a cost.

The [agenda continuation](src/corp/agendas.rs) uses the same
[install window](src/servers/installs.rs) as a basic placement. The
caller travels with the replacement prompt. A free rez follows the
original physical card through additional installations, including
another copy of the same design. A revealed card stays known from the
moment it enters play. The separate inclusion choice during a Poétri
breach and Tucana's split discount still have their own continuations.

For a detailed trace, run `approach_server_probe.ts` or `tag_probe.ts`
with the same preload and verification arguments as `reaction_suite.ts`.
The following development transcripts exercise the transitions in
ordinary play. The deal numbers are zero-based.

| Source | Lane | Round | Deal | What to check |
| --- | --- | ---: | ---: | --- |
| Duet A | Scratch | 1 | 211 | Both Corp trash choices appear while paying Anoetic Void |
| Duet A | Imitation | 1 | 145 | End-of-turn placement survives the replacement prompt and Runner response |
| Duet A | Both | 1 | 422 | Free rez resumes after installed-card reactions |
| Audit E104 | Both | 0 | 420 | A score listener installs into an existing remote with Tranquility Home Grid |
| Audit E104 | Imitation | 0 | 111 | Meat damage does not open a net damage prevention choice |
| Audit E105 | Scratch | 0 | 312 | Direct Access suspends Earth Station's toll and remote limit |

The random development checks use seeds `e105-fresh-standard` and
`e105-fresh-varied` with 192 games each. For a single failure, set
`--games 1 --start N` on the corresponding oracle command. Standard
95 allocates the activation credit before choosing a hosted card at
Paule's Café. Standard 145 flatlines during a paid pump at initiation.
Varied 105 projects the current face of Dewi on the flip prompt.

Keep the independent verifier enabled. If restoring an identity's
text leaves too many remote servers, the simulator stops for recovery.
Other examples include simultaneous spend reactions during Café funding
and nested Synapse installs. Do not treat a passing sample as a rule
implementation for those paths.

After the repairs the 384 development replays matched 260,294 ordered
menus and policy inputs, 260,678 states and 75,619 random samples.
The 854 targeted scenarios checked 64,673 decisions, 2,034 reaction
windows and 14 prevention windows. All 298 tracked registrations
fired, leaving 71 of the 369 printed registrations outside the private
trace. Both orders matched for 221 distinguishable pairs. Nine pairs
shared a name. These counts measure event coverage, independently of
the [frozen policy samples](../neural/study.md#e105--measure-fresh-recoveries-separately-from-replay).

### E106 · Installed text, paid abilities and Unleash

The generated reaction registry records which Corp cards are active
faceup by definition. Bangun can make another agenda visible without
activating its score-area listeners. Check activation when collecting
the queue and again when the ability would resolve. Keep the public
card visible in the observations.

Runner paid activations use the same debit and reaction window for
Hyperbaric, Self-modifying Code, Prognostic Q-Loop and Paule's Café.
Funding prompts address the original slots. On debit the window retains
the physical source, the interrupted phase and any fixed discount.
Emptying a credit account can shift that source before the remaining
effects finish. The Runner returns to the original window after both
sides finish. The Café selects equipment after payment. Q-Loop marks
its use before payment and reveals the stack afterward.

Unleash shares the encounter decoder for fixed tag, net damage and
core damage subroutines. The caller determines where to resume after
a prevention or reaction prompt. Keep explicit recovery for unsupported
dynamic subroutines and encounter-only prompts.

Reproduce the following cases with the [local trial verifier](../neural/README.md#rechecking-completed-cloud-trials)
and `policy_probe.ts`. The deal and step indices are zero-based.

| Heads A arm | Round | Deal | Step | Earlier failure |
| --- | ---: | ---: | ---: | --- |
| Control | 5 | 200 | 535 | Faceup Divested Trust in another remote entered the steal queue |
| No mechanics | 5 | 200 | 356 | Same registration and bug on a different sequence of moves |
| No mechanics | 7 | 379 | 474 | Unleash rejected Pharos before offering its three subroutines |

The first two failures occurred on direct games in the archived trial.
A check limited to replacement games would have missed them.

The listener audit now covers `break`, `fullBreak`, `iceBreakClick` and
`fire`. Keep the first break and the completion of the last unbroken
subroutine separate within each encounter. Each active copy of Tyr
sees the spent clicks, including copies protecting another server.
Resolve the fired instruction before its Raindrops follow-up. This
includes copied instructions through Mycoweb, Zato and Nanisivik.
Run `break_probe.ts` with the same preload and flags as the suite.

The 867 scenarios matched 65,484 steps and 2,070 reaction windows,
including 222 distinct pairs in both orders and nine duplicate pairs.
Twelve additional printed registrations fired. The suite now checks
310 of 369 registrations plus 14 prevention windows. The remaining
59 registrations lack this coverage. The two 512-game random checks
with `--corp-text --listeners`, seeds `e106-fresh-standard` and
`e106-fresh-varied`, matched all 664,820 steps.

Three more regressions came from the paired Audit E106 workload.

* Scratch 48 paid an additional scoring cost. Recheck the physical
  agenda and its advancement requirement after the trash window,
  keeping paid costs even if Ob replaced the agenda. The parent
  operation resumes whether or not the Corp receives points.
* Scratch 348 had ice only on a prohibited server. Bravado and
  Kompromat share the server prompt and explicit no-run choice.
  Each event still goes to its own destination.
* Imitation 179 lost memory during World Tree's trash. Run the full
  minimum-set memory selection before searching. Keep the type of the
  initial target and track the ability source by physical instance.
  Even trashing that source leaves the pending search intact. All four
  first choices matched through step 567, including three alternate
  prefixes cut off intentionally after the search began.

### E106 follow-up · Interrupted ice and standalone subroutines

Recheck Adapt A with the same trial verifier using job `adapt-a` and
the completed archive digest. Two of its seven recovered games still
failed on the first E106 release.

* Round 4, deal 255, step 950. An installed-trash trigger had to finish
  after the ice was gone. Aggressive Trendsetting now retains the
  continuation for access, paid priority or automatic removal while the
  Runner chooses whether to spend a click. A second copy or a conflicting
  simultaneous trash listener still requires recovery.
* Round 7, deal 384, step 383. Replacing a program during an encounter
  left Ansel at strength three instead of four. Both the replacement
  and mandatory memory paths now remove every departing program's
  contribution once, before changing any slots. The separate ice-removal
  path continues to use its original server coordinates.

Zato and Nanisivik can now fire the same fixed damage and tag instructions
as an installed encounter. Preserve the original run window across
prevention, damage reactions, a flatline or an interrupted tag. Fire the
subroutine listeners once the instruction finishes. This also applies
when the source ice left play before the instruction began.

```sh
bun --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --mode random --pool standard --seed e106-extra-fresh-standard --games 1 --start 482 --corp-text --listeners | EXE verify -
```

This 886-step game fires Tithe through Zato after an Ob search. The
original stop was at step 765. The companion tests cover prevention,
both Trendsetting choices and Nanisivik with Reality Plus.

Run 512 games for each of `standard` and `varied`, seed
`e106-extra-fresh-POOL` with POOL replaced by the selected pool.
Use the same flags as above without `--start`. After the repair,
both sets completed with zero mismatches or stops. The combined
checks covered 678,036 states and 13,666 listener windows.

### E107 · Replacements, access and action timing

Match the whole breach replacement window before asking the Runner to
order it. Snapshot each eligible physical card in rig order, followed by
the resolving run event. Declining consumes just that copy's offer.
Accepting replaces the instruction, including its ordinary continuation
and all remaining offers. A redirect to R&D goes directly to breach
listeners without another success or replacement window.

The shared reaction stack also orders simultaneous action and play
effects. It retains the selected Archives entry across Heliamphora
offers and the interrupted access across draw choices. After one host
takes the card, the remaining matched copies cannot take its neighbor.
An access listener checks the public condition at the occurrence.
The accessed card's intrinsic text remains separate.

Run the three new probes individually with the listener build or use
`reaction_suite.ts` for the aggregate. The first integrated build
matched 896 cases, 66,821 decisions and 2,150 recorded listener windows.
All 335 audited registrations matched and fired. This extends coverage
by nine breach replacements, seven access listeners and nine action
and play listeners. The remaining 34 registrations include 15 trash
listeners. A listener firing in a probe does not certify every interaction.
The Heliamphora and Flagship combination still stops for the referee.

```sh
for probe in replacement_probe access_probe107 action_probe107; do
  bun --preload ./bench/rust/listener_preload.ts bench/rust/$probe.ts --listeners --verify EXE
done
bun --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --mode random --pool varied --seed e107-fresh-varied --games 1 --start 201 --corp-text --listeners | EXE verify -
```

For a full random pass use 512 games without `--start` on each of
`standard` and `varied`, ending the seed with the pool name. The first
pass exposed three gaps. The following cases also exercise the
continuations beyond the original mismatch.

| Pool and index | First affected step | Behavior |
| --- | ---: | --- |
| standard 95 | 269 | Returning Madani to grip trashes the uninstalled programs it held. |
| varied 201 | 1,010 | An agenda installed by Ansel keeps the encounter open through its reveal and advancement. |
| varied 496 | 1,104 | Trashing a revealed copy of Envelopment in Archives moves that copy to the end faceup. |

The neural [E107 audit](../neural/study.md#e107--reaction-coverage-and-credit-assignment)
also exercises a host returned before an attachment, a sacrifice
offered during an agenda's install and rez, a hosted event reaching
the heap, and run-end timing. Rezzing ice during run end no longer
satisfies the attacked-server condition. An ordinary rez during
the attack still does.

E107d passed 896 scenarios (66,821 decisions), firing 335 of 369
registered listeners, up from 310. Fifteen of the 34 unobserved
listeners concern trash. Heliamphora plus Flagship remains an
explicit stop. Fresh 512-game standard and 512-game varied suites
matched all 651,806 ordered menus and policy tensors, 652,830 states
and 14,285 listener windows. Historical fixed-action replay matched
51,408 accepted games (43,350,756 steps and 22,654,440 policy inputs).
Windows covered 29,376 games and Linux covered 22,032. The build
digests are recorded below for use with the archived schedules.

| Platform | E107d executable SHA-256 |
| --- | --- |
| Windows | `a12192dc82711208a2506e09595c353089483e4cd2849ca3692cb52a90d1c29c` |
| Linux | `bac6a21daaa82a9ed0f34110d934eafe4c2c771bea1d2fbaf9b49f407362b6f0` |

### E108 · Trash receipts and access limits

The private version 2 audit now includes all 15 `on.trash` registrations.
Regenerate older listener tapes for this comparison. Intrinsic effects
still participate in the ordering menu, independently of the registration
counts. A listener can match at the start of an instruction and become
invalid before its owner gets priority.

During a breach and when the Runner trashes encountered ice, capture the
installed sources before removal. Collect the agenda, retained root and
first-trash rewards in the same window. The Runner can collect rewards
before a Corp ability forces a click decision. A tag, damage or install
can interrupt that window. Finish the original access before offering
the separate access-trash rewards. The same window mechanism tracks a
Corp sacrifice through Ob's search and Yákov's payout. The original
installation can disappear during the replacement's rez.

For damage, the first hit from a granted subroutine can schedule more
damage. Resolve the child packet and its own prevention and trash choices
before resuming the parent. Printed Saisentan subroutines supply their
own bonus, and a bonus packet cannot recursively trigger the same effect.
Lethal damage stops the row before its draw.

Flagship restricts **which access can be offered next**. Keep the
remaining candidates until the next access. Trashing Flagship retains
its restriction during the breach. Hosting it on Cupellation can make
the remaining accesses available again. Flagship can only be installed
on HQ or R&D. The Archives-only Heliamphora can operate while Flagship
protects another server.

Use a build with `--features listener-audit`. The last command checks
one whole accepted rollout, including forced passes, against an
independent TypeScript reconstruction. Only the offline probe receives
the private reaction tape. The network never receives it.

```powershell
foreach ($probe in 'trash_probe107','flagship_probe','reaction_suite') {
  bun --preload ./bench/rust/listener_preload.ts bench/rust/$probe.ts --listeners --verify EXE
}
bun --preload ./bench/rust/listener_preload.ts bench/rust/policy_probe.ts --listeners --workload ROUND.json --choices ROUND.choices.json | EXE verify -
```

All 940 scenarios passed in E108j (68,833 decisions). They matched and
fired 350 of 369 registered listeners, up from 335. The remaining 19
registrations across 15 event types lack this independent audit. Keep
the TypeScript referee for training. A matching prefix alone is never
sufficient to accept a trajectory.

The random check uses 512 deals each from varied and standard, with
seeds `e108-fresh-varied` and `e108-fresh-standard`, Corp card text
and listener tracing. All 1,024 completed and matched (671,394 menus
and input tensors, 672,418 states, 14,755 reaction windows). The first
432-game Reuse A Scratch rollout also matched on 325,974 steps and
7,892 windows. These sets overlap the ordinary replay archive where
they use the same schedules and actions.

Record a pass once using the ice installation before opening pass
reactions. Derezzing the encountered ice can leave it installed. In
that case the Runner still passes it and receives any run-end payout.
The original disputed Reuse A round 5, deal 272 now matches all 1,030
available steps. Later decisions on that trajectory were discarded.

### E109 · Return to the instruction that initiated an install

An install has two different identities to preserve. The card that
started the effect can move or disappear. The physical copy that was
installed can also move while another ability resolves. Use the typed
`AfterInstall` continuation to resume the original instruction and
track the target by installation number when the effect needs it.

* Tag removal can install a card before the scored agenda returns to
  R&D. Only shuffle once the install reactions have finished.
* A start-of-turn install can trigger a second install. Apply the scoring
  restriction to the original copy, even when the two prints match.
* The same printed install ability can return to an action or to an
  interrupted breach. A new root during the relevant steal gives the
  Runner the inclusion decision before matching installation listeners.
* When a Runner replaces a program during payment, keep the incoming
  card ahead of subsequent removals. Policy features and the full-state
  verifier use the same ordering, with visibility determined separately.

For private searches always offer the shuffle choice, including when
the stack has no eligible program. For simultaneous HQ trash, keep
Archives visibility until the trash window closes. Compute the current
point goal from the active identity so blanking can suppress a modifier
without removing counters.

`install_return_probe.ts` exercises all four return paths (turn start,
click, trash, steal) with both players' install listeners. The complete
E109c suite passed 944 scenarios and 69,031 decisions. It matched and
fired the same 350 of 369 registrations. The [replay report](../neural/study.md#e109--test-rejected-paths-independently-of-accepted-replays)
separates discarded trajectories from the accepted game archive.

### E110 · Private searches and sacrifices outside runs

All four Runner effects using TypeScript's `searchAndInstall` now share
one Rust menu rule. Sort by print, retain the physical slot only for
resolution and offer the shuffle even with zero eligible cards. A World
Tree payment can remove the source itself while enforcing memory. The
search still belongs to the successful-run window and precedes access.

An off-run ice sacrifice can start a trash order that leads to a second
install and rez. Release the original prompt slots before collecting
the trash window. After the last receipt, restore the original rez
frame. Its saved parent owns the rest of the agenda or operation.
Off-run sacrifices have no run strength bonus.

### E111 · Return from trash during access and successful runs

When a root trashes itself to start an encounter, remove it from the
remaining accesses first. Keep its visible identity while the shared
trash window resolves. Ob and Yákov can resolve in either order.
Reacquire the chosen ice by its installation number before the
encounter. The shifted root slot belongs to a different card.

World Tree can trash the card hosting it. Resolve that payment through
the same recursive removal path as any other host. The saved search
can finish after both cards leave play. Other successful-run listeners
still check their sources before access.

The policy simulator tracks zero through 128 subroutines per encounter.
Masks include granted rows and preserve each row independently through
movement. Larger counts stop for TypeScript recovery. The legacy batch
protocol still rejects encounters exceeding its signed mask width.

### E112 · Listener coverage and interrupted payments

The private audit now checks the remaining 19 registrations across 15
events. A single immediate effect records its match and firing together.
When effects compete, the shared window matches both players' sources
before resolving any of them. An interrupt can cancel a pending ability
or pause an instruction. Forfeiting Greenmail can now open a draw choice
before the Corp finishes paying the quoted rez price.

Run the suite from `game/` on Windows to regenerate and verify the tapes.

```powershell
cargo build --locked --release --features listener-audit --manifest-path bench/rust/Cargo.toml
bun --preload ./bench/rust/listener_preload.ts bench/rust/reaction_suite.ts --listeners --verify ./bench/rust/target/release/trace7-sim.exe
```

All 974 scenarios matched across 70,682 decisions. Each of the 369
registered listeners matched and fired at least once. The suite includes
deliberately truncated games, so this establishes coverage only through
the decisions checked. Keep the TypeScript referee for complete games.
At E112, derezzing ice hosting multiple copies of Saci during Bloop,
Hákarl 1.0 or Lightning Laboratory required recovery when the Runner
had to choose their order. E115 covers those interruptions.

### E113 · Persistent reactions during access

At run end, collect active sources on the attacked server and then
snapshots of eligible cards the Runner trashed during access. Preserve
the original server and Archives location of each copy. The registry
specifies which events survive that trash. Moving the card to a host
creates no snapshot.

Run `run_end_probe.ts --case 22` with the same preload, listener and
verification flags as the suite above. Hosting a rezzed upgrade with
Cupellation followed by an agenda steal leaves the Runner untagged.
The existing trash and installed cases still give two tags. The full
suite now matches all 975 scenarios and 70,722 decisions.

### E115 · Ordered reactions during derez

Pause the paying effect until the Runner finishes ordering the hosted
Saci payouts. Remember the installation and where the interrupted
instruction will continue. A pending Bloop stays hidden until payment
finishes. A derez can invalidate a pending rez listener. Return to
the original reaction group or the remaining Laboratory target.

`derez_probe.ts` exercises both orders for each of four interrupted
instructions. These eight cases cover 678 decisions. The audit suite
matched all 983 scenarios, 71,400 decisions, 72,383 states and 2,533
reaction windows. All 369 registrations matched and fired. The Linux
release also matched all 13,824 accepted Clock A games across 10,599,952
steps and 5,933,422 policy observations. Its SHA-256 is
`b9fd7345726abdef30007ab485bf5f6d8b91d3fe304e0ea41f95f895e132e40b`.
These replays leave the original experiment binaries and results intact.

### E116 · Reusing a printed choice outside an encounter

Ballista's subroutine uses one typed choice between ending the run
and trashing a program. An encounter, a detached ice and Unleash each
resume their own interrupted instruction. Unleash does not start a run.
With no program installed, a request to end a nonexistent run has no
effect. With multiple programs, the Corp still chooses the target.
Unsupported instructions and standalone memory overflow require recovery.

`unleash_probe.ts` covers declining, an empty rig, ending and two trash
targets. These five cases add 279 decisions. All 988 scenarios matched
across 71,679 decisions, 72,667 states and 2,543 reaction windows.
All 369 listener registrations matched and fired. In Rate A higher,
round 4, deal 379, the old build stopped at step 362. The new build
matched 946 decisions and 170 chance events to the end. Four alternative
choices on the same opening matched through the next response.

The Linux release with SHA-256
`10bc929e6792cc50da79d63bfebb5873472bab64391ead6ca46f3a8903e7aa3b`
replayed all 13,824 independently accepted Rate A games, including
the four that required recovery during training. The observation and
action digests, outcomes, steps and forced passes matched for every
deal across 5,726,243 policy observations and 11,089,875 steps.

### Bad publicity and suspended operations

An operation or a successful run can trigger Editorial Division's
first bad-publicity search. Keep the suspended operation or remaining
run-success reactions while the Corp searches or declines. Vulture Fund
pays immediately but its income reaction waits for the bad-publicity
window. The Zwicky Group can then offer its agenda ability exactly once.

`publicity_probe.ts` checks eight legal branches through Vulture Fund,
Game Over and Take a Dive, including a second Fund in the same turn,
declining a search and both orders with another run-success listener.
The previous binary stopped on all eight. All 329 new decisions matched
the TypeScript oracle. The combined listener audit matched all 996
scenarios, 72,008 decisions, 73,004 states and 2,555 reaction windows.
All 369 registered listeners matched and fired. These fixtures cover
the tested interaction orders. Independent trajectory verification
and recovery remain enabled for general self-play.

### Nested operation reactions

Each completed operation opens its own play window before its parent
resumes. A Terminal removes the remaining clicks after its own play
window. A later click gain from the parent does not reopen the action
phase. This also applies when the inner operation resolves without a
prompt, or a trash interrupts the reaction.

`operation_probe.ts` exercises eight legal Nuvem cases, including a
three-operation chain, accepting and declining the trash, and a Terminal
played through Pivot. All eight were previously blocked. All 362 new
decisions match TypeScript. The full differential suite now matches
1,004 scenarios, 72,370 decisions, 73,374 states and 2,579 reaction
windows. All 369 printed listener registrations matched and fired.
Keep the independent verifier and recovery for other orderings.

### Expend and interrupted meat damage

Expend now resolves the revealed HQ trash through the shared trash
window. Angelique Garza Correa then deals meat damage, so Prana
Condenser cannot prevent it. The Runner can answer Steelskin Scarring
before the completed action triggers and the usual response window,
even after the Corp spends its last click. `expend_damage_probe.ts`
checks both answers with Âu Cơ and Nuvem in four legal scenarios.
All 238 decisions matched TypeScript.

After independent local TypeScript re-verification, Windows release
SHA-256 `de49d83f729db22a80b60ec509ab0fa2b3e546ef17bc572d465d28760e5371e4`
matched all 6,912 Heads B and C control games across 5,401,957 rule
steps and 2,759,679 policy rows. This includes Heads C round 6 deal 262,
which previously stopped at step 790. No mismatches or unsupported
steps remained in these controls.

The static Linux x86-64 build for future training (SHA-256
`c5337342eed9039738fa75aefac04aeaf2909da910f0c7c2e93505ed4259ae77`)
also matched the ordered observations, chosen indices, final outcomes,
step counts and forced passes for all 6,912 games. The separate
differential suite passed 1,008 scenarios and 72,608 decisions. All
369 registered listeners matched and fired. Keep independent replay
enabled on new games. Neither build replaces a running experiment.

### Companion upkeep and hosted events

When Paladin Poemu trashes Bling, the hardware enters the heap before
its hosted events. Losing the host cancels its pending turn-end trigger.
If Bling resolves first, the events reach the heap before the hardware.
Neither order triggers Steelskin Scarring from the host. Both orders
matched TypeScript in `turn_end_probe.ts` cases 25 and 26. A Rust test
also checks that a memory shortfall interrupts upkeep and the next
Companion resumes after the Runner frees enough memory.

The original Heads B attention round 4 deal 290 choices had stopped
at step 507. Rust now matches the recovered 512-step TypeScript prefix
through all 240 recorded policy choices. The previously accepted
trajectory took a different branch, so its completed replay is separate
evidence.

### Check which card a prompt refers to

Use the offline `focus` verifier on compact 8 transcripts. From `game/`,
pick a contiguous deal range in a control archive. The CLI needs the
original action indices and both registered lists. Use UTF-8 redirection.

```sh
cargo build --manifest-path bench/rust/Cargo.toml --locked --release --bin trace7-sim
bun bench/rust/focus_trace.ts .neural/ts-129-heads-b/control --start 84 --games 12 --oracle > .neural/focus-b84.jsonl
bench/rust/target/release/trace7-sim focus .neural/focus-b84.jsonl
```

Without `--oracle` the TS script emits only acting-seat references and
alignment fields. The verifier requires the expanded privileged trace.
Keep it local and out of policy inputs. Rust reconstructs each state from
the beginning of the game and chooses a candidate address before reading
the label. Compare the one-based position on the projected board. Two
visible copies of the same design can have different addresses. Count
unknowns separately, including faces with no board row. The
`choice_fallback_options` count weights each explicit choice prompt by
the number of actions that use its focus as their source.

Check `passed`, game and step coverage, `firstWrong` and both seats'
`wrong` and `unknown` counts. A correct replay with unknown addresses
still has a gap in coverage. This command cannot change the observations
used by training.

### Physical card order and hosted ice

Keep a Runner event's original play-area slot on its resolving
effect. A second run or breach may follow a removal during the
first run. Recomputing the slot at run start misplaced the original
event behind that removal in Heads C round 1 deal 226 at step 944.
For installed ice prompts, use the shared standalone projection to
include hosted cards and strength modifiers. Deal 257 at step 59
was missing a hosted Runner program. Both failures reproduced
before the changes and passed through the end of the game afterward.
The tests cover duplicate copies and programs on neighboring ice.

The [linked action audit](../neural/study.md#e174--compare-every-legal-option-to-the-acting-seats-projection)
adds optional `--round N` and `--links` to `focus_trace.ts`. With
`--oracle --links`, `trace7-sim focus FILE` scores the five action
fields on copied compact 8 menus. The report includes unresolved
differences by seat and sparse edits for the frozen-policy probe.
An edit records the deal, step, menu size, option index, original
tuple and predicted tuple. A wrong patch fails the report. A
successful report permits explicitly counted abstentions and
unrelated uncorrected fields.

The Windows release passed 864 linked game tapes and another 128
Standard and 128 varied random games with seeds
`e174-regression-standard` and `e174-regression-varied`. All
172,403 random menus and tensors matched. The static Linux build
`b8cff0c955f8b19707e8d6ad9a229f8a75883369b30580b8ce1467beded2e57b`
also replayed all 13,824 compact 6 Pass controls and direct-attention
games from Heads B and C, matching 5,522,950 policy observations and
ordered choices over 10,790,701 steps, skipped passes and winners.
The latter check does not cover every detail of an omniscient
state or a seat's verbose projection.

### Runner destinations

`trace7-sim focus -` reads an expanded `--oracle --links` stream on
standard input. For a complete archived round use the chunked
[offline verifier](../neural/study.md#e178--what-does-the-runner-target).
The new `targets` report has the same shape as `links`. Both propose
edits independently on copies of the original compact 8 menu.
The destination supplies the server and position when combining
two edits. Only Runner options with no explicit destination qualify.

For a run quote, require a visible event or installed ability and
exactly one eligible server after public costs, modifiers and
restrictions. For a live encounter, require a unique visible current
rezzed ice row in the packed observation. After a faceup trash,
the run can still identify that copy during encounter or movement.
Record its installation and exact Archives offset. Rebase the slot
on removal, including during a suspended run. Clear it when that
copy moves again or the approach changes. Require the same public
row and approach, and reject replacement or forced encounters.
Never follow a vacated position to another installation. Ambiguous or unrecognized actions retain
their original values. A proposed target must match the TypeScript
projection in all three destination fields. Existing print and source
differences are scored separately. The offline diagnostic leaves the
network input format and the live simulator untouched.

With `--oracle --links --destinations`, the TypeScript trace
labels every target difference with its projected role and whether
the development treatment actually supplied it. Rust predicts
first. The optional `targets.destinations` report groups gaps by
which implementations supplied the address, the role and the
projected zone. Empty maps mean that seat had no target gaps.
[Run the complete comparison](../neural/study.md#e184--compare-individual-destinations-against-the-projected-menu)
to reconcile the counts with every archived step and sparse edit.

### Audit the complete current menu

From `game/`, run the offline verifier on an independently audited
compact 8 round with its original choices and deal numbering.

```sh
python -B bench/neural/focus_suite.py .neural/ts-129-heads-b/control --exe bench/rust/target/release/trace7-sim --round 1 --current --destinations
```

The TypeScript oracle resolves physical copies in the acting player's
projection. Rust first computes its own source and destination proposals
and combines the action print, both addresses and both server coordinates.
Destination coordinates take priority. A prompt for a card still in the
deck can introduce a detached face only from a visible prompt. The verifier
checks all 32 words on that face and checks the prompt marker separately
from the menu. An old access token can have the same row number by chance.

Wrong edits abort. Add `--require-exact` to reject any incomplete
menu, including a coincidentally correct address with a missing face.
Otherwise inspect `current_exact_menus` against `current_menus`
for each seat even on a successful exit. A missing marker can leave
every option correct. Diagnose `missing_` by phase, zone and printed
card and `remaining_` by phase and zone. Neither the labels nor any
reference edits feed the native policy. This diagnostic preserves the
existing observation and history contract of the live training profiles.

### Emit the references in the policy stream

Select compact 9 in a history workload with `access_links` and
`current_links` both true. Keep the existing automatic pass setting
fixed in comparisons. Rust resolves physical references in the acting
seat's view without the oracle. The next decision remembers the old
compact 8 action. This prevents a transient prompt or detached face
from carrying a stale address into later history. Independent shadow
audit and recovery use TypeScript to build the same current projection.
The offline `focus` report above remains a separate diagnostic.

Run both pools from `game/` against a fresh release binary.

```sh
bun bench/rust/oracle.ts --mode random --pool standard --seed random-e195c-standard --limit 6000 --games 128 --tensors --current-links | bench/rust/target/release/trace7-sim verify -
bun bench/rust/oracle.ts --mode random --pool varied --seed random-e195c-varied --limit 6000 --games 128 --tensors --current-links | bench/rust/target/release/trace7-sim verify -
```

Use the [training and replay checks](../neural/README.md#train-and-verify-compact-9)
to cover packed rollouts, the independent audit and the two checkpoint
profiles on fixed accepted choices.

Rust indexes immutable printed subroutine effects by card ID once. Each
encoder reuses a buffer for visible subroutine rows and clears it before
every observation. It recomputes the live effects and physical addresses
for that seat, including which rows have already fired or been broken.
Without a prompt or access placeholder, compact 9 fills destinations
directly in the outgoing menu and leaves the history copy untouched.

### Measure the independent TypeScript audit

From `game/`, pass complete workloads with their adjacent `.choices.json`
and `.audit.json` files. This reads the tapes without running Rust or
changing the training data.

```sh
bun bench/rust/audit_speed.ts --workers 4 --repeat 2 --warmup 6 .neural/coverage-e195c/scratch/0000.json .neural/coverage-e195c/scratch/0001.json
```

Each worker warms both paths on six games, alternates which goes first
on each deal, and reverses that order on the second pass. Every replay
must match the archived digest, step and pass counts, deal and winner.
The reference builds two projections for compact 9. When no prompt has
focus, the audit reduces a copy of the same encoded view and checks
the links against the original rows. Focused prompts still use both
projections. Older profiles use the same code in both arms.

`workerSeconds` sums the individual replay durations across workers for
each pass. Startup, warmup and training are excluded. CPU contention
can change the timings, so use a quiet machine, compare both orders
and measure end-to-end throughput separately.

### Runner trash outside access

From `game/`, build with `cargo build --locked --manifest-path bench/rust/Cargo.toml --features listener-audit`.
Use the resulting simulator path in both commands.

```sh
bun --no-env-file --no-install test bench/rust/trash_batch_probe.test.ts
bun --no-env-file --no-install --preload ./bench/rust/listener_preload.ts bench/rust/trash_batch_probe.ts --listeners --verify bench/rust/target/debug/trace7-sim
bun --no-env-file --no-install --preload ./bench/rust/listener_preload.ts bench/rust/reaction_suite.ts --listeners --verify bench/rust/target/debug/trace7-sim
```

Chain Reaction, Charm Offensive and Light the Fire! use the same
trash window. Apply costs before moving the batch, preserve surviving
listeners and eligible removed sources, and distinguish each public
Archives subject. Never identify facedown targets in ordering menus.
Damage and Aggressive Trendsetting suspend the window until the
Runner answers. Resume the interrupted effect when both players finish.

The focused suite covers 12 cases and 582 decisions. Previously ten
stopped and two disagreed with the oracle. The expanded suite matched
1,022 scenarios and 73,493 decisions with all 369 registered listener
IDs matched and fired, including 66 alternate orders. This measures
scenario coverage. Hosted removals and active printed trash payouts
outside access still take the guarded recovery path.

### Replay repaired compact 9 deals

From a verified E209 Bounded archive, replay the accepted action list
with a `listener-audit` build. For example, set `ROUND` to the prefix
of the B control round `0005` to check the charge prompt and its counters.

```sh
bun --no-env-file --no-install --preload ./bench/rust/listener_preload.ts bench/rust/policy_probe.ts --listeners --workload "$ROUND.json" --choices "$ROUND.choices.json" --deal 51 | EXE verify -
```

Charge prompts follow the selected installation. Delayed events and
trashed abilities follow their own heap slots through intervening removals.
A facedown Archives choice can retain its position without disclosing the
print. When replacing several ice, visit hosts in selection order and
their programs in rig order before rebasing survivors. A nested rez keeps
the interrupted encounter open through the Runner's choice.

Across the 22 repaired deal and arm combinations, terminal matches on
the accepted tapes rose from 11 to 19, covering 19,800 matching menus
and tensors. Two then stopped on Unleash targeting Syailendra and one
differed on the Archives menu after a purge.

Syailendra now offers the same advancement choice during encounters,
Unleash and copied instructions, even if the source left play. Only
currently installed advanceable cards are eligible. Both accepted
Bounded A replays of deal 379 that stopped here (control round `0001`
and bounded round `0004`) matched through all 2,535 decisions.

For Archives, update the remaining eligible copies after a trash batch,
including new facedown cards from HQ. Keep visited copies distinct when
the same print returns from a host. Bounded B round `0014` deal 53
matched all 679 accepted decisions. The original disputed tape first
diverged at step 549. Its prefix ends there. A separate two-breach
check matched 88 decisions through the second breach.

Anvil's paid protection can be interrupted when Ob installs Stavka.
If that nested ability removes the original Anvil, resume the ordinary
encounter-end effects. Keep the vacant position until the jack-out
decision. Bounded B round `0008` deal 314 originally stopped at step
740. With a diagnostic continuation it matched through step 954.

The combined release build with listener auditing matched all 22
accepted games, 23,014 menus and tensors, 23,036 state and listener
checks and 4,624 chance samples. The eight original disputes and
fourteen retired trajectories matched for 22,781 decisions, with
21 terminal games and the Archives prefix. Continuing the latter
from its first divergent choice gave 23,187 matched decisions across
22 terminal diagnostic games. On exhausted prefixes, start at 1,
update with `s = (Math.imul(s, 1664525) + 1013904223) >>> 0` at
each new non-forced decision and choose `s % actions.length`.

Check original disputed choices separately. Provisional choices can stop
early, and any generated continuation tests rules parity only. These
replay counts do not estimate the repair rate of a new training run.

### E242 · Tags during a free rez

Ping can give a tag when a stolen Send a Message or a scored Lightning
Laboratory rezzes it. The tag window now restores its parent rez after
both players finish, including an install by Sebastião. Pending rez
listeners still run before the breach or run initiation continues.
An interrupted tag outside approach still requires a real rez frame.

From `game/`, run `cargo test --offline --locked --manifest-path bench/rust/Cargo.toml --features listener-audit ping_`.
The regressions check a second R&D access and delayed Working Prototype
power. Separate compact 9 TypeScript checks used Complete Image vs Chisel
at `e241-ping/80` for both paid and free rez, crossing both install choices
with both Reality Plus rewards. An Open deal at `e242-lab/13` crossed both
rez orders with two installation targets and declining. All 14 prefixes
matched through 984 menus and tensors and 998 state and listener checks.
The prefixes share openings and test timing only.

### E246 · Rezzing ice again with Window of Opportunity

Envelopment adds four power counters to its remaining counters on every
rez. Window of Opportunity's optional rez at run end waives all costs,
including the extra liability payment. Its shared rez window finishes
both players' reactions before returning to the remaining run-end effects.

From `game/`, run `cargo test --offline --locked --manifest-path bench/rust/Cargo.toml --features listener-audit window_rez_`.
The original Links A current round 12 deal 321 first disagreed at step
430. Its 1,108 steps now match. Links B access round 7 deal 123 stopped
at step 605. Replaying all 362 provisional choices and then using the
deterministic continuation above matched all 744 steps. Both accepted
replacement games still matched in full.

Four additional Open prefixes at `e246-window/49` and `e246-window/40`
checked Barry installing or declining before Envelopment loads counters
or the Corp chooses Lycian subtypes. Across the four games and four
prefixes, 3,169 menus and tensors and 3,177 state and listener checks
matched TypeScript. Only the provisional game used generated follow-ups.

### E247 · Run timing and revealed Archives targets

Ob records the visible run timing before the Corp pays a trash cost.
If an earlier action displaced the ice, the search and install show
movement while the original priority window remains open. A cost that
itself removes the ice keeps its original timing. Nanisivik Grid keeps
the exact revealed Archives copy on the resolving reaction through the
subroutine's choices. Removing a neighbor shifts that address. Removing
the card clears it, even if the next card has the same title.

Rate C higher round 9 deal 137 previously disagreed at step 1,198.
The original 1,227 steps now match. Links B current round 4 deal 386
used all 553 provisional choices, then the deterministic continuation
above. The first subroutine prompt at step 894 previously lacked a
compact 9 address. All 1,575 steps now match. Including both accepted
replacement games, TypeScript and Rust agreed across 4,861 menus and
tensors and 4,865 state and listener checks.

From `game/`, run `cargo test --offline --locked --manifest-path bench/rust/Cargo.toml --features listener-audit --lib -- ob_after_crew ob_snapshots_approach nanisivik_reveal`.

### E250 · Paid windows after ice leaves play

Ob, M.I.C. and paid attempts to end a run now share a timing snapshot.
The Runner's click and prevention choices show movement if an earlier
ability removed the encountered ice. When M.I.C. itself pays that cost,
the choices still show the encounter. Spending the click or preventing
the stop returns priority to the same player and window. The next offer
reflects the empty position.

Rate E control round 0 deal 277 previously diverged at step 465.
Both the original 814 steps and the accepted 870 steps matched TypeScript
through the terminal, including all menus, tensors and listener checks.
Eight additional Open prefixes at `e250-mic/57` and `e250-mic/291`
crossed Precision Design and Ob with prior removal by Arruaceiras Crew
or self-removal, and spending a click or preventing with Lucky Charm.
Six disagreed before the fix. All eight now match through 726 decisions.
These prefixes share openings and measure timing only.

From `game/`, run `cargo test --offline --locked --manifest-path bench/rust/Cargo.toml --features listener-audit --lib -- mic_ ob_snapshots_approach`.

### E252 · Linux parity on a fresh registration round

At `77c8bd8c`, both x86-64 Linux musl release builds ran under WSL.
The ordinary build reproduced the E205 policy stream hashes for both
432-game E202 compact 9 blocks and the original disputed version of
block 1. Both builds matched 34,234 steps from 16 recent pairs of
original and replacement traces, including one intentionally bounded
prefix, and the eight E250 timing scenarios.

The fresh TypeScript sample used `--mode random --current-links`,
with seeds `e252-linux-standard` (indices 0–160) and
`e252-linux-varied` (0–270). For each trace the audit build checked
the listener tape as well. The ordinary build received the same
decisions and tensors with the listener fields removed. Registration
covered all 613 designs, including all 32 Standard bans. Registration
alone does not exercise every ability.

Both builds completed 429 of 432 games. Standard 130 disagreed on
the Archives menu. Varied 81 stopped at a copied Mycoweb install and
Varied 261 could not resolve a compact 9 Maglectric prompt address.
The archived E141 compact 8 block also exposed the Archives disagreement.

### E257 · Accessing a trashed root in Archives

When the Runner can access only Adrian Seis, trashing that copy from
the Archives root still permits access to it in the discard pile. The
permission follows the physical card and each zone counts as a separate
visit. Other arrivals and older copies with the same title stay excluded.

With just this change, the Linux builds matched E141 deal 344 through
1,798 steps and all 5,444 steps of Standard 128–135. The ordinary build
also reproduced the E205 hashes for all 432 E141 games and the E202
blocks above. To replay the smaller case from `game/`, use a
`listener-audit` executable and run

```sh
bun --no-env-file --no-install --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --mode random --seed e252-linux-standard --pool standard --start 130 --games 1 --current-links --listeners | EXE verify -
```

The first difference was at step 91. To compare the other tested branches,
add `--limit 94` and either `--pick 90=0` to leave the root or
`--pick 88=0 --pick 89=0` for a tied psi game. These are shared prefixes.

### E261 · Follow the original reaction through a new prompt

- An Alarm Clock run uses the installed run request. Earth Station
  gets a separate payment decision, and the remaining turn-start
  listeners resume after refusal or completion.
- Direct Access suppresses both identities during a steal against
  Thule. Keep the steal in the turn history and restore the identities
  on either shuffle choice.
- A copied Mycoweb install retains its physical source until the
  install choice resolves. The encounter continuation handles decline,
  replacement and the two completed subroutines.
- When Maglectric trashes itself, its subsequent derez choice takes
  the exact heap slot from the active reaction. A duplicate with the
  same title cannot supply the prompt address.

Repeat the E257 command with `--pool varied --seed e252-linux-varied`
and `--start 81` for Mycoweb or `--start 261` for Maglectric. For
Mycoweb, append `--pick 383=2` to select Boto. On either
build, continue to compare the ordered menu, each visible tensor
and the state at terminal. Only the audit build takes the listener
rows. See [the study](../neural/study.md) for the separate tests on
accepted training trajectories.

### E270 · Install during a successful run

World Tree now starts an installation with a success continuation.
The parent frame owns the phase during nested memory, hosting and
tag decisions. The Corp sees the original successful run when Reality
Plus reacts to Borrowed Goods. Resume the remaining listeners before
opening access. The same continuation handles removal of World Tree
itself. Only the installation that made the request can complete it.

From `game/` run these with a regular simulator and a listener-audit
build respectively. Append `--case 0` through `--case 7` to isolate
one path. The reaction suite also runs the eight paths.

```sh
bun bench/rust/world_tree_probe.ts --verify SIM
bun --preload ./bench/rust/listener_preload.ts bench/rust/world_tree_probe.ts --listeners --verify AUDIT_SIM
```

The previous simulator stopped on all eight paths. The new one
matched all 582 decisions. The Read-Write Share case uses varied
registration 178. The other three installations use legal Open lists.
These are reachability checks. See [the study](../neural/study.md)
for the independent complete-game comparisons.

### Installed psi games and hosted program trash

The bids stay sealed until both players commit. The funding prompt
keeps the installed source and pending result while spend triggers
resolve. A flatline ends play. Otherwise the callback resolves the
contest once and returns to the interrupted reaction window. Include
the live Shackleton site in the payment projection only while its
response is pending. Other synchronous payment callers still stop
if they encounter a response they cannot resume.

Thunderbolt uses the same trash path for an installed host as for a
single program. The game discards its contents in physical order.
Choosing the child alone leaves the host installed. See E436 in the
[training study](../neural/study.md) for the original failure traces,
the alternative choices and the complete Linux replay population.

### Tag removal while approaching ice

A connection installed during a run records the interrupted timing
before taking ownership of the tag and install offer. This lets a
nested removal and the Corp's install retain the run phase even
when priority passes to the other player. Once both players finish,
resume the interrupted rez. Check the install and decline branches
with the following command from game/.

    cargo test --offline --locked --manifest-path bench/rust/Cargo.toml ping_keeps_approach

E447 in the [training study](../neural/study.md) compares the full
rejected trace and its accepted replacement to the TypeScript referee.

### Returning a program hosting multiple Corp cards

Return the program to the grip and release its faceup Corp cards to
Archives in hosting order. Preserve earlier copies and their visibility.
This uses the same removal path as other departures. The returned
program does not count as trashed. Keep the referee fallback for
unsupported Runner attachments. Run the focused checks from game/.

    cargo test --offline --locked --manifest-path bench/rust/Cargo.toml f2p_returns

### Resolve visible choice links before assigning ordinals

Use `linked_choices: true` with the compact 9 forced-pass workload
to request `manual-compact-11-pass`. Omit `structured_runs` for this
profile. Only choices without a subroutine index are eligible. After
resolving all visible action links, compare the other 35 words. Word 21
is zero for unique choices and counts from one inside each remaining
tie. Preserve the same number in the remembered action. Keep compact
8 history addresses and the end-the-run effect on indexed subroutines.

Run `bench/neural/current_replay.py --linked-choices --exe SIM ROUND.json`
with the training Python and Bun to verify both profiles on an accepted
manual round. See E450 in the [research log](../neural/study.md) for
the independent presentation and history check.

### Following a trashed run source and a vacant ice position

A run started by a program retains that installation's identity. When
a later prompt refers to the trashed program, follow the exact public
heap copy. Removing an earlier heap card shifts the address. Removing
the original clears it. The prompt can still name the printed ability.
A new installation or a different copy in the heap cannot take over.

When ice leaves its position during approach, an interrupting paid
choice and its cost reactions report movement. Keep priority in the
original window. Nested installation prompts retain their parent's
timing. The same test for a vacated window covers encounter ice.

From game/ run the focused checks and the TypeScript comparison
with a simulator built using `--features listener-audit`.

    cargo test --offline --locked --manifest-path bench/rust/Cargo.toml --lib -- trashed_run_source_tracks paid_cost_and_its_trash_offer
    bun --preload ./bench/rust/listener_preload.ts bench/rust/reaction_suite.ts --listeners --current-links --physical-orders --verify AUDIT_SIM

See E453 in the [training study](../neural/study.md) for the two
observed failures, replacement games and replay scope.

Runner events ending in a draw use `rig::economy::finish`. Apply
any refund or stack removal once before entering that continuation.
The Class Act can suspend the draw. Keep the event in resolution
until the selection and draw complete, then send it to its normal
destination. See E567 in the [training study](../neural/study.md)
for the interrupted Skimming choice, Ashen Epilogue cleanup and
full-game comparisons.

Use `rig::draw::together` for a shared draw during a break. For
Umbrella, wait for both answers, let The Class Act interrupt before
either hand changes, then check Corp exhaustion. The same continuation
returns to the break listeners after immediate and interrupted draws.
See E761 for the original prefix and accepted recovery.

For hosted strength modifiers, update every encounter layer affected
by installation, removal, rehosting or counter changes. Use
`rig::hosts::add_virus` when a counter can change the host's strength.
A forced encounter can suspend another ice or the same ice. See E568
in the [training study](../neural/study.md) for a mid-encounter
installation and the incremental archive checks.

When a Runner event has the **Corp** reveal a card, call
`identity::reveal` once for a nonempty reveal before resolving the
next effect. This includes a revealed HQ agenda for Chrysopoeian
Skimming and the revealed HQ sample before Shred trashes it. Looking
at a card, declining and paying with an empty sample leave Hyoubu's
first reveal available.

When a subroutine rezzes ice, pass `AfterRez::Subroutine` to the rez
window. Its continuation closes the firing row once the entire
reaction group finishes. A Barry install and a Stavka sacrifice
can both intervene. An individual choice must return to its parent
window even on decline. If the source left play, settle the
encounter before movement. See E607 and E608 in the
[training study](../neural/study.md) for full-game reproductions.

From `game/` run the focused tests with
`cargo test --offline --locked --manifest-path bench/rust/Cargo.toml --features listener-audit --lib -- skimming_reveal shred_reveals mycoweb stavka`.

Keep a delayed effect that belongs to one run on that run. Mayfly
records its physical installation when it breaks a subroutine.
The run-end window matches it once. A second run started during
resolution can mark that installation independently. Its own
window must never inherit the suspended run's marks. Regress with
`cargo test --offline --locked --manifest-path bench/rust/Cargo.toml --lib mayfly`.
E611 in the [training study](../neural/study.md) includes both the
disputed game and the accepted replacement.

When a subroutine installs a card, retain the firing ice for pricing,
the selected copy for its address and the interrupted window for
resuming play. Ansel 1.0 and 2.0 pay the usual cost. Drafter installs
for free. A revealed Archives card can install itself, so the return
window must survive movement, replacement and install reactions.
The same choices apply inside an encounter and when Nanisivik Grid
fires the instruction from Archives. E650 in the [training study](../neural/study.md)
checks both lines of the recovered deal. Run the focused regression with
`cargo test --offline --locked --manifest-path bench/rust/Cargo.toml --lib detached_installs`.

### Rez costs during a suspended breach

Use `servers::ice_price` for modifiers that apply to every ice rez
during the active run. Tread Lightly can still affect a simultaneous
or nested effect on another server after an agenda is stolen. Apply
the surcharge once before clamping the price or checking available
funds. Keep the installation cost and any unused rez allowance separate.
Approach, Mycoweb and a combined install and rez share this calculation.

The cross-server regression covers an ordinary run and both sides
of the affordability threshold. Run
`cargo test --offline --locked --manifest-path bench/rust/Cargo.toml --lib a_run_event_changes`.
See E904 in the [training study](../neural/study.md) for the original
disagreement and verified replacement.

### Firing Envelopment from another encounter

Use the firing source's current base row count for both direct
and Mycoweb instructions. Only the last base row trashes the
source. Earlier rows attempt to end the run with the correct
source, even when the encountered ice cannot end it. Finish
host cleanup and any Ob installation before checking whether
the outer encounter survived. A surviving Mycoweb continues
with its remaining rows and the run event receives the nested
fire notifications. The regression covers zero, one and four
power counters, each stop row, the trash row and the Ob prompt.
Run `cargo test --locked borrowed_envelopment` here.

### A free install when an asset is trashed

Vaporframe Fabricator uses the same printed reaction for a
breach, a run-ending trash and a batch outside a run. The
Archives source remembers its former server so each removed
copy applies its own destination restriction. The Corp's
HQ choice belongs to the installation process. A suspended
ancestor breach cannot take ownership of a nested trigger.
After installation or decline, resume the window that made
the offer. Tests cover the access, Charm Offensive and batch
paths with `cargo test --locked vaporframe`.
