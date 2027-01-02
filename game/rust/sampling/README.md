# Native decision sampling

`trace7-sampling` is an offline Rust library. It uses [the production rules](../rules/src/lib.rs)
for moves and outcomes and [the native AI](../ai/src/lib.rs) for policy decisions.
The [throughput example](examples/throughput.rs) plays complete matches in memory.
It measures the ordinary policy and rules loop. It runs no training, expert search,
browser rendering, network requests or database operations.

## Run the throughput example

Use a Rust toolchain with edition 2024 support from `game/rust/`. The workspace
lockfile pins the dependencies. [build.rs](build.rs) reads the checked-in deck
data and expert weights under `game/data/` and the Swiss registrations in
`game/bench/worlds2026/swiss.json`. Keep those files in place. On a machine
with an empty Cargo cache, run `cargo fetch --locked` first.

```sh
cargo build --locked --offline --release -p trace7-sampling --example throughput
bin=target/release/examples/throughput
"$bin" --help
"$bin" --games 8 --threads 1 --pool starter --seed comparison --offset 0
"$bin" --games 8 --threads 4 --pool starter --seed comparison --offset 0
```

Adjust the binary path for a custom Cargo target directory. For a debug build,
omit `--release` and use `target/debug/examples/throughput`.

| Option | Default | Meaning |
| --- | --- | --- |
| `--games` | `8` | Number of measured deals. |
| `--threads` | `1` | Worker count from 1 through the number of games. Workers claim whole matches. |
| `--offset`, `--seed` | `0`, `t7-throughput` | First schedule index and seed prefix. Deal `i` uses `<seed>/<i>`. |
| `--pool` | `starter` | `starter`, `standard`, `open`, `all`, `varied`, `swiss`, `dev` or `confirm`. |
| `--level` | `2` | Both policies use level 0, 1 or 2. Only level 2 receives the opposite registration in this practice harness. |
| `--timing` | `smart` | `smart` or `manual` for both seats, including funding. Smart settles authorized passes and combined priority windows. |
| `--warmup` | `1` | Complete unmeasured games using `<seed>/warmup/<i>`. Zero skips warmup. |
| `--audit` | off | Also hash the acting policy's next memory and the ordered journal after each settled move. Only a digest is printed. |
| `--max-decisions` | `4200` | Positive per-game limit on policy decisions. An unfinished game fails the run. |

### Compare runs

1. Keep the build profile, toolchain, machine load, warmup, deal range and
   policy settings fixed. Change only the variable under study. Alternate the
   runs and retain the JSON reports from multiple repetitions.
2. Check `schedule_sha256` first. It hashes seeds and ordered deck registrations.
   The report sorts matches by deal index before hashing, so worker completion
   order is immaterial. For a speed-only change, also compare `choices_sha256`
   (acting side and serialized typed terms of each policy choice),
   `outcomes_sha256` (result, turn, both scores and reason), decisions, offers
   and automatic passes. Investigate divergence before attributing a speedup.
   For an additional check, repeat each schedule with `--audit` and compare
   `trace_sha256` across builds and thread counts. This includes the events of
   automatic steps, but omits the full board and RNG state. Audit serialization
   adds work, so leave the flag off for timed runs. Smart and Manual can ask
   different questions and require separate comparisons.
3. Use `matches_per_second` and `decisions_per_second` against `wall_ms`.
   Schedule construction, warmup and reporting are outside the timer. Worker
   startup, dealing, decision checksums and play are inside it. `match_ms` and
   stage times sum elapsed durations across workers and can exceed wall time.
   `observe_ms` builds the seat observation, `ai_ms` includes context creation
   and policy choice, and `apply_offer_ms` includes the next menu and subsequent
   Smart settlement. `checksum_ms` times the per-choice identity check and hash.
   Review `corp` and `runner` separately for offer counts, stage timings and wins.

The example derives a reproducible scalar policy roll from a separate hash
stream. The [server](../server/src/native/matches/bot.rs) uses its own private
sampling scheme. A matching seed alone cannot reproduce a server game.

### Reuse within a decision

The seat projection checks for hosted installations once before walking the
board. Pending removals still use the seat's staged rig. The policy reuses
the visible rig and prices for the same observed server and budget across
route comparisons. A hypothetical hand, rig or balance gets fresh estimates.
Synthetic servers are priced separately even when their names match.
The loop guard shares the board portion of a fingerprint only within one
menu. Reinstalling an accessed card still uses its own history.

These estimates expire with the observation or policy context. Keep them
out of saved policy memory and never reuse them across seats or deals.
For training, count prompts with multiple eligible actions separately from
engine decisions. A forced move can still update the seat's history.

