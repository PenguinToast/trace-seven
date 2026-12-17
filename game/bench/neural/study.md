# Training for transfer

This is offline research. The first question is whether a trained pilot improves both seats on unfamiliar deals against a range of opponents. Hard is a fixed comparison. Its win rate against people depends on the opponents, builds, lists, concessions and use of rewind. A simulation result cannot be converted into a human win rate.

## Data and experiments

Run from `game/` with the [local setup](README.md). Use a new ignored output directory for each study. These examples use `.neural/study`. Inputs never include the identity of the opposing bot.

```sh
python -B bench/neural/collect.py .neural/study/standard-v2 --games 3220 --pool standard --workers 7 --seed rotation-s2
python -B bench/neural/collect.py .neural/study/varied-v2 --games 4878 --pool varied --workers 7 --seed rotation-v2
python -B bench/neural/collect.py .neural/study/manual-v2 --games 813 --pool varied --manual --workers 7 --seed rotation-m2
python -B bench/neural/train.py fit .neural/study/varied-v2 --include .neural/study/standard-v2 --include .neural/study/manual-v2 --batch 1024 --width 192 --depth 3 --output .neural/study/imit-v2.pt
```

These batches contributed 753,267, 1,151,512 and 410,130 choices respectively. The training split covered all 613 designs and withheld 440 full matches for validation. The varied batch offered all 563 non-identity cards for play or installation and selected 528. This does not measure every passive effect or demonstrate mastery. The 192-wide model has 2,610,307 parameters.

Train independently from random weights on both seats. The first run supplies a frozen self-play opponent. The second also starts from random weights. It mixes ordinary full matches with late-game positions from the same deck generator. The third continues that second training run with a mix of self-play and the first frozen opponent.

```sh
python -B bench/neural/train.py ppo --teacher-free --width 128 --depth 2 --batch 1024 --games 256 --iterations 5 --pool varied --workers 6 --parallel 192 --profile --lr .00012 --gae .85 --value-lambda .95 --kl-penalty .1 --entropy .003 --deals fresh-pure --output .neural/study/pure-v2.pt
python -B bench/neural/train.py ppo --teacher-free --width 128 --depth 2 --batch 1024 --games 256 --iterations 10 --curriculum .8 --pool varied --workers 6 --parallel 192 --profile --lr .00012 --gae .85 --value-lambda .95 --kl-penalty .1 --entropy .003 --deals learn-rules-1 --output .neural/study/pure-curr.pt
python -B bench/neural/train.py ppo --teacher-free --checkpoint .neural/study/pure-curr.pt --past .neural/study/pure-v2.pt --opponent league --beliefs --selective --batch 1024 --games 256 --iterations 8 --curriculum .45 --pool varied --workers 6 --parallel 192 --profile --lr .00012 --gae .85 --value-lambda .95 --kl-penalty .1 --entropy .003 --deals learn-rules-2 --output .neural/study/pure-league.pt
```

The first 1,280 ordinary matches produced 347 Corp flatlines and **zero** Corp wins on points. In the second run 2,062 of 2,560 starts were exercises. Corp won by points twice in 498 ordinary games. In the league run 872 of 2,048 were exercises. Corp won by points in 22 of the 1,176 ordinary games, pooling both pilots. The initial run preceded the auxiliary change prediction head. Differences in model, deal count and conditions preclude attributing improvements to the curriculum alone.

The eight exercises cover scoring, advancing, building funds, a two-advance finish, installing, stealing, defending and racing. Each has a full physical card allocation and normal win conditions. The generator uses the engine's analysis position loader. It never supplies an answer or policy grade. Some starts finish before the second seat gets a choice. The Runner-opening exercises have a winning agenda in the remote every time. They teach execution with limited time. Only whole games from a fresh shuffle count toward strength.

## Independent opponents and lists

- Training uses library decks, valid variants and the two teaching pairs. Swiss remains useful for development, including comparisons against older experiments. Hard has already been developed on that field.
- `dev` and `confirm` each have 12 Corp families and 12 Runner families with two distinct Standard lists per family and all seven constructed factions. Each family reserves a set of agenda titles or icebreaker titles absent from all generated practice lists, the Swiss registrations and every other family. Ignore quantities and identity for this specific test. Each list shares at most 75% of card copies with any list in those other groups. Cards, identities and strategic themes can still be familiar. The two evaluation splits use disjoint identities from each other. The guarantees do not cover custom training files.
- Each 24-deal block starting at zero covers all lists. The first 144 games cover all family pairs, and 576 cover all list pairs. The recipes were selected without playing the bots. Freeze the decks, rules, models, search budget and controls before confirmation. Use a new unpredictable deal prefix after development. Do not reuse a confirmation field for tuning and then call it blind.
- Replace just one Hard seat per game. Repeat on the same deals against Hard, Medium, a historical Guarded bot and a separately frozen neural pilot. Pick an evaluation checkpoint outside that learner's training league. Keep each opponent's result visible. Guarded uses its own historical information interface. Hard and neural players get both lists. Matched controls face exactly the same opposition.
- `scorecard.py` requires matching code, checkpoints, settings, controls, decks and deals. It refuses stalls, missing outcomes and duplicates. It weights family pairs equally and collapses repeated opponents for one deal into a cluster before calculating a paired interval. The intervals describe fresh deals conditional on these lists and fixed pilots. They are approximate and do not bound performance on a new metagame.

