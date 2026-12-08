# How Hard plays Magdalene

December 7, 2026 · [Worlds field and original comparison](README.md)

The [follow-up on Deep Dive and damage](deep-dive.md) replays the 726 Whiteblade111 losses without the event and the extra flatlines on Peter M and London’s shared list.

We replayed the losses with the Hard pilots that shipped after the Worlds import, then compared changes using the same opening deals. In the [original report](README.md#runner-lists), each new pilot faced the *previous* opposing pilot. Here the starting point is the released pair (`3c796813`). This accounts for the different totals on the same seeds.

## Did the identity work?

Yes. On the original 420 deals with [Whiteblade111’s list](https://tournaments.nullsignal.games/tournaments/5132/players/60459/view_decks?back_to=standings), the old Runner made 930 installs with Magdalene. Each choice was followed through payment and any memory decisions until the selected card appeared in play. A full grip, a discard and an actual offer are different events.

| Same 420 deals against the previous Corp | Previous Runner | Revised Runner |
|---|---:|---:|
| Games with no legal install offered | 47 | 26 |
| Games passing every offer | 15 | 15 |
| Games with at least one completed identity install | 358 | 379 |
| Offers with at least one legal card | 1,287 | 2,028 |
| Completed identity installs | 930 | 1,432 |
| Runner wins | 105 | 172 |

Of 357 original passes, 286 offered only titles already in the rig. On the other 71, a copy of an uninstalled title was still in the grip. For example, on turn two of `wc26-final/worlds26-06-corp/worlds26-03-runner/24`, the Runner deliberately discarded Simulchip for the install, declined with two credits left, then spent a click installing a copy next turn. The spare copy had been counted as if it already worked. Some passes remain useful, especially when an install would cost a working program or two points of hand size.

## What the losses showed

[London’s account](https://netrunnerdb.com/en/decklist/98916) credits Whiteblade111’s Madani and DZMZ setup and explains how the shared Peter M and London deck turns it into a small number of high-impact runs. The registered lists differ in their finish. Whiteblade111 runs two Deep Dives and three Basilar Synthglands. Peter M and London use three Khusyuks and three Burners. Three other top-cut Magdalene decks have no Madani at all.

- **Use the rig already in play.** On turn six of `wc26-final/worlds26-05-corp/worlds26-03-runner/0`, both pilots fetched Gauss with Muse. The old one missed the installed breaker, went to R&D, left the card and eventually lost 2–7. Changing only the handling of installed tools on hosts made the Runner challenge Server 1, steal Superconducting Hub and win 7–6. That change alone took Whiteblade111 from 199 to 260 wins on 910 development deals.
- **Draw into installs and price the next turn.** With a full grip the Runner can draw for a useful discard and save an install click. DZMZ copies stack when the remaining programs can use the extra discount. An extra click from Basilar is worth more early, provided the reduced hand limit can withstand the Corp’s remaining damage. Adding the draw and extra-click decisions to the hosted tool fix took the same 260 wins to 310.
- **Time the paid ability.** The original Whiteblade111 pilot never used Madani’s host action. An early experiment that rushed Madani activations lost 22 net wins on 420 deals. Instead, batch distinct useful programs when one can pay off immediately. Install income between runs, leave Gauss or Euler available for its installation bonus during an encounter, and avoid spending the same install twice when pricing a route. Protect useful hosts and trade depleted income first.
- **Choose the finish from the cards.** Keep Deep Dive and budget for all three centrals. For Khusyuk count matching positive printed costs on installed cards and select a single target from the search. In isolation this took the shared list from 100 to 135 wins on 420 deals. Experiments spending Burner more freely gave no reliable extra win margin, so this change leaves its timing alone.

These were development experiments. Their effects overlap. The [policy](../../AI.md#magdalene-and-hosted-programs) uses card metadata, the registered lists and the seat’s view. It receives no pilot names, rankings, hidden hands or shuffled order.

## Fresh deals

Each cell shows previous → revised **Runner wins**, holding the stated Corp fixed. The previous Corp isolates Runner changes. The revised Corp also recognizes a breaker installed on another card when pricing defenses. Each top-cut row uses 100 deals against each of 14 distinct Corps. Each separate Swiss row uses 12 deals against each of 53 published Corps.

| Runner | Deals | Previous Corp | Revised Corp | Gain against revised Corp |
|---|---:|---:|---:|---:|
| Whiteblade111 | 1,400 | 296 → 556 | 291 → 499 | +14.9 pp |
| davz131 | 1,400 | 500 → 587 | 505 → 552 | +3.4 pp |
| laura_42 | 1,400 | 539 → 611 | 539 → 611 | +5.1 pp |
| sebastiank | 1,400 | 556 → 637 | 556 → 637 | +5.8 pp |
| Peter M and London | 1,400 | 374 → 568 | 383 → 509 | +9.0 pp |
| **Five cut lists** | **7,000** | **2,265 → 2,959** | **2,274 → 2,808** | **+7.6 pp** |
| [Swiss 98045](https://netrunnerdb.com/en/decklist/98045) | 636 | 221 → 256 | 212 → 237 | +3.9 pp |
| [Swiss 98924](https://netrunnerdb.com/en/decklist/98924) | 636 | 202 → 257 | 199 → 248 | +7.7 pp |
| **Two Swiss lists** | **1,272** | **423 → 513** | **411 → 485** | **+5.8 pp** |

Against the revised Corp, the five cut lists converted 1,405 losses and gave up 871 wins. The paired 95% interval for the change was +6.3 to +9.0 percentage points. The Swiss pair converted 226 losses and gave up 152 wins (+2.8 to +8.8 points). These intervals describe variation over deals in these matchups. The two Swiss lists share several tools with the cut and the smaller Swiss improvement individually includes zero in its interval.

**Whiteblade111 improved against all 14 Corps**, but the revised pair still won only 499 of 1,400 as Runner. The previous Runner against that same Corp lost 998 on points and 111 to flatlines. The new Runner lost 808 on points and 93 to flatlines. Completed identity installs rose from 3,113 to 4,808, basic credit clicks fell from 15,939 to 13,167 and Deep Dives rose from 272 to 422. In 726 of the 901 remaining losses the Runner never played Deep Dive. That includes games where the event never arrived or the sweep was unaffordable. It does not establish 726 missed plays.

The shared Peter M and London list went from zero Khusyuk plays to 2,233 with 1,062 steal choices against the revised Corp. Its flatline losses also rose from 90 to 118. Surviving while setting up the next run remains a weakness.

## Does this help unrelated decks?

These checks change only the Runner and use the previous Corp. The uniform Worlds samples include the first 30 cut and two Swiss repetitions above. They exclude the extra repetitions specific to Magdalene.

| Sample | Deals | Previous → revised Runner wins | Wins gained / lost |
|---|---:|---:|---:|
| All 210 cut matchups | 6,300 | 2,806 → 3,008 | 466 / 264 |
| Cut excluding Magdalene | 4,200 | 2,116 → 2,115 | 5 / 6 |
| All 3,074 Swiss matchups | 6,148 | 2,917 → 2,930 | 103 / 90 |
| Swiss excluding Magdalene | 5,936 | 2,848 → 2,850 | 65 / 63 |
| 17 earlier Corps × 13 Runners | 2,652 | 1,133 → 1,156 | 61 / 38 |
| Same field with three playsets changed per side | 2,652 | 1,038 → 1,031 | 37 / 44 |

Most of the Worlds improvement comes from Magdalene. The changed-deck check slipped by 0.26 points (paired 95% interval −0.93 to +0.40). There is little evidence of a broad improvement on unfamiliar combinations.

## Reproduce

Run from `game/` at this change. `RUNNER_REVIEW=1` adds per-game counters only during evaluation. `offers` counts real identity prompts with legal targets, `accepted` counts selected cards, and `installed` checks the selected card’s unique ID in play. `midRunActivations` counts use of the paid install ability, including single-target cases. It is separate from the identity count. The Corp is the first seat in each variant.

```sh
work=$(mktemp -d)
git -C .. archive 3c796813 game ':!game/public' | tar -xf - -C "$work"
export BASELINE="$work/game/ai.ts" WORLDS_2026=1 CORP_REVIEW=1 RUNNER_REVIEW=1
mag=worlds26-03-runner,worlds26-06-runner,worlds26-07-runner,worlds26-09-runner,worlds26-11-runner
swiss=nrdb98045,nrdb98924
SPLIT=train RUNNER="$mag" ./with-bun bun league.ts evaluate wc26-final 30 baseline,baseline baseline,new > "$work/original.jsonl"
compare() {
    SPLIT="$1" RUNNER="$2" ./with-bun bun league.ts evaluate "$3" "$4" baseline,baseline baseline,new new,baseline new,new
}
compare train "$mag" mag26-cut 30 > "$work/mag.jsonl"
compare train "$mag" mag26-more 70 >> "$work/mag.jsonl"
compare test "$swiss" mag26-field 2 > "$work/swiss.jsonl"
compare test "$swiss" mag26-swiss 10 >> "$work/swiss.jsonl"
python3 bench/summarize.py "$work/mag.jsonl" new,baseline
python3 bench/summarize.py "$work/swiss.jsonl" new,baseline
```

For the two uniform fields, omit the Runner filter and compare `baseline,baseline baseline,new` on `mag26-cut 30` and `mag26-field 2` with their respective splits. For the earlier lists, use these settings in the same shell.

```sh
unset WORLDS_2026
export SPLIT=all OPEN_LISTS=1
export CORP=built,mirror,spar-hb,spar-jinteki,spar-nbn,spar-weyland,adv-hb,adv-jinteki,adv-nbn,adv-weyland,switchyard,undertow,highwater,doubleblind,blackout,nrdb92415,nrdb92328
export RUNNER=docklands,conduit,spar-anarch,spar-criminal,spar-shaper,adv-anarch,adv-criminal,adv-shaper,nightshift,snowmelt,depthsounder,sidechannel,nrdb92519
./with-bun bun league.ts evaluate mag26-regular 12 baseline,baseline baseline,new > "$work/regular.jsonl"
PERTURB=both ./with-bun bun league.ts evaluate mag26-drift 12 baseline,baseline baseline,new > "$work/drift.jsonl"
```
