# Which search features earn their cost?

The [expert benchmark](heist-expert.md) runs real engine branches from each seat’s observations. We keep one search implementation. Experimental policies that fail to improve whole games are removed with their trainers, model files and flags. These measurements are from bots playing repeat attempts. They cannot establish a human skill ceiling.

## What was retired

Historical references use Git commit subjects so they survive a rebase. For example, run `git rev-parse ':/^Train and audit Runner plan proposals'` to locate the original proposal experiment.

The expanded menu, learned ranker, diversity filter, deeper rollouts, extra card features, full-game confirmation and opening deductions were all tested against the original five-option planner. The original source, training commands and detailed tables are preserved at `:/^Train and audit Runner plan proposals`. On `copper-bridge` the old planner won 214/240 heists on I and 128/240 on IV.

| Challenger | Runner wins on I | Runner wins on IV |
| --- | ---: | ---: |
| Expanded menu | 209 | 127 |
| Learned ranking | 213 | 122 |
| Ranking plus model bonus | 209 | 118 |
| More varied destinations | 217 | 129 |
| Two-turn opening | 209 | 128 |
| Two-turn opening with ranking | 214 | 117 |
| Card-aware value | 211 | 133 |
| Full-game confirmation | 215 | 128 |

The learned ranking scored 51.8% when ordering winning versus losing alternatives. Of 135 lost openings on `short-wire`, the regular search menu contained 85 potential rescues but selected 12. Ranking raised the count of potential rescues to 87 and selected nine. Opening deductions gained 7.6 points at IV on 144 `relay-proof` deals and 1.9 points on 480 independent `skylight-recheck` deals (paired 95% interval −1.9 to +5.6). In faction sparring the ranker’s +8.3 points on 96 games became −5.8 on 240 fresh games. Full-game confirmation used extra terminal rollouts to gain a single win across both tiers.

The route and kit planners also failed to beat the shared adaptive prep policy. Whole-route search with the same searching Runner tied 213 and 129 wins on `interchange-eval`. The kit selector lost 13 wins on I and two on IV in 600 `gear-verdict` deals per tier. The [earlier experiments](heist-expert.md) include the paired comparisons and limits. The original implementation is at `:/^Build seat-safe turn planning`.

## Testing simpler search and repeated futures

On `lodestar-holdout` we paired 240 repeat-attempt deals per tier, 20 per Runner/Corp pairing. All arms use the same two prep jobs, loadout and regular Corp. Flatlines before Headquarters count as losses. The regular Runner won 193/240 on I and 100/240 on IV. The original searching Runner won 206 and 131. It gained 23 wins and gave up 10 on I (+5.4 points, paired 95% interval +0.8 to +10.1) and gained 45 and gave up 14 on IV (+12.9, +6.8 to +19.0).

For a stronger policy we looked for a gain of at least two points with a positive paired interval, no material loss at the other tier and confirmation on new deals. A simpler substitute also needs to preserve useful strength. Intervals describe paired deal differences. Choices made after inspecting several variants need independent confirmation.

The three-world version resolved 60,491 branches across both tiers, down from 120,921. It dropped three wins on I (−1.2 points, interval −4.8 to +2.3) and six on IV (−2.5, −7.7 to +2.7). Keep six for balance estimates. For a faster exploratory run use `--worlds 3`. Replacing all three learned Runner estimates with a hand-written position score, ordinary remote odds and unconditioned HQ sampling left 195 wins on I (−4.6, −9.5 to +0.4) and 111 on IV (−8.3, −14.7 to −2.0). Keeping the trained position score but dropping just HQ and remote inference also lost wins on both tiers, eight on I (−3.3, −8.1 to +1.4) and eleven on IV (−4.6, −10.6 to +1.5). This latter check kept the rule that a hidden advanced card must actually be advanceable.

**Repeated futures.** On `echo-yard`, alternate I and IV every twelve deals, with 576 deal indices. Use stock play to reach turn one and one target turn from two through seven, when available. Try all five search options on each of six plausible hidden deals. The training worlds use different sample indices from deployed search. Each line plays through the Corp reply. If still live, save next-turn projected features, then finish the game twice with the same deck order and a different stream of subsequent random calls. Early terminal branches score once. Keep the two positions from a given deal together when splitting train, validation and test. Opponent cards, real seeds and future outcomes never enter the model inputs.

