# When Hard Skirmish runs out of R&D

The Corp often had the points it needed in HQ. The Runner sometimes had the cards to get there. Waiting can be correct for the Runner if the Corp can't score or flatline it in time. To check for missed opportunities, we counted who won and how, then changed one seat at a time.

## What stalled

The [split-run study](split-runs.md) counted 121 exhaustion losses. We repeated the 5,046 deals from public lists with both Hard pilots from `c2dc148c`. There were 103 exhaustion losses, 4,942 other finishes and one unfinished game. We left the 18 exhaustion losses on private replay pairings out of this comparison. These were simulated games. In the [earlier human sample](steal-risks.md), all 40 losses in 56 games against the Hard Corp ended on stolen points.

In the 103 exhausted games, 97 Corps finished with an agenda in HQ. The median was three. Another agenda was installed in 37 games. Both players were on six points in 21 games. Eight Corps never scored a point. The Runner emptied its own stack in 50 games. The median finish was turn 20, compared with turn 14 for the other completed deals.

## Replaying those 103 deals

| Changed seat | Corp scored out | Corp flatlined Runner | Runner stole enough points | R&D ran out |
| --- | ---: | ---: | ---: | ---: |
| Neither | 0 | 0 | 0 | 103 |
| Corp | 23 | 5 | 29 | 46 |
| Runner | 1 | 0 | 16 | 86 |
| Both | 21 | 4 | 35 | 43 |

These are full games from the original deals. Changing an early action can change every later draw, access and decision. The selection by the old outcome favors finding recoveries. The separate unfinished game, `split-public/1/951`, again hit the action limit with the old Runner. The revised Runner won on points against either Corp.

### Decisions worth replaying

* `split-public/0/2190` — Trailing 1–6, the Corp starts a three-score sequence on turn 16. Two Seamless Launches help finish Méliès City Luxury Line. Superconducting Hub brings the Corp to five. Midnight-3 Arcology then wins 7–6 with just two cards left because the game ends before its compulsory draw. The previous Corp ran out on turn 22.
* `split-public/0/4704` — The Corp starts a contested score with six cards left and wins 8–4 against the old Runner. The revised Runner wins 7–0 on turn 21 against either Corp. A faster opponent can close before the scoring sequence gets underway.
* `split-public/0/4035` — The previous Corp spent all six ice on centrals and finished with 44 credits, five three-point agendas in HQ and zero points. The revised Corp scores six against the previous Runner. Against the previous Corp, the revised Runner uses Malandragem to get through Flyswatter and wins on points. With both changes the Runner steals from the remote on turn 11 and wins by exhaustion on turn 23. The Corp again scores zero. It has no second scoring route once the remote is cheap to breach.
* `split-public/1/4974` — Changing only the Runner costs it this game. The HQ attempt consumes limited tools on Syailendra and Biawak. The Runner then has too little left to contest the remote. An estimate of possible prizes can overvalue a run through unrezzed ice.

## Strategy

