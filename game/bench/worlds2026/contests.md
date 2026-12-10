# Can the Corp score twice behind the same ice?

## What human opponents did

We reviewed 79 fixed Hard Skirmishes recorded from December 9 at 4 pm through December 10 at 8:41 am Pacific, 2026. We counted games ending in points, flatline or exhaustion. Concessions, Adaptive and scenario games are outside this sample.

| AI seat | Won on points | Won by flatline | Lost on points | Lost by flatline | Lost by exhaustion |
| --- | ---: | ---: | ---: | ---: | ---: |
| Corp | 9 | 2 | 29 | 0 | 1 |
| Runner | 7 | 0 | 22 | 9 | 0 |

Of the 29 winning human steals, 15 came from R&D, nine from HQ and five from remotes. A Corp that leaves an agenda in HQ while spending a whole turn scoring gives the Runner an opportunity to attack either central without sacrificing a chance to steal from the remote.

Count scores that followed a Runner turn with the agenda installed and left the game in progress.

| Corp | Scores | Had a click left | Also had another agenda in HQ | Installed another agenda that turn |
| --- | ---: | ---: | ---: | ---: |
| AI | 45 | 1 | 0 | 0 |
| Human | 56 | 25 | 19 | 13 |

All 28 times the AI held a second agenda, it spent its last click scoring. Eighteen hands contained a three- or four-advance agenda. Humans reused the same remote all 13 times and scored 11 of those agendas, one immediately. The AI Runner ran four of the 12 left out and stole two. The seats faced different decks and opponents. These observations identify decisions worth investigating.

Low credits alone can be misleading. In one game, the Runner had one credit after using Overclock to steal Send a Message. Another Overclock and clicks through a bioroid let it win on Orbital Superiority. In another game, paying for Echelon and the first steal left the Runner unable to contest Embedded Reporting behind Doomscroll. Human Runners installed a rig card on 17 of 24 remote-steal turns. AI Runners did so on 10 of 22.

## Reconsider the next score

