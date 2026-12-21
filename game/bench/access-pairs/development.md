# Revisiting 101 decisions to jack out

We used the [earlier 1,830 deals](../sequences/deals.jsonl.gz) to develop the Hard Runner. In 48 NetrunnerDB games and 53 Reboot games, the previous Runner jacked out during movement to pursue an objective at another server. We took the first such choice per game. **These positions informed the update.** The [separate comparison on new deals](forks.md) uses the same selection rule.

We replayed the [original games](../sequences/README.md) with the engine and Corp at `e54f24719` and Runner at `4cc86b8b4`. We matched the Runner's full action history and the winner to the earlier results. At the selected menu we checked that the Runner's view, memory and prior choices agreed in both branches. One branch used the updated Runner for the rest of that turn. Both then used the previous Runner to finish the game.

## Did the Runner keep both accesses?

An original target is any other server the previous plan named. Each access count below requires accessing at least one physical card. This includes automatic accesses in Archives. The first run is already in progress. A later access requires another run that turn.

| Updated choice at the fork | Positions | Access on first run | Later access at original target | Both |
|---|---:|---:|---:|---:|
| Jack out now | 57 | 0 | 50 | 0 |
| Approach another piece of ice, then leave or get stopped | 5 | 0 | 5 | 0 |
| Plan to access and run again | 21 | 21 | 16 | 16 |
| Continue without a plan for the next run | 18 | 16 | 9 | 8 |
| **Total** | **101** | **37** | **80** | **24** |

In all 16 planned pairs that reached both sites, the later server was a target of **both** Runners. Of the other five, one switched from HQ to R&D, one returned to HQ as its plan allowed, and three ended the later run without an access. Across the 21 positions, the first runs yielded seven trashes and no steals. The later runs yielded 15 steals, up from 14. All three steals on the first run came from the 18 ordinary continuations.

From the choice to the end of the turn, the updated Runner accessed an original target less often (91 → 80), yet stole 45 agendas there in each branch. Across all servers, steals rose from 46 to 53 and points earned rose from 89 to 103. Same-turn wins rose from 18 to 21. Eventual wins rose from 58 to 62, with seven gains and three losses. These selected replays don't isolate a planning change or estimate the Runner's overall win rate.

## Two ways to stay in the run

- On turn 11 of `multirun-v1-7bbaa68c06d00b4a67e1`, the updated Runner paid three to trash a known Clearinghouse with four advancement counters. That left six credits. It revised its plan, skipped Server 5 and gained two credits to play Tailgate and get through Syailendra and Palisade. It arrived at HQ with zero credits and stole Above the Law. The previous Runner stole the same agenda but left Clearinghouse installed.
- Against Gandiva in `multirun-proof-v1-bonus-gandiva-bonus-bagbiter-0`, the updated Runner stayed on Server 6, trashed Project Genesis and spent three clicks gaining credits. The previous Runner left for Legwork at HQ and saw four pieces of ice. The updated Runner skipped that attack and went on to win. [Adam's detour](detour.md) also disappeared without a plan for two accesses.

## Decision time

We timed only `decide()` on copies of the 101 initial movement menus, alternating Runners in one Bun 1.4.4 process. After two warm-up passes we took each menu's median over four measurements. CPU time includes all process threads. The machine was under heavy load during this comparison.

| Milliseconds per menu, previous → updated | Median | 95th percentile | Maximum |
|---|---:|---:|---:|
| Process CPU | 2.36 → 4.74 | 8.95 → 34.34 | 11.20 → 63.07 |
| Elapsed time | 2.41 → 6.56 | 9.21 → 67.78 | 17.26 → 95.13 |

These timings exclude the later decisions, including any replanning after access.

## Where more accesses failed to help

We also replayed 384 whole games from that earlier manifest against the same fixed engine and Corp. We sampled 16 deals per historical deck group and eight per Reboot Runner deck. The final update won **175 games versus 179** with the previous Runner. Twelve deals turned into wins and sixteen into losses. Despite 70 more logged accesses, the new Runner stole six fewer agendas.

This check caught a problem with the value of leaving a remote uncontested. Compared with certain defeat, a blind central run could look good enough to displace a remote attack through unpriced ice. In one position the Runner estimated a 47% chance of an affordable winning agenda if it got through the last layer. It estimated just 12% for the R&D steal. Correcting the comparison kept it on the remote, where it won. That choice has costs elsewhere. On another deal a switch to HQ would have won and the Runner stayed on R&D. Both examples were used during development. See the [new match sample](matches.md) for the independent win-rate comparison.
