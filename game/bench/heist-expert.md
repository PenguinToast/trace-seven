# Expert pilot experiments

The question is how many of the regular pilot’s losses a stronger player could avoid. Play from either seat’s observations, compare against a fixed opponent on the same deals, and distinguish a better prediction from a better decision. Every result below is bot play. Estimating an expert human clear rate still needs human games.

**Bottom line.** Against the same regular Corp, searching Runner clears increased from 85.4% to 88.8% on I and 45.4% to 53.8% on IV. Switching only the Corp lowered regular Runner clears to 76.2% and 30.0%. Keep search offline for balance work.

The [follow-up on candidate plans](heist-proposals.md) tests learned proposals, deeper search, and the previous Esâ loss on a larger sample of plausible worlds.

## What runs

The pilot lives entirely in the offline benchmark. Skirmish opponents, hints, in-game Heist difficulty, decklists, starting credits, and turn rules stay the same. Each controller is created for one seat in one match. Its call signature accepts that seat’s view and memory. The Runner also gets the earned plan, ice specialty and scouted central guards. The harness owns the real match and deal seed.

At the first action window of each turn, the regular pilot proposes a move. The challenger compares up to five options on six independently sampled positions. Within one position every candidate sees identical initial cards and randomness. The engine resolves prompts through the other seat’s reply, ending at the next own action window. Terminal wins score 1 and losses 0. The alternative must improve predicted win probability by more than 4.5 points on average and beat the baseline in at least 60% of valid samples. At least 75% must resolve for all candidates. Incomplete comparisons and unsupported positions use the regular action.

- The Runner can fund a run, install a matching breaker or mark blocking ice, keep trash money and choose the intended server on the run event prompt. A direct run needs no extra script. The Corp can prepare a score, defend a remote or a weak central, or build credits. Plans end on turn changes and can yield to a score, tag removal, a changed target or an unavailable step. Encounter, damage and optional access prompts still use the shared policies.
- When drawing hypothetical cards, both seats shuffle the unseen portion of their own deck. An opponent hypothesis must be consistent with publicly visible cards and total inventory. Runner deck hypotheses for the Corp come from the public identity, starting rig, possible signatures, loot and preset sideboards. Custom lists and complex hosting can cause fallback. The real opponent’s list, hand, seed, private reports and draw order never enter search.
- The Runner tracks new installs and changes in advancement, defense, score and HQ size across turns. A public card handle ties an observation to a physical card. Its characters never enter the model. The sampler conditions ice on earned reports and constrains scouted guards only while their original handles remain present. It samples plausible agenda locations in HQ and remotes. It cannot recover every private secret or infer a human’s bluff frequency. Corp search has its own position value and modeled opposing deck. The agenda predictors are Runner-only.
- Reconstructed boards restore the current score, including the negative point for Nightmare Archive, as well as common hosted programs, physical system cards and flags. Scoring and action parity checks reject unsupported samples. Remaining approximations include opponent memory, previous start-of-turn effects, private campus choice and the frequency of arbitrary custom sideboards.

## Between jobs

The first route samples unknown opponents independently of the real deal. Only the intro flag and public Audit and response timetable survive from the attempt counter. Legal route options include each available first site. After the first job, the planner can change its destination and pin with the faction and reports it actually obtained. The last decision compares the normal adaptive kit with pressure, denial, protection, faction cards and a second breaker. Duplicates are removed. It never selects a faction. The real raids use normal match pilots and the actual debrief. Flatlines count as losses.

Each comparison uses common fictional seeds and the public scenario generator. Guessed deals must agree with plan and ice reports, known guards including empty lanes, and previously seen ice. If matching deals run out, retain the default. Finish the hypothetical prep jobs, follow the regular adaptive policy for later choices, then play to the fourth Runner turn or game end. The planner changes choices only with support on at least half the deals and a 5.5-point mean edge. Every decision is revisited after the next real job. These are approximate forecasts and only cover a shortlist of legal kits.

## Training and validation

