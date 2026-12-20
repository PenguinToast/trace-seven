# Budgeting a complete run

## Paired Hard Skirmish results

Both seats used the Hard policy. Vary only the Runner, comparing `d638f2594` with `98189e286` on the same registrations and shuffles. The updated pilot reads its own card metadata while the rules, projections and Corp are from the earlier checkout. Each paired shuffle has two games. All 7,236 completed. The endpoint is a win against this Corp. The intervals below describe variation across paired deals and do not estimate performance against humans.

| Panel | Shuffles | Previous wins | Updated wins | Gained / lost | Change in percentage points (95% interval) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Reboot | 1,740 | 698 (40.1%) | 712 (40.9%) | 193 / 179 | +0.80 (−1.37 to +2.98) |
| Historical NetrunnerDB, excluding Kit and Adam | 1,878 | 789 (42.0%) | 793 (42.2%) | 174 / 170 | +0.21 (−1.73 to +2.16) |

Neither panel establishes a win-rate gain. Across 1,512 Reboot deals excluding Kit and Adam, wins rose from 586 to 608 (+1.46 points, −0.92 to +3.83). Adam won 82 then 81 of 138. Kit won 30 then 23 of 90. The individual deck samples are small.

### Did the behavior generalize?

The historical panel used whole-route preparation in 1,207 games across 58 of 59 Runner identities. Of 11,049 choices carrying a conditional reach estimate, 5,185 looked one turn ahead and 4,311 looked two turns ahead. There were 1,274 digs and 379 plans with two tools, including 49 with both missing. These are first actions. The plan can change at the next decision. Reboot used the estimate in 1,261 games across all 18 Runner identities.

| Measure | Reboot, previous → updated | Historical, previous → updated |
| --- | ---: | ---: |
| Games with first breaker installed by turn four | 742 → 767 | 717 → 749 |
| Steals on successful runs starting behind at least two ice | 1,521 → 1,582 | 1,089 → 1,180 |
| Same measure, excluding lists with either Cyber-Cypher or Chameleon | 1,386 → 1,444 (1,560 deals) | 1,061 → 1,146 (1,813 deals) |
| Successful runs / attempts behind at least two ice | 3,982 / 5,950 → 4,043 / 6,025 | 3,058 / 5,037 → 3,260 / 5,276 |
| Steals on successful runs starting behind at least two unidentified ice | 447 → 478 | 398 → 397 |
| Layered remote agenda opportunities stolen | 445 / 2,748 → 449 / 2,778 | 364 / 2,628 → 415 / 2,631 |
| Steals on successful runs starting behind zero or one ice | 3,171 → 3,137 | 3,199 → 3,118 |
| Steals from all sources | 4,705 → 4,735 | 4,361 → 4,378 |
| Runner flatlines | 116 → 100 | 211 → 201 |

The two exclusions test dependence on specific declaration effects. They do not isolate any component of the change. Wins without those cards were 659 → 660 and 770 → 775 respectively. The gain in steals on layered runs per 100 games was +3.51 (−1.15 to +8.16) on Reboot and +4.85 (+1.06 to +8.79) on the historical lists. The historical share of layered agenda opportunities stolen rose by 1.92 percentage points (+0.33 to +3.51). An opportunity is a physical remote agenda on a Runner turn when the server was offered as a legal run target. Count it once even if attacked twice. The bot can influence which opportunities occur.

### The remaining strategic problem

In the historical games, 91 additional steals through layered ice came with 81 fewer through light or absent defenses. Another seven steals came outside successful runs. Total Runner points barely changed (9,018 → 9,021). Most of the gain came on servers with exactly two ice (725 → 807 steals). There was no increase against two or more unidentified ice. In historical losses on points, the Runner less often ended with 12 or more credits (259 → 210), but more often ended with fewer than three (194 → 230). In Reboot, the opportunity to contest a final layered score went unused in 392 of 541 such losses, similar to 391 of 534 previously.

Some games also contained many failed attacks on the same revealed defense. In `layers-v1-904c462f06775516b17c`, Surveyor stopped 71 HQ attempts before the Runner won by exhausting R&D. In `layers-v1-39e24e2dc274a32933c7`, Asteroid Belt stopped the Runner 48 times, up from 35. Both games remain in the totals. The change in overall layered success per attempt was uncertain (+1.08 percentage points, −1.69 to +3.54).

