# Planning against unrezzed ice

Hard Skirmish supplies Architect with both registered lists. The Runner sees neither the assignment of cards to hidden positions nor either deck's order. The planner executes one legal offer and starts over at the next menu. The examples below come from paired games or live rules tests.

## How to add another goal

1. Describe the costs, restrictions and effects of each card at the source. For example, `breachDrain` defines a limit, income per credit denied, and tags. The live prompt and the projected attack both use the same valuation. No pairing of an event and a server is stored in the pressure search.
2. Represent deterministic changes as [moves on a small resource state](../ai/search.ts). Require a real first offer, spend a physical source once and reject negative budgets. Score a reached state by what the player can achieve there. The search can discover intermediate income, draws and installs.
3. For uncertainty, give `contingencies` mutually exclusive observations and their probabilities. For each observation, evaluate the legal continuations, averaging over facts **still hidden** before selecting the best. Sum those branch values and price the remaining probability mass at the fallback. In a rez forecast the first revealed print changes the odds for the second layer. Its actual title remains hidden. An opponent choice needs a separate model. A player who can decline to rez isn't a random draw.
4. Return one action and the alternatives that explain it. On resolution the actual legal menu and observation supersede the forecast. Inspect `contingent` in Skirmish traces to see when the forecast changes with the observation.

This is a bounded search with explicit goals and card semantics. It cannot infer an effect missing from the model. It does not enumerate full game states or read either player's private cards to evaluate a hypothetical outcome.

## Choosing between setup and an attack

* [Income search](../ai/runner/economySearch.ts) compares known ways to rebuild the bank with drawing into cheaper income that can in turn fund a larger payout. It searches a different continuation for each observed title and includes the cost of missing. For a small bank with two to four clicks left, it considers up to six unconditional income titles and 64 budget states per branch. Only the first unknown draw is priced as spendable. The [both-seat draw search](../ai/dig.ts) also exposes alternatives, including combinations requiring more than one draw, for objectives such as scoring and steals.
* [Possible guards](../ai/runner/ice.ts) subtract public copies and remembered titles in HQ, R&D and specific ice positions. A disclosed guard is priced individually. An anonymous layer uses the remaining copy counts. This is an estimate. Corp installation choices can favor certain ice on particular servers.
* [Breaker preparation](../ai/runner/rigHorizon.ts) compares offered installs, income, draws and filtered searches. For each plausible guard, it prices installation, breaking and the server's steal fee, discounts deep servers, and checks whether the rig or a held tool already covers the gap. For the rest of this turn and up to two more, it allocates clicks between drawing, earning credits, installing and running. It averages the best useful draw using [sampling without replacement](../ai/drawOdds.ts). This forecast measures coverage of individual layers. Opening one layer may still leave a server unreachable. A discovered, concrete scoring line takes precedence.
* [Rez pressure](../ai/runner/rezPressure.ts) compares a basic probe followed by an eligible basic or event run on another server. It samples the two guards jointly, respecting copy limits. A pair matters if the Corp could stop either run but could not afford both. One branch values getting in for free, the other prices the follow-up with fewer Runner clicks and a smaller Corp bank. The choice of follow-up can differ for each observed rez. On a plausible opening it can search up to 12 intermediate setup states. The worse branch gets more weight. A credit transfer uses the remaining bank and competes with access. For example, getting past the defense after a rez can also leave too little money to steal.
* [Run valuation](../ai/runner/runs.ts) discounts one-shot events against affordable, unanswerable guards. A cheap, payable R&D breach gains urgency before the mandatory draw. An extra access can get past a remembered miss. HQ samples cards randomly, while R&D has an ordered prefix. Income and setup timing also changed. A sufficient grip makes funding more valuable, and a bonus install can be declined when it would displace working programs.

The long horizon assumes ordinary clicks, basic income and up to three more Corp credits per intervening turn. A compulsory first action consumes one of the future setup clicks. Extra basic draws are capped at four. The forecast does not simulate intervening Corp actions. Conditional probes require one unrezzed guard on each route, a single layer on the probe and uncomplicated stopping subroutines. This bounds the search and avoids treating damage, lost programs or lost clicks as a free setup action. Card text, rez discounts, access replacements and alternative payments are only as accurate as the effects represented in the model.

