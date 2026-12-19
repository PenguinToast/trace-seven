# When the cheaper psi bid loses

[Original comparison](psi.md) · [Playing policy](../../AI.md#psi-games-and-close-decisions) · [Evaluator](../psiGames.ts)

## Replaying the flips

The [original study](psi.md) included 1,506 deals that reached a bid menu. The reference was the strategic bidder at `c7da91a4`. Uniform picked equally from the bids it could afford, using the same private draw as the reference. Both used the same policy for every other decision. I changed one seat at a time against the reference.

I compared the first bid where the two policies disagreed on the same board. A separate replay changed only that bid to uniform and resumed the reference policy for both seats. Subsequent draws and plays could diverge. The last column counts original losses recovered by that one switch. A recovery identifies a consequential decision, but does not establish which bid had the better odds before the reveal.

| Seat and first disagreement | Deals | Strategic gains | Strategic losses | Losses recovered by changing one bid |
|---|---:|---:|---:|---:|
| Corp, See How They Run | 400 | 41 | 57 | 56 |
| Corp, Adrian Seis | 189 | 37 | 27 | 24 |
| Corp, Konjin | 102 | 18 | 14 | 12 |
| Corp, Letheia Nisei | 44 | 6 | 6 | 5 |
| **Corp total** | **735** | **102** | **104** | **97** |
| Runner, See How They Run | 469 | 66 | 49 | 46 |
| Runner, Adrian Seis | 210 | 30 | 35 | 32 |
| Runner, Konjin | 93 | 15 | 4 | 4 |
| Runner, Letheia Nisei | 34 | 6 | 6 | 6 |
| Runner, Hyoubu Precog Manifold | 2 | 0 | 0 | 0 |
| **Runner total** | **808** | **117** | **94** | **88** |

The Corp bid **more** in 63 of its 104 losses and 51 of its 102 gains. The Runner bid less at all 808 first disagreements, gaining 117 games and losing 94. The one-bid switch also gave up wins. Across all deals, changing just that bid from uniform to strategic gained 95 and lost 106 as Corp, and gained 109 and lost 97 as Runner.

## What the bids bought

**See How They Run.** In 382 of the 400 Corp disagreements the Corp had no clicks left. Both outcomes already deal one damage. In 165 cases paying more changed net damage into core damage, yet those games gave the strategic Corp 22 gains and 31 losses. The one-bid comparison was similar at 21 gains and 31 losses.

In `mix-psi-final/nrdb99009/worlds26-03-runner/8`, the Corp had six points, one credit and no clicks on turn 17. Bidding one matched the Runner. The Corp ran out of R&D on turn 20. Switching just that bid to zero kept the credit, dealt core damage and let the Corp win on points on turn 19. The replay changes both money and damage type, so it cannot measure the credit in isolation.

The retained rule puts less weight on reducing a generous hand limit. It still values a small hand limit and a tag threat that can consume the Runner’s remaining margin. [Esa’s card definition](../../engine/cards/borealis/identity.ts) supplies the draw and sabotage reward, which can make the Corp prefer net damage while the trigger is available. The [position tests](../../tests/ai/psi.test.ts) cover the same board before and after that ability is spent.

**Adrian Seis.** Of the 35 Runner losses, the strategic bid opened the rest of the server in 19 where uniform would have accessed only Seis. Five kept the same access. Only 11 lost access by being cheaper. A match can also leave a dangerous upgrade in play or lead into damage. In `mix-psi-final/psi-manifold/worlds26-13-runner/15` the Corp had zero credits. Matching for free opened HQ with two cards in grip. Two Fujii Asset Retrieval steals flatlined the Runner. A bid of one instead let the Runner trash Seis and win four turns later. The Runner could not know those HQ contents. The live policy receives no such information.

**Testing the trade.** I left forced wins and payment checks intact and halved both sides’ credit prices in the payoff matrix. The Corp lost eight net wins and the Runner gained two. Removing those prices entirely gained the Corp seven and cost the Runner nine. The Corp gained 21 on See How They Run and lost 14 on other effects combined, grouped by first disagreement. A blanket change would hide the different tradeoffs.

I also tried ignoring the Corp’s bid expense when the Runner could lose access to hidden cards. The intuition was that the Corp might happily spend its last credits defending an agenda. Against the original pilot, games first changing on Seis gained eight net Runner wins on the development deals, then lost seven on new deals and eight on separate Runner lists. I dropped this change and repeated the comparison.

## Does the change travel?

Replaying the original 1,506 games with the revised rule recovered 27 of the 104 Corp losses to uniform and three of the 94 Runner losses. It retained 91 of the 102 Corp wins and 113 of the 117 Runner wins that uniform missed. Including deals where the two earlier bidders had agreed on the winner, the Corp went from 781 to 791 wins and the Runner from 725 to 727. The pilot has to choose before seeing the other bid, so it cannot capture all the gains from the one-bid replays.

I then played 19,348 additional deals with the [same seven psi Corps](psi.md) against the Worlds Runners. Of these, 8,529 reached a bid. Each column counts wins for the indicated seat with the other seat fixed at the original strategic policy. The Corp and Runner columns therefore come from separate comparisons. The first two samples helped decide which changes to keep. I ran the final sample after making that choice.

| Runner pool | Deals | Reached a bid | Corp uniform | Corp original | Corp revised | Runner uniform | Runner original | Runner revised |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 15 cut lists, new deals | 6,720 | 2,925 | 1,450 | 1,477 | 1,487 | 1,376 | 1,448 | 1,460 |
| 58 separate Swiss lists | 6,496 | 2,883 | 1,312 | 1,351 | 1,365 | 1,477 | 1,532 | 1,552 |
| Final check, all 73 lists | 6,132 | 2,721 | 1,275 | 1,328 | 1,328 | 1,354 | 1,393 | 1,401 |
| **Total** | **19,348** | **8,529** | **4,037** | **4,156** | **4,180** | **4,207** | **4,373** | **4,413** |

In the final check the revised policy beat uniform by **53 Corp wins** and **47 Runner wins**. Relative to the original strategic policy the Corp gained and lost 91 games each, and the Runner gained 38 and lost 30. The approximate paired 95% intervals for the change were −0.97 to +0.97 percentage points for the Corp and −0.30 to +0.89 for the Runner. This is good evidence for strategic bids over uniform in these matchups. The incremental change remains uncertain.

Across all three samples the revised policy gained 24 Corp wins and 40 Runner wins over the original. Changing the opposing pilot to the revised policy moved those gains to 59 and five. The advantage over uniform held up against that opponent too, at 146 more Corp wins and 154 more Runner wins.

The clearest change was how the pilots spent credits. See How They Run was the first contest in 5,283 games. On those bids the Corp spent 2,934 credits instead of 4,952, with two-credit bids falling from 1,305 to 166. The Runner spent 1,161 instead of 1,518. At the first disagreement with the original strategy the revised Runner paid **more** 172 times, all with Esa. On the eight Esa lists the revised Runner won 377 of 601 games, up from 360. This subgroup includes the other changes to core damage valuation.

## Variety across difficulties

I re-evaluated eligible ordinary actions on the same board before applying the move. Across 1,890 games and 207,781 sampled decisions, repeating the same private draw reproduced every choice. Changing only the draw changed at least one decision in the following numbers of games. The 210 Worlds pairings contain no psi Corp, so the differences here are all from ordinary play.

| Difficulty | Games with a change out of 210 | Corp decisions changed | Runner decisions changed |
|---|---:|---:|---:|
| Easy | 150 | 182 | 95 |
| Medium | 172 | 256 | 134 |
| Hard | 131 | 172 | 59 |
| Adaptive | 167 | 235 | 124 |

The five additional depth checks covered Intro, Intro+ and the intermediate or highest depths used by Adaptive. All five varied. The Intro checks used a Medium Runner. Only fixed Hard received the opponent’s list.

To check playing strength, I changed one seat at a time against the previous pilot at the same difficulty, using eight deals each for 17 Corp and 13 Runner decks. These 1,768 deals per comparison cover the whole policy change, including psi games. The ranges are approximate paired 95% intervals in percentage points.

| Difficulty | Corp wins | Corp change | Runner wins | Runner change |
|---|---:|---:|---:|---:|
| Easy | 1,113 → 1,124 | +0.62 (−1.16 to +2.41) | 655 → 672 | +0.96 (−0.10 to +2.02) |
| Medium | 1,017 → 1,068 | +2.88 (+0.53 to +5.24) | 751 → 763 | +0.68 (−0.37 to +1.73) |
| Adaptive | 997 → 1,036 | +2.21 (−0.19 to +4.61) | 771 → 774 | +0.17 (−0.92 to +1.26) |

Most intervals span zero. The measurements support more varied play at similar strength. They cannot establish how a human will adapt to repeated matches.

## Reproducing the comparisons

Run from `game/` with a separate copy of the game at `c7da91a4` for the reference. Leave `AI_SALT` unset. In [psiGames.ts](../psiGames.ts), `base` uses the reference bidder, `first` switches just the first disagreement to uniform, and `new` uses the revised bidder. Each pair names the Corp first. Join rows on `seed`, keep nonempty `bids` arrays and compare the first differing bid in order. The ordinary action policy stays fixed across variants.

```sh
export BASELINE_GAME=/path/to/c7da91a4/game
export PSI_BASELINE="$BASELINE_GAME/ai/psi.ts"
unset AI_SALT CORP RUNNER
set -- base,base uniform,base base,uniform new,base base,new
SPLIT=train ./with-bun bun bench/psiGames.ts mix-psi-final 32 "$@" first,base base,first
SPLIT=train ./with-bun bun bench/psiGames.ts mix-psi-check 64 "$@"
SPLIT=test ./with-bun bun bench/psiGames.ts mix-psi-field 16 "$@"
SPLIT=all ./with-bun bun bench/psiGames.ts mix-psi-confirm 12 "$@"
```

Add `new,new uniform,new new,uniform base,new new,base` to compare against the revised opponent. To repeat the difficulty comparison including Adaptive, use the same reference directory and run the commands from [the last release with the Adaptive benchmark](https://github.com/PenguinToast/trace-seven/blob/11c045eef836ec4e8db4e7fd97fc89ebd10143de/game/league.ts).

```sh
export BASELINE="$BASELINE_GAME/ai.ts"
export CORP=built,mirror,spar-hb,spar-jinteki,spar-nbn,spar-weyland,adv-hb,adv-jinteki,adv-nbn,adv-weyland,switchyard,undertow,highwater,doubleblind,blackout,nrdb92415,nrdb92328
export RUNNER=docklands,conduit,spar-anarch,spar-criminal,spar-shaper,adv-anarch,adv-criminal,adv-shaper,nightshift,snowmelt,depthsounder,sidechannel,nrdb92519
SPLIT=all ./with-bun bun league.ts evaluate mix-levels 8 \
  baseline-easy,baseline-easy easy,baseline-easy baseline-easy,easy \
  baseline-medium,baseline-medium medium,baseline-medium baseline-medium,medium \
  baseline-adaptive,baseline-adaptive adaptive,baseline-adaptive baseline-adaptive,adaptive
```
