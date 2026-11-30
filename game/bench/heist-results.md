# Heist playtests

The goal was a forgiving first attempt, a meaningful risk on later jobs, a chance to use a new card right away, and harder victories to chase after the last unlock. The [seeded benchmark](../heist/bench.ts) runs the actual match engine. Unless stated otherwise, the Runner is Architect (Hard). The Corp uses the skill assigned to that job in the game.

## Signature kits (edition 2)

### What changed with playtesting

Adding engines and support cards to the 30-card deck squeezed out income. With two successful jobs and the initial kits, the Runner won 61%, 43% and 17% of headquarters games at I, II and III across 60 development seeds. We traded one DZMZ Optimizer for a third Clean Getaway, and made Into the Depths the opening support for Pichação. In a later paired trial on those seeds, giving the Runner 5, 7 or 9 opening credits at headquarters yielded 18%, 21% or 26% wins at III. Guaranteeing Sure Gamble instead yielded 20%. Each successful prep now supplies **2 credits** at headquarters. Pushing for a bonus puts that money at risk along with the card.

### Do the kits play differently?

The pilot kept its signature as the focus at all three sites. In this comparison it won both prep jobs by assumption and chose ordinary pickups by seeded draw. Each signature faced the same 240 fresh seeds at three security levels, including both special rules at II and III. The Runner won **1,500/1,920 (78.1%) at I, 2,201/3,840 (57.3%) at II and 988/3,840 (25.7%) at III**.

| Signature | Installed | Observed at headquarters across all levels | III wins / 480 |
|---|---:|---|---:|
| Docklands Pass | 94% | 6.3 HQ accesses per game, 3.2 R&D accesses | 124 |
| Wake Implant | 90% | Spent 2.2 counters per game for extra R&D accesses | 110 |
| Swift | 96% | 5.1 runs started by events per game, the most of any kit | 184 |
| Pichação | 91% | Took the click refund 2.9 times per game | 102 |
| Chisel | 73% | Trashed installed ice in 59% of games | 111 |
| Bankhar | 88% | Replaced a subroutine in 47% of games | 146 |
| Conduit | 99% | 7.3 R&D accesses per game, 2.8 HQ accesses | 126 |
| Jeitinho | 96% | Scored at least one copy in 53% of games and all three in 46 of 1,200 | 85 |

Access counts include all cards accessed from that server. The ice count covers all public trashes of installed ice. Each kit had two pickups that could contribute to these results. Swift and Jeitinho are the strongest and weakest picks at III for this pilot. The gap is large enough to watch in human playtests.

**The pilot matters.** The old Runner never spent Wake Implant counters and almost ignored Bankhar and Pichação. Repeating the first 120 evaluation seeds with the four Runner policy files from `52a83dc` yielded no counter spends in 600 Wake games. With the new priorities, 53% spent counters. Pichação click refunds rose from 4% of games to 70%, and Bankhar replacements rose from 3% to 48%. For Jeitinho, the updated pilot scored at least one copy in 57% of games, up from 1%, but its III win rate on this subset **fell from 32% to 18%**. It sometimes pursues all three centrals when racing for points is more profitable. The new priorities improve coverage of the alternate win and provide hints for it. They don't establish the best strategy.

### Complete heists and unlocks

The following runs played out both jobs, including missed objectives and the decision to risk the current reward. Neither policy changed focus.

- In 240 first attempts the Hard Runner won **198** heists. The Medium Runner won **176**. Both always earned at least one new signature.
- The 96 simulated collectors chose their newest signature, the highest unlocked security and unowned cards first. All eight signatures were unlocked in **7–12 attempts**, median 7. A new card came home on **402 of 438 losses**. At that point the median collector had won at III with just one signature.
- Across 96 later deals per signature, level III clears were **178/768** taking safe exits and **162/768** always risking the reward. Both caches plus a win happened in **67/768 (8.7%)** risky starts, with successes for all eight signatures. There were no prep flatlines in this sample. Taking the risk mainly meant losing the reward at lockdown.
- At III the safe policy revealed both central defenses in **658/768** heists. The risky policy did so in **653/768**. Both obtained at least one scouting report on every deal.
- The new pickups are more useful in longer matches. The pilot installed the first pickup in only **17%** of second prep jobs where it was available. It installed the newest pickup in **94%** of III headquarters matches where it had one. Buying an access engine for a short breach objective can be a poor use of a click.

These results use the default support cards throughout. They measure how the pilots use the starting plans and pickups. They cannot establish human play times, difficulty or enjoyment. The policies share deals and therefore their results are correlated.

### Reproduce the edition 2 comparisons

Run from `game/` with Node 22.13+ and redirect stdout for CSV. The last optional argument sets a starting seed index. `TRACE` selects a game by its first seven comma-separated fields.

```sh
node --experimental-strip-types heist/bench.ts hq kits-v2 240
node --experimental-strip-types heist/bench.ts heists kits-road 96
node --experimental-strip-types heist/bench.ts first kits-intro 240
RUNNER=medium node --experimental-strip-types heist/bench.ts first kits-intro 240
node --experimental-strip-types heist/bench.ts collect kits-coll 96
```

The paired pilot comparison used the same engine and kits with `ai/choices.ts`, `ai/runner/choices.ts`, `ai/runner/cards.ts` and `ai/runner/runs.ts` from the original edition.