For additional cards created at setup, define `startingRig` in the identity's [hints](../engine/cardHints.ts). The pilot [records](../ai/memory.ts) the observed opening choices and adds those copies to its [working inventory](../ai/remaining.ts). This counts extra copies even after a move to the heap. Registered copies of the same title remain eligible draws. The registered list itself is unchanged. A pilot that missed the setup observation can still decline to forecast if it cannot reconcile the inventory.

## Decisions and counterexamples

* In a [non-run test](../tests/ai/economySearch.test.ts), the bank is three credits below the cost of a held income event with only three clicks left. Either of two cheap payouts would let the Runner use it this turn. The Runner digs at two outs in ten, but banks at one in nine or when it is only two credits short. Reversing the stack changes nothing.
* In a [live two-run test](../tests/ai/rezPressure.test.ts), seven credits can rez either of two four-credit guards. Three clicks support a probe followed by a double event. After a rez on R&D, Diversion of Funds takes the remaining three credits from HQ. When the Corp declines, the Runner preserves the event. With The Maker's Eye the planner reverses the approach. Neither card is named by the planner.
* On turn one of `horizon-branch-reboot-precon-21-reboot-precon-53-2`, Whizzard probed R&D. The Corp spent four of five credits to stop the run with Rototurret. Whizzard used Dirty Laundry on HQ and stole TGTBT behind an unaffordable Enigma. The Runner won 7–3 on turn 15. On `horizon-branch-reboot-precon-17-reboot-precon-4-2`, Kit achieved the same opening against a completely different pair of guards and stole Project Vitruvius. The Corp won that game.
* On turn 18 of `horizon-branch-reboot-precon-18-reboot-precon-5-3`, Kate had three credits and four clicks. The income search found different paths for Lucky Find (two copies left in nine cards) and Sure Gamble (one in nine). The draw was Lucky Find. Replanning played it immediately, reached 12 credits and used the extra click on R&D. The Runner stole Corporate War but lost 4–8.
* In the initial evaluation, on turn two of `horizon-held-reboot-precon-21-reboot-precon-12-0`, Noise had no money. The Corp spent all three credits to rez Guard on R&D. Noise then stole TGTBT from HQ because the Corp could no longer afford Wraparound. The Corp still won 7–6. On `horizon-held-reboot-precon-20-reboot-precon-7-0`, Pop-up Window **increased** the Corp's bank. Exile stole Clone Retirement on the first run, returned to the refreshed R&D top instead of HQ, and won 7–6.
* On turn four of `ice-confirm-v1-4dbccab1e7244a206348`, Edward Kim faced five unrezzed guards against AgInfusion. With one click left, the planner estimated a 62.7% chance of drawing Corroder, Black Orchestra or MKUltra within five draws. I've Had Worse found Black Orchestra, installed next turn. On turn 15 it broke Thimblerig for the winning HQ steal, SSL Endorsement. Without the forecasts, Kim installed DDoS on turn four, installed Black Orchestra a turn later and lost 0–8. Decisions diverged throughout the remaining game.
* On turn 15 of `ice-confirm-v1-fe2f3f6a029bbd0edbb3`, Adam and The World Is Yours were tied at five points. Adam could afford an answer to the known layers on R&D and an unknown one on HQ. The estimated chance of drawing Faust or Overmind in five cards by the next turn was 42.7%. The very first draw found Overmind. Adam installed it, broke Quandary and stole Explode-a-palooza for a 7–5 win. Without the forecasts Adam first took two credits. That Runner installed the same card with no clicks left to run and eventually lost 5–8.
* On the [previous 104 published Adam deals](runner-reevaluation.md), wins fell from 52 to 44. Skipping an install was the first changed decision in 10 of the 14 new losses. Removing the setup penalty alone restored six net wins on those deals. On `reboot-chase-final-reboot-precon-20-reboot-precon-14-5`, delaying Datasucker to turn three preceded 12 Archives attempts, 31 unused credits and a 1–8 loss. Exempting useful run tools from the reserve when a compulsory run is active restored an 8–5 win. Together with the multiaccess change this lost two net wins on 78 other development deals. The replay explains a failure mode but does not establish that the fix helps Adam everywhere.
* On `reboot-chase-dev-reboot-precon-18-reboot-precon-6-0`, Hayley's second install evicted both Corroder and Sharpshooter and a charged Cache. A later install reversed part of the purchase. The revised bonus-install choice kept the programs. That isolated change turned a 5–7 loss into a 7–5 win.