On the Hard manual Varied schedule with seed `t7-throughput`, the
projection, estimate and loop-guard changes together cut retired
instructions by about 24% against `b5db76c97`. The comparison used
instrumented release builds on Apple Silicon with 96 games on one thread
and 320 on ten, each with two warmup games. Choices and outcomes matched.
Run `--audit` separately to check memory and the activity log. Use the
same policy revision and deck lists on both sides of a speed comparison.

## Operations

| Module | What it does |
| --- | --- |
| [decks](src/decks.rs) | `matchups(pool, round)` schedules Corp and Runner registrations. Starter includes the starter and boosted pairs. All adds those pairs to Open. Varied rotates three substitution passes before changing opponents. Swiss registrations are held out of construction. Dev and Confirm use separate evaluation recipes. |
| [curriculum](src/curriculum.rs) | `curriculum` cycles through scoring, advancement, economy, building, installation, theft, defense and racing positions. `breaker_lesson` varies the rig, guard and run commitment. Both use Standard or Varied. `opening_handicap` grants the Corp nonwinning points at mulligan. `settle` handles priority until a decision remains. |
| [features](src/features.rs) and [selection](src/selection.rs) | `encode` produces 48 state integers, 32 per board row and 36 per action in offer order. `encode_with_selections` appends up to 64 quoted break plans per eligible offer. `selections` retains the actual ice and row handles for each plan. |
| [priors](src/priors.rs) | Proposes possible opposing registrations from visible cards, public presets and applicable Heist information. Runner scouting reports belong to that seat. |
| [worlds](src/worlds.rs) | For open lists, `Evidence::observe` combines one observation and its seat memory. `worlds` samples hidden placements by attempted index. Contradictions can yield fewer worlds than requested. [World::branch](src/worlds/branch.rs) opens a fresh game and checks the acting window, restrictions and one-to-one offer matching. |
| [hypotheses](src/hypotheses.rs) | `describe` combines seat features, installation ages and recent visible events. It addresses unknown installations, opposing hand slots and unknown top cards. `hypothesis` and `truth` align proposed assignments and executor-only labels to the same slots. |
| [refine](src/refine.rs) | `draw_worlds` samples without replacement using keyed Gumbel noise and finite log weights. `leaves` follows two base offers in each shared world to a terminal result or the next decision, retaining forced inputs. A failed child rejects the pair. |
| [expert](src/expert.rs) | `proposals` infers opposing lists. A [Pilot](src/expert/search.rs) can challenge the baseline on its first eligible action window of a turn. It compares shortlisted moves in matched worlds using terminal outcomes or the next turn's [value estimate](src/expert/models.rs). It excludes incomplete worlds and keeps the baseline if evidence is insufficient. |
| [milestones](src/milestones.rs) and [run_audit](src/run_audit.rs) | Track voluntary agenda actions and basic runs for delayed labels, and record run commitments, opportunities, accesses and consequences for analysis. `Milestones::outcomes` requires a finished game. |

## Use the production engine

Keep the game, entropy, hidden placements and full journal in the trusted
executor. Give a policy one acting observation, that seat's memory and only
the lists and scouting information it is allowed to know. The caller controls
these inputs. Preserve separate memory, `Pilot`, `Ages` and `Recent` per seat and
match. Restore the corresponding history when branching.

[DecisionPoint](../rules/src/turns/decision.rs) owns a game and its current
menu. The executor can consume a disposable branch with `play` and avoid
cloning the position or generating its menu again. A rejected action
consumes that branch too. Keep the original branch for speculative search.
The live adapter retains atomic validation and rollback for client input.
`decide_owned` moves one seat's memory through a decision, so use it when
you can discard that work on error. Use `decide` when retaining a prior
memory for comparison, overrides or rollback.

```rust
use trace7_ai::{Context, Memory, decide_owned};
use trace7_rules::{DecisionPoint, Game};
use trace7_sampling::{decks::{Pool, matchups}, features};

fn first_move() -> Result<(DecisionPoint, [Memory; 2]), String> {
    let pair = matchups(Pool::Starter, 0)[0];
    let deal = Game::recorded_deal("example/0", pair.map(|d| d.deck()), None)?;
    let mut game = DecisionPoint::new(deal);
    let mut memory: [Memory; 2] = Default::default();
    let actor = game.game().side;
    let view = game.observation()?;
    let rows = features::encode(&view, &features::Context::default())?;
    let i = actor as usize;
    let choice = decide_owned(
        &view,
        std::mem::take(&mut memory[i]),
        Context { level: 2, ..Default::default() },
    )?;
    assert!(choice.index < rows.actions.len());
    game.begin_revision(1);
    let game = game.play(choice.index)?;
    memory[i] = choice.memory;
    Ok((game, memory))
}
```

