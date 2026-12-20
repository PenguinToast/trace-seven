# Can the Runner get there before the Corp scores?

Hard Skirmish compares attacks and setup using both registered lists and the deciding seat's observations. The [previous Runner](ice-horizon.md) could prepare for an exposed agenda, estimate whether a hidden card was an agenda and look for missing breakers. Two cards with the same chance of being an agenda can have very different deadlines.

## Pricing the deadline

* [Score windows](../ai/runner/scoreWindow.ts) estimate which individual agendas the Corp could score before the next Runner turn. The estimate deducts known cards in other zones, distinguishes open and hidden installs, and allows for assets and upgrades. It prices advancement, clicks, cash, start-of-turn payouts, local discounts, counters on scored agendas, repeat-click effects and one additional tool. An unknown operation must be among the cards in HQ or the mandatory draw. Multiple suitable copies contribute to the chance of at least one hit. A possible score from a central reserves a card and a click for the install.
* [Contest value](../ai/runner/contest.ts) credits an attack for next-turn points denied and gives extra weight to a game-ending score. It checks the steal fee, remaining grip, programs and clicks for each possible title. HQ can deny a fast score through random accesses. On R&D only the first card is due to be drawn by the Corp. A credit transfer can delay a remote score if it changes what the Corp can afford. A campaign payout can make that transfer ineffective.
* The same [run estimate](../ai/runner/runs.ts) prices an immediate attack and a breach after earning credits, installing, tutoring or drawing. [Breaker preparation](../ai/runner/rigHorizon.ts) gives less weight to opening a remote on a later turn if the prize may already be gone. The [shorter search](../ai/runner/discovery.ts) considers digging for a same-turn contest even on a weaker read if enough points are at stake.
* [Hidden ice estimates](../ai/runner/remoteOdds.ts) compare the bank, grip, breakers and click abilities remaining after known costs with the possible guards. For two unknown layers, one copy cannot occupy both positions. An installation that makes the attack substantially more likely to succeed can outrank probing immediately. A weak attack can still force a paid rez.

The Runner executes one legal action, then re-evaluates. In Skirmish traces, `window` on a selected plan reports the target, expected points and chance of a winning score denied **conditional on reaching the objective**. It never labels hidden cards as known prizes. These annotations may repeat across several steps, and a run can earn value even if no agenda is installed.

The forecasts price opportunities. They do not predict a Corp action sequence or the joint probability that the Corp will win on some server. Hidden title and ice frequencies are priors. A fresh unadvanced root receives at least half the agenda share among plausible root cards, and a legal advanceable alternative can lower confidence. Multi-card acceleration, combined costs of two blind layers, overadvancement and changes to future hands can escape this estimate. Central hits use an approximate random sample and ignore competition between multiple fast scores. The points and urgency weights are heuristics.

## Adam and effects shared with other Runners

On a compulsory run, the pilot values fresh extra accesses even at the event's server choice. Before a once-per-turn click break on a plain stop, it prices the remaining route with the clicks gone and the tool exhausted. A cheaper printed break saves the tool. An income trigger from spending clicks can finance a later action, while the steal on this breach needs its own budget.

When the first success will reveal the top card of R&D, the Runner checks whether an attack elsewhere leaves time and funds to act on that information. It can change targets after the look. An end-of-turn draw can fill the last grip slot for free. Income that depends on a successful run or unused memory, and capacity that scales with points, have separate [effect metadata](../engine/cardHints.ts). The opening choice still favors keeping hand capacity when four directives are available. Reboot starts with all three original directives.

The [deadline tests](../tests/ai/denyScore.test.ts) compare otherwise identical positions with different Corp banks and payouts. The [passage tests](../tests/ai/remoteOdds.test.ts) swap hidden ice without changing the Runner's decision. The [directive tests](../tests/ai/miniFactions.test.ts) include a live HQ attack followed by an R&D run only after seeing a winning top card, plus declined and cheaper breaks and a payout that arrives too late to fund a steal.

## What the replays showed