Synthetic self-play using the regular hard pilots produced 10,750 games on 3,600 seed groups (`signal-yard`). Each group contains Security I and IV finales when reached, plus both sparring families on alternating groups. One quarter of heist groups varied route and sideboard. A SHA-256 hash of the group puts every frame and related match in the same training, validation or test split. Only the eventual winner and true agenda-presence labels use engine truth. Models take ordinary seat observations. CPU PyTorch fits four one-hidden-layer ReLU networks and chooses epochs on validation loss. TypeScript inference reads the rounded weights with no Python or GPU dependency.

| Prediction | Training rows | Validation rows | Test rows | Test Brier | Comparison |
| --- | ---: | ---: | ---: | ---: | ---: |
| Runner eventual win | 90,653 | 10,593 | 12,009 | .1833 | .2502 constant |
| Corp eventual win | 94,286 | 11,018 | 12,514 | .1799 | .2498 constant |
| Agenda among hidden remote cards | 59,406 | 7,018 | 7,705 | .0437 | .1062 previous estimator |
| Any agenda in nonempty HQ | 88,249 | 10,291 | 11,676 | .1995 | .2370 constant |

The split contained 8,606 training games, 998 validation games and 1,146 test games. Brier is the mean squared error of predicted probability. Lower is better. A frame is a start-of-turn observation, and multiple frames of the same deal are correlated. The win heads estimate how the training policies finish these positions. A probability shift in search is a forecast. The following comparisons measure actual completed games.

## Comparison design

Baseline is the existing hard pilot, with the established route and adaptive equipment. A deal is one entire heist, including a prep loss. Fixed-route arms share both preps. Metagame arms may diverge immediately. Corp-only and Runner-only comparisons isolate the seat that changed. When both change a near-zero difference can mask gains on both sides. Sparring includes every Runner/Corp pairing in each deck family. Totals use the same original deals across arms. Paired 95% intervals use the standard error of the difference in each deal’s binary outcome. These are descriptive comparisons with no correction for trying multiple variants.

- `legacy` uses the [earlier one-action search](heist-search.md) with its original six-by-four conservative settings.
- `heuristic` uses the new horizon and sampling budget with a handcrafted score. `value` substitutes the learned position estimate. `belief` adds HQ, remote and scout conditioning. `plans` also changes the shortlist to include contingent plans.
- `corp` changes only the Corp seat and `both` uses independently searching pilots at Headquarters. Both still use their ordinary opponent policy inside branches.
- `meta` changes only between-job decisions. `combined` uses those decisions plus the searching Runner against the ordinary Corp.
- `reads` replaces the remote estimate inside the regular Runner’s decision policy without doing any rollouts. The main search arms leave the regular policy’s baseline ordering untouched.

## Fresh heist outcomes

The main evaluation used `interchange-eval`, 240 deals at each tier, 20 per Runner/Corp pairing. Arms start from the same map and seed. A route or kit change can change the subsequent deal. These are repeat-attempt maps with a randomly selected signature. Introductory Warehouse and the permanent unlock path are outside this benchmark. All entries count Runner clears. A negative change for the Corp-only arm indicates stronger Corp play. The earlier search uses its original decision thresholds and the shared position reconstruction, including the Nightmare Archive correction.

| Arm | I wins / 240 | I change, pp [95%] | IV wins / 240 | IV change, pp [95%] |
| --- | ---: | ---: | ---: | ---: |
| `stock` | 205 (85.4%) | — | 109 (45.4%) | — |
| `legacy` | 205 (85.4%) | +0.0 [−3.7, +3.7] | 111 (46.2%) | +0.8 [−4.2, +5.9] |
| `heuristic` | 207 (86.2%) | +0.8 [−3.2, +4.8] | 119 (49.6%) | +4.2 [−1.4, +9.7] |
| `value` | 209 (87.1%) | +1.7 [−2.5, +5.8] | 124 (51.7%) | +6.2 [+0.0, +12.5] |
| `belief` | 206 (85.8%) | +0.4 [−3.5, +4.3] | 130 (54.2%) | +8.8 [+2.8, +14.7] |
| `plans` | 213 (88.8%) | +3.3 [+0.1, +6.6] | 129 (53.8%) | +8.3 [+2.1, +14.6] |
| `corp` | 183 (76.2%) | −9.2 [−14.2, −4.1] | 72 (30.0%) | −15.4 [−22.0, −8.8] |
| `both` | 194 (80.8%) | −4.6 [−9.7, +0.5] | 106 (44.2%) | −1.2 [−8.1, +5.6] |
| `meta` | 202 (84.2%) | −1.2 [−5.8, +3.3] | 100 (41.7%) | −3.8 [−11.1, +3.6] |
| `combined` | 213 (88.8%) | +3.3 [−1.4, +8.1] | 129 (53.8%) | +8.3 [+1.0, +15.7] |

