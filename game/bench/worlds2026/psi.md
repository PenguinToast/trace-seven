# Hard Skirmish bids and close calls

December 8, 2026 · [Policy](../../AI.md#psi-games-and-close-decisions) · [Worlds decks](README.md)

The [follow-up study](psi-losses.md) replays the first bid that differed, tests the hand-limit adjustment and checks play variation across Skirmish difficulties. The original comparisons below used `c7da91a4`.

The old Corp bid was a public function of its credits, HQ size and turn number. The old Runner always chose zero. Randomizing a bid hides those patterns, but can spend the credits needed to win the run. For example, if a visible Bellona would win the game, five available credits leave the Runner just one live bid. At six the Corp can guarantee a block with two. At seven the Runner can afford every bid and the steal.

## Testing the old tells

The [psi evaluator](../psiGames.ts) uses 15 cut Runner lists and seven Corp lists. The Corp pool has two presets, three Swiss lists and two legal variations of the Jinteki preset. One replaces Adrian Seis with Letheia Nisei and one replaces Mindscaping with Hyoubu Precog Manifold. No top-cut Corp list had a psi effect. In 32 deals per pairing, 1,506 of 3,360 deals reached a bid menu. The first contest was See How They Run in 945, Adrian Seis in 366, Konjin in 125, Letheia Nisei in 67 and Manifold in three.

All pilots use the same deterministic ordinary plays and follow-up policy here. Only the bids change. The scripted Runner tries to match the old public formula, falling back to zero if it cannot afford that bid. The scripted Corp bids one whenever possible to beat the old Runner’s zero. Neither sees a sealed choice. The comparisons below include only games reaching a bid, paired by deal. The ranges are approximate 95% intervals for the change in win percentage points.

| Side | Opposing bids | Comparison | Wins before → after | Gained / lost | Change in points |
|---|---|---|---:|---:|---:|
| Corp | Scripted | Old → strategic | 722 → 791 | 209 / 140 | +4.58 (+2.16 to +7.00) |
| Runner | Scripted | Old → strategic | 689 → 708 | 74 / 55 | +1.26 (−0.22 to +2.74) |
| Corp | Strategic | Old → strategic | 805 → 781 | 135 / 159 | −1.59 (−3.82 to +0.64) |
| Runner | Strategic | Old → strategic | 722 → 725 | 67 / 64 | +0.20 (−1.29 to +1.69) |
| Corp | Strategic | Uniform → strategic | 783 → 781 | 102 / 104 | −0.13 (−2.00 to +1.74) |
| Runner | Strategic | Uniform → strategic | 702 → 725 | 117 / 94 | +1.53 (−0.36 to +3.42) |

The clearest result was removing the Corp tell. When both sides had a choice on the first bid, the scripted Runner matched 1,100 of 1,143 old bids and 405 new bids. Against the scripted Corp, the Runner went from matching zero times to matching 289 times. The data do not establish a general advantage over uniform bidding. Grouped by the first psi card, Adrian Seis and Konjin account for 56 of the 69 extra Corp wins against the script. A game can have several contests.

Counting each side separately when it had a choice in the first contest, the Runner spent 423 credits across 1,321 deals compared with 1,209 under uniform bidding. The Corp spent 1,296 across 1,305 deals compared with 1,262 under uniform bidding. In the 162 cases where the Runner could only bid zero and the Corp had a choice, the Corp bid one 145 times and zero 17 times. The [position tests](../../tests/ai/psi.test.ts) cover forced blocks, reversing the preferred result to trash Seis, temporary credits, real encounter choices and retaining a damage operation.

## Playing the lockdown

With the revised bids alone, Manifold was legal in 366 of the 480 deals with that list and was never played. The generic operation fallback rejected every opportunity. A first attempt spent the final click covering a promising target in 193 games, often HQ. It lost 15 net wins against the same Runner, including seven on the 40 deals where it first covered a remote. Protecting a possible score could displace advancing it.

The retained rule checks for a reachable winning steal or a winning score the Corp can fund next turn. It accounts for the ice, a bid and the card leaving HQ. That restored the original 241 wins in the 480 deals. On 2,100 fresh deals with the same lists, the Corp went from 1,048 to 1,057 wins, gaining 18 and losing nine. Only 51 deals actually reached a Manifold bid menu. The small change (+0.43 points, −0.06 to +0.91) leaves room for uncertainty.

## Ordinary decisions

An initial trial that also varied draw, credit and setup decisions cost the Runner 19 wins in 1,260 development deals. The retained policy limits variation to comparable destinations and ice choices. In one additional deal for each of the 210 top-cut pairings, all 25,450 sampled action menus repeated exactly with the same seed. Changing only the policy salt changed at least one choice in 131 games, including 172 Corp decisions and 59 Runner decisions.

The full comparison changed one pilot at a time against the earlier fixed Hard pilot at `6c5ac29a`. The cut used 15 deals per pairing and the separate Swiss lists used two. Across the 9,298 deals the Corp went from 4,783 to 4,766 wins (−0.18 points, −0.94 to +0.57) and the Runner went from 4,515 to 4,543 (+0.30 points, −0.14 to +0.75). This supports more varied practice at similar measured strength. Self-play cannot establish how often a person will find a different exploit.

## Reproducing the comparisons

Run from `game/`. The first command writes one row per deal and policy pair. For a matched comparison, join by `seed`, select variants by `variant` and keep rows with a nonempty `bids` array. A single forced zero can be resolved automatically by the engine. Repeated variants with identical bid histories share a simulation. Set `CORP=psi-manifold` for just that test list.

```sh
./with-bun bun bench/psiGames.ts mix-psi-final 32 \
  old,old old,read new,read uniform,read read,old read,new read,uniform \
  new,new uniform,new new,uniform old,new new,old > /tmp/psi.jsonl

# Point BASELINE at the earlier checkout with its own game and card modules.
export BASELINE=/path/to/earlier/game/ai.ts WORLDS_2026=1
SPLIT=train ./with-bun bun league.ts evaluate mix-cut 15 \
  baseline,baseline new,baseline baseline,new > /tmp/cut.jsonl
SPLIT=test ./with-bun bun league.ts evaluate mix-field 2 \
  baseline,baseline new,baseline baseline,new > /tmp/field.jsonl
cat /tmp/cut.jsonl /tmp/field.jsonl > /tmp/paired.jsonl
python3 bench/summarize.py /tmp/paired.jsonl baseline,baseline
```

The comparisons above leave `AI_SALT` unset. Change it to sample another policy draw without reseeding the deal. Keep salts separate when computing paired intervals. The league records the salt so the [run reviewer](../sweepWindows.ts) can reconstruct the game.