For example, produce development logs with each opponent by changing `--opponent` and choosing a fresh result file. For `past`, also supply `--past path.pt` with the same encoder version. Keep `--baseline hard` throughout.

```sh
python -B bench/neural/train.py eval --checkpoint .neural/study/imit-v2.pt --pool dev --deals gen-check-a --opponent guarded --baseline hard --games 48 --workers 6 --parallel 144 --sample --profile --results .neural/study/imit-guarded.jsonl
python -B bench/neural/scorecard.py --games 48 --details .neural/study/imit-breakdown.json .neural/study/imit-guarded.jsonl
```

Before opening the independent field, require a convincing development result against the full panel. For one predeclared confirmation rotation, use `--pool confirm --games 576` with a fresh common prefix and the four fixed opponents. Score with `python -B bench/neural/scorecard.py --final --games 576 --details .neural/confirm-summary.json .neural/hard.jsonl .neural/medium.jsonl .neural/guarded.jsonl .neural/past.jsonl`. The scorecard checks a pinned hash of the deal-to-deck schedule. In **each seat**, require at least 55% against Hard, a Wilson 95% lower bound above 50%, and a positive lower bound on the matched improvement. Against the equal mix of the other three opponents, require the paired 95% lower bound above minus five percentage points. Inspect individual regressions and the family breakdown before interpreting a pass.

## Hybrid planning

`eval --search 4` adds a tactical controller and four hidden-world samples. Report this separately from the unassisted neural policy. At the first eligible decision each turn, compare the tactical move with a neural suggestion or another tactical candidate. Estimate each pair on common samples drawn from the registered counts and the acting seat's known cards. Reject worlds that fail reconstruction or cannot resolve either action. Continue each branch with projected replies, alternating Hard and Medium across samples. The models therefore anticipate both of those styles. The future opponents start without prior history. Estimate nonterminal returns at the next own action turn with fresh recurrent state. The sampled continuations approximate memory, timing and card location. They can forget information such as an earlier view of the top of the Runner stack.

Require usable paired results in at least 75% of samples, improvement in at least 60% of those pairs and mean improvement above 0.08 in win-minus-loss units. Pick one root move across the worlds. Use the tactical move where evidence is insufficient. Neither the opponent's actual hand nor the real order of either deck enters planning. The search pilot cannot supply PPO behavior trajectories.

The later `--routes` variant reserves Runner search until the first intended run or last click. The planner now retains disclosed stack prefixes, including private Q-Loop looks and public Hyoubu reveals. It discards uncertain facts on shuffles, ambiguous movement and gaps in the visible transcript. This constrains the sampled worlds only. Older model inputs stay fixed.

