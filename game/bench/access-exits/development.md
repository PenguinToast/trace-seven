# Which earlier attacks did the Runner keep?

**The Runner accessed both servers more often but won two fewer games.** These are the [same 101 positions used in development](../access-pairs/development.md). The [new comparison](forks.md) selects positions separately.

The original Runner at `4cc86b8b4` jacked out at every one of these menus. We kept its choice of later targets and used the same engine and Corp at `e54f24719`. From identical views, memories and action histories, the Runner from the first update (`6bf3ee631`) or the new update (`4fc6c32d4`) played the rest of the turn. The original Runner resumed afterward.

The first run is the one already underway. Both accesses require cards from different servers on separate runs that turn. We count the card's origin even if a run on Archives leads to HQ.

| Outcome across 101 positions | First update | New update |
|---|---:|---:|
| Jacked out at this menu | 57 | 6 |
| Accessed a card on the first run | 37 | 87 |
| Accessed an original target on a later run | 80 | 61 |
| Did both | 24 | 51 |
| Did both or won on the first breach | 25 | 58 |
| Steals on the first run | 3 | 18 |
| Steals at an original target on later runs | 45 | 35 |
| Total steals that turn from this menu onward | 53 | 59 |
| Points gained that turn from this menu onward | 103 | 112 |
| Won that turn | 21 | 22 |
| Won eventually | 62 | 60 |

Three losses became wins and five wins became losses. The positions were selected for an earlier Runner's decision to leave. These outcomes don't estimate how often the update helps in ordinary play.

## Did the Runner plan both runs?

All 21 explicit plans to access a card and run again produced the same actions as before. Sixteen reached both sites, including the Clearinghouse and Tailgate example. Of the remaining 35 pairs under the new update, 34 began with an ordinary Continue and one with a plan to leave farther in. [Adam](../access-pairs/detour.md) still avoided the unaffordable detour and won 7–1 on turn 8.

## When leaving mattered

All six remaining jack-outs led to a card at an original target. When we offered only Continue at that menu and restored normal choices afterward, three of six still reached the target. Both target steals survived. Only one game changed winner.

- In `multirun-proof-v1-reboot-precon-22-reboot-precon-9-1` at decision 314, the Runner was tagged with one card left in grip. It left Archives, trashed Dedicated Response Team in Server 16, returned to Archives for three credits and won by stealing NAPD Contract at HQ. Forcing Continue flatlined it immediately.
- In a separate **unforced** replay of `multirun-proof-v1-reboot-nbn-reboot-precon-6-2`, both Runners planned to pass Wraparound at HQ and then leave. At decision 489 the first Runner followed through, spent eight of its ten credits to reach R&D with R&D Interface and won by stealing Project Beale. The new Runner paid four to finish the HQ run, then paid four to run HQ again. It saw Ice Wall twice and lost two turns later. The ice was rezzed and the costs were visible. The location of the winning agenda was unknown.

## Time to choose on identical menus

In addition to these 101 movement decisions, we sampled 917 varied menus from the [same public deals](../sequences/deals.jsonl.gz). We took 12 evenly spaced games from each of the NetrunnerDB and Reboot panels and up to 40 evenly spaced menus per game. That yielded 712 actions, 184 movement decisions and 21 start-of-turn windows. The original Runner made all the choices leading to these menus. Two menus occur in both samples.

We timed `af0941e01`, which includes the second update and the fix for repeated encounters that only earn credits. It predates the fix for the Corp repeatedly reinstalling the same card during access. Each cell is the **median / 95th percentile in milliseconds** across menus. Elapsed time includes waiting for the CPU. Thread CPU counts only time on the thread running the decision. Process CPU also counts work on other threads, including compilation and garbage collection.

| Menus | Time | Original | First update | `af0941e01` |
|---|---|---:|---:|---:|
| 917 varied | Elapsed | 0.93 / 5.14 | 1.11 / 9.64 | 1.12 / 9.58 |
| 917 varied | Thread CPU | 0.93 / 5.12 | 1.11 / 9.54 | 1.13 / 9.53 |
| 917 varied | Process CPU | 0.98 / 6.19 | 1.18 / 11.02 | 1.22 / 11.87 |
| 101 exits | Elapsed | 1.59 / 4.67 | 2.54 / 15.79 | 3.17 / 22.73 |
| 101 exits | Thread CPU | 1.59 / 4.66 | 2.54 / 15.73 | 3.17 / 22.31 |
| 101 exits | Process CPU | 1.73 / 5.58 | 2.71 / 22.14 | 3.48 / 22.32 |

The two updates took similar time on the varied menus. The check before jacking out added more work on the 101 exits, where the slowest menu took a median 70.09 ms.

We used Bun 1.4.4 on an Apple Silicon Mac after the match batches and test suite finished. The one-minute system load average fell from 39 to 25 during the trial. We warmed up all three Runners on every menu and rotated their order across three measured passes. We used the median per menu to reduce the influence of scheduling delays. This measures only `decide()` on a copy of each seat input. It excludes projection, applying the move and the UI.

To reproduce the selection and timing, run the [script](timing.mjs) from the repository root.

```sh
study=$(mktemp -d)
for rev in e54f24719 4cc86b8b4 6bf3ee631 af0941e01; do
  mkdir "$study/$rev"
  git archive "${rev}:game" '*.ts' '*.mjs' '*.json' | tar -xf - -C "$study/$rev"
done
script=game/bench/access-exits/timing.mjs
bun "$script" collect "$study/menus.gz" "$study/e54f24719" "$study/4cc86b8b4"
BUN_JSC_numberOfDFGCompilerThreads=1 BUN_JSC_numberOfFTLCompilerThreads=1 \
  BUN_JSC_numberOfGCMarkers=1 bun "$script" time "$study/menus.gz" \
  "$study/4cc86b8b4" "$study/6bf3ee631" "$study/af0941e01"
```