Fine-tune the original 24-unit Runner value model on CPU. Use three worlds to predict each plan’s advantage over the menu average and the other three to label it, then swap halves. Optimize mean squared advantage error plus 0.15 times next-turn Brier error. Select the epoch on validation data. Separately tune just the old model’s minimum margin and support on the training split. Test both frozen policies on complete unrelated heists. The additional rollouts are used only for training.

The generator produced 1,055 decisions from 572 deals, split into 463 training, 53 validation and 56 test deals. It resolved 61,866 continuations. Of 30,216 nonterminal lines, 4,039 (13.4%) changed winners under the second future. Epoch 23 improved held-out advantage error from .02292 to .02251 and next-turn Brier error from .14784 to .14455. The separated-world action check on 98 test positions fell from level with the regular move to −1.0 points. The margin-only fit picked zero minimum margin and 60% support. That switched 46% of decisions in this check and finished −0.9 points behind the regular move. This is a three-world training diagnostic. The whole-game test uses the actual six-world budget.

On complete `lodestar-holdout` heists the refit won 203/240 on I (10 gained, 13 lost, −1.2 points, interval −5.2 to +2.7) and 130/240 on IV (25 gained, 26 lost, −0.4, −6.3 to +5.4). Lowering the margin to zero with the original weights won 213 on I (+2.9, −1.0 to +6.8) and 127 on IV (−1.7, −6.4 to +3.1). Neither earned a change to the model or margin. No extra training code or weights are needed for play.

## First actions versus multi-click plans

The single-action pilot keeps the same hidden-deal sampling, learned values and override thresholds. It compares legal first actions, then uses the normal policy for the rest of the turn in both simulation and actual play. This removes the separate state machine for intended targets, follow-up steps, cancellations and redirects. Each seat is measured against an unchanged regular opponent. All Heist comparisons include the same prep outcomes.

For the Corp, keeping full multi-click planning but replacing the learned position score with a hand-written one on `punch-clock` gave the Runner five extra wins on I and three fewer on IV. With the Runner still using its learned score, both seats can share one inference path. The alternate hand-written score was removed.

Runner comparisons cover `interchange-eval`, `lodestar-holdout` and `copper-bridge`, each with 240 deals per tier. Corp comparisons cover `punch-clock` (120) and `interchange-eval` (240). The old arms are archived outputs from the same deal generators. Each row counts wins for the side being changed, so the Corp rows count a Runner prep death as a Corp win. Intervals are paired 95% intervals in percentage points. The pooled results include earlier evaluation sets and are descriptive.

| Seat and tier | Regular | Multi-click | First action | First action vs regular | First action vs multi-click |
| --- | ---: | ---: | ---: | ---: | ---: |
| Runner I, 720 | 604 | 633 | 630 | +3.6 [+1.0, +6.2] | −0.4 [−2.8, +2.0] |
| Runner IV, 720 | 315 | 388 | 372 | +7.9 [+4.3, +11.6] | −2.2 [−5.5, +1.0] |
| Corp I, 360 | 55 | 89 | 84 | +8.1 [+4.0, +12.1] | −1.4 [−5.6, +2.8] |
| Corp IV, 360 | 208 | 241 | 249 | +11.4 [+6.5, +16.3] | +2.2 [−1.9, +6.4] |

On I, first-action Runner search won four more heists than multi-click on `lodestar-holdout` and tied on `copper-bridge`. On IV it lost ten and seven respectively. The earlier `interchange-eval` had seven fewer wins on I and one more on IV. A modest cost to top-tier Runner strength is plausible. For the Corp, the ten-win IV gain in 120 `punch-clock` deals became a two-win loss on the other 240 deals. These comparisons do not establish equivalence. We chose the smaller shared policy because it retains clear gains over ordinary play while eliminating the whole follow-up plan system.

**Sparring transfer.** On 96 `switchyard-spar` deals per family, the single-action Runner won 62 faction games versus 49 with multi-click search (+13.5 points), and 47 advanced games versus 52 (−5.2). On 96 independent `cable-spar` deals per family it won 61 versus 55 in faction (+6.2, interval −6.0 to +18.5) and 52 versus 51 in advanced (+1.0, −10.0 to +12.1). The initial faction gain shrank, and neither replication interval excludes zero. The Corp comparison on `switchyard-spar` produced 63 versus 61 faction wins and 54 versus 53 advanced wins. Each comparison changes one seat.

