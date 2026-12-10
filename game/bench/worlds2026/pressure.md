# Scoring under pressure

The [first-advance study](concealment.md) left six of 48 reversed Corp wins unresolved. A safe remote can still be a bad place to spend the next click. Budget for what the Runner can reach elsewhere and what they can do with the steal.

## What changed in Hard Skirmish

* With a score on the table, [reserve the money for the remote](../../ai/corp/icePlacement.ts). Compare an optional layer on HQ or R&D with the same central before installation. Price a whole Runner turn, including multiple accesses, the install cost and the non-agenda leaving HQ. Required advances take priority. Reconsider the reserve [during a run](../../ai/corp/scoring.ts) when there’s no ordinary run left or every affordable breach wins.
* Before committing to a remote, consider reinforcing HQ even with clicks left. Estimate winning steals across servers before and after the install. On the last click, [compare keeping a card in HQ, drawing and taking a credit](../../ai/corp/hqCover.ts). Weight possible draws by the remaining copies in R&D. Keep a credit that closes the route or a layer that prevents a greater risk on R&D.
* [Combine accelerators](../../ai/corp/mirrormorph.ts) if the Corp can pay for the whole score now. Nanomanagement and an installed Bass each net one click. For Mirrormorph they are different actions. Two copies of Nanomanagement are the same action. A credit, an install and the first operation can earn a restricted advance before the second operation. Count every operation spent when planning how many cards stay in HQ.
* Keep the ordinary three-advance score concealed. If an extra advance creates a second scoring window, check for both a steal and a return to HQ. A Runner with Hermes can take a different agenda and erase the counter. Use the largest of the separate estimates, since each spends the same turn. The Runner can [choose between removing the last ice and returning the suspected agenda](../../ai/runner/choices.ts) according to the clicks left and the likely payoff.
* Treat grip as a resource. The Runner may spend clicks drawing, then absorb plain damage or the tag and damage from Doomscroll. Reserve cards for strength increases and reactions to a nonwinning steal. Shared income can fund an install or run the Runner couldn’t otherwise make.

## Human replay decisions

Eight more fixed Hard games finished between 8:42 and 10:23 am Pacific on December 10, 2026. The Corp lost all five, four on HQ and one on R&D. Across those games humans stole 12 agendas from HQ, two from R&D and one from a remote. The Runner won two of three.

On the recorded menus, the changes for deployed agendas alone made no difference. Adding the decisions about HQ and combining accelerators changed nine Corp choices in the four HQ losses. They are separate observations. For example, two consecutive credit clicks were both chances to start the same score.

We also branched at the **first** changed decision in each game, using the recorded Runner actions where legal and the previous Hard pilot for new choices. All four control branches reached the original winning turn. We stopped at the end of that turn or an earlier win.

| First change | Result through the original losing turn |
| --- | --- |
| Install Afshar on HQ on turn 19, even though four ice are already there | The Runner has five points after turn 20. The Corp still has only one. |
| Install Anemone on HQ on turn five | On turn six Mirrormorph scores Architect Deployment Test using Bass and Nanomanagement. The Runner still steals Méliès City Luxury Line on turn seven. The score is 2–5. |
| Keep Tithe and draw on turn seven | HQ no longer contains just Orbital Superiority. The Runner misses and stays at six. |
| Draw on turn 13 with winning points in HQ | The Runner steals Project Ingatan from R&D and wins on turn 14, five turns earlier. |

These are simulations of decisions, with no estimate of human responses. Starting the Mirrormorph case one turn later still scores the agenda but loses on turn seven. Three games continued past the original loss. None of the four branches established a Corp win.