For each comparison below, gains and losses count the paired deals that flipped. The change is in percentage points with its paired 95% interval.

| Change | I gained / lost | I change | IV gained / lost | IV change |
| --- | ---: | ---: | ---: | ---: |
| Planning Runner vs regular | 12 / 4 | +3.3 [+0.1, +6.6] | 40 / 20 | +8.3 [+2.1, +14.6] |
| Planning Runner vs earlier search | 15 / 7 | +3.3 [−0.5, +7.1] | 41 / 23 | +7.5 [+1.0, +14.0] |
| Value model vs heuristic | 18 / 16 | +0.8 [−3.9, +5.6] | 31 / 26 | +2.1 [−4.1, +8.3] |
| Beliefs vs value alone | 14 / 17 | −1.2 [−5.8, +3.3] | 26 / 20 | +2.5 [−3.0, +8.0] |
| Adding multi-click plans | 16 / 9 | +2.9 [−1.2, +7.0] | 20 / 21 | −0.4 [−5.7, +4.8] |
| Adding route and kit search to tactical search | 13 / 13 | +0.0 [−4.2, +4.2] | 40 / 40 | +0.0 [−7.3, +7.3] |
| Corp search vs regular | 9 / 31 | −9.2 [−14.2, −4.1] | 17 / 54 | −15.4 [−22.0, −8.8] |

The three Runner identities have 80 paired deals each. These slices are descriptive. Esâ has the weakest showing at I. At IV the gain comes from Zahya and Padma, while Esâ gains four and loses six deals.

| Runner | I stock | I plans | IV stock | IV plans |
| --- | ---: | ---: | ---: | ---: |
| Zahya | 73 | 74 | 40 | 53 |
| Esâ | 61 | 66 | 36 | 34 |
| Padma | 71 | 73 | 33 | 42 |

### Work and coverage

- At I, the Runner searched 1,964/2,003 first-action windows, changed 266 opening choices and continued a plan for 163 later actions. Median/p95 was 97/244 ms per searched window.
- At I, the Corp searched 2,206/2,243 first-action windows, changed 491 opening choices and continued a plan for 232 later actions. Median/p95 was 102/268 ms per searched window.
- At I, between-job search changed 63/240 first jobs, 44/238 second-job decisions, 67/237 final kits. Regular prep had 4 flatlines and strategic prep had 3.
- At IV, the Runner searched 2,066/2,129 first-action windows, changed 490 opening choices and continued a plan for 368 later actions. Median/p95 was 119/296 ms per searched window.
- At IV, the Corp searched 2,377/2,396 first-action windows, changed 478 opening choices and continued a plan for 168 later actions. Median/p95 was 112/305 ms per searched window.
- At IV, between-job search changed 102/240 first jobs, 74/239 second-job decisions, 153/238 final kits. Regular prep had 4 flatlines and strategic prep had 2.

Latency includes contention with other concurrent benchmark workers on the same machine. All active game modes still use the existing fast policies. The per-turn simulation budget is deterministic. Terminal or incomplete rollouts can change the actual cost.

### Interpreting the results

Use `plans` against the regular Corp to measure Runner progress. Changing both sides at once conceals much of the improvement, especially the strong Corp result. Keep the regular route and kit for this comparison. Between-job search changed outcomes frequently and delivered zero extra wins on top of the planning Runner at either tier. The learned heads and multi-click proposals together improve the new Runner, but the individual changes have wide intervals. This does not yet support a 95% base-clear estimate or a human ceiling.