## Paired results

The rules engine and opposing Hard Corp are fixed at `53a0856f4`. The earlier Runner uses that revision too. The updated Runner includes the economy, access and card-choice changes. The third Runner omits the new forecasts after effect search, keeping the revised single-run valuations and metadata. All three play the same seeds. One initial NRDB game required the same Corp fix in all three arms, described below.

The first aggressive setup prototype put down breakers earlier and lost seven net wins on 290 development deals. A second lost twelve. The selected development candidate gained nineteen. These deals were used repeatedly for tuning and are excluded from evaluation.

### Initial evaluation

The initial candidate chose a single follow-up in advance, had no event-income search and gave larger bonuses to central attacks. It lost 16 net wins on 2,320 Reboot deals (919 to 903) and 17 on 960 NRDB deals (414 to 397). The NRDB Runner stole 339 remote agendas, down from 436. Flatlines rose from 127 to 169. With the two forecasts disabled the same prototype won 904 and 398. Most of the regression therefore persisted without the lookahead. This prompted a smaller bonus that yields to unchecked remotes and plausible lethal retaliation, and a grip check before banking.

### New shuffles and new lists

The new branching policy was frozen before these shuffles and NRDB lists were used. During confirmation, telemetry from the initial set revealed an inventory error specific to generated setup cards. We corrected it and replayed the affected Adam rows in both updated arms, retaining the original rows to measure the correction separately. Only Adam has this metadata. We also rejected an experimental reserve waiver after testing it on Adam. A further 172 new Adam shuffles test that decision. The table shows the policy with the normal reserve. Its Adam rows and one NRDB Ken deck with the same compulsory-run resource were replayed in both updated arms. Those decisions mean the main panel is **partly used for model selection**. Remaining rows use the frozen snapshots unchanged. Differences and [paired 95% intervals](nrdbHoldout.py) are in percentage points. Subsets overlap and intervals are descriptive. They do not account for multiple comparisons or measure tournament performance.

| Sample | Deals | Earlier wins | Updated wins | Gained / lost | Change in pp (95% interval) |
|---|---:|---:|---:|---:|---:|
| Reboot, all | 1,160 | 443 (38.2%) | 465 (40.1%) | 200 / 178 | +1.90 (-1.39 to +5.19) |
| Reboot, excluding Kit | 1,100 | 425 (38.6%) | 444 (40.4%) | 191 / 172 | +1.73 (-1.67 to +5.13) |
| Published community decks | 624 | 234 (37.5%) | 244 (39.1%) | 108 / 98 | +1.60 (-2.92 to +6.12) |
| Published, excluding Kit | 572 | 217 (37.9%) | 224 (39.2%) | 100 / 93 | +1.22 (-3.55 to +6.00) |
| Published Kit | 52 | 17 (32.7%) | 20 (38.5%) | 8 / 5 | +5.77 (-8.47 to +20.15) |
| Published Adam | 52 | 20 (38.5%) | 23 (44.2%) | 9 / 6 | +5.77 (-9.38 to +20.92) |
| At least one retired preset | 216 | 72 (33.3%) | 76 (35.2%) | 33 / 29 | +1.85 (-5.37 to +9.09) |
| Custom decks | 320 | 137 (42.8%) | 145 (45.3%) | 59 / 51 | +2.50 (-3.95 to +8.95) |
| Custom Adam | 32 | 16 (50.0%) | 15 (46.9%) | 4 / 5 | -3.12 (-22.66 to +16.47) |
| NRDB, no Kit | 640 | 256 (40.0%) | 251 (39.2%) | 85 / 90 | -0.78 (-4.85 to +3.29) |
| NRDB Adam | 80 | 30 (37.5%) | 35 (43.8%) | 12 / 7 | +6.25 (-4.72 to +17.43) |