Every third pairing in the first Reboot development round gave 97 games, including 51 Runner losses. In those losses 146 Corp scores had an offered route to the same agenda on the preceding Runner turn. In 61 the Runner attacked and failed. In 73 it rated the basic route blocked throughout the turn. It deferred the other 12, including 11 unadvanced cards. Enigma accounted for 14 failed attacks and was present in 15 blocked routes. On `window-dev-reboot-precon-22-reboot-precon-10-0`, the Runner held Gordian Blade, spent a click clearing a tag, hit Enigma and failed to retry. A counterfactual installation first enabled the AstroScript steal.

On the earlier 104 community Adam development deals, the pilot bought 282 two-click breaks on R&D. Buying a plain stop without pricing the rest of the route sometimes opened only a single access or left a second stop intact. The pilot also sometimes spent two clicks on a row with a one-click printed break. Revised breaks and compulsory target values increased HQ steals from 111 to 154 and wins from 48 to 60 on these reused deals. The underlying problems predated the [earlier loss of wins](ice-horizon.md#opening-inventory-and-compulsory-runs). Those 104 games used an older fixed Corp and a different shuffle series.

The look after a first success was already accepted. In 80 reused historical Adam games, favoring another server when a follow-up on R&D was plausible increased attempts after seeing an agenda there from 70 to 83 and same-turn steals of that title from 42 to 49. Wins rose from 29 to 35. The final version excludes temporary run credits from the follow-up budget. None of these development experiments is an independent estimate of the win-rate change.

Leaving out the compulsory-run directive was a separate trial, before the look valuation changed. It won 28 games compared with 29 for leaving out the hand-size penalty. Among 20 opponents in the tag or net-damage groups, flatlines rose from nine to 13. They fell from 12 to four against the remaining 60 opponents. Neither a blanket swap nor a changed opening mulligan had a clear benefit.

In two Reboot development rounds, adding broad score urgency and pricing hidden stops raised remote steals from 301 to 352 but reduced R&D steals from 821 to 768. Both policies won 242 of 580. Another trial reducing the urgency of nonwinning scores, adding directive tactics and drawing more often for income won 241. A proposed blanket increase to cheap central pressure lost 15 net wins in the first 290 deals against the original pilot. Early fast-score estimates with normal central urgency lost six net wins on those deals. We kept the stronger emphasis on game-ending scores and rejected the broad changes to central attacks and income draws. The final comparison includes both the new score estimates and the directive changes.

## Paired evaluation

The rules engine and opposing Hard Corp stay at `426e370d3`. Both Runners face the same registrations and shuffle seed. Win-rate differences and [paired 95% intervals](nrdbHoldout.py) are in percentage points. The unit of comparison is a deal. These intervals describe simulation variation on the selected decks. They do not account for repeated decks or multiple subgroup comparisons.

| Sample | Deals | Earlier wins | Updated wins | Gained / lost | Change in pp (95% interval) |
|---|---:|---:|---:|---:|---:|
| All Reboot | 1,160 | 482 (41.6%) | 483 (41.6%) | 105 / 104 | +0.09 (-2.37 to +2.54) |
| Reboot excluding Kit | 1,100 | 463 (42.1%) | 459 (41.7%) | 98 / 102 | -0.36 (-2.90 to +2.17) |
| Reboot excluding Adam | 1,068 | 440 (41.2%) | 435 (40.7%) | 85 / 90 | -0.47 (-2.92 to +1.97) |
| Published presets | 624 | 252 (40.4%) | 251 (40.2%) | 55 / 56 | -0.16 (-3.51 to +3.18) |
| At least one retired preset | 216 | 88 (40.7%) | 88 (40.7%) | 17 / 17 | +0.00 (-5.48 to +5.48) |
| Custom Reboot | 320 | 142 (44.4%) | 144 (45.0%) | 33 / 31 | +0.62 (-4.35 to +5.62) |
| Historical decks | 1,090 | 468 (42.9%) | 468 (42.9%) | 69 / 69 | +0.00 (-2.13 to +2.13) |
| Additional Reboot Adam | 184 | 77 (41.8%) | 97 (52.7%) | 42 / 22 | +10.87 (+2.40 to +19.30) |
| All Reboot Adam | 276 | 119 (43.1%) | 145 (52.5%) | 62 / 36 | +9.42 (+2.43 to +16.39) |
| Published Adam vs 15 Corps | 180 | 81 (45.0%) | 96 (53.3%) | 40 / 25 | +8.33 (-0.45 to +17.07) |
| Custom Adam vs 8 Corps | 96 | 38 (39.6%) | 49 (51.0%) | 22 / 11 | +11.46 (-0.28 to +23.10) |
| Additional historical Adam | 91 | 43 (47.3%) | 46 (50.5%) | 14 / 11 | +3.30 (-7.76 to +14.39) |

The three rows for all Reboot Adam and the two component decks include 92 main-panel deals and 184 additional deals. All other filters on the main panel overlap, too. The additional historical Adam sample uses its own similarity limit.

| Sample | Agenda turns offered | Attacked | Stolen | Scored next turn | Scored without attack |
|---|---:|---:|---:|---:|---:|
| All Reboot | 3,301 → 3,337 | 1,713 → 1,755 | 576 → 645 | 2,341 → 2,282 | 1,365 → 1,349 |
| Historical decks | 2,892 → 2,928 | 1,334 → 1,352 | 505 → 544 | 1,870 → 1,881 | 1,172 → 1,212 |
| All Reboot Adam | 631 → 563 | 297 → 275 | 118 → 101 | 435 → 392 | 287 → 246 |
| Additional historical Adam | 180 → 166 | 71 → 82 | 28 → 29 | 120 → 109 | 86 → 65 |

| Sample | HQ steals | R&D steals | Archives steals | Remote steals | Flatlines |
|---|---:|---:|---:|---:|---:|
| All Reboot | 678 → 698 | 1,563 → 1,522 | 314 → 307 | 576 → 645 | 76 → 79 |
| Historical decks | 660 → 690 | 1,146 → 1,142 | 222 → 204 | 505 → 544 | 165 → 169 |
| All Reboot Adam | 348 → 464 | 296 → 246 | 22 → 17 | 118 → 101 | 30 → 30 |
| Additional historical Adam | 89 → 110 | 109 → 101 | 7 → 4 | 28 → 29 | 18 → 14 |

### Where deadlines helped

In the broad historical comparison, successful remote runs rose from 71.5% to 73.5% (+2.0 pp, paired bootstrap interval +1.0 to +3.0). Steals per 100 games from those servers rose by 3.6 (+0.6 to +6.7). The attack rate on offered agendas barely moved. Next-turn scores without an attack increased by 40. The historical groups for fast advance, glacier and net-damage grinders moved from 21 to 24 wins in 57, 27 to 26 in 58 and three to three in 14 respectively. The sample of grinder decks is especially small.

Reboot produced 69 more remote steals but 41 fewer R&D steals. Among the offered remote agendas, thefts rose from 17.45% to 19.33% (+1.88 pp, +0.67 to +3.08). Next-turn scores fell from 70.92% to 68.38% (−2.53 pp, −4.03 to −1.06). The broad win rates in both formats remain close to the previous pilot's. These deals support the improvement in reaching and stealing from remotes. They do not establish a general win-rate advantage.

Layers of ice are still a problem. In the historical sample the updated pilot stole 238 of 1,062 offered agendas behind one layer, 184 of 1,035 behind two and 73 of 581 behind three or more. Of its 453 losses on points, 379 included a score on the final Corp turn from a remote offered on the last Runner turn. In 290 it skipped the attack and in 89 it tried. Of those 379 remotes, 301 had at least two guards. In Reboot the corresponding count was 347 of 451. These are counts of opportunities, with unknown costs and different opponents at each depth.

### Which changes mattered for Adam?

Across 276 Reboot deals, Adam went from 119 to 145 wins. Both Adam decks exceeded 50% against this fixed Corp. With Neutralize All Threats in the opening rig, compulsory runs on HQ yielded 2,109 accesses and 420 steals, up from 1,412 and 278. Compulsory steals across all targets rose from 596 to 682 despite 222 fewer successful compulsory runs. Always Be Running breaks fell from 1,492 to 1,300. Safety First draws increased from 2,096 to 2,366. Both pilots died by flatline 30 times. This gain is specific to the two sampled Reboot decks. The interval on the smaller historical Adam comparison includes zero.

In the 91 historical Adam games both pilots kept the same three opening directives and accepted all 1,055 looks at the top of R&D. Compulsory HQ steals rose from 67 to 96 and compulsory R&D steals fell from 53 to 25. Following an agenda look on another server, same-turn R&D steals of that physical card rose from 39 of 165 to 60 of 177 (+10.3 pp, paired bootstrap interval +2.0 to +18.7). Including peeks during R&D runs, same-turn steals fell from 91 to 87. Spending directive clicks on Eli 1.0 fell from 42 to zero, while spending printed break clicks rose from 23 to 39.

Of the 117 other-server agenda looks without a matching steal, 59 had a legal R&D action the Runner declined. In 55 of those cases R&D was iced. Another 12 looks left no clicks, one lacked a legal target and three games ended in wins elsewhere. There were 42 attempts. Ice stopped 28, two ended with a jack-out, one with a flatline and six accessed a different card. Of the five that accessed the same agenda, one scored it via Film Critic, two faced a steal prohibition, one lost a secret bid and one declined Fetal AI at risk of lethal damage. The physical-card steal metric misses the Film Critic score.

After the comparisons, we reran the 184 extra Reboot Adam deals with one component of the updated agent disabled at a time. These are exploratory replays of the same deals. The effects interact. Each interval compares that row to the full pilot on those same seeds.

| Pilot | Wins | Full pilot advantage in pp (95% interval) | Compulsory HQ steals | Directive breaks | Free draws |
|---|---:|---:|---:|---:|---:|
| Earlier | 77 | +10.87 (+2.40 to +19.30) | 183 | 965 | 1,408 |
| Full update | 97 | — | 275 | 857 | 1,625 |
| No opening multiaccess bonus | 92 | +2.72 (-4.69 to +10.17) | 191 | 762 | 1,764 |
| No free refill estimate | 98 | -0.54 (-4.87 to +3.69) | 272 | 854 | 1,527 |
| Earlier click break priority | 82 | +8.15 (+2.36 to +14.38) | 248 | 1,150 | 1,532 |
| No score-denial bonus | 93 | +2.17 (-2.80 to +7.36) | 276 | 822 | 1,616 |

The largest isolated difference came from restoring the old encounter priority. The earlier priority spent clicks on a dangerous subroutine regardless of the remaining route or competing printed break. The multiaccess bonus changed *where* Adam stole. Removing the refill estimate cost 98 free draws but won one more game. The score-denial trial set the value of expected points and wins prevented to zero and left the other estimates unchanged. We kept the pilot frozen throughout.

### What changed on the same board?

On Reboot deal `window-held-reboot-precon-21-reboot-precon-8-2`, the first differing action came on turn two. With four credits, the earlier Andromeda ran on unknown ice and was stopped by Wraparound. The new Runner installed Corroder and Faerie before running, stole Global Food Initiative and still reached R&D. On `window-held-reboot-precon-18-reboot-precon-4-0`, both Kits had one credit left after installing Torch on turn seven. The earlier pilot ran and could not afford to steal Fetal AI. The update used Stimhack and paid for both the passage and the steal.

Two selected historical replays compare the updated pilot to itself with only `urgency()` in `contest.ts` returning zero. All other changes, including hidden-ice odds and the expiry of goals, stay on.

* In `window-v1-1a27da8d66396e19f312`, Ken Tenma has four credits, Corroder and three clicks left. The updated pilot probes an unidentified guard, encounters Himitsu-Bako, installs Corroder, then runs again to steal Braintrust. Without denial value he chooses the open R&D and the Corp scores Braintrust next turn.
* In `window-v1-20593839d3dc2c4f549a`, Zahya Sadeghi checks an unguarded install and leaves the card. Without denial value she takes a credit, installs hardware and draws. That pilot goes on to steal seven points from R&D and Archives while the updated pilot steals none. The games diverge well before those central steals.

These cases isolate the initial decision. Subsequent draws, access orders and opposing decisions can diverge.

## Reproducing Reboot

Set `B` to the absolute path of `game/ai.ts` at `426e370d3` and `R` to this revision's pilot. Run from the baseline game directory. The main panel includes all 210 preset pairings, including retired presets, and 80 custom pairings, each with four fresh shuffles. The two Adam decks get eight additional shuffles per opponent. The independent results never reuse the `window-dev` shuffles.

```sh
for pilot in "$B" "$R"; do
  export CORP_PILOT="$B" RUNNER_PILOT="$pilot" REBOOT=1
  ./with-bun bun --smol bench/historicalSkirmish.ts 4 window-held
  DECKS=bench/rebootExpansion.json ./with-bun bun --smol bench/historicalSkirmish.ts 4 window-held
  RUNNER=reboot-precon-14 ./with-bun bun --smol bench/historicalSkirmish.ts 8 window-adam
  RUNNER=bonus-adam DECKS=bench/rebootExpansion.json ./with-bun bun --smol bench/historicalSkirmish.ts 8 window-adam
done
unset REBOOT
```

## Reproducing the historical deck selection

Keep the historical archive input, all earlier exclusions, 55-card ceiling, three-breaker and eight-ice floors, and the one-year difference in date labels. Supply both earlier ice panels to the selection script from the game directory of the updated checkout.

```sh
window_panel() {
  python3 -B bench/nrdbIce.py /tmp/tour/pool /tmp/effects /tmp/pressure /tmp/repeat /tmp/ice.jsonl /tmp/confirmation.jsonl "$@"
}
window_panel > /tmp/window-main.jsonl
window_panel /tmp/window-main.jsonl > /tmp/window-adam.jsonl
shasum -a 256 /tmp/window-{main,adam}.jsonl
```

This round expands to 20 deck groups per side and three passes through the 400 possible matchups. It excludes 34,210 previously selected registrations, 174 local fixtures and any deck with at least 80% shared copies by average deck size with those or another selected list. It omits Kit. If the script can no longer find an eligible pair for a match, it skips it. Each of the 1,090 matches has two distinct registrations, from 72 Corp and 59 Runner identities. Exactly 355 group pairings have three games, two have two and 21 have one. None of the lists repeat. Deck groups are proxies and have overlapping membership. The archive's original smoke test included all eligible lists, so the holdout concerns planning experiments, opponents and shuffles. The deal file has SHA-256 `9c785651c7f28bf9cda858e175019f8c53a238aa37c9ff40d9951d9d15ba3db4`.

Only five Adam decks appeared. A separate panel excludes the main panel too, then relaxes the rejection limit to 90% shared copies for Adam only. It has 91 additional distinct Adam decks against 91 new opponents, including 43 Corp identities across 19 groups. The deal file has SHA-256 `d9936d0c910f783b93fe04556abe7ac068bbf90b413f61e9f3dde9434203bf96`. Keep these results separate. Both panels were selected before evaluating changes.

Set B to the absolute path to game/ai.ts from 426e370d3 and R to the pilot being evaluated. Run both arms with the same engine and B as Corp, from the baseline checkout.

```sh
for panel in main adam; do
  file=/tmp/window-${panel}
  CORP_PILOT="$B" RUNNER_PILOT="$B" ./with-bun bun --smol bench/nrdbTour.ts play "$file.jsonl" > "$file-b.jsonl"
  CORP_PILOT="$B" RUNNER_PILOT="$R" ./with-bun bun --smol bench/nrdbTour.ts play "$file.jsonl" > "$file-r.jsonl"
done
```

Join by seed to the deals file and count gained and lost wins. Use paired_interval in nrdbHoldout.py for the paired 95% score interval. Group differences are exploratory. Use the exact same window observer as for the Reboot deals, with no private information passed to either pilot. Count once per physical remote agenda and Runner turn with a legal target offered. A legal offer does not imply the Runner had enough resources to steal. The pilot can affect the number of windows as well as the fraction stolen. Picks with a window annotation can count multiple times within the same turn. Secondary rate intervals come from 10,000 bootstrap samples of whole paired games.
