# Who’s across the table?

Edition 21 gives each faction three identities. The first meeting is with the familiar Corp. Subsequent visits favor unseen identities until you have met all three. The next heist excludes the last faction. Finishing a debrief records an encounter even on a loss. Abandoning leaves the file untouched. Each file keeps the highest security you cleared. Runner mastery still counts distinct factions.

Each identity has a specialty package and two or three possible plans. The 25 identity and plan pairings can each lean on barriers, code gates or sentries. At Security IV the commander takes over at Headquarters with the same deck. Scouting still matters after the portrait is familiar.

## Paired heists

For each of 960 held-out deals per security, the same level-two Runner pilot played all three identities of the selected faction. The Runner, starting signature, route and shuffle seed stayed fixed within each trio. Each opponent kept its own plan selection, card mix and ability. The pilot could use information earned during play. Each identity appeared 240 times per tier.

| Faction | Opponent | Runner clears at I | Runner clears at IV |
| --- | --- | ---: | ---: |
| Jinteki | Restoring Humanity | 76.7% | 48.3% |
| | AU Co. | 82.5% | 34.2% |
| | PT Untaian | 75.8% | 38.8% |
| NBN | Reality Plus | 72.9% | 47.5% |
| | Epiphany Analytica | 70.8% | 34.6% |
| | Synapse Global | 77.1% | 40.0% |
| Weyland | Built to Last | 80.4% | 25.8% |
| | Bangun | 80.4% | 26.2% |
| | The Zwicky Group | 83.3% | 37.9% |
| Haas-Bioroid | Precision Design | 82.5% | 30.0% |
| | LEO Construction | 77.5% | 30.4% |
| | Thule Subsea | 75.0% | 35.8% |

The Runner cleared 2,244 of 2,880 heists at I (77.9%) and 1,031 of 2,880 at IV (35.8%). At least one result differed within 422 trios at I and 534 at IV. This measures sensitivity to the whole opponent. It cannot isolate the value of changing a route or loadout, or establish a human win rate. There is still a wide spread at IV. The pilot cleared 17.5% against Fortress and 56.0% against Blackout.

## Changes after watching the games

* **Repossession** could leave Drago in the only scoring remote at Earth Station. Moving more of its pressure to AMAZE Amusements let the Corp keep scoring. In 122 paired trials per tier the IV clear rate fell from 58.2% to 33.6% and the mean finale fell from 14.2 turns to 11.1. The I clear rate moved from 77.9% to 77.0%. On 236 fresh deals per tier, it landed at 80.9% and 36.0%.
* **Assembly line** got little out of Trieste and a remote occupied by Warm Reception. The revised finale uses Vovô Ozetti, Mercia and bioroids. In 66 base deals the pilot went from 59 clears to 56, with mean finale length rising from 6.9 to 8.8 turns. The small difference in wins is inconclusive. On 244 fresh deals per tier it cleared 82.0% and 40.2%.
* **Cold storage** and **Prime time** cleared at 84.3% and 68.9% at I, then 33.1% and 26.3% at IV. Check the difference between recovering agendas and maintaining tag pressure in future human sessions.

## Progression

In 64 fresh Security I careers the pilot chose unfinished Runner mastery before the Corp draw. All 64 met all twelve opponents, typically by heist 17. By the last mastery unlock (median heist 34), 39 careers had beaten every identity. Runs stopped at that unlock or heist 80, whichever came first.

Run from the game directory. Opponent mode writes one CSV row per opponent. Career mode writes one per debrief.

```sh
./with-bun bun heist/rosterBench.ts base sunrise 960 0 opponents
./with-bun bun heist/rosterBench.ts top sunrise 960 0 opponents
./with-bun bun heist/rosterBench.ts career street 64
```