One example worth studying is Esâ versus the Clinic network at IV, `interchange-eval/40`. The pilot valued opening on R&D at .346 against .235 for Clean Getaway. Five of six sampled boards favored R&D. On the actual board, the immediate run left two credits from an initial 13. Installing Marrow then left zero, pushing Running Hot back to turn three. Regular play opened Clean Getaway, reached Marrow and VRcation and played Running Hot on turn two. The planning pilot lost 4–8 and regular play won 8–5. For an isolated check, force one of those openings, give both sides the regular policies for every later decision and apply the replay bench’s future offsets (1–48) from that opening. Clean Getaway wins 9/48 and the direct R&D run wins 3/48. This is a selected diagnostic about one deal. A useful next target is valuing the credit and setup needed for the following turn’s extra-click sequence.

## Skirmish transfer

Each set had eight deals for each of its 12 deck pairings (`switchyard-spar`). Counts are Runner wins out of 96. Changes are versus regular play, measured in percentage points with paired 95% intervals.

| Changed seats | Faction wins | Change | Advanced wins | Change |
| --- | ---: | ---: | ---: | ---: |
| Neither | 46 | — | 50 | — |
| Runner | 49 | +3.1 [−10.0, +16.3] | 52 | +2.1 [−10.2, +14.4] |
| Corp | 35 | −11.5 [−23.7, +0.8] | 43 | −7.3 [−19.3, +4.8] |
| Both | 50 | +4.2 [−9.4, +17.8] | 51 | +1.0 [−12.7, +14.8] |

The searching Corp gained more wins than the searching Runner in these small sets. The intervals still include zero. In the single-seat arms, Runner coverage was 1,433/1,455 first-action windows in faction and 1,348/1,365 in advanced. Corp coverage was 1,456/1,488 and 1,187/1,319 respectively. Optional paid windows, complex hosting and inconsistent boards can prevent a comparison.

## Can complete games teach loadout choice?

A separate experiment holds the established route and both prep results fixed. Each legal kit plays the same starting seed to the end against the regular Corp. This yielded 15,412 completed finales on 2,960 eligible deals (`tool-shed`). Deal groups were split into 2,360 training, 290 validation and 310 test examples. Per-kit ridge regression predicts the win difference versus the usual adaptive equipment from public faction, reports, Runner, signature, systems and resources. Fit on paired differences, choose regularization and a minimum override margin on validation, then test without retuning. The selected penalty was 40 with a two-point margin.

On the internal test split, the adaptive policy won 127/155 at I and 54/155 at IV. The fitted kit picker won 127 and 50 respectively. If we choose a kit after seeing every actual outcome, those counts become 151 and 113. That hindsight comparison includes luck in each opening hand, shuffle and subsequent play. It measures neither legal prediction quality nor human skill. The kit fit is an offline experiment and its weights can be regenerated separately.

An additional 600 independent `gear-verdict` heists per tier tested the frozen selector. Both arms used identical preps including five early deaths per tier. In I the learned selector won 495/600 versus 508/600 for the usual adaptive gear (−2.2 points, paired interval [−4.6, +0.3]). In IV it won 275/600 versus 277/600 (−0.3, [−3.3, +2.7]). The apparent +4.1-point validation gain failed to transfer. Use the adaptive kit as the default. The optional kit weights stay outside source control.

## Historical losses and chance

The 63 historical deals were originally selected because a previous pilot lost. With the same frozen prep history and starting kits the current regular pilot won 43, earlier search won 43 (five wins gained and five lost), and the new planning Runner won 52 (12 gained and three lost versus current regular play). These are useful regression cases. Their selection precludes interpreting 52/63 as a fresh clear rate.

Two examples were selected after comparing the original outcomes. They illustrate decisions whose apparent value depends on chance.

