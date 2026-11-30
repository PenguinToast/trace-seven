# Heist playtests

The goal was a forgiving first attempt, a meaningful risk on later jobs, a chance to use a new card right away, and harder victories to chase after the last unlock. The [seeded benchmark](../heist/bench.ts) runs the actual match engine. Unless stated otherwise, the Runner is Architect (Hard). The Corp uses the skill assigned to that job in the game.

## What changed during playtesting

- In the first 3,600 headquarters games, Runner wins at Security I, II and III were 88%, 83% and 53%. The first step in difficulty was small. The Whitespace package allowed 69% wins at III. Replacing Semak-samun with Boto cut that to 34% on the same 480 deals. Pharos gave 23% and very few flatlines. We kept Boto for its damage threat.
- With the 30-card kit and Boto, switching directly to Hard at II made the first step too steep. On 96 development seeds, the rates were 83%, 47% and 38%. Starting with ice on HQ at II, then adding ice on R&D and switching to Hard at III, gave 83%, 64% and 34%. Another 3 Corp credits at III gave 33%, so we removed the cash bonus.
- With Unity and Cleaver preinstalled, the safe Warehouse job was a near certainty and lasted 1.2 Runner turns. Keep that opening for the first heist. From attempt two, start with Carmen installed and Mutual Favor in grip. In 90 development seeds this increased Warehouse duration to 2.5 turns, and use of the newest pickup there from 20% to 43% on the safe route.
- In early traces the Runner pursued an apparent agenda in Server 1 before the bonus was available. The Runner planner now prioritizes required breaches and prepares for visible ice. Clean Getaway both earns credits and counts toward a breach objective. Correcting its evaluation on the 960 first prep jobs in the safe-policy sample increased its use from 116 to 339 games, with 830 wins compared to 828 before the change.

## Results on evaluation seeds

### Getting started and collecting cards

On 240 first attempts, the Hard Runner returned with two choices of new card in 239 and won 200 heists. The Medium Runner on the same seeds won 190 and brought home at least one new card in 236. Both pilots started at the Warehouse. Neither pilot represents a beginner.

In a separate simulation, 120 fresh profiles played their newest signature at the highest unlocked security level, favored unowned cards and risked a bonus only when it was the sole new option. All collected eight signatures within **7–11 heists** (median 7). **396 of 441 losses** still earned a new signature. At completion the median profile had cleared III with **two** signatures.

### Prep and the risk decision

These results cover 120 seeds, all eight signatures and both policies. Each seed chooses one job order. Prep is identical across security levels, so these counts use only level I. Flatlines can end a heist before the second job.

| Job | Safe policy wins | Always risk wins | Bonus when offered and attempted | Mean Runner turns, safe / risk |
|---|---:|---:|---:|---:|
| Test lab | 820/954 | 607/954 | 586/801 (73%) | 2.8 / 3.4 |
| Warehouse | 835/960 | 669/960 | 642/812 (79%) | 2.4 / 3.1 |

Most failed bonus attempts lost the reward to lockdown. Only three of 1,613 attempts to take the bonus ended in a flatline. The safe policy reached headquarters with two pickups in 706 of 960 starts. Always risking it did so in 425.

**Opening grips matter.** In 1,457 second jobs with loot from the first, the Runner played that loot in 688 (47.2%). Removing the opening-grip guarantee on the same deals dropped this to 287 (19.7%). The two copies remain in the deck in both cases. Playing a card includes installing it and does not imply that its ability fired.

### Headquarters and repeat victories

This comparison assumes both prep jobs succeeded without a bonus. It uses the same 240 seeds and rewards across levels and tests both special rules independently at II and III.

| Security | Runner wins | Flatlines | Mean rounds |
|---|---:|---:|---:|
| I | 1,564/1,920 (81.5%) | 44 | 10.4 |
| II | 2,355/3,840 (61.3%) | 156 | 11.1 |
| III | 1,461/3,840 (38.0%) | 375 | 13.4 |

At III, the win rate ranged from 27% against the Boto package to 46% against N-Pot. On the first 120 seeds, two pickups yielded 38.2% wins at III versus 35.7% with no pickups. This pilot gets a modest advantage from the swaps. Its signature and latest pickup both figured frequently in play.

The last column below returns to **complete heists**, including prep failures. The risky policy always takes the bonus card if it succeeds. A win with both bonuses at III happened in **139 of 960 starts (14.5%)**.

| Signature | III headquarters win rate with two ordinary pickups | III heist wins with both bonuses per 120 starts |
|---|---:|---:|
| Boomerang | 35.4% | 16 |
| Bravado | 43.8% | 21 |
| Conduit | 26.7% | 9 |
| Docklands Pass | 43.3% | 19 |
| Jailbreak | 42.3% | 19 |
| Overclock | 38.5% | 25 |
| Swift | 36.2% | 11 |
| Tread Lightly | 38.1% | 19 |

## Reproduce the final comparisons

From `game/`, run the following with Node 22.13+ and redirect stdout to collect CSV. The last optional argument sets a starting seed index. For a single move trace, set `TRACE` to the first seven CSV fields of a game, separated by commas.

```sh
node --experimental-strip-types heist/bench.ts first vault-first 240
RUNNER=medium node --experimental-strip-types heist/bench.ts first vault-first 240
node --experimental-strip-types heist/bench.ts collect vault-goal 120
node --experimental-strip-types heist/bench.ts heists vault-final 120
RANDOM_LOOT=1 node --experimental-strip-types heist/bench.ts heists vault-final 120
node --experimental-strip-types heist/bench.ts hq vault-final 240
NO_LOOT=1 node --experimental-strip-types heist/bench.ts hq vault-final 120
```

Each pilot sees its seat's projected view. The benchmark chooses ordinary rewards by seeded draw and starts a new pilot memory at every site. The Runner does not use intel to infer which other ice is in a package. A different signature can change the available rewards. Paired games share seeds and are correlated. These results measure the automated policies and the current card pool. Minutes per job, the value of scouting to humans and long-term enjoyment need human playtesting.
