# Physical systems · balance pass

November 30, 2026 · Edition 12

The initial board-card pass tested steals, trashing, scoring, and opening routes. It left two questions open. Is a particular stolen card worth giving up 3 credits and sometimes adding ice? Can a Runner actually earn it before the job ends?

## What happened at the table

These are first-person decisions from projected Runner views against the usual Corp pilot. They exercise the mechanics and the decisions. They are too few to estimate how beginners perform.

- **Zahya vs NBN, first heist.** I opened with Sure Gamble and ran Warehouse’s faceup Switchboard. At threat 0, 3 credits bought passage through N-Pot. I still had time to breach Archives and HQ on turn one. In Lab I installed Makler after the first R&D breach, spent my last credits to steal the twice-advanced Index, then rebuilt my bank to finish the job. Both centrals gained a guard in the finale. Overclock let me trash Salvage on the first HQ breach. Docklands Pass and Switchboard made HQ tempting, but once I reached 4 points N-Pot demanded all three breaks. I’d equipped Makler and Carmen, leaving me to lean on Boomerang and Mayfly for code gates. I reached 6 points on turn 11, exhausted my stack, and flatlined on turn 20 at 6–6 against Blackout. Extra access still needs a sustainable route.
- **Padma vs HB, Technician.** I used Mutual Favor and Rigging Up to get Unity installed, then made the first R&D breach. I could finish on the next turn. I installed Pressure Spike instead, funded a Jailbreak on HQ and paid 3 to trash Voltage. The extra HQ access also found an agenda. I reached R&D again on turn four with one credit left and both reports. A contract has a real tempo cost even without a countdown.
- **Zahya vs Weyland, Dockworker.** Archives revealed Tree Line, so I knew both HQ’s guard and the next class in the Relay rotation. After paying the contract trash fee, a successful run let Mutual Favor install Sang Kancil. On turn two I saved two clicks for HQ and R&D and finished on the last click. I replayed the last choice after accidentally selecting Tailgate, which runs HQ. This was a feasibility check, not a blind win-rate observation.

## What changed during tuning

Switchboard and Index both triggered regularly and still trailed cash. They now pay 2 credits at breach in addition to the extra access. This money can pay a trash fee but cannot fund the ice already encountered. I reduced the pilot’s incentive to tunnel on these breaches with an already healthy bank.

Perimeter originally gave 2 credits for the first remote run, including open assets. Across 384 development deals (`confirm-systems-1`), the original won 254, a flat 1 credit won 216, and a flat 2 on protected remotes won 243. Cash won 218. The shipped version won 222. It gives 1 per ice, up to 2, and stays ready through open remotes. On another 384 deals (`unseen-hq-2`), it won 248 vs 268 for the original and 219 for cash. This leaves a reason to use Salvage against many open assets.

Express and Salvage now cost 2 to trash as finale upgrades. A 2-credit Voltage and Perimeter also got tested. The pilot trashed those whenever it had the chance (289/291 and 295/298 games with an offer), erasing too much of the pressure from guarded servers. Both stayed at 3, as did every contract. The Corp’s Ghost Probe refund increased from 1 to 2. At 1 it tied cash on the second development set even with the effect firing on most deals.

## Last comparison on new deals

Each row covers the **same 384 finale seeds**. The cash comparison won **243/384**. Each figure is Runner wins, so a smaller number in an upgrade column means a more dangerous Corp. “Before” uses the corrected Runner pilot with the old card values. The final pilot also budgets for the new effects. This compares playable versions of the rules and their policy, not individual numeric parameters in isolation.

| System | Hardware before | Hardware now | Corp upgrade before | Corp upgrade now |
|---|---:|---:|---:|---:|
| Switchboard | 214 | 248 | 193 | 193 |
| Index | 213 | 244 | 200 | 200 |
| Voltage | 244 | 244 | 195 | 195 |
| Salvage | 243 | 243 | 201 | 208 |
| Express | 238 | 238 | 201 | 210 |
| Perimeter | 269 | 245 | 193 | 193 |
| Backup | 246 | 246 | 214 | 214 |
| Ghost Probe | 260 | 260 | 206 | 190 |

The spread across hardware narrowed from 56 to 22 wins. Small gaps around cash are inconclusive. For example, new Index turned 61 cash losses into wins and 60 cash wins into losses. The enemy plan mattered on some deals. Salvage won 37/54 against Skunkworks versus 33/54 for cash, and 30/57 against Fortress versus 35/57 for cash. These small slices are leads for future tuning.

The benchmark uses all three Runners against all four Corps at Security I and III. It forces two successful jobs with fixed loot, equipment, sideboard and both reports. Only the first site changes. The second pays cash, and the skipped upgrade is physically removed from every board. A stolen system still costs the first site’s cash and adds the normal Security I HQ guard. A scored system still grants cash. This isolates the finale payoff. It deliberately excludes detour risk and hardware pairs. The CSV’s trigger-turn count tracks once-per-turn flags only. Zero there says nothing about passive effects such as Voltage. “Offered” counts games with a legal trash action for that upgrade.

## Whole heists

On 384 other maps with ordinary job outcomes, the previous build won 166, the tuned build won **217** (116/192 at I and 101/192 at III). First-job steals rose from 18 to 229. First-job losses also rose from 21 to 53. These figures include the changes to the pilot. They do not measure the effect of card text alone.

Half the maps started with a contact’s physical upgrade. The old pilot earned 0/192, because it filtered out the contract lane. The revised pilot earned **129/192**. Dockworker is still the riskiest detour. All four contracts still ask for a successful job after trashing the upgrade.

| First contact | Earned | Cash exit | Job lost |
|---|---:|---:|---:|
| Courier | 42 | 1 | 5 |
| Technician | 23 | 18 | 7 |
| Dockworker | 27 | 4 | 17 |
| Fence | 37 | 6 | 5 |

A separate 192 first heists all started Warehouse with Docklands Pass, then split evenly between Lab and Evidence. The old hard pilot won 110, the new hard pilot won 128, and medium won 109. The hard pilot took Switchboard on every opening. The medium pilot took none. This makes the opening a good teaching case and a weak measure of human difficulty. All three use a competent loadout chosen from scouted reports. I did not adjust global starting credits or turn limits on this evidence.

## Reproduce

Run from `game/`. Each seed produces 17 finale games or one complete heist. An optional last argument sets the starting seed index for parallel batches.

```sh
node --experimental-strip-types heist/systemBench.ts finales final-deal-3 384 > /tmp/heist-finales.csv
node --experimental-strip-types heist/systemBench.ts routes routes-final-1 384 > /tmp/heist-routes.csv
node --experimental-strip-types heist/systemBench.ts fresh fresh-final-1 192 > /tmp/heist-fresh.csv
node --experimental-strip-types heist/systemBench.ts medium fresh-final-1 192 > /tmp/heist-medium.csv
```

The commands reproduce the shipped columns. Before numbers and discarded prototype rules are recorded here for comparison. The temporary historical policies and raw CSVs are outside the game.
