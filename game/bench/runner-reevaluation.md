# Can the Runner keep up with Reboot scoring?

The comparison fixes the rules engine and Architect Corp at `8fce942e2`. Only the Runner pilot changes. Both players get the opposing registration in Hard Skirmish. Neither receives hidden card locations. Attributing a difference to the Runner requires pairing the same decks and seed across versions. Comparing the earlier 289/840 result with another set of shuffles directly would confound the two.

## What was going wrong

On the first 290 development deals, 176 of 191 Runner losses were on agenda points. More central pressure alone didn't help. Two trials increasing the priority of blind central breaches won 86 and 91 games against 99 for the baseline. The first also increased flatlines from 15 to 24.

In a separate loss-only audit of the 210 original pairings (prefix `reboot-eval`, round 0), 146 games ended in Corp wins. Of 556 additions to the Corp score area, 383 were identifiable in an installed remote at an earlier Runner decision. The other 173 had no observed remote window. That included 51 of 53 scores with a rezzed SanSan City Grid. Among 155 attempts on the tracked agendas, 119 ended at ice, 112 of them at a layer that had been unrezzed before the attempt. Forty of those 119 had a matching breaker class in grip. Class compatibility doesn't guarantee affordable passage. This sample explains why the threat can remain even in games where the Runner runs frequently. It doesn't estimate the likelihood of hitting ice across all starts.

* On `reboot-chase-dev-reboot-precon-21-reboot-precon-9-0` there was no decision between success and the next action on some runs. The Runner credited a once-per-turn payout repeatedly. It ran Archives 37 times and ended with 70 credits. The new pilot ran Archives nine times, accessed eight HQ cards instead of two and still lost 5–7. [Success history](../ai/memory.ts) includes automatic completions. A repeat can still reveal facedown discards or earn a separate payout.
* On `reboot-chase-dev-reboot-precon-15-reboot-precon-4-0` an intermediate pilot trashed a working income program to fit a breaker, then paid seven to fetch another copy of the very program it had just trashed. [Search and replacement](../ai/runner/enginePlan.ts) now recognize sustainable income by its payout. Other deck packages are optional. [Funding](../ai/runner/payout.ts) also compares a basic click with the actual yields of installed abilities. A plan that needs a particular grip or draw trigger keeps it.
* The pilot sometimes reached the agenda without enough cash to steal. [Route estimates](../ai/runner/runs.ts) distinguish a payment lock from losing money and account for the chance of a priced steal. The Runner can trade clicks for credits on the innermost ice when its only remaining effects end the run. Both setup searches use the offered run events and their legal server restrictions in Hard Skirmish.
* Remembered cards matter differently in random HQ accesses and ordered R&D accesses. The [observation model](../ai/revealed.ts) retains revealed agendas when a public ice install couldn't have removed one and recognizes an opportunity to reach new cards after a draw, mill or shuffle.

The first four shuffles under `reboot-chase-final` exposed another error. The first candidate gained 32 wins on 840 preset deals and lost 11 on 320 custom deals. On `reboot-chase-final-bonus-spark-bonus-bagbiter-0` it rechecked a known campaign on two turns and declined the trash both times. Against NEXT, removing the bonus for a possible scoring discount cut successful remote runs from 192 to 141, with the same 19 remote steals and 12 → 22 wins on those 40 deals. This intervention explained a problem on reused deals. The shipped [estimate](../ai/runner/denial.ts) weights the hidden upgrade by how many remaining points it lets the Corp score from hand with an install and two advances. It still prioritizes a revealed upgrade. A known asset check and the paid trash decision now use the same reserve cost.

## Independent shuffles

Rounds 0–3 informed development and are excluded. Both final batches (4–7 and 8–11) were specified before examining either batch. These are fresh shuffles of familiar decklists. The original benchmark includes all 25 published preconstructed decks and four [retired test decks](rebootFixtures.json). The [custom panel](rebootExpansion.json) covers the new designs. Those decks were built for coverage. Neither sample represents the distribution of tournament decks.

To reproduce the outcomes, set B and R to absolute paths to the earlier and updated `game/ai.ts`. From the **earlier** checkout's `game/`, run the following and keep the paired rows with seed suffixes 4–11. Count a gained win when the earlier Runner loses and the updated Runner wins, and the converse as a lost win.

```sh
for pilot in "$B" "$R"; do
  REBOOT=1 CORP_PILOT="$B" RUNNER_PILOT="$pilot" ./with-bun bun bench/historicalSkirmish.ts 12 reboot-chase-final
  REBOOT=1 DECKS=bench/rebootExpansion.json CORP_PILOT="$B" RUNNER_PILOT="$pilot" ./with-bun bun bench/historicalSkirmish.ts 12 reboot-chase-final
done
```

