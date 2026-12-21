# Who proposes leaving, and what does it cost?

Across 63 main decisions, the updated Runner accessed both servers **21 times, up from two**. It stole four more agendas in total, but six fewer at the originally intended second server. Each policy won 37 games. Six wins changed hands each way.

## What happened before the turn ended?

| Outcome from the same decision | Baseline | Updated |
| --- | ---: | ---: |
| Jack out now | 51 | 18 |
| First run successful | 12 | 42 |
| Accessed a card there | 12 | 41 |
| Accessed a previously unaccessed copy there | 8 | 31 |
| Stole there | 3 | 10 |
| Won on first breach | 2 | 4 |
| Attempted the later goal | 53 | 38 |
| Successful at the goal | 48 | 36 |
| Accessed the goal or won first | 50 | 40 |
| Accessed both, in consecutive runs | 2 | 21 |
| Accessed both or won first | 4 | 25 |
| Accessed first and stole at the goal | 1 | 8 |
| Turns with a later goal steal | 17 | 13 |
| Total agendas stolen at the later goal | 24 | 18 |
| Total agendas stolen anywhere | 31 | 35 |
| Total points gained | 65 | 71 |
| Total credits left | 394 | 460 |
| Won this turn | 10 | 11 |
| Flatlined this turn | 0 | 1 |

At the deciding menu, Updated **explicitly planned both accesses seven times and completed all seven**. The other 14 two-site successes lacked that explicit plan at this menu. Baseline explicitly planned both once and won on the first breach. To count an explicit plan, its displayed sequence must take the current access and then access an original goal. Approaching another ice with a plan to jack out later does not qualify.

For example, at decision 109 of `exit-v1-v1-65a71c927691a8b3b03d` Updated planned to finish R&D and play Legwork on HQ. It spent three of its 13 credits trashing Jackson Howard at R&D and still stole the same three agendas at HQ as Baseline. Their identities were unknown when it committed.

## Where did the later steals go?

Updated continued in 45 decisions where Baseline left. It missed seven agendas Baseline took at the goal on five of those turns. One ended in an immediate win at the first site. The other four gave no points that turn. None of those four had an explicit plan for both accesses.

| Shuffle | Cost or risk at the menu | What changed |
| --- | --- | --- |
| `exit-v1-v1-4731d0f4c9ea538573b8` | Two known pieces of ice ahead on R&D, seven credits and three clicks left. | Updated paid six, saw Hedge Fund and rebuilt its bank. It could no longer fund Baseline's nine-credit HQ route that turn. Both eventually won. |
| `exit-v1-v1-78cb810548b919c51686` | R&D still had two unknown pieces of ice. The remote had an unidentified card with SanSan City Grid behind three rezzed pieces of ice. | Archer trashed Magnum Opus and Corroder and stopped the run. Baseline instead got through to a winning agenda on the remote. Updated lost. |
| `exit-v1-v1-1b37b70de13454a63806` | The current remote held a twice-advanced card. HQ had two unknown pieces of ice. | Updated checked and trashed GRNDL Refinery, then gained credits instead of playing Legwork. Baseline stole two agendas at HQ. Both eventually lost. |
| `exit-v1-reboot-v1-bonus-iris-bonus-bagbiter-1` | HQ had two rezzed pieces of ice. Bagbiter had 36 credits and would lose the rest of his bank on a steal. | After Archives, Updated drew and took Dirty Laundry to another remote. Baseline spent four to pass the ice, lost its remaining 32 on the first steal and got a second agenda. Both eventually won. |

Conversely, Updated left on 12 menus where Baseline continued. At decision 159 of `exit-v1-v1-c8948295b1a55dc6c667`, it left a rezzed Jackson Howard and won immediately at another remote. This was the only added later-goal steal. Both policies would ultimately win the game. The two policies agreed to leave on six other menus.

## Overruling the first choice

Each cell shows the normal choice → the opposite choice on the same menus. The same pilot handles the rest of the turn.

| Overruled choice | Cases | Accessed goal or won first | Agendas stolen anywhere | Turn wins | Eventual wins |
| --- | ---: | --- | --- | --- | --- |
| Baseline Continue | 12 | 4 → 2 | 6 → 0 | 2 → 0 | 6 → 4 |
| Baseline Jack out | 51 | 46 → 23 | 25 → 22 | 8 → 8 | 31 → 33 |
| Updated Continue | 45 | 26 → 34 | 27 → 20 | 9 → 8 | 30 → 28 |
| Updated Jack out | 18 | 14 → 5 | 8 → 6 | 2 → 2 | 7 → 10 |

