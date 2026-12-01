# Can the Runner benefit from engine search?

The in-game Runner proposes a good move quickly and sometimes misses a much better sequence. We compared that policy with an offline Runner that tries alternatives in disposable engine matches. This is a measurement of two bots against the same Corp. Neither bot establishes what an expert can win.

## What the player is allowed to know

The planner accepts a Runner view, that seat’s memory and legal actions. It has no live match, seed, shuffle or private transcript. It knows the designed archetype lists as a prior. For the projected identity it enumerates plans and ice packages consistent with the reports in the view, visible cards and remembered root accesses. It samples a list, places hidden ice and roots by type, applies the existing remote-agenda estimate, and assigns remaining cards to HQ, facedown Archives and R&D. It shuffles the unseen part of the Runner’s own list too. A commander’s starting Hub comes from outside the shuffled list. A faceup Jeitinho that the Runner scored comes from the Runner’s list.

A disposable match starts at the current action window. It reconstructs the visible rig, common hosting, system cards, marks and turn resources before creating legal actions. It then uses the ordinary engine for costs, run windows, triggers, damage and scoring. A branch receives fresh handles. Handles from the real board serve only to match references. Each simulated seat plays from its own projection. The Runner learns a sampled card’s identity only when it becomes visible. A hidden card swap in the real game cannot change the sample or decision given identical observations.

These are plausible positions. The model does not reconstruct every secret or the preceding history. It can misplace a guard or miss a tell about HQ. It samples Méliès U’s secret campus uniformly and only uses reports present in the action view. Its lightweight inventory rejects unsupported zones or nested hosts. A branch with an inconsistent score, goal, grip limit, memory or missing action is discarded. If too few complete samples remain the regular policy chooses. Each action in one comparison sees the same initial hypothetical cards and random stream. The stream can diverge after different decisions.

## Choosing a line

Once per Runner turn at Headquarters, take the standard action, a promising run, a setup alternative and up to one more highly ranked action. Resolve the rest of the turn and the Corp’s reply with the shared hard policies. A win or loss dominates the nonterminal score, which values points, liquid credits, grip, breakers, tags and advanced remotes. Only the first action is played for real. Later actions respond to what was actually revealed. Prep, routing, loadout, mulligan, other prompts and Corp play are unchanged.

The selected version uses six samples and up to four actions per sample. It requires at least five complete samples. With all six complete, the alternative has to beat the regular action by more than 0.1 in at least five, and improve the average score by more than 1.5. This deliberately leaves many decisions alone.

## Development and fresh comparison

The development set was `twin-crossing`, 96 deals per tier. All rows have the same baseline, 73 wins at I and 38 at IV. The first prototype silently skipped IV because it did not recognize commander identities and their bonus agenda. The following runs include the fix. Counts are whole-heist wins.

| End of simulation | Worlds × actions | Support, mean gain | I | IV |
| --- | --- | --- | ---: | ---: |
| Start of Corp turn | 4 × 3 | 0.50, 1.0 | 74 | 42 |
| After Corp reply | 4 × 3 | 0.50, 1.0 | 75 | 44 |
| After Corp reply, late only | 5 × 4 | 0.60, 0.9 | 74 | 42 |
| Game end, late only | 5 × 3 | 0.20, 1.0 | 73 | 43 |
| After Corp reply, conservative | 6 × 4 | 0.67, 1.5 | 79 | 48 |

Late means either side has at least four points or an unknown root has at least two advancements. Work per arm differs, so this is a prototype comparison. It cannot tell us the isolated effect of extra depth.

We selected the last row before scoring `glass-elevator`, 30 seeds for each Runner/Corp pairing at each tier. Four deaths in prep per tier count as losses in both arms. The paired 95% intervals use the standard error of the per-deal differences in wins. Heists are the units of analysis. Simulation samples are not additional heists.

| Tier | Regular | Search | Wins gained / lost | Difference in percentage points |
| --- | ---: | ---: | ---: | ---: |
| I | 290/360 (80.6%) | 299/360 (83.1%) | 22 / 13 | +2.5 [−0.7, +5.7] |
| IV | 150/360 (41.7%) | 166/360 (46.1%) | 36 / 20 | +4.4 [+0.4, +8.5] |

At I, search ran in 2,977 of 2,996 first-action windows and changed 236 moves. At IV it ran in 3,174 of 3,221 and changed 342. In four local workers the median/p95 time per searched window was 47/90 ms and 58/98 ms respectively. This excludes other actions and server transport. The fixed Corp makes no use of search. A human skill estimate would need human games.

On the 63 historical lost finales in [the replay notes](heist-loss-replays.md), both pilots won 43. Search rescued five and gave back five. Neither pilot won #188 or #236. The two losses are especially useful because hand-directed play had previously won both.

## Which decisions were missed?

We ran a separate hindsight probe on the regular pilot’s losses. At each eligible first action, replay the same deal and change exactly one shortlisted move, then hand all later choices back to the regular pilots. Stop at the first win. This finds a line that works on a particular stream. Using the results to choose a live move would cheat. It is not a clear rate a player could attain.

| Tier | Lost finales | At least one winning deviation | Of those, search still lost |
| --- | ---: | ---: | ---: |
| I | 66 | 65 | 43 |
| IV | 206 | 149 | 115 |

