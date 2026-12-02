# One crossing in New Angeles

In edition 17 self-play with unrestricted kits, planning the whole route from public offers gained 3.5 percentage points over the usual reward priorities at Security IV. None of three simple rules for rerouting after raid 1 showed a reliable win advantage.

## Crossing now or later

We played six paths on each of 240 maps at Security I and IV, for 2,880 runs. For each entrance, compare crossing on raid 2 with crossing on raid 3. Both paths share the first job, last job and skipped upgrade. Only the middle job changes.

| Security | Only early won | Only late won | Same outcome | Maps with a win and a loss across six paths |
| --- | ---: | ---: | ---: | ---: |
| I | 46 | 49 | 385 | 119/240 |
| IV | 94 | 78 | 308 | 199/240 |

The two entrances share a seed. The last column uses hindsight and cannot measure player skill. Early crossing versus staying on one bank gave 51 wins unique to each strategy at I and 93 vs 92 at IV.

On `ferry-pilot/98` at IV, Zahya with Swift faced Weyland. Both paths started at Test Lab, ended at Evidence Room, earned all three bonuses, scouted Demolition and sentries, and faced Workbench at HQ. Crossing early for Exchange, Perimeter and Pichação lost. Taking Vault, Slipstream and Conduit before crossing won. Different jobs change draws and decks, so this comparison cannot isolate one card’s effect.

Planning for public rewards up front (`route(h, true)`) beat the fixed job ranking (`route(h, false)`) 205 to 201 at I and 113 to 100 at IV. At IV, 32 seeds favored the reward planner and 19 favored the fixed ranking.

## Rerouting after raid 1

Each Security IV sample below has 1,200 new deals. All policies in a sample share the reward planner’s entrance and first-raid result. Alternatives revise the remaining route once. Each still equips for HQ using earned reports.

| Sample | Alternative | Rerouted | Wins vs original | Gains / losses | Change in percentage points, approximate 95% interval |
| --- | --- | ---: | ---: | ---: | ---: |
| `river-radio` | Match hardware to the revealed plan | 147 | 576 vs 583 | 22 / 29 | −0.58 [−1.75, +0.58] |
| `river-radio` | Seek missing reports | 200 | 573 vs 583 | 39 / 49 | −0.83 [−2.37, +0.70] |
| `river-toll` | Deny a final upgrade | 173 | 524 vs 514 | 34 / 24 | +0.83 [−0.41, +2.08] |

Only 81 of 147 hardware detours secured the target. Seeking intel brought both reports to HQ on 1,142 starts, up from 1,081. The denial rule kept the target out of Corp hands on 130 detours. In 72 cases the detour also changed the middle job. Intervals use the mean paired win difference ± 1.96 standard errors across seeds. They describe this pilot and these rules. Human play may differ.

## Reproduction

Use [raidBench.ts](../heist/raidBench.ts) and [campaignBench.ts](../heist/campaignBench.ts). Call `plan(prefix, i, security)` with `ferry-pilot` indices 0–239 at I and IV or the table’s prefixes with indices 0–1199 at IV. That gives 20 or 100 seeds per Runner/Corp pairing.

1. Read consecutive site pairs as left and right. Enumerate LLL, LLR, LRR, RRR, RRL, RLL. Set `first` and `job` to the entrance. Use `play(prepare(h), seed)` and `nextHeist(end.heist, reward, undefined, destination)`, taking loot on a win. Finish with `play(equip(h, true, false), seed)`. Count all flatlines as losses.
2. For reroutes, rank the three legal continuations by the reward planner’s score, ties straight first. Choose the highest-ranked path meeting each rule. Keep the original route if none qualifies.
3. **Hardware** seeks a non-Audit site offering Salvage for assets, paywall, skunkworks or overwrite, Backup for damage, demolition or blackout, Express for rush or Voltage for fortress. Use only a plan revealed in raid 1.
4. **Reports** maximizes distinct missing reports required by upcoming jobs. Warehouse requires HQ, Test Lab requires R&D, and Relay and Audit require both.
5. **Denial** visits Express if present in the final pair, otherwise Ghost Probe. These had the largest mean gains in the first IV sample when visiting versus skipping that site after identical first two jobs (+13.4 and +10.2 points). Those estimates bundle the upgrade, loot and job. We froze the rule before playing `river-toll`.

## Planning before entry

On 1,200 independent Security IV maps (`river-compass` indices 0–1199), a simple sum of public site values won **562 times (46.8%)**. All four strategies committed before seeing the Corp and used the same play and equipment policies.

| Comparison | Wins | Extra wins / losses for the score | Change in percentage points, approximate 95% interval |
| --- | ---: | ---: | ---: |
| Always left | 529 (44.1%) | 196 / 163 | +2.75 [−0.34, +5.84] |
| Fixed job ranking | 516 (43.0%) | 228 / 182 | +3.83 [+0.53, +7.13] |
| Public reward priorities | 520 (43.3%) | 198 / 156 | +3.50 [+0.43, +6.57] |

Against public reward priorities, Zahya gained 31 wins, Esâ gained 12 and Padma lost one across 400 starts each. The intervals are paired and unadjusted for multiple comparisons.

To fit the score, extend the IV `ferry-pilot` sample to indices 0–1199. Count each selected job, loot card and system separately for the first two raids together and for the last raid. Count Audit as a separate job and omit its system in the first two raids. Center counts and wins within each map’s six paths. Minimize summed squared error plus 100 times the sum of squared weights. Round weights to 0.0001, then maximize their sum on each new map, breaking ties in the path order above. The 50 weights measure associations for this pilot, including how it handles each job. They cannot establish an individual card’s value.