- An appended break-plan row is outside the base menu. Look up the corresponding
  `Selection` using `row - view.offers.len()` in `selections(&view)`. Pass its
  original offer index, ice and ordered handles to the live adapter’s
  [`ManualMatch::check_break`](../live/src/manual.rs)
  and `apply_break`. The numeric mode is a feature only. If the policy's
  recommendation changes, use `trace7_ai::memory_after` for the accepted base
  offer and commit that seat's resulting memory only after successful play.
- For labels, call each collector's `selected` before applying the chosen
  action. After resolution and any automatic steps, call `resolved` once and
  feed each seat's `Recent::record` the resulting `game.game().activity()`
  before beginning the next revision. Keep `Description::truth` for offline
  labeling at the corresponding pre-move position. Withhold labels from play.
- For counterfactuals, [Deal::open](../rules/src/puzzle/position/simulation.rs)
  accepts active action windows outside runs and missions. The sampler only
  supports Heist at HQ. Branches carry the public pool version, shared format
  and unmodified score target from the observation. Private registration labels
  stay with the real match. Discard a failed reconstruction and keep the original game intact.
  A refinement callback receives the hypothetical registrations and the
  acting seat's inputs. Keep proposed deals and both seats' labels in the executor.

## When a sampled action is the same decision

An open list determines the physical supply. The [seat observation](../rules/src/observation/simulation.rs)
determines the visible placement and the [actor's progress](../rules/src/observation/simulation/turn.rs).
The progress record stays in memory and contains only facts available to that
actor. It has no original game reference or private shuffle state. A policy
wire export cannot substitute for a fresh decision.

Classify every turn fact when adding it. Keep occurrences for both
seats, even when a later draw is the first way to use one. Restore
per-copy locks independently of public reminders and pending click
loss independently of today's click balance. Only the Corp needs the
private HQ origin for its click ability. If public evidence of an
off-turn run or access leaves relevant facts unknown, decline the
sample. A settled draw batch is eligible. Pending instructions and
cards still resolving are outside this reconstruction.

[Copy progress](../rules/src/observation/simulation/turn.rs) carries spends,
uses and turn-relative facts on their own board copies. Rebind these to the
sampled occurrences. A replacement copy cannot inherit another copy's
spent bank. The turn and piece records are destructured exhaustively so a
new engine field requires a decision about restoring, rebinding or excluding
it. Compare the next effects as well as the first menu. Flame Out must still
trash the program paid for from its bank, and The Class Act must honor a draw
already taken this turn.

Rebuild each host before its children. Reserve one copy per installation,
held card or condition in its owner's list, including nested attachments.
An unknown hosted agenda uses a hypothesized print and keeps its back in
the Runner's projection. An existing installation can outlast a host's
active ability. A new installation still needs an eligible host and room.

Reconstruct installed children, then all holdings in the order visible
at the table. Conditions retain their own positions even if their text
changes an installation. The board features still encode installations
and active operation modifiers in the same positions as before. Storage
and a Runner condition must not create extra installed-card rows.

Rebind the actions already taken to the new copies. Wage Workers checks
prior actions on that particular card. Jeeves counts only clicks spent
while that installation was active, and spending its refund closes the
window for every action. A fresh observer cannot inherit a spent allowance
from a removed copy. A shared turn limit need not mean a card used its own
ability.

Keep the actual installations involved in prior rezzes, passes,
equipment use and virus gains. An anonymous rez still consumes the first
rez. A removed ice leaves no target for an effect that needs that copy.
Rebind the first trash batch only when its targets are still in the heap.
An unrepresentable delayed instruction or declaration blocks simulation.
An unrevealed campus is a known pending choice. Draw its hypothetical
destination uniformly from the same legal choices given to the Corp.
The sampled deal never receives the actual answer.

Admission reconstructs both sets of turn effects from the same terms used
to open the deal. Central access and outermost ice restrictions survive.
A different grant, such as skipping discard at turn end, can change later
play without changing the current offers. Those decisions are ineligible
until the grant can be restored.

Check what the *next* player can see and do. The Corp always sees its
ice, even when only one copy is remembered by the Runner. The private
[continuation](../rules/src/observation/simulation/turn.rs) carries that
fact on the installation, the activation order of surviving subroutine
grants and spent ice assignments. Rebind them by the deal's handles.
Never infer the order of grants from attachment order, or treat a lost
assignment as permission to use the program on any ice. These facts
need no new public fields. A later rez, run or change of priority tests
them even when today's offers are identical.

Compare both players' visible facts, the full projected card trees and
every typed offer after translating handles. A different price, prior
count or grant fails the comparison even if the menu labels are unchanged.
Missing evidence, unresolved references, unsupported terms or ambiguous
matches discard the proposal. An unavailable forecast leaves the original
choice intact. See [the outcome checks](src/worlds/tests/continuations.rs).