The [Corp](../../AI.md#scoring-before-rd-runs-out) looks for an affordable score while the rig still has a gap. It can take Petty Cash from Archives before installing ice and keep the refunded click. A sparse ice suite can set up a scoring remote after covering both centrals. Before yielding a scoring window to another turn of defense, count the scores available from HQ and the mandatory draws left. Budget separately for operations that force draws and income arriving before the next advance.

The Runner estimates the share of unknown HQ cards that would win on one access after paying the steal cost. It can fund that run or use Tāo to move ice. The estimate excludes remembered cards and allows for agendas in R&D, facedown Archives and unidentified remote roots. It never uses the hidden deal. The route estimate allows one limited bypass, checks the strength and threat restrictions, and checks whether LEO could still stop the run by sacrificing a rezzed bioroid.

Reserving the best remote from asset installs in 440 development games with Flood the Market cut exhaustion losses from 32 to 22 but cost seven wins. Requiring five spare credits after an early score in another 2,523 games produced 60 fewer scores by turn five for one net win. Neither rule was retained.

## New deals across public lists

Each pairing got one new deal, `endgames/0/j`. The last column counts basic credit clicks with at least 15 credits already in the bank and no advancement counters in a server root. It helps identify long waits. Some of these clicks pay for useful plays later.

| Changed seat | Corp scored out | Corp flatlined Runner | Runner stole enough points | R&D ran out | Corp scored by turn 5 | Surplus credit clicks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Neither | 3,003 | 795 | 3,455 | 143 | 3,421 | 4,390 |
| Corp | 3,076 | 787 | 3,421 | 112 | 3,726 | 3,281 |
| Runner | 2,970 | 792 | 3,495 | 139 | 3,421 | 4,173 |
| Both | 3,046 | 787 | 3,464 | 99 | 3,726 | 3,121 |

With both changes, 32 old exhaustion losses became Corp wins and 44 became Runner wins on points. Another 32 deals newly ran out of R&D, including 11 previous Corp wins. Precision Design and Reality Plus accounted for 64 of the 99 remaining cases. Reality Plus scored zero in seven of them.

Against the unchanged opponent, the Corp recovered 549 wins and lost 484. The Runner recovered 95 and lost 59. We used these deals to investigate missed first actions. Giving priority to Petty Cash from Archives alone added 71 net Corp wins against the previous Runner on this set, after losing two net wins on 1,145 development deals against the revised Runner. That variation is a reason to check new deals before attributing a win-rate change to the policy.

## Independent check

We froze both policies, then used `holdout/0/j` for every third pairing. The decklists repeat, but these 2,466 deals played no part in choosing the changes. Both batches finished all four versions of every deal. We checked the seed sets for omissions and duplicates.

| Changed seat | Corp scored out | Corp flatlined Runner | Runner stole enough points | R&D ran out | Corp scored by turn 5 | Surplus credit clicks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Neither | 983 | 251 | 1,184 | 48 | 1,135 | 1,539 |
| Corp | 998 | 275 | 1,153 | 40 | 1,228 | 1,039 |
| Runner | 979 | 252 | 1,188 | 47 | 1,133 | 1,419 |
| Both | 984 | 273 | 1,174 | 35 | 1,227 | 954 |

Against the unchanged opponent, the Corp recovered 187 wins and lost 148. That's a gain of 1.58 percentage points, including 15 more wins on points and 24 more by flatline. The Runner recovered 22 wins and lost 19, a gain of 0.12 percentage points. Approximate paired 95% intervals are +0.13 to +3.04 points for the Corp and −0.39 to +0.63 points for the Runner. These intervals treat the deals as independent. Related decklists and a fixed opponent limit what they tell us about play against people.

With both pilots revised, 12 previously exhausted games became Corp wins and 14 became Runner wins on points. There were 13 new exhaustion losses, including seven earlier Corp wins. Precision Design accounted for 15 of the 35 remaining exhaustion losses.

## What remains

The Corp starts scoring earlier, but a second scoring window can still disappear when the Runner installs a lasting answer to the remote. The draw estimate uses printed points and roughly two turns per score. It doesn't simulate the rig or both players’ money across consecutive contests. The Runner can spend a one-use answer to chase a random steal and lose access to a known score next turn.

A useful next comparison would track the state after the first contest. If the Runner spends its last bypass, can the Corp immediately install another agenda behind the same ice? If the Runner installs a permanent breaker, can the Corp change the route or threaten a flatline? Check both decisions against human replay positions where a fresh icebreaker or an exhausted counter changed the cost of the next run.

## Reproducing the comparisons

Use the [endgame benchmark](../endgames.ts) with a separate copy of the previous pilot. From `game/`, set `BASELINE` to the absolute path of `game/ai.ts` at `c2dc148c`, with its dependencies available. Leave `AI_SALT` unset.

```sh
TRACE=1 ./with-bun bun bench/endgames.ts split-public/0/2190
./with-bun bun bench/endgames.ts --exhausted
./with-bun bun bench/endgames.ts --fresh
./with-bun bun bench/endgames.ts --holdout
```

Each line gives the seed and the four results. Traces go to stderr. A seed’s last number indexes the Corp-major cross product of presets and Worlds lists, deduplicated by identity and sorted card counts. Each seat receives its own projection, both starting lists and the same policy sampling rule. The limit is 4,001 decisions. The exhausted batch also reports unfinished reference deals. The new deals omit pairings between a starter and a nonstarter. For the study we reused identical lines when neither pilot chose a different action, and reran affected lists after card-specific changes. The benchmark plays all four games in full.