**Exact early stop.** With `v` valid worlds, `k` wins for an alternative and `r` worlds left, its greatest possible support is `(k + r) / (v + r)`. A rejected world cannot increase that bound. Stop only if every alternative falls strictly below the threshold. In `--explain` mode all worlds run for comparable estimates. A forced stock choice can be counted as searched when full evaluation would have found insufficient valid worlds, so coverage counts can vary slightly. This cannot authorize an override.

On `surgery-speed`, 12 deals per mode (I, IV, faction and advanced), two prep losses left 46 games. In 1,165 first-action windows, matching the original full-budget single-action implementation required 26,882 branches instead of 32,483 (17.2% fewer). All 10,743 action keys and active-seat memories matched at every step. These are counts of simulations. Runtime depends on the deals and machine load.

## Repeating the benchmarks

From `game/`, generate current single-action results and score paired outcomes. For the historical multi-click baseline run the original `plans` arm at `:/^Train and audit Runner plan proposals` with the same seed ranges. Use `--worlds 3` for the lower-cost sample. To compare outputs from two settings, give the alternative rows a distinct arm name before passing both files to the report. Duplicate deal/arm rows are rejected.

```sh
work=$(mktemp -d)
node --experimental-strip-types heist/expertBench.ts --prefix lodestar-holdout --count 240 --arms stock,runner > "$work/base"
node --experimental-strip-types heist/expertBench.ts --prefix lodestar-holdout --count 240 --arms runner --worlds 3 \
  | sed 's/"arm":"runner"/"arm":"three"/' > "$work/three"
python3 bench/expert_report.py --reference runner "$work/base" "$work/three"
node --experimental-strip-types heist/expertBench.ts --prefix punch-clock --count 120 --arms corp > "$work/corp"
python3 bench/expert_report.py --reference corp "$work/corp"
```

## Two historical openings

The ranked menu recovered two deals the old planner lost, `night-stairs/130` and `night-stairs/180`, and lost eight others it had won. On deal 130 the previous planner opens Clean Getaway. The ranker offers a direct run on Server 2 and the search takes it. To check the first move in isolation, force just that action, return every later decision to the regular pilots, and replay future offsets 1–48 using the [replay harness](../heist/replayBench.ts). All opening hands, deck orders, mulligans and the first Corp turn remain fixed. Clean Getaway wins 13 of 48. Server 2 wins 26 of 48, gaining 20 and losing seven. That finding is specific to this hand and board.

Deal 236 illustrates the reverse. Plans spends a Coalescence counter for two credits. Ranked draws a card and diverse runs Archives. On the original deal both the income and draw openings win, while Archives loses. Forcing just the first move under the same 48 future offsets gives 26 wins for income, seven for draw and eight for Archives. Counting only the original result would conceal the value of the income click. These results isolate the three first actions under ordinary continuation.

## Esâ and the original loss

On `interchange-eval/40` at IV, the old planner runs R&D and loses. The ranked pilot wins after opening Clean Getaway. Its four alternatives are all direct runs on different remotes. It simply dropped R&D from consideration. The diverse menu restores the R&D option, chooses it, and loses. Resolving one extra turn also favors R&D. This single win does not establish better reasoning about Esâ's economy.

To isolate the two openings, play out the regular pilots after forcing each choice. The earlier audit held the actual hidden deal fixed and varied only later randomness. It found 9/48 wins for Clean Getaway and 3/48 for R&D. Here, sample 192 plausible worlds from the same first action window using the known HQ and R&D guards, learned remote and HQ probabilities, and the public dossier. Start both branches from each sample and play them to terminal outcomes. Clean Getaway wins 15/192 and R&D 46/192 (40 gains, 9 losses relative to Clean Getaway). Their mean next-turn estimates are .240 and .323. This is a disagreement between this particular deal and the hypothesized distribution. More sampling from that distribution will not make it prefer Clean Getaway. It remains possible that those world probabilities or the continuation policies are wrong.
