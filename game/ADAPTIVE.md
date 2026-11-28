# Adaptive opponents

Choose **Opponent skill → Adaptive** in Skirmish or under **Deck, strategy & difficulty** in a campaign briefing. The opponent’s name shows the current difficulty. The result screen shows the final setting. Each seat starts at Medium until it has a qualifying game. The three fixed levels remain available and never adjust.

## What changes during play

The opponent plays as Apprentice, Operator or Architect for a whole turn. It can change by one level at the start of its own turn. There are no free credits, altered draws or deliberate concessions. Taking the lead doesn’t make the opponent stronger. Losing an agenda to a lucky access doesn’t make it weaker.

The [observer](ai/adaptive.ts) sees the same pre-move board, legal plays and starting decklist as the human seat. It remembers the player’s actual choices, including private accesses, in a separate memory. All three policies rank the position using those observations. Only the tier number is passed to the opponent. It decides what to play using its own seat and its own memory. No model calls or external services are involved.

- Only ordinary action-phase plays can influence the estimate. Timing prompts, payment choices, scripted exercises, detailed trash and break selections and forced plays provide no skill signal.
- At least one policy must recommend the chosen play. The observer also accepts alternatives within 0.5 of a policy’s best score. It compares scores within each policy. If multiple tiers are plausible, the whole range between them is plausible. It withholds judgment on a line none of them suggested.
- For each informative decision, the signal is the distance and direction from the current estimate to the nearest plausible tier. Signals can cancel. Their combined effect is capped at 0.35 tier per turn. Switching requires a distance of 0.55 from the present tier. A first-time player needs at least two informative turns to move away from Medium.

## Learning between games

Results correct for imperfect move estimates. The [server](server/adaptive.ts) reads two numbers from the most recently finished eligible Adaptive Skirmish on the same side. It carries forward the move estimate, keeps 90% of the result adjustment and adds 0.32 for a win or subtracts 0.32 for a loss. Their sum stays within the three available levels. If the plays give no signal, two consecutive wins or losses from Medium can still change the starting tier.

Eligibility requires an agenda win, flatline or R&D exhaustion with no rewind. Fixed levels, campaign results, concessions, puzzles, guided lessons and multiplayer don’t train Adaptive. Starting a new game resets both seat memories. The campaign can use the Skirmish starting estimate and adjust within a chapter. Selecting Adaptive carries the preference through the same story. There’s no separate account rating.

Each recorded decision checkpoints the two memories separately. Rewinding restores the observations, pending evidence and tier at that point, including the original starting estimate at step zero. Rewinding a completed result removes it from consideration for future games. Existing games retain their own starting estimate.

## Why use a second observer?