For a longer imitation control, continue the [original](README.md#first-experiment-on-an-rtx-4090) checkpoint with `fit .neural/teacher --checkpoint .neural/foundation.pt --lr .00012 --batch 1024 --length 16 --epochs 2 --seed 43 --output .neural/study/foundation-e3.pt`. Its top-score agreement reached 84.24%. These development matches used the first 48 deals per side, `--pool dev --deals gen-check-a --sample`, as the new tools were being developed.

| Player | Opponent | Corp wins | Runner wins |
| --- | --- | ---: | ---: |
| Hard control | Guarded | 38 | 33 |
| Original model after three epochs | Guarded | 25 | 15 |
| Same model with four-world search | Guarded | 38 | 32 |
| Random start after 1,280 matches | Guarded | 2 | 1 |
| Curriculum followed by the teacher-free league | Guarded | 1 | 1 |
| Version 2 imitation after one epoch | Guarded | 20 | 18 |
| Hard control | Hard | 32 | 16 |
| Three-epoch model with four-world search | Hard | 37 | 17 |

Against Hard the hybrid changed 141 actions across 1,258 paired decisions. As Runner it gained seven wins and lost six relative to Hard. The pooled win rate across seats hides a substantial Runner weakness. This is **not a pass**. The results are exploratory. Keep the confirmation field closed.

## Learning curves on one 4090

The goal of these runs is to find improvements that persist as the budget grows. Judge progress against the learner's own starting point and against the other branch on exactly the same matches. Preserve the separate final test. Development feedback alone cannot justify a claim of generalization.

The first conservative PPO pilot used 1,024 ordinary games after imitation. To train that pilot and use it as a frozen opponent in the matched study, run these commands from `game/`.

```sh
python -B bench/neural/train.py ppo --checkpoint .neural/study/imit-v2.pt --reset-optimizer --opponent self --beliefs --selective --batch 1024 --games 256 --iterations 4 --pool varied --workers 6 --parallel 192 --profile --lr .000008 --gae .65 --value-lambda .9 --kl-penalty .3 --entropy .002 --deals warm-improve --output .neural/study/imit-ppo.pt
python -B bench/neural/scale.py .neural/scale-a --imitation .neural/study/imit-v2.pt --rival .neural/study/imit-ppo.pt --deals paired-4090-a --total 65536 --until 16384 --eval-games 48 --workers 6 --parallel 192 --games 512
python -B bench/neural/curve.py .neural/scale-a
```

The two learners share encoder version 2, width 192, depth three, auxiliary heads, 512 games per rollout and separate optimizers. The scratch policy starts from seed 17, matching the initial seed of the supervised fit. Only imitation gets the 2,196,557 pretraining choices. The settings are practical training recipes. The comparison does not isolate initialization alone. The initial learning rates are .00012 for scratch and .000008 for imitation, with identical decay by game count. Compare wall time, learner decisions and games separately. A long policy trajectory can include many observations from the same underlying deal.

- Alternate 2,048-game blocks. Hash all per-deal assignments so earlier differences in game length and minibatch shuffling cannot change which games, exercises, seats and opponent types are sampled. Actual future draws can diverge. The exercise fraction falls from 50% to 20% after 4,096 games and 10% after 16,384. The first two blocks use self-play. Later blocks use the league with a snapshot one block behind the starting weights, from the same branch.
- Measure both policies at zero and after 4,096, 16,384 and 65,536 games per branch. The command stops at 16,384. Decide whether the trends merit running the final stage. Rerunning with a higher `--until` resumes at a verified block boundary within the same plan. Interrupted attempts remain on disk. Keep the source, initial weights, panel opponent and settings fixed. No evaluation outcomes feed back into the optimizer. The scorecard rejects a stalled evaluation. More than 0.5% incomplete training games in a block stops the run for investigation.
- `curve.py` supports partially completed runs and `--json`. The first 48 development deals cover all lists but only a third of the family pairs. Repeated looks are exploratory. Use a broader field and fresh deals to check a promising direction. Look for improvement across both seats, agreement between independent deals and more ordinary Corp points wins. Separate exercises and outcomes by opposing pilot.
- For an individual comparison use `python -B bench/neural/panel.py .neural/panel --checkpoint .neural/study/imit-ppo.pt --past .neural/study/imit-v2.pt --games 48 --sample --deals gen-check-a`. It saves the plan, logs, individual outcomes and family breakdowns. Only `--confirm` selects the final field and generates its own unseen deal prefix. The scale experiment always uses development lists.

### What the pilot signals show

Against Guarded, the short PPO pilot won 29 Corp and 20 Runner games on 48 deals per side. Against Hard it won seven and ten. On a fresh 48-deal panel with the prefix `generalize-b`, the earlier three-epoch hybrid with `--routes --search 4` won 28 Corp and 21 Runner games against Hard. The matched control won 28 and 20. The hybrid averaged 106/144 Corp and 112/144 Runner wins across the other three opponents, compared with 104 and 115 for the control. This test preceded stack tracking. It gives little reason to invest in that search change yet.

The teacher-free pilot continued from `pure-league.pt` against self and `pure-curr.pt`, with 12 updates of 384 games, exercise probability .25, learning rate .00015, GAE .65 and prefix `learn-rules-3`. Among 3,427 ordinary games the Corp won 140 by points and 747 by flatline, pooling both pilots. These rates depend on the opposing policies. They motivate the controlled comparison.

```sh
python -B bench/neural/diagnose.py .neural/study/varied-v2 .neural/study/standard-v2 .neural/study/manual-v2 --checkpoint .neural/study/imit-ppo.pt --output .neural/study/diagnosis-ppo.json
```

On 440 whole-game validation deals, withholding the opposing registration in every frame of each 16-observation block changed the highest-scoring option on 1.52% of Corp and 4.76% of Runner choices. The mean total variation distance was .0126 and .0351. This probes reliance on the list. It does not measure the effect on win rate or substitute for retraining a list-blind control. On the same positions the hidden-agenda Brier score was .0864 versus .1726 for a constant predictor using the observed frequency. For end-the-run text the scores were .1837 and .1869. The root predictions are more promising than the ice predictions. Validate them under other styles before using them to guide planning.
