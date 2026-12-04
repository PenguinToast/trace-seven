# Physical systems · balance pass

## Four new systems · December 3, 2026

The first version of Afterimage gave two extra accesses on a repeat breach. That rarely bought enough tempo to justify giving up cash. On 192 development deals it won 122 finales, against 121 with cash. Paying 2 credits on that same breach lifted it to 133 on those deals. The credits arrive after passing the ice and can pay a steal or trash cost.

I then tested all four systems on **384 new deals**. Each deal played nine times, once for cash and twice per system. Every pair shared the same Runner, Corp, loot, intel, equipment, sideboard and shuffle. The table counts Runner wins in the finale.

| First raid outcome | Stolen hardware | Corp scored the system | Mean turns with a hardware payout |
|---|---:|---:|---:|
| Cash, system disabled | 247/384 (64.3%) | — | — |
| Haven | 265/384 (69.0%) | 232/384 (60.4%) | 2.7 |
| Capacitor | 258/384 (67.2%) | 221/384 (57.6%) | 3.8 |
| Crosslink | 266/384 (69.3%) | 211/384 (54.9%) | 6.5 |
| Afterimage | 256/384 (66.7%) | 213/384 (55.5%) | 2.5 |

Haven cut flatlines from 23 with cash to 12. Crosslink paid most frequently and rewarded checking Archives. Extra cards from Afterimage were easier to reach at Security I, where it won 152 of 192 against 136 for cash. At III it won 104 against 111. Most differences between hardware and cash remain small relative to sampling error. The approximate paired 95% interval for Crosslink was +0.2 to +9.7 percentage points. The other three intervals included zero.

The pilot plays against each of the four Corp factions with each of the twelve Runners, four times at Security I and four at III. It assumes three successful raids with both reports and unrestricted refits. The second and third raids pay cash. The skipped upgrade is removed so only the first site's system can affect the board. A scored system still gives the Runner the safe-exit cash. These comparisons exclude the cost and risk of stealing the system during play. They measure AI finales and cannot estimate a human's chance of clearing a heist.

Run from `game/` and group by `arm` and `id`. The `triggerTurns` column counts turns with a trigger or payout. It excludes passive modifiers such as Haven’s hand size and Capacitor’s rez discount.

```sh
./with-bun bun --no-install --no-env-file heist/systemBench.ts systems signals-confirm 384 > /tmp/heist-signals.csv
```

## Three raids · December 1, 2026

**Does changing the deck pay off?** With Slipstream installed, switching to a run-event sideboard won 96 previously lost finales and lost 52 previously won ones. That is a net gain of 44 wins on 480 matched seeds, or 9.2 percentage points. With cash the same change cost 11 wins. Slipstream triggered on an average of 3.4 turns after the refit, up from 1.8.

| Runner wins on the same 480 seeds | Cash | Slipstream | Workbench | Index |
|---|---:|---:|---:|---:|
| Standard loadout, stolen hardware | 319 | 326 | 336 | 346 |
| Run-event refit, stolen hardware | 308 | 370 | — | — |
| Standard loadout, Corp upgrade | — | 294 | 269 | 288 |

The extra benefit of refitting with Slipstream compared with refitting for cash was 11.5 percentage points. The approximate paired 95% interval was +5.3 to +17.7 points, using the standard error of the per-seed difference in those two changes. Small gaps between the standard hardware and cash remain uncertain.

Two prototypes helped set the payouts. Slipstream originally gave three temporary credits. On separate development deals this often duplicated the money already on Overclock or Trick Shot. Four credits that stay in the pool let a run finance the next play. Workbench originally paid one credit and a card for any install, averaging five payouts per finale. Restricting it to the first program each turn and raising the payment to two credits kept the draw and made the number of programs in the deck matter.

The test uses all 12 Runner/Corp pairs equally at Security I and III. It assumes three successful raids, both reports and the unrestricted sideboard pool. The first job gives cash, stolen hardware, or cash and a scored Corp upgrade. The next two give cash. The skipped upgrade is removed to isolate the first reward. Each seed keeps the same loot and scouted equipment. The standard loadout uses the usual scout-based presets. The refit fills six legal slots from a fixed list prioritizing run events, pins the first card and puts Swift in the lead if earned. These are AI finale results. They exclude the cost of taking a detour to steal the card and the risk of losing a raid.

From `game/`, the following command produces nine rows per seed. Group by `refit`, `arm` and `id` and sum `win`.

```sh
./with-bun node --experimental-strip-types heist/systemBench.ts rewards city-systems-check 480 > /tmp/heist-rewards.csv
```

## Two raids · November 30, 2026 · Edition 12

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

Run from `game/`. Each seed produces one cash finale and two games per system, or one complete heist. The original eight systems produced 17 finale games per seed. An optional last argument sets the starting seed index for parallel batches.

```sh
node --experimental-strip-types heist/systemBench.ts finales final-deal-3 384 > /tmp/heist-finales.csv
node --experimental-strip-types heist/systemBench.ts routes routes-final-1 384 > /tmp/heist-routes.csv
node --experimental-strip-types heist/systemBench.ts fresh fresh-final-1 192 > /tmp/heist-fresh.csv
node --experimental-strip-types heist/systemBench.ts medium fresh-final-1 192 > /tmp/heist-medium.csv
```

The commands exercise the historical two-raid format with the current pilots and cards. Exact November figures require the original revision. The temporary historical policies and raw CSVs are outside the game.