- On #9, Padma faced NBN with WAKE. From zero credits on turn eight the new pilot took a credit and played Overclock. The regular policy in that position wanted Archives. The longer plan ended in an 8–4 win on turn 11, while regular play lost the original game. Across 24 matched alternate futures, both pilots won 22.
- On #36, Zahya faced Jinteki with Chisel. With four credits on turn five regular play installed Mayfly, took a credit, then stole two points from Server 1. The new pilot took two basic credits instead. The regular pilot won the original deal 7–5 and the new pilot lost 4–8. In alternate futures they won 7 and 9 of 24 respectively.

The reruns preserve deck order, mulligan and first Corp turn. They perturb later random choices beginning at the first Runner action. They compare whole pilot trajectories. They cannot attribute the result to an individual click.

## Can the cheaper remote estimate stand alone?

On independent `signal-transfer` deals, swapping the learned read into the regular Runner with no engine search yielded the following. Each comparison used 600 fresh pairs. No interval excludes zero. The improved remote Brier score does not on its own justify replacing the live estimator.

| Mode | Regular Runner wins | New read wins | Difference in points, paired 95% interval |
| --- | ---: | ---: | ---: |
| Security I | 512 | 504 | −1.3 [−4.3, +1.6] |
| Security IV | 284 | 287 | +0.5 [−3.1, +4.1] |
| Faction sparring | 298 | 297 | −0.2 [−4.0, +3.7] |
| Advanced sparring | 289 | 277 | −2.0 [−5.5, +1.5] |

## Reproduction

Run from the game directory. The checked-in weights suffice for every evaluation. Prefixes and counts below describe the measurements. Smaller counts are useful for smoke checks. For parallel execution split a count into disjoint contiguous ranges with `--start` and give each output file to the report script. Save raw results outside the checkout. Add `--explain` to a small run to record each shortlisted action, intent, estimated value and number of samples where it beat the regular action. Choice zero always follows the normal pilot. This trace contains no sampled hands or deck orders.

```sh
work=$(mktemp -d)
node --experimental-strip-types heist/expertData.ts signal-yard 3600 > "$work/games"
python3 bench/train_expert.py "$work/games" "$work/refit.json"
node --experimental-strip-types heist/expertBench.ts --prefix interchange-eval --count 240 \
  --arms stock,legacy,heuristic,value,belief,plans,corp,both,meta,combined > "$work/paired"
python3 bench/expert_report.py "$work/paired"
python3 bench/expert_report.py --reference legacy "$work/paired"
node --experimental-strip-types heist/expertBench.ts --prefix switchyard-spar --count 96 \
  --modes faction,advanced --arms stock,plans,corp,both > "$work/sparring"
python3 bench/expert_report.py "$work/sparring"
node --experimental-strip-types heist/expertBench.ts --prefix signal-transfer --count 600 \
  --modes I,IV,faction,advanced --arms stock,reads > "$work/remote"
python3 bench/expert_report.py "$work/remote"
```

For the original [63 previously lost finales](heist-loss-replays.md), use the frozen case file from the historical collection revision. Recollecting with the current pilot would change which deals enter the sample.

```sh
node --experimental-strip-types heist/expertBench.ts --cases --arms stock,legacy,plans < "$work/cases.jsonl" > "$work/frozen"
python3 bench/expert_report.py "$work/frozen"
grep -E '"seed":"night-stairs/(9|36)"' "$work/cases.jsonl" > "$work/examples"
node --experimental-strip-types heist/replayBench.ts --replay 24 < "$work/examples"
node --experimental-strip-types heist/replayBench.ts --expert 24 < "$work/examples"
```

To repeat the learned kit experiment, use the separate kit training groups and fresh evaluation groups. The selector only changes final equipment and sideboard. `kitplans` also enables the planning Runner.

```sh
node --experimental-strip-types heist/kitData.ts tool-shed 1500 > "$work/kits"
python3 bench/train_kit.py "$work/kits" "$work/kit-model.json"
node --experimental-strip-types heist/expertBench.ts --prefix gear-verdict --count 600 \
  --arms stock,kit --kit-model "$work/kit-model.json" > "$work/kit-pairs"
python3 bench/expert_report.py "$work/kit-pairs"
```