### When should you change plans?

Consider a Security II run with Chisel. You took WAKE Implant at the Warehouse and secured the lab cache. You can take Docklands Pass to attack HQ or Conduit to attack R&D. Do you keep Chisel’s Devil Charm and Scrounge, or switch to the new card’s support? We played each finale four ways, starting from the same Corp seed. Both regular breaches have revealed the opening defenses. The Corp still acts first.

Across 2,400 development seeds, always taking and refitting around the open server won 66.0%. Always taking Docklands Pass with Chisel support won 66.4%. Checking *which* ice was on HQ looked more promising. We then tested the following rule on 3,000 fresh seeds. Switch to Conduit and its support when HQ ice costs at least 4 credits to rez before discounts. Otherwise take Docklands Pass and keep Chisel support.

| Opening HQ defense | Deals | Pass + Chisel kit | Pass kit | Conduit + Chisel kit | Conduit kit |
|---|---:|---:|---:|---:|---:|
| Open | 1,515 | 73.7% | 72.1% | 62.9% | 65.3% |
| Printed rez cost below 4 | 1,216 | 63.2% | 57.7% | 57.8% | 56.7% |
| Printed rez cost of 4 or more | 269 | 52.8% | 44.2% | 56.5% | 58.7% |

On the last row, switching both loot and support beat keeping Pass with Chisel by 16 wins. That position came up only 9% of the time. The scouting rule won **2,042/3,000 (68.1%)**, compared with **2,026/3,000 (67.5%)** for the best fixed option tested. The paired difference was 0.53 percentage points, with an approximate 95% interval of −0.16 to +1.22 points. The overall advantage remains uncertain. Rez cost here groups three cards with different abilities. The test covers one starting kit, one pair of offers and one pilot. It does not measure the value of seeking an extra report during prep or the cost of risking the cache.

```sh
node --experimental-strip-types heist/bench.ts refit refit-confirm 2400
node --experimental-strip-types heist/bench.ts refit refit-defenses 3000
```

## Original edition (historical)

These results and reproduction commands describe commit `52a83dc`, which used the original eight signatures and fixed opening defenses. Existing heists begun under those rules keep them. New heists use the kits above.

### What changed during playtesting

- In the first 3,600 headquarters games, Runner wins at Security I, II and III were 88%, 83% and 53%. The first step in difficulty was small. The Whitespace package allowed 69% wins at III. Replacing Semak-samun with Boto cut that to 34% on the same 480 deals. Pharos gave 23% and very few flatlines. We kept Boto for its damage threat.
- With the 30-card kit and Boto, switching directly to Hard at II made the first step too steep. On 96 development seeds, the rates were 83%, 47% and 38%. Starting with ice on HQ at II, then adding ice on R&D and switching to Hard at III, gave 83%, 64% and 34%. Another 3 Corp credits at III gave 33%, so we removed the cash bonus.
- With Unity and Cleaver preinstalled, the safe Warehouse job was a near certainty and lasted 1.2 Runner turns. Keep that opening for the first heist. From attempt two, start with Carmen installed and Mutual Favor in grip. In 90 development seeds this increased Warehouse duration to 2.5 turns, and use of the newest pickup there from 20% to 43% on the safe route.
- In early traces the Runner pursued an apparent agenda in Server 1 before the bonus was available. The Runner planner now prioritizes required breaches and prepares for visible ice. Clean Getaway both earns credits and counts toward a breach objective. Correcting its evaluation on the 960 first prep jobs in the safe-policy sample increased its use from 116 to 339 games, with 830 wins compared to 828 before the change.

### Results on evaluation seeds

#### Getting started and collecting cards

On 240 first attempts, the Hard Runner returned with two choices of new card in 239 and won 200 heists. The Medium Runner on the same seeds won 190 and brought home at least one new card in 236. Both pilots started at the Warehouse. Neither pilot represents a beginner.

In a separate simulation, 120 fresh profiles played their newest signature at the highest unlocked security level, favored unowned cards and risked a bonus only when it was the sole new option. All collected eight signatures within **7–11 heists** (median 7). **396 of 441 losses** still earned a new signature. At completion the median profile had cleared III with **two** signatures.

#### Prep and the risk decision

These results cover 120 seeds, all eight signatures and both policies. Each seed chooses one job order. Prep is identical across security levels, so these counts use only level I. Flatlines can end a heist before the second job.

| Job | Safe policy wins | Always risk wins | Bonus when offered and attempted | Mean Runner turns, safe / risk |
|---|---:|---:|---:|---:|
| Test lab | 820/954 | 607/954 | 586/801 (73%) | 2.8 / 3.4 |
| Warehouse | 835/960 | 669/960 | 642/812 (79%) | 2.4 / 3.1 |

Most failed bonus attempts lost the reward to lockdown. Only three of 1,613 attempts to take the bonus ended in a flatline. The safe policy reached headquarters with two pickups in 706 of 960 starts. Always risking it did so in 425.

**Opening grips matter.** In 1,457 second jobs with loot from the first, the Runner played that loot in 688 (47.2%). Removing the opening-grip guarantee on the same deals dropped this to 287 (19.7%). The two copies remain in the deck in both cases. Playing a card includes installing it and does not imply that its ability fired.

#### Headquarters and repeat victories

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

### Reproduce the final comparisons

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
