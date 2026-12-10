# When to show the first advancement counter

The [previous comparison](contests.md) found 48 Corp wins that became losses when the first changed move was an extra advance. These are seeded Hard Skirmish games against a fixed AI Runner. Across 7,396 deals, 311 had this first difference. We replayed all 311, including the 35 that changed to Corp wins.

## Spend the click now or save it for the scoring turn?

Compare the same position, Runner, deal and Corp pilot. In the **wait** branch, withhold ordinary advances whose stated purpose is to install another agenda on the scoring turn. The Corp chooses its best remaining action. This restriction expires at the end of the turn. Necessary advances and scoring tools stay available.

| Positions | Choice | Remote attacked | Stolen that turn | First scored next turn | Next agenda installed on scoring turn | Next agenda scored by turn after | Corp wins |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| All 311 | Advance | 229 | 76 | 221 | 160 | 127 | 189 |
| | Wait | 192 | 64 | 228 | 12 | 11 | 202 |
| 126 needing three advances from zero | Advance | 105 | 27 | 92 | 68 | 51 | 75 |
| | Wait | 71 | 19 | 98 | 8 | 8 | 83 |
| 46 other agendas at zero | Advance | 28 | 5 | 40 | 30 | 24 | 32 |
| | Wait | 24 | 3 | 41 | 1 | 1 | 29 |
| 139 with a counter already showing | Advance | 96 | 44 | 89 | 62 | 52 | 82 |
| | Wait | 97 | 42 | 89 | 3 | 2 | 90 |
| 48 lost wins | Advance | 40 | 16 | 30 | 24 | 17 | 0 |
| | Wait | 35 | 11 | 36 | 3 | 3 | 46 |
| 35 gained wins | Advance | 23 | 3 | 31 | 24 | 20 | 35 |
| | Wait | 17 | 4 | 27 | 1 | 1 | 4 |

A third of the 48 reversals involved an immediate theft. In 11 of those 16 the Runner had installed a card that turn by the time of the steal. Seven had an ordinary install before the first run on the remote. An install on the turn need not have been necessary to get in.

Only five of the 16 thefts disappeared when the Corp waited. In three it defended the same server and the Runner still attacked. In two the Runner passed it up. In 29 of the 48 both choices scored the first agenda next turn. Five of those faster lines lost the newly installed second agenda immediately. In 22 of the 48 a counter was already showing.

This comparison changes both the signal and what the Corp buys with its click. It cannot isolate the effect of information alone. Later choices and random outcomes can diverge. Selecting only the 48 losses strongly favors undoing the move that defined the group.

## Decisions to inspect

* `contests/1/275` — One counter and Seamless Launch already let Send a Message score next turn. The Runner installs Abaasy and attacks either way. Adding Karunā outside Whitespace prevents a game-ending steal. The Corp wins 7–6.
* `contests/1/1128` — The Runner draws, puts Botulus on Ballista and runs twice. Installing Manegarm Skunkworks instead of advancing Vulnerability Audit leaves the Runner at the gate with two credits and no clicks.
* `contests/1/6125` — Boomerang only needs to break the last subroutine on Sleipnir. Regenesis is stolen in both branches. Waiting leaves a click to draw and the Corp wins by flatline two turns later.
* `contests/1/239` — An extra counter buys time to install Superconducting Hub. Scoring it leaves six points and no money. The Runner takes Offworld Office from HQ. Taking a credit on turn 15 helps fund the winning Offworld score on turn 18.
* `contests/1/1916` — With Tocsin and 25 credits, advancing Let Them Dream and using Seamless Launch frees a click to install Above the Law. The Corp scores on consecutive turns and wins. In `contests/1/2110`, Slash and Burn Agriculture already has a counter, and two layers protect the next score.
* `contests/1/363` — Sometimes inviting a costly attack pays. Advancing Project Ingatan behind Palisade leads to scores on turns seven and eight and a win on turn ten. The more cautious Corp loses here.

## Decision rule

Preserve the score this turn and the minimum work required to finish next turn. For a three-advance agenda this usually means install, spend the remaining clicks elsewhere, then advance three times next turn. Consider an extra advance only for a funded second score. If the second agenda can score just as soon from HQ with a known accelerator, leave it there. Avoid rushing a smaller agenda at the expense of a winning one.

The [steal estimate](../../ai/corp/revealRisk.ts) reserves a run click and any steal clicks. It tries up to three draw actions, basic income, a cash event or an install, and a run including Overclock. Installation, bioroid subroutines, gates and the steal compete for the same clicks and credits. A limited breaker can sometimes leave survivable damage or an optional effect unbroken on the last ice.

Sample possible copies in the hidden grip and stack without replacement. Count hands containing both a single-card answer and a working pair only once. Use the best fixed number of draws. The Corp gets the registered lists and its own observations. The Runner can deduce an agenda when the list and public cards rule out all assets and upgrades, without learning its title.

For example, on `contests/0/357` the Runner starts with four credits. Taking one credit and playing Overclock pays all three N-Pot tolls and leaves two clicks for Manegarm. A breaker is optional. Three copies among 31 unseen cards give a 27% chance of one in the three-card grip. The revised Corp keeps Project Ingatan concealed and wins on turn 15.

