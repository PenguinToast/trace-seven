# Deep Dive windows and surviving the next turn

December 7–8, 2026 · [Worlds lists](README.md) · [Previous Magdalene comparison](magdalene.md) · [Hard policy](../../AI.md#deep-dive-windows-and-damage-after-a-run)

## Whiteblade111

The main problem was getting through the three centrals in time. The previous Hard pilot played Deep Dive in all 389 games where the engine offered it. Across the original 1,400 deals, the Runner lost 901 games, including 726 without a single play of the event. Replaying those losses gave four distinct groups.

| What happened before the loss | Games | Share of 726 |
|---|---:|---:|
| Never found a copy. Both were still in the stack. | 105 | 14.5% |
| Reached grip but never had an action with enough clicks for the remaining centrals and event | 28 | 3.9% |
| Had the clicks but no tested basic-run sequence got to the event | 326 | 44.9% |
| An alternative sequence reached and played the event | 267 | 36.8% |

In one of the 28 games, Read-Write Share drew Deep Dive with zero clicks after the Runner's last decision. The Corp scored out before the Runner could act again. That is why 106 games have no decision with the event in grip (`saw` is false), but only 105 finished with both copies in the stack. The Runner still held a copy in 435 losses. Of the 186 games where it had seen a copy and ended with none, 185 included damage trashing a copy. That includes fatal hits. There is little evidence that voluntary discards were the main leak.

**How we tested windows.** We reproduced the recorded winner and action count, then branched at all 7,159 eligible Runner decisions. Each branch restored the game from its exact action history and copied both pilots' memories from before the decision. We tried every order of the unfinished centrals until one worked, starting with R&D, HQ, Archives. We forced only basic runs and the event itself. Both pilots still handled rezzes, breaks, damage, accesses and other choices. The search stops at a failed run and excludes intervening setup and alternative run events.

Of the 326 games where the event stayed out of reach, 160 failed on a central run in every order tested. In 96, at least one sequence got through all three with the event still in grip and a click left, but fewer than two credits. In 34 the Runner could win on the setup runs before even playing Deep Dive. Four games fall into both of the last two groups. A count of event plays alone would miss those wins.

On the first working line in each of those 267 games, the Runner gained points **during Deep Dive** in 218 and won immediately in 24. Returning control to the same pilots after the event produced another 62 wins. In total, **86 won and 181 still lost**. Counting later decisions too, 235 games had a line that gained points on the event and 42 had an immediate win. The choices use hindsight and include lines through unrezzed ice. A live bot could not know which order would work, which cards it would find or what it was giving up in a remote.

What happened on the way in mattered. The first working line won 60 of 127 games where the Runner had already gained points on the setup runs, against 26 of 140 where it had gained none. With an extra click available when playing Deep Dive, 9 of 41 lines won immediately. With only the click to play the event, 15 of 226 did. These splits describe the selected losses. They cannot estimate the effect of forcing every sweep on an unselected field.

The old price estimate also cut both ways. Of 418 games that looked funded at least once, 220 had a working line somewhere in the game. Another 47 games had one despite never looking funded. At the exact decision where both the estimate and the replay succeeded, the overlap was only 164 games. An estimate of two credits per unseen ice and a missing conventional breaker quote are both imperfect.

**A turn that changed.** In `mag26-more/worlds26-13-corp/worlds26-03-runner/52`, both pilots installed Gauss on turn 13, behind 3–6. The previous Runner drew twice, stole Kingmaking in a remote and lost 5–8. The revised Runner used the four remaining clicks for R&D, HQ, Archives and Deep Dive. It stole one Embedded Reporting from R&D and another through the event to win 7–6.

## Peter M and London

We held the Corp at `da89051e` and compared the two Runner versions from the previous study. Their shared list had 90 → 118 flatlines. Only 26 were on the same seeds. The new pilot avoided 64 and suffered 92 new ones, of which 33 were previously wins and 59 were already losses on points.

| Final source of damage | New flatlines | Avoided flatlines | Net | Former Runner wins among new deaths |
|---|---:|---:|---:|---:|
| Measured Response | 46 | 22 | +24 | 12 |
| End of the Line | 19 | 19 | 0 | 14 |
| All other sources | 27 | 23 | +4 | 7 |

In seven of the 46 new Measured Response deaths the pilot had missed a successful run that finished without a decision. Six were Archives and one was a remote. Looking at basic draws and credits on the last Runner turn, 20 had a way to reach four cards or eight credits after a success. Another 16 required planning earlier. Ten ended the Runner turn with at least four cards and then took more than one hit. End of the Line had no net increase, but cost 14 former wins. A last-click Khusyuk through tagging ice can leave no time to clear the tag.

In `mag26-cut/worlds26-14-corp/worlds26-11-runner/1`, both Runners used Khusyuk to steal The Basalt Spire on turn 11. With three cards and three credits, the old pilot spent its last click on Creative Commission, finished at two cards and seven credits, and died to Measured Response. The revised pilot drew to four, took the hit, cashed out Fermenter and stole another Basalt Spire with Khusyuk to win 8–4.

## What changed

- Price the entire sweep with the tools the Runner can actually use. Count a safe pass, a click spent on ice or one mid-run install, preserve the event's price and click, and reconsider a previously seen top card when R&D is a prerequisite. Favor a late race or a spare click for the second access. The pilot still compares setup and contested remotes.
- Use the turn's public success flag even when the engine needs no access choice. Check the opponent's remaining damage and tag cards. Split available clicks between drawing and gaining credits, respecting stack size and the discard limit. Count the cost, card leaving the grip, immediate payout and extra click of a proposed event.
- Price a likely tag from passing visible ice against the remaining time and money to clear it or survive a follow-up. Preserve a visible winning steal. No changes rely on player names, tournament ranks, hidden hands or deck order.

A stronger preference for every apparently affordable sweep took Whiteblade111 from 134 to 171 plays on 420 development deals and from 134 to 132 wins. A milder variant across four lists bought 372 additional plays for three net wins in 3,920 games. Always prioritizing tag removal lost 12 net wins in 350 games. These were separate experiments on the original deals.

## Replaying the original deals

Both Runner pilots faced the same `da89051e` Corp. These five lists each faced 14 distinct top-cut Corps 100 times. Plays count events, including repeat plays in one game.

| Runner | Wins | Flatlines | Deep Dive plays | Losses with no Deep Dive |
|---|---:|---:|---:|---:|
| Whiteblade111 | 499 → 511 | 93 → 82 | 422 → 493 | 726 → 680 |
| davz131 | 552 → 564 | 122 → 98 | 189 → 223 | 760 → 734 |
| laura_42 | 611 → 619 | 139 → 113 | 278 → 342 | 640 → 618 |
| sebastiank | 637 → 665 | 155 → 129 | 873 → 1,003 | 439 → 381 |
| Peter M and London | 509 → 542 | 118 → 86 | — | — |
| **Total** | **2,808 → 2,901** | **627 → 508** | **1,762 → 2,061** | **2,565 → 2,413** |

The new Runner won 70 of Whiteblade111’s 726 original losses without Deep Dive. In 27 it played the event and in 43 it won another way. It won 23 of the 86 seeds with a winning first branch. There is still room to recognize good openings. Across all Whiteblade111 deals it converted 97 losses and surrendered 85 wins. On Peter M and London, Measured Response deaths went from 51 to 26 and End of the Line from 27 to 25. Khusyuk plays went from 2,233 to 2,251.

## Fresh deals

We kept the Corp pilot fixed and paired each Runner decision policy on the same deals. The combined Worlds result uses the two full fields only. The individual list studies reuse their field deals and add more seeds, so their totals overlap. Intervals are approximate 95% intervals for the paired change in Runner wins, in percentage points. They describe uncertainty over deals with these matchups and pilots.

| Runner sample | Paired deals | Runner wins | Change, pp (95% interval) | Flatlines |
|---|---:|---:|---:|---:|
| Whiteblade111 | 2,800 | 977 → 998 | +0.75 (−0.60 to +2.10) | 207 → 193 |
| Peter M and London | 2,800 | 1,032 → 1,020 | −0.43 (−1.56 to +0.70) | 265 → 226 |
| Six Swiss Deep Dive lists | 2,544 | 1,016 → 1,065 | +1.93 (+0.51 to +3.34) | 318 → 286 |
| All cut pairings | 6,300 | 3,018 → 3,057 | +0.62 (−0.14 to +1.38) | 755 → 673 |
| All published Swiss pairings | 6,148 | 2,947 → 3,009 | +1.01 (+0.19 to +1.82) | 895 → 835 |
| **Combined Worlds fields** | **12,448** | **5,965 → 6,066** | **+0.81 (+0.25 to +1.37)** | **1,650 → 1,508** |
| Earlier lists | 2,210 | 968 → 1,001 | +1.49 (+0.15 to +2.83) | 186 → 167 |
| Earlier lists with both decks modified | 2,209 | 865 → 913 | +2.17 (+0.95 to +3.39) | 195 → 181 |

**Whiteblade111.** Across all 2,800 fresh deals, Deep Dive plays went from 811 to 1,014 and losses without playing it fell from 1,420 to 1,325. The six Swiss lists went from 502 to 594 plays and 1,298 to 1,222 such losses. Four Swiss lists gained wins, one was even and one lost four wins. Neither of the two individual cut lists has a clear win-rate improvement.

**Peter M and London.** Measured Response flatlines fell from 103 to 65 and End of the Line from 75 to 60. Other sources rose by 14. Khusyuk plays went from 4,487 to 4,566. The change in total flatlines was −1.39 percentage points (95% interval −2.11 to −0.68). Of 72 avoided flatlines, 32 became wins and 40 became losses on points. Of 33 new flatlines, 22 replaced wins. That left ten wins gained on the games involving a flatline, offset by 114 wins turning into losses on points against 92 going the other way.

Against the six Corps running Measured Response the Runner won exactly 464 of 1,200 with each policy, while flatlines fell from 155 to 123. Against the one End of the Line list it went from 83 to 80 wins in 200. The remaining nine net losses came against seven Corps running neither operation. Flatlines there were unchanged at four on each side, so overreacting to those two cards cannot explain the full swing.

The first 1,400 new deals per target list gave Whiteblade111 489 → 502 wins and 104 → 97 flatlines. Deep Dive plays rose from 421 to 523. Peter M and London went from 531 to 526 wins and 133 to 116 flatlines. Of 30 avoided deaths, 12 became wins and 18 became losses on points. There were 13 new flatlines. The first different decision followed an automatic Archives success in 82 of the 138 games that changed between win, points loss and flatline. Those 82 included 38 wins gained and 39 lost. The old pilot still awarded a first-success bonus to another central run. Remembering success changes the value of that run even when no damage card is live.

The next 1,400 deals gave Whiteblade111 488 → 496 wins and Peter M and London 501 → 494. In a separate comparison we kept the accurate success flag but restored the old incentive to attack a fresh central after an automatic Archives success. Over all 2,800 new Peter M and London deals it gained 88 wins and lost 85 relative to the revised policy, with the same 226 flatlines. It lost 28 net wins on the original 1,400. We left that incentive out.

**A repeatable stop.** On `dive26-drift/blackout/spar-criminal/6`, the Runner repeatedly installed Docklands Pass, took a tag from Virtual Service Agent and had Lethe return the hardware to hand. B-1001 spent the tag to end the run before access. The previous Runner exceeded the 4,000-decision limit, so we excluded this deal from the paired comparison. The revised Runner avoids giving a rezzed card on another server a fresh tag to spend on every attempt. It can still attack that card's server or use a decoder. The game finished with a Corp win in 18 turns and 344 decisions. In isolation this change gained 25 net wins on the earlier lists and 16 with both decks modified. None of the 140 Worlds lists contained a card with that ability.

## Reproduce

From `game/` at this change, freeze the previous pilot and run paired Hard games. The first seat is the Corp. The review command takes league JSON lines and rejects modified lists or a replay that fails to match its winner and action count. Its first window includes the winner after playing to completion. The `won` field records a win during the event. The output separates `setupGain` on the runs from `gain` during the event. The `stops` counts describe the orders actually attempted, including any `runnerWin` during setup. Count seeds with a given reason to compare games.

```sh
work=$(mktemp -d)
git -C .. archive da89051e game ':!game/public' | tar -xf - -C "$work"
export BASELINE="$work/game/ai.ts" WORLDS_2026=1 RUNNER_REVIEW=1 CORP_REVIEW=1
mag=worlds26-03-runner,worlds26-06-runner,worlds26-07-runner,worlds26-09-runner,worlds26-11-runner
pair=worlds26-03-runner,worlds26-11-runner
swiss=nrdb97272,nrdb98045,nrdb98862,nrdb98924,nrdb98942,nrdb98973
compare() {
    SPLIT="$1" RUNNER="$2" ./with-bun bun league.ts evaluate "$3" "$4" baseline,baseline baseline,new
}
compare train "$mag" mag26-cut 30 > "$work/original.jsonl"
compare train "$mag" mag26-more 70 >> "$work/original.jsonl"
python3 -c 'import sys,json
for line in sys.stdin:
    g=json.loads(line)
    if g["r"]=="worlds26-03-runner" and g["variant"]=="baseline,baseline": print(line,end="")' \
  < "$work/original.jsonl" | ./with-bun bun bench/sweepWindows.ts > "$work/windows.jsonl"
compare train "" dive26-cut 30 > "$work/cut.jsonl"
compare train "$pair" dive26-extra 70 > "$work/extra.jsonl"
compare train "$pair" dive26-confirm 100 > "$work/confirm.jsonl"
compare test "" dive26-field 2 > "$work/field.jsonl"
compare test "$swiss" dive26-wide 6 > "$work/wide.jsonl"
python3 bench/summarize.py "$work/cut.jsonl" baseline,baseline
```

For the earlier 17 × 13 lists use the [same environment as the previous study](magdalene.md#reproduce) with this baseline. Run `dive26-regular 10` and `PERTURB=both` with `dive26-drift 10`. For the older Peter M and London comparison use `3c796813` as the Runner and `da89051e` as the Corp, as in that study.
