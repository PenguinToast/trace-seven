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

## Follow-up on a single agenda and a forced rez

The earlier Hard Corp reproduced all 57 decisions in a local Mirrormorph loss to Arissana. The two-agenda schedule never became eligible. On the first turn the Corp installed Palisade, Project Ingatan and Manegarm Skunkworks with five credits. The first run forced a three-credit rez. Two advances the next turn revealed the agenda without scoring it. The Runner fetched Gauss through Self-modifying Code and stole it. On turns four and five the Corp derezzed Palisade and spent its last three credits rezzing it again for a lone upgrade. Conduit on R&D accounted for the other five points.

From the last click before the first run, banking one credit let the Corp score with three advances on turn two against the same eight Runner decisions. From the opening menu, the revised Corp protects HQ and saves for Nanomanagement. Four basic HQ runs from the initial grip now delay the score without a steal. Protecting a vacant remote instead let the third HQ run take the agenda. A different Runner continuation can still win. Switching pilots only after the turn-eight score, Bass and Mirrormorph bought a purge and two more turns, ending in the same 2–7 loss.

The opening forecast puts the chance of hitting the agenda on a turn spent attacking HQ at 61% with Palisade on the empty remote and 18% with it on HQ. After the score on turn eight, adding Bumi still leaves the Runner able to see nine R&D cards. Purging reduces that ceiling to four even after rebuilding Conduit. The estimated chance of finding enough points there falls from 63% to 26%. These are conditional estimates based on the lists and available resources. They do not predict which server the human will choose.

We compared the revised Corp with `ef777e71`, holding the engine and Hard Runner fixed. Each pilot used only its own projected view, observations, the two lists and the same `policyRoll` function. Use `window-followup/{series}/{j}` as the Match seed. For `pair` use `adv-hb` and `adv-shaper`. For `others` keep `adv-hb` and cycle the Worlds Runner lists. For `worlds` cycle both sides. Index each side by `j` modulo its list count in the order returned by `Object.values(worlds2026().decks)` filtered by side. There are 67 Corp and 73 Runner lists.

| Series and indices | Earlier Corp wins | Revised Corp wins | Gained | Lost |
|---|---:|---:|---:|---:|
| pair 0–299 | 179 | 182 | 21 | 18 |
| pair 300–599 | 156 | 162 | 23 | 17 |
| others 0–291 | 115 | 123 | 21 | 13 |
| worlds 0–535 | 295 | 297 | 11 | 9 |
| All 1,428 deals | 745 | 764 | 76 | 57 |

Through turn three, scores rose from 511 to 526 and steals fell from 708 to 693. Nine games in each arm ended by exhausting R&D. We also tried drawing as the third distinct action when Mirrormorph could still give the Corp its planned credit. That variant won 335 of the 600 Arissana deals. Requiring a positive draw grade or a known safe card won 337. We kept the existing draw judgment, which won 344 with the other changes. These comparisons informed the choice of policy. They give no independent estimate of human win rates.

## Can the Corp afford its next score?

Of the 57 lost wins above, nine involved an earlier first score and 34 had identical decisions through that score. In the nine, the number of replies with no R&D ice or no affordable layer went from nine to 15 out of 27. Across all 55 reversals where the Corp scored, it stayed at 78 out of 165. R&D yielded the winning steal in 27 games, a median of 12 turns after the first score. Forcing a single affordable R&D defense during or shortly after the scoring turn gained 17 games and lost 26 across the full pool.

We tested [a three-turn comparison](../../ai/corp/nextWindow.ts) for the next agenda. The initial version gained 13 wins and lost 24 on the original pool. It could charge twice for a remote rez, gave too little weight to losing the only agenda in HQ and assumed the Corp would leave a central undefended after scoring. The revised comparison preserves a paid defense, checks how soon the same ice can protect the central after scoring, and leaves special scoring effects and potential winning steals to the tactical policy.

Use the protocol and index ranges above with `ead65636` as the earlier Corp and `ef777e71` as the fixed Runner. Change the seed prefix from `window-followup` to `window-counterplay` for fresh deals. Both arms use the same engine, decklists and roll function. We verified the earlier Corp on the reused deals against the previous outcomes, scores, steals and R&D access logs.

| Deals | Different Corp decisions in at least one turn | Earlier Corp wins | Revised Corp wins | Gained | Lost | R&D exhausted |
|---|---:|---:|---:|---:|---:|---:|
| Original 1,428 | 41 | 764 | 768 | 4 | 0 | 9 → 9 |
| Fresh 1,428 | 47 | 776 | 779 | 6 | 3 | 4 → 5 |

Two of the four original gains recovered prior reversals (`worlds/11` and `worlds/152`). All 76 previous gains survived. In `worlds/152` the Corp banked its last click after scoring Méliès. Exposing Let Them Dream immediately could not bring the funded score forward. The revised Corp won 7–4. In `pair/446` it kept Afshar on the remote. Diverting it left a route through Hákarl and Manegarm with the current rig. The game still ended 6–7, despite a favorable alternative continuation in hindsight.

Count from the first changed choice through the next two rounds, using actual agenda awards and distinct R&D card handles per game. Across the 41 changed original games, R&D steals fell from 10 to five and Corp scores fell from 33 to 28. Across the 47 changed fresh games, the Runner accessed 50 distinct R&D cards instead of 60 and stole five agendas there instead of 11. HQ steals rose from one to two, remote steals fell from 10 to nine and Corp scores fell from 43 to 39. By game end, those Corps had scored 103 agendas from the first change onward, up from 100.

All three fresh losses began with taking a credit. On `pair/561` the earlier Corp needed to rez only Palisade and scored on turn 11. The revised Corp budgeted for the whole remote, delayed the install and lost the agenda. The extra exhaustion in `worlds/123` changed the ending of a game lost by both pilots. The fresh sample uses the same lists, with only nine winner changes. The short-term reduction in R&D steals is more consistent than the change in wins. Neither comparison establishes an improvement against humans.