The [Corp](../../ai/corp/scoreAgain.ts) keeps an ordinary three-advance agenda disguised unless the pair wins or advancing pays immediately. For every optional counter it charges a click and a credit lost to theft, less any first-advance refund. For the first counter on a disguised agenda it adds the cost of losing the scoring opportunity. It discounts the value of the saved click unless the pair wins. Any forecast chance of a game-ending steal vetoes the discretionary advance. Urgent defense and income can still outrank it.

For a winning pair and an ordinary first counter on a concealed three-advance agenda, the model weighs one click gained against six units lost on theft. That includes the advance and its credit, plus the install and three clicks to recreate the opportunity. The estimated chance of an affordable steal must be below 1/7. With a counter already showing, the extra advance risks two units, so the thresholds are 1/3 for a winning pair and 1/5 otherwise. These are heuristic tradeoffs. The chance of **having** an answer can be very different from the chance of **using** it.

## What changed in the 311 games

The revised Corp wins 201, up from 189. It recovers 42 of the 48, keeps five of the 35 gains, and trades two wins for two losses among the other 228. Of the 126 three-advance positions it wins 81. Applying only the risk test without the extra preference for keeping three-advance agendas hidden won 198 overall and recovered 38. A rule that gave extra priority to layering ice when it reduced the risk gained eight wins and lost 11 on a separate 2,466-deal trial. We left that rule out.

The remaining six reversals all kept the early advance. Four ended on a central server. Three scored both agendas and still lost. The next strategic problem is how many points the Corp leaves accessible elsewhere while it funds two scores.

| Deal in `contests/1` | What happened after advancing | Winning steal | Alternative click in the wait branch |
| --- | --- | --- | --- |
| 404 | The Runner stole Send a Message from HQ and used Hermes to return the advanced Project Ingatan to HQ. | R&D | Install Regolith Mining License |
| 603 | Scored both agendas and reached six points. | HQ | Install Doomscroll on R&D |
| 2150 | Scored both agendas on turns four and five. Another Hub brought the Corp to four points on turn 15. | Remote | Draw |
| 4155 | The Runner let Doomscroll fire and stole Let Them Dream in both branches. | Remote | Draw |
| 5223 | Scored both agendas and reached five points. | R&D | Install Mr. Hendrik |
| 6428 | Scored Embedded Reporting, then offered Kingmaking while six points were already scored. | R&D | Play Predictive Planogram |

The [follow-up](pressure.md) revisits all 311 deals and corrects the explanation of deal 404. Nico Campaign would have paid enough to finish the score.

## Two more deals per pairing

We ran every pairing from the [previous study](contests.md#paired-games) on `contests/2/j` and `contests/3/j`. The first series also served for development. We chose the three-advance preference before reviewing results from the second. All 14,792 deals finished in each of the four seat combinations. We reused unchanged paths and checked 23 deals by playing all four combinations directly. Separately, direct reruns of all 311 historical positions agreed on all four outcomes and the near-term attacks, steals and scores.

| Changed seat relative to `ca9d2228` | Corp wins | R&D ran out | New three-advance agendas left at zero | Second scored / installed after scoring |
| --- | ---: | ---: | ---: | ---: |
| Neither | 7,730 | 173 | 11,508 / 11,870 | 802 / 1,185 |
| Corp | 7,719 | 177 | 11,748 / 11,778 | 583 / 912 |
| Runner | 7,731 | 174 | 11,507 / 11,869 | 802 / 1,185 |
| Both | 7,719 | 177 | 11,747 / 11,777 | 583 / 912 |

Count newly installed agendas with a printed requirement of three still on the table at the first decision of the Runner's turn. Include counters placed by effects. The Corp left 99.75% at zero, up from 96.95%. For the last column, track an ordinary install after scoring a previously installed agenda, then check whether the Corp scored that copy by the end of its next turn.

Against the fixed Runner the Corp gained 41 wins and lost 48 in the first series. In the second it gained 36 and lost 40. Changing only the Runner gained four Runner wins and lost five across both. The new Corp conceals substantially more often and scores fewer agendas on consecutive turns. Neither seat demonstrated a win-rate improvement. These repeated matchups do not measure performance against humans.

## Reproduce

From `game/`, point `BASELINE` at `game/ai.ts` from `ca9d2228` and `OLDER` at the equivalent from `0038a2c6`. Use absolute paths.

```sh
./with-bun bun bench/endgames.ts --first-advance
TRACE=1 ./with-bun bun bench/endgames.ts --first-advance contests/1/275
./with-bun bun bench/endgames.ts --contests 2
./with-bun bun bench/endgames.ts --contests 3
```

In the first two commands the Runner is always `OLDER`. Compare `older` with `advance` to identify the reversals. The `hold` branch uses the one-turn restriction. The `current` Corp plays from the beginning and can change the initial install. The last two commands change each seat separately and both together relative to `BASELINE`.

In each historical position `start.risk` forecasts access after one counter. Of 107 positions with a zero estimate, nine still led to a steal on the very next Runner turn in the advance branch. The remaining Corp clicks can change the defenses. The forecast can miss combinations of multiple installs, contingent draws, sacrificing programs to free memory and deliberate sacrifices on outer ice. It approximates ice costs. The Corp assumes a disguise is possible if its list contains any assets or upgrades, even when the Runner has seen them all. It does not predict whether a human will attack. An answer to the second agenda may appear even if the first one was safe.