### With only the three forecasts disabled

| Sample | Deals | Forecasts off wins | Updated wins | Gained / lost | Change in pp (95% interval) |
|---|---:|---:|---:|---:|---:|
| Reboot, all | 1,160 | 479 (41.3%) | 465 (40.1%) | 75 / 89 | -1.21 (-3.40 to +0.97) |
| Reboot, excluding Kit | 1,100 | 456 (41.5%) | 444 (40.4%) | 74 / 86 | -1.09 (-3.37 to +1.17) |
| Published Adam | 52 | 24 (46.2%) | 23 (44.2%) | 1 / 2 | -1.92 (-11.40 to +6.86) |
| NRDB, no Kit | 640 | 245 (38.3%) | 251 (39.2%) | 41 / 35 | +0.94 (-1.77 to +3.67) |
| NRDB Adam | 80 | 35 (43.8%) | 35 (43.8%) | 3 / 3 | +0.00 (-7.33 to +7.33) |

The Reboot Runner chose 6,329 breaker preparation actions in 950 games, 54 probes in 49 games and one income dig. The historical Runner chose 3,653 preparation actions in 507 games, 51 probes in 45 games and no income digs. A forecast can propose the same first action as the ordinary policy.

Replaying every Reboot game with a pressure annotation found 45 of 54 probes drew out a paid rez. Of 17 successful probes, five stole an agenda there. In 12 cases the projected second target was reached later that turn, with three steals. These observations can overlap. Many probes produced something different from the forecast.

Across 640 historical deals the Runner stole more agendas from R&D (645 to 682) and fewer from remotes (304 to 285). Flatlines rose from 106 to 110. Shaper toolbox decks lost the most ground. They won 30 games with the earlier pilot, 20 with the forecasts off and 19 with them on. Their HQ steals fell from 45 to 25 despite a similar number of HQ attempts (196 to 198).

### Runner and Corp strata in Unlimited

| Sample | Deals | Earlier wins | Updated wins | Gained / lost | Change in pp (95% interval) |
|---|---:|---:|---:|---:|---:|
| adam | 80 | 30 (37.5%) | 35 (43.8%) | 12 / 7 | +6.25 (-4.72 to +17.43) |
| fixed-strength | 80 | 25 (31.2%) | 28 (35.0%) | 12 / 9 | +3.75 (-7.84 to +15.40) |
| heap-breakers | 80 | 36 (45.0%) | 40 (50.0%) | 12 / 8 | +5.00 (-6.29 to +16.42) |
| hq-multiaccess | 80 | 42 (52.5%) | 40 (50.0%) | 9 / 11 | -2.50 (-13.93 to +8.87) |
| shaper-toolbox | 80 | 30 (37.5%) | 19 (23.8%) | 4 / 15 | -13.75 (-24.72 to -3.37) |
| siphon-recursion | 80 | 39 (48.8%) | 34 (42.5%) | 8 / 13 | -6.25 (-17.87 to +5.25) |
| stealth | 80 | 27 (33.8%) | 22 (27.5%) | 12 / 17 | -6.25 (-19.52 to +7.14) |
| virus-recursion | 80 | 27 (33.8%) | 33 (41.2%) | 16 / 10 | +7.50 (-5.19 to +20.13) |

| Sample | Deals | Earlier wins | Updated wins | Gained / lost | Change in pp (95% interval) |
|---|---:|---:|---:|---:|---:|
| advanceable-ice | 80 | 41 (51.2%) | 37 (46.2%) | 10 / 14 | -5.00 (-17.29 to +7.28) |
| asset-spam | 80 | 36 (45.0%) | 33 (41.2%) | 8 / 11 | -3.75 (-14.95 to +7.33) |
| big-ice-oversight | 80 | 39 (48.8%) | 43 (53.8%) | 12 / 8 | +5.00 (-6.29 to +16.42) |
| fast-advance | 80 | 28 (35.0%) | 27 (33.8%) | 12 / 13 | -1.25 (-13.80 to +11.30) |
| glacier | 80 | 31 (38.8%) | 28 (35.0%) | 8 / 11 | -3.75 (-14.95 to +7.33) |
| net-damage-ambush | 80 | 30 (37.5%) | 23 (28.8%) | 6 / 13 | -8.75 (-19.88 to +2.07) |
| nisei-remote | 80 | 29 (36.2%) | 32 (40.0%) | 14 / 11 | +3.75 (-8.78 to +16.27) |
| tag-and-bag | 80 | 22 (27.5%) | 28 (35.0%) | 15 / 9 | +7.50 (-4.71 to +19.73) |

