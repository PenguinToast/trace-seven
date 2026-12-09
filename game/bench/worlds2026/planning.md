# Planning a turn on Hard

This study checks [Hard Skirmish](../../AI.md#revealed-cards-and-planning-the-turn) against recorded choices, then on fresh deals. Both seats get the two starting lists and only their own view of the game. A list can tell the Runner that the Corp *could* score for lethal damage. A public reveal can establish that a specific card is in HQ. The pilot treats these as different kinds of evidence.

Across the [Worlds field](#worlds-2026-self-play) the revised Runner gained **1.82 percentage points** against the previous Corp and the Corp gained **0.64** against the previous Runner. [Moving draws earlier](#when-to-draw) changed both pilots’ turns substantially. The isolated test was too close to attribute either win-rate gain to that rule alone. [The largest remaining tradeoffs](#what-decided-the-games) are protecting centrals while scoring and contesting remotes while staying alive.

## Replaying losses

The December 8, 2026 review covered 52 finishes against 17 opponents through 4:31 p.m. Pacific. Excluding concessions, 38 of 49 included a rewind. We reconstructed the menu, memory and private decision sample at each move on the played line. All 5,520 original AI choices matched the policy in use at that move, including six games that crossed releases. Releases 196 through 199 used the same policy.

Here are the 33 losses. Each comparison gives the revised pilot the history of the *recorded* line. Differences count decisions on identical boards. They do not measure games won.

| Release at the decision | AI choices | Changed from that release | Changed from release 199 |
|---|---:|---:|---:|
| 175, 177, 181 | 221 | 31 | 22 |
| 187 | 41 | 0 | 0 |
| 192 | 2,318 | 182 | 166 |
| 196–199 | 837 | 43 | 43 |
| **Total** | **3,417** | **256** | **231** |

Against release 199 the Corp changed 72 of 2,157 decisions across 19 of 21 losses. The Runner changed 159 of 1,260 across all 12 losses. The new pilot’s knowledge matched the board in all 637 decisions with remembered R&D positions and 190 with a remembered opposing hand card across the 52 games.

### Short continuations

We let the pilot act from the decision of interest and used recorded opposing moves where still legal. These lines show what was available. A person can respond differently. Here the release refers to the policy at the decision in question.

- **An Archives win (192).** Esâ took a credit before Creative Commission, played Mutual Favor next turn, installed Begemot, broke both barriers and trashed Leech to pay for SDS Drone Deployment. It won 7–4 against the recorded Corp turn.
- **Two R&D steals (199).** Starting on the human Runner’s side of a Corp loss, Hard used Stargate to trash the ice between two agendas, then ran twice and won 8–4. As Corp, Hard saved six credits on ice the Runner could remove immediately. That defense alone did not stop the win.
- **Two earlier scores (196 and 197).** Epiphany stopped inspecting the same cards, took credits and named the known ice with Balanced Coverage. It scored Tomorrow’s Headline for a 6–2 lead. In another game the Corp rezzed Spin Doctor before installing spare ice, filled two protected remotes with Top-Down Solutions and scored Send a Message for a 6–3 lead. Both scores came three turns earlier.
- **Five flatlines.** Three Esâ positions ended in lethal Azef Protocol scores. The revised lines survived on one, one and two cards. In the fourth, removing the last tag disabled End of the Line. Against Thule, Loup funded Carmen, kept all three breakers and survived three damage with an empty grip.

Two Azef lines needed substitutions because avoiding core damage changed sabotage and the Corp hand. In one the Corp sacrificed a different ice. In the other it could no longer play the recorded Retribution. In a separate constructed test we restored Retribution and trashed Marrow. The Runner survived the score with zero cards. These are local survival checks.

### Playing out the rest of the game

We also branched at the **first** difference from release 199 and replaced the human with a fixed release-199 opponent. After that decision we repeated each continuation with the original decision samples and 15 alternate sets of samples shared by both pilots. All 16 start from the same position.

| Seat | Positions | Wins with original samples, old → new | Wins including all samples, old → new | Positions improved / tied / worse |
|---|---:|---:|---:|---:|
| Corp | 19 | 2 → 8 | 50 → 156 of 304 | 11 / 6 / 2 |
| Runner | 12 | 4 → 7 | 55 → 95 of 192 | 5 / 4 / 3 |

In the Retribution game, branching as early as turn two cost the Runner all 16 wins. On the original samples its run on the last remote failed and the Corp scored out 7–1. A late survival line can work even when earlier play loses the game. These are selected losing positions with repeated trials, so the counts do not estimate win rates against people.

## Fresh deals with the live pairings

Each distinct deck pairing from the 49 games got 240 fresh opening deals, changing only the AI seat against release 199. Private recordings and decklists stay out of the repository. Intervals throughout are approximate paired 95% margins in percentage points over deals. They exclude uncertainty about which people or decks will play.

| AI seat | Pairings | Deals | Previous wins | Revised wins | Change in points |
|---|---:|---:|---:|---:|---:|
| Corp | 12 | 2,880 | 1,576 | 1,672 | +3.33 ± 1.84 |
| Runner | 4 | 960 | 414 | 427 | +1.35 ± 3.86 |

The Corp had 107 fewer losses to remote steals and 17 fewer to R&D steals. HQ losses rose by 18 and exhaustion by nine. Weighting pairings by their observed frequency gives +3.56 ± 2.14 points for the Corp and +1.27 ± 6.62 for the Runner. One pairing accounted for 15 of 18 Runner appearances.

Runner flatlines fell from 108 to 70. Of 98 avoided flatlines, 27 became wins and 71 became losses on points. There were 60 new flatlines. Against Thule, Loup’s flatlines fell from 74 to 46, but losses to remote scores rose from 104 to 137 and wins fell from 43 to 39. The opportunity is to fund a contest while rebuilding grip.

## Worlds 2026 self-play

The [published field](README.md#field) has 67 Corp and 73 Runner lists. We crossed all 4,891 distinct pairs, four new deals per pair. An independent set of 20 deals for each of the 210 top-cut pairings checks the smaller field separately. Both sets use fresh seeds. Public decklists also featured in development, so these results measure play on new deals with familiar lists.

On each of the 23,764 deals we played all four combinations of release 199 and the revised pilot on the same rules engine. Each row changes one seat and keeps the opponent fixed. Initial draws and the method for sampling moves are the same. Later cards, legal actions and samples can diverge.

| Field | Seat | Opponent | Deals | Wins, old → new | Wins gained / lost | Change in points |
|---|---|---|---:|---:|---:|---:|
| All lists | Corp | Previous | 19,564 | 9,920 → 10,046 | 2,006 / 1,880 | +0.64 ± 0.62 |
| All lists | Runner | Previous | 19,564 | 9,644 → 10,001 | 3,811 / 3,454 | +1.82 ± 0.85 |
| All lists | Corp | Revised | 19,564 | 9,563 → 9,719 | 2,048 / 1,892 | +0.80 ± 0.63 |
| All lists | Runner | Revised | 19,564 | 9,518 → 9,845 | 3,761 / 3,434 | +1.67 ± 0.85 |
| Top cut | Corp | Previous | 4,200 | 2,169 → 2,172 | 412 / 409 | +0.07 ± 1.34 |
| Top cut | Runner | Previous | 4,200 | 2,031 → 2,083 | 784 / 732 | +1.24 ± 1.82 |
| Top cut | Corp | Revised | 4,200 | 2,117 → 2,155 | 426 / 388 | +0.90 ± 1.33 |
| Top cut | Runner | Revised | 4,200 | 2,028 → 2,045 | 771 / 754 | +0.40 ± 1.82 |

Against the previous opponent, 38 of the 67 Corp lists gained wins, 27 lost wins and two tied. For the Runner those counts were 53, 17 and three. The 12,296 deals between two non-cut lists gave +0.63 and +2.10 points for the Corp and Runner respectively. The 6,428 deals with one cut list gave +0.48 and +1.70. There is substantial uncertainty on individual lists and in the separate cut sample.

### What decided the games

Each row counts the change in games ending a particular way against the previous opponent. A higher number helps the seat named in the first column.

| Winner | Ending | Changing the Corp | Changing the Runner |
|---|---|---:|---:|
| Corp | Score in a remote | +89 | −63 |
| Corp | Other score | +17 | +9 |
| Corp | Runner flatline | +20 | −303 |
| Runner | Steal from a remote | −411 | +65 |
| Runner | Steal from R&D | +165 | +196 |
| Runner | Steal from HQ | +53 | +140 |
| Runner | Steal from Archives | +1 | −24 |
| Runner | R&D exhausted | +66 | −20 |

**Corp.** Of 1,032 deals that no longer ended on a remote steal, 433 became wins and 599 ended in a different loss. There were 621 new remote losses. R&D took more of the final steals, although exactly 812 wins flipped into R&D losses and 812 R&D losses flipped into wins. The extra 165 R&D losses came entirely from a change in how losses ended. AU Co. lost 94 fewer games on remotes and 103 more on HQ and R&D combined. In the top-cut sample, 109 fewer remote losses were nearly canceled by 82 extra HQ and R&D losses and 26 extra deckouts. Waiting to score still risks giving the Runner another central breach.

**Runner.** Flatlines fell from 2,438 to 2,135. Of 1,529 deals where a flatline was averted, 923 became wins and 606 ended in a Corp score. There were 1,226 new flatlines. Vic and MuslihaT together gained 208 wins. Across Loup’s lists, flatlines fell by 42 but losses to remote scores rose by 73. Net wins fell by 32 on 1,340 deals. Magdalene lost four wins on 1,876 deals across the full field and gained 33 on 1,400 in the cut. In the full field Whiteblade111 went from 100 to 102 wins in 268 deals, and the shared Peter M and London Runner from 104 to 109. Both changes are small compared with the uncertainty on a single list.

### When to draw

If the pilot expects to draw or has clicks left without a useful plan, it tries to draw before committing those clicks. This includes taking a free draw before allocating ice. The rule protects immediate wins, first-action cards, urgently clearing a tag, a funded contest and setup that improves the draw itself. The Corp projects up to two plain plays or credit gains, including the rez money it needs. It can draw above the hand limit if it expects to play the surplus.

The denominator here is **turns with at least one basic draw**, against the previous opponent across the full Worlds field. Mandatory and free draws are excluded. “Last” means the first basic draw waited until one click remained and another action had already been taken.

| Seat | Turns with a basic draw, old → new | First click, old → new | Last click, old → new |
|---|---:|---:|---:|
| Corp | 43,563 → 46,885 | 12.0% → 33.8% | 46.8% → 23.0% |
| Runner | 123,772 → 146,719 | 30.7% → 64.3% | 20.7% → 3.8% |

In 220 other games we looked at turns with a later basic draw after excluding first-action plays and unavailable draws. Of these, 183/238 Corp and 362/588 Runner turns began at or above hand size. A later draw can also follow unexpected damage or an attack that changes the plan. The decision still estimates useful plays and can miss dependencies. It cannot guarantee that every later draw could have been anticipated.

In development an aggressive version of the draw rule cost the Corp 145 wins in 9,782 deals. Reserving income and re-evaluating the next click recovered 143 on those same deals. To isolate the final rule, we also replayed the first two fresh deals per pairing with only the [general draw-order decision](../../ai/sequencing.ts) disabled. The other new tactics and the release-199 opponent stayed in place.

| Seat | Wins with rule off → on | Change in points | First click, off → on | Last click, off → on |
|---|---:|---:|---:|---:|
| Corp | 5,010 → 5,001 | −0.09 ± 0.75 | 12.2% → 33.9% | 46.9% → 22.7% |
| Runner | 4,915 → 4,982 | +0.68 ± 1.20 | 30.6% → 64.4% | 20.6% → 3.8% |

The rule shifted when and how often the pilots drew. Its separate effect on wins is uncertain. In this comparison Loup lost 16 wins on 670 deals, including 21 more losses to remote scores. The general rule also cost the Corp 30 remote scoring wins and gained 20 flatlines.

## Card coverage and replay safety

Across the 95,056 Worlds games, all 903,267 decisions with a remembered R&D position and 1,043,858 with a remembered hand card agreed with the underlying board. A decision can appear in both totals.

Stargate, Federal Fundraising and Epiphany are absent from this Worlds field. Only one Runner has Cataloguer. Twelve additional pairings exercise public reveals, private reorders, replacement breaches and filtered looks. An initial run caught **54 games out of 960** with incorrect Runner knowledge. In 53 games it carried the wrong card into its HQ estimate. In one it retained the wrong order in R&D. Turn-start effects can reorder R&D after a reveal, and the Corp can trash the reordering asset before the Runner gets a decision. Hard now forgets the order when that sequence is possible. This final correction covers an asset absent from the Worlds comparisons. We repeated the recorded decisions and targeted lines and obtained the same results.

Replaying the 960 deals and adding 960 new ones gave zero errors across 143,686 checks of R&D and 33,557 checks of the opposing hand. A further 960 deals using the reusable league presets passed 70,195 and 17,453 checks respectively. The diagnostic checks only asserted knowledge. It does not detect every case where the pilot forgets something useful.

At Easy, Medium and Hard without a list, 49,514 decisions and scores in 219 games matched release 199. On 73 open-list Hard games all 18,764 choices and scores repeated after serializing and restoring the decision memory. The [archived benchmark](../scores.json) still matches on 1,296 games. No model was refit.

## Reproducing the public comparisons

Run from `game/` with a separate copy of the game at `466e3826` for the release-199 pilot. The order of each pair is Corp, Runner. For the exploratory draw comparison, make a separate copy of the new pilot with `drawFirst` returning `best` immediately. Run the first two deals per pairing with each pilot in turn and join on seed and seat. Leave all other policies, including Spin Doctor and scoring, unchanged.

```sh
export BASELINE=/path/to/466e3826/game/ai.ts
export WORLDS_2026=1 CORP_REVIEW=1 PLAN_REVIEW=1
unset AI_SALT CORP RUNNER SHARD SHARDS PERTURB
set -- baseline,baseline new,baseline baseline,new new,new
SPLIT=all ./with-bun bun league.ts evaluate scoring-windows-all 4 "$@" > /tmp/plans-all.jsonl
SPLIT=train ./with-bun bun league.ts evaluate scoring-windows-cut 20 "$@" > /tmp/plans-cut.jsonl
python3 bench/summarize.py /tmp/plans-all.jsonl baseline,baseline
```

[The planner audit](../planReview.ts) compares both seats’ observations to the hidden cards **after** the choice. Neither the cards nor the counters go back to the pilot. Order choices are excluded while the new order is pending. With the extra lists enabled, run the following to exercise the less common card interactions.

```sh
unset WORLDS_2026
SPLIT=all EXTRA_PLANNING=1 PLAN_REVIEW=1 \
  CORP=adv-nbn,nrdb92415,worlds26-06-corp,au-co-order \
  RUNNER=snowmelt,nrdb99175,hiram-order \
  ./with-bun bun league.ts evaluate open-reorders 80 new,new
```