These results suggest the next useful comparison is the opportunity cost of a plan. Estimate how many fresh, affordable accesses each first action leaves available before the Corp scores, including repeated low-cost attacks and income that funds the next run. The present search estimates what becomes reachable. It lacks a reliable value for the cheaper accesses that preparation displaces.

## Why saving or running more could both fail

In the [previous Reboot comparison](score-windows.md), 598 games ended in a Runner loss on points. In 156 the Runner still had at least 12 credits. In 174 it had fewer than three. In 95 the Runner already had five or more points when the Corp scored behind at least two ice. It never attacked that remote on the preceding turn in 67 of those games.

For a closer look, sort the 718 baseline seeds with a layered scoring opportunity, shuffle with Python's `random.Random(729)`, and replay the first 180. Verify the winner and decision count against the original games. The observer sees the hidden agenda to measure outcomes. The pilot sees only its seat and the two starting lists.

Of 487 layered opportunities, 150 had an attack and no steal. Ice stopped the first attempt in 113. We could identify the original ice in 112 of those. In 92 it was hidden at launch. In 91 the planner had no finite price for paying to break it. Code gates accounted for 47 of those 91. Of 62 skipped opportunities immediately before a winning score, 39 had a known stop and no quoted way through. This points to preparing the right rig while there is still time to pay for it. A failed probe can reveal the answer, but an attack on the last click often leaves no chance to use that information.

Two replays illustrate different mistakes.

- In `window-held-reboot-precon-16-reboot-precon-7-2`, initiating the run and clicking through both guards would take six clicks. Forcing the install and binding the decoder to the remote earned a steal. The Runner still lost 7–6.
- In `layer-dev-reboot-precon-17-reboot-precon-5-0` on turn 20, breaking every subroutine on a five-layer server gave up five credits from a harmless subroutine. Recognizing the reward lets the Runner use it on a later layer. A reward cannot pay for reaching itself.

In a fresh matched replay, `layer-held-reboot-precon-26-reboot-precon-5-0`, the histories agree until turn three. At five credits facing two unknown layers, the previous Runner attacked immediately. The outer ice trashed Atman and the inner ice stopped the run. The Runner installed Mimic too late. The Corp scored Posted Bounty and went on to win 7–2. The updated Runner installed Mimic first, lost Atman at the same encounter, broke the inner ice, stole the agenda and won 8–3. The two continuations also include later policy differences.

One rejected experiment gave defended HQ more weight. On a reused Reboot panel excluding Adam, it earned 95 more HQ steals but lost 69 R&D steals and 29 remote steals. Runner wins went from 105 to 97 across 266 completed deals. One other deal hit the decision cap. Counting only attacks or steals on the preferred server would have made this change look successful.

## What the planner can infer

- Compare paying for a steal on the whole server with taking a draw, searching, installing or gaining credits. Allow preparation for a vacant remote that the Corp could use next turn. A current scoring opportunity can expire while a reusable rig remains valuable.
- Draw possible unknown ice from the registered mix without replacement. Respect revealed identities and remembered copies. Try different rez choices with one Corp bank, including passing on the outer ice to save for an inner stop. Track credit and click costs in order, limited-use breaks, grip, the highest opening bank needed along the way and what remains to pay for the agenda.
- Estimate draws without knowing the stack order. A pair of missing tools can be valuable even when neither alone opens the server. Compare paid searches with uncertain draws and include scheduled income. Count a server-restricted breaker's coverage at one site.
- Keep the goal of a play or ability through payment. Rank the legal targets for that copy by the relevant card effect. A server declaration, an ice subtype, a bypass target and a searched title can all use the same goal. Fix a hypothetical subtype before evaluating hidden assignments. Replan after the first move.
- When the Corp threatens to win, weigh a central attack by the chance of finding a different affordable winning agenda. With a single unidentified remote card, an ambush and a game-winning agenda are mutually exclusive. Consider the risk when either side could win on that card.

The [choice tests](../tests/ai/historicalBreakers.test.ts), [multi-turn tests](../tests/ai/routeHorizon.test.ts), [route tests](../tests/ai/remoteOdds.test.ts) and [funding tests](../tests/ai/runFunding.test.ts) include changing legal menus, two different physical copies, reversed stack order, one-use breaks, restricted money, effects that require several tools and cases where no amount of saving opens the site.