[The new forecast](../../AI.md#planning-two-scores) considers both giving up a nonwinning steal and scoring the first agenda. It starts with actual cards in HQ. Early advancement must buy a useful click on the scoring turn. The Corp reassesses after the Runner acts.

Comparing with `0038a2c6` on the same recorded menus changed six of 3,850 Corp choices across four games and none of 4,306 Runner choices. Branches kept recorded human choices only while legal. These are examples of changed play, with no estimate of how the human would respond.

* Advancing Off the Books early earned a net credit as Built to Last. After the Runner trashed Anthill Excavation Contract, the Corp used its spare click on the scoring turn to replace the asset. It then played Hedge Fund and scored the second copy on turn five. In the previous line the Corp waited until turn six and lost that agenda.
* At five points, the Corp installed Above the Law, expended Slash and Burn Agriculture, advanced and won on turn nine. The old line won on turn ten. The new accelerator check requires a winning score because the expended agenda goes to Archives.
* Precision Design collected three payouts from Regolith Mining License. The next turn it installed Superconducting Hub from HQ, scored with Nanomanagement and recovered the operation.
* One Corp kept both copies of End of the Line over a duplicate Business As Usual. Oppo Research never joined them in HQ, and the Runner still won.

## Public deals to inspect

* `dev/0/537` — Botulus on Ping let the old Runner steal on three successive turns. The new Corp recognizes that an empty Botulus will get another counter, rebuilds and wins 8–6 on turn 19.
* `dev/0/369` — At 6–2, either of two agendas wins for the Corp. The Runner spends its bank stealing the smaller Orbital Superiority. The Corp then scores Send a Message to win 9–4. In the old line, stealing the larger agenda put the Runner in range of winning on R&D.
* `split-public/1/4974` — In the [previous study](endgames.md), the Runner exhausted Revolver on a trip to HQ. Using a marked tool and letting Syailendra put a counter on ice preserves resources for later runs. Changing the Runner alone turns a loss on turn 31 into a points win on turn 23.

We tested and dropped a stronger general preference for putting more ice on an answered remote. It gained 11 wins and lost 14 in 2,466 development deals. A blanket reserve for the next remote run changed one decision and no winners in 190 selected games.

We used losses on the `contests/0` deals to check how early advances give away information and how much the second score is worth.

* `contests/0/153` — Two points from Offworld Office plus one from Superconducting Hub require two scoring windows. Send a Message earns all three in one. The final pilot gives the prospect of scoring again less weight than an extra point on the first agenda unless the pair wins. It retains the old Corp win here.
* `contests/0/2049` — Kessleroid appeared to stop an empty-handed Runner. Drawing just one card to pump Audrey v2 would let it break both subroutines and win on turn 12. The revised Corp counts the draw click and available cards, reinforces the remote and wins by flatline on turn 15.
* `contests/0/357` — Still a loss. Advancing Project Ingatan tells the Runner to attack. Four credits cover Sang Kancil and Overclock, with two clicks left for Manegarm. Together the cards open a server neither card alone would open. The old Corp kept the agenda concealed, collected Regolith income and won on turn 15.

## A different way to win

On `split-public/0/4035`, the scoring changes alone still left Reality Plus at zero points when R&D ran out on turn 23. Redirecting Unsmiling Tsarevna from HQ to the scoring remote on turn eight or turn thirteen lost on points even sooner. The list has only six ice. It also has Gaslight, Oppo Research and two copies of End of the Line.

The old Corp searched for Bigger Picture twice and played its two damage operations six turns apart. Searching for the damage operations without keeping the second through discard still lost. With both changes, the Corp can give up a steal, tag the Runner and spend one click for a credit and two on the damage operations. That wins by flatline on turn eight. The existing damage search handles the actual turn. The new decisions happen several turns earlier.

We tested these two decisions separately on development seeds `gasdev/0/j` with the revised Runner and scoring policy fixed. All 348 pairings below include Gaslight, Oppo Research and two copies of End of the Line.

| Damage preparation | Corp wins | By flatline | On points | R&D ran out |
| --- | ---: | ---: | ---: | ---: |
| Neither change | 185 | 116 | 69 | 19 |
| Search only | 197 | 144 | 53 | 22 |
| Search and retain | 226 | 176 | 50 | 16 |

Across 435 other pairings with Oppo Research and multiple copies of End of the Line, retaining the operations increased Corp wins from 256 to 267. The discard preference covers up to two copies and ranks agendas and live scoring tools higher.

## Paired games

From `game/`, set `BASELINE` to an absolute path to `game/ai.ts` at `0038a2c6`. Run `./with-bun bun bench/endgames.ts --contests` or replace `--contests` with a seed and set `TRACE=1` for the decisions. Each distinct pairing of public presets and Worlds lists gets one fresh seed, `contests/1/j`. Starter lists play each other. The four combinations have the same deal and per-decision randomness. In the batch, a pilot that chose the same action throughout the baseline game reused that result against the unchanged opponent.

All 7,396 deals finished under each policy. We repeated all 783 eligible pairings with the damage change and verified that the two combinations using the old Corp agreed in both runs. Eight direct reruns of all four combinations also matched, including the follow-up counts.

| Changed seat | Corp scored out | Corp flatlined Runner | Runner won on points | R&D ran out |
| --- | ---: | ---: | ---: | ---: |
| Neither | 3,132 | 751 | 3,413 | 100 |
| Corp | 3,137 | 802 | 3,358 | 99 |
| Runner | 3,132 | 753 | 3,411 | 100 |
| Both | 3,138 | 805 | 3,354 | 99 |

Against the unchanged Runner, the Corp gained 201 wins and lost 145, moving from 52.50% to 53.26%. In the 783 eligible deals, adding damage preparation to the scoring changes alone gained 86 wins and lost 43. The new Runner gained two wins and lost four against the unchanged Corp. Against the new Corp it gained three and lost seven. There is little evidence here for an overall Runner improvement.

For the follow-up counts, track ordinary installs from HQ on the same Corp turn as a score of a previously installed agenda, or on the Corp turn immediately after a remote steal. The score takes precedence when both conditions apply. Count a success if the Corp selects the score action for that copy by the end of its next turn. The counts include installs in other servers and exclude effects that install without an ordinary play action. A single game can contribute several attempts.

| Changed seat | Scored / installed after a score | Scored / installed after a remote steal |
| --- | ---: | ---: |
| Neither | 256 / 397 | 748 / 1,282 |
| Corp | 379 / 548 | 736 / 1,190 |
| Runner | 255 / 396 | 749 / 1,283 |
| Both | 377 / 546 | 737 / 1,191 |

The Corp more often had time for the next install after scoring. After a steal it was more selective, scoring a higher share of fewer attempts and 12 fewer agendas. Of 311 games where an early advance was the first changed Corp decision, 35 became wins and 48 became losses. Later decisions changed too. More consecutive scores alone tell us little about the value of revealing the first agenda.

Of the original 100 exhaustion losses, 12 became Corp wins and nine became Runner wins on points. Twenty other games now ended in exhaustion, including ten previous Corp wins. With both changes, the Corp had six points in 47 of the 99 exhaustion losses and zero in six.

## Limits

The Corp estimates the second attack from surviving ice, public breakers, expected income and possible answers in the grip. It can miss combinations, including a new breaker plus a run event. A first advancement can reveal the target. An income asset can disappear before it pays. The Runner changes preserve scarce tools during encounters. Neither seat searches full hidden game states or commits to the projected turns.

The human sample describes play before these changes. Agreement on a recorded menu says little about later moves once a policy changes the board. The paired games reuse lists and opponents across deals. A gain in this field does not establish a gain against people or unfamiliar decks.

The next comparison should price a concealed install plus an economy or defense click against showing the first counter. On the Runner side, remote steals often require installing a card and running in the same turn. Consider the cost of clearing tags or surviving the return turn alongside the cost of opening the server.