For a single replay, set `TRACE` to the complete seed. In the telemetry each run start, successful run and steal is counted once in the Runner's transcript, including actions where the bot never sees a separate success menu. Success can replace an access. A stolen card can be worth multiple points. The [95% intervals](nrdbHoldout.py) estimate the difference in win percentages on paired deals within the tested collection. Matchups have equal weight within a panel. The published and retired rows partition the original benchmark.

| Lists | Wins before → after / deals | Win rate | Gained / lost | Difference in points (95% interval) |
| --- | ---: | ---: | ---: | ---: |
| Published only | 442 → 466 / 1248 | 35.4% → 37.3% | 181 / 157 | +1.92 (-0.97 to +4.82) |
| At least one retired list | 123 → 144 / 432 | 28.5% → 33.3% | 72 / 51 | +4.86 (-0.17 to +9.91) |
| Original 29 decks | 565 → 610 / 1680 | 33.6% → 36.3% | 253 / 208 | +2.68 (+0.17 to +5.19) |
| Custom decks | 297 → 300 / 640 | 46.4% → 46.9% | 92 / 89 | +0.47 (-3.67 to +4.61) |
| All Reboot | 862 → 910 / 2320 | 37.2% → 39.2% | 345 / 297 | +2.07 (-0.07 to +4.21) |

Each batch contributed 24 additional wins, while the custom panel contributed only three across both batches. In the published set, Mopus Kit gained 19 of the net 24 wins, rising from 23 to 42 of 104. Andysucker rose from 36 to 45 and Adam dropped from 52 to 44. Six of the 12 Runners improved, two tied and four declined. Across the original panel the Runner won just 26 of 112 against Classic RP, up from 21. In the custom panel it went from 37 to 38 of 80 against NEXT and 34 to 40 against Spark. These are descriptive comparisons with few deals per matchup.

In the published set, basic credit clicks fell from 8,380 to 7,616 and Archives attempts from 6,248 to 5,007. Remote steals rose from 587 to 647. Across all servers the pilot accessed only 20 more agendas (3,491 → 3,511), but stole 69 more (3,248 → 3,317). Corp points wins fell from 729 to 711 and flatlines from 77 to 71. The new pilot still loses 711 of 1,248 games on points. Converting more accesses into steals helps, but weak access to defended scoring servers remains a problem. The win intervals for the published, custom and combined Reboot panels all include zero. The evidence for an improvement is strongest on the original benchmark that includes the retired lists.

The setup and trash reserves are soft estimates. A funded scoring attempt can justify spending through them. The discount estimate assumes three Corp clicks and ignores extra operations. Even when a breaker in grip could pass the ice, the pilot still has to decide before the rez whether spending on that breaker is worth the risk.

Round 4 also ran with the updated game engine and both current pilots. All 290 outcomes and collected statistics matched the fixed-opponent results. The directed Hard [card probe](architectPool.ts) completed 19,114 decisions across all 971 Reboot starting positions with zero failures.

## Transfer to Unlimited

From the [existing NRDB attrition panel](../AI.md#independent-damage-and-comparison-decks), take rows 41–100 per `corpTag` in file order. Prepend `unlimited-chase-v1-` to each seed. With compact JSON and a line feed after each row the SHA-256 is `bb6151246517822a141e93283852131e5ddda270c5ce83eff8f46aa14c49b7dd`. This checks 352 distinct Corp lists and 360 Runner lists from earlier work. The first candidate and final pilot played the same panel. No strategic change was chosen on that panel.

| Corp strategy | Earlier Runner wins / 60 | Updated Runner wins / 60 |
| --- | ---: | ---: |
| Asset spam | 21 | 24 |
| Fast advance | 21 | 27 |
| Glacier | 22 | 22 |
| Net damage grinder | 20 | 23 |
| Potential Unleashed | 19 | 19 |
| Tag and bag | 19 | 16 |

The Runner gained 50 wins and lost 41, moving from 122 to 131 of 360 (+2.50 percentage points, −2.73 to +7.75). HQ and R&D yielded 644 agendas from 3,435 accesses before and 739 from 3,515 afterward. The paired win interval includes zero.

One Thule game, `unlimited-chase-v1-attrition-v1-2d4821bbcd281c0efd05`, stalled in the earlier engine. Heinlein Grid emptied the pool in the middle of a combined cost. The [payment change](../engine/payments.ts) takes the credits before spending the click when a local effect can react to the click. The [recovery test](../tests/server/fundingRecovery.test.ts) restores an in-progress split payment. An older replay that once had to use restricted credits could now see an extra pool option. Both pilots replayed all four affected registrations with the fix. Both won the originally stalled deal and the other three results were unchanged. Without that deal the counts were 121 → 130 wins in 359 games.