The 18 updated jack-outs preserved three later steals that forced continuation missed. Forcing also found two immediate wins and three other turns with both accesses. It gained three eventual wins and lost none. The immediate cost of entering a server and the final result can point in different directions.

**The damage risk cut both ways.** In `exit-test-v1-1d7d2362138a47744989` the Runner had four cards, the Corp had 12 credits and a rezzed Dedicated Response Team was in play. The Runner jacked out of R&D and trashed the Team. Forcing it to continue revealed Snare! on the third access. Three damage, a tag and the Team's two damage killed it. Leaving avoided that flatline but the Runner lost later.

In `exit-v1-reboot-v1-reboot-precon-22-reboot-precon-12-1`, completing Archives was safe. The updated Runner then attacked HQ, discarded Plascrete Carapace to break with Faust and went into access with two cards. Two rezzed Response Teams could deal four damage if the run left it tagged. Stealing TGTBT gave it two tags and triggered both Teams. Baseline survived that turn but also lost the game.

## Which decks produced these decisions?

Values show Baseline → Updated. The first four groups make up the 63 main cases. The extra Adam shuffles stay separate.

| Matchups | Shuffles | Menus from baseline / updated paths | Both accesses or first win | Agendas stolen | Eventual wins |
| --- | ---: | --- | --- | --- | --- |
| Reshuffled historical pairs | 343 | 13 / 4 | 1 → 6 | 13 → 10 | 12 → 10 |
| Additional historical Runners | 100 | 1 / 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| Historical Runners from an earlier study | 300 | 6 / 0 | 0 → 3 | 2 → 4 | 2 → 4 |
| Reboot | 870 | 29 / 10 | 3 → 16 | 16 → 21 | 23 → 23 |
| Extra Adam | 506 | 31 / 4 | 2 → 13 | 15 → 13 | 23 → 24 |

In the extra Adam group, Updated explicitly planned nine access pairs and got both in seven. On 30 switches to Continue, it gained two turns with later steals and lost four. One loss came with another steal or a win. Forcing those 30 back to Jack out yielded one extra agenda and one extra win. Forcing Adam's five jack-outs yielded two extra agendas but one fewer eventual win.

All four branches of all 98 decisions finished. The assigned pilot's Runner action keys and game summary matched in every case. This is a small group selected for multi-run plans. It cannot establish a change in overall win rate.

## Selecting the decision

We specified this second comparison before running the new pilot on these shuffles. The [earlier test](../access-pairs/forks.md) sampled only positions where the old Runner wanted to leave. This design also includes new proposals to leave.

For each of the 2,119 [registrations](deals.jsonl.gz), assign one pilot to play the whole game. Use the low bit of the last byte of SHA-256 of `fork-path-` plus the shuffle seed. Zero picks the baseline Runner and one picks the updated Runner. On the assigned pilot's path, select the first movement menu where both Continue and Jack out are legal, the pilot selects Jack out and its itinerary spans at least two visits with at least one final server different from the current site. Keep those other servers as the goals in every branch. Include every qualifier, regardless of the cards accessed later or the result.

This samples each pilot's actual proposals. It can miss disagreements on a path where the assigned pilot continues. The goals come from the assigned pilot and do not have to agree with the other pilot's preferred target.

## Four branches from the same choice

Give both Runners the same menu, seat history, deck counts and seeded variation. Compare the baseline at `970b84768` with the updated policy patch at `4fc6c32d4`. Let each choose freely until the end of this Runner turn. For each, also test what happens when we restrict this prompt to the opposite choice and restore the normal menu immediately afterward. Continuing at this prompt can still lead to another jack-out at the next piece of ice.

After the turn, the pilot assigned to the shuffle resumes in every branch. Keep the original Hard Corp and the study engine throughout. Verify the assigned pilot's entire unforced replay against the independent whole-game record. The alternative pilots never see the concealed cards or the other branch's result.

The [counting rules](../access-pairs/forks.md#counting-results) distinguish the current breach from later runs, include batched Archives accesses and count an immediate winning access without requiring a second trip. A second-target steal requires another run this turn to an intended server. A forced continuation can expose a cost on that shuffle. The result alone cannot tell us what the Runner should have known.

## Reproduce

Prepare `FIXED` and `FINAL` as in the [replay instructions](README.md#reproduce). Run both commands from `game/`.

```sh
python3 bench/access-pairs/fork_report.py --symmetric
python3 bench/access-pairs/fork_report.py --symmetric --stock "$FIXED" --updated "$FINAL"
```

The first command reads the [archived forks](forks.jsonl.gz). The second replays all four branches for each decision and checks the complete records. Add `--seed SEED` to either command for a single case. Use `--all` on the second to look for missing cases across the whole manifest.
