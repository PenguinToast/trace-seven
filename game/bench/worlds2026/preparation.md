# Planning the next scoring window

Hard Skirmish pilots can see both starting lists. They know only the locations revealed to their own seat. Replay outcomes and full deals are available to the evaluator. Neither pilot gets them. The comparison policy is the Hard pilot at `e0d2e826`. [Inspecting a decision](../../AI.md#inspecting-a-decision) describes the menu, estimates and decision trace.

## Human play

In 72 recent completed games against human Runners, the Corp won eight. The earlier pilot reproduced all 7,205 Corp decisions and menu fingerprints on the played branches. Following the same branches, the new pilot would have changed 20 decisions in 16 games. Seven changes prepared a scoring window and four blocked a prerequisite for Deep Dive. Later decisions on those recorded branches are separate observations. They may no longer be reachable after the first change.

Each continuation below starts at the first qualifying Corp decision in a game. The two arms use the same deal and the earlier Hard Runner in place of the human. The triggers overlap.

| Start | Pairs | Corp wins | Wins gained / lost | Repeat remote steals | Corp scores after earlier theft from the same room |
|---|---:|---:|---:|---:|---:|
| Either warning, whichever came first | 57 | 30 → 30 | 2 / 2 | 11 → 7 | 44 → 45 |
| First theft from a remote | 32 | 11 → 14 | 3 / 0 | 13 → 6 | 29 → 39 |
| Two turns holding multiple agendas at the same score | 49 | 23 → 22 | 2 / 3 | 11 → 7 | 27 → 28 |

In the 12 changed pairs from the earliest warning, we tried to repeat the human's paid Runner actions for up to three turns. Both arms matched 130 of 142 requests, including all 28 basic runs, and won six games. In the 10 changed pairs from the theft warning, repeat steals fell from six to zero but both arms won three. The new arm matched 78 of 103 requested actions, including 19 of 21 basic runs. The earlier arm matched 93 and 21 respectively. Hard handled missing actions, encounters, later choices and the rest of the game. Human intent and costs can diverge even on a matched action. These continuations cannot measure a new win rate against people.

## When does delaying the score pay?

The [constructed lists](../probes.ts) give 15 Standard Corp and 12 Runner opponents after excluding Worlds and NRDB entries. We paired five shuffles per matchup with a fixed earlier Hard Runner, seeded `horizon-check/{round}/{corp}/{runner}` for rounds 0–4. Of 900 games, 237 changed a Corp choice. In the 102 where the first change was the longer scoring plan, 20 losses became wins and 13 wins became losses. Cumulative awards from that round onward illustrate the cost of the delay.

| Rounds including the first changed choice | Corp scores | Remote steals | Central steals |
|---|---:|---:|---:|
| Two | 68 → 44 | 19 → 11 | 22 → 15 |
| Four | 114 → 105 | 29 → 18 | 42 → 46 |
| Six | 143 → 134 | 40 → 22 | 56 → 66 |
| Through game end | 204 → 206 | 52 → 29 | 84 → 109 |

Over all 900 games Corp wins rose from 484 to 496, with 46 gained and 34 lost. Repeat steals fell from 138 to 90. Central steals rose from 1,747 to 1,788 and R&D exhaustion losses from two to four. The scoring-room changes can shift pressure to the centrals. They do not solve the Corp's draw clock.

- In `horizon-check/0/undertow/adv-anarch`, adding Palisade and taking income on turn eight delayed Project Ingatan from turn nine to ten. The Corp scored Élivágar on turn eleven and won. In the earlier game it lost Salvo Testing on turn ten.
- In `horizon-check/1/undertow/chain`, the Runner stole on turn four. The Corp scored in the same room on turns six and nine. The revised Corp declined another contest there on turn 22 and ran out of R&D on turn 29. Forgetting the theft after a score restored the turn-23 win in this deal. Among all 23 games whose first change involved a previously robbed room with an intervening score, the revised pilot gained five wins and lost four. We kept the history and its short-deck exception.

## Worlds deals

Change one seat at a time against the earlier Hard opponent. The top-cut series pairs 14 Corp and 15 Runner lists twice. Each Swiss series pairs all 53 Corp lists with every third entry in the sorted list of 58 Swiss Runners. The first series starts at index zero. Verification starts at index one and uses a different seed prefix. We used the first two series during development. The verification Runners are distinct from the first Swiss set, though their archetypes and Corp opponents overlap.

| Series | Pairs per seat | Corp wins | Gained / lost | Corp exhaustion losses | Runner wins | Gained / lost | Runner flatlines |
|---|---:|---:|---:|---:|---:|---:|---:|
| Top cut | 420 | 216 → 218 | 17 / 15 | 12 → 12 | 204 → 202 | 3 / 5 | 45 → 43 |
| Swiss | 1,060 | 562 → 568 | 38 / 32 | 14 → 14 | 498 → 502 | 14 / 10 | 149 → 131 |
| Swiss verification | 1,007 | 517 → 518 | 30 / 29 | 12 → 16 | 490 → 498 | 17 / 9 | 140 → 117 |

In verification the Corp gained four points wins and lost three flatline wins. The Runner gained four wins on points and four by exhausting R&D. Of the 23 fewer flatlines, 15 were offset by more losses on points. Neither seat established a clear win-rate gain. The remaining problem is converting a safer turn into points before another server opens up.

The first Runner revision bought cover for a second unseen response even when it took several clicks. It won 494 Swiss games with 130 flatlines. The revision reserves that commitment for stronger evidence. It can still cover a second unseen copy with the last click or clear tags before time runs out. The final-click damage choice can retain money for a known winning steal next turn. It tests a basic run with the current rig and no grip, and gives the paying line up to three basic credits. It cannot predict another paid ability, new ice or cards drawn next turn.

On turn eight of `horizon-confirm/nrdb98872/nrdb98900/0`, one credit put two copies of Send a Message within reach on turns ten and thirteen under the basic advancement schedule. The Corp took that credit. As the hand and remotes changed, it found a faster finish with Flood the Market and scored Méliès on turn eleven and Send a Message on twelve. It won 9–0. The earlier pilot lost 3–9. The trace explains the initial investment even though a different sequence ultimately won.

## Runner matchups

Changing only the Runner's estimate of a facedown card gained 26 wins and lost 11 in 430 deals against five Flood lists. Four of the 15 extra wins came from exhausting R&D, and two lists accounted for 14 of the net gains. Against ten Charlotte lists the change gained six and lost three in 860 deals. Each list faced the same 86 Runner lists. That concentration limits what the result says about unfamiliar opponents.

The combined Runner won 216 of 500 further deals chosen for damage threats, down from 222. It gained six wins and lost twelve. Flatlines fell from 96 to 95, jack-outs rose from 63 to 107 and steals fell from 1,254 to 1,238. We tried letting the Runner risk a single blind central access if it could end the game. Waiting until past the last ice recovered two wins in this sample without giving another back. We rechecked the relevant Worlds matchups after that change. Even when the Runner sees a credible threat, the cost of conceding a run remains difficult to estimate.

## Reproduce the Worlds comparison

In `game/`, set `BASELINE` to an absolute path to the earlier `game/ai.ts` with its dependencies. Use the same engine, deals and roll function in every arm.

```sh
export WORLDS_2026=1 CORP_REVIEW=1
SPLIT=train ./with-bun bun league.ts evaluate horizon-pair 2 baseline,baseline new,baseline baseline,new
for offset in 0 1; do
  runners=$(./with-bun bun -e "import { worlds2026 } from './bench/worlds2026.ts'
    const {heldOut, decks} = worlds2026()
    console.log([...heldOut].filter(k => decks[k].side === 'runner').sort()
      .filter((_, i) => i % 3 === $offset).join(','))")
  if [ "$offset" = 0 ]; then prefix=horizon-confirm; else prefix=horizon-verify; fi
  RUNNER="$runners" SPLIT=test ./with-bun bun league.ts evaluate "$prefix" 1 baseline,baseline new,baseline baseline,new
done
```

Pair by seed and count winner changes in each seat separately. Include the ending condition to distinguish an attack gaining points from one that just waits out R&D. The samples reuse lists and contain many unchanged games. Small net differences are uncertain.