Including the [previous 79 games](contests.md#what-human-opponents-did) gives 46 with the Corp AI and 41 with the Runner AI. We restored the played branch and matched all 8,935 recorded AI menus. Both pilots remembered the actions actually taken. Thirteen choices matched multiple actions with the same memory effect. The previous pilot already differed from the recorded moves on 44 menus.

| AI seat | Recorded wins | Decisions reviewed | Choices changed from `9631cf39` | Games affected | Recorded losses affected |
| --- | ---: | ---: | ---: | ---: | ---: |
| Corp | 11 / 46 | 4,329 | 36 | 18 | 16 |
| Runner | 9 / 41 | 4,606 | 4 | 3 | 2 |

In one Runner loss the AI stole from HQ on its last click and returned Sleipnir from R&D. The human scored Send a Message on the next turn. The revised Runner chooses the facedown card with one counter. Its title was hidden from the pilot. Almost all the other Runner choices are unchanged.

### Which human installs did Hard check?

For each new handle, take the first ordinary AI Runner action menu with clicks left and exactly one unidentified card in that remote's root. Count a run on the server that turn even if the Runner never reached the card. Only the retrospective count of actual agendas uses the Corp's view.

| First observation | Cards | Expected agendas from the AI's estimates | Actual agendas | Servers run | Agendas on servers run |
| --- | ---: | ---: | ---: | ---: | ---: |
| Advanced | 26 | 25.7 | 21 | 17 | 13 |
| Unadvanced, with ice | 120 | 56.1 | 50 | 39 | 16 |
| Unadvanced, without ice | 70 | 2.7 | 6 | 2 | 0 |

Across 72 cards the model gave less than a 10% chance of being an agenda, it expected 1.36 agendas in total and there were seven. Across *all* 216 cards it expected 84.5 and there were 77. A blanket increase would worsen the overall estimate. In this small sample the model was too certain at both extremes.

We tested prioritizing one affordable check on a lone unadvanced card behind at most one credit of known ice. The Corp list had to contain a short agenda the Runner could pay to steal. That added 18 unique targets on the recorded menus. Only one was an agenda. On 1,200 development deals it gained 85 Runner wins and lost 89. We left it out. One more promising clue is what can legally share a server with a known upgrade. In a separate missed attack, six of nine possible copies left after applying the region restriction were agendas, and the model estimated 0.04%.

## The six remaining deals

The Runner stays fixed at `0038a2c6`. The Corp plays each game from the beginning. An early change can prevent the original position from arising.

| Deal in `contests/1` | Corp–Runner | What happened |
| --- | --- | --- |
| 404 | 7–2 | Adds Manegarm Skunkworks before icing R&D. The previous loss followed a steal from HQ that let Hermes return Project Ingatan. Nico Campaign would have paid for the score. |
| 603 | 4–7 | Chooses Nico Campaign over early HQ ice. The Runner wins from R&D. The isolated change to damage estimates won here. |
| 2150 | 4–8 | Unchanged. With five cards left in R&D the Corp starts offering agendas behind a payable remote. |
| 4155 | 7–5 | Draws instead of advancing Let Them Dream behind Doomscroll. Remote steals fall from five to three. |
| 5223 | 5–7 | Unchanged. At five points each, the Runner can run HQ, clear a tag, run R&D and still pay a click for Méliès. |
| 6428 | 8–5 | Installs Unsmiling Tsarevna on HQ before scoring. In the previous position the second payout from Nonequivalent Exchange also helped fund a remote steal. |

Across all 48 original losses the Corp gains those three wins but gives back nine. Only one of the nine first differed by newly choosing the discretionary advance. Starting both pilots at the exact original decision also gives 42 wins for the previous Corp and 36 for the revised Corp, though some individual outcomes differ. They choose the same action in 33 of 48 positions. The previous Corp advances in six and the revised Corp in four. Against the revised Corp the Runner attacks the remote in 35 and steals in 12. The Corp scores that copy next turn in 34.

| Historical cohort | Deals | Previous Corp wins | Revised Corp wins |
| --- | ---: | ---: | ---: |
| Early advance lost a win | 48 | 42 | 36 |
| Early advance gained a win | 35 | 5 | 12 |
| Original pilots both won | 154 | 152 | 137 |
| Original pilots both lost | 74 | 2 | 10 |
| Total | 311 | 201 | 195 |

The revised Corp gains 21 and loses 27 in this selected group. Several reversals involve the alternative to advancing. On deal 2711, it spends the click on R&D instead of the remote. On 3053 and 1766 it installs HQ ice instead of playing an operation. None of those clicks shows a new counter.

## All deck pairings

We tried individual changes on `plan/0`. On 1,849 deals the rule for optional central ice during a score gained 69 Corp wins and lost 43. The improvement came mostly from declining an install that would do little. In deal 2568 the Corp used the spare click for the second advance needed on The Basalt Spire and won next turn. In 1823 omitting a second Ping let the Runner win from R&D after stealing from the remote. On 2106 the previous Corp declined to spend three credits on Maskirovka on the last click of the Runner's turn. Changing only the rez decision prevented a winning HQ theft and led to two scores.

The full comparison uses another deal per pairing, `contests/4/j`. Both versions get the same lists, engine and initial deal. All games finished. We reused unchanged paths and checked 16 deals by running all four combinations directly. The HQ refinements were made during this comparison, using the human replays and separate development games.

| Changed seat relative to `9631cf39` | Corp wins | Runner wins | R&D exhausted | New three-advance agendas left at zero |
| --- | ---: | ---: | ---: | ---: |
| Neither | 3,925 | 3,471 | 88 | 5,762 / 5,773 |
| Corp | 3,965 | 3,431 | 88 | 5,796 / 5,805 |
| Runner | 3,892 | 3,504 | 87 | 5,777 / 5,788 |
| Both | 3,939 | 3,457 | 85 | 5,806 / 5,815 |

Against the fixed Runner, the Corp gained 264 wins and lost 224, moving from 53.07% to 53.61%. When both Corp pilots scored at least once, the first score came earlier in 97 games and later in 59. Before the HQ and accelerator refinements the net gain was 30 wins. Against the fixed Corp, the Runner gained 86 wins and lost 53. Against the revised Corp it gained 78 and lost 52.

We replayed the losing branch of all 488 games in which the change of Corp switched the winner. For losses on points, take the place the Runner actually accessed on the last steal. A run on one server can breach another.

| Deciding loss | Previous loss became a win | Previous win became a loss |
| --- | ---: | ---: |
| HQ | 106 | 73 |
| R&D | 99 | 104 |
| Remote | 48 | 34 |
| Archives | 5 | 7 |
| R&D exhausted | 6 | 6 |

The table excludes games lost both ways, even if the deciding server changed. These are small gains on repeated lists against fixed opponents. They do not establish a higher win rate against humans. The Corp still estimates optional defenses on each central separately while scoring. It can miss a cheap second run or the value of keeping the top of R&D unchanged. The damage forecast covers only some ways of letting subroutines fire. It cannot predict whether a human will contest a particular remote.

## Reproduce

From `game/`, set `BASELINE` to the absolute path to `game/ai.ts` at `9631cf39` to compare each seat and both together.

```sh
./with-bun bun bench/endgames.ts --contests 4
TRACE=1 ./with-bun bun bench/endgames.ts plan/0/2106
```

For the 311 historical cases, use `BASELINE` at `ca9d2228` and `OLDER` at `0038a2c6`.

```sh
./with-bun bun bench/endgames.ts --first-advance
TRACE=1 ./with-bun bun bench/endgames.ts --first-advance contests/1/4155
```

`fromDecision` switches to the new Corp at the first differing advance. `current` changes the Corp from the start. In the four-seat comparison, `lastSteal` records the origin of the last stolen card even if the attack was redirected.