### Limits

The full-route preparation search looks ahead through two more turns, tries up to two of four promising tools per server, and considers up to four extra draws. It uses approximate future income and clicks. The defense estimate uses representative rez choices and usually six or eight assignments for large pools. It falls back to the existing estimates above five unidentified layers or if the registered counts cannot explain the board. It does not search every possible Corp response. The odds of drawing tools and of reaching a payable steal with a particular rig are separate quantities. Neither is a probability of winning the game.

Existing card-specific rules, prompts and cost estimates remain. An effect without usable semantics may receive only a fallback estimate. Adding metadata extends the shared search only when the effect fits an existing operation.

## Reproducing the comparisons

### Reboot

Run in the baseline game directory. Set B and R to the absolute paths to `ai.ts` in the baseline (`d638f2594`) and updated checkouts. Keep the engine and Corp fixed. Each pilot plays six shuffles of every preset pairing and the expansion pairings. Use `layer-dev` and one shuffle for the separate development set.

```sh
for pilot in "$B" "$R"; do
  export CORP_PILOT="$B" RUNNER_PILOT="$pilot" REBOOT=1
  ./with-bun bun --smol bench/historicalSkirmish.ts 6 layer-held
  DECKS=bench/rebootExpansion.json ./with-bun bun --smol bench/historicalSkirmish.ts 6 layer-held
done
unset REBOOT
```

### Historical layered defenses

Prepare the [earlier four public NetrunnerDB panels](score-windows.md) from the archived download. In the updated game directory, pass them in order to the same selection script.

```sh
python3 -B bench/nrdbIce.py /tmp/tour/pool /tmp/effects /tmp/pressure /tmp/repeat \
  /tmp/ice.jsonl /tmp/confirmation.jsonl /tmp/window-main.jsonl /tmp/window-adam.jsonl > /tmp/layers.jsonl
shasum -a 256 /tmp/layers.jsonl
```

The file SHA-256 is `84bf4861668c3da17a83bffa0319b2b69dc73bf40435a17b5860f119164e743f`. This panel excludes 36,572 earlier registrations, 174 local fixtures, their near-duplicates, Adam and Kit. Shared copies must total less than 80% of the mean deck size, regardless of identity. The same rule applies between all selected decks. Retain the 55-card maximum, three-breaker and eight-ice minimums. Publication years differ by at most one. The full archive had already been smoke tested. These lists, pairings and shuffles were held out of planner tuning.

Make two passes over all 33 Corp and 36 Runner strategy labels in the public index. Skip pairings when no more eligible matches can be found. There are 1,878 deals with 3,756 different lists from 72 Corp and 59 Runner identities. Of the selected strategy pairs, 840 have two matches and 198 have one. Every Runner label and 31 Corp labels appear. No eligible match remains for the no-ice or net-damage-grinder labels. These groups overlap. A group name reflects the deck's contents and need not describe the way the pilot played it.

Set B to the absolute path to game/ai.ts from `d638f2594`, R to the updated pilot and play both against B as Corp from the baseline checkout.

```sh
CORP_PILOT="$B" RUNNER_PILOT="$B" ./with-bun bun --smol bench/nrdbTour.ts play /tmp/layers.jsonl > /tmp/layers-b.jsonl
CORP_PILOT="$B" RUNNER_PILOT="$R" ./with-bun bun --smol bench/nrdbTour.ts play /tmp/layers.jsonl > /tmp/layers-r.jsonl
```

The primary endpoint is the paired change in Runner wins. Join by seed and use paired_interval in nrdbHoldout.py for the paired 95% score interval. The supplementary observer assigns each run its server, ice count and unknown count at the start. Redirected runs keep their starting category. A hidden layer here is unrezzed and unidentified. Register ice stops, the source ice's original position counted from the outside, and steals following a success. Some steals happen outside a run. A server with at least two pieces of ice is counted as layered even if no ice is rezzed. Attempt counts and the servers attacked can change with the pilot. Compare steals per game as well as success per attempt. Secondary intervals resample whole matched games 10,000 times. Estimates by deck group are exploratory.