### Sensitivity to reserve selection

Excluding all the reserve-sensitive lists leaves the first two rows. Substituting the separate Adam shuffles for the Adam rows gives the next two. The Ken list with the compulsory-run card stays excluded. This avoids reusing the Adam shuffles that informed the reserve choice.

| Sample | Deals | Earlier wins | Updated wins | Gained / lost | Change in pp (95% interval) |
|---|---:|---:|---:|---:|---:|
| Reboot, reserve unaffected | 1,068 | 402 (37.6%) | 421 (39.4%) | 185 / 166 | +1.78 (-1.66 to +5.22) |
| NRDB, reserve unaffected | 559 | 225 (40.3%) | 215 (38.5%) | 73 / 83 | -1.79 (-6.19 to +2.61) |
| Reboot with fresh Adam | 1,160 | 452 (39.0%) | 460 (39.7%) | 188 / 180 | +0.69 (-2.56 to +3.94) |
| NRDB with fresh Adam | 639 | 257 (40.2%) | 252 (39.4%) | 82 / 87 | -0.78 (-4.79 to +3.22) |

The fresh-shuffle comparison gives no clear overall improvement in either format. Excluding Kit from Reboot with fresh Adam gives 434 to 439 wins in 1,100 games. Among the 559 historical deals unaffected by reserve selection, the fraction with a breaker installed by turn four rose from 31.0% to 38.6%. Earlier preparation translated inconsistently into wins.

### Opening inventory and compulsory runs

The initial 120 NRDB Adam games had **zero** coverage forecasts. Generated directives were subtracted as registered copies. The size check correctly rejected the resulting inconsistent stack estimate. This suppressed all searches requiring verified counts, including the previous draw planner. It predates the setup pricing change. Ignoring directives wholesale would be wrong too. Forty-two of the 80 fresh NRDB Adam lists have registered directive copies.

The updated Runner chose breaker preparation in 78 of 92 Reboot Adam games and 63 of 80 historical Adam games. With verified counts, waiving the reserve for tools that support a compulsory run won 67 of the 172 Adam games. Keeping the reserve won 79, gaining 23 and losing 11. The waiver brought forward the first breaker by a turn but reduced average final credits from 8.20 to 6.15 and successful runs per game from 14.40 to 13.88. We dropped the waiver. The compulsory action still reduces the number of future clicks available for setup.

We prefixed the same 172 seeds with `adam-check-` and reran all three Runner policies. The old Runner won 82, the new one with the reserve won 76 and the new one with the experimental waiver won 74. The reserve's advantage over the waiver was +1.16 points (−4.89 to +7.29). Relative to the earlier pilot the updated Runner lost six net wins (−3.49 points, −10.03 to +2.88).

| Fresh Adam sample | Earlier Runner | Waiver | Normal reserve |
|---|---:|---:|---:|
| Community Adam vs 15 Corps (60 deals) | 33 | 27 | 23 |
| Custom Adam (32 deals) | 17 | 13 | 16 |
| Historical Adam (80 deals) | 32 | 34 | 37 |

In the community deck's fresh check, 11 previous wins became losses and only one previous loss became a win. All 11 were lost on points. In seven, the first different decision skipped a preparatory draw. In four, it favored an R&D attack. Across the 60 deals Adam stole 10 fewer remote agendas. He accessed 379 R&D cards instead of 330 but saw fewer agendas there (75 instead of 81). Restoring the earlier draw policy alone recovered four net wins, restoring the earlier run valuation recovered five, and disabling just the three forecasts recovered three. These exploratory effects share some of the same deals and cannot be added. The inventory fix restores a missing capability. Its contribution to win rate remains uncertain.

