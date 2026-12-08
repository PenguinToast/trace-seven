# Adaptive opponents

Choose **Opponent skill → Adaptive** in Skirmish or under **Deck, strategy & difficulty** in a campaign briefing. The opponent’s name shows the current difficulty. The result screen shows the final setting. Each seat starts at Medium until it has a qualifying game. The three fixed levels remain available and never adjust.

In Skirmish, Adaptive shares the [hand management, scoring and access tactics](AI.md#which-skirmish-tactics-transfer) for its current planning depth. Even at Hard it plays without the opposing decklist. Fixed Hard is the open-decklist option.

Every Adaptive Skirmish tier can [vary a close choice or mix psi bids](AI.md#psi-games-and-close-decisions). The observer still ranks the player’s moves without a random draw. Rewinding to the same decision restores the same choice.

## What changes during play

The Corp can play at **Intro, Intro+, Easy, Easy+, Medium, Medium+ or Hard**. The Runner has the same steps from Easy through Hard. Easy, Medium and Hard are the usual Apprentice, Operator and Architect. During play, Adaptive can move by half a level at the start of its own turn. There are no free credits, altered draws or deliberate concessions. Taking the lead doesn’t make the opponent stronger. Losing an agenda to a lucky access doesn’t make it weaker.

[Intro](ai/corp/intro.ts) favors affordable ice on a scoring remote, then protects agendas in HQ. Utility assets and upgrades take lower priority. It still scores, rezzes ice and takes available damage opportunities. Intro+ gives equal weight to the Intro and Apprentice install priorities. Story objectives keep their special defenses.

Easy+ and Medium+ [alternate planning depth](ai/context.ts) between the neighboring fixed levels on successive bot turns. Reactions on the following human turn use the same depth. A multi-click plan or a run can finish without switching policies. This costs one policy evaluation per decision and is deterministic on rewind. A half step describes an intermediate strategy. The win rate needn’t fall exactly halfway between those of its neighbors.

The [observer](ai/adaptive.ts) sees the same pre-move board, legal plays and starting decklist as the human seat. It remembers the player’s actual choices, including private accesses, in a separate memory. All three policies rank the position using those observations. Only the tier number is passed to the opponent. It decides what to play using its own seat and its own memory. No model calls or external services are involved.

- Only ordinary action-phase plays can influence the estimate. Timing prompts, payment choices, scripted exercises, detailed trash and break selections and forced plays provide no skill signal.
- At least one policy must recommend the chosen play. The observer also accepts alternatives within 0.5 of a policy’s best score. It compares scores within each policy. If multiple tiers are plausible, the whole range between them is plausible. It withholds judgment on a line none of them suggested.
- For each informative decision, the signal is the distance and direction from the current estimate to the nearest plausible tier. Signals can cancel. Their combined effect is capped at 0.45 level per turn. Switching requires a distance of 0.35 from the present level. The gap between the thresholds for moving up and down helps prevent oscillation.

A player who resembles a particular policy needn’t face the same policy on the opposite side. We calibrated the mappings below on the two sparring sets. Only the observer uses the player's starting list. It counts copies of cards outside Gateway and Elevation, excluding the identity. Between 0 and 40% it interpolates linearly so changing one card has little effect. This is a rough proxy for how demanding the lists are. A simple deck full of expansion cards or a complex boxed deck can be misjudged. The learning from game results can still move the opponent across the full range.

| Player | Apprentice-like plays | Operator-like plays | Architect-like plays |
| --- | --- | --- | --- |
| Corp | Easy | Medium | Hard |
| Runner, boxed cards only | Intro+ | Medium | Hard |
| Runner, 40% or more outside the boxes | Intro | Easy | Hard |

## Learning between games

Results correct for imperfect move estimates. The [server](server/adaptive.ts) reads two numbers from the most recently finished eligible Adaptive Skirmish on the same side. It carries forward the move estimate, keeps 90% of the result adjustment and adds 0.38 for a win or subtracts 0.38 for a loss. The starting level is the nearest available half step to their sum. At the extremes the correction can remember one win or loss beyond the limit. One reversal after a streak can leave the opponent at the same level. If the moves give no signal, results alone can move the opponent through the full range.

Eligibility requires an agenda win, flatline or R&D exhaustion with no rewind. Fixed levels, campaign results, concessions, puzzles, guided lessons and multiplayer don’t train Adaptive. Starting a new game resets both seat memories. The campaign can use the Skirmish starting estimate and adjust within a chapter. Selecting Adaptive carries the preference through the same story. There’s no separate account rating.

Each recorded decision checkpoints the two memories separately. Rewinding restores the observations, pending evidence and tier at that point, including the original starting estimate at step zero. Rewinding a completed result removes it from consideration for future games. Existing games retain their own starting estimate.

## Why use a second observer?

[Intrinsic Chess Ratings](https://cdn.aaai.org/ojs/7951/7951-13-11479-1-2-20201228.pdf) estimates skill from the quality of decisions under a strong evaluator. [Maia](https://arxiv.org/abs/2006.01855) shows the difference between predicting human moves and playing strong chess. [AlphaDDA](https://arxiv.org/abs/2111.06266) adjusts the strength of a board-game agent during play. [AIVAT](https://arxiv.org/abs/1612.06915) illustrates how much chance matters when measuring play in an imperfect-information game.

Our design draws on these findings but uses its own heuristic. Architect has blind spots, and a single hidden card can turn a sound decision into a loss. We restrict the observer to the player’s information at decision time, abstain on ambiguous plays and check the result over multiple games. The policy scores are not win probabilities. We chose the thresholds for this game.

## Why weaker Runners struggled

We replayed the original six-game series from `d8f89c4` with Apprentice and Operator Runners from `5966ae1`. Each of the following rows combines 288 deals per pilot.

| Opposing Corp | Runner wins | Flatlines | Corp agenda wins |
| --- | ---: | ---: | ---: |
| Adaptive at `d8f89c4` | 219 | 134 | 223 |
| Apprentice throughout | 220 | 138 | 218 |

In 137 of the weakest Runner’s 180 losses, the Corp used Apprentice throughout. Dropping to Easy sooner offered little help. Bangun and AU Co. accounted for 113 of the 134 flatlines. NBN won 87 of its 144 games on points. Substituting the safer Runner policies at `d8f89c4` reduced flatlines to 95, but the Corp took 250 games on points. The Runner needed more chances to contest agendas as well as survive.

## Current evaluation

**Advanced Runners got better odds. We haven’t established that individual games end closer.** On the original deals the two Runners won 143 and 130 of 288 games with the new controller, up from 108 and 111. The larger comparison below uses separate shuffles.

For each sparring set and player group we played 12 matchups × 16 independent series × six games. Each series starts at Medium with no history. Both controllers see the same deals, with the same decks and simulated players. [Counts by matchup](bench/adaptive-finer.csv) include changes in who won, flatlines, final levels below Easy, both sides reaching four points, and the sum of final point gaps with scores capped at seven. The table shows **simulated player wins** out of 1,152 games per cell, 27,648 games total.

| Player | Advanced, previous | Advanced, now | Faction, previous | Faction, now |
| --- | ---: | ---: | ---: | ---: |
| Runner · Apprentice | 37.6% | 46.2% | 43.0% | 54.7% |
| Runner · Operator | 37.4% | 46.7% | 47.7% | 49.5% |
| Runner · Architect | 52.3% | 54.3% | 53.5% | 54.1% |
| Corp · Apprentice | 58.8% | 56.2% | 53.9% | 55.6% |
| Corp · Operator | 54.3% | 54.5% | 47.7% | 46.5% |
| Corp · Architect | 50.5% | 51.4% | 55.3% | 56.4% |
| Mean absolute gap from 50% | 6.80 pp | 3.92 pp | 4.05 pp | 4.12 pp |

The gains for the weaker Advanced Runners were 8.6 ± 3.4 and 9.3 ± 3.0 percentage points. Each approximate 95% interval treats a whole six-game series as a paired observation and stratifies by matchup. With the two players combined, their win rate rose from 39.3% to 41.1% on the first game and from 37.1% to 47.5% on games two through six. The early moves and the first result matter. The weakest Runner finished 91.8% of games against Intro or Intro+.

| Opposing Corp | Weaker Runner wins before | Now | Flatlines now |
| --- | ---: | ---: | ---: |
| Mirrormorph | 44.3% | 53.1% | 15.3% |
| AU Co. | 30.7% | 40.5% | 34.9% |
| Epiphany Analytica | 46.2% | 53.5% | 0% |
| Bangun | 28.8% | 38.7% | 47.6% |

Across these 2,304 deals, flatlines fell from 25.8% to 24.4%. Both sides reached four points in 34.3% of games before and 32.8% afterward (difference −1.6 ± 2.3 points). The average final point gap rose slightly from 3.36 to 3.42. Neither measure captures how close a Runner came to flatlining or stealing on the last run.

We also tried shorter tag-combo plans against Bangun in a separate 384-game experiment per policy. Favoring income when searching with Malapert Data Vault added one Runner win. Also deprioritizing tags without an immediate follow-up raised Runner wins from 121 to 130, but games where both reached four points went from 113 to 112. In 158 of the 192 initial flatlines the Corp made no Malapert choice. We kept the normal tag and damage tactics.

The Advanced series were held out from tuning. We also used the Faction series to adjust the interpretation of weaker moves on boxed lists. Applying the Advanced calibration to all decks had given the two weaker Faction Runners a combined 57.6% win rate. The separate calibration brought it to 52.1%. The simulated players share code with the observer. Games against people, changing deck pairs and the interpolation on mixed lists still need evaluation.

### Independent check with safer Runners

We then compared both controllers using the current fixed Runner policies as players, with fresh shuffles and five series per pairing (360 games per cell). These players know more about damage avoidance than the earlier pilots. The figures also check the boxed calibration on a separate sample.

| Simulated Runner | Previous wins | Wins now | Both reached four, previous → now |
| --- | ---: | ---: | ---: |
| Advanced · Apprentice | 35.0% | 48.9% | 36.4% → 36.7% |
| Advanced · Operator | 38.1% | 51.1% | 42.2% → 34.7% |
| Faction · Apprentice | 41.4% | 53.9% | 41.7% → 47.8% |
| Faction · Operator | 48.6% | 46.7% | 48.9% → 45.3% |

## Original three-level observer at `d8f89c4`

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
SPARRING=all SPARRING_SET=advanced ./with-bun bun selfplay.ts 32 dyn-cross-02
```

To compare Adaptive versions on the same deals, keep the `BASELINE` simulated player above. Build the previous controller separately. Its three fixed policies are unchanged. `adaptiveEval.ts` prints one CSV row per game. Match `pool,player,level,corp,runner,series,game` across files before counting changes. Set `SIDE=runner` or `LEVEL='easy medium'` to narrow the sample. Set `GAMES` to change the series length. The available `MODES` are `adaptive`, `results`, `medium` and numeric fixed levels.

```sh
ctl=$(mktemp -d)
git archive d8f89c4 ai.ts ai/ protocol.ts | tar xf - -C "$ctl"
for f in catalog.ts registry.ts story data; do ln -s "$PWD/$f" "$ctl/$f"; done
./with-bun bun build "$ctl/ai/adaptive.ts" --target bun --outfile "$ctl/old.js"
for pool in advanced faction; do
  export SPARRING_SET=$pool
  CONTROL="$ctl/old.js" ./with-bun bun adaptiveEval.ts 4 adaptive-release-02 > "$ctl/original-$pool.csv"
  MODES=adaptive CONTROL="$ctl/old.js" ./with-bun bun adaptiveEval.ts 16 finer-holdout-01 > "$ctl/before-$pool.csv"
  MODES=adaptive ./with-bun bun adaptiveEval.ts 16 finer-holdout-01 > "$ctl/after-$pool.csv"
done
```

For the independent check, unset `BASELINE`, set `MODES=adaptive SIDE=runner LEVEL='easy medium'` and run both versions with `5 finer-release-02` in each pool. For the fixed Easy comparison on the original deals, restore `BASELINE` and use `MODES=0` with `4 adaptive-release-02`.