[Intrinsic Chess Ratings](https://cdn.aaai.org/ojs/7951/7951-13-11479-1-2-20201228.pdf) estimates skill from the quality of decisions under a strong evaluator. [Maia](https://arxiv.org/abs/2006.01855) shows the difference between predicting human moves and playing strong chess. [AlphaDDA](https://arxiv.org/abs/2111.06266) adjusts the strength of a board-game agent during play. [AIVAT](https://arxiv.org/abs/1612.06915) illustrates how much chance matters when measuring play in an imperfect-information game.

Our design draws on these findings but uses its own heuristic. Architect has blind spots, and a single hidden card can turn a sound decision into a loss. We restrict the observer to the player’s information at decision time, abstain on ambiguous plays and check the result over multiple games. The policy scores are not win probabilities. We chose the thresholds for this game.

## Does the observer help?

We compared Adaptive with a fixed Operator and a bot that only adjusts between games based on results. The simulated players were the three fixed policies from `5966ae1`. Each played both sides of all 12 matchups in each sparring set. For each pairing, side and skill we ran four independent series of six consecutive games, starting each series at Medium. All three opponents got the same deals. That's 1,728 games per opponent per set and 10,368 in total.

For each of the six player groups (side × difficulty), we took the absolute difference between the player's win rate and 50%. The table averages those six gaps. We also counted games where both sides reached four agenda points, a rough measure that misses close flatlines. [Counts by seat, difficulty and game in the series](bench/adaptive.csv) include how often the opponent changed level.

| Decks | Opponent | Player wins | Average gap | Both reached four |
| --- | --- | ---: | ---: | ---: |
| Faction | Fixed Medium | 54.6% | 9.1 pp | 45.0% |
| Faction | Results only | 52.8% | 7.5 pp | 44.4% |
| Faction | Adaptive | 50.3% | 3.7 pp | 46.1% |
| Advanced | Fixed Medium | 50.7% | 10.0 pp | 37.6% |
| Advanced | Results only | 49.5% | 9.2 pp | 38.7% |
| Advanced | Adaptive | 49.0% | 6.9 pp | 40.9% |

The observer helped most with strong players. With Faction decks, the strongest Runner won 71.9% against fixed Medium and 55.9% against Adaptive. With Advanced decks, it won 56.6% and 50.0% respectively. The two weaker Runner policies still won only 37.5% and 38.5% against Adaptive on Advanced lists. The weakest Corp moved further from even, winning 58.0% instead of 50.3%.

These simulated players share much of the observer's code. It may recognize them more readily than people with different strategies. Repeating the same matchup also makes the last result more relevant than it would be after changing decks. Human enjoyment, performance across deck changes and skill outside the three levels remain unmeasured.

## World Championship decks

The [six bundled Worlds lists](data/worlds.json) include champions and top-cut finishers from 2025 and 2026. We played all nine Corp–Runner pairings, including across years, with the lists unchanged. The 2025 decks can be played in Open NSG. See [AI tactics](AI.md#tactics-from-the-worlds-lists) for the lines we found.

For every shuffle we played four configurations. In the [paired counts](bench/worlds-ai.csv), the first letter denotes Corp and the second Runner. `b` is the earlier pilot at `5966ae1` and `n` is the revised pilot. Corp gain compares `nn` with `bn`. Runner gain compares `nn` with `nb`. The opposing pilot stays fixed at the revised version in each comparison. Ranges are approximate 95% intervals in percentage points, computed from the standard error of the paired differences in win indicators.

| Difficulty | Deals | Games | Corp gain | Runner gain |
| --- | ---: | ---: | ---: | ---: |
| Apprentice | 900 | 3,600 | +13.9 ± 2.6 | +0.6 ± 1.0 |
| Operator | 900 | 3,600 | −0.1 ± 0.4 | +0.9 ± 1.7 |
| Architect | 1,800 | 7,200 | +7.8 ± 2.0 | +8.9 ± 1.9 |

Architect gained 5.2 points with Precision Design, 15.7 with Epiphany and 2.5 with AU Co. Its Runner gains were 11.3 points with MuslihaT, 7.0 with Sebastião and 8.5 with Hoshiko. Most of the Runner gain came against AU Co. With both pilots updated, flatlines in those 600 games fell from 412 to 241. Under Apprentice, Precision Design won 103 of 300 games, up from eight when both pilots used the old policy. Operator showed little net change.

## Fixed levels against each other

On the final Advanced lists, we used a separate 32 shuffles × 12 pairs for every combination of fixed levels. Cells show Corp wins out of 384 games. Higher levels won more in both seats overall. The step from Medium to Hard helped the Runner most. Against the Medium Runner, the two higher Corp levels were nearly tied.

| Corp ↓ / Runner → | Easy | Medium | Hard |
| --- | ---: | ---: | ---: |
| Easy | 238 | 204 | 111 |
| Medium | 260 | 223 | 154 |
| Hard | 271 | 226 | 184 |

See [sparring balance](SPARRING.md#current-results) for the larger matched sample with both sides at the same level and the effect of changing the decks.

## Reproduce

Run in `game/`. Only the archived AI code changes in the control. It uses the same catalog, rules and shuffled deals. The programs print results to standard output and need no user data.

```sh
prev=$(mktemp -d)
git archive 5966ae1 ai.ts ai/ | tar xf - -C "$prev"
for f in catalog.ts registry.ts story data; do ln -s "$PWD/$f" "$prev/$f"; done
./with-bun bun build "$prev/ai.ts" --target bun --outfile "$prev/pilot.js"
export BASELINE="$prev/pilot.js"
WORLDS=1 OUTCOMES=1 LEVEL=hard ./with-bun bun policyEval.ts 200 worlds-dyn-01
WORLDS=1 OUTCOMES=1 LEVEL=medium ./with-bun bun policyEval.ts 100 worlds-dyn-01
WORLDS=1 OUTCOMES=1 LEVEL=easy ./with-bun bun policyEval.ts 100 worlds-dyn-02
SPARRING_SET=faction ./with-bun bun adaptiveEval.ts 4 adaptive-release-02
SPARRING_SET=advanced ./with-bun bun adaptiveEval.ts 4 adaptive-release-02
SPARRING=all SPARRING_SET=advanced ./with-bun bun selfplay.ts 32 dyn-cross-02
```