## Reproducing Reboot

Set `B` to the absolute path of `game/ai.ts` at `53a0856f4`, `R` to this revision's pilot and `N` to a copy omitting the block that applies `rezPressure`, `rigHorizon` and `economySearch` in `ai/policy.ts`. Run in the earlier checkout's game directory, substituting each Runner in turn.

```sh
CORP_PILOT="$B" RUNNER_PILOT="$R" REBOOT=1 ./with-bun bun bench/historicalSkirmish.ts 4 horizon-branch
CORP_PILOT="$B" RUNNER_PILOT="$R" REBOOT=1 DECKS=bench/rebootExpansion.json ./with-bun bun bench/historicalSkirmish.ts 4 horizon-branch
```

The initial run used eight rounds under `horizon-held` with the prototype pilot. Both runs use fresh shuffles of familiar lists. The first panel crosses 15 Corps and 14 Runners, including four retired Trace Seven decks. The published subset contains the 13 community Corps and 12 community Runners. The second panel crosses eight custom Corps with ten custom Runners. To inspect a plan set `TRACE` to its full seed and use the updated trace logger in `bench/skirmish.ts`.

## Held-out NetrunnerDB panel

The initial panel has 960 legal Unlimited games, 69 Corp identities and 57 Runner identities. Neither panel includes Kit. The initial set uses 120 lists in each of eight strata per side and 15 deals per pair of strata. Publications are at most one calendar year apart. Decks have at most 55 cards, including at least eight Corp ice or three Runner icebreakers. Each selected deck plays once. The published lists and tags are proxies for archetypes. Equal representation of the strata is artificial.

The earlier [public deck tour](../AI.md) had already smoke-tested the eligible archive. These lists were held out of planner tuning and paired evaluation. The initial panel excludes 31,010 prior registrations and 174 local decks. The filter rejects overlap of at least 80% of the mean deck size with *any* excluded or selected deck, counting copies independent of identity and normalizing patched titles. The confirmation panel also excludes the entire first panel and its near copies. It uses 640 new deals, 10 per pair of strata and 80 per stratum, spanning 68 Corp and 54 Runner identities.

Prepare the public index and the [prior panels](../AI.md#independent-damage-and-comparison-decks) from the same 76,439-publication download. Run the following in the updated checkout's game directory.

```sh
python3 -B bench/nrdbIce.py /tmp/tour/pool /tmp/effects /tmp/pressure /tmp/repeat > /tmp/ice.jsonl
python3 -B bench/nrdbIce.py /tmp/tour/pool /tmp/effects /tmp/pressure /tmp/repeat /tmp/ice.jsonl > /tmp/confirmation.jsonl
shasum -a 256 /tmp/ice.jsonl /tmp/confirmation.jsonl
```

| Panel | SHA-256 |
|---|---|
| Initial | `f3cabeb7686616119047de77c84d697dbedb0eb8148461882d33d96851cda2c3` |
| Confirmation | `e7c8c1782bed9f81123c87a7af2005995c7860e93606fd040180623248cd768a` |

In the initial panel only, the fixed Corp crashed on `ice-panel-v1-71c4695411ad0866d73e` when Tennin could advance an unidentified facedown Runner card. All three arms used the same one-line guard in [the historical Corp picker](../ai/corp/historical.ts) on that deal.

Run the confirmation in the baseline checkout's game directory with the paths defined above.

```sh
play_confirmation() {
  CORP_PILOT="$B" RUNNER_PILOT="$1" ./with-bun bun --smol bench/nrdbTour.ts play /tmp/confirmation.jsonl
}
play_confirmation "$B" > /tmp/confirmation-b.jsonl
play_confirmation "$R" > /tmp/confirmation-r.jsonl
play_confirmation "$N" > /tmp/confirmation-n.jsonl
```

Join by seed. A gain is a new Runner win on an earlier loss. A loss is a new Corp win on an earlier Runner win. Use `paired_interval` in `nrdbHoldout.py`. Each decision comes from one call to `decide`. Count `coverage` and `pressure` annotations on the selected pick. Count `contingent` without `pressure` or `dig` as income search. A plan does not guarantee access or a steal.