To check sensitivity to luck, replay that first successful alternative and the original move over 12 matched random continuations starting at the same decision. Keep both deck orders and the entire prefix fixed. Vary later random calls, including HQ access, damage discards and reshuffles. For I the alternative beat the original on 48 of 65 deals, tied on four and lost on 13. Across continuations the original won 356/780 and the alternative 575/780. For IV the corresponding counts were 115 better, 11 tied and 23 worse, with 448/1,788 versus 982/1,788 wins. Choosing cases and moves after seeing the original outcomes favors the alternative. These are diagnostic labels for further testing, not evidence that the search policy can find all those moves.

On #188 the first shortlisted opening that won was an immediate Server 1 run. Across 24 alternate futures the normal opening won 0 and that opening won 17. The normal pilot had assumed it could add Mayfly while retaining K2CP Turbine and Coalescence. In play the install trashed both. Running immediately let Orca break Ballista for two credits, saved enough money to trash La Costa Grid, and let Coalescence fund a pair of Sure Gambles. On #236 none of the 45 single changes worked. Redrawing the initial grip did win one replay. The different cards make that insufficient evidence for changing the mulligan policy.

## Reproduction

Use revision `180a1a8` for the original policies. Run from `game/`. The paired driver’s default settings are the conservative row. The jobs share the starting seed and route. The diagnostic is a separate command and never enters the decision loop for either arm.

```sh
work=$(mktemp -d)
node --experimental-strip-types heist/searchBench.ts --prefix glass-elevator --count 360 > "$work/pairs"
node --experimental-strip-types heist/searchBench.ts --summarize < "$work/pairs"
node --experimental-strip-types heist/searchBench.ts --prefix glass-elevator --count 360 --probe --futures 12 > "$work/diagnostics"
node --experimental-strip-types heist/searchBench.ts --prefix twin-crossing --count 96 --horizon game --late --worlds 5 --width 3 --support .2 --threshold 1 > "$work/late"
# Use the frozen cases.jsonl from the replay notes.
node --experimental-strip-types heist/searchBench.ts --cases < "$work/cases.jsonl" > "$work/frozen"
```

For parallel runs split the seed range with `--start` and `--count`, concatenate the outputs and summarize once. The summary rejects duplicate seed/tier pairs. The one-turn and reply horizons end at the first decision of the next Corp or Runner turn, including mandatory start-of-turn effects before that decision. Capped branches contribute no score. Raw results and hypothetical deals stay out of saves and source control.

The next useful experiment is to compare whole plans with a target, a resource budget and an exit condition. In particular, keep enough cash to contest the scoring remote while building an R&D engine. Training a position evaluator on independent outcomes and testing it on new deals would let search recognize longer-term consequences without replaying every branch to game end.

## What the simulator taught the live pilot

The initial remote planner appended Mayfly to an already full rig. On #188 it priced the run using the benefits of every installed program, then actually trashed K2CP Turbine and Coalescence for the two memory units. The shared planner now drops a proposed setup step whenever the hypothetical rig would exceed its actual memory limit. Ordinary install decisions can still replace a program. The regression position takes the direct run when memory is full and selects Mayfly after adding two memory.

On the original 63 frozen finales the regular pilot still won 43. It picked up #188 and #236 and lost #194 and #200. In the [alternate-future benchmark](heist-loss-replays.md), 24 futures per case, regular wins went from 990/1,512 to 1,020/1,512 (+2.0 ±2.9 percentage points across the 63 deals). On #188 the revised stock pilot went from 0/24 to 18/24. On #236 it went from 0/24 to 12/24. These use the historical benchmark’s offsets from the start of Runner play. The 17/24 above was a different experiment with a single forced action and the probe’s own offset stream.

### Second fresh set

On `roof-gardens`, 30 deals per Runner/Corp pairing at each tier, we compared stock play at `180a1a8`, stock play with the memory fix and the same search settings on top of the fix. Each stock pilot plays both preps normally. Both revised arms share the same prep and equipment. One prep death per tier counts in the total.

| Tier | Old stock | Memory fix | Fix and search | Search gained / lost vs fix | Search change, paired 95% interval |
| --- | ---: | ---: | ---: | ---: | ---: |
| I | 302/360 | 304/360 (84.4%) | 319/360 (88.6%) | 22 / 7 | +4.2 [1.3, 7.1] points |
| IV | 169/360 | 168/360 (46.7%) | 169/360 (46.9%) | 30 / 29 | +0.3 [−3.9, 4.5] points |

The small overall change from correcting the memory model is inconclusive (+0.6 ±1.3 points at I, −0.3 ±1.2 at IV). The fix removes a concrete impossible assumption. Search has different effects on the two fresh sets, especially at IV. Search stays offline. No deck, difficulty, starting resource, card cost or AI delay changed.

Reproduce the revised pair with `node --experimental-strip-types heist/searchBench.ts --prefix roof-gardens --count 360` and summarize its output. For the old stock column use the same command at `180a1a8` and compare the `base` fields. Reuse the frozen finale JSONL with `heist/replayBench.ts --replay 24` on both revisions. We had inspected `glass-elevator` and the historical losses before choosing the memory fix. The second fresh set was reserved for checking it.

On the two sparring suites at Architect, 48 games per matchup with the same decks and Corp, the Faction Runner stayed at 279/576 with no flips. Advanced stayed at 319/576, with two wins gained and two lost. To repeat, set `BASELINE` to the old checkout’s `game/ai.ts` and run the command for each set.

```sh
for set in faction advanced; do
  SPARRING=hard SPARRING_SET="$set" LEVEL=hard MODES="bb bn" OUTCOMES=1 \
    BASELINE="$old/game/ai.ts" node --experimental-strip-types policyEval.ts 48 mu-route
done
```
