# Does it pay to reroute?

This study used the river-only benchmark at `cc46043`. For the current route rules and controls, see [the four-district study](heist-districts.md).

**Yes, for earned R&D reports.** With a shared entrance, the same pilot won 389 extra Security IV heists out of 4,800 by routing for the ice it scouted. Giving only the navigator another heist’s report erased the gain. The trial used unrestricted kits and automated play. It measures the value of routing information for this pilot. Human win rates and a benefit from deck composition alone remain unmeasured.

## What changed

From heist 02, the last two sites power two different ice types, dealt before the Corp. The last bank visited gives its type −3 strength for the whole finale. The other type gets +3. This changes the real break cost, including on newly installed ice. Success, theft and the skipped upgrade still resolve separately. A player who crosses early commits to an ice matchup as well as a reward.

In the [previous edition](heist-river.md), three rules for adapting after the opening job had no reliable advantage. We tried four treatments on 600 development starts at IV (`ice-line`). Rerouting on earned R&D reports gained the following over committing to the public route on entry.

| Treatment | Change in win rate |
| --- | ---: |
| No power change | −1.50 pp |
| Chosen type costs 4 more to rez, other costs 4 less | +0.50 pp |
| Only the skipped type gains 4 strength | +3.83 pp |
| Chosen type loses 3 strength and skipped type gains 3 | +7.50 pp |

On 1,200 further IV starts (`ice-switch`), a ±2 shift gained 5.42 points, −2/+3 gained 6.17, ±3 gained 7.33 and −1/+3 gained 4.25. At I, ±3 gained 5.00 points on 900 starts. These tuning runs assigned two distinct public types with an independent hash, then used a 1,600-point preference for the scouted class in the public planner. The shipped deal uses the map shuffle. The final test below drops the preference weight and just takes the matching type when possible.

## Final test

The [benchmark](../heist/routeBench.ts) plays `estuary-check/0` through `/4799` at both I and IV. Each tier includes 1,600 starts per Runner and 1,200 per Corp. Each row below compares the same deals and counts everyone, including early flatlines and attempts with no report. The same seed at two difficulties counts once per tier. Do not pool tiers as independent trials.

| Security | Adaptive wins | Comparison | Comparison wins | Only adaptive won / only comparison won | Change in percentage points, approximate paired 95% interval |
| --- | ---: | --- | ---: | ---: | ---: |
| I | 4,131 (86.06%) | Preplanned jobs, loot and systems | 3,967 (82.65%) | 284 / 120 | +3.42 [2.60, 4.23] |
| I | 4,131 | Same policy, shuffled reports | 3,933 (81.94%) | 312 / 114 | +4.13 [3.29, 4.96] |
| I | 4,131 | Preserve the crossing, ignore report contents | 3,940 (82.08%) | 258 / 67 | +3.98 [3.25, 4.71] |
| I | 4,131 | Always favor barriers | 3,996 (83.25%) | 315 / 180 | +2.81 [1.91, 3.72] |
| IV | 2,580 (53.75%) | Preplanned jobs, loot and systems | 2,191 (45.65%) | 573 / 184 | +8.10 [7.00, 9.20] |
| IV | 2,580 | Same policy, shuffled reports | 2,174 (45.29%) | 587 / 181 | +8.46 [7.35, 9.56] |
| IV | 2,580 | Preserve the crossing, ignore report contents | 2,198 (45.79%) | 503 / 121 | +7.96 [6.96, 8.95] |
| IV | 2,580 | Always favor barriers | 2,270 (47.29%) | 603 / 293 | +6.46 [5.25, 7.67] |

Barriers won most often among the three fixed ice preferences. Code gates and sentries respectively won 3,947 and 3,850 at I and 2,133 and 2,042 at IV. Relative to the preplanned route, Criminal, Anarch and Shaper improved by 4.25, 3.50 and 2.50 points at I and 9.94, 6.44 and 7.94 points at IV.

## What the navigator knew

The public planner ranks all six legal routes with the job, loot and system values fitted on the separate `ferry-pilot` sample. Every policy enters its preferred first job and shares the exact first result. The pilot uses the same preparation, refit and in-match code in every arm. A common prefix is played once. At each fork the navigator can consult only information earned up to that point.

- With an R&D report after raid 1, take the highest-ranked continuation reaching that type, or keep the best public route if neither site matches.
- Without a report, stay on the same bank if doing so costs at most 400 public score units. This makes the third job a live choice if the second raid reveals the ice. Otherwise, the better middle offer wins and the crossing is spent.
- The shuffled control rotates real reports among starts with the same report timing in each batch of 800. It preserves missing reports. The play and refit code always see the real reports, including in this control. The fixed-type and wait controls share the same opportunity to defer crossing.

At IV, 2,490 reports arrived in the opening raid and another 1,255 arrived while the last fork was open. Adaptive play changed 1,627 routes. Among the late reports alone, true intel won 711 games compared with 569 using shuffled reports. This is a conditional comparison among pilots who were already keeping their crossing.

**A second signal was weaker.** When no reported main type was available, adding 1,000 public score units per matching scouted HQ or R&D guard gained 43 net wins on 2,910 eligible `second-signal` starts. In the final sample it added just 17 wins overall at IV (116 gains and 99 losses, +0.35 points, interval −0.24 to +0.95). This is an experimental comparison only. There is no recommended path or automated selection in the game.

## Reproduce

From the game directory run the following command for each tier. Keep these batch boundaries to reproduce the same shuffle. The benchmark emits one JSON record per matched start. Pair the Boolean `adaptive` outcome with `fixed`, `shuffled`, `wait`, `barrier`, `gate`, `sentry` or `guards`. The intervals use the mean of the paired win differences plus or minus 1.96 times the sample standard error.

```sh
for tier in 1 4; do
  for offset in 0 800 1600 2400 3200 4000; do
    ./with-bun bun heist/routeBench.ts estuary-check 800 "$tier" "$offset"
  done > "/tmp/estuary-$tier.jsonl"
done
```
