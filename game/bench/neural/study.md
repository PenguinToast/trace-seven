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

Before opening the independent field, require a convincing development result against the full panel. For one predeclared confirmation rotation, use `panel.py --confirm --games 576` with the chosen settings, final pilot and separate frozen pilot. It generates a fresh common prefix, isolates the four sets of controls, and runs the final scorecard. To verify it again, run `python -B bench/neural/scorecard.py --final --games 576 --details .neural/confirm-summary.json .neural/confirm/hard.jsonl .neural/confirm/medium.jsonl .neural/confirm/guarded.jsonl .neural/confirm/past.jsonl` for a panel in `.neural/confirm`. The scorecard checks a pinned hash of the deal-to-deck schedule and recomputes each control checksum.

In **each seat**, require at least **70% wins against frozen Hard**,
a Wilson 95% lower bound above 50%, and a positive lower bound on the matched improvement.
One rotation requires 404 of 576 wins as Corp and 404 of 576 as Runner.
Compare the exact counts before rounding. Extra wins in one seat cannot
compensate for a shortfall in the other.

Against the equal mix of the other three opponents, require the paired 95% lower bound above minus five percentage points. Inspect individual regressions and the family breakdown before interpreting a pass.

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
- Measure both policies at zero and after 4,096, 16,384, 32,768 and 65,536 games per branch. The original plan omitted the 32,768 measurement. The command stops at 16,384. Decide whether the trends merit running the final stage. Rerunning with a higher `--until` resumes at a verified block boundary within the same plan. Interrupted attempts remain on disk. Keep the source, initial weights, panel opponent and settings fixed. No evaluation outcomes feed back into the optimizer. The scorecard rejects a stalled evaluation. More than 0.5% incomplete training games in a block stops the run for investigation.
- `curve.py` supports partially completed runs and `--json`. The first 48 development deals cover all lists but only a third of the family pairs. Repeated looks are exploratory. Use a broader field and fresh deals to check a promising direction. Look for improvement across both seats, agreement between independent deals and more ordinary Corp points wins. Separate exercises and outcomes by opposing pilot.
- For an individual comparison use `python -B bench/neural/panel.py .neural/panel --checkpoint .neural/study/imit-ppo.pt --past .neural/study/imit-v2.pt --games 48 --sample --deals gen-check-a`. It saves the plan, logs, individual outcomes and family breakdowns. Only `--confirm` selects the final field and generates its own unseen deal prefix. The scale experiment always uses development lists.

### What the pilot signals show

Against Guarded, the short PPO pilot won 29 Corp and 20 Runner games on 48 deals per side. Against Hard it won seven and ten. On a fresh 48-deal panel with the prefix `generalize-b`, the earlier three-epoch hybrid with `--routes --search 4` won 28 Corp and 21 Runner games against Hard. The matched control won 28 and 20. The hybrid averaged 106/144 Corp and 112/144 Runner wins across the other three opponents, compared with 104 and 115 for the control. This test preceded stack tracking. It gives little reason to invest in that search change yet.

The teacher-free pilot continued from `pure-league.pt` against self and `pure-curr.pt`, with 12 updates of 384 games, exercise probability .25, learning rate .00015, GAE .65 and prefix `learn-rules-3`. Among 3,427 ordinary games the Corp won 140 by points and 747 by flatline, pooling both pilots. These rates depend on the opposing policies. They motivate the controlled comparison.

```sh
python -B bench/neural/diagnose.py .neural/study/varied-v2 .neural/study/standard-v2 .neural/study/manual-v2 --checkpoint .neural/study/imit-ppo.pt --output .neural/study/diagnosis-ppo.json
```

On 440 whole-game validation deals, withholding the opposing registration in every frame of each 16-observation block changed the highest-scoring option on 1.52% of Corp and 4.76% of Runner choices. The mean total variation distance was .0126 and .0351. This probes reliance on the list. It does not measure the effect on win rate or substitute for retraining a list-blind control. On the same positions the hidden-agenda Brier score was .0864 versus .1726 for a constant predictor using the observed frequency. For end-the-run text the scores were .1837 and .1869. The root predictions are more promising than the ice predictions. Validate them under other styles before using them to guide planning.

### Matched self-play and replication

The first paired run uses trainer revision `54a360fc` throughout. At 4,096 games per learner the assignments matched, with 2,052 exercises and 2,044 ordinary starts. Every game finished. Transfer below pools equal counts against Medium, Guarded and the frozen 1,024-game PPO pilot. The intervals on changes cluster the three opponents by deal.

| Learner and field | Corp transfer before → after | Runner transfer before → after | Corp against Hard | Runner against Hard |
| --- | ---: | ---: | ---: | ---: |
| Scratch, 48 deals | 2 → 8 / 144 | 11 → 15 / 144 | 0 → 0 / 48 | 2 → 3 / 48 |
| Imitation, 48 deals | 66 → 74 / 144 | 49 → 62 / 144 | 12 → 7 / 48 | 10 → 14 / 48 |
| Imitation, fresh 144 deals | 215 → 232 / 432 | 148 → 156 / 432 | 27 → 45 / 144 | 11 → 21 / 144 |

The last row compares the same two imitation checkpoints using `panel.py --games 144 --workers 5 --parallel 144 --sample --selective --deals paired-4090-a-replication`. The new deals cover all 144 development family pairs once. Transfer gains were +3.9 percentage points for Corp (paired 95% interval −1.8 to +9.6) and +1.9 for Runner (−3.5 to +7.2). The Runner gain against Medium reversed. Against Guarded the Corp improved from 60 to 80 wins, while against the frozen network it fell from 91 to 84. The much larger apparent gains against Hard do not warrant selecting on Hard alone. Both screens remain exploratory.

The scratch Corp won 209 of the 416 exercises on points in games 6,145 through 8,192, but only four of 1,632 ordinary starts in the same block. These counts include the older league opponent. In the 440-game validation probe at 4,096, the network assigned mean probability .75 to an unknown root being an agenda, compared with an observed frequency of .222. The late-game exercises often place an immediately valuable agenda in a remote. Track this distribution shift alongside ordinary progress and final outcomes.

### Why the frozen controls need their own batches

In the original 48-deal panels, all 240 scripted control results repeated exactly. The frozen Runner playing Hard Corp changed its game length on deals 8 and 45 without changing the winner. Replaying with the two original batch compositions matched 384/384 recorded games. At the first divergence the observation history, model and random draw agreed. On deal 8 the cumulative probability at the same choice boundary was .46159336 in one padded batch and .46167580 in another, straddling .46166331. Higher precision removed both sampled differences, but finite precision still requires care.

In the 144-deal replication one frozen-control winner changed. This affects comparisons to the scripted baseline. The before and after table above compares challenger results directly. Current panels run each reference independently of challenger batches and reuse its exact games for every matching candidate. The scorecard records one reference digest per opponent. Comparing two panels with `--against` rejects mixed references and changed control winners.

### Throughput on the Windows desktop

The [benchmark](README.md#local-performance-options) used Node 26.2.0 and Bun 1.4.4, one worker, eight slots, two repetitions in reversed order, and the seeded varied-deck menu sampler. Omit `--headless` to reproduce the table. Median full time includes launch, 80 games and shutdown. Warm rates cover 64 completions after burn-in, 12,588 steps and 9,515 non-forced choices. All runs agreed on the schema and exact digests of observations, ordered menus, selections and outcomes including hidden targets. Other training jobs shared the machine. An earlier pass even reversed the runtime ordering on JSON.

| Runtime and protocol | Full seconds | Warm seconds | Warm games/s | Steps/s | Choices/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Node JSON | 21.17 | 14.45 | 4.43 | 871 | 658 |
| Bun JSON | 17.55 | 13.04 | 4.91 | 965 | 729 |
| Node binary | 19.46 | 13.42 | 4.77 | 938 | 709 |
| Bun binary | 15.37 | 11.16 | 5.73 | 1,128 | 853 |

A separate Node profile put roughly 11% each in unavailable-action explanations and stat tracking. In three full and three headless runs with binary transport the warm median fell from 12.94 to 9.44 seconds with identical digests. One pair measured 14.61 vs 10.52 seconds of process CPU time. A six-deal panel repeated byte-for-byte with 30 of 90 games served by the scripted control cache. The remaining 60 included all Past games.

For end-to-end timings, start each trial from the same imitation checkpoint. Vary the runtime, then remove `--binary`. The times include importing Python dependencies, the GPU rollout, two PPO epochs and saving. Use a fresh output path for each trial.

```sh
python -B bench/neural/train.py ppo --checkpoint .neural/study/imit-v2.pt --reset-optimizer --games 128 --deals speed-repro-a --matched --selective --curriculum .2 --opponent self --profile --beliefs --batch 1024 --pool varied --workers 4 --parallel 96 --lr .000008 --entropy .003 --gae .8 --value-lambda .95 --kl-penalty .2 --runtime bun --binary --output .neural/speed-trial.pt
```

| Runtime and protocol | Wall seconds, both trials | Rollout games/s | Rollout observations/s |
| --- | ---: | ---: | ---: |
| Node JSON | 46.83, 36.24 | 5.7, 6.1 | 1,240, 1,317 |
| Bun JSON | 35.68, 44.78 | 6.1, 5.8 | 1,314, 1,255 |
| Node binary | 36.27, 66.52 | 6.4, 2.6 | 1,398, 564 |
| Bun binary | 31.28, 36.47 | 7.4, 6.2 | 1,597, 1,343 |

All eight runs completed 128 games with 56 Corp wins on points, 20 flatlines, 43 Runner wins on points and nine exhaustions. Six CUDA trajectories matched at 27,786 observations, while two Node runs matched each other at 27,778. Exact runtime parity is established for the fixed CPU action stream only. The slower Node binary run also spent three times as long in GPU inference. Use Bun binary for new local trials, and treat the size of the improvement as uncertain.

With headless Bun, sorting blocks reduced allocated board entries from 1.68 to 1.36 times the useful count and action entries from 6.73 to 3.33 times. Splitting the four workers between two alternating groups cut exposed wait from 10.94 to 5.58 seconds but increased inference time from 6.37 to 16.32 seconds. Keep one group. One mixed precision trial took 29.57 seconds with 5.22 seconds in PPO, versus 33.96 and 9.40 seconds respectively for the bucketed full precision run. Mixed precision changes trajectories. Compare learning curves as well as time.

### Point progress experiment

The [competitive self-play curriculum](https://arxiv.org/abs/1710.03748) motivates an early extra objective that vanishes. The experiment forks the same teacher-free weights and optimizer at 8,192 games. Run the following twice, changing `--progress .45` to `--progress 0` and using distinct outputs. Both runs withhold exercise labels from the belief loss.

```sh
python -B bench/neural/train.py ppo --checkpoint .neural/scale-a/scratch-008192.pt --past .neural/scale-a/scratch-006144.pt --teacher-free --beliefs --ordinary-beliefs --progress .45 --fade 9728 --progress-start 8192 --opponent league --games 256 --iterations 8 --start 8192 --deals score-study-b --seed 17 --matched --selective --curriculum .2 --pool varied --workers 5 --parallel 160 --runtime bun --binary --headless --profile --bucket --persistent --bf16 --batch 1024 --lr .000098 --entropy .003 --gae .8 --value-lambda .95 --kl-penalty .2 --output .neural/score-b/progress.pt
```

Accumulate changes in own minus rival points, divided by three and decayed by .9 per voluntary choice. Include the final move and count forced prompts as zero elapsed choices. Apply the extra advantage only on ordinary starts. The last two rollouts are win-only. Check the fraction of ordinary learner seats ending with points, four or more points, win rate and terminal Brier score. The latter compares each pre-action forecast with the final win indicator and averages within seats before averaging across games. Neither branch can use future point totals or hidden labels as a policy input. Confirm any promising difference against independent opponents because self-play also changes the competition.

Both trials completed 2,048 games, with the same 1,632 ordinary starts. Over the last two rollouts 64 of 288 ordinary learner Corps in the win-only trial finished with positive points, 17 had at least four, and five won by scoring. With the early incentive those counts were 39, six and three. Total Corp wins were 39 vs 44, including 33 vs 41 flatlines. Runner wins were 265 vs 264 out of 294. These are games within each training league. The first rollout already differed slightly before either update, despite matching assignments. There is little evidence to scale this incentive.

For exact same-machine comparisons, add `--deterministic` on both runs. In two fresh processes with two rounds of 32 games, two workers, 32 slots, batch size 512 and the win-only settings above, both rollout digests and all 104 model tensors were bit-identical. Different batch shapes, hardware and library versions can still produce differences.

### Challenger sampling and fixed references

For the 8,192-game imitation checkpoint, run the same panel at temperature 1 and .6, keeping the frozen opponent at 1. Use `--deals choice-concentration-b --games 48 --workers 5 --parallel 160 --profile --sample --selective --runtime bun --binary --headless` with the same parent directory. The first run played 720 games. The second reused all 336 control games with identical results and played 384 challenger games. Summed evaluation time dropped from 59.4 to 43.8 seconds, including both the cache benefit and the change in candidate behavior. A separate deterministic four-deal panel produced byte-identical JSONL across cold and warm runs with the same candidate.

Transfer rose from 73 to 82 of 144 games as Corp and 50 to 64 as Runner. Against Hard the corresponding changes were 17 to 18 and 10 to six of 48. The clustered 95% intervals on transfer changes include zero in both seats.

Replicating on the full family matrix with 144 deals and the fresh prefix `choice-concentration-replication`, the order of the two runs was reversed. The second used 1,008 cached references and ran all 1,152 challenger games. All paired controls matched. Each cell shows wins with temperature 1 → .6.

| Challenger | Medium / 144 | Guarded / 144 | Frozen / 144 | Transfer / 432 | Hard / 144 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Corp | 72 → 79 | 73 → 89 | 92 → 103 | 237 → 271 | 37 → 44 |
| Runner | 48 → 50 | 71 → 75 | 68 → 76 | 187 → 201 | 26 → 30 |

Corp transfer improved 7.9 percentage points (paired 95% interval +2.8 to +12.9). Runner gained 3.2 points (−2.7 to +9.2). Use .6 as a candidate setting in further development tests, with the original temperature as the control. Opponent cards still come from the development field, and both Hard rates remain far below the promotion criteria.

For scratch at 12,288, the 48-deal screen gave 9 → 16 of 144 Corp transfer wins, 20 → 14 Runner transfer wins, and 0 → 3 and 3 → 1 wins against Hard out of 48. The direction differs between seats. Avoid assuming that lower temperatures benefit every policy.

### Which parts of scoring have the learners discovered?

Use the validation command above with each checkpoint and a distinct output. The `opportunities` section measures the probability assigned to each category of direct actions when that category appears among multiple legal options. It sums over equivalent choices in the same prompt. It excludes generic target selectors and indirect effects. A selected action does not guarantee a successful resolution.

| Policy on the same validation positions | Play agenda | Advance agenda | Score | Steal |
| --- | ---: | ---: | ---: | ---: |
| Voluntary prompts | 14,839 | 4,988 | 1,173 | 103 |
| Teacher selections | 9.1% | 68.4% | 97.7% | 100% |
| Scratch at 8,192 | 20.5% | 19.3% | 81.3% | 86.8% |
| Scratch at 12,288 | 20.4% | 26.2% | 88.1% | 88.1% |
| Score trial, win-only | 18.3% | 27.0% | 90.6% | 89.7% |
| Score trial, temporary incentive | 15.6% | 15.2% | 82.1% | 94.8% |
| Imitation at 8,192 | 18.1% | 68.7% | 98.5% | 99.4% |

On the same positions the scratch network at 12,288 put a scoring move first 99.1% of the time when available. Its mean agenda prediction on hidden roots remained .772, far above the observed .222. These are teacher-reached positions and the teacher can make mistakes. The comparison locates differences in behavior without providing any training data to the scratch network. During self-play `--profile` also reports counts for ordinary learner seats, separating single-option prompts from real choices and counting the distinct seats that saw or took each opportunity.

### Changing the opening and the action representation

Compare the usual eight exercises with `--handicap 5`. This replaces the exercises with freshly shuffled openings, normal mulligans and five public starting points for the Corp. Both sides can see how far the Corp is from victory. This option is limited to practice games in neural self-play. For two separate action experiments keep the original exercises and try `--server-context` or `--kind-balance .5` alone. Use a separate output path each time.

```sh
python -B bench/neural/train.py ppo --checkpoint .neural/scale-a/scratch-012288.pt --past .neural/scale-a/scratch-010240.pt --teacher-free --ordinary-beliefs --beliefs --opponent league --games 256 --iterations 4 --start 12288 --deals openings-c --seed 17 --matched --selective --curriculum .5 --pool varied --workers 4 --parallel 128 --runtime bun --binary --headless --profile --deterministic --persistent --bf16 --bucket --batch 1024 --lr .00009 --entropy .003 --gae .8 --value-lambda .95 --kl-penalty .2 --output .neural/openings-c/puzzle.pt
```

Both opening trials completed 1,024 games on identical assignments, including 506 ordinary games. Exclude the first rollout before any learning. The remaining ordinary games contained 274 learner Corp seats and 311 learner Runner seats. Count distinct Corp seats for the first four columns. A score choice can be unavailable even when a play or advance was offered.

| Practice | Played an agenda | Advanced an agenda | Offered a score | Finished with ≥4 points | Corp points wins | All Corp wins | Runner wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Usual puzzles | 254 | 167 | 51 | 14 | 7 | 33 | 273 |
| Five-point lead | 255 | 188 | 57 | 22 | 9 | 40 | 272 |
| Puzzles with server context | 257 | 160 | 46 | 11 | 2 | 25 | 280 |
| Puzzles with half kind correction | 234 | 166 | 63 | 19 | 2 | 34 | 276 |

The lead gave a small positive signal for advancement, with only two additional wins on points. Against a changing self-play opponent this is inconclusive. The first rollouts already differed in outcomes, since replacing puzzles changes the sizes and shapes of the inference batches. Keep the unmodified whole-game screen separate.

The two action interventions abruptly changed the input or probability of moves in a trained model. Both finished fewer games by scoring. The kind correction increased the number of Corp seats getting a scoring opportunity but reduced the proportion that played any agenda. Retain the original model for the next paired run. Learning these features from initialization remains untested.

### Comparing longer imitation and self-play

Continue the first imitation checkpoint for two more epochs on the same three corpora with `--batch 1024 --bucket --checkpoint .neural/study/imit-v2.pt --lr .00012 --seed 43 --epochs 2 --output .neural/study/imit-v2-e3.pt`. Top-score agreement on the same validation choices rose to 84.41%. Compare all checkpoints on `choice-concentration-replication` at temperature .6. Each panel after the first reused all 1,008 controls and played 1,152 new games.

| Model | Corp transfer / 432 | Runner transfer / 432 | Corp vs Hard / 144 | Runner vs Hard / 144 |
| --- | ---: | ---: | ---: | ---: |
| One imitation epoch | 250 | 163 | 51 | 27 |
| Three imitation epochs | 277 | 179 | 50 | 28 |
| One epoch plus 8,192 self-play games | 271 | 201 | 44 | 30 |
| One epoch plus 16,384 self-play games | 282 | 224 | 58 | 45 |

Against the one-epoch starting point, the two extra epochs gained 6.3 percentage points in Corp transfer (paired 95% interval −0.1 to +12.6) and 3.7 in Runner transfer (−1.8 to +9.2). Self-play gained 4.9 (−1.0 to +10.7) and 8.8 (+3.5 to +14.1). Runner gained 23 of the 38 extra wins against the frozen neural opponent. The gains against the other two opponents were smaller. Neither recipe established a convincing improvement against Hard.

Repeating the validation probe with `diagnose.py --carry-history` altered the three-epoch model's Corp and Runner teacher negative log likelihoods from .434 and .453 to .432 and .450. For the imitation model after 8,192 games they went from .597 and .611 to .595 and .606. These differences are small. Scratch at 16,384 moved from .271 to .228 probability of advancing on voluntary opportunities. Its mean agenda prediction on hidden roots rose from .813 to .821 against .222 observed on these teacher positions. Compare these results with ordinary self-play calibration before attributing them to the model or to the very different opponents.

At 16,384, all six non-Hard cells improved over the one-epoch starting point. Corp transfer gained 7.4 points (+1.1 to +13.7) and Runner transfer gained 14.1 (+8.6 to +19.6). Gains were largest against the frozen neural opponent. In the second 8,192 games, Runner wins against Guarded fell from 75 to 72 but rose against Medium and the frozen pilot. Treat the repeated comparisons as exploratory. On this field the Hard win rates were still just 40.3% and 31.3%.

### How much do hidden-card beliefs depend on the opposing policy?

Freeze both 16,384-game networks. Play each of four different Corp pilots against the scratch Runner on the same 271 deals with no exercises. Replay both predictors on the same full Runner histories. Neither policy receives gradients or hidden information during play. Keep this calibration rotation separate from strength evaluation.

```sh
python -B bench/neural/belief_probe.py --scratch .neural/scale-a/scratch-016384.pt --imitation .neural/scale-a/imitation-016384.pt --runner scratch --output .neural/study/cross-beliefs-16k.json --deals cross-beliefs-a --workers 5 --parallel 160 --games 271 --runtime bun
```

| Corp | Hidden root observations | Actual agendas | Scratch prediction | Imitation prediction | Scratch Brier | Imitation Brier | Constant Brier |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch | 16,294 | 76.6% | 78.2% | 47.5% | .151 | .298 | .179 |
| Imitation | 23,528 | 47.9% | 81.5% | 47.8% | .375 | .116 | .250 |
| Medium | 22,380 | 38.9% | 80.7% | 42.5% | .431 | .103 | .238 |
| Guarded | 22,909 | 46.0% | 78.1% | 45.6% | .377 | .108 | .248 |

The constant predictor uses each row's empirical prevalence. Lower Brier is better. Repeated observations include the same installed card across turns. The scratch predictor beats the constant only against its own Corp. The imitation predictor fails on the scratch Corp. This motivates training against a wider range of Corp installation strategies and checking whether beliefs adjust within a game. It also cautions against using either unmodified prediction head as a universal prior for hidden-world search.

With `--runner imitation`, the agenda proportions were 67.3%, 38.7%, 26.5% and 16.3% against the same four Corp policies in table order. Scratch predicted 73.4%, 81.8%, 81.4% and 83.9%. Imitation predicted 35.8%, 37.5%, 31.0% and 18.0%. The Runner also influences which hidden positions persist. With the scratch Runner and `--older` repeated for the initial, 4,096, 8,192 and smaller `pure-growth` teacher-free checkpoints, the observed proportions were 68.7%, 68.8%, 70.6% and 88.8%. Reintroducing those snapshots alone would miss the low-agenda regimes.

### Does the joint auxiliary loss improve play?

Start all arms from seed 17 with fresh weights. The scratch arms never receive teacher data. The imitation arms use exactly the same complete training deals, first ensuring coverage of all designs and then filling the remainder at random. The fit sample includes 248,122 choices on 1,024 games at the default settings. Stage zero is before the first PPO game, after fitting for the imitation arms. All arms keep policy, value and visible change prediction. They receive the same data layout and have the same network architecture.

- `none` ignores every belief label.
- `shared` propagates the joint loss through the belief head into the shared network. Its weight is .2, as in the earlier training runs.
- `detached` predicts the same labels from detached representations. Its gradients are clipped separately after the policy gradients. A separate AdamW parameter group isolates its moments and updates. Missing targets do not advance the head's optimizer state.

The intervention covers presence in the opposing hand, agendas at unknown roots and printed end-the-run text on ice. No hidden labels or belief predictions enter action selection. For PPO, use fresh ordinary starts for the belief loss and omit artificial exercises from that loss. Every arm still trains on the same scheduled exercises. Both arms with labels use the same label definitions. If policies diverge, they can reach different states.

```sh
python -B bench/neural/ablate.py .neural/belief-a --data .neural/study/varied-v2 --rival .neural/study/imit-ppo.pt --deals joint-belief-pilot-a --runtime bun --fit-games 1024 --games 1024 --eval-games 48 --workers 5 --parallel 160
python -B bench/neural/belief_curve.py .neural/belief-a
```

First check identical non-probe weights, rollout digests and choices for `none` and `detached`. The analysis checks every candidate outcome and step count. Play all candidate matches even when the parameters match. Use the fixed control store across all arms, stages and lanes. For each side compare shared against none at the same training budget and compare gains from stage zero. Prioritize the equal mixture of Medium, Guarded and the frozen pilot, keep Hard separate and examine all individual opponents. Belief accuracy alone cannot establish a playing advantage.

#### Results of the clean start

All six models reached 1,024 self-play games. The no-label and detached arms matched on training deal schedules, rollout digests and non-probe weights. Their 1,536 paired challenger results at the two checkpoints were identical down to step count. Every panel used the same 336 control results. The initial 1,024 demonstration games for imitation were a small common sample, so these win rates cannot be compared directly with the full-scale learners.

| Lane and seat | Transfer at start, none → shared | Transfer after PPO, none → shared | Paired difference after PPO, points (95%) | Hard after PPO, none → shared |
| --- | ---: | ---: | ---: | ---: |
| Scratch Corp | 3 → 3 | 6 → 7 | +0.7 (−2.4 to +3.8) | 0 → 0 |
| Scratch Runner | 11 → 11 | 9 → 10 | +0.7 (−4.3 to +5.6) | 2 → 2 |
| Imitation Corp | 17 → 23 | 21 → 25 | +2.8 (−4.5 to +10.0) | 4 → 2 |
| Imitation Runner | 24 → 28 | 25 → 30 | +3.5 (−4.8 to +11.8) | 1 → 2 |

Transfer counts are out of 144 per seat, with 48 games against each of Medium, Guarded and the frozen neural pilot. Hard counts are out of 48 per seat. On the imitation lane, the shared model already led by six Corp and four Runner wins after the supervised fit. Over PPO that lead shrank by two Corp wins and grew by one Runner win. The corresponding scratch changes were one additional win per seat. This screen gives no clear evidence for faster learning. Retain all three modes for replication at larger budgets. A [separate study](search.md) tests using beliefs only at decision time.

### Continuing across trainer changes

A new study can start from a paired checkpoint and its lagged opponents. Supply the same base imitation weights and the same frozen evaluation opponent. The trainer verifies the parent manifest, model hashes, architecture, optimizer presence, game counts, ancestry and matched assignments. It reevaluates both starting policies with the new code and fixed controls before training. Keep the old study intact. For a new study `--fade` counts games from its starting checkpoint.

```sh
python -B bench/neural/scale.py .neural/scale-b --from-run .neural/scale-a --at 16384 --imitation .neural/study/imit-v2.pt --rival .neural/study/imit-ppo.pt --deals paired-4090-b --total 65536 --until 32768 --eval-games 144 --workers 6 --parallel 192 --games 512 --runtime bun --binary --headless --persistent --bucket --bf16 --deterministic --cuda-graphs --ordinary-beliefs --temperature .6
python -B bench/neural/curve.py .neural/scale-b
```

Compare checkpoints within a study. Older panels sometimes evaluated frozen controls together with the candidate. The curve tool rejects changed control winners even for those legacy panels. A new control suite may legitimately differ from an old one.

The `rollout_bench.py` workload with 128 games, seed 17 and the two scratch checkpoints in the [performance example](README.md#local-performance-options) used 25,607 neural decisions on all three graph passes and on the identically padded reference. All four trajectory hashes matched, including recurrent inputs, chosen moves, log probabilities, values and game results. Capture plus the first run took 12.95 seconds. Warm replays took 10.14 and 9.22 seconds. Padded inference without graphs took 26.54 seconds. Dynamic inference took 28.05 and 20.47 seconds with 25,688 decisions and a distinct, repeatable trajectory hash. Other training ran at the same time on this 4090. These are rollout times under contention, with no PPO updates.

Two independent PPO processes starting at the same scratch checkpoint used 48 games per rollout, two updates, three workers, 48 slots, seed 17 and `--deterministic --bf16 --cuda-graphs`. The two rollout hashes and all 104 final model tensors matched across processes.

Both original learners completed 16,384 games with matched assignments, 4,564 exercises and no incomplete matches. In the last block, pooling the two pilots in each league, the Corp won by points in 71 of 1,656 ordinary scratch games and 665 of 1,656 imitation games. The original 48-deal panel gave 23/144 and 21/144 transfer wins for scratch and 75/144 and 70/144 for imitation, in Corp and Runner order. Against Hard the corresponding counts were 0/48, 3/48, 14/48 and 9/48.

With the new runtime at 16,384, fresh development deals and challenger temperature .6, scratch won 75/432 and 74/432 in transfer, and 4/144 and 15/144 against Hard. Imitation won 265/432 and 210/432 in transfer, and 43/144 and 37/144 against Hard. The difference from earlier estimates illustrates the uncertainty of individual panels.

### Development at 32,768 games

Scale B finished another 16,384 games per lane, including 1,619 exercises each, with no incomplete matches. Its two panels share 144 development deals across all seats and opponents. Changes are percentage points since 16,384 on those same deals. The approximate paired 95% intervals measure deal variation for these checkpoints. A second training seed could produce a different learning curve.

| Lane and seat | Hard | Change vs Hard | Medium | Guarded | Frozen | Combined transfer | Transfer change |
|---|---:|---:|---:|---:|---:|---:|---:|
| Scratch Corp | 13 | +6.2 [1.1, 11.4] | 30 | 34 | 58 | 122/432 | +10.9 [5.8, 16.0] |
| Scratch Runner | 21 | +4.2 [−1.9, 10.2] | 34 | 44 | 36 | 114/432 | +9.3 [4.8, 13.7] |
| Imitation Corp | 60 | +11.8 [2.8, 20.8] | 79 | 96 | 103 | 278/432 | +3.0 [−2.2, 8.2] |
| Imitation Runner | 37 | 0.0 [−8.2, 8.2] | 52 | 84 | 90 | 226/432 | +3.7 [−1.3, 8.7] |

Use `python -B bench/neural/outcomes.py .neural/scale-b --at 32768` for paths to victory against each opponent. In transfer, Scratch Runner lost to Corp points in 296 games, versus 107 for Hard in the same seat. Imitation Runner lost to points in 165 and flatlined in 41, compared with 16 flatlines for Hard. The panels have no run targets or game histories, so those gaps alone cannot explain which moves caused the losses. Confirmation remains unused.

### Matched forks

Use one common set of flags and the same source snapshot in two new directories. Start both studies from `--from-run .neural/scale-b --at 32768 --total 36864`, change the deal prefix, remove `--until`, and share a new `--control-cache .neural/fork-32k-controls`. Run the baseline first. For the second study add `--imitation-lr-scale 2 --scratch-style 1`. Optionally use `--initial-panels .neural/fork-32k-base` to reference the identical verified pre-training measurement. Every subsequently trained checkpoint plays its own full set of challenger games.

Only the imitation optimizer learning rate changes on that lane. For Scratch, a separate per-deal draw chooses −1, 0 or +1. On ordinary frozen Corp turns add that offset to its own agenda play logits and subtract it from asset and upgrade play logits. Other actions, the learner's distribution, exercise games, both registered lists and the evaluation pilots are untouched. `remote_prevalence` reports the share of hidden unadvanced remote cards that were agendas at the first observed Runner action of each turn, split by observed age and ice. These training diagnostics use labels released at game end. The control logs the same random groups with no offset. Compare `python -B bench/neural/fork_curve.py .neural/fork-32k-base .neural/fork-32k-changed` by seat and opponent before deciding on any longer run.

### Worker sweep at 32,768 games

One cold and two warm rollouts per configuration used the same 1,024 league deals (`sweep-32k-a`), Scratch weights at 32,768, and lagged weights at 30,720. The table averages warm runs on the 4090. Only the learner's decisions with alternatives count in the learner column. All includes the frozen pilot and forced prompts. Peak is the larger warm PyTorch allocation during rollout. It excludes PPO, reserved memory and simulator processes.

| Workers / slots | Cold s | Warm s | Games/s | Learner/s | All/s | Mean batch | Read s | Inference s | Peak MiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 6 / 192 | 60.8 | 57.8 | 17.7 | 2,595 | 4,784 | 77 | 33.0 | 18.7 | 428 |
| 8 / 384 | 54.6 | 53.0 | 19.3 | 2,861 | 5,272 | 126 | 30.3 | 16.7 | 703 |
| 10 / 512 | 53.8 | 48.3 | 21.2 | 3,149 | 5,796 | 145 | 27.4 | 15.2 | 741 |
| 12 / 768 | 46.6 | 41.4 | 24.7 | 3,636 | 6,732 | 182 | 23.9 | 12.6 | 780 |
| 16 / 1,024 | 43.0 | 37.6 | 27.2 | 3,981 | 7,368 | 205 | 21.1 | 11.7 | 879 |

The fastest setting yielded 53% more useful choices/s. It still spent 56% of rollout time waiting for and decoding simulator responses. Trajectories matched exactly across repeats within each setting. Batch shapes differ across settings and can change trajectories. Some CPU builds and tests overlapped. No competing GPU training ran during the sweep.

A separate 256-game six-worker run compared immediate dispatch (2,951 learner choices/s) and up to one extra millisecond of waiting (2,622) against synchronized batches before and after (2,492 and 2,671). Immediate dispatch cut read time from 8.36 to 1.46 s but shrank the mean batch from 51 to 14. Both dispatch logs reproduced their respective trajectory hashes on replay. The matched forks use synchronized 16-worker rollouts, 1,024 games per update and two updates per block. Compare forks against their own baseline since this also changes the optimizer schedule.

### Runner survival experiment

Fork two more runs from the same 32,768 anchors with the baseline flags, shared controls and identical initial readings. For one, add `--scratch-hazard detached --imitation-hazard detached`. For the other, set both to `shared`. The predictor reads only the pre-action representation of the selected move. It trains on the final eight voluntary Runner decisions before a flatline as positives, and other voluntary Runner decisions from completed ordinary games as negatives. Forced choices, exercises and truncated games have no target. The predictor and the training labels never enter inference.

Use binary cross entropy with weight .2, independently clipped gradients and a separate AdamW optimizer for the head. Only the shared version backpropagates to the learner. Its Brier and log losses are minibatch diagnostics during training. Use `fork_curve.py` on baseline versus detached to check identical trajectories and game outcomes, then detached versus shared to measure the effect on playing strength. Examine points losses as well as flatlines. A passive Runner could reduce flatlines by giving up winning chances.

### Four thousand more games from the same policy

The first two forks used the 16-worker rollout setting, 144 new development deals per opponent (`fork-32k-a-development`), 10% exercises and two 2,048-game blocks per lane. Both started from the same model, optimizer and lagged policy in each lane. No evaluation opponent provided training actions. Transfer combines Medium, Guarded and the frozen neural pilot. The intervals on differences from baseline cluster results on the same deal.

| Learner and seat | Transfer at 32,768 | Baseline at 36,864 | Changed at 36,864 | Change in points [95%] | Hard wins out of 144, baseline → changed |
|---|---:|---:|---:|---:|---:|
| Scratch Corp | 125 | 128 | 133 | +1.2 [−3.6, +6.0] | 9 → 8 |
| Scratch Runner | 119 | 128 | 125 | −0.7 [−5.1, +3.7] | 22 → 19 |
| Imitation Corp | 283 | 281 | 302 | +4.9 [+0.4, +9.4] | 58 → 58 |
| Imitation Runner | 244 | 239 | 239 | 0.0 [−4.5, +4.5] | 38 → 33 |

The broader mix of frozen Corp styles gave Scratch no clear advantage. Doubling the imitation learning rate added six Corp wins against Medium, seven against Guarded and eight against the frozen pilot. Runner gained twelve against Medium but lost three against Guarded and nine against the frozen pilot. This is an exploratory signal for a longer test of the larger step size. A single training seed and many comparisons limit the evidence even for Corp. Hard results alone would have missed this direction.

### Manual timing and the smaller observation

`timing.py .neural/timing-a --scratch .neural/scale-b/scratch-032768.pt --imitation .neural/scale-b/imitation-032768.pt` keeps the referee in TS. With local Bun, temperature .6 and 32 Gateway development deals, each entry is wins out of 32 against Medium, Guarded and Hard in that order. Every row uses the same weights, lists, deals and player seeds. Changes accumulate down each lane's rows.

| Lane and change | Corp | Runner | Total / 192 |
|---|---|---|---:|
| Scratch as trained | 0, 1, 0 | 3, 0, 1 | 5 |
| Both players see all timing windows | 0, 3, 0 | 1, 2, 0 | 6 |
| Use just the engine menu | 0, 3, 0 | 1, 1, 0 | 5 |
| Compact inputs | 1, 4, 0 | 2, 0, 0 | 7 |
| Skip network calls on sole Continue | 3, 4, 1 | 2, 0, 1 | 11 |
| Imitation as trained | 16, 19, 8 | 9, 17, 7 | 76 |
| Both players see all timing windows | 18, 21, 16 | 10, 12, 6 | 83 |
| Use just the engine menu | 18, 21, 16 | 10, 11, 6 | 82 |
| Compact inputs | 13, 20, 8 | 4, 6, 1 | 52 |
| Skip network calls on sole Continue | 3, 21, 5 | 2, 6, 3 | 40 |

For imitation the move to compact inputs cost 15.6 percentage points (paired approximate 95% interval −25.1 to −6.1, grouped by deal). Bypassing forced passes cost a further 6.25 points. It changes recurrent history and the player random stream. Scratch had very few wins. These are measurements of transfer to a new observation format on four matchups. Do not infer either a native rules problem or an advantage from hiding timing windows.

Use `input_probe.py TRACE --checkpoint MODEL --games 12` on a directory written by `native.py`. It replays the same self-play trajectory through both seat encoders, including forced passes, and restores groups of features one at a time. It always uses the full policy's memory immediately before that decision. On the first 12 Gateway games from each transferred policy, mean KL divergence at .6 on voluntary moves was as follows.

| Lane | Seat | Decisions | Compact | Restore board and pointers | Restore action label fields | Restore state |
|---|---|---:|---:|---:|---:|---:|
| Scratch | Corp | 710 | .138 | .071 | .084 | .119 |
| Scratch | Runner | 1,354 | .132 | .076 | .098 | .126 |
| Imitation | Corp | 823 | .481 | .281 | .384 | .459 |
| Imitation | Runner | 2,683 | .239 | .139 | .161 | .165 |

The compact projection changed the imitation pilot's top action on 20.8% of Corp and 10.5% of Runner opportunities. Restorations overlap. A smaller one-step discrepancy need not improve wins. Test a compact pilot with its own recurrent history and fresh play before adopting a faster representation. The main training series continues with the complete observation and a development panel at 4,096 and then every 16,384 games plus the final checkpoint.

### Self-distillation for the native simulator

[Policy distillation](https://arxiv.org/abs/1511.06295) suggests fitting a new policy to the distribution of an existing one. Here the two networks have identical architecture but different observations. Each frozen full-input policy labels only its own compact self-play. No other pilot supplies a move or target. The proposed student starts as a copy of that policy. It minimizes forward KL at temperature 1, plus .5 times value mean square error, in separate seat histories with gradients truncated every 96 full prompts. Two passes use AdamW at .00003. Keep the ordinary and pass-bypass schemas separate.

Use the Gateway workload with 64 games, 32 slots and seed `parity-n1` described in [the native workbench](../rust/README.md). Repeat with each full-input lane checkpoint at 32,768 games. The trace records a content hash of the source model. The first experiment used archived paths before this hash was added. Rerunning both traces with hashed source checkpoints produced byte-identical choices and workload files.

```powershell
python -B bench/neural/native.py .neural/parity-n1.json .neural/compact-trace --checkpoint .neural/scale-b/imitation-032768.pt --transfer --forced-passes --runtime bun
python -B bench/neural/distill.py .neural/compact-trace .neural/compact-fit --checkpoint .neural/scale-b/imitation-032768.pt --games 64 --validation 16 --epochs 2 --runtime bun
```

`--forced-passes` on the rollout determines which actions are stored. The replay reconstructs all of them. Passing the flag on **distill.py** also bypasses a sole Continue in the student's history during fitting and evaluation. The reference always receives every window and retains its own memory. The two networks see matching legal menus, the acting player's projection and both registered lists. The final 16 complete games per lane measure prediction differences. The separate timing-a deals measure actual play, with the TS referee and regular manual menu. These are development results.

| Student, all prompts | Held-out top choice disagreement, before → after | KL at .6, before → after | Wins vs Medium, Guarded, Hard before → after |
|---|---|---|---|
| Scratch Corp | 14.1% → 8.8% | .132 → .057 | 1, 4, 0 → 0, 2, 0 |
| Scratch Runner | 28.2% → 13.2% | .159 → .043 | 2, 0, 0 → 3, 1, 1 |
| Imitation Corp | 22.6% → 6.9% | .543 → .061 | 13, 20, 8 → 14, 22, 13 |
| Imitation Runner | 10.0% → 4.4% | .250 → .041 | 4, 6, 1 → 3, 12, 5 |

The transferred baseline reproduced all 384 recorded game results from the original compact timing diagnostic, including prompt counts. Scratch stayed at 7/192. Imitation improved from 52 to 69 of 192, or +8.9 points (paired approximate 95% interval +0.6 to +17.2, clustered by deal). The full observation won 82. Imitation gained 9/64 against Hard and 8/128 against the other two opponents (+6.25 points, −4.5 to +17.0). A limited recovery on four Gateway pairs warrants testing the cheaper pass profile. It does not justify moving the main training series to the smaller inputs.

### Distillation with forced passes bypassed

Adding `--forced-passes` during fitting and evaluation reproduced every prior baseline result on the 384 games, including prompt counts. As above, the reference observes every window, and each lane starts from its own weights.

| Student | Top choice disagreement, before → after | KL at .6, before → after | Wins vs Medium, Guarded, Hard before → after |
|---|---|---|---|
| Scratch Corp | 20.1% → 6.2% | .255 → .048 | 3, 4, 1 → 0, 0, 0 |
| Scratch Runner | 28.1% → 12.7% | .190 → .045 | 2, 0, 1 → 2, 0, 0 |
| Imitation Corp | 28.9% → 9.3% | 1.216 → .095 | 3, 21, 5 → 15, 21, 9 |
| Imitation Runner | 10.0% → 5.7% | .272 → .083 | 2, 6, 3 → 9, 9, 7 |

Imitation gained 30 wins (40 → 70 of 192, +15.6 points, paired approximate 95% interval +7.5 to +23.8). Of these, 22 came against Medium and Guarded (+17.2 points) and eight against Hard (+12.5). The full-input reference won 82 games. Scratch dropped from 11 to two (−4.7 points, −8.4 to −1.0) despite improved imitation metrics. Compact self-distillation is worth revisiting with stronger policies and broader registrations. Neither lane has established sufficient playing strength on this profile for a switch.

### Does flatline prediction help the player?

The detached predictor matched every baseline training trajectory across eight rollouts, plus all 2,304 live candidate outcomes in the two endpoint panels. The table compares the same predictor with gradients enabled into the shared model. Each lane played another 4,096 games from the same 32,768-game start. Differences use the same paired development deals as the other forks.

| Seat | Transfer wins out of 432, detached → shared | Change in points [95%] | Hard wins out of 144, detached → shared |
|---|---:|---:|---:|
| Scratch Corp | 128 → 139 | +2.5 [−2.5, +7.6] | 9 → 6 |
| Scratch Runner | 128 → 129 | +0.2 [−4.5, +5.0] | 22 → 19 |
| Imitation Corp | 281 → 291 | +2.3 [−2.3, +6.9] | 58 → 48 |
| Imitation Runner | 239 → 249 | +2.3 [−1.9, +6.5] | 38 → 35 |

Against the transfer opponents, Scratch Runner flatlines rose from 23 to 26. Imitation Runner flatlines fell from 24 to 19. Neither interval excluded zero. Imitation Runner lost 22 games to flatline against Hard in each arm. The inconsistent effects give little support for this auxiliary signal. Most Runner losses are to points, which motivates credit assignment earlier in the game.

### Staging the PPO rollout on the 4090

Use `ppo_bench.py --checkpoint .neural/scale-b/scratch-032768.pt --past .neural/scale-b/scratch-030720.pt --runtime bun --games 256 --workers 8 --parallel 256 --batches 1024 2048`. Repeat for imitation. Each lane generated one rollout and replayed identical examples from the same optimizer state. At each batch size the model, optimizer and metrics matched exactly between the host and device paths. Times include staging and both PPO epochs, using the median of two warm runs per method. Each method also had a cold run.

| Lane | Batch | Host seconds | Resident seconds | Peak allocated MiB, host → resident |
|---|---:|---:|---:|---:|
| Scratch | 1,024 | 7.424 | 6.955 | 2,856 → 3,153 |
| Scratch | 2,048 | 7.273 | 6.647 | 5,276 → 5,575 |
| Imitation | 1,024 | 7.024 | 6.518 | 2,972 → 3,267 |
| Imitation | 2,048 | 7.285 | 6.498 | 5,512 → 5,810 |

Adopt `--resident` at 1,024 for both lanes. This saved 6.3% and 7.2% of PPO time respectively. Changing the minibatch size would also change the number of updates. These memory figures cover the 256-game pilot only.

### Longer continuation and actor credit assignment

Use the 32,768 continuation settings with `--total 65536 --deals scale-d --eval-games 144 --workers 16 --parallel 1024 --batch 1024 --imitation-lr-scale 2 --resident` and a dedicated controls directory. Keep the original opponent, per-lane optimizer and lagged snapshots. The independent, frozen manual timing pilot is documented in [the native workbench](../rust/README.md).

The original evaluation stopped on Scratch Corp vs Guarded Runner at deal 24. The game was still progressing at turn 163 after 3,000 decisions and turn 323 after 6,000. A diagnostic run through 6,200 steps reproduced the other 575 Guarded outcomes and still had no winner in this game. To avoid selecting another seed, the revised development procedure counts an explicitly capped challenger as a non-win, preserves the raw outcome without a winner, and records the deal and turn in `capped_nonwins`. All 2,159 completed outcomes and the one capped deal reproduced on a fresh run, including all 1,008 controls. This is a retrospective change to the development procedure, only for the standard 3,000-step budget. More than 0.5% capped challenger games stops the panel. Unexplained incomplete games, incomplete controls and any incomplete confirmation game still invalidate evaluation.

For the separate credit assignment test, start two fresh 4,096-game forks per lane with the same source and seed `gae-32k-a`. Set `--total 36864 --new-rival --rival .neural/belief-a/scratch/none/1024.pt` and restore the original imitation rate. Use one shared controls directory for this new field. Reuse the baseline's starting panel with `--initial-panels` and change only `--scratch-gae .95 --imitation-gae .95` on the treatment. Compare with `fork_curve.py BASE LONG`. It verifies that the first rollout precedes any difference between arms. The frozen Scratch opponent provides a teacher-free comparison. Guarded remains related to Hard.

The critic trace parameter stays at .95. With roughly 100 voluntary decisions per learner game, the actor's direct weight on a terminal signal 20 decisions later rises from .8²⁰ ≈ .012 to .95²⁰ ≈ .358. The critic supplies the remaining bootstrap estimates. Monitor advantage RMS, clipping and policy divergence alongside paired wins. Larger trace parameters can increase variance.

The new opening panel at 32,768 games used 144 deals per seat and opponent. Use `outcomes.py .neural/long-d --at 32768` to score the same-seat comparisons. The output reports reaching the step cap separately from every actual ending. A capped game is a negative swing only when the paired Hard baseline won.

| Pilot | Corp transfer / 432 | Runner transfer / 432 | Corp vs Hard / 144 | Runner vs Hard / 144 |
|---|---:|---:|---:|---:|
| Scratch | 128 | 124 | 8 | 26 |
| Imitation | 278 | 224 | 55 | 30 |
| Hard control | 366 | 304 | 84 | 60 |

Against transfer opponents Scratch Runner lost to points 288 times and flatlined 20 times. Imitation Runner lost to points 172 times and flatlined 36 times. The control Runner lost to points 119 times and flatlined nine times. These are results on development lists. The historical Guarded opponent and imitation-derived neural opponent make this a related field. Performance here is insufficient evidence of general play against humans.

### Which runs turn into steals?

`run_audit.py` plays fresh development games and logs the resources, visible defenses and programs at commitment, then records run outcomes. A basic retry follows the last **failed** basic run declared against the same server that turn. A revisit follows **any** earlier run on that target with at least one card access, even an automatic access. These groups can overlap. Redirects and replacements can move the actual access elsewhere. Favorable changes such as a cheaper defense, more credits or another program are descriptive. A second attempt can provide value even without a steal. Capped games stay in the raw trace and are excluded from rates.

Run this from `game/` for each policy. Replace both occurrences of LANE with `scratch` or `imitation`.

```sh
python -B bench/neural/run_audit.py .neural/actions-a-LANE --checkpoint .neural/scale-b/LANE-032768.pt --past .neural/study/imit-ppo.pt --games 24 --deals scale-d-development --device cpu --runtime bun --workers 4 --parallel 48 --deterministic --binary --selective --headless
```

Both seats finished all 24 deals against each of Guarded, frozen imitation, Medium and Hard, 384 games across the two policies. These CPU samples use temperature 0.6 and their own batch shapes. Only the neural Runner's games are summarized here (96 games per policy). Counts are runs with at least one access or steal, including automatic effects. The second table counts individual steals.

| Policy | All runs | Accessed | Stole | Basic retries / accessed / stole | Immediate retry with unchanged measured conditions / stole |
|---|---:|---:|---:|---:|---:|
| Scratch | 3,173 | 2,493 | 203 | 114 / 17 / 2 | 59 / 1 |
| Imitation | 1,593 | 1,135 | 258 | 87 / 6 / 6 | 14 / 0 |

| Same-turn revisit target | Scratch runs / steals | Imitation runs / steals |
|---|---:|---:|
| Archives | 292 / 0 | 1 / 0 |
| Remote | 153 / 0 | 1 / 0 |
| HQ | 220 / 18 | 23 / 2 |
| R&D | 251 / 25 | 97 / 14 |

The difference by target motivates a test of learning delayed outcomes. The earlier count of explicit access prompts missed automatic accesses. To count the later revisit groups on existing JSONL, apply `run_audit.annotate` to each game's ordered run list before calling `summary` by seat. Recomputing the audit matched all existing summary fields.

### Selected actions and delayed outcomes

The `ppo --milestones none|detached|shared` switch tests auxiliary prediction without changing PPO rewards, legal moves or policy inputs. Require v2 with mechanics, `--selective` and self-play or a same-ancestry neural league. In a complete ordinary game, count the learner's voluntary agenda plays from HQ and advances. For each, predict whether **that physical copy** is scored or stolen by the end of the next Corp turn or earlier game end. A score followed by a forfeit still counts. Several actions can label the same agenda. For voluntary basic runs predict any engine-recorded card access and any steal on the corresponding Run object. Exclude exercises, incomplete games, forced choices, unstarted runs and actions of frozen opponents. Each label describes what happened under the selected continuation. It cannot say what an unchosen move would have achieved.

The four independent logits come from a normalized chosen-action representation. Average binary cross-entropy equally across represented seats with weight 0.2. The predictor has its own AdamW optimizer at 0.001 and separate clipping. Only shared mode passes gradients into the policy. Checkpoints carry head and optimizer state plus provenance. No predictions or outcomes enter inference. The earlier flatline auxiliary and this experiment are mutually exclusive per policy.

Use `scale.py --scratch-milestones MODE --imitation-milestones MODE` on matched forks, with `--initial-panels` pointing to the control fork. Compare with `fork_curve.py`. The first rollout must match, and all detached rollouts and comparable live evaluation results must match. In a CPU pilot from the 32,768 Scratch checkpoint with 12 mixed games per update, two updates matched the no-head trajectory hashes and every policy and optimizer tensor in detached mode. Shared matched the first rollout and diverged on the second as expected. This is an isolation check. Playing strength still requires paired development evaluation.

### Results of the longer actor trace

With the 1,024-game teacher-free snapshot as the third transfer opponent the field was much easier than the scale-d field. Compare arms within this experiment only. Each arm plays 4,096 new training games per lane. The first 1,024 games per lane matched before the update. Each evaluation has 144 deals shared across opponents and seats. Numbers in brackets are paired 95% intervals in percentage points, clustered by deal.

| Lane and seat | Transfer wins .80 → .95 / 432 | Difference | Hard wins .80 → .95 / 144 | Difference |
|---|---:|---:|---:|---:|
| Scratch Corp | 213 → 206 | −1.6 [−6.5, 3.3] | 15 → 21 | +4.2 [−3.0, 11.4] |
| Scratch Runner | 232 → 233 | +0.2 [−3.1, 3.5] | 18 → 18 | 0.0 [−5.5, 5.5] |
| Imitation Corp | 314 → 318 | +0.9 [−3.1, 5.0] | 59 → 45 | −9.7 [−18.0, −1.5] |
| Imitation Runner | 297 → 307 | +2.3 [−2.4, 7.0] | 46 → 42 | −2.8 [−11.0, 5.4] |

Across updates and seats, advantage RMS rose from .139–.172 to .257–.315. Maximum reported policy KL rose from .00380 to .00683 in Scratch and .00055 to .00109 in Imitation. The imitation gains came mainly against Guarded. There is no clear transfer advantage and one adverse Hard result among multiple comparisons. Retain .80 on the main training runs. This is a single paired seed per arm and the intervals exclude training-seed variation.

### Can one targeted Runner update improve run selection?

The two 32,768-game policies stayed frozen. Each played Runner for 512 varied training deals against its own lineage at 30,720, with no scripted opponents. The two learners won 247 and 252 games respectively. We logged every legal alternative's log probability and the selected action's terminal-reward GAE with both trace parameters at .95. Each basic run gets a 12-feature vector per server type using the existing observation, including previous attempts and stops. Reaching a server need not produce a card access. Non-run actions have zero offset and still contribute to the probability normalization. All menus, recurrent states and opponent inputs are unchanged by the adjustment on a fixed history.

This diagnostic borrows the trust-region idea from [Schulman et al.](https://proceedings.mlr.press/v37/schulman15.html). Fit a single natural gradient step with .001 ridge. Backtrack using only the training menus, require a positive surrogate improvement and cap absolute logit changes at .8. At the sampling temperature of 1 the measured mean KL on logged menus was .01864 over 28,764 Scratch windows and .01834 over 27,658 Imitation windows. The .02 limit applies to those windows. At .6 the offset after temperature scaling can be as large as 1.33. Neither the surrogate nor the KL limit guarantees better play on new positions.

For each lane run the following from `game/` with fresh paths and the same simulator binary. These commands use PowerShell and the default self-play deal prefix `run-update-a`. The initial training archives predate the extra runtime and source hashes. Their schema, training prefix, checkpoints, Torch version and data hash were saved. Later collection records the additional hashes.

```powershell
$lane = 'scratch'
$base = ".neural/scale-b/$lane-032768.pt"
$data = ".neural/run-update-a-$lane"
python bench/neural/run_update.py collect "$data.npz" --checkpoint $base --past ".neural/scale-b/$lane-030720.pt" --runtime $env:BUN --games 512 --workers 4 --parallel 128
python bench/neural/run_update.py fit "$data.npz" "$data.json"
foreach ($group in 'a','b') {
  $t = if ($group -eq 'a') { '.6' } else { '1' }
  $out = ".neural/intent-$group-$lane"
  $flags = @('--checkpoint',$base,'--past','.neural/study/imit-ppo.pt','--games','48','--deals',"intent-$group-development",'--temperature',$t,'--device','cpu','--runtime',$env:BUN,'--workers','4','--parallel','96','--deterministic','--binary','--selective','--headless')
  python bench/neural/run_audit.py $out @flags
  python bench/neural/run_audit.py "$out-updated" @flags --run-update "$data.json"
  python bench/neural/run_update.py compare $out "$out-updated"
}
```

The first screen used deployment temperature .6. A follow-up with **the same fits** used temperature 1 on different development deals. Within each pair, each of 48 deals was shared across opponents and seats. All 192 unchanged Corp outcomes and run audits matched in each comparison. Only challenger games were played. The comparison uses paired 95% intervals by deal and reports Hard separately.

| Runner, temperature | Transfer wins / 144 | Change in pp [95%] | Hard wins / 48 | Change in pp [95%] |
|---|---:|---:|---:|---:|
| Scratch .6 | 34 → 33 | −0.7 [−7.8, 6.5] | 5 → 7 | +4.2 [−5.9, 14.2] |
| Imitation .6 | 78 → 65 | −9.0 [−17.4, −0.6] | 11 → 13 | +4.2 [−7.4, 15.8] |
| Scratch 1 | 40 → 32 | −5.6 [−13.2, 2.1] | 8 → 4 | −8.3 [−19.8, 3.1] |
| Imitation 1 | 75 → 71 | −2.8 [−11.2, 5.7] | 13 → 16 | +6.3 [−8.5, 21.0] |

At .6 Scratch revisits to Archives fell from 715 to 569 while remote revisits grew from 340 to 479. A change in these counts could reflect different game lengths and opportunities. There was no consistent transfer benefit. Keep both original policies. The opposite movement on Hard and transfer for Imitation illustrates the risk of selection by Hard wins alone.

### Halfway through the longer continuation

At 49,152 games both 144-deal panels finished without a cap. Each reused 1,008 fixed control games. The intervals compare the same seat and deal against the same opponent, clustering the three transfer results for each deal. Transfer combines Medium, Guarded and a frozen imitation policy. The two scripts share some logic with Hard. These are development estimates with one seed per learner and multiple comparisons. The initial Scratch panel includes the one capped non-win against Guarded described above.

| Learner | Transfer wins / 432 at 32,768 → 49,152 | Change in pp [95%] | Hard wins / 144 | Change in pp [95%] |
|---|---:|---:|---:|---:|
| Scratch Corp | 128 → 189 | +14.1 [8.4, 19.8] | 8 → 12 | +2.8 [−2.3, 7.9] |
| Scratch Runner | 124 → 153 | +6.7 [1.8, 11.6] | 26 → 28 | +1.4 [−5.3, 8.1] |
| Imitation Corp | 278 → 284 | +1.4 [−4.1, 6.9] | 55 → 54 | −0.7 [−10.3, 8.9] |
| Imitation Runner | 224 → 239 | +3.5 [−1.6, 8.6] | 30 → 43 | +9.0 [1.1, 17.0] |

The matched Hard controls won 366 and 304 transfer games and 84 and 60 mirror games as Corp and Runner respectively. The gap in Scratch Corp remains large. Only five wins against Hard came from scoring. Imitation Runner still flatlined 32 times against Hard (11 in the paired control). Wider transfer progress favors continuing Scratch. Recheck both lanes at the scheduled endpoint without changing the opponent based on these scores. Use `curve.py .neural/long-d` and `outcomes.py .neural/long-d --at 49152`.

### Visible ice and frozen Corp placement

Two separate hypotheses concern whether a learner uses the public board effectively and which boards it gets to practice on. Both operate on the ordinary v2 observations. Neither supplies choices from scripts, a search controller, true hidden labels or future outcomes.

* `train.py ppo --route-features` adds four zero-initialized Runner logit adjustments. Each is bounded to ±1 by tanh applied to 32 times its trainable weight. On a basic run, check whether all visible relevant ice have a corresponding installed breaker type. On a play from grip, check whether a program would provide a missing match or duplicate an existing one. The test requires active, rezzed non-bioroid ice with a live end effect and a printed unconditional End the run subroutine. AI counts as a wildcard. This deliberately rough test cannot establish whether a break is affordable, a bypass is available, or a card has special restrictions. No option is removed. The model retains the setting across saves. The prior optimizer moments are restored before adding the new weights.
* `--past-ice-style 2` changes only the frozen Corp in ordinary training games against a neural Runner of the same ancestry. A seeded random permutation favors one of HQ, R&D, Archives and remotes per game. Within each physical ice card and quoted cost, apply offsets of ±2 and ±2/3 to destination log probabilities and renormalize to the original group mass. Scripted and evaluation opponents are excluded. No new data enter the learner. The random assignment can be used to analyze exposure in the baseline too.

For each lane, use the frozen 49,152 policy and its own 47,104 predecessor for the paired exposure check. The two arms replay the same varied deals with fresh per-seat sampling streams keyed identically. They do not update any parameters. The output contains per-game counts and a report for each arm.

```powershell
foreach ($lane in 'scratch','imitation') {
  python -B bench/neural/route_probe.py ".neural/route-probe-a-$lane" --runtime bun --checkpoint ".neural/long-d/$lane-049152.pt" --past ".neural/long-d/$lane-047104.pt" --games 192 --parallel 96 --workers 4
}
```

| Runner, baseline → changed Corp | Preferred server options with ice | Chosen basic runs lacking a match | Chosen installs adding a match | Wins / 192 | Won only with change | Won only without |
|---|---:|---:|---:|---:|---:|---:|
| Scratch | 81.4% → 89.1% | 1,143 → 932 | 41 → 49 | 56 → 66 | 23 | 13 |
| Imitation | 68.2% → 81.5% | 203 → 189 | 68 → 66 | 102 → 97 | 34 | 39 |

Count all offered basic-run destinations across the observed positions, including every remote separately. These are opportunity-weighted exposure measures. The games can differ in length. The treatment changed which sites were protected, but making one opponent more predictable can also make it easier to beat. Test learning separately with matched league forks and the unmodified development panel.

For `scale.py` use `--scratch-routes --imitation-routes` in one fork and `--scratch-ice 2 --imitation-ice 2` in another. Use one unchanged baseline, identical seed, optimizer, checkpoint, game budget, cached controls and initial panels. Compare each treatment with `fork_curve.py`. The first route rollout must be identical before learning. Changing an opponent can affect the first rollout. Six 16-game CPU smoke runs at 49,152 preserved the initial trajectory hash for each lane when adding the weights, changed both when varying the opponent, and completed one PPO epoch each. They do not establish a strength gain.

### Sending registered deck lists once per game

For full v2 binary training, `train.py ppo --binary --registration-prefix` opts into the NRW2 worker protocol. The first request for each game carries both registrations in their normal sorted order and every later request omits those rows. The receiver reconstructs the original input before batching or saving a trajectory. Positions and links still refer to the full board. Caches belong to one worker and one command and expire on game end. We retain raw input bytes only. The checkpoint encoder, learned embeddings and evaluation cache are unchanged. Hidden targets are recomputed each step and still travel separately at game end. The default remains NRW1. Native, compact and search paths do not use this option.

```powershell
python -B bench/neural/runtime_bench.py --bun .neural/runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe --binary --headless --compare-prefix --games 32 --warmup 8 --parallel 8 --repeat 4
# Run once as written and again with --registration-prefix for each lane.
python -B bench/neural/ppo_bench.py --checkpoint .neural/scale-b/scratch-032768.pt --past .neural/scale-b/scratch-030720.pt --device cpu --games 3 --workers 2 --parallel 3 --batches 64 --runtime bun --deals wire-ppo-a
```

The reversed pairs on Node 26.2.0 and Bun 1.4.4 matched on observations, menus, choices, outcomes and delayed labels across 16 commands, each with 7,278 observations and 5,571 decisions with alternatives including warmup. Reply bytes fell from 43,868,635 to 23,455,945 per command (46.5%). Median warm time for 4,590 steps went from 2.148 to 2.136 seconds for Node and from 3.287 to 2.858 seconds for Bun. CPU load varied during the test. These figures do not establish an end-to-end speedup on the GPU.

On each lane the CPU PPO comparison matched rollout digests, metrics and model plus optimizer hashes in all six host and resident trials. Scratch hashes started with `08e3625e` and `2dea99f8`, imitation with `a2dca2f3` and `fc1a3347`. A separate check with nonzero route weights and 735 live observations found no answer, result or hidden target in any live row. It matched all 20 Corp and 94 Runner delayed milestone labels.

### Continuation to 65,536 games

The last scale-d panel used the same 144 development deals per opponent and seat. Both lanes reused the fixed controls. Transfer pools Medium, Guarded and frozen Past equally. Hard remains separate. The intervals below describe changes in percentage points since 32,768, paired by opening across opponents. They do not account for training variance, repeated looks or model selection.

| Learner and seat | Transfer wins /432 | Change (approximate 95%) | Hard wins /144 | Change (approximate 95%) |
|---|---:|---:|---:|---:|
| Scratch Corp | 193 | +15.0 [9.0, 21.1] | 12 | +2.8 [−3.0, 8.6] |
| Scratch Runner | 148 | +5.6 [1.1, 10.0] | 21 | −3.5 [−10.5, 3.6] |
| Imitation Corp | 306 | +6.5 [0.5, 12.4] | 57 | +1.4 [−8.1, 10.8] |
| Imitation Runner | 249 | +5.8 [0.5, 11.0] | 49 | +13.2 [4.9, 21.4] |

The reference Hard won 366 and 304 transfer games, and 84 and 60 mirror games as Corp and Runner respectively. Imitation Runner lost to Corp points 73 times against Hard, equal to Hard Runner's points losses on those deals. It lost 22 games to damage against 11 for the reference. Scratch Corp scored to win just seven games against Hard. Neither learner merits confirmation. Reproduce with `curve.py .neural/long-d` and `outcomes.py .neural/long-d --at 65536`.

### Is the Runner avoiding ice or failing the encounter?

`breaker_audit.py` compares matched `run_audit.py` folders. In 24 scale-d development deals per opponent, the number of transfer games with a printed icebreaker in the rig at any run commitment rose from 7 to 10 to 22 out of 72 for Scratch. Imitation had 64, 69 and 66. These totals include hosted or inactive programs. At 65,536 the two learners ran on advanced remotes 123 and 185 times, accessed cards on 26 and 65 runs and stole on 13 and 57. Scratch revisited Archives or a remote after a same-turn access there another 154 times with zero steals. Public state might have changed, and repeated runs can have other uses.

Use the same frozen CPU policy in both seats for four matched late-game positions from the varied training pool. Rerun at 49,152 and 65,536 with fresh folders. These synthetic starts do not enter the usual curriculum.

```powershell
foreach ($lane in 'scratch','imitation') {
  python -B bench/neural/breaker_probe.py ".neural/breaker-c-$lane" --checkpoint ".neural/long-d/$lane-065536.pt" --runtime $env:BUN --games 128
}
python -B bench/neural/breaker_audit.py .neural/actions-c-scratch .neural/actions-c-imitation
```

The Runner has three clicks and a matching program in grip. The installed variant charges the install cost and one click. Committed begins after legal passes and the basic run, before the encounter. Open moves the guard into HQ. Every copy remains present, and the hidden remote, deck orders, resources before costs and random streams match. An installation in the setup does not enact triggered abilities. Each row gives first-turn counts at temperature .6 over the same 128 deals.

| Policy | Installed from grip | Stole from guarded remote starting in grip | Stole starting installed | Stole after commitment | Stole when open |
|---|---:|---:|---:|---:|---:|
| Scratch 49,152 | 0 | 0 | 0 | 127 | 128 |
| Scratch 65,536 | 0 | 0 | 0 | 128 | 128 |
| Imitation 49,152 | 34 | 35 | 88 | 128 | 128 |
| Imitation 65,536 | 26 | 23 | 115 | 128 | 128 |

The install column tracks just the designated program. Another program or route can also win. The initial run in Committed is setup and never credited to the learner. The `attacked` and `ready` flags count voluntary basic runs only. A steal requires the matching selected access action. At temperature 1 Scratch still initiated zero attacks on this protected remote with the breaker installed, and completed 127 after commitment. It won 81 installed starts on the first turn by other routes. The small remaining central decks make that easy. These results isolate avoidance on this deal distribution. They do not establish how often a protected run is best in real games.

### Redundant plays from hand

At 49,152, `copy_probe.py` sampled the frozen CPU policies at temperature 1 on 48 paired development openings, both seats and four opponents. For k distinct copies with equivalent observed rows, matching action features except for the source pointer and no incoming messages, subtract log(k) from each logit. Keep every action, value estimate and memory transition. This corrects a possible multiplicity bias without assuming two actual copies are always interchangeable.

```powershell
foreach ($lane in 'scratch','imitation') {
  python -B bench/neural/copy_probe.py ".neural/copy-probe-a-$lane" --checkpoint ".neural/long-d/$lane-049152.pt" --past .neural/study/imit-ppo.pt --runtime $env:BUN --games 48 --parallel 64 --workers 2 --deals copy-probe-a
}
```

| Seat | Affected transfer menus with a play, baseline | Transfer wins /144 before → after | Paired change in points (approximate 95%) | Hard wins /48 before → after |
|---|---:|---:|---:|---:|
| Scratch Corp | 1,866/6,404 | 54 → 57 | +2.1 [−4.2, 8.4] | 3 → 4 |
| Scratch Runner | 1,226/5,239 | 39 → 39 | 0 [−2.8, 2.8] | 8 → 7 |
| Imitation Corp | 1,821/6,337 | 96 → 96 | 0 [−3.9, 3.9] | 19 → 16 |
| Imitation Runner | 2,480/7,448 | 78 → 82 | +2.8 [−3.3, 8.9] | 13 → 14 |

The deal, including its repeated opponents, is the unit of uncertainty. No clear gain in either seat. Keep this adjustment out of the default policy. Do not compare these raw rates to the cooler scale-d panel on other deals.

### Exploring legal moves to recover rare actions

Use the 65,536-game policies independently as both seats, frozen on CPU. At temperature 1 the mean Scratch probability on the first basic action menu of the 128 diagnostic deals for a run on the protected remote with a matching program installed was .00225. With the program in grip, the chance of installing a program with a missing visible match was .000110. Imitation gave these choices .749 and .203. The old temperature 1 play almost never generated positive examples of the two-action sequence for Scratch.

For a separate [self-imitation](https://proceedings.mlr.press/v80/oh18b.html) experiment, sample the entire legal menu uniformly whenever the Runner has a basic run available in the main action phase. Preserve the network's own distribution for all other choices including encounters and the entire Corp game. Play 512 installed and 512 grip starts per learner using the same training openings in each pair. Conserve all cards, move the spare agendas into R&D and put five shuffled non-agendas on top. The game proceeds to an ordinary terminal result. These isolated exercises leave regular PPO unchanged.

Use all winning Runner trajectories and replay their actual recurrent states to get the frozen logits. Fit the four visible route offsets by regularized maximum likelihood on the exploratory main menus where at least one feature applied. The penalty is half the sum of squared offsets. Limit offsets to just under 16. The separate PPO study retains its one-logit bound. This is biased toward the practice distribution and towards random choices that happened to precede wins. No hand-authored action targets, opponent moves, true hidden information, or drill indicators enter the network. Keep the original optimizer and game count, store the exercise budget and fitted head separately inside the derived checkpoint, and never use this as a continuation of the matched baseline.

```powershell
$env:CUDA_VISIBLE_DEVICES = '-1'
foreach ($lane in 'scratch','imitation') {
  $dir = ".neural/exp-a-$lane"
  $parent = ".neural/long-d/$lane-065536.pt"
  python -B bench/neural/route_explore.py $dir --checkpoint $parent --runtime $env:BUN --games 512
  python -B bench/neural/breaker_probe.py "$dir/test" --checkpoint "$dir/calibrated.pt" --runtime $env:BUN --games 128
  foreach ($arm in 'parent','calibrated') {
    $policy = if ($arm -eq 'parent') { $parent } else { "$dir/calibrated.pt" }
    python -B bench/neural/panel.py "$dir/check-$arm" --checkpoint $policy --past .neural/study/imit-ppo.pt --games 48 --runtime $env:BUN --workers 3 --parallel 96 --sample --temperature .6 --binary --selective --headless --deterministic --deals exp-a-dev --control-cache .neural/exp-a-controls
  }
  python -B bench/neural/curve.py "$dir/check-calibrated" --against "$dir/check-parent"
}
```

Scratch produced 122 installed and 26 grip victories with exploration, and imitation 131 and 28. Scratch learned offsets of +5.92 for matching runs and +9.29 for installing a new match. Imitation learned −1.77 and +2.87. Back on the original diagnostic deals, Scratch now stole on 72 of 128 grip and 82 of 128 installed starts, up from zero on both. Imitation moved from 23 to 80 grip steals and fell from 115 to 62 installed steals. Both still stole on all 128 open and all 128 already-committed starts.

On 48 independent development openings, ordinary Runner wins changed as follows. The three non-Hard opponents share deals and form the 144-game transfer column. The paired intervals are approximate and clustered by deal. All 336 controls including Hard against Past were reused after the first panel.

| Runner | Medium | Guarded | Past | Transfer (change in percentage points, 95%) | Hard (change in percentage points, 95%) |
|---|---:|---:|---:|---:|---:|
| Scratch | 12 → 9 | 19 → 24 | 15 → 14 | 46 → 47 (+0.7 [−4.3, 5.6]) | 6 → 7 (+2.1 [−2.0, 6.2]) |
| Imitation | 22 → 24 | 30 → 26 | 32 → 32 | 84 → 82 (−1.4 [−6.9, 4.1]) | 10 → 14 (+8.3 [−1.5, 18.2]) |

The unchanged Corp head retained 51 and 99 transfer wins respectively. The intervention changed behavior in the drills but failed to demonstrate broad improvement. Do not promote these derived policies based on Hard alone. Try exploration on states reached during ordinary play, where threats, hidden ice, affordability and alternative actions vary.

### Which past opponents preserve a useful challenge?

`league_probe.py` freezes the 65,536 policy from long-d and plays each earlier checkpoint from its own lane on the same 64 varied training deals, once per seat, at training temperature. No policy updates, scripted opponents or evaluation deals. Each entry gives wins by the current policy.

```powershell
foreach ($lane in 'scratch','imitation') {
  python -B bench/neural/league_probe.py ".neural/league-exposure-a-$lane" --checkpoint ".neural/long-d/$lane-065536.pt" --runtime $env:BUN --games 64 --past ".neural/long-d/$lane-063488.pt" ".neural/long-d/$lane-049152.pt" ".neural/long-d/$lane-034816.pt"
}
```

| Earlier policy | Scratch Corp | Scratch Runner | Imitation Corp | Imitation Runner |
|---|---:|---:|---:|---:|
| 63,488 | 46 | 21 | 30 | 36 |
| 49,152 | 49 | 20 | 35 | 44 |
| 34,816 | 60 | 33 | 39 | 34 |

The oldest Scratch Corp eased the challenge but also gave Scratch Runner fewer opportunities to install a new matching program (158 legal rows against 315 with the recent opponent). The oldest Scratch Runner rarely challenged the current Corp. Imitation's results varied less between seats. These small samples inform opponent selection only. They do not support replacing the recent opponent with the oldest in both seats.

### Repeating a known R&D access

We compared the two frozen 65,536-game policies on 48 new development deals per opponent and seat. In the intervention only, subtract four logit units from a basic R&D run if Runner already succeeded there this turn, the root is empty and the policy currently remembers a non-agenda in first position. Access results are diagnostics only. The independent audit checks the player's view, including an explicit earlier leave. It cannot identify a physical copy by title or rule out reasons to run other than stealing.

```powershell
$env:OMP_NUM_THREADS='2'
foreach ($lane in 'scratch','imitation') {
  foreach ($amount in 0,4) {
    python -B bench/neural/run_audit.py ".neural/rd-a-$lane-$amount" --checkpoint ".neural/long-d/$lane-065536.pt" --past .neural/study/imit-ppo.pt --games 48 --deals rd-a-dev --device cpu --runtime $env:BUN --workers 3 --parallel 96 --deterministic --binary --selective --headless --rd-penalty $amount
  }
  python -B bench/neural/rd_report.py ".neural/rd-a-$lane-0" ".neural/rd-a-$lane-4"
}
```

| Runner | Targeted repeats | Medium wins | Guarded | Frozen | Transfer delta, pp (paired 95%) | Hard wins | Hard delta, pp (paired 95%) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Scratch | 258 → 7 | 18 → 19 | 23 → 23 | 26 → 26 | +0.7 (−3.9, +5.3) | 10 → 15 | +10.4 (+1.7, +19.2) |
| Imitation | 83 → 0 | 25 → 24 | 34 → 30 | 32 → 32 | −3.5 (−6.4, −0.6) | 16 → 18 | +4.2 (−1.5, +9.9) |

Before adjustment, Scratch made these repeats in 66 of 192 games, accessed the top 257 times, saw the same print 254 times and stole once. Imitation repeated in 36 games, saw the same print on all 80 top accesses and never stole on those runs. Neither went deeper. All 384 paired Corp games were unchanged. Intervals use the standard error over deals after averaging opponents within deal and omit any correction for multiple experiments. Repeated access looks costly, but suppressing it can make the next action worse. Leave the intervention off. Track repeat frequency alongside the quality of alternative runs.

### Delayed outcome prediction on both learners

From the 32,768-game scale-b policies and their own lagged opponents, each fork played 4,096 games per lane on `milestone-a`. Use the 16-worker, 1,024-slot deterministic resident configuration from long-d, 144 fixed development deals per opponent and seat, `imit-ppo.pt` as the frozen rival, and a shared control cache. Compare `--scratch-milestones MODE --imitation-milestones MODE` for none, shared and detached, reusing the initial panels. No other loss or reward changes. Use `fork_curve.py .neural/milestone-a-none .neural/milestone-a-shared` and repeat with `.neural/milestone-a-detached`.

| Learner | Transfer wins /432, none → shared | Paired pp (95%) | Hard wins /144 | Paired pp (95%) |
|---|---:|---:|---:|---:|
| Scratch Corp | 135 → 118 | −3.9 (−9.3, +1.4) | 12 → 8 | −2.8 (−7.9, +2.3) |
| Scratch Runner | 142 → 126 | −3.7 (−8.3, +0.9) | 22 → 19 | −2.1 (−8.6, +4.5) |
| Imitation Corp | 275 → 278 | +0.7 (−4.2, +5.6) | 50 → 50 | 0.0 (−8.0, +8.0) |
| Imitation Runner | 226 → 229 | +0.7 (−4.6, +6.0) | 42 → 42 | 0.0 (−8.9, +8.9) |

All eight detached training rollouts and all 2,304 live evaluation outcomes matched the baseline. Shared training matched both initial rollout hashes and changed later trajectories. In the final Scratch update, access and steal Brier scores were .0988 and .0537 shared, .1190 and .0580 detached. Those updates sample different policy trajectories, so they cannot establish a prediction improvement on common examples. Optimizing these predictions gave no reliable win-rate gain in this short study. Leave the extra head off for the scale continuation.

### Route preferences and ice placement at 49,152 games

Restart each lane from its own `long-d` optimizer. Play 4,096 more training games per lane and condition in blocks of 1,024. Compare three continuations. The first keeps baseline PPO. The second learns bounded adjustments using visible ice and breaker information. The third varies the destinations of ice installed by past Corp opponents during training only. The frozen evaluation rival is Scratch at 32,768, so compare exclusively within this panel. Use the same 144 development deals per seat and opponent, with all controls cached and all candidate games played. Transfer pools Medium, Guarded and the frozen rival equally.

| Candidate | Baseline transfer wins /432 | Route change in pp (95%) | Ice change in pp (95%) | Baseline Hard wins /144 | Route change in pp (95%) | Ice change in pp (95%) |
|---|---:|---:|---:|---:|---:|---:|
| Scratch Corp | 221 | −0.7 (−5.9, +4.5) | −0.7 (−5.1, +3.7) | 16 | +2.8 (−4.2, +9.7) | −2.8 (−8.6, +3.0) |
| Scratch Runner | 161 | +0.9 (−3.2, +5.1) | −0.9 (−5.3, +3.4) | 21 | −2.8 (−8.9, +3.3) | +3.5 (−2.1, +9.1) |
| Imitation Corp | 291 | +3.5 (−1.0, +7.9) | +2.3 (−1.9, +6.5) | 63 | −2.1 (−10.2, +6.0) | −6.2 (−15.1, +2.6) |
| Imitation Runner | 289 | −3.7 (−8.4, +1.0) | −1.9 (−7.0, +3.3) | 43 | −1.4 (−9.1, +6.3) | −7.6 (−15.4, +0.1) |

Intervals are paired by deal and do not measure training-seed variation. Neither approach shows a consistent improvement. In one opponent breakdown the route model lost 14 extra games out of 144 as Imitation Runner against the past policy. Treat that as a warning given the many comparisons. Keep the baseline for both longer runs. These short continuations leave open whether the features help early exploration from random weights.

```powershell
$common = @('--from-run','.neural/long-d','--at',49152,'--total',53248,'--deals','routes-a','--new-rival','--rival','.neural/scale-b/scratch-032768.pt','--imitation','.neural/study/imit-v2.pt','--imitation-lr-scale',2,'--control-cache','.neural/routes-a-controls','--eval-games',144,'--games',1024,'--workers',16,'--parallel',1024,'--runtime',$env:BUN,'--binary','--headless','--persistent','--bucket','--bf16','--deterministic','--cuda-graphs','--ordinary-beliefs','--temperature',.6,'--resident')
python -B bench/neural/scale.py .neural/routes-a-none @common
python -B bench/neural/scale.py .neural/routes-a-routes @common --initial-panels .neural/routes-a-none --scratch-routes --imitation-routes
python -B bench/neural/scale.py .neural/routes-a-ice @common --initial-panels .neural/routes-a-none --scratch-ice 2 --imitation-ice 2
foreach ($fork in 'routes','ice') {
    python -B bench/neural/fork_curve.py .neural/routes-a-none ".neural/routes-a-$fork"
}
```

### Ready worker benchmark on frozen 32,768-game policies

For each lane, run the same 1,024 league jobs on the RTX 4090 using `rollout_bench.py --ready LOG --workers 16 --parallel 1024 --games 1024 --deals sweep-32k-a`, Bun, binary transport, BF16 graphs and the lane's 30,720-game lagged opponent. Repeat with `--registration-prefix`. Each process ran a cold rollout, a warm fixed barrier, live and replayed dispatch at zero and one extra millisecond, then another warm fixed barrier. These are voluntary learner choices per second. Parentheses show games per second. The fixed column uses the two warm measurements pooled by elapsed time.

| Lane and registration | Cold fixed | Warm fixed | Immediate | Up to 1 ms |
|---|---:|---:|---:|---:|
| Scratch every row | 2,839 (19.4) | 3,222 (22.0) | 4,953 (33.5) | 4,556 (30.8) |
| Scratch once | 2,799 (19.1) | 3,352 (22.9) | 5,570 (37.7) | 5,298 (36.0) |
| Imitation every row | 3,427 (21.8) | 4,074 (25.9) | 6,413 (40.5) | 5,417 (34.3) |
| Imitation once | 3,176 (20.2) | 3,702 (23.5) | 5,925 (37.3) | 5,463 (34.9) |

Each of the eight recorded orders replayed exactly, including all learner rows, behavior log probabilities, values, recurrent inputs and results. Fixed trajectories matched with and without the prefix. Live order changes batch shapes and sampled play, even with deterministic kernels. Immediate dispatch gave the largest gains on both lanes. The prefix result varied by lane, with just one live measurement for each setting under ongoing CPU work. These measurements exclude PPO, evaluation and checkpoint I/O. Keep the existing scale study locked while testing end-to-end throughput separately. A CPU training replay from random weights over two eight-game updates produced identical dispatch logs, optimizer tensors, model weights and ancestry.

### Next scale comparison

`long-e` continues each long-d optimizer from 65,536 through 131,072, with the baseline objective, a fresh `scale-e` development suite and 49,152-game frozen imitation rival. Each lane still plays its own contemporary and lagged policies. Compare to the new 65,536-game evaluation on this same panel. Changing the rival makes comparisons to the old transfer totals misleading.

```powershell
python -B bench/neural/scale.py .neural/long-e --from-run .neural/long-d --at 65536 --total 131072 --imitation .neural/study/imit-v2.pt --imitation-lr-scale 2 --new-rival --rival .neural/long-d/imitation-049152.pt --eval-games 144 --games 1024 --workers 16 --parallel 1024 --runtime $env:BUN --binary --headless --persistent --bucket --bf16 --deterministic --cuda-graphs --ordinary-beliefs --temperature .6 --resident --deals scale-e --control-cache .neural/long-e-controls
```

### Changing one Runner decision

`deviation.py` duplicates each varied training deal, with the same frozen Runner and an earlier Corp from that lane. The pair members share a worker, a batch, the deal seed, registered lists and two independent per-seat sampling streams keyed by the original deal index. The driver checks the two sequences of raw observations and sampled moves byte for byte via a rolling hash up to the first intervention. It changes the second game's choice once, using a separate random draw, and plays out both games. No positions or labels enter PPO. This measures one change under the frozen continuation policies. It does not tell us what would happen if the player switched repeatedly.

Use `--scopes install break commit`. **Install** swaps a legal play of a printed icebreaker from grip with a basic run on a protected advanced remote, or vice versa. **Break** swaps Continue during an encounter with a legal break covering a visible end-the-run effect or all live subroutines on that ice. **Commit** replaces another move with a run on such a remote, or replaces an already selected run with a basic economy move. Declining an immediate break can still lead to another opportunity. None of the interventions uses the future result to select a decision.

Fit a fixed-penalty linear model to signed win differences on the first half of the deals, including ties. Evaluate switching only on a positive predicted gain in the second half. The denominator includes unchanged games. Report the switch count, paired wins and losses and percentage-point difference. Below 32 training interventions or 32 test deals only counts are shown. With fewer than 12 discordant test results the implementation omits the bootstrap interval. Split by index before interpretation. Deck families may repeat across halves. All three comparisons are exploratory.

```powershell
foreach ($lane in 'scratch','imitation') {
    python -B bench/neural/deviation.py ".neural/long-d/$lane-065536.pt" ".neural/long-d/$lane-063488.pt" ".neural/paired-$lane-b.json" --runtime $env:BUN --pairs 512 --parallel 128 --workers 4 --deals probe-b
}
```

### Credit across pump decisions

A Runner who installs a breaker can acquire extra paid windows with each subsequent action. At actor λ = .8, ten extra decisions put a factor of .107 on earlier credit from the same subsequent outcome. Test whether that impedes learning the long route from install to steal. Keep training every actual pump and every decision to pass.

Use `train.py ppo --gae .8 --pump-gae` to set the actor carry to one across Runner menus with exactly one Continue and only pump alternatives outside encounters. No action is removed or prescribed. The criterion uses the visible run phase and menu before sampling. It affects earlier decisions, leaving the current choice's own term and every value target intact. The flag has no effect when actor λ is already one. Each update reports the count and RMS advantage on these menus and on all other voluntary Runner choices, including practice.

Fork both lanes from the same 65,536 and 63,488 snapshots. Use a fresh synchronous comparison, 4,096 games per arm per lane, with identical training assignments, deals, learning rates, frozen development opponent and control cache. Set `--scratch-pump-gae --imitation-pump-gae` only for the treatment. Check the initial rollout hashes before comparing with `fork_curve.py`. Compare Runner transfer first, then Hard separately and Corp for regressions. No hard-coded opponent participates in training.

### Development at 81,920 games

The first continuation block used 144 paired deals per seat and opponent. Numbers in parentheses are changes from the same lane's 65,536-game baseline on the new panel. Transfer pools Medium, Guarded and the frozen rival.

| Learner | Seat | Hard wins / 144 | Transfer wins / 432 |
|---|---|---:|---:|
| Scratch | Corp | 18 (−0.7 pp) | 160 (+6.5 pp) |
| Scratch | Runner | 20 (−7.6 pp) | 146 (−0.2 pp) |
| Imitation | Corp | 56 (+4.9 pp) | 292 (+7.9 pp) |
| Imitation | Runner | 44 (+3.5 pp) | 232 (−3.0 pp) |

The paired 95% intervals for Corp transfer were [+1.2, +11.7] and [+2.4, +13.3] points respectively. Both Runner transfer intervals included zero. Scratch Runner declined against Hard [−14.1, −1.2]. These are exploratory repeated comparisons. Keep the confirmation set closed.

### Observation transfer on the full rules engine

`panel.py --manual --compact` evaluates a compact checkpoint with the TypeScript referee on development deals. Keep the frozen opponent on full v2, omit selective breaks and disable search. The profile lives in the checkpoint, protocol and every result. The exact profile determines whether sole Continue observations advance recurrent memory. The experiment changes only the challenger. All control games run independently of that setting. A two-deal CPU check with `manual-compact-3-pass` wrote identical results and reports on a cold and a warm cache. The second run reused all 14 controls and simulated all 16 challenger games.

Use `profile_trial.py` for a frozen comparison across both lineages and five observation settings per lineage. All arms use the same weights, manual windows, registrations and sampled deals. The full policy is followed by compact 2 and compact 3, each with and without skipping a sole Continue. Evaluation copies keep the original policy tensors and lineage with a new observation profile and source digest. They omit optimizer state. Each comparison checks that all four control references, seat assignments and deck lists match. The primary comparisons for the additional ice information are 3 versus 2 with the same Continue handling. The comparison within profile 3 estimates the cost of skipping recurrent updates at forced passes. Report transfer and Hard by seat. Capped challengers count as nonwins.

```powershell
python -B bench/neural/profile_trial.py .neural/profiles-a --runtime $env:BUN --scratch .neural/long-d/scratch-065536.pt --imitation .neural/long-d/imitation-065536.pt --past .neural/long-d/imitation-049152.pt --games 24 --deals profiles-a
```

This measures how the existing weights tolerate a changed representation. Newly trained players may rank differently. To study adaptation, `distill.py`, `timing.py` and `input_probe.py` accept `--live-ice`. With `--forced-passes` on input replay or distillation, keep the teacher on its original decision clock. Never feed a hidden target into either policy. The teacher-free lineage may use only its own earlier policy for self-distillation.

Manual development panels now use the same 6,000-step budget as native play for both seats, opponents and controls. The log records that budget. Keep the earlier 3,000-step limit on ordinary panels. Scorecards reject a capped result whose recorded budget differs from the panel or a cap on any control or confirmation game. The existing 0.5% ceiling on capped development games still applies.

The first 24-deal comparison stopped at the compact 2 Scratch panel. One of 192 live games hit 3,000 steps. A single-worker diagnostic replay on deal 7 with Medium as Corp reached deck exhaustion on turn 29 after 3,601 steps. The Runner used 31 of 32 clicks on turns 21 through 28 to run Archives. Access and ordering prompts consumed 1,503 of the first 3,000 steps. The diagnostic result is separate from the comparison. Rerun the **whole** experiment in a fresh folder with the same `--deals profiles-a` and new shared controls.

### Single Runner switch results

For each of the 65,536 policies, each scope used 512 pairs of varied self-play games. The last 256 pairs were reserved for evaluating whether to switch once. Unchanged games count toward the denominator.

| Lane | Switch type | Test switches | Wins gained | Wins lost | Change in points |
|---|---|---:|---:|---:|---:|
| Scratch | Install | 36 | 4 | 3 | +0.39 |
| Scratch | Break | 33 | 1 | 3 | −0.78 |
| Scratch | Commit | 127 | 2 | 7 | −1.95 |
| Imitation | Install | 40 | 9 | 3 | +2.34 |
| Imitation | Break | 51 | 7 | 10 | −1.17 |
| Imitation | Commit | 117 | 17 | 17 | 0.00 |

The imitation install result is worth revisiting with a longer plan and more deals. Its paired bootstrap interval is [0.00, +5.08] percentage points. Intervals for break and commit were [−4.30, +1.95] and [−4.30, +4.69]. Scratch had too few discordant test pairs for intervals. No rule is being added to the policy.

### Runner action frequency in manual self-play

On the 96 audited `shadow-a` deals per frozen learner at 65,536, the compact 3 policy skipping sole Continue spent 9,706 of 25,880 Scratch Runner inferences on access or ordering during Archives runs (37.5%). Imitation used 1,230 of 33,652 (3.7%). Of 3,632 Scratch basic runs, 1,012 went to Archives. Imitation made 29 of 1,536 there. Scratch immediately repeated that run in the same turn 188 times, Imitation zero. In 108 Scratch repeats the preceding breach had already seen the same face-up Archives, the Runner left every card and the tracked public board, hand, credits, points and tags were unchanged after spending a click. Other effects and private information can still matter. With the same deals on compact 2 the two access fractions were 31.6% and 3.7%. Both sides of each match shared a checkpoint, so these are within-lane behaviors.

The other extreme is frequent decisions outside encounters to pass or pump a breaker. In compact 3 the Imitation Runner had 16,918 of these in 30,743 decisions with alternatives, and chose to pump 54 times. Scratch had 1,792 in 17,836. Preserve all such legal windows. Compare actor credit assignment and the amount of history represented per training sequence.

### Next main action as an additional actor target

Compare `--scratch-main-credit 0 --imitation-main-credit 0` with the same flags set to `.2` using otherwise identical scale forks and `fork_curve.py`. A weight of zero logs the control without changing any advantages. At every voluntary main action by the active seat, mix the original actor advantage with the difference between the frozen value at this seat's next voluntary main action and its value here. When no such choice remains, use the actual terminal result in place of the next value. Compute this once before chunking the history. Keep the critic, all reaction advantages, policy observations and action probabilities unchanged. This isolates the credit reaching the original decision even when it leads to many later prompts. A poorly calibrated future value could make this worse.

For an eight-game CPU check per lane and arm from 65,536, the first sampled trajectories matched within each lane, and all non-main diagnostics stayed identical. There were 436 Corp and 486 Runner main choices in Scratch and 420 and 514 in Imitation. The treatment changed main-action advantages in both seats. This checks the intervention only. Compare development wins against each opponent and the frozen rival before using it for longer training. Do not mix this experiment with the pump intervention or point incentives.

### Fixed-action graph benchmark

`native.py --cuda-graphs --compact-graphs` enables extra batch sizes for thin tails and smaller graph buffers on boards up to 160 rows with at most 32 actions. Bigger positions use legacy graph sizes or a full dynamic calculation. No menu is cut to fit a bucket. Compare the two settings with `native_bench.py` on an archived audit iteration, a fixed release binary and an unchanged checkpoint. It replays every archived action, hashes each actual input and checks it against the TS evidence and outcome. Each model keeps its own recurrent state. Within a shape setting the logits and value hashes must repeat. Between settings it reports changes in greedy choices, total variation at temperature one and maximum value discrepancy, since padding can affect numerical results.

```powershell
$env:TRACE7_POLICY_THREADS = '6'
python -B bench/neural/native_bench.py .neural/check-scratch/0000.json --exe bench/rust/target/release/trace7-sim.exe --runtime bun --checkpoint .neural/long-d/scratch-065536.pt --transfer --repeat 3
```

The clock includes simulation, observation hashing, batching, inference and copying scores back to the CPU. It excludes running the independent TS audit, optimization and sampling. Trial zero includes graph capture. Repeat with `--reverse` to check order effects. The CPU path exercises the same audited workload without graphs. Two passes on `stream-a` produced identical values and policy outputs on 1,887 voluntary choices. No GPU speed estimate follows from this check.

### 98,304 games per lane

The same 144 development deals from `long-e` give the following counts at 98,304. Each seat has 144 games against Hard and 432 against the three other opponents. All 1,008 isolated control outcomes were reused per panel. The changes and paired 95% intervals below compare to 65,536 games on these same openings, in percentage points.

| Policy | Seat | Hard | Change | Other opponents | Change |
| --- | --- | ---: | ---: | ---: | ---: |
| Scratch | Corp | 24 | +3.5 [−4.4, 11.3] | 185 | +12.3 [6.6, 18.0] |
| Scratch | Runner | 24 | −4.9 [−12.7, 2.9] | 176 | +6.7 [1.2, 12.3] |
| Imitation | Corp | 68 | +13.2 [2.9, 23.5] | 257 | −0.2 [−6.1, 5.6] |
| Imitation | Runner | 43 | +2.8 [−6.7, 12.2] | 239 | −1.4 [−6.9, 4.1] |
| Hard | Corp | 85 | fixed | 332 | fixed |
| Hard | Runner | 59 | fixed | 289 | fixed |

Scratch made progress on the three other opponents. Imitation Corp's gain against Hard coincided with losing the broader gain seen at 81,920. Continued training alone still leaves both Runners far behind the paired reference. These are repeated development looks.

### Frozen policy transfer on manual timing

`profile_trial.py` with the 65,536 challengers, the 49,152 Imitation past player, `--games 24 --deals profiles-a` and a 6,000-step cap completed 1,920 live games in `profiles-b`. Keep the opponents fixed, including the past player's full encoder. The table reports wins against the three other opponents out of 72, then against Hard out of 24. Timing is manual throughout. Only the challenger can bypass a sole Continue in the pass columns.

| Challenger | Full | Compact 2 | Compact 3 | Compact 2 pass | Compact 3 pass |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scratch Corp | 25 / 3 | 19 / 4 | 24 / 1 | 23 / 0 | 22 / 0 |
| Scratch Runner | 26 / 5 | 20 / 3 | 19 / 2 | 17 / 3 | 16 / 4 |
| Imitation Corp | 43 / 8 | 25 / 3 | 26 / 4 | 33 / 3 | 25 / 5 |
| Imitation Runner | 38 / 8 | 21 / 2 | 16 / 2 | 21 / 2 | 23 / 3 |

The change from full to compact 3 with pass bypass on non-Hard games was −25.0 points [−37.0, −13.0] for Imitation Corp and −20.8 [−34.3, −7.3] for Imitation Runner. Bypassing passes alone had no clear effect within compact 3. This measures changing inputs under frozen weights. A policy trained with those inputs might respond differently.

### Paired two-click plans

`plans.py CHECKPOINT EARLIER_CORP OUTPUT --runtime bun --deals plans-a --triples 512` plays the first eligible situation three ways. Each experiment uses a Runner sampled at temperature 0.6 and a frozen Corp at 1 from the same lineage. Require two available clicks, an advanced protected remote and a legal icebreaker install. Prefer destinations with a visible matching ice subtype, otherwise choose among servers with entirely unrezzed ice. Draw the destination and breaker independently from the policy choice. Compare unmodified play, a run immediately and installation followed by a run on the next main click. The second action requires a confirmed active install and a still matching visible server. Visually indistinguishable replacements cannot be detected with these inputs. Keep all failed plans and ineligible deals in the overall denominator, and report eligible decisions separately. The driver checks pre-intervention bytes and sampled actions, rejects divergence on unchanged arms and withholds win comparisons on incomplete deals. These interventions never train either network.

### Which acting-seat inputs changed the frozen policy?

`restore.py TRACE --checkpoint POLICY --games 24 --runtime bun` replays a matched archive with its actual choices in the TypeScript referee. The 65,536 weights are frozen. Advance a separate recurrent history per seat and input treatment on every manual prompt. Score only menus with more than one legal choice. Use the same original actions throughout, even if the treatment would play differently. Each reference compared to itself gave exactly zero divergence. These are repeated observations within games.

| Lane and seat | Decisions | Compact 3 | Restore visible rows | Restore text | Restore both | Both, structural rows only |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch Corp | 2,341 | 20.8% | 19.6% | 9.7% | 5.3% | 5.4% |
| Scratch Runner | 3,899 | 28.9% | 25.5% | 12.6% | 4.6% | 4.9% |
| Imitation Corp | 3,454 | 15.4% | 13.1% | 8.5% | 4.7% | 4.4% |
| Imitation Runner | 7,878 | 10.6% | 9.9% | 5.9% | 3.6% | 3.7% |

Each entry is the share of greedy actions differing from the original full policy. Visible rows are its zone 24 subroutines with validated ice and server links. Structural rows omit the effect fields. Text restores the actor's prompt, menu caption hashes and its previous chosen caption. With both groups restored the imitation value mean squared error relative to the reference fell from 0.100 to 0.0018 for Corp and 0.045 to 0.0027 for Runner. Restoring only the rows gave 0.013 for each seat. The large changes despite fixed weights make representation transfer a material concern.

A second check using `input_probe.py --live-ice` fed the same full recurrent state to each comparison. Restoring just the current menu captions reduced disagreements from 19.6% to 12.9% and 27.0% to 16.9% for Scratch Corp and Runner, and from 14.7% to 10.8% and 10.7% to 9.0% for Imitation. This isolates an immediate sensitivity to the caption fields. Actual transfer requires playing through the changed decisions and recurrent states. No hidden label is used in either diagnostic.

### Two-click outcomes at 65,536 games

With earlier Corp checkpoints at 63,488, both 512-deal panels completed all three arms. The intervals resample paired deals. Outcomes count every opening, including the fallback cases.

| Lane | Eligible | Fallback | Normal wins | Run first | Install then run | Install plan minus normal, points |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch | 164 | 1 | 126 | 126 | 141 | +2.93 [0.59, 5.47] |
| Imitation | 175 | 5 | 266 | 268 | 268 | +0.39 [−2.15, 2.93] |

In Scratch the second run needed an override 140 times. The policy chose it on its own 23 times. For Imitation the counts were 76 and 94. In the subset with no rezzed ice the plan went from 19 to 30 Scratch wins in 98 opportunities. With a visible matching subtype it went from 10 to 14 in 66. Treat the subsets as exploratory. Repeat the entire test with `--deals plans-b` on the 98,304 Runner and 96,256 Corp in each lane. The opponent here is recent self-play. Wins against independent opponents and other decks remain the important test of transfer.

### Checkpoint averaging

From 81,920 to 98,304 the Imitation Corp lost 35 net wins against the other policies. Medium went from 92 to 85, Guarded 109 to 90 and Past 91 to 82. The drop was 8.1 percentage points [2.7, 13.5] on the same deals, with nine of twelve Corp families declining. Hard went from 56 to 68, a gain of 8.3 points [−1.4, 18.1]. All 12 additional Hard wins in aggregate came from three Runner families. These families were identified after seeing results. All control outcomes stayed fixed.

To check whether smoothing weights helps, use `average.py RUN OUT.pt --lane scratch --end 98304 --count 8`, then repeat with `--lane imitation`. Take the last eight consecutive 2,048-game checkpoints per lane (83,968 through 98,304). Average learned parameters in double precision and preserve fixed buffers. The artifact records the source experiment and weights, including the teacher-free flag. It carries no optimizer. Use it only for inference. Evaluate against the last single checkpoint with the same frozen evaluator, control cache and 144 development deals. Compare the three other opponents as well as Hard in each seat with `curve.compare_panels`. Do not choose a different window based on the strongest past Hard result.

### Testing the installation and the run separately

At 98,304, the Scratch result did not repeat. There were 188 eligible decisions on 512 new `plans-b` deals. The Runner won 296 games playing normally, 288 attacking immediately, and 292 installing then attacking. The plan changed the win rate by −0.78 points [−3.32, 1.56] relative to normal play. There were 18 gains, 22 losses and no incomplete games. The second action required 125 overrides. The earlier 65,536 gain is insufficient reason to change training.

Use `plans.py --install-only --deals plans-c` with the same 98,304 and 96,256 weights in each lane on 512 fresh triples. This replaces the immediate run with an identical installation followed by normal play. Both installations must match through all intervening choices, including Corp reactions. Report `install_vs_install_only` across **all** deals so a failure to reach a second decision does not select the sample.

`plans_field.py .neural/long-e .neural/long-d/imitation-049152.pt .neural/field-a.json --end 98304 --games 144 --workers 16 --parallel 144 --device cuda` tests the original three continuations against Medium, Guarded, Past and Hard. Each of 144 openings is shared across the field and both lanes. Replay all 3,456 Runner candidate games together in matched triples. There are no non-candidate controls in this study. Report Hard separately and resample the three other opponents together by opening. Retain every step cap and flag excessive or uneven censoring. No intervention data enters training.

### Visible subroutine transfer

`profile_trial.py --subroutines` on the same 24 openings as the earlier frozen encoder trial improved Imitation Runner from 16 to 27 wins in 72 games against the three other opponents, a gain of 15.3 points [6.5, 24.1]. The full encoder won 38. Imitation Corp went from 26 to 32 (full 43). Scratch went from 24 to 21 as Corp and 19 to 20 as Runner. Against Hard the compact 4 results were 3, 2, 4 and 3 wins out of 24 for Scratch Corp, Scratch Runner, Imitation Corp and Imitation Runner. With sole Continue bypass these counts were 2, 3, 6 and 4. Repeat with `--captions` to evaluate further transfer before scaling native play.

### How old should the training opponent be?

The 98,304 Imitation Runner won 254/512 in ordinary play, 260/512 attacking immediately and 257/512 after installing then attacking on `plans-b`. The plan versus normal change was +0.59 points [−1.95, 3.12]. The first eligible menu occurred in 199 games. These results and the Scratch repeat do not establish a consistent improvement.

The league probe suggested that changing the age of the opposing policy changes many games even when total wins look similar. Test whether an archive gives better transfer than always using a very recent opponent. Use a single frozen opponent in each block to keep the batch count and the mix of contemporary and historical play unchanged. Keep the ordinary loss, optimizer state, schedules, full v2 observations, learning rates and evaluation field identical. Use fixed dispatch in both arms. Every opponent snapshot used for training comes from that learner's own history. Only the development panel sees the fixed external rival.

```powershell
$common = @('--from-run','.neural/long-e','--at',131072,'--total',139264,'--imitation','.neural/study/imit-v2.pt','--imitation-lr-scale',2,'--rival','.neural/long-d/imitation-049152.pt','--eval-games',144,'--games',1024,'--workers',16,'--parallel',1024,'--runtime',$env:BUN,'--binary','--headless','--persistent','--bucket','--bf16','--deterministic','--cuda-graphs','--ordinary-beliefs','--temperature',.6,'--resident','--deals','archive-a','--control-cache','.neural/archive-a-controls')
python -B bench/neural/scale.py .neural/archive-a-recent @common
python -B bench/neural/scale.py .neural/archive-a-alternating @common --archive-lag 16384 --initial-panels .neural/archive-a-recent
python -B bench/neural/fork_curve.py .neural/archive-a-recent .neural/archive-a-alternating
```

Both start from 131,072. The control uses 129,024, 131,072, 133,120 and 135,168. The alternate condition uses 129,024, 116,736, 133,120 and 120,832. The comparison requires identical first-block rollouts before the first older opponent, unaltered archived weights and metadata, paired deal assignments, common controls and complete outcomes. Report transfer to each seat against three different opponents, with Hard separate. The preflight on 98,304 validated eight files and both schedules. It did not train any model.

### Profiling PPO

Use `ppo_bench.py --profile-batches 10` with the existing benchmark arguments to trace ten resident updates after three warm-up batches. Profiling is an extra trial outside the timed comparisons. Reject it if weights, optimizer state or learning metrics differ. Report the 15 most expensive operations by self time separately for CPU and device. Operator time can overlap across streams and does not measure wall time or utilization. The eight-game CPU check at 98,304 matched in both host and resident modes with a two-batch trace. Use `--games 128 --parallel 128 --workers 8 --batches 1024` for the two GPU profiles.

### Continuing both lineages to 114,688

These are the same 144 development openings, with the fixed Hard controls scoring 332/432 as Corp and 289/432 as Runner against Medium, Guarded and Past. Each Hard comparison below is head-to-head. Changes and approximate paired 95% intervals in percentage points use the 98,304 checkpoint of the same lane as reference.

| Learner | Seat | Medium | Guarded | Past | Three opponents | Change | Hard | Change |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch | Corp | 69 | 80 | 62 | 211/432 | +6.0 [0.1, 11.9] | 30/144 | +4.2 [−4.0, 12.3] |
| Scratch | Runner | 55 | 60 | 72 | 187/432 | +2.5 [−3.4, 8.5] | 34/144 | +6.9 [−0.7, 14.6] |
| Imitation | Corp | 94 | 100 | 100 | 294/432 | +8.6 [3.3, 13.8] | 62/144 | −4.2 [−13.2, 4.9] |
| Imitation | Runner | 73 | 93 | 85 | 251/432 | +2.8 [−2.5, 8.1] | 61/144 | +12.5 [3.3, 21.7] |

Imitation Corp recovered its earlier transfer loss. Imitation Runner improved against Hard while its change against the other opponents since 65,536 is still only +1.4 points [−4.2, 7.0]. Scratch gained 18.3 points [12.3, 24.3] as Corp and 9.3 [4.2, 14.3] as Runner against the three opponents over that span. Continue both and keep the next development point fixed. These repeated comparisons cannot establish a confirmation result.

### Transferring public captions

On the original 24 development openings with manual timing, compact 5 restored more of the full observation's text features. Each entry shows wins out of 72 against Medium, Guarded and Past followed by wins out of 24 against Hard.

| Encoder | Scratch Corp | Scratch Runner | Imitation Corp | Imitation Runner |
| --- | ---: | ---: | ---: | ---: |
| Compact 5 | 20 / 3 | 22 / 4 | 41 / 8 | 34 / 3 |
| Compact 5 with sole Continue bypass | 26 / 3 | 22 / 4 | 39 / 7 | 34 / 4 |

Compared with compact 4, Imitation improved by 12.5 points [0.2, 24.8] as Corp and 9.7 [−3.6, 23.0] as Runner across the three other opponents. With bypass, Imitation Runner went from 25 to 34 wins, +12.5 [3.9, 21.1]. Each treatment played 192 live games with 168 fixed controls. The sample is small. Use compact 5 for native trials while retaining the full encoder comparison.

### Following an installation

On the 98,304 Runner and 96,256 Corp, all 3,072 games in `plans-c` finished. The contrast in the last column isolates following through with the attack after the same installation. It includes unchanged deals and fallbacks.

| Learner | Eligible | Normal | Install only | Install and attack | Attack after install, points |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scratch | 207/512 | 299 | 291 | 303 | +2.34 [0.00, 4.69] |
| Imitation | 197/512 | 271 | 261 | 266 | +0.98 [−0.98, 2.93] |

The combination changed wins versus **normal** play by +0.78 points [−2.15, 3.91] and −0.98 [−3.71, 1.76]. With only unrezzed ice, installing alone lost 10 net wins in 146 eligible Scratch games and 11 in 138 Imitation games. Following through recovered eight and nine respectively. Simply biasing installation decisions may leave the Runner with less tempo and no payoff. There is no consistent gain over ordinary play yet. Keep the manual overrides diagnostic.

### Preparing the first manual training comparison

The native trial uses the same preselected registration order and deal seeds in each lineage. It compares the same compact profile before and after training so a change in the observation encoder or the number of timing choices cannot count as a learning gain. For the separate observation comparison keep the weights fixed and change the encoder only. See [manual PPO](README.md#manual-ppo-on-mixed-registrations) for both commands.

A two-round CPU integration test at 114,688 used the first and last registration of each round. All eight deals passed the streaming audit. Scratch made 1,483 voluntary choices across 3,112 transitions and Imitation made 2,012 across 3,434. All four paired two-deal development panels completed, including the frozen neural controls. This sample checks the workflow only. The first live-source attempt invalidated its panel when the tensor implementation changed. Repeat from an immutable source copy.

Writing state, board and action words directly to an Int16Array removed intermediate flattened arrays. On six recorded deals per lineage, 6,015 observations matched the previous packing byte for byte across 12,153 transitions. Two alternating Bun audit passes took 5.326 s combined with checked direct packing versus 6.038 s previously, an 11.8% reduction on this sample. Scratch alone improved 7.6% and Imitation 15.9%. This measures the CPU replay stage under concurrent load and excludes the GPU updates.

### Testing a scoring opportunity

At 114,688 on the Imitation branch, replays with the same winner, reason and length for both pilots as the archived GPU panel covered 139 of 144 Medium and 136 of 144 Hard pairs. We found many turns where a Corp with one installed agenda had exactly the remaining clicks to finish it, a legal advance and enough credits. Against Medium, Imitation deferred scoring on 59 of 218 such opportunities and the Hard control on 2 of 324. Against Hard the counts were 65/221 and 4/341. Most delayed agendas eventually scored. These are descriptive observations on a selected subset.

With the same 114,688 checkpoints, use `plans_field.py RUN PAST OUT --scoring --end 114688 --deals finish-a-dev --games 48 --parallel 48 --workers 3 --device cpu`. Play all three games for each of the 48 fresh development openings per lane and opponent. In exactly one decision per eligible game, the first deviation from advancing with two or three clicks left, either play normally, take the first advance, or try to finish advancing and score that agenda. Require a unique installed agenda with visible requirement, ordinary costs, enough credits and no legal Score already in the menu. Never advance a newly installed Vulnerability Audit in this experiment. Subsequent choices use the new legal menu and require the same visible agenda, turn, slot and progress. Keep all games, even when the trigger never fires. The first attempt at reporting the Corp interventions expected a Runner-specific field. After correcting the reader, replayed from the beginning with the same frozen inputs.

| Corp | Opponents | Eligible | Normal wins | First advance | Finish | Finish gains / losses vs normal |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Scratch | Medium, Guarded, Past | 35/144 | 64 | 64 | 64 | 5 / 5 |
| Scratch | Hard | 10/48 | 12 | 12 | 13 | 2 / 1 |
| Imitation | Medium, Guarded, Past | 47/144 | 82 | 82 | 81 | 3 / 4 |
| Imitation | Hard | 17/48 | 17 | 18 | 20 | 4 / 1 |

All 1,152 games finished. Among the 82 eligible games across the three independent opponents, the original choice led to 15 same-turn Score selections. A single advance brought that to 57, and following through reached 82. This large behavioral change produced no broad win gain. Do not add the scoring override or train on its actions.

### Is the obstacle installing or using a tool?

An exploratory CPU replay at 114,688 selected two Shaper families after reviewing the development losses. The 24 openings faced Medium, Guarded and Past. Scratch never installed Conduit on 868 legal menus in 46 games. After overriding only the first installation it used the card voluntarily in 39 of those 46 games. For Dr. Nuka it used the card in 23 of 25 eligible games after the same intervention. All 432 games in six arms finished. Normal play won 25/72. Installing Conduit won 30, also forcing the first use won 30, and forcing two uses won 31. The installation alone lost four net wins against Medium, gained four against Guarded and five against Past. The paired 95% interval over deals was −2.8 to +16.7 percentage points. The CPU baseline matched 66 of 72 archived GPU winners. Use fresh, preselected lists before drawing any general conclusion about delayed rewards.

### Keeping legal Runner options in play

The Conduit replay suggests testing whether neglected kinds of action receive enough learning signal to recover. Inspired by the [log barrier in Agarwal et al., §5](https://jmlr.csail.mit.edu/papers/volume22/19-736/19-736.pdf#page=19), add an optional penalty to PPO. Their analysis does not establish convergence for this recurrent imperfect-information game.

With `--runner-barrier 0.01`, add 0.01 times the cross entropy from equal probability per legal action kind, divided evenly among choices of that kind. Sum over voluntary Runner main decisions on the Runner turn outside a run and divide by all voluntary PPO decisions. This gives a gradient to a neglected legal choice even when its probability underflows. The default is zero. Sampling, rewards, memory, evaluation and Corp losses stay unchanged. Track cross entropy on those menus and probability mass on Play and activated abilities when offered. The shared weights can still cause changes in Corp play.

In the `explore-b` comparison, fork each lineage twice at 131,072 from `long-e`, with the same optimizer state, training schedule and 4,096 further games per arm. Use the same 144 development deals, four opponents, fixed controls and temperature 0.6. Supply the control directory to the treatment with `--initial-panels`. Check both arms with `fork_curve.py CONTROL TREATMENT`, including identical initial trajectories. Judge transfer in each seat first. On an eight-game CPU integration sample per lane at 114,688, both arms produced identical initial rollout hashes. This checks isolation before the first update, with no inference about strength.

### Long-e at 131,072 games

Both branches completed 65,536 additional games without a training cap. For the overall curves run `curve.py .neural/long-e`. Use `breakdown.py .neural/long-e --start 65536 --at 131072` for opponent and ending counts, or `breakdown.py CONTROL FORK --json` for matched treatment effects. Counts include all openings. Changes weight family pairs equally, clustering opponents by opening. The intervals quantify deal uncertainty within one training sequence. They do not cover variation between training seeds or selection among checkpoints.

| Learner | Seat | Medium + Guarded wins / 288 | Paired change in pp [95%] | Past wins / 144 | Hard wins / 144 | Three opponents excluding Hard |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Scratch | Corp | 94 → 166 | +25.0 [17.6, 32.4] | 38 → 67 | 19 → 42 | 53.9% |
| Scratch | Runner | 100 → 139 | +13.5 [7.2, 19.9] | 47 → 75 | 31 → 29 | 49.5% |
| Imitation | Corp | 177 → 186 | +3.1 [−4.1, 10.4] | 81 → 92 | 49 → 53 | 64.4% |
| Imitation | Runner | 166 → 163 | −1.0 [−7.6, 5.5] | 79 → 90 | 39 → 45 | 58.6% |

Scratch Corp gained against Medium and Guarded across all 12 Corp families, with 67 additional wins by scoring and five by flatline. Scratch Runner improved across 11 of 12 Runner families against those two, with no corresponding gain against Hard. For Imitation Runner, the frozen opponent accounts for the entire net gain across the three opponents. Against Hard its 20 flatline losses compare with six for the matched control. Against Medium and Guarded, losses by Corp scoring contribute more to the gap. Use both endpoints when assessing risk. The fixed Hard control scored 332/432 as Corp and 289/432 as Runner on the three other opponents. Neither learner warrants independent confirmation.

All ten panels shared the same 144 development openings and reference weights. The first ran 1,008 controls. The other nine each reused all of them and played all 1,152 challenger games. The experiment used the frozen pre-fix engine for comparability. Yagi–Uda is absent from the development lists. Training pools did include it, so exposure to a rare repeat-swap information leak in these weights cannot be excluded. Future runs from these checkpoints inherit that caveat.

The 32 blocks per lineage logged 6,029.6 s for Scratch and 5,511.6 s for Imitation, including updates. Respectively this is 10.87 and 11.89 games/s, 2,737 and 2,607 neural observations/s including opponents, or 2,049 and 1,950 learner steps/s. The entire two-branch run took 12,615 s including startup and panels. Manual timing changes the number of steps, especially in Archives. Keep the denominator explicit for native comparisons.

### A single installation across fresh registrations

Run `investment.py RUN PAST OUT --games 48 --workers 3 --deals investment-a-development` with the frozen 114,688 checkpoints. At the first eligible Runner main menu, randomly select a design and then one physical hand copy among legal installs of previously absent designs with a printed click cost on an ability. This rule selected from 25 designs, before looking at the sampled move. Play both twins to completion with the same random streams. Change only that install decision and never force an activation. Verify identical inputs and draws up to the intervention and full equality when nothing changed. Count downstream appearances by design, so replacement copies count.

All 768 games finished. Against Medium, Guarded and Past, Scratch used the selected design in 17 games normally and 80 with the intervention. Imitation went from 91 to 107. Yet Scratch wins went from 73 to 69 of 144 (13 gained, 17 lost, paired 95% interval −9.7 to +4.2 pp) and Imitation from 78 to 79 (13 gained, 12 lost, −6.9 to +8.3 pp). Against Hard the counts were 12 → 11 and 18 → 20 of 48. Retain the diagnosis that Scratch can activate many tools once installed. The evidence does not support a blanket reward for installation.

### End-to-end dispatch on the RTX 4090

For `dispatch-a`, repeat the first block of Long-e from each 65,536-game checkpoint with `--deals dispatch-a`, 16 workers, 1,024 parallel games and two updates. The first arm uses fixed barriers. Use `--ready-ms 0` for immediate dispatch, repeat with `--registration-prefix`, and replay the immediate order using `--replay-dispatch` with its JSONL file. The second lineage ran the fixed arm last. The deal and opponent schedules match throughout.

| Dispatch | Scratch seconds | Imitation seconds | Combined games/s | Learner steps/s | All neural steps/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fixed | 181.57 | 178.33 | 11.38 | 2,122 | 2,829 |
| Immediate | 134.66 | 137.55 | 15.05 | 2,779 | 3,713 |
| Immediate with prefix | 147.57 | 142.49 | 14.12 | 2,614 | 3,496 |
| Replay immediate | 144.30 | 141.46 | 14.33 | 2,647 | 3,537 |

Each row includes 4,096 completed games, process launch, updates and saves. No panel is included. Immediate dispatch reduced rollout time across both lanes from 226.7 to 140.4 s, improving end-to-end games/s by 32%. These are single measurements with other CPU work in flight. Prefix compression did not improve the combined measurement.

Recorded dispatch files, both forward digests per lane, optimizer state and all learned tensors matched on replay. Live worker order still affects batch shapes, actions and game lengths. Use immediate dispatch and save its order for independent scaling. Retain fixed batches for matched forks, evaluation and controls.

### Separating skipped prompts from missing information

On the frozen 114,688-game policies, `profiles-e` compared the full encoder and compact 5 with identical manual priority. Run `profile_trial.py --captions` for the automatic Continue comparison. For the additional arm, use `profile_trial.transfer` and `evaluate_candidate` with `v5` on the identical source, parameters, deals and controls. Both extra 144-deal panels hit all 1,008 reference games and finished every new game.

| Lane | Seat | Full / 432 | Compact 5 / 432 | Compact 5 with bypass / 432 | Hard wins out of 144 in the same order |
| --- | --- | ---: | ---: | ---: | --- |
| Scratch | Corp | 214 | 200 | 196 | 27, 26, 34 |
| Scratch | Runner | 193 | 166 | 168 | 41, 36, 31 |
| Imitation | Corp | 279 | 263 | 249 | 49, 35, 42 |
| Imitation | Runner | 263 | 178 | 193 | 57, 35, 32 |

The first three count wins against Medium, Guarded and Past. With all timing prompts, Imitation Runner lost 19.68 pp [−25.12, −14.23] on those opponents compared with full. Compared with bypass it lost 3.47 pp [−9.22, +2.28]. All eight intervals between the two compact variants on these endpoints include zero. Bypass reduced neural steps across both panels including Past from 1,143,307 to 675,204 (41%). Keep it for training and look at the input differences.

### Replay sensitivity from compact 5

Use `restore.py TRACE --checkpoint FULL --games 24 --captions` and repeat with `--forced-passes`. Start from the 98,304 policies and first 24 self-play games on the first 108-game registration shard (`shadow-full/0`). The old Scratch archive did not replay to completion, so regenerate the entire shard with the later audited binary. All 108 games then passed without replacement. Each row below uses an independent recurrent history for each variant, fixed played moves, and a full v2 reference that sees all passes. Only voluntary choices enter the agreement score.

| Runner | Voluntary | Compact top move changed | Restore server fields | Restore all three | KL before → after all three |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scratch | 5,090 | 4.62% | 3.16% | 2.71% | .0434 → .0249 |
| Scratch with bypass | 5,090 | 8.31% | 6.68% | 6.31% | .0957 → .0568 |
| Imitation | 6,135 | 7.92% | 5.09% | 3.02% | .2482 → .0734 |
| Imitation with bypass | 6,135 | 9.49% | 7.03% | 4.86% | .2887 → .1084 |

`run_history` restores turn success, per-server history and root age together from the full encoder. Compact 6 implements a smaller set of Runner-only public observations, omitting stopped-run flags and using consecutive projected handles. Test that implementation separately in real games. The Corp signal is different. On 2,293 Scratch and 3,951 Imitation voluntary choices, restoring full text from compact 5 with bypass reduces disagreement from 12.43% to 9.73% and 7.11% to 5.52%. Agreement measures transfer sensitivity. Win rates determine which changes to retain.

### Public run history on 72 development deals

Profiles-f compares the 131,072 full weights through compact 5 and 6. Both use manual windows, omit sole Continue decisions, sample at 0.6 and play both seats against the same opponents on the same deals. Runner wins against Medium, Guarded and Past rose from 86 to 111 of 216 for Imitation, +11.57 percentage points (paired 95% interval +3.8 to +19.3). The changes by opponent were +7, +11 and +7. Hard went from 19 to 13 of 72 (−20.4 to +3.8 pp). Scratch fell from 86 to 80 of 216 (−9.9 to +4.4 pp), and from 17 to 13 against Hard (−17.1 to +6.0 pp). All 576 Corp outcomes including step counts were identical. Check survival against damage before scaling up this change. The two lineages respond differently.

### Eight rounds of audited manual self-play

Native-b used the native-a training and development seeds with new starting weights at 131,072. Both lanes trained on all 3,456 scheduled pairs, including every design each round. Compact 5 with sole Continue bypass, both current seats, 384 slots, six Rust threads, twelve Bun referees, fresh optimizers and the [native trial settings](README.md) were fixed before play. Hold the opponent policies and 1,008 isolated controls fixed across four panels. Each panel adds 1,152 live games. The transfer column pools Medium, Guarded and a frozen 49,152 Imitation opponent. Intervals are paired differences in percentage points on these 144 development deals per seat, without a correction for multiple comparisons.

| Lineage | Seat | Transfer wins /432 | Change, 95% interval | Hard wins /144 | Change, 95% interval |
| --- | --- | ---: | ---: | ---: | ---: |
| Scratch | Corp | 232 → 235 | +0.7 [−5.4, +6.8] | 32 → 31 | −0.7 [−9.0, +7.6] |
| Scratch | Runner | 149 → 162 | +3.0 [−2.1, +8.1] | 26 → 29 | +2.1 [−4.5, +8.6] |
| Imitation | Corp | 256 → 263 | +1.6 [−3.4, +6.7] | 48 → 50 | +1.4 [−7.7, +10.4] |
| Imitation | Runner | 164 → 188 | +5.6 [+0.4, +10.7] | 28 → 34 | +4.2 [−4.7, +13.0] |

Imitation Runner gained 13 against Guarded, 11 against Past and none against Medium. Its final transfer record is still 116 wins behind the fixed Hard Runner on those deals. A paired test within each lane measures short-term adaptation to compact observations and manual timing. It cannot isolate the contribution of the runtime or a particular training component. Long-e and profiles-f use different deal panels.

| Lineage | Expanded steps | Voluntary decisions | Wall s | Games/s | Decisions/s | Reruns | Of which disputed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch | 3,131,964 | 1,286,699 | 521.44 | 6.63 | 2,468 | 54 | 17 |
| Imitation | 2,733,844 | 1,373,351 | 526.64 | 6.56 | 2,608 | 68 | 20 |

The frozen E40 binary took 166.1 and 169.7 seconds respectively in provisional rollout with overlapping audit. Reruns added 76.9 and 93.3 seconds. Remaining referee wait was 11.6 and 11.8 seconds. Every replacement started from the original deal with clean memory and passed a fresh full audit before training. Other local CPU work overlapped. Timing includes saving and excludes evaluation.

Replaying the final accepted choices on E45 matched all 37 disputed games (40,671 steps) and 37 of 85 explicitly unsupported games (36,389 steps). The remaining 48 stopped explicitly, including nested installs and forced encounters. These are regression cases selected for earlier failures. The only valid estimate of the new fallback rate requires a fresh run.

### Corp prompt transfer

In 24 archived games per lane, the four prompt families reduced disagreements with full v2 on 2,293 Scratch voluntary Corp choices from 285 to 255. For Imitation they reduced disagreements on 3,951 choices from 281 to 246. Two games accounted for much of the latter change. In profiles-g, a separate 48-deal comparison at 131,072 with `--corp-text`, all 384 corresponding Runner outcomes including step counts stayed identical.

| Corp | Medium, Guarded and Past /144 | Change in pp [95%] | Hard /48 | Change in pp [95%] |
| --- | ---: | ---: | ---: | ---: |
| Scratch | 76 → 71 | −3.5 [−8.7, +1.8] | 11 → 13 | +4.2 [−5.9, +14.2] |
| Imitation | 99 → 95 | −2.8 [−5.4, −0.1] | 12 → 15 | +6.3 [−2.8, +15.3] |

Both lineages gained a few games against Hard while losing more against the broader development field. Leave compact 7 experimental. A higher match rate on a few frozen trajectories is a weak selection criterion.

### Packing the final policy layers

Pack-a repeated the third 432-game batch from native-b with fixed registration, archived starting weights and optimizer. Each comparison includes staging and two PPO epochs. After a cold pass, run the three paths in reverse then forward order and take the median. Wall times exclude rollout, audit and the fixed evaluation probe. Local CPU work overlapped. The copied GRU issued a cuDNN weight layout warning in this run. The timing harness now flattens the copied GRU buffers once before the clock starts.

| Learner | Voluntary choices | Full s | Skip unused beliefs s | Pack legal moves s | Peak MiB in the same order |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scratch | 160,562 | 28.11 | 28.59 | 29.42 | 6,995 / 6,804 / 5,670 |
| Imitation | 173,685 | 25.24 | 24.90 | 25.55 | 4,339 / 4,085 / 3,822 |

Skipping unused belief computations kept all recorded metrics, weights and optimizer hashes identical. Keep that simplification for native PPO without belief targets. Packing reduced peak allocations but changed the final parameter tensors by up to .000240 and .000483 respectively. The largest absolute probability or value changes on the FP32 probe were .00415 and .00907. Two repeats give little precision on small timing differences. Leave packing opt-in.

### Replay coverage and the next comparisons

E48 recovered all accepted native-b trajectories on replay, including the original reruns. See the [expanded coverage and limitations](../rust/README.md#replaying-every-accepted-game). One CPU replay took 67.30 s including transferring and hashing all compact policy rows while other experiments were running. There is no model inference, learning or concurrent TypeScript referee in that measurement. Use the native-b timings above for the actual training cost.

Distill-b starts at the same 131,072 checkpoints and reserves a random game from each consecutive block of six in round zero of native-b. This keeps both Standard and varied lists in both partitions. Fit 360 games per branch for two epochs at 0.00003 and score teacher agreement on 72. Then compare direct transfer, self-distillation and full play on 144 openings with prefix `distill-b-development`. No attempt to optimize the model on this development panel is part of fitting.

For the longer continuation, long-f starts at 131,072 games. The [revised allocation](#next-training-allocation) gives Scratch the first 65,536 additional games in blocks interleaved with shorter Imitation rate experiments. Use the long-e mixture and the same 49,152 frozen evaluation policy, with 16 workers, 1,024 slots, resident PPO and `--ready-ms 0`. Use `--deals scale-f` for a new development panel and replay the initial checkpoints on it. Worker order can change training numerics. Measure growth relative to the replayed starting weights. Keep confirmation openings separate.

### Do the two seats interfere?

The shared model can move in different directions on Corp and Runner examples. Before considering [gradient projection](https://arxiv.org/abs/2001.06782), check how often the gradients point in opposing directions on unseen games. Grad-a used the first 96 deals in the seed-17 permutation of native-b round zero for each lane. Replay against the archived TypeScript evidence before reconstructing behavior in FP32 with the initial compact weights. Split the deals into even and odd positions in the permutation. Each seat retains its own observation history. Scratch contributed 33,059 voluntary choices across the 96 deals and Imitation 34,613.

Each entry is a cosine on shared parameters before clipping or AdamW. Within-seat values compare the two halves for Corp, then Runner. The two cross-seat values compare Corp on one half to Runner on the other, then reverse the assignments. These are directional diagnostics on a single rollout, without uncertainty estimates.

| Branch | Loss | Within Corp | Within Runner | Cross 1 | Cross 2 |
| --- | --- | ---: | ---: | ---: | ---: |
| Scratch | Policy | .242 | .543 | .039 | −.028 |
| Scratch | Value | .574 | .539 | .562 | .407 |
| Scratch | Combined | .537 | .601 | .281 | .291 |
| Imitation | Policy | .288 | .328 | −.002 | −.025 |
| Imitation | Value | .069 | .263 | −.036 | −.319 |
| Imitation | Combined | .523 | .332 | −.055 | −.159 |

Cross-seat policy directions were near orthogonal in both lanes. The value directions were aligned on Scratch. On Imitation the negative cross-seat value cosines deserve another sample, though even the within-Corp value cosine was small. Keep both policies shared for now. Test value loss transfer on independent games before considering separate critics. A cosine alone cannot establish how changing one objective would affect actual win rates.

### Carrying credit through pump menus

Pump-a started at 65,536 games per branch. For each of the two arms, train on another 4,096 games per branch, then compare on the same 144 openings at 69,632. Change the actor trace only across eligible pump decisions. Aggregate over Medium, Guarded and Past first. These are paired 95% intervals over openings for the change in percentage points. The Corp uses unchanged mechanics but shares parameters with the affected Runner.

| Branch | Seat | Baseline → carry /432 | Change in pp [95%] | Hard /144 |
| --- | --- | ---: | ---: | ---: |
| Scratch | Corp | 144 → 137 | −1.6 [−6.6, +3.4] | 20 → 23 |
| Scratch | Runner | 121 → 110 | −2.5 [−7.1, +2.1] | 28 → 26 |
| Imitation | Corp | 267 → 276 | +2.1 [−3.0, +7.2] | 55 → 53 |
| Imitation | Runner | 248 → 249 | +0.2 [−5.2, +5.6] | 46 → 44 |

Scratch Runner lost twelve net wins against Past. Against Guarded and Medium together it gained one, as did Imitation Runner. Keep the ordinary actor trace. Reproduce with `fork_curve.py .neural/pump-a-base .neural/pump-a-carry`.

### Scheduling inference across archived queues

The side investigation used provisional game lengths to estimate how often the GPU sees short batches. For performance checks after rule corrections, place all 3,456 **accepted** games of each lane into equal contiguous queues. At 384 slots the following dispatch counts follow from the accepted choices, before any measurements of wall time. These are the calls needed to obtain all 3,050,634 policy rows including non-Continue singletons.

| Games per queue | Scratch calls | Imitation calls | Mean rows per call across lanes |
| ---: | ---: | ---: | ---: |
| 432 | 11,162 | 12,667 | 128.0 |
| 864 | 7,916 | 8,899 | 181.4 |
| 1,728 | 6,287 | 6,170 | 244.9 |
| 3,456 | 5,582 | 5,050 | 286.9 |

At depth 432, raising the slot cap to 432 saves only 127 calls across both lanes. More slots than queued games give no additional capacity. Reducing the number of launches need not save time when padding, memory bandwidth or the simulator are the limiting factor. Test the scheduler first with frozen weights. Joining distinct PPO rounds into a single on-policy rollout would change how many times the actor updates.

### Separating installation age and public run history

History-split-a replayed frozen 131,072-game policies on 144 fresh development openings with the TypeScript rules engine on CPU. The four columns below keep weights fixed. They provide the original compact 5 observations, only the observed age of each root, only this turn's per-server visits and run results, and both additions (compact 6). Each arm faced Medium, Guarded, the frozen 49,152 Imitation and Hard. The fixed Hard Runner control won 286/432 against the first three and 56/144 against Hard Corp. All 5,184 games finished.

| Runner and opponents | Original | Age | Runs | Both | Both minus original, pp [paired 95%] |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scratch vs first three /432 | 161 | 157 | 149 | 165 | +0.9 [−4.1, +6.0] |
| Scratch vs Hard /144 | 31 | 26 | 30 | 30 | −0.7 [−8.8, +7.4] |
| Imitation vs first three /432 | 176 | 183 | 188 | 211 | +8.1 [+2.7, +13.5] |
| Imitation vs Hard /144 | 32 | 35 | 41 | 42 | +6.9 [−1.2, +15.1] |

Imitation gained six against Medium, 26 against Guarded and three against Past. Its losses on points fell from 225 to 188 while flatlines rose from 31 to 33. Against Hard the direction reversed from the earlier 72-opening trial. The interaction between age and run fields was +3.7 pp [−2.1, +9.5] on the first three. These exploratory intervals leave room for substantial opponent effects. Reproduce with `history_split.py summary .neural/history-split-a`.

Native-c will use the combined history for both lineages, fresh training prefix `native-c` and development prefix `native-c-development`. Keep eight separate 432-game updates, 384 slots, the two original rates, two PPO epochs and a fresh independent rules audit on every game. Repeat the first two updates in each lane with dense observation transfer as a packing control. Compare playing strength to the original weights with that same observation profile. A comparison across native-b and native-c would mix registration seeds, simulator changes and history features.

### Queue depth and transfer costs on the 4090

Queue-a used the first 864 accepted native-b games per lineage. Scratch replayed 361,094 policy rows. Each replay used six Rust threads in total. The main table uses one warm repetition after a first pass. All replays matched the archived referee evidence. Scores and values matched bit for bit across both input layouts, repeat orders and simulator group counts for a fixed width and queue depth. Changing the refill schedule to depth 864 changed 121 top moves on Scratch and 126 on Imitation. The archived actions stayed fixed.

| Frozen policy | Depth | Groups | Median rows | Simulator rows/s | Dense rows/s | Packed rows/s | Packed voluntary/s | Packed games/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch | 432 | 1 | 93 | 67,325 | 18,404 | 20,640 | 18,043 | 49.4 |
| Scratch | 432 | 2 | 93 | 95,065 | 19,979 | 22,738 | 19,877 | 54.4 |
| Scratch | 864 | 1 | 217 | 65,186 | 16,911 | 21,067 | 18,417 | 50.4 |
| Imitation | 432 | 1 | 22 | 49,327 | 18,800 | 19,723 | 17,209 | 45.2 |
| Imitation | 432 | 2 | 22 | 86,330 | 18,641 | 21,043 | 18,360 | 48.2 |
| Imitation | 864 | 1 | 19 | 73,553 | 19,955 | 22,418 | 19,560 | 51.3 |

At 432 games per queue with 384 slots, the packed layout reduced uploads from 8.23 to 4.12 GB for Scratch and 7.62 to 3.81 GB for Imitation. The two groups alternated independent simulations. Relative to packed with one group, the time spent receiving frames fell from 4.86 to 3.49 seconds for Scratch and 5.22 to 4.01 seconds for Imitation. Joining queues increased padding and changed scores. Preserve the update cadence in the learner.

The separate warm staged benchmark reported 35.6k and 41.6k rows/s at depths 432 and 864 for Scratch. It reported 41.3k and 42.5k for Imitation. It reused 48 complete frames eight times with zero incoming memories. Its original uniform sample averaged 135 rows in the first configuration against 158 in replay. The next benchmark samples systematically across frame widths. Dense timings here also precede a correction to how quickly the benchmark drops completed histories. Do not use these numbers for a memory comparison.

Half-second whole-device samples in the two-group packed intervals averaged 59% kernel activity, 34% memory activity and 204 W on Scratch and 54%, 24% and 186 W on Imitation. Those intervals had 31 and 35 samples respectively. Other CPU work overlapped and host CPU utilization ranged from 37% to 83% across warm intervals. These counters do not measure delivered FLOPs or bytes per second. Frozen replay excludes sampling, recording, fresh verification, recovery and learning. Compare live training separately.

### Graph shapes on archived games

Shapes-a used the same 96 archived manual games within each branch, an E30 release, the 65,536-game weights and six Rust threads. The median of three warm replays per setting gave Scratch 5,649 → 6,849 voluntary choices/s (19.5 → 23.6 games/s) and Imitation 13,489 → 14,965 (28.3 → 31.3 games/s). Scratch tried the original CUDA graph buckets first, Imitation the smaller ones first. Fixed actions, archived observations and final results agreed. Scores repeated within each setting. Changing padding changed 77/27,843 top actions on Scratch and 41/45,836 on Imitation. Mean total variation was .00132 and .00072. Do not pool strength estimates across the two settings.

### Overlapping observation hashing with the GPU

For packed training, `--defer-hashes --compare-packed 2` adds a separate measurement of moving SHA256 and PPO row copies into the interval between launching a forward pass and reading back its results. Keep a single immutable packet pending and finalize every observation before hashing its decision. This is opt-in. The initial CPU smoke used two updates of two games per branch with compact 6. Both arms matched on accepted observations, action sequences, outcomes, behavior, credit and saved optimizer state. A CPU smoke cannot measure CUDA overlap.

### Paired action ranking

Twin-a asks whether the existing network can tell **when** an action helps. Earlier fixed interventions changed winners in both directions. The wider idea of [using rollouts to learn action preferences](https://link.springer.com/article/10.1007/s10994-008-5069-3) motivates this study. Each trial here samples a single pair of legal actions. A noisy outcome difference is a regression target. It cannot establish that either action is optimal in that position.

For each 131,072-game lineage, schedule 1,024 fresh training deals. Vary one move per pair on a prespecified turn from 2 through 6. Balance each consecutive block of four across both seats and the same lineage's 129,024 and 114,688 checkpoints. Shuffle those assignments within each block. Use the same schedule across lineages. The [collection commands](README.md#can-one-move-change-the-result) save the two terminal results plus legal features from before the intervention. There are no scripted opponents.

On each seat separately, split identity pairs by stable hash into four groups and cross them with opponent snapshot. Predict each example using the other snapshot and the other groups only. Fit a nonnegative multiplier for the original logit gap on the training split, then fit the residual from the difference between the hidden vectors going into the last policy layer. Use no intercept and apply a ridge penalty of eight times the mean squared norm of those feature differences over distinct draws. The sign reverses when the two actions exchange places. Count a changed winner as +1 or −1 from the candidate's perspective and all other pairs as zero.

Screen for lower squared error than the calibrated policy, more correct rankings of winner-changing moves overall and no net losses in either opponent split. Report each seat independently. Cross-fitting reuses training examples between folds. Reserve any strength claim for separate whole-game comparisons with unfamiliar opponents and decks.

### Next training allocation

Between 65,536 and 131,072 games, Scratch gained 111 wins over 576 games against Medium and Guarded across both seats. Imitation gained six and still led by 44 wins at the endpoint. Its training took 5,511.6 of the 11,541.2 logged seconds. Against Hard, the combined changes were +21 and +10 of 288. The reserved Past opponent accounted for 22 of Imitation's 28 additional transfer wins. That pattern motivates [allocating about four fifths of new training time to Scratch](README.md#allocation-by-training-time) while testing whether small updates limit Imitation.

Use 144 fresh development openings per repeat for the rate comparison. At game 131,072 the three starting rates are 5.33e−6, 1.60e−5 and 3.20e−5. All are below Scratch's 4.00e−5. Require the same initial rollout before the treatment and exact agreement on the evaluation field. A promising rate must gain on the control and on the initial checkpoint across both seats and both deal streams, pooling the three opponents other than Hard. Check the individual opponents for concentrated gains, and inspect stability and per-hour changes. If neither higher rate has reproducible gains, keep routine Imitation scaling paused. This screen neither selects on Hard nor consumes confirmation deals.

### Paired action results at 131,072

Twin-a completed 1,024 scheduled pairs per branch, 512 in each seat. All 4,096 games finished. “Flips” counts all pairs where trying a different move changed the eventual winner. The gains and losses compare the fitted ranking with choosing the higher logit of the two legal moves. The final column compares the same fitted choice with leaving the first move as sampled. All rates include missed turns and duplicates.

| Model and seat | Reached | Different moves | Flips | Squared error, calibrated → fit | Fit gains / losses | Fit vs higher logit | Fit vs sampled |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch Corp | 491 | 354 | 133 | .26843 → .27224 | 17 / 27 | −1.95 pp | −1.56 pp |
| Scratch Runner | 506 | 364 | 105 | .20409 → .20599 | 11 / 13 | −0.39 pp | −0.78 pp |
| Imitation Corp | 497 | 305 | 90 | .17584 → .17691 | 31 / 24 | +1.37 pp | +1.17 pp |
| Imitation Runner | 501 | 307 | 89 | .17386 → .17742 | 28 / 27 | +0.20 pp | −0.59 pp |

No seat passed the screen. The closest was Imitation Corp, up three and four net wins in the two opponent splits but with higher prediction error. Keep the existing policy. These data are compatible with meaningful effects of individual decisions. They give little reason to scale this particular linear correction using one pair of terminal samples per position.

### Longer credit and weight averaging

Main-a changed just the target for main decisions. It blended in .2 of the longer trace from one main action to the next main decision or terminal. Each arm used 4,096 games from the 65,536 anchor in each lineage. Matched evaluations at 69,632 used the same 144 openings against four opponents. Avg-a compared the ordinary 98,304 checkpoint with the mean of eight checkpoints ending there, on the original Long-e development deals. Each row compares the same openings and opponents within that study. The intervals in the transfer column are paired 95% intervals in percentage points.

| Study | Lineage and seat | Transfer wins /432 | Change [95%] | Hard wins /144 |
| --- | --- | ---: | ---: | ---: |
| Main-a | Scratch Corp | 143 → 150 | +1.6 [−3.7, +6.9] | 19 → 17 |
| Main-a | Scratch Runner | 143 → 147 | +0.9 [−3.9, +5.7] | 22 → 32 |
| Main-a | Imitation Corp | 271 → 265 | −1.4 [−6.5, +3.7] | 54 → 53 |
| Main-a | Imitation Runner | 242 → 239 | −0.7 [−5.3, +3.9] | 42 → 53 |
| Avg-a | Scratch Corp | 185 → 171 | −3.2 [−8.2, +1.7] | 24 → 27 |
| Avg-a | Scratch Runner | 176 → 155 | −4.9 [−9.9, +0.2] | 24 → 26 |
| Avg-a | Imitation Corp | 257 → 257 | 0.0 [−5.0, +5.0] | 68 → 54 |
| Avg-a | Imitation Runner | 239 → 241 | +0.5 [−4.6, +5.5] | 43 → 50 |

In Main-a the Runner improved specifically against Hard, with intervals of −0.4 to +14.3 pp and −0.3 to +15.6 pp respectively. Against the other three opponents together the Runner gained four games in Scratch and lost three in Imitation. Keep the baseline credit assignment and individual checkpoints. The available comparisons do not support choosing either change for wider transfer.

### Attacking a protected server

Field-a compares the 98,304 Runner with a forced attack and with installing before attacking when possible. All 3,456 candidate games finished on the same 144 deals against four opponents. On Medium, Guarded and Past, Scratch won 176, 177 and 180 of 432, respectively. Imitation won 240, 246 and 250. Relative to the baseline, installation plus attack moved the transfer rate by +0.93 pp [−1.16, +3.01] for Scratch and +2.31 pp [−1.16, +5.79] for Imitation. Against Hard the corresponding triples were 24, 26 and 25 for Scratch and 44, 44 and 45 for Imitation, each out of 144. There is too little evidence to put this controller into the player.

### Registration diversity before play

Across six varied passes, 738 of 745 distinct constructed Corp decks and 577 of 580 Runner decks were at most three copies away from a preset. The last three passes added opponents but no distinct lists. Of 312 Corp and 251 Runner non-identity designs, 129 and 104 respectively occurred in three or fewer different lists. No two of those rare cards appeared together on the same side.

The exchange-a generator keeps total copies of each design per seat and round. In six passes it produced 1,579 distinct Corp and 1,562 Runner lists. Every previously rare design gained at least one rare partner. The number of distinct co-listed rare pairs rose from zero to 357 and 331. These are properties of registrations alone. A changed list may draw or use the same cards in play. The strength test compares Scratch on the original schedule and exchanged schedule after the same eight updates. Hard stays separate from the primary transfer measurement.

### Fresh manual rollouts and transfer cost

Native-c2 used the original native-c registrations and training choices up to the first unsupported failure, then restarted from both 131,072-game checkpoints with E58. Both runs used compact 6 observations, individual full-timing choices, and sole Continue bypass. Eight on-policy updates per lineage each covered all 432 registrations. Every result required a fresh independent TypeScript audit. A disagreement discarded the entire game and both seat histories. Repair used the original registration and deal with unchanged weights and went through the referee again. A fresh rollout can choose differently from a failed prefix.

| Lane | Games | Replays including disputes | Disputes | Voluntary decisions | Wall seconds | Decisions/s | Games/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch | 3,456 | 24 | 3 | 1,296,018 | 401.64 | 3,227 | 8.60 |
| Imitation | 3,456 | 34 | 6 | 1,421,753 | 408.15 | 3,483 | 8.47 |

The wall clock includes launching each packed trainer, collecting and auditing its data, PPO and saving weights. It excludes repeating the dense control and evaluating strength. Combined throughput was 3,356 voluntary decisions/s and 8.54 games/s. The 5,714,271 rule steps include mandatory passes. Of 809.79 wall seconds, 250.42 went to primary simulation and inference, 79.59 to recovery and 11.10 to residual audit wait. These figures include concurrent CPU work on this PC.

For each branch the first two iterations were repeated from the same weights with the alternative staging path, reversing arm order across branches. All four pairs agreed on sampled transcripts, rewards, behavior, credit targets and saved updates. Rollout time dropped from 87.33 to 81.31 seconds, PPO from 101.54 to 101.13, total iteration time from 199.56 to 193.43. Keep packed transfer. These are four matched updates on a shared host.

### Selecting shapes for a training graph trial

`ppo_shapes.py` replays every accepted native-b trajectory and reconstructs the original per-seat PPO blocks. The seed, shuffle and per-epoch live and allocated counts must all agree with the archived logs. Use the first iteration to nominate 16 common shapes and measure coverage on the next seven, leaving all partial batches dynamic. Extra entries compare the proposed allocation against existing minibatch padding, counting misses at their original size.

| Board and menu multiples | Scratch coverage | Board / menu extra | Imitation coverage | Board / menu extra |
| --- | ---: | ---: | ---: | ---: |
| Exact | 17.4% | 0 / 0 | 17.3% | 0 / 0 |
| 4 and 4 | 55.5% | 0.7 / 0.2% | 56.8% | 0.8 / 0.4% |
| 8 and 4 | 72.6% | 2.1 / 0.5% | 79.4% | 2.6 / 0.7% |
| 16 and 8 | 91.0% | 6.0 / 0.7% | 93.6% | 6.4 / 1.6% |

This estimates reuse, without a measured speedup. Padding changes kernel dimensions and can change floating-point updates. Compare the padded eager path against the original path separately from graph replay. Include capture time, memory use and optimizer stability.

A separate CPU staging probe with synthetic behavior, real menus and archived action indices compared four alternating warm trials on 32 games per branch. Median row hashing and staging fell from 151 to 116 ms on native-c2 Scratch and 118 to 89 ms on native-b Imitation. Checksums, layouts and tensor bytes agreed. Device upload and PPO were excluded. The likely end-to-end saving is small, so the alternate constructor remains benchmark-only.

### Full timing after eight native-c2 updates

The two independent 131,072-game checkpoints each played 3,456 additional games with the run-history representation. The TypeScript development suite used 144 fresh matched deals per seat and opponent. All 4,608 live games finished without stalls or exclusions. The first panel generated 1,008 controls and each later panel reused all of them. Hard won 76/144 as Corp and 68/144 as Runner against itself.

| Lane and seat | Medium | Guarded | Frozen | Combined change in points (paired 95%) | Hard | Hard change in points (paired 95%) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch Corp | 67 → 73 | 87 → 93 | 64 → 78 | +6.0 [0.4, 11.6] | 31 → 30 | −0.7 [−8.3, 6.9] |
| Scratch Runner | 54 → 57 | 58 → 58 | 67 → 74 | +2.3 [−2.8, 7.5] | 26 → 30 | +2.8 [−3.6, 9.2] |
| Imitation Corp | 81 → 79 | 101 → 105 | 77 → 83 | +1.9 [−2.3, 6.0] | 43 → 53 | +6.9 [−2.2, 16.1] |
| Imitation Runner | 63 → 61 | 84 → 76 | 72 → 81 | −0.2 [−4.9, 4.4] | 44 → 30 | −9.7 [−18.0, −1.5] |

The combined column pools Medium, Guarded and the frozen network. Hard is separate. Fourteen of Scratch Corp's 26 extra wins came from the frozen rival. Imitation Runner lost ten wins across Medium and Guarded while gaining nine against the frozen rival. These intervals measure deal variation within one training run and omit variation across starts and multiple comparisons. Keep exploring Scratch and diagnose the Runner transfer loss. No candidate qualifies for confirmation.

### Where to measure PPO cost

Two integrated 864-game traces on the 4090 replayed the expected scores and dispatch but contained CPU events only. Treat the GPU timeline as missing. The separate PPO profiler on 128 games per lane did record device activity for ten batches of 1,024 rows. The largest reported device operator was `aten::_index_put_impl_` in both lanes. Kernel rows can overlap operator rows in that report, so don't add their times. Test catalogue reads separately from card-to-card links and use unprofiled cloned updates for wall time.

A CPU check using 12 freshly audited Scratch games and two PPO epochs exercised two padded shapes on four of ten minibatches. Reversing the eager arms reproduced each arm's hashes. Across arms, the largest parameter difference was 2.74e−7 and the largest fixed-probe difference was 4.77e−7. Even in FP32, rounded padding changes the optimizer trajectory. Keep it outside locked training while comparing graph replay with a padded reference.

### Preserving strength during compact transfer

Distill-b fit a compact 5 student to its own lineage’s 131,072-game full policy over two epochs on 360 audited games, holding out another 72 for validation. The six subsequent CPU evaluations shared 144 independent development openings per opponent and seat. All used manual timing. Direct transfer and student play bypassed sole Continue menus. Each panel played 1,152 live games without stalls or exclusions. The first generated 1,008 controls and the next five reused every one. Hard won 87/144 as Corp and 57/144 as Runner in self-matches.

| Lane and seat | Full → direct → student vs Medium, Guarded and Past /432 | Student vs direct in points, paired 95% | Full → direct → student vs Hard /144 |
| --- | ---: | ---: | ---: |
| Scratch Corp | 237 → 237 → 233 | −0.9 [−6.9, 5.1] | 33 → 39 → 40 |
| Scratch Runner | 185 → 159 → 170 | +2.5 [−2.7, 7.8] | 33 → 27 → 33 |
| Imitation Corp | 298 → 262 → 290 | +6.5 [0.8, 12.1] | 55 → 46 → 51 |
| Imitation Runner | 242 → 165 → 224 | +13.7 [8.4, 18.9] | 51 → 23 → 35 |

The Imitation Runner gained 23, 25 and 11 games against Medium, Guarded and Past respectively. Against Hard it still trailed the full policy by 11.1 points [−21.2, −1.1]. Keep self-distillation as an Imitation transfer candidate. Scratch’s intervals include no improvement. This pilot estimates transfer within one set of openings, with no adjustment for multiple comparisons. It does not test subsequent PPO or equivalence to the full policy.

### Testing pressure to score earlier

On native-c2 after training, Scratch Runner lost 224 games on points and 19 to damage in 432 games against Medium, Guarded and Past. Imitation Runner lost 185 on points and 29 to damage. Hard Runner lost 140 and 11 on those same openings. Excess losses on points account for 84 of the 92 missing Scratch wins and 45 of the 63 missing Imitation wins. This identifies how the games ended. Many different decisions could have caused those losses.

Score-pace-a tests one possible training intervention. Pair the same 131,072 Runner with the same-lineage 129,024 Corp at temperatures 1 and 0.6. Use 432 varied training openings per lineage. The primary diagnostic is the paired difference in Corp points through turn 8. Check the first positive score through turn 8, points wins and flatlines separately. A stronger points threat would justify testing that opponent mix in training. Keep the Runner at temperature 1 and all evaluation opponents out of this diagnostic.

### Compact frame staging on CPU

Using E68, each first native-c2 workload replayed all 432 accepted games. The two sets of 48 sampled frames matched the existing Python packer byte for byte, including padding and history addresses. The table gives median milliseconds per 48 frames over 21 alternating repetitions. The second timing includes widening on the CPU.

| Workload | Sampled rows | Padded MB (of total) | Assembly Python → Rust | With tensor conversion Python → Rust |
| --- | ---: | ---: | ---: | ---: |
| Scratch | 5,099 | 23.73 (59.33) | 10.48 → 7.42 | 22.65 → 19.25 |
| Imitation | 5,045 | 20.36 (54.06) | 14.48 → 10.45 | 29.93 → 29.01 |

Host assembly improved 1.41× and 1.39×. The GPU path already widens on device. Timings exclude Python frame parsing, constructing the baseline seat list, allocation growth, hashing, recording, transfers and inference. Other local work was active. This isolated test weights the sizes by the sampled frames and cannot establish a gain in games per second. Keep the new library out of training pending an integrated comparison.

### Does the extra Runner history survive self-distillation?

Use native-c2 round zero for both compact 5 and compact 6. This fixes the source trajectories, gives both students the same full-policy targets and keeps the prior compact 5 training run separate. The original trajectories came from the direct compact 6 copy of the corresponding 131,072-game policy. Treat use by compact 5 as offline learning on another representation’s trajectories. Fit each lineage separately using 360 games, reserving 72 spread across the deck schedule. The 144 openings for evaluation use a separate development seed.

The primary comparison within each lineage is compact 6 versus compact 5 student wins as Runner across Medium, Guarded and Past. Check the same contrast for direct copies and separately report Hard. Compare both students with their full ancestor to measure remaining transfer loss. The run history changes Runner inputs only. Both seats share the trained parameters, so the student’s Corp play can still change. A direct-copy Corp difference is also possible because the evaluator batches games together.

### Earlier scoring against the same Runner

Score-pace-a finished every scheduled pair at temperatures 1 and 0.6 for the lagged Corp in each lineage. The 131,072 Runner stayed at temperature 1. The first Corp action difference occurred in 431 of 432 Scratch pairs and 424 Imitation pairs. Retain identical games in all denominators.

| Frozen 129,024 Corp | Mean points at turn 8 | Paired change (95%) | Corp wins /432 | Points wins /432 | Flatlines /432 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scratch | 0.493 → 0.644 | +0.150 [0.035, 0.266] | 194 → 224 | 152 → 172 | 41 → 52 |
| Imitation | 1.632 → 1.683 | +0.051 [−0.096, 0.198] | 221 → 243 | 167 → 170 | 54 → 73 |

Scratch Runner’s mean points at turn eight also fell by 0.287 [−0.512, −0.062]. The two effects make the stronger Scratch Corp a useful opponent to try. Nineteen of Imitation’s 22 extra wins were flatlines and its early scoring effect is uncertain. These results measure the opponent, with no training on either side.

Pace-a tests Scratch alone with two matched 4,096-game forks. Only the frozen Corp temperature changes. Compare the endpoint Runner against Medium, Guarded and the reserved network over the same 144 development deals, then report each separately. Keep Hard and the learner’s Corp performance separate and check losses on points and from damage. Do not select by Hard. Continue the Imitation rate comparison independently.

### Archive-a results at 139,264 games

Both branches completed the planned forks of 8,192 games each. Each arm used the same 144 fresh development deals per seat and opponent. The table gives wins from the common initial policy, recent opponents only, then alternating recent and older opponents. Transfer combines Medium, Guarded and the reserved network. Intervals on the last column cluster by opening.

| Learner | Medium /144 | Guarded /144 | Reserved /144 | Hard /144 | Transfer /432 | Alternating minus recent, pp (95%) |
| --- | --- | --- | --- | --- | --- | --- |
| Scratch Corp | 74 → 81 → 80 | 80 → 74 → 76 | 75 → 89 → 76 | 46 → 48 → 45 | 229 → 244 → 232 | −2.8 [−8.4, +2.8] |
| Scratch Runner | 57 → 56 → 58 | 74 → 78 → 80 | 91 → 79 → 82 | 39 → 38 → 43 | 222 → 213 → 220 | +1.6 [−3.8, +7.0] |
| Imitation Corp | 85 → 90 → 91 | 88 → 87 → 89 | 84 → 93 → 93 | 65 → 61 → 56 | 257 → 270 → 273 | +0.7 [−3.8, +5.2] |
| Imitation Runner | 68 → 67 → 65 | 86 → 94 → 96 | 80 → 79 → 90 | 50 → 54 → 47 | 234 → 240 → 251 | +2.5 [−2.1, +7.1] |

Logged training seconds were 678 → 663 for Scratch and 606 → 579 for Imitation. Mean final behavior KL per block was 0.00354 → 0.00330 and 0.000731 → 0.000727 respectively. All four paired Hard intervals also cover zero. The entire Imitation Runner advantage came from the reserved network. The Scratch Runner change is small relative to deal variation and the Corp estimate moved the other way. Retain recent opponents for the next scaling run.

### Wire decoding and integrated staging

The direct signed header reader passed the E72 replay on 15,552 accepted games including 194 recovered games, with 13,052,421 rule transitions and 6,952,259 policy observations. Replaying accepted choices cannot detect unseen rules errors. Keep the live TypeScript verifier.

An in-memory replay of 128 Audit-d Scratch games used 60,336 observations across batches of up to 128, totaling 411,529,318 bytes. Five interleaved warm repetitions gave median receive times of 370.30 → 295.45 ms with immediate hashing and 149.86 → 95.22 ms with deferred hashing. Deferred receive plus send and hashing took 377.95 → 325.74 ms. The same reply bytes, game summaries, transcripts and per-game audit digests were required. This excludes the simulator process, pipe transport and GPU.

In a separate cold CPU integration check, both layouts reproduced scores and dispatch for 3,024 evaluated rows including 2,706 voluntary choices across eight games. Python and Rust elapsed times were 8.33 and 8.35 s respectively. Use [warm integrated measurements](README.md#integrated-rust-packing-and-hardware-counters) to judge real throughput.

### Longer critic targets without changing the actor trace

With value lambda .95 the direct weight of the outcome after 80 later voluntary moves is .95^80 ≈ .0165. Terminal-a blends 15% of the result into the completed critic target, raising that direct weight to .164. The actor still uses .8 and the ordinary terminal-only objective. Forced prompts do not advance the clock. Neither future duration nor hidden cards appear in policy inputs. Both losses share network parameters, so policy learning may still change immediately.

Use the [paired control](README.md#terminal-outcome-in-the-critic) from Scratch at 131,072 games for 4,096 new games per arm. Keep Imitation compute for the separate rate study. The primary contrast is Runner wins against Medium and Guarded, paired by 144 shared openings. Inspect Corp for harm and report Past and Hard separately. Compare pre-action Brier error and signed forecast bias within 0–19, 20–79 and 80+ remaining voluntary decisions. Average within each game first. Later rollouts can reach different positions, so changes in these diagnostics alone cannot establish improved play.

A paired CPU smoke on eight complete games reproduced the schedule, actions, rollout and actor advantage hashes, all pre-update diagnostics and 1,586 voluntary choices in each arm. The two value losses differed as expected. The smoke tests implementation only.

### Graph-a and Catalogue-a

Each comparison used an audited 128-game subset of the first Native-c2 rollout per learner, 1,024 rows per full minibatch, one training epoch, the same shuffle and one warm repeat. Graph-a timed updates after staging. Three graph shapes covered 25 of 54 Scratch batches and 29 of 60 Imitation batches. Warm times were 3.560 → 3.496 seconds and 3.674 → 3.479 respectively before capture cost. Replays were bit-exact against padded updates. Padding changed both original updates. Including capture removed the time advantage. All three GPU correctness checks passed.

Catalogue-a includes resident staging. Dense, embedding and index-select seconds were 3.964, 2.811, 4.022 on Scratch and 4.529, 3.205, 4.570 on Imitation. Index-select preserved exact results. Embedding was about 1.41× faster in both but changed both states. Maximum absolute differences on the 32-start combined probability and value probe were .000713 and .01675. Do not substitute embedding in locked runs. [Catalogue-b](README.md#numerical-drift-after-a-faster-training-update) repeats both methods and measures downstream effects on 32 separate, disjoint registrations per lane.

### Phase-a on the 4090

Replay 864 accepted Native-b games per lane with two independent cohorts of 432, each with 384 slots and three Rust threads. Compare one warm pass per mode in the same process. Scores, histories as reflected in later outputs, accepted observations and dispatch matched. Native, model and CPU loads can vary across repetitions.

| Learner | Blocking rows/s | Pipelined rows/s | Blocking choices/s | Pipelined choices/s | Games/s with pipeline |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scratch | 20,065 | 28,073 | 17,541 | 24,541 | 67.2 |
| Imitation | 20,426 | 29,407 | 17,822 | 25,658 | 67.3 |

Separate blocking-only trials reached 22,592 and 19,401 rows/s. These are fixed-action rates. Live sampling, retaining PPO inputs, the independent live referee, retries, training and saving are still required.

The eight-frame middle traces with blocking readback showed kernels or copies in 53.2% and 44.7% of the host windows. With pipelining these were 58.6% and 50.0%. Corresponding middle samples staged on GPU with zero incoming history showed 91–93%. Idle time coinciding with receive fell from 19.0 to 11.2 ms and from 20.4 to 13.9 ms. The early integrated traces had no usable CUDA events. Do not interpret them as idle. The draining pipelined samples showed only 17.3% and 38.0% activity, with large variation even between staged repeats. These samples measure gaps between observed operations. They do not give achieved compute or memory bandwidth.

The unprofiled staged CUDA-event rates on the pipelined workload fell from 56,056 and 54,402 rows/s at width 384 to 8,311 and 17,481 near width 24–26. Prioritize deeper independent refill queues, overlapping readback in real sampled play, and measuring whole-update time before scaling the GPU.

### Live pipeline preflight

The [two-cohort trial](README.md#two-live-simulators-per-update) passed both matched CPU updates on each lineage. Each update used the first and last registrations of a distinct rotation, both seats and full manual windows with automatic sole Continue. The referee, transcripts, behavior and training data, model and optimizer all agreed. The associated two-opening development panels completed. The comparison covers eight matched games split across the two learners. A delayed-buffer unit test also checked a five-frame cohort against a two-frame cohort, including every sampled move, probability vector and pre-action memory. Do not interpret timings from these tiny CPU trials as GPU results.

### Exchanging playsets in Scratch training

Exchange-a reused the Native-c2 Scratch checkpoint, driver, frozen simulator, seeds and eight 432-game updates. Exchange whole playsets between training lists, preserving aggregate design counts and deck legality. Both players see the resulting registrations. The same TypeScript development panels measured transfer from the original and varied training fields.

| Scratch after 3,456 games | Medium | Guarded | Frozen rival | Combined /432 | Hard /144 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Corp original | 73 | 93 | 78 | 244 | 30 |
| Corp exchanged | 64 | 94 | 66 | 224 | 27 |
| Runner original | 57 | 58 | 74 | 189 | 30 |
| Runner exchanged | 56 | 63 | 71 | 190 | 40 |

Across the three transfer opponents, the paired changes in percentage points were −4.63 [−10.2, 1.0] as Corp and +0.23 [−5.1, 5.6] as Runner. The separate Runner Hard gain of 10 wins had an interval spanning −0.2 to +14.1 points. Keep the original field for scaling. The varied lists remain useful for differential testing.

The original run took 401.64 seconds for 3,078,707 steps and 3,227 voluntary decisions/s. Exchange took 444.70 seconds for 3,121,589 steps and 2,968 voluntary decisions/s. Concurrent CPU load differed. The original needed 24 retries including three disputes. Exchange needed 36 including nine disputes. The TypeScript referee checked all games, with complete replacement trajectories for every retry.

### Which way does the mechanics objective push?

On Native-c2 update zero, take 24 matched training deals per learner at split seed 17. Replay the accepted compact-6-pass choices against TypeScript and reconstruct seat histories in CPU FP32. The two halves each contain 12 whole games. These diagnostics use gradients before clipping and AdamW. They differ from the original BF16 optimization.

| Learner / seat | Actor norm | Value norm | Mechanics norm | Actor vs joint mechanics cosine | Cross-half cosines |
| --- | ---: | ---: | ---: | ---: | --- |
| Scratch Corp | .02104 | .09248 | .00698 | −.005 | .000, −.016 |
| Scratch Runner | .03331 | .10296 | .04780 | −.501 | −.471, −.195 |
| Imitation Corp | .02088 | .09725 | .02309 | .007 | −.080, .081 |
| Imitation Runner | .04784 | .12202 | .01880 | .228 | .152, .210 |

The first three columns use the selected seat only. Cosines compare the seat's policy gradient with the sum of both seats' next-observation gradients. The cross-half columns compare one half's actor to the other half's mechanics update and then reverse them. Scratch Runner opposed this auxiliary in both comparisons. The value gradient is large in both lineages. Alignment on a small fixed sample gives a reason to test removal. It cannot tell us which policy will win.

In an earlier 72-game Runner sample per lane at 114,688 games against Medium, Guarded and the frozen rival, Scratch got an access on 191 of 371 committed runs with installed ice but none rezzed. Imitation did so on 281 of 369. Programs were already present in 191 and 329 of those runs respectively. Open servers were closer at 1,028/1,065 and 569/585. The agents chose different servers and run frequencies. Test whether letting each move query the registrations and public board independently helps. Keep the checkpoint, deals, PPO and opponent panel matched to the same control as the loss experiment. Compare both seats against the three transfer opponents, with Hard reported separately.

The two-round CPU smoke test started all three Scratch arms with the same 886 voluntary decisions, accepted actions, observations and behavioral training inputs. Round two yielded 937, 635 and 905 decisions respectively. All three development panels completed with the same controls. These four-game arms validate the comparison only. The planned 4090 trial uses 3,456 games per arm and 144 fresh development deals.

### PPO submission checks

Six Native-c2 Scratch games regenerated on CPU supplied one verified rollout. Ordinary minibatch submission, preloaded IDs and deferred gradient-norm reads agreed on every batch metric, tensor, optimizer moment and FP32 probe in both passes. A separate test injected a nonfinite advantage into a copy and rejected it without changing the source model or optimizer.

Compare 128 games per learner on CUDA using the [submission benchmark](README.md#queueing-ppo-work). Include setup and rotate trial order. Native-c2's 16 iterations spent 409.57 of 800.39 seconds in PPO epochs. The entire credit interval, including sequence conversion and digests, took 27.44 seconds. Resident staging used 21.40 seconds. Even halving both of those last two costs would improve overall throughput only about 3.1% on that workload.

### Does an upgoing return reach the end of a run?

```sh
python -B bench/neural/upgoing.py .neural/native-c2/scratch .neural/native-c2/imitation --runtime BUN --games 48 --seed 17
```

The [AlphaStar methods, p. 15](https://storage.googleapis.com/deepmind-media/research/alphastar/AlphaStar_unformatted.pdf#page=15) describe an upgoing return. On each seat's own sequence of voluntary choices, continue through the next action when its one-step value estimate is at least the previous forecast for that action. Otherwise bootstrap immediately before it. Here the one-step estimate uses the following voluntary value or the terminal result. Use the seat's frozen CPU FP32 forecasts and actual TS-verified choices. This is an offline calculation without importance ratios or any policy update.

On 48 training deals per lineage, look for a main action playing a program followed by a basic run on the same or next turn with an increased count of that design visible in the rig. Count distances in voluntary decisions. The second endpoint is the first later main choice outside that run or terminal. Several plays can precede one run. The diagnostic neither proves that the program was used nor includes runs from card abilities. For a distance d, the ordinary actor's return assigns .8^(d−1) weight to values at or beyond that distance. The upgoing target either reaches that endpoint or stops earlier.

| Runner | Pairs | Median distance to run / later main | Ordinary mean weight to run / later main | Upgoing reach to run / later main |
| --- | ---: | ---: | ---: | ---: |
| Scratch | 64 | 9 / 22 | .356 / .113 | 12 / 0 |
| Imitation | 78 | 5 / 17.5 | .388 / .150 | 11 / 1 |

For Runner main choices at least five voluntary steps from the next main choice or terminal, upgoing reached it in 1/774 and 2/779 examples. Ordinary mean weights were .158 and .153. This variant is a poor candidate for extending credit across long runs. It might still improve short tactical decisions. No wins were measured and the ordinary training rule is unchanged.

### Explore-b results at 135,168

All four forks completed 4,096 games without a truncation. The [Runner action-kind comparison](#keeping-legal-runner-options-in-play) passed the matched inputs, initial rollout and panel checks in `fork_curve.py`. Changes below compare the fork with its own same-budget control in percentage points, with paired 95% intervals clustered by deal. Transfer combines Medium, Guarded and the reserved Past network. Counts in the next three columns split those wins.

| Learner seat | Transfer /432 | Change | Medium /144 | Guarded /144 | Past /144 | Hard /144 | Hard change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch Corp | 239 → 252 | +3.0 [−2.6, +8.6] | 82 → 83 | 77 → 83 | 80 → 86 | 32 → 46 | +9.7 [+0.6, +18.8] |
| Scratch Runner | 207 → 213 | +1.4 [−3.4, +6.2] | 66 → 56 | 71 → 74 | 70 → 83 | 42 → 23 | −13.2 [−21.0, −5.4] |
| Imitation Corp | 266 → 275 | +2.1 [−3.0, +7.2] | 89 → 86 | 88 → 99 | 89 → 90 | 57 → 56 | −0.7 [−8.3, +6.9] |
| Imitation Runner | 250 → 261 | +2.5 [−2.6, +7.7] | 73 → 70 | 94 → 96 | 83 → 95 | 55 → 49 | −4.2 [−13.8, +5.5] |

Final logged entropy increased from .818 to .904 for Scratch and .427 to .554 for Imitation. The latter's peak behavior KL rose from .000736 to .004366. Training took 367 → 364 and 322 → 365 seconds. The Runner gain disappeared when restricting the comparison to Medium and Guarded (−7 and −1 wins out of 288). Hard moved in opposite directions by seat for Scratch. These are exploratory intervals across multiple outcomes on one training seed. Leave the barrier off for scaling and evaluate Imitation update size independently.

### One recovery batch after streaming verification

In 14 of 16 Native-b iterations both explicit stops and complete disagreements required replay. A smaller mixed count in subsequent experiments limits the upside. The [joint recovery option](README.md#replaying-retired-and-disputed-games-together) exchanges the overlap between streaming audit and early repairs for fewer sequential rollouts of very small batches.

In a CPU FP32 smoke test, take the first eight Scratch deals of Audit-e round zero with the same frozen policy and seed. After the primary rollout, withhold deals 0 and 2 from the verifier and discard both seat histories for each. Simulate digest disagreements for deals 3 and 7. Verify all reconstructed games independently. Compare separate pairs of two against a single batch of four, then repeat in reverse order. This deliberately high failure rate exercises the code. No weights were updated.

Both modes matched the eight verified transcripts and all 2,926 voluntary actions on both repetitions. Each mode reproduced its own behavior hash. Between modes the largest absolute differences were 1.91e−6 for log probability, 2.98e−7 for value, 1.01e−6 for recurrent history, 1.19e−7 for returns and 2.98e−7 for advantage. All five differences were zero on retained games. Recovery alone took 8.33 → 5.40 seconds and 7.83 → 5.50 seconds. The remaining audit cost 1.42–1.69 seconds. Unrelated CPU activity varied considerably. Keep this optional pending live, matched throughput tests. Whole-game replays with a different batch shape can lead to different training trajectories.

### Long-f first allocation interval

The first 16,384 additional Scratch games all finished, including 2,937,615 learner steps in 1,165.64 logged training seconds (14.06 games/s and 2,520 learner steps/s). The replayed 131,072 parent and its 147,456 successor share the same 144 development openings per seat and opponent in `scale-f`. Transfer pools the first three opponents. Changes in percentage points include paired 95% intervals by opening.

| Seat | Medium | Guarded | Past | Transfer /432 | Change | Hard /144 | Hard change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp | 87 → 88 | 85 → 96 | 73 → 84 | 245 → 268 | +5.3 [−0.3, +10.9] | 49 → 50 | +0.7 [−9.1, +10.4] |
| Runner | 58 → 55 | 61 → 72 | 83 → 81 | 202 → 208 | +1.4 [−4.5, +7.3] | 30 → 33 | +2.1 [−6.0, +10.2] |

Hard's matched control won 339 and 284 transfer games, and 88 and 56 games against itself. The gain against Guarded was 11 wins in each seat. Little changed against Medium or Hard. Keep the current allocation and the Imitation rate trials. This interval is too uncertain to show broad improvement.

### Imitation learning rate, first repeat

Three independent 4,096-game continuations from the same Imitation 131,072 model and optimizer. The check in `lr_study.repeat` confirmed identical first-rollout hashes (`849d7507…`), parent, controls and deck assignments. The values below label the current rate 1×, corresponding to the trainer's Imitation scale 2. The two higher rates use scales 6 and 12. All 144 development deals per rival use both seats. Transfer combines Medium, Guarded and the reserved frozen network. Report Hard separately.

| Rate | Training seconds | Final KL in each 2,048-game block | Transfer Corp /432 | Runner /432 | Hard Corp /144 | Runner /144 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Parent | — | — | 263 | 271 | 65 | 38 |
| 1× | 308.09 | .00068, .00066 | 276 | 255 | 57 | 52 |
| 3× | 320.70 | .00203, .00198 | 271 | 265 | 58 | 53 |
| 6× | 360.06 | .00487, .00385 | 278 | 253 | 48 | 52 |

The optimizer moved the policy more at higher rates. Transfer gains against 1× at 3× were −1.2 points for Corp (paired 95% interval −6.4 to +4.1) and +2.3 for Runner (−2.6 to +7.2). At 6× the changes were +0.5 and −0.5 points respectively. All four Hard intervals against 1× also include zero. The time differences include competing CPU work. Keep the second training repeat and the Scratch allocation unchanged. No confirmation decisions used.

### Long-f second Scratch interval

At 163,840 games the same 144 development openings per seat and rival give the following paired results. The change column measures the last 16,384 games. Hard games were kept separate from training and the three-opponent transfer measure.

| Seat | Medium | Guarded | Past | Transfer /432 | Change in points [95%] | Hard /144 | Hard change [95%] |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp | 88 → 85 | 96 → 90 | 84 → 73 | 268 → 248 | −4.6 [−10.3, +1.1] | 50 → 43 | −4.9 [−14.2, +4.5] |
| Runner | 55 → 63 | 72 → 81 | 81 → 90 | 208 → 234 | +6.0 [+0.6, +11.4] | 33 → 28 | −3.5 [−11.1, +4.1] |

Compared with 131,072, transfer changed +0.7 points [−5.6, +7.0] as Corp and +7.4 [+2.1, +12.7] as Runner. Guarded accounts for 20 of the 32 additional Runner wins over the two intervals. Neither seat demonstrated improvement against Hard. These are repeated exploratory comparisons on reused openings. Continue the locked allocation and assess generalization separately.

The second interval logged 2,807,704 learner steps and 2,393,380 voluntary choices over 1,593.11 training seconds (10.28 games/s and 1,762 learner steps/s). Compared with the first interval the actor's input packing and memory work rose from 196 to 459 seconds, inference from 241 to 347 seconds and rollout read time from 23 to 31 seconds. The same trainer and number of games ran under different CPU load, including Rust compilation and verification. Exclude these concurrent blocks from controlled hardware comparisons.

### Imitation rate, second repeat and allocation

The six-way check in `lr_study.py` verified the same parent optimizer, fixed model and opponent hashes, identical opening rollout within each repeat, and distinct training prefixes across repeats. First-rollout digest B starts with `90df0181`. As in A, 1×, 3× and 6× correspond to trainer settings 2, 6 and 12. Each fork continued independently from 131,072 through 135,168 games. All evaluations are development only.

| Rate | Training seconds | Final KL in each 2,048-game block | Transfer Corp /432 | Runner /432 | Hard Corp /144 | Runner /144 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Parent B | — | — | 286 | 247 | 55 | 41 |
| 1× | 356.08 | .00066, .00068 | 282 | 245 | 56 | 38 |
| 3× | 305.13 | .00185, .00191 | 293 | 258 | 61 | 41 |
| 6× | 341.26 | .00431, .00359 | 283 | 232 | 57 | 37 |

At 3× the gains over 1× on B were +2.5 points for Corp [−1.7, +6.8] and +3.0 for Runner [−1.6, +7.6]. Hard changed +3.5 [−5.5, +12.4] and +2.1 [−7.3, +11.4]. At this rate, transfer wins added over the parent per training hour were +90 and −67 in A, +83 and +130 in B. These rates extrapolate small, noisy changes over about five minutes of training. The measured time includes variable host contention.

The most interesting secondary comparison is Runner against Medium and Guarded alone. At 3× versus 1×, A gained 15/288 (+5.2 points [−1.0, +11.4]) and B gained 14/288 (+4.9 [−1.0, +10.7]). Against the original parent those same changes were −4/288 and +10/288. Neither rate improved on both the starting policy and the control in both seats on both repeats. Keep the six local forks and the 131,072 Imitation benchmark. Pause routine Imitation growth, continue the locked Scratch schedule and reserve 3× as the rate to revisit in a targeted experiment. No inference about a permanent plateau follows from these short runs. The evaluation rival remains isolated.

### Long-f third and fourth Scratch intervals

The same development openings and cached controls permit paired comparisons over time. Transfer combines Medium, Guarded and the reserved frozen policy with equal weight. Hard stays separate. Counts below are wins.

| Games | Seat | Medium | Guarded | Past | Transfer /432 | Hard /144 |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 131,072 | Corp | 87 | 85 | 73 | 245 | 49 |
| 180,224 | Corp | 76 | 92 | 74 | 242 | 51 |
| 196,608 | Corp | 81 | 98 | 86 | 265 | 57 |
| 131,072 | Runner | 58 | 61 | 83 | 202 | 30 |
| 180,224 | Runner | 64 | 83 | 80 | 227 | 33 |
| 196,608 | Runner | 66 | 89 | 87 | 242 | 45 |

Relative to the 131,072 parent, Corp gained 4.6 percentage points on transfer (paired 95% interval −1.1 to +10.4) and 5.6 on Hard (−4.4 to +15.6). Runner gained 9.3 points on transfer (+3.6 to +14.9) and 10.4 on Hard (+0.6 to +20.2). Guarded accounts for 28 of the 40 extra transfer wins for Runner. For the last 16,384 games alone, all four estimates remain consistent with no change. These are exploratory comparisons on reused deals with a single training history. Both seats remain below 50% against Hard. Leave confirmation untouched.

The last two 16,384-game intervals respectively used 1,021.37 and 1,064.94 training seconds, with 2,751,465 and 2,680,997 learner steps and 2,353,239 and 2,278,169 voluntary choices. Concurrent CPU work varied. At 196,608 the allocation totals were 4,845.06 Scratch seconds and 1,991.32 Imitation seconds, or 70.9% Scratch. The existing time rule therefore continued Scratch unchanged. The Imitation benchmark remains frozen.

### Long-f through 212,992 Scratch games

On the same 144 development openings, Scratch Corp won 88 against Medium, 99 against Guarded, 94 against Past and 64 against Hard. Runner won 68, 86, 81 and 37. Compared with the 131,072 checkpoint, transfer rose from 245 to 281 of 432 for Corp (+8.3 percentage points, paired 95% interval +2.3 to +14.4) and from 202 to 235 for Runner (+7.6, +2.0 to +13.3). Against Hard the changes were +10.4 (−0.8 to +21.6) and +4.9 (−4.1 to +13.8). Runner lost ground since 196,608. This is one training history on reused development deals.

### Frozen policy pairs

In the matched long-e 131,072 transfer panels, Scratch alone won 66 games as Corp and 71 as Runner that Imitation lost. Imitation alone won 111 and 110. Both won 167 and 143. The remaining 88 and 108 were nonwins for both. Different sampled moves can cause these differences even between equally skilled policies. The union of wins is unavailable to a player making decisions in real time.

Run [ensemble_trial.py](ensemble_trial.py) from game/ with a fresh output directory and a path to Bun. Disable CUDA in the process environment to reproduce the CPU trial. It is independent of ongoing PPO and uses no teacher, planner or hidden target at inference. Each model gets the same open lists and acting player's view. Each updates its own memory by game and seat along the played trajectory. Both composite policies have mixed ancestry and are development-only.

```powershell
$env:CUDA_VISIBLE_DEVICES = '-1'
python -B bench/neural/ensemble_trial.py .neural/ensemble-a --scratch .neural/long-f/scratch-196608.pt --imitation .neural/long-e/imitation-131072.pt --past .neural/long-d/imitation-049152.pt --runtime $bun --deals ensemble-a-dev
```

The first two arms play each parent separately. The primary comparison averages logits before sampling, equivalent to a normalized geometric mean. The secondary arm averages the two action distributions after applying temperature 0.6. All arms use smart timing and ordinary legal menus without extra selective break plans. Compare within this study because long-f used different settings. The default 144 openings yield 1,152 live games per arm and one set of 1,008 isolated controls. The trial binds checkpoints, rules and runtime, checks field and control equality, and retains every paired comparison in results.json. Assess transfer against both parents in each seat and inspect each opponent, with Hard reported separately. Inspect cost, top-choice disagreement and mean total variation over voluntary decisions. A change against Hard alone does not justify scaling.

The two-opening smoke test exercised all four arms and both seats, with 16 live games per arm, 14 cold controls and 14 cache hits for each subsequent arm. These are execution checks only.

### Long-f through 229,376 Scratch games

The teacher-free run started this interval with the unconverted 131,072 long-e checkpoint. On the same 144 development openings per opponent, the two endpoints used the same full v2 TypeScript rules, smart timing, selective breaker plans for the challenger, temperature 0.6 and no search. All 1,008 matched control outcomes agreed. The reserved evaluation opponent stayed outside the training opponents.

| Seat | Games trained | Medium | Guarded | Past | Transfer / 432 | Hard / 144 |
|---|---:|---:|---:|---:|---:|---:|
| Corp | 131,072 | 87 | 85 | 73 | 245 | 49 |
| Corp | 229,376 | 87 | 100 | 98 | 285 | 68 |
| Corp | Hard control | | | | 339 | 88 |
| Runner | 131,072 | 58 | 61 | 83 | 202 | 30 |
| Runner | 229,376 | 76 | 88 | 96 | 260 | 51 |
| Runner | Hard control | | | | 284 | 56 |

Paired changes in percentage points with exploratory 95% intervals were +9.3 (+3.2 to +15.3) for Corp transfer and +13.4 (+7.1 to +19.8) for Runner transfer. Against Hard the changes were +13.2 (+2.9 to +23.5) and +14.6 (+5.5 to +23.6). Hard against itself won 88 opening deals as Corp and 56 as Runner. The challenger still trails that baseline by 13.9 points as Corp and 3.5 as Runner. The different seat baselines matter when comparing raw win rates. The same training history and openings were inspected repeatedly. Neither seat qualifies for independent confirmation.

The last 16,384 scheduled games used 1,198.44 logged training seconds and 2,718,922 learner steps. Since the fork, Scratch consumed 7,127.26 seconds and the six targeted Imitation forks used 1,991.32. That is 78.16% of logged training time for Scratch and 80% of scheduled games. The time rule continued Scratch for one more interval.

### Measuring fresh native coverage

Run [native_coverage.py](native_coverage.py) with two lineage-matched compact 6 or 7 checkpoints. For a new measurement choose an unused deal name and new rotations. To reproduce Audit J's workload, use the following from game/.

```powershell
python -B bench/neural/native_coverage.py .neural/repeat-j --runtime $bun --exe $sim --scratch .neural/native-c2/scratch/0007.pt --imitation .neural/native-c2/imitation/0007.pt --deals audit-j --rotations 52 --seed 1222
```

Add `--validate` to check the checkpoints and full-pool schedule without starting any games. The TypeScript deck generator validates both registrations. The driver compares their union against the printed catalog on each rotation, pins executable, code, weights and schedule, and runs both seats on CPU with zero optimizer epochs. It uses the independent streaming referee for all games, including all replacements. Keep the first transcripts and both recovery manifests. In `coverage.json`, direct games, unsupported stops and disputes about a completed game are disjoint. Only the latter two contribute to the total replay count. The driver also checks original actions for all directly accepted games when another game in the batch is replaced.

Rechecking the two earlier audits reproduced the 3 recoveries in H and 7 in I across 3,456 games, including four disputes. Those files can subsequently test future engine revisions on the accepted choices with [native_replay.py](native_replay.py). Fresh sampling remains necessary to measure coverage under a changing policy.

### Ensemble A primary comparison

The first three arms of the frozen policy study completed their 144 openings against each opponent. Each arm played 1,152 new games. The equal logit pool used the same registrations and deals as each individual parent.

| Seat | Policy | Medium | Guarded | Past | Transfer / 432 | Hard / 144 |
|---|---|---:|---:|---:|---:|---:|
| Corp | Scratch | 100 | 97 | 94 | 291 | 51 |
| Corp | Imitation | 94 | 98 | 85 | 277 | 47 |
| Corp | Equal logits | 93 | 108 | 101 | 302 | 62 |
| Runner | Scratch | 69 | 79 | 98 | 246 | 48 |
| Runner | Imitation | 69 | 90 | 85 | 244 | 31 |
| Runner | Equal logits | 84 | 89 | 101 | 274 | 60 |

Runner transfer gained 6.5 percentage points over Scratch (paired 95% interval +1.1 to +11.8) and 6.9 over Imitation (+0.9 to +13.0). Corp gained 2.5 points over Scratch (−2.6 to +7.7) and 5.8 over Imitation (+0.5 to +11.1), with fewer wins than either parent against Medium. Against Hard, both seats beat Imitation’s win count but neither gain over Scratch was conclusive. The models share part of their training environment. Treat this as an exploratory result with more inference work per action.

Ensemble B repeats all four arms with exactly the same code, checkpoints, 144 openings per opponent and temperature. Use `ensemble-b-dev` for a new deal stream, and a separate output and control directory. Preserve the primary comparison against both parents. Fresh deals can test the result with these frozen policies. Testing independently trained replicas would answer a different question. Neither combination enters the teacher-free training lineage.

### Long-f allocation endpoint at 245,760

On the 144 reused development openings, Scratch Corp won 93 against Medium, 106 against Guarded, 93 against Past and 72 against Hard. Runner won 78, 81, 92 and 50. The non-Hard totals were 292 and 251 out of 432 versus 339 and 284 for the matched Hard control. Hard against itself won 88 and 56 of 144.

Compared with 131,072 games, transfer gained 10.9 percentage points for Corp (paired 95% interval +5.2 to +16.6) and 11.3 for Runner (+4.8 to +17.9). Against Hard the changes were +16.0 (+5.1 to +26.8) and +13.9 (+4.9 to +22.9). The most recent interval alone changed transfer by +1.6 and −2.1 points and wins against Hard by +2.8 and −0.7 points. All four latest-interval estimates include zero. Keep the benchmark pinned and the confirmation deals unused. The 50.0% and 34.7% development rates against Hard remain short of the target.

All 114,688 scheduled Scratch games since the fork finished, contributing 19,256,113 learner steps over 8,827.63 logged seconds. The 24,576 scheduled Imitation fork games used 1,991.32 seconds. The time allocation stopped at 81.59% Scratch. The last 16,384 Scratch games alone took 1,700.37 seconds, with 2,672,994 learner steps. Timing varied considerably. Packing, inference and PPO accounted for 26.6, 29.4 and 68.0 seconds in the block ending at 231,424, then 156.3, 87.9 and 80.9 at 237,568, despite similar model-call counts. The block ending at 245,760 was back to 142.26 seconds total. These timings include shared-machine effects. Measure future throughput candidates in controlled windows.

### How broadly did the gains transfer?

Use `curve.py NEW --against OLD --families` on matched development panels. The 144 deals pair each of 12 Corp and 12 Runner families once. For each seat and opponent group, count gains, ties and losses by family. Recalculate the overall paired difference after dropping all games for one family, including both variants. Repeat separately for opposing families. The resulting range describes sensitivity to a single family. It has no confidence level.

| Change on Medium, Guarded and Past | Own families up / tied / down | Opposing families up / tied / down | Omit one own family, pp | Omit one opposing family, pp |
|---|---:|---:|---:|---:|
| Long-f 131,072 → 245,760 Corp | 9 / 1 / 2 | 11 / 0 / 1 | +8.8 to +12.4 | +9.8 to +12.1 |
| Long-f 131,072 → 245,760 Runner | 10 / 1 / 1 | 12 / 0 / 0 | +9.6 to +12.6 | +9.3 to +12.1 |
| Ensemble A logits over Scratch Corp | 6 / 2 / 4 | 7 / 0 / 5 | +1.3 to +3.3 | +1.3 to +3.8 |
| Ensemble A logits over Scratch Runner | 8 / 0 / 4 | 8 / 1 / 3 | +5.3 to +8.3 | +4.5 to +8.1 |

Long-f's latest Runner still lost 155 of 432 transfer games to points and 26 to flatlines. The Hard Runner on the same deals lost 131 and 17. Guarded accounted for 20 of the 24 extra losses on points. Compared with its own 131,072 checkpoint, Scratch won 46 more games as Runner on points against Medium and Guarded alone. Corp gained 45 games on points but lost 18 flatline wins there. Against Hard, both seats improved in at least eight of their own 12 families. All these results reuse the Long-f development matrix.

On Ensemble A, averaging probabilities won 296/432 and 244/432 transfer games as Corp and Runner and 55/144 and 40/144 against Hard. Relative to averaging probabilities, averaging logits gained 6.9 pp as Runner on transfer (paired 95% interval +1.3 to +12.6) and 1.4 pp as Corp (−3.7 to +6.5). The parents disagreed on the top choice in 54.5% of Runner main decisions and 24.2% of other voluntary Runner decisions during the logits games. Corresponding Corp figures were 44.7% and 32.0%. The logits arm spent 1,508 seconds in candidate simulations, probabilities 473, Scratch 458 and Imitation 463. Host load and the trajectories varied. Do not use the wall times as an isolated comparison of inference methods.

Ensemble B failed during its very first control batch, before any challenger game. With `ensemble-b-dev`, deal 19, Hard Corp and Guarded Runner reached the 3,000-step limit on turn 106. The full 288-game Guarded control replay reproduced 70,342 steps. An extended replay of deal 19 reached 12,000 steps and turn 406 without a winner. The public transcript at the original cap showed repeated Archives attacks ending on Sleipnir, with opportunities to replenish R&D. Keep this panel invalid and preserve the failed attempt.

Ensemble C repeats A on `ensemble-c-dev` with the same frozen source, policies, temperature, batches and all 144 deck assignments. Generate new isolated controls. Report C separately before pooling. The replacement conditions on a complete control field, and the changed seed does not establish generalization to new lists. To pool A and C after completion use the earlier `curve.py` command on A and append `--repeat .neural/ensemble-c/logits .neural/ensemble-c/scratch`. Repeat with Imitation in the baseline position in both panels. A repeated deal prefix, reused control references, changed settings or changed lineup invalidates the pool.

### Testing the agenda race at 245,760

In Runner-pressure-a, test the frozen Runner on 432 matched varied training deals as described in the [scoring diagnostic](README.md#scoring-pressure-from-a-frozen-runner). An identical-temperature CPU check matched all four pairs, including the complete trajectories. At .6 the first differing move occurred on the frozen Runner in all four pairs. Keep these smoke deals out of the experiment. A rise in early points would motivate a matched training fork. It cannot show that the learner benefits from this opponent.

Opportunities-a uses the [ensemble command](#frozen-policy-pairs) with Scratch 245,760, unchanged Imitation and Past, fresh `opportunities-a-dev` deals, `--run-audit` and a new output. Measure wins first, then advanced remote points stolen per game for each Runner against its Hard control, pooling Medium, Guarded and Past and reporting Hard separately. Use the first eligible menu per turn to distinguish skips, failure to reach the server and access without a steal. Check the following Corp's scoring at the same sites. Preserve the full 144-deal denominator. This experiment differs from the frozen replication in its Scratch parent.

The three-opening CPU smoke test exercised all four arms. Each played 24 live games. The last three reused all 21 audited controls each, including the frozen opponent. A separate unaudited Scratch panel on those openings used different cache keys and reproduced all 45 results including decision counts. These tests establish execution on the sample only.

### Run history and compact transfer at 131,072

The [matched self-distillation study](#does-the-extra-runner-history-survive-self-distillation) finished all ten manual panels on `distill-history-development`. The table gives wins on 432 transfer games and 144 Hard games, in that order. Each student learned from its own lineage only.

| Model and seat | Full | Direct 5 | Direct 6 | Student 5 | Student 6 |
|---|---:|---:|---:|---:|---:|
| Scratch Corp | 235 / 40 | 221 / 31 | 221 / 31 | 213 / 39 | 222 / 36 |
| Scratch Runner | 186 / 39 | 154 / 24 | 170 / 24 | 170 / 31 | 169 / 32 |
| Imitation Corp | 302 / 49 | 268 / 45 | 268 / 45 | 280 / 49 | 287 / 49 |
| Imitation Runner | 221 / 39 | 162 / 29 | 193 / 39 | 174 / 28 | 195 / 36 |

Adding public history to the student changed Runner transfer by −0.2 pp (paired 95% interval −5.6 to +5.2) for Scratch and +4.9 (−0.4 to +10.1) for Imitation. The corresponding direct-copy changes were +3.7 (−1.0 to +8.4) and +7.2 (+1.1 to +13.2). The Imitation student with history still trailed its full parent by 6.0 pp as Runner (−11.8 to −0.3). The Scratch compact 6 student gained one Corp win and lost one Runner win compared with its direct copy. This gives little support for more of the same distillation on Scratch.

Adapt-a tests [eight audited updates](README.md#does-the-adapted-compact-policy-retain-full-strength) starting from the 245,760-game Scratch model. Evaluate all three policies with the same manual settings. Do not compare their raw rates with Long-f's smart timing and selective additional choices. The CPU integration test used four training games, 2,251 referee steps, 1,061 voluntary decisions, two updates and two openings per opponent in three panels. There were no training disputes or replays. The complete preflight verified 3,456 training registrations across eight rounds. Neither check estimates strength.

### Index-a on the 4090

Run `index_bench.py .neural/native-b/scratch --exe .neural/progress-e48.exe --iteration 2 --device cuda --repeat 2 --profile-batches 8 --arms members lookup both` and repeat with Imitation. This study used the earlier frozen four-arm version. Compare the same 432 audited games per learner, initial AdamW state, 1,024-row minibatches, length 16, BF16, two epochs and shuffle seed 17. The warm seconds include setup and exclude generating the rollout. Each mode repeated its own optimizer and model digest across the cold run and both warm trials.

| Lane | Voluntary choices per epoch | Dense | Member sums | Action lookup | Both |
|---|---:|---:|---:|---:|---:|
| Scratch | 160,508 | 28.47 | 27.21 | 27.55 | 25.04 |
| Imitation | 173,602 | 25.96 | 26.44 | 27.34 | 25.24 |

Only the action lookup alternative reproduced every dense parameter, moment, fixed probe and metric in both lanes. Its throughput was 1.033× and 0.949× dense respectively. Combining both changes reached 1.137× and 1.029×, with maximum probe differences .00384 and .01425. Changing how the model sums messages from card attachments and servers accounted for the drift in this replay. Keep the existing implementation for locked training.

The separate eight-update traces had no usable dense GPU events in either lane. Do not infer zero work or a per-kernel speedup from those samples. The other traces included substantial time indexing tensors. CPU evaluations and local checks overlapped parts of the experiment and warm samples varied. The queue-depth comparison starts after both learners finish this study.

### Should the Runner take one credit before attacking?

Run each lane separately on CPU with the local Bun runtime. The two frozen
Corp opponents are the previous league snapshots of their respective lanes.

```sh
python -B bench/neural/plans.py .neural/long-f/scratch-245760.pt .neural/long-f/scratch-243712.pt .neural/credit-plan-a/scratch.json --runtime BUN --credit-first --deals credit-plan-a --parallel 48 --workers 2 --triples 432
python -B bench/neural/plans.py .neural/long-e/imitation-131072.pt .neural/long-e/imitation-129024.pt .neural/credit-plan-a/imitation.json --runtime BUN --credit-first --deals credit-plan-a --parallel 48 --workers 2 --triples 432
```

At the first eligible main action with enough clicks, choose a legal direct run
on an iced remote with visible advancement on an unknown root. Use a separate
seeded draw to pick among eligible servers before inspecting the sampled move.
Keep ordinary play, force the attack now, or take a credit and attempt that
same run at the next main action. Require a net credit gain, the same turn,
matching public server information and a unique legal run. Retain fallbacks
and all unchanged deals. Each triplet shares lists, seat streams and the
verified prefix. No breakpoint cost or breaker in grip is required.

All 2,592 games finished. The last two columns give paired changes in Runner
win percentage points across all 432 deals per lane, with 95% deal bootstrap
intervals. The two comparison fields differ, so compare within each row.

| Runner | Eligible | Ordinary wins | Run now | Credit then run | vs run now | vs ordinary |
|---|---:|---:|---:|---:|---:|---:|
| Scratch | 374 | 246 | 241 | 235 | −1.39 [−5.79, +2.78] | −2.55 [−7.18, +1.85] |
| Imitation | 334 | 216 | 220 | 232 | +2.78 [−0.93, +6.48] | +3.70 [−0.69, +8.10] |

Every eligible funded branch made the run. The policy itself would have
followed through in 62 Scratch and 109 Imitation games. Only 15 and 57
eligible openings respectively had two credits or fewer, and just 33 and 96
had any rezzed ice at the chosen site. The result gives little reason for
a general rule. An exact one-credit shortfall against known ice is a separate
question. These interventions stay outside the learner and the player.

### How much does the critic steer the shared network?

Use `full_grad.py CHECKPOINT OUT --games 48 --deals full-grad-a --runtime BUN`
on long-f Scratch 245,760 and long-e Imitation 131,072. Freeze each full v2
network in turn. Both seats use that same model. Use ordinary varied deals,
selective actions, deterministic CPU FP32 and the actual sampled probabilities
and seat memories. Compute the frozen PPO gradient with actor GAE .8, value
lambda .95, length 16 and up to 1,024 rows per batch. Include entropy, KL,
mechanics and shared belief supervision. Each minibatch receives equal weight.
Compare the gradient on the shared parameters before clipping or AdamW.

| Lane | Value / actor norm, Corp | Runner | Joint | Joint ratios in deal halves | Median batch ratio | Actor cosine with total | With ¼ critic |
|---|---:|---:|---:|---:|---:|---:|---:|
| Scratch | 1.69 | 1.53 | 2.18 | 2.17, 2.03 | 1.51 | .424 | .749 |
| Imitation | 2.77 | 2.54 | 3.57 | 3.59, 2.30 | 1.23 | .251 | .706 |

The joint actor and value gradients have cosines +.034 and −.018.
Crossing the two deal halves gives values between −.124 and +.079 across
seats. The value gradient has a large norm here, with no consistent directional
conflict. A minibatch and the mean gradient can behave differently. A higher
cosine with the current actor provides no evidence of future playing strength.

For a CPU integration check use each checkpoint with its own game count as
START, LR .00003 for Scratch or .00000266666667 for Imitation and a fresh
output. Add `--teacher-free` for Scratch. Repeat with `--critic-share .25`.

```sh
python -B bench/neural/train.py ppo --checkpoint CHECKPOINT --start START --output OUT --lr LR --games 4 --iterations 1 --epochs 1 --pool varied --deals critic-check-a --seed 17 --width 192 --depth 3 --workers 1 --parallel 4 --batch 512 --matched --profile --beliefs --selective --entropy .003 --gae .8 --value-lambda .95 --kl-penalty .2 --binary --headless --registration-prefix --deterministic --bucket --runtime BUN --device cpu
```

The two arms matched first rollouts (Scratch `f4b40758afa9`, Imitation
`f9416bf7607b`), assignments, outcomes and advantage summaries within each
lane. The saved weights diverged after learning, and both arms retained their
optimizer and lane ancestry. The numerical test also checks identical forward
metrics and head gradients before clipping, including at zero share.
Global gradient clipping can still affect all parameters and later batches
use the updated model. These 16 games check isolation only. Use a longer
paired fork with transfer opponents before changing the default.

### Queue-b · how much does a deeper replay queue help Scratch?

Run the fixed-action `native_queue.py .neural/native-b/scratch --exe .neural/progress-e51.exe --runtime BUN --games 3456 --depths 432 864 1728 3456 --slots 384 512 1024 --threads 6 --cohorts 1 --modes ceiling sim packed --repeat 1 --frames 96 --ceiling-repeat 8`.
Queue-b used the frozen overlap-a source, manual compact-5-pass,
PyTorch 2.9.1+cu130 and the RTX 4090. Each timing replays the same
3,456 archived games, 1,478,572 rows and 1,286,699 voluntary decisions.
The model, graphs and caches persist. The first trial at a new queue shape
can already be warm. Other CPU work overlapped the study.

| Queued / slots | Median batch | Calls | First / warm seconds | Warm decisions/s | Games/s | Top choice changes |
|---|---:|---:|---:|---:|---:|---:|
| 432 / 384 | 46 | 11,162 | 68.38 / 66.58 | 19,325 | 51.91 | 0 |
| 864 / 384 | 149 | 7,916 | 64.93 / 68.76 | 18,714 | 50.27 | 517 |
| 1,728 / 384 | 384 | 6,287 | 69.61 / 68.08 | 18,899 | 50.76 | 503 |
| 1,728 / 512 | 341 | 5,330 | 64.75 / 63.28 | 20,334 | 54.62 | 1,812 |
| 3,456 / 512 | 512 | 4,613 | 72.61 / 67.91 | 18,947 | 50.89 | 1,839 |
| 3,456 / 1,024 | 218 | 3,175 | 74.82 / 76.12 | 16,904 | 45.40 | 1,858 |

Among 11 configurations the best single warm rate was 5.2% above the
reference, with 52% fewer calls. For 1,728 / 512 the simulator-only rate
was 80,628 rows/s, the sampled GPU estimate was 36,238 and integrated
replay reached 23,366. For 432 / 384 these were 86,251, 39,279 and 22,207.
The GPU estimate repeats sampled shapes with zero hidden states.
These measurements cannot establish hardware saturation. The fastest
warm trial spent 17.49 seconds receiving, 4.80 packing and 38.31 in
forward including waits. Investigate overlap before adding more slots.

Batch geometry changed some BF16 outputs at every alternative setting.
The fastest trial changed the top choice on .141% of voluntary rows and
had mean total variation .00102. The replay still sent the recorded moves
to Rust. Sampling, trajectory collection, referee recovery, PPO and saving
are excluded. Keep the locked update cadence, batch settings and control
identities. A deeper training queue would require a separate matched study.

### Critic-a · paired learning plan

This is a queued screen. The CPU checks above do not measure strength.
Run the normal gradient and a quarter gradient sequentially on the same
4090, after Adapt-a. Freeze the code and parent files before starting.
Use the full v2 TypeScript game with a synchronous deterministic schedule.
The training and development deal names are independent of earlier trials.
Keep the same reserved rival and cache all controls, including both seats
against that rival. Copy only the identical pretraining panel. Play every
candidate game at each newly learned endpoint.

| Lane | Parent | Start | End | Games per arm | Extra flags |
|---|---|---:|---:|---:|---|
| Scratch | long-f | 245760 | 253952 | 8192 | none |
| Imitation | long-e | 131072 | 133120 | 2048 | `--imitation-lr-scale 2` |

Use the following commands for each row. Substitute the same values and the
lane's extra flags in both invocations. Use fresh CONTROL and QUARTER paths
for each lane. The first command defines the common arguments.

```sh
python -B bench/neural/scale.py CONTROL --from-run .neural/PARENT --at START --total END --lane LANE --imitation .neural/study/imit-v2.pt --rival .neural/long-d/imitation-049152.pt --deals critic-a --runtime BUN --control-cache .neural/critic-a-controls --eval-games 144 --games 1024 --workers 16 --parallel 1024 --binary --registration-prefix --headless --persistent --bucket --bf16 --deterministic --cuda-graphs --ordinary-beliefs --temperature .6 --resident
python -B bench/neural/scale.py QUARTER COMMON_ARGS --critic-share .25 --initial-panels CONTROL
python -B bench/neural/fork_curve.py CONTROL QUARTER --lane LANE --json
```

Both arms must agree on the first rollout. Later trajectories can differ
as updates change the policy. Compare the paired transfer wins in each seat
against Medium, Guarded and Past, with Hard separate. Check drift, logged
time, completion and win gains per training hour. The 80/20 split applies
to scheduled games. Compare within a lane because the two parents and
budgets differ. Repeat promising results on independent seeds before any
decision about scaling. Leave confirmation untouched.

### How does the Runner respond to the break price?

These are constructed late games with a steal available, a visibly advanced
unknown remote root, one rezzed piece of ice, one installed breaker and two
Runner clicks. Quote the full credit cost on a **separate** copy by following
a legal basic run and passing optional responses until the referee offers the
break. Start all policies at the first Runner action, passing the same opening
priority windows. This fixes a pilot setup where False Lead could remove both
clicks before the experiment began. All subsequent interruptions count.
The quote and the outcome never enter the policy input.

Run on CPU from `game/`. Use an empty directory for each set and repeat for
`LANE=scratch` with `WEIGHTS=.neural/long-f/scratch-245760.pt`, then
`LANE=imitation` with `WEIGHTS=.neural/long-e/imitation-131072.pt`.
Use the local Bun executable in place of BUN.

```sh
python -B bench/neural/price_probe.py WEIGHTS .neural/price-a2/LANE.json --runtime BUN --deals price-a --games 432 --parallel 48 --workers 2
python -B bench/neural/price_probe.py WEIGHTS .neural/price-b/LANE.json --runtime BUN --deals price-b --games 432 --parallel 48 --workers 2 --free-second
python -B bench/neural/price_policy.py .neural/price-b .neural/long-f/scratch-245760.pt .neural/long-e/imitation-131072.pt --runtime BUN
```

Both seats use the same frozen checkpoint at temperature 0.6. Each deal
plays three interventions at each of three budgets. The first study tests
running now and taking a basic credit then trying to run. The second replaces
the immediate run with taking a basic credit then returning control to the
policy. The two funded games must match through the next sampled decision.
Every first move and follow-up uses the acting seat's projected legal menu.
All 15,552 games completed. Each cell gives Runner wins out of 432, in order
of one credit short, exactly funded and one extra credit.

| Study | Policy | Ordinary | Run now | Credit only | Credit then run |
|---|---|---:|---:|---:|---:|
| A | Scratch | 172 / 402 / 408 | 131 / 432 / 431 | — | 429 / 430 / 431 |
| A | Imitation | 233 / 412 / 424 | 212 / 432 / 432 | — | 431 / 431 / 432 |
| B | Scratch | 187 / 404 / 412 | — | 394 / 406 / 412 | 428 / 429 / 430 |
| B | Imitation | 249 / 416 / 426 | — | 403 / 424 / 432 | 431 / 431 / 432 |

When one short in B, changing only the first action added 47.92 percentage
points for Scratch (paired 95% interval +42.82 to +53.01) and 35.65 for
Imitation (+31.02 to +40.51). After taking the credit the policies chose
the target naturally on 362 and 374 deals. Enforcing the second action added
another 7.87 and 6.48 points. The first click explains most of the gain.
The effect largely disappears when already funded.

Both policies chose the basic credit first zero times. Rebuilding all 2,592
opening observations and sampled draws in B reproduced every saved prefix.
With zero recurrent memory the mean probability of a credit when one short
was 3.49e-6 for Scratch and 3.64e-9 for Imitation at temperature 0.6. At
temperature 1 the corresponding expected counts are only 0.082 and 0.0017
per 432 openings. These are softmax probabilities, subject to finite sampling
precision. Simply increasing temperature offers little exploration here.

Eight compatible breaker and ice combinations occur. The five-credit
Marjanah and Palisade pairing alone accounts for 203 and 227 of the two
432-deal sets. Ordinary play can score elsewhere. These wins do not measure
strength against Hard. Earlier open-ended credit-first experiments on
ordinary games were inconclusive. Measure incidence and other routes
before using such examples for training.

### Does a run event improve the same central attack?

This closes a limited diagnostic on frozen Scratch at 245,760 games.
Use CPU and ordinary v2 development timing. The policy chooses a basic
HQ or R&D run. At the first such choice with compatible legal events,
draw one physical copy uniformly using a separate random stream. The
projected menu must explicitly list the same target and carry no warning.
A related server prompt must have the right focus and one matching answer.
Keep the original pilots for all other decisions. Candidate twins share
both registered lists, observations and draws until the intervention.
The extra menu never enters the model. Include unchanged games, failures
to launch and every agreed opening in the denominator.

```sh
python -B bench/neural/event_probe.py .neural/long-f .neural/long-d/imitation-049152.pt .neural/event-a.json --deals event-a-dev --games 144 --workers 4 --parallel 72
python -B bench/neural/event_probe.py .neural/long-f .neural/long-d/imitation-049152.pt .neural/event-b.json --deals event-b-dev --games 432 --workers 4 --parallel 72
python -B bench/neural/price_field.py .neural/event-a.json
python -B bench/neural/price_field.py .neural/event-b.json
```

The comparison uses paired percentage points with 95% intervals from
10,000 resamples of whole openings across opponents. Transfer adds the
reserved frozen opponent to Medium and Guarded. Hard is a separate check.
All 4,608 games finished. The initial study had 422 interventions on
576 pairs. The repeat had 1,341 on 1,728 pairs, with one missing launch
against Guarded on deal 19 retained in the estimates.

| Field | A wins, ordinary → event | A difference | B wins, ordinary → event | B difference |
|---|---:|---:|---:|---:|
| Medium + Guarded | 160 → 169 / 288 | +3.12 [−1.74, +7.99] | 473 → 467 / 864 | −0.69 [−3.70, +2.31] |
| Transfer | 247 → 264 / 432 | +3.94 [−0.23, +7.87] | 767 → 754 / 1,296 | −1.00 [−3.40, +1.39] |
| Hard | 47 → 52 / 144 | +3.47 [−3.49, +11.11] | 151 → 147 / 432 | −0.93 [−5.32, +3.47] |

The apparent benefit did not repeat. Retire this intervention. Across
2,304 unmodified games the two ledgers contained nine games with a basic
attack on an advanced remote, at least two clicks, one rezzed guard and
one of the exercised breaker pairs. None of those attacks appeared one
bank credit short. This proxy uses visible strengths and earlier successes
in the turn. It omits alternate funding, additional costs, suppression
and all moves the policy never took. The constructed credit exercise
identifies a possible lack of exploration. It gives little reason to
prioritize a move-specific reward or override.

### How much training fits in a day?

Prioritize accepted games per hour and transfer progress per training
hour. A shorter game can be less informative, so also record voluntary
decisions per second, completed updates and both seats' paired development
results. Use general learning experiments such as changing sample reuse,
exploration, long-horizon returns, value learning, memory and opponent
diversity. Keep the Scratch ancestry independent. Use constructed moves
only to diagnose a learning failure. Do not turn them into training
rewards or play rules.

```sh
python -B bench/neural/selfplay_cost.py .neural/native-b .neural/native-c2
```

Each line below covers 3,456 accepted training games in eight on-policy
updates with two PPO epochs on the local 4090. Timings include startup,
rollout, recovery, residual verification wait, learning and saves. They
exclude the initial transfer, planning and separate strength panels.
The hours column extrapolates at constant throughput. The two experiments
used different code, inputs, deals and checkpoint profiles. These are
observed budgets, not an estimate of the effect of one optimization.

| Run | Lane | Games/hour | Voluntary decisions/s | Hours/million |
|---|---|---:|---:|---:|
| Native-b | Scratch | 23,860 | 2,468 | 41.91 |
| Native-b | Imitation | 23,624 | 2,608 | 42.33 |
| Native-c2 | Scratch | 30,977 | 3,227 | 32.28 |
| Native-c2 | Imitation | 30,483 | 3,483 | 32.81 |

In Native-c2, PPO took 208.0 of 401.6 seconds on Scratch and 201.6 of
408.1 seconds on Imitation. Rollout including verification and recovery
took 165.1 and 176.1 seconds. If only epoch time halved, the constant-rate
estimates would fall to 23.92 and 24.70 hours per million. Halving rollout
time alone gives 25.65 and 25.73. Prefer actual paired measurements.
Both estimates assume no change in game length or learning quality.

### Reuse-a · one or two passes over self-play

The primary comparison uses identical training registrations and budgets.
Change the number of optimizer epochs from two to one. Preserve learning
rate, auxiliary objectives, opponent selection, initial optimizer setup
and all sampling settings. Check both openings and resulting actions for
the first round. Later trajectories may diverge as policies change.
Use fresh development deals in the TypeScript arena at temperature 0.6
with manual timing. Use a common cache of all controls, including frozen
networks, and the same reserved rival. Inspect paired transfer gains
in both seats with Hard separate. Confirmation remains sealed.

Run the following sequentially with the local Bun executable and the E97a
release. Use the commands from `game/` after the matched critic trials.

```sh
python -B bench/neural/native_trial.py .neural/reuse-a-scratch --reuse scratch --scratch .neural/long-f/scratch-245760.pt --past .neural/long-d/imitation-049152.pt --exe .neural/progress-e97a.exe --runtime BUN --seed reuse-a --deals reuse-a-dev --iterations 16 --control-cache .neural/reuse-a-controls --packed-rollout --defer-hashes --run-history --slots 384 --workers 12 --threads 6 --device cuda --games 144 --parallel 144
python -B bench/neural/native_trial.py .neural/reuse-a-imitation --reuse imitation --imitation .neural/long-e/imitation-131072.pt --past .neural/long-d/imitation-049152.pt --exe .neural/progress-e97a.exe --runtime BUN --seed reuse-a --deals reuse-a-dev --iterations 4 --control-cache .neural/reuse-a-controls --packed-rollout --defer-hashes --run-history --slots 384 --workers 12 --threads 6 --device cuda --games 144 --parallel 144
```

Across the two settings the allocation is 13,824 Scratch games and 3,456
Imitation games. For the second comparison use the two-epoch checkpoints
after 12 and three rounds respectively. Those endpoints were selected
before training because the earlier PPO share was close to half. Report
actual elapsed update time for both arms. Do not label it equal compute
without measuring the difference. A single short trial only screens for
directions worth scaling.

Both full registration schedules passed preflight with frozen inputs.
A separate CPU smoke run used four rounds of two games per arm and two
development openings. It verified the shared first rollout, separate
training, four evaluation panels and the six-game early checkpoint.
It carries no strength evidence.

### Queue-b · comparison on the second policy

Repeat the [Scratch sweep](#queue-b--how-much-does-a-deeper-replay-queue-help-scratch)
with `.neural/native-b/imitation` and otherwise identical arguments. Each
trial replayed 3,456 verified games, 1,572,062 policy rows and 1,373,351
voluntary decisions. The first and warm scores within each shape agreed.
Every packed replay also agreed with its simulation-only control on the
dispatch hash. The table uses the second trial at each shape.

| Queued / slots | Median batch | Calls | First / warm seconds | Decisions/s | Games/s | Top choice changes |
|---|---:|---:|---:|---:|---:|---:|
| 432 / 384 | 45 | 12,667 | 71.72 / 74.87 | 18,343 | 46.16 | 0 |
| 864 / 384 | 112 | 8,899 | 64.39 / 66.43 | 20,673 | 52.02 | 477 |
| 1,728 / 384 | 384 | 6,170 | 62.95 / 61.20 | 22,440 | 56.47 | 463 |
| 1,728 / 512 | 412 | 5,274 | 67.71 / 68.51 | 20,045 | 50.44 | 1,526 |
| 3,456 / 512 | 512 | 4,145 | 69.30 / 66.88 | 20,534 | 51.67 | 1,568 |
| 3,456 / 1,024 | 677.5 | 2,788 | 66.86 / 67.90 | 20,226 | 50.90 | 1,555 |

At 1,728 / 384 the simulation-only rate was 74,898 rows/s. The sampled
GPU estimate was 51,149 rows/s and integrated replay reached 25,687.
Receiving took 18.93 s, packing 5.47 s and forward including waits
33.74 s. The median batch rose from 45 to 384 and warm voluntary
decisions/s rose 22.3%. The same change slightly reduced Scratch throughput.
Pooling both timing passes, 1,728 / 384 reached 22,124 decisions/s against
18,738 for the reference on Imitation. The best two-pass Scratch result
was 20,100 at 1,728 / 512 compared with 19,068 for its reference.

The timing spread, background CPU activity and different preferred widths
argue for coordinated comparisons before changing the learner. A deeper
replay queue changes BF16 scores. At the fastest Imitation setting, 463
top choices changed (0.034%). Replay always sends recorded choices.
Preserve audit hashes, weight freshness and update frequency when testing
overlap. A live 1,728-game update would consume four times the games per
policy version and needs its own learning experiment.

### E98 · Shared registered-list rows during PPO

`index_bench.py --arms padding shared shared-padding embedding shared-embedding`
tests one projection per unchanged, unlinked registration row per recurrent
block, including the prefix keys and values. The time axis still has distinct
positions, masks and dynamic board rows. Padding-only trials divert inactive
slots into detached dummy rows and preserve live zeros. Both experiments
remain opt-in. On six audited Native C2 Scratch games (2,588 steps, 2,288
voluntary choices), sharing saved 80,640 of 386,432 board projections.
After a CPU epoch, padding and embedding alone matched dense exactly. Maximum
differences for sharing were 1.19e-7 in parameters and 4.47e-7 on the probe.
These are arithmetic checks. GPU time and learning still need measurement.

Paired Overlap A runs at 432 games per round measured Scratch rollout time
of 38.33 s packed and 37.55 s overlapped, with total times of 96.69 s and
97.52 s. Imitation measured 42.12 s and 39.57 s in rollout and 106.24 s
and 98.89 s overall. With only two matched rounds per lane and variable
PPO time, leave the default unchanged.

### Local comparison before the GPU migration

The final Fast A comparison kept E58 and the Long E 131,072 parents
pinned. Both 432-game rounds matched within each pair. The four-game
evaluation setting is a smoke test and does not support strength claims.

| Lane | Blocking rollout | Pinned rollout | Blocking total | Pinned total |
| --- | ---: | ---: | ---: | ---: |
| Scratch | 39.44 s | 34.72 s | 99.72 s | 91.30 s |
| Imitation | 37.35 s | 36.07 s | 94.12 s | 94.86 s |

Keep the existing readback setting in locked comparisons. The rollout
savings did not yield consistent end-to-end gains. Compare Linux
performance within a worker before attributing changes to the runtime.

[Cloud A and the migrated GPU queue](CLOUD.md) move training to a single
rental. Preserve the independent ancestry of both lanes. The initial
native experiment uses matched deals for the first two rounds and six
additional Scratch rounds. Its measure of success is audited GPU training,
durable recovery and time per update. Use independent development panels
for strength and reserve the confirmation suite.

### E99 · Cloud A restart and Rust parity

The first three completed Scratch rounds on the same on-demand RTX 4090
produced 1,296 games and 456,417 voluntary decisions in 121.83 seconds
(10.64 games/s, 3,746 decisions/s). These are training-loop rates. Rental
setup, file transfers, the failed fourth rollout and retries are excluded.
The primary rollouts took 40.27 s, two whole-game TypeScript recoveries
took 4.83 s, exposed audit waits took 11.04 s and PPO took 60.19 s.
Eliminating every recovery and exposed wait in that sample would save
13% of loop time if all other timings stayed fixed. The parallel audit
also consumes host CPU. Measure that contention independently before
drawing conclusions about the benefit of a faster verifier.

The fourth rollout stopped when Rust rejected a choice in its own menu.
We lost the original prefix, then restored the third verified checkpoint
on a different RTX 4090 with the same workload, Python learner and flags.
Only the portable simulator changed (E98 to E99a). Feeding the new
round's indices back into E98 reproduced the exact rejection at deal 272,
step 708. Expanded TypeScript replay found the first difference at step
699. The old simulator showed two unfired Ballista modes instead of
three Runner payment choices. The corrected build matched all 1,800
actions and compact inputs of this game. The local TypeScript and Rust
replays also verified the entire round (432 games, 333,135 steps).
The restart demonstrates recovery across machines. It cannot establish
bitwise identity with the lost partial rollout.

The repaired build matched all 29,376 archived games and 24,835,912
steps, including 268 previously recovered games. Of 384 new random games
using `e99-fresh-standard` and `e99-fresh-varied`, 383 completed in Rust.
The remaining Standard game stopped on an additional rez cost. There
were no disagreements in the 249,872 checked menus and policy inputs.
Cloud A had two separate recovery cases, Poétri during multiaccess and
Cybersand funding. Development reproductions of these cases use the
same registered decks. They test selected legal branches independently
of the original lost trajectories.

Cloud A closed all ten audited updates. Scratch started from Long F
at 245,760 games and Imitation from Long E at 131,072. The two lanes
kept separate models, optimizer state and training opponents. They
shared the first 864 scheduled deals. This was a recovery and throughput
experiment. We made no strength comparison or confirmation draw.

| Lane | Games | Voluntary decisions | Training seconds | Decisions/s | Games/s | TS replacements |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Scratch | 3,456 | 1,215,857 | 325.47 | 3,736 | 10.62 | 4 |
| Imitation | 864 | 344,437 | 90.29 | 3,815 | 9.57 | 5 |
| Combined | 4,320 | 1,560,294 | 415.76 | 3,753 | 10.39 | 9 |

The denominators include completed iterations only, across two hosts.
Recovery took 16.52 s and exposed audit waits 26.84 s, 10.4% combined.
PPO epochs took 224.39 s (54%). First eliminate avoidable recoveries
and measure contention between simulation and the TS referee. Improving
PPO will also be necessary to scale the entire loop.

For two Imitation games Rust finished but disagreed with TypeScript.
As with unsupported moves, the trainer discarded both seats before
replaying a whole game and auditing its replacement. The other seven
recoveries were explicit stops. Their accepted trajectories are distinct
from the provisional games. After the restart, the trusted operator
regenerated and checked 3,024 final trajectories from the registered
deals with TypeScript, then replayed the same moves in E99f Rust.
All 2,324,294 steps and 1,254,057 choice rows matched, including all
seven replacements in this portion. The first 1,296 games had only
the original worker audits. The two latest checkpoint files round-tripped
through R2 with identical SHA-256 digests after retention ran.

### E100 · Reaction parity and replay cost

The TypeScript registry contains 369 printed event listeners. The
private trace now covers 248 across eleven events, up from 86.
The [Rust checks](../rust/README.md) require a legal example of each
tracked listener actually firing. The other 121 registrations, intrinsic
abilities, alternative target choices and untested interactions still
need the independent TypeScript gate.

The Windows training build replayed 29,376 archived games and 3,024
post-restart Cloud A games, 27,160,206 steps in total. It matched the
stored reference for every game, including replacement games. For the
cloud sample we regenerated TypeScript evidence locally from the
original schedule. This measures agreement on accepted moves. It cannot
estimate the probability that a new policy will find an unsupported path.
The static Linux build from `307a4a77` matched the same 3,024 Cloud A
games and 1,254,057 choices under WSL. Its SHA-256 is
`7f7f1fb84360ebdc97eda0134ae669f1e916d134c439114a04f0a95a39c1a53a`.
The running experiments retained their original builds.

To isolate the cost of the changes, run `native_replay.replay` with
`TRACE7_POLICY_THREADS=4` on Windows and both uninstrumented releases.
Use Native B Scratch round 7 as warmup, then rounds 0–5 in increasing
order, Scratch followed by Imitation. Alternate which build runs first
by lane and by round. Measure the replay loop including Python, IPC,
policy input hashes and fixed actions. Both versions matched 5,184
games, 4,382,497 steps and 2,274,017 voluntary decisions.

| Windows build | Replay seconds | Decisions/s | Games/s |
| --- | ---: | ---: | ---: |
| E99a | 23.467 | 96,904 | 220.9 |
| E100 | 23.410 | 97,140 | 221.4 |

Throughput rose 0.24% in aggregate and 0.40% at the median of the
twelve paired rounds. Treat replay cost as effectively unchanged.
This benchmark excludes GPU inference, the live referee, PPO and saves.
Measure the new recovery rate and wall time together on the next
native run. Keep the original binaries for locked comparisons.

### E101 · First queue comparisons on the retained 4090

The operator resumed the partly uploaded queue archive on the same
machine after verifying the prefix, then checked the entire archive
before launch. The first job wrote an intermediate R2 snapshot after
2,048 games. A separate restore of its final snapshot verified the
digest and archive structure including both model files. Recovery after
a machine loss still depends on the last uploaded generation.

**Pace A.** Start both Scratch forks at 131,072 games. Play 4,096
more per fork on the same training schedule. Change only the temperature
of the past Corp training opponent from 1.0 to 0.6. Use the same 144
development deals per opponent per seat and the frozen evaluation
controls. This experiment uses the earlier TypeScript training branch.
It does not descend from Cloud A.

| Seat and opponent | Start | 1.0 | 0.6 | Change in points, paired 95% interval |
| --- | ---: | ---: | ---: | ---: |
| Corp vs Medium, Guarded and Past | 251/432 | 230/432 | 239/432 | +2.1 [−3.1, +7.3] |
| Runner vs Medium, Guarded and Past | 212/432 | 210/432 | 212/432 | +0.5 [−5.3, +6.3] |
| Corp vs Hard | 42/144 | 45/144 | 41/144 | −2.8 [−11.4, +5.8] |
| Runner vs Hard | 23/144 | 42/144 | 40/144 | −1.4 [−9.6, +6.8] |

`fork_curve.py` clusters the comparison by deal. For Corp, the lower
temperature gained nine wins against Medium and thirteen against
Guarded but lost thirteen against Past. Keep 1.0. The control gained
19 Runner wins against Hard while losing two across the other three
opponents. Avoid choosing a curriculum on Hard alone.

**Packing.** Compare `native_queue.py --modes packed rust` on 864
fixed Native B games per lane using the queue's locked simulator,
six threads, two cohorts of 432 and 384 slots per cohort. Both modes
use CUDA inference. Each lane produced identical dispatch and score
hashes across all six trials. Pool the two warm trials per mode with
the order reversed between trials.

| Lane | Packed decisions/s | Rust packing decisions/s | Change | Calls below 64 rows |
| --- | ---: | ---: | ---: | ---: |
| Scratch | 22,527 | 22,990 | +2.1% | 1,044/2,283 |
| Imitation | 22,670 | 22,838 | +0.7% | 2,245/3,632 |

GPU upload volume was identical between packing methods. Prioritize
fuller batches and less transfer over additional packing work. These
rates include replay and inference on fixed actions. They exclude live
sampling, TypeScript verification, optimization and checkpointing.

### E102 · Reuse the TypeScript referees

Replay Native B rounds 0000 through 0003, alternating Scratch and
Imitation within each round. Run six local Bun processes with
`audit_speed.py`, reversing the order of the two treatments every
pair. Require the complete archived evidence in both modes. All
3,456 games matched, including 2,926,700 steps and 1,508,600
voluntary choices.

| Pairs | Fresh processes | Reused processes | Choices/s fresh → reused | Throughput gain |
| --- | ---: | ---: | ---: | ---: |
| All eight | 143.80 s | 121.35 s | 10,491 → 12,432 | 18.5% |
| Seven after launch | 127.31 s | 104.28 s | 10,439 → 12,744 | 22.1% |

The first persistent round took 0.57 s longer. All seven later
pairs were faster, with a median gain of 21.0%. Other CPU work ran
concurrently. These are isolated replay rates on Windows, with all
choices available immediately. Only the portion on the critical path
can save time with streaming and GPU training.

A separate deterministic CPU check ran four two-game updates from
the same Scratch checkpoint with two workers and two PPO epochs.
Choices, accepted hashes and outcomes, every model and optimizer
tensor and all other saved checkpoint fields agreed at every update.
Keep reuse opt-in until measured with live rollouts and updates.

### E103 · Critic targets and catalogue lookup on the retained 4090

**Terminal A.** Fork the earlier TypeScript Scratch branch at 131,072
games. Add 4,096 games per arm with 0% or 15% final outcome in the
ordinary-game critic target. Keep the actor advantages unchanged for
the first rollout. Compare the same 144 development deals for each
opponent and cluster paired differences by deal.

| Seat and opponent | Start | 0% | 15% | Change in points, paired 95% interval |
| --- | ---: | ---: | ---: | ---: |
| Corp vs Medium, Guarded and Past | 238/432 | 231/432 | 236/432 | +1.2 [−4.2, +6.5] |
| Runner vs Medium, Guarded and Past | 210/432 | 201/432 | 200/432 | −0.2 [−5.1, +4.7] |
| Corp vs Hard | 46/144 | 40/144 | 36/144 | −2.8 [−10.7, +5.2] |
| Runner vs Hard | 36/144 | 38/144 | 42/144 | +2.8 [−5.4, +11.0] |

Keep the default. Corp gained seven wins against Past and lost two
across the scripted opponents. Both seats ended below their starts
across the three transfer opponents. The result gives little reason
to scale this change alone.

**Catalogue B.** Use `catalogue_probe.py` on 128 audited training
games per lane. Replay the same ordered minibatches for one BF16
epoch. Average two warm trials in opposite orders. Each method
reproduced its own update exactly. Their final states differed.

| Lane | Updates | Dense | Embedding | Time saved | Top choice changes on separate histories |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scratch | 54 | 4.202 s | 2.868 s | 31.7% | Corp 0/3,615, Runner 1/8,090 |
| Imitation | 60 | 4.279 s | 3.101 s | 27.5% | Corp 0/4,308, Runner 3/7,216 |

Each model used its own recurrent state on 32 new games per lane.
All four changes were within one percentage point of the reference
top probability. The largest shift of any action probability was
1.05 points. These rates cover the update alone. Measure repeated
live rollouts and development wins before changing any locked recipe.

**Catalogue C wiring check.** Ran the four-way `native_trial.py`
comparison locally on CPU with the 245,760-game Scratch parent,
the 49,152-game Imitation evaluation rival, compact 6, two threads
and two Bun referees. Used the first and last registrations of each
of two rounds from `reuse-s`. Each arm produced 1,612 voluntary
decisions across 3,552 steps, with no disputes. Fresh and persistent
processes agreed byte for byte on both checkpoints within each arm.
Both indexing methods produced identical final tensors in CPU FP32
so only one model played the two-deal development smoke panel.
This checks scheduling and comparison logic only. BF16 on the GPU
can produce different policies, as seen on Catalogue B.

### E104 · Encounter timing and Duet A

The [encounter audit](../rust/README.md#e104--shared-timing-for-encounters-swaps-and-interrupted-draws)
extended private checks from 248 to 287 of the 369 printed listener
registrations. The Windows training release matched all 29,376 archived
local games, including 268 previous recoveries. The Linux release matched
all 3,024 Cloud A games from E100 under WSL, including seven recoveries.
Together these sets cover 27,160,206 steps and 14,494,121 policy inputs.
The Linux SHA-256 is
`f6467f325c60a3b256d17c42be3f0f2492567cfe2bf9040cc184eaf1a73a4a8c`.
The running GPU queue kept its original simulators.

Duet A compared pipelined and alternating execution on the rented 4090
using E75s, 384 slots and two rounds of 432 games per lane from the
131,072-game parents. Both rounds agreed exactly within each pair.
The comparison includes rollout, credit, staging, PPO and saves.

| Lane | Alternating | Pipelined | Time saved | Pipelined PPO | Pipelined decisions/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scratch | 96.75 s | 93.40 s | 3.5% | 52.64 s | 3,485 |
| Imitation | 89.99 s | 86.93 s | 3.4% | 48.54 s | 3,930 |

Including process startup, the pipelined lanes took 97.29 and 90.58
seconds. The independent verifier recovered five and six games respectively.
Replaying just these eleven replacements with E104 exposed four cases
outside the previous regression set. Two search installs and a turn-end
install need to suspend the parent through all install reactions. A fourth
case needs both Corp trash triggers while paying to end a run.

Each development panel used the same 144 openings per opponent. Transfer
combines Medium, Guarded and Past. Intervals describe paired changes in
percentage points, before any adjustment for multiple comparisons.

| Lane | Seat | Transfer wins before → after / 432 | Paired change (95%) | Hard wins before → after / 144 |
| --- | --- | --- | --- | --- |
| Scratch | Corp | 232 → 227 | −1.2 (−5.7 to +3.4) | 28 → 34 |
| Scratch | Runner | 169 → 191 | +5.1 (+0.2 to +10.0) | 26 → 23 |
| Imitation | Corp | 242 → 266 | +5.6 (+0.8 to +10.3) | 45 → 46 |
| Imitation | Runner | 216 → 200 | −3.7 (−8.3 to +0.9) | 37 → 30 |

Past accounts for 19 of Scratch Runner's 22 added wins. Neither lane
improved reliably against Hard. This short comparison tests scheduling
and gives no reason to select a stronger policy.

### E105 · Measure fresh recoveries separately from replay

Two CPU samples used frozen policies, 432 games per lane, both registered
lists and full timing. Each schedule included all 613 printed designs,
including currently banned cards. Registration counts a card even if
neither player drew it. No gradients, policy selection or confirmation
games were involved.

| Audit | Policy | Direct / 432 | Explicit stops | Disputes on completed games |
| --- | --- | ---: | ---: | ---: |
| E104 | Native C2 Scratch 0007 | 431 | 1 | 0 |
| E104 | Native C2 Imitation 0007 | 430 | 1 | 1 |
| E105 | Long F Scratch 245,760 | 431 | 1 | 0 |
| E105 | Long E Imitation 131,072 | 432 | 0 | 0 |

To reproduce, follow [fresh coverage](#measuring-fresh-native-coverage)
with the following arguments. E104 used the E104 Windows release and
E105 used the intermediate build after the first round of repairs.
For E105 use the two `native_trial.py --run-history --validate` compact
6 copies from the original full parents. The transfer checks policy
tensor equality and teacher-free ancestry. The deals and policies
changed together, so these counts cannot isolate an improvement rate.

| Audit | Deals | Rotation | Sampling seed | Windows SHA-256 |
| --- | --- | ---: | ---: | --- |
| E104 | audit-e104 | 104 | 2626 | `831b947f4f4e6894de3d7a5334c122dc80cf42441bd0da5368ba0f9ef0e5e151` |
| E105 | audit-e105 | 105 | 2627 | `1820e7081f44708dee545d9814b860d4f82c6a3d192363cde0ef7c990b6b8131` |

The E104 lanes encountered the same interrupted install at different
steps of deal 420. The extra Imitation dispute was a net damage prompt
following meat damage. E105 Scratch stopped on deal 312 when Direct
Access suppressed the Corp's identity. The independent TypeScript
referee supplied the replacement games in each sample.

We also replayed the two primary Duet A rounds in each lane. Regenerate
the registration schedule with `policy_probe.ts --seed duet-a --rounds 2
--shards 1 --shard 0`, set 384 parallel games and use the compact 6
pass profile. The operator compared the schedule and choices against
its own TypeScript engine, including the ordered legal moves, observable
inputs, forced passes and outcome. Each of the 1,728 accepted games
agreed with the worker. The alternating mirrors are duplicates and
excluded from the count.

After the fixes, the release builds matched all 35,856 accepted
trajectories across 29,953,150 steps and 16,008,930 policy inputs.
These replays include the choices accepted after TypeScript recovery.
Only the original fresh samples estimate the frequency of recovery.

| Release | Replay inputs | Games | SHA-256 |
| --- | --- | ---: | --- |
| Windows | 21 local lane directories from E100 | 29,376 | `3e6e81cf84317db3d6697be5cf6c0aa0c0f5012fb55b2159c03fa9f21ca7b8dd` |
| Linux under WSL | Seven Cloud A rounds, four Duet A rounds, both fresh audits | 6,480 | `9e00372d0a9997d9eddc5e9e3dcbf3570a223021d75877f0115ea10684466cde` |

The separate [listener and random checks](../rust/README.md#e105--server-approach-tags-and-agenda-installs)
compare the expanded state and chance traces too. Catalogue C has the
new Linux executable staged for 1,728 games per arm in each lane.
Both starting policies matched the E105 audit inputs byte for byte.
This is a prepared experiment. The current cloud queue retains the
versions and schedules it started with.

Repeating the E100 paired replay on Windows kept the cost effectively
flat. Both builds matched the same 5,184 games, 4,382,497 steps and
2,274,017 policy inputs. We alternated the first build by round and
lane after warming both on Scratch round 7.

| Build | Replay seconds | Inputs/s | Games/s |
| --- | ---: | ---: | ---: |
| E104 | 21.913 | 103,777 | 236.6 |
| E105 | 21.853 | 104,062 | 237.2 |

The aggregate change was +0.27%, with a median of +0.19% over twelve
paired rounds. These are fixed-action replays. Measure potential savings
from fewer recoveries in live training with inference, auditing and PPO.

### E106 · Action attention and PPO submission

**Heads A.** Start each Scratch arm from the same 131,072-game parent,
transferred to manual compact 6 with forced passes. Run eight rounds
of 432 games using `--study scratch --seed heads-a --deals heads-a-dev`.
The first 432 accepted trajectories agree across all three arms.
Attention adds a trainable action residual. The no-mechanics arm sets
only the mechanics loss weight to zero. Neither changes the belief
loss. Keep the 49,152-game Imitation rival for evaluation only.

Each manual development panel uses the same 144 openings against
each opponent, sampling at temperature 0.6. The first two columns
combine Medium, Guarded and the frozen rival. Hard plays the same
openings against those three for the last row. All 3,456 candidate
games finished. The panels used the same control outcomes.

| Policy | Corp /432 | Runner /432 | Corp vs Hard /144 | Runner vs Hard /144 | Training games/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Control | 222 | 176 | 33 | 25 | 9.01 |
| Zero mechanics weight | 220 | 188 | 35 | 34 | 9.30 |
| Action attention | 236 | 188 | 32 | 32 | 9.04 |
| Matched Hard | 341 | 299 | 81 | 63 | |

Pool both seats within each deal to estimate paired changes from
control. Attention gained 3.01 percentage points across the three
transfer opponents (95% interval −0.67 to +6.69). Removing mechanics
gained 1.16 (−2.23 to +4.54). Against Hard the changes were +2.08
(−2.54 to +6.70) and +3.82 (−0.92 to +8.56), respectively. These
intervals measure opening variability in a single training trial.

Thirteen of the fourteen extra Corp wins with attention came against
Guarded. Both alternatives added twelve Runner wins across the transfer
opponents. Keep the control and replicate attention on new training
and development seeds before selecting it. No confirmation games
contributed to this comparison.

**Submit A.** Replay two BF16 PPO epochs on a fixed 128-game batch
per lane with `ppo_graph.py --submission --games 128 --epochs 2
--repeat 3`. After one warmup rotate the order of the three modes.
The table reports median warm seconds including setup. All 24 trials
matched the reference minibatch metrics, parameters, optimizer moments
and probe outputs exactly.

| Lane | Minibatches | Original | Preloaded | Queued | Original / queued |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scratch | 108 | 7.176 | 6.656 | 5.779 | 1.242× |
| Imitation | 120 | 7.228 | 6.552 | 5.948 | 1.215× |

The queued benchmark checks all clipped gradient norms after the
device finishes and discards the copy if any norm is invalid. A live
version must reject a bad update before any policy rollout or checkpoint
publication. Measure total audited games per hour including rollout,
recovery and saving before estimating training savings.

**Rate A design.** The last 16 full Scratch updates in Long F had
median second-epoch sampled behavior KL 0.00371 and 4.23% clipping.
The eight Cloud A Scratch rounds from the resulting 245,760-game
parent had medians 0.00049 and 0.26%. The optimizer reset and change
in timing windows confound that comparison. Test the learning rate
directly on the compact policy with the [paired Scratch rate trial](README.md#scratch-learning-rate).
Use 16 rounds per arm, the same full parent, `--seed rate-a --deals
rate-a-dev --run-history --packed-rollout --defer-hashes
--persistent-audit --slots 384 --workers 12 --threads 6 --games 144
--parallel 144`. Check the direct transfer loss, each arm's change
from transfer and the net difference from the full policy. Select on
both seats' transfer results and stability across seeds.

The CPU wiring check used the real parent and frozen rival, the first
and last registrations of two rounds from `reuse-s` and two development
deals. Both arms began with 718 voluntary decisions. Across both
rounds the control used 1,612 decisions and the higher rate used 1,929.
All eight training games passed without recovery. All six paired
comparisons completed. A separate interruption test using synthetic
inputs produced byte-identical resumed checkpoints and matching
second-epoch diagnostics. The smoke sample is too small for strength
inference.

**Audit E106.** Follow the E105 compact 6 protocol with the same
parents, `--deals audit-e106 --rotations 106 --seed 2628` and Windows
build `0057d139c1f184fd91bbbfbe3f577082fbbc77126e82f0dc902fb8c3336bec61`.
The 432 registrations per lane covered all 613 prints. Scratch finished
430 games directly and Imitation finished 431. Three explicit stops
required fresh TypeScript play. No finished games were disputed.
The [three fixes and listener coverage](../rust/README.md#e106--installed-text-paid-abilities-and-unleash)
were tested against these accepted games.

The local TypeScript referee independently checked the 10,368 accepted
Heads A games, 9,375,895 steps and 4,527,603 policy inputs. These include
46 replacements, five after disagreements. Pairing the arms produced
9,372 distinct combinations of round, deal, digest and length. On E105
one of the replacement games still stopped. Checking all games also
exposed two previously direct trajectories affected by the same bug.

| E106 release | Accepted games replayed | SHA-256 |
| --- | ---: | --- |
| Windows, 21 E100 lane directories | 29,376 | `fe3481d67b166bf0b29f6d2dce1ed623afd4bb148237d4778cded34081085fd0` |
| Linux under WSL, E105 Linux set plus Heads A and Audit E106 | 17,712 | `f3b8e79168742271b50e830f6092ba9e5c071b4cfa8159428cebc919057c64b9` |

All 47,088 matched, across 39,973,944 steps and 20,889,211 policy
inputs. Replay uses accepted actions and cannot estimate the cost of
recovering new games. Rate A passed local validation of 6,912 games
per arm with this Linux executable. The prepared package is separate
from the running queue.

**Queued PPO integration.** The optional [native implementation](README.md#queuing-audited-ppo-minibatches)
also checks the model and optimizer state after each epoch. On the CPU
Rate A smoke workload, compare the control with `--queued-ppo` using
`--resumable` on both. Both rounds matched on the individual choices,
audit records excluding elapsed times, epoch reports, model tensors,
AdamW state and random number generators. The only checkpoint difference
in these fields was the explicit treatment flag. Restarting the queued
arm at the first checkpoint reproduced its second round. Tests also
inject a nonfinite gradient and a bad final optimizer moment. Neither
can publish a checkpoint or start another rollout. Measure the cost of
these checks in a live GPU trial before enabling this by default.

**Adapt A.** Convert the frozen Long F Scratch parent at 245,760 games
to compact 6, then train it for eight full-timing rounds (3,456 games).
The retained 4090 took 335.66 seconds for training, including seven
replacement games, two after disagreements. The three development
panels added 596.07 seconds. Compare the original, directly converted
and adapted policies on the same 144 openings in each seat.

| Opponents | Seat | Full | Direct | Adapted | Adapted minus full, paired 95% interval in points |
| --- | --- | ---: | ---: | ---: | ---: |
| Medium, Guarded and frozen Past | Corp | 278/432 | 233/432 | 266/432 | −2.78 [−8.97, +3.41] |
| Medium, Guarded and frozen Past | Runner | 239/432 | 215/432 | 226/432 | −3.01 [−8.80, +2.78] |
| Hard | Corp | 56/144 | 36/144 | 55/144 | −0.69 [−10.64, +9.25] |
| Hard | Runner | 45/144 | 39/144 | 40/144 | −3.47 [−12.62, +5.67] |

The direct conversion cost 10.42 points as Corp and 5.56 as Runner
across the three transfer opponents. Adaptation recovered 7.64 and
2.55 points respectively. Neither seat cleared the prespecified
−5 point lower bound. A single seed leaves uncertainty about both
optimization and representation. Keep the full parent as the benchmark.
Use Rate A to measure recovery speed, with confirmation deals reserved.

**Submit B design.** The [paired whole-job test](README.md#queuing-audited-ppo-minibatches)
is staged separately with the later Linux build that also passed the
Adapt A transcripts. Each lane uses one new 432-game round with all
613 prints, repeated four times from its own full parent. Keep the
original worker as control. On the smaller two-round CPU smoke workload
the four invocations agreed on all 3,552 steps, 1,612 voluntary decisions
and both saved updates per invocation. The tiny CPU batch ran concurrently
with replay work. Its elapsed time cannot establish GPU savings.

**Adapt A replay and cost.** We independently refereed all 3,456
accepted games on the operator with `trial_replay.py` (job `adapt-a`,
archive SHA-256 `1cbd44fca35cde8265d9de4f53fed7160f773920e6054185db01107123c8342c`).
This adds 2,702,091 steps and 1,391,963 policy inputs to the E106
regression set. Of those inputs, 1,226,912 required choosing among
multiple options. Five of the seven replacements already replayed
directly on the first E106 build. The [follow-up](../rust/README.md#e106-follow-up--interrupted-ice-and-standalone-subroutines)
addresses the last two, including a silent strength discrepancy.

The final E106 follow-up matched 50,544 accepted games, 42,676,035
steps and 22,281,174 policy inputs. Windows replayed 29,376 games
(`3d8eac9ab3f959c1e90261cd6d20bbb3dc00076818ec6ffd28ac88d39f00de44`).
Linux under WSL replayed 21,168 including Adapt A
(`ace1862fb7947d532e5ecc4ea8e212d5bafa6a220a58a65973a3874560f97e5c`).
These are development regressions. The binaries frozen into existing
queue packages remain unchanged. A separate 1,024-game random sample
exposed one explicit stop before the final repair. Repeating those
seeds after the fix matched all 677,012 menus and observation tensors.

Repeat E105's twelve paired rounds on the same machine, with a warmup
per binary and alternating order. Across the same 5,184 games, E105
took 22.070 s (103,036 inputs/s) and the follow-up took 22.112 s
(102,841 inputs/s). Throughput changed by −0.19% overall and −0.14%
at the median pair. This measures fixed-action CPU replay. The next
test for savings is fresh audited games per hour including any recovery.

### E107 · Reaction coverage and credit assignment

**Critic A.** Scale the value gradient into the shared network by
one quarter, keeping the value head's own training intact. Each pair
started with identical trajectories. Scratch started at 245,760 games
and trained for another 8,192 per arm. Imitation started at 131,072
and trained for 2,048 per arm. Transfer combines Medium, Guarded and
the frozen Past rival on 144 common development openings. Report Hard
separately. Changes are in percentage points and intervals are paired
by opening.

| Lineage | Seat | Opponent | Control | Quarter | Change (95% interval) |
| --- | --- | --- | ---: | ---: | ---: |
| Scratch | Corp | Transfer | 301/432 | 286/432 | −3.5 (−8.4 to +1.5) |
| Scratch | Runner | Transfer | 267/432 | 280/432 | +3.0 (−2.4 to +8.4) |
| Scratch | Corp | Hard | 60/144 | 62/144 | +1.4 (−7.9 to +10.6) |
| Scratch | Runner | Hard | 53/144 | 63/144 | +6.9 (−2.6 to +16.5) |
| Imitation | Corp | Transfer | 275/432 | 274/432 | −0.2 (−4.1 to +3.7) |
| Imitation | Runner | Transfer | 260/432 | 267/432 | +1.6 (−3.3 to +6.5) |
| Imitation | Corp | Hard | 62/144 | 54/144 | −5.6 (−12.2 to +1.1) |
| Imitation | Runner | Hard | 49/144 | 47/144 | −1.4 (−8.1 to +5.3) |

Retain full critic sharing. The Runner transfer estimate is positive
in both branches, but Corp moves the other way. The largest Hard
gain does not repeat in Imitation. Every interval crosses zero.
The different budgets also preclude a direct comparison of learning
rates across the two branches.

**Clock A.** The [actor credit experiment](README.md#credit-across-nearly-forced-decisions)
uses the frozen distribution over legal choices to vary how far future
results propagate. Reconstruct the first Native C2 round in FP32 with
`seat_grad.frozen_sample`, 12 archived games per branch and seed 17.
Among Runner decisions outside the main action phase, a single option
had probability at least 99% on 16.3% of 2,078 Scratch decisions and
78.7% of 2,075 Imitation decisions. Exclude forced prompts.

For each main action, measure the coefficient on the next main action
or terminal result after multiplying through intervening decisions.
For spans of at least five voluntary choices including the first,
the mean coefficient rose from 0.168 to 0.567 for Scratch (173 spans)
and 0.142 to 0.775 for Imitation (161 spans). The RMS of raw Runner
advantages also rose from 0.099 to 0.156 and from 0.104 to 0.186.
That makes higher variance and larger policy updates important risks.
These are within-trajectory diagnostics on a small sample.

The CPU integration test used the first and last games from two
rounds of `clock-e107-smoke` and a two-opening development panel.
Both Scratch arms agreed on the first accepted rollout, baseline
credit and recurrent state. The second rollout diverged after the
first update. All eight games passed the independent referee directly.
Synthetic interruption tests reproduced uninterrupted checkpoint
hashes in both lineages after restoring the partial archive.

The staged Linux jobs use 3,456 games per arm and the same schedule
in both branches. Input SHA-256 is
`8e721fc5a051da65243f2733ab65d7ef908fc379abd299cb02711ceb61297d30`.
The validated schedule digest is
`927bf99f9d673e36c4839d963575a0a1d54f47ec2a12667923df4fa48d33e3e4`.
Compare seat-specific transfer gains per training hour and per
voluntary decision on common deals, checking each opponent, KL and
clipping. Require replication before scaling. Keep both branches'
weights separate. The CPU check says nothing about playing strength.

**Fresh audit.** Repeat E105 with compact 6, the same full parents,
`--deals audit-e107 --rotations 107 --seed 2629` and the E106 follow-up
binary. The two 432-game schedules cover all 613 prints. Scratch ran
429 games directly and recovered two explicit stops and one mismatch.
Imitation ran 431 directly and recovered one mismatch. TypeScript
verified all 674,721 steps and 373,266 policy inputs, including the
four replacement transcripts. Keep the independent audit enabled.

| Lane | Deal | Original difference |
| --- | ---: | --- |
| Scratch | 243 | A breaker omitted its attachment in the payment focus. Returning it later stopped the run. |
| Scratch | 394 | A sacrifice offer interrupted a rez during an agenda search. |
| Scratch | 412 | A facedown event trashed with its host failed to trigger the first event draw. |
| Imitation | 372 | A rez during run end purged counters after the attack had ended. |

Replayed both frozen policies with E107d on CPU, using the same deal
schedules and action RNG. Both completed 432/432 directly. All 864
choice sequences and TypeScript audit records matched the earlier
accepted results exactly, including the four recovered games. Combined
with the historical regression suite this supports moving this build
into a new comparison. It does not establish exhaustive rules coverage.

**Simulator cost.** Four worker threads, one warmup per build, alternating
order across twelve matched 432-game blocks from native-b, both lanes,
rounds 0 through 5. E106j took 22.08 s and E107d took 22.28 s for
2,274,017 inputs and 4,382,497 steps each (102,992 vs 102,066 inputs/s,
235 vs 233 games/s). Median paired speed ratio 0.992. A repeat during
the CPU audit gave 0.998. Treat speed as essentially unchanged. This
times fixed-action replay only and excludes inference, audit and PPO.

**Reuse A recovery.** The previous E97a build stopped before the first
Scratch update. Replaying the downloaded choices reproduced the failure
on step 1,065 of deal 272 (Beatriz with no credits against Earth Station)
and the earlier unsupported step 123 of deal 176 (Ob replacing Azef
while paying the scoring cost). The original and current TypeScript
oracles produced byte-identical prefixes. E107d matched all 1,188
recorded steps. The frozen Reuse trainer also completed two CPU PPO
epochs on the first four deals with 3,103 audited steps and no repairs.
These are compatibility checks. Discard the incomplete round entirely.

Both lanes were still unstarted in R2. Use E107d and audited rejection
recovery for all four Reuse arms, archive scope
`d3b89f7de5a707d6f0de49ddfcbb73ed45cff2ba56561395563059d1103cd687`.
Keep Index B on its original build and keep the original 21 completed
jobs. See [same-worker repair](CLOUD.md#repair-on-the-same-on-demand-instance).

### E108 · Verify trash ordering through full policy trajectories

The first audit with all 15 trash registrations found private reaction
differences in 49 of 264 random games. These were the first 132 games
from each of two streams. A reaction difference can precede a visible
input difference. The [expanded audit](../rust/README.md#e108--trash-receipts-and-access-limits)
now matches both streams through 512 games apiece, plus 940 scenarios
and a complete 432-game Scratch rollout. The private tape stays offline.

The ordinary E108k binaries replayed every accepted action against the
archived TypeScript digests, including the eight control rounds in the
second Reuse A Scratch backup. Across the two partitions, 54,864 games,
24,020,462 neural inputs and 46,036,772 steps matched. This tests the
recorded paths. It does not test paths discarded during recovery.

| Partition | Games | Executable SHA-256 |
| --- | ---: | --- |
| Windows | 29,376 | `3a1eab9481a8fb7f743c2da9f778ee1c323ed2e2aa2081f5615117a09d0f943d` |
| Linux under WSL | 25,488 | `15402a2129f932a388b7715ce056d13615859ceaa049b867eb5a8be00c87bfd7` |

**Live comparison.** The retained 4090 resumed with E107d. The third
verified backup covered the first 16 control rounds, 6,912 games and
5,462,910 steps. Rust completed 6,905 directly. Six disputes and one
explicit rejection triggered TypeScript recovery before optimization.
Training took 677.0 s (10.21 games/s and 3,642 voluntary decisions/s,
peak 6,749 MiB allocated). These timings include updates and saves but
exclude strength panels, backup transfers and provisioning. Keep the
matched comparison on its frozen build. Test simulator changes offline.

Repeating the E107 alternating fixed-action benchmark gave 24.72 s
for E107d and 24.28 s for E108k (91,980 vs 93,675 inputs/s, median
paired speed ratio 1.020). Other test work shared the CPU. This small
difference is inconclusive and says nothing about GPU training speed.

### E109 · Test rejected paths independently of accepted replays

**Where the training time went.** Reuse A Scratch control ran 2,465,832
voluntary decisions. Of 677.0 s, PPO used 385.3 s, rollout used 242.0 s,
credit assignment 29.8 s, staging 18.8 s and saves 1.0 s. The 55.5 s
of referee wait and 9.9 s of recovery are already inside rollout.
Removing recovery alone would save at most 1.5% here. The first paired
test for reducing PPO work is Reuse A. Compare training time and
transfer on the same development deals before changing defaults.

Across 6,912 games the median length was 775 steps. The 99th percentile
was 1,663 and the maximum was 3,226. The 24,000-step safety stop did
not affect this arm. A step includes forced passes.

**Lost paths.** For the six disputes, replay the original
`.disputed.json` sequence using the TypeScript policy probe with
`--listeners`. Limit illegal continuations to the last legal prefix
with `--prefix-steps`. For the rejected action use the original
`.provisional.json` choices through the rejection itself. Do not
substitute the replacement trajectory in either check. E109c matched
all 5,794 available steps, including the two complete games with a
digest disagreement. A prefix cannot establish a terminal result.

| Round | Deal | Steps compared | First issue |
| ---: | ---: | ---: | --- |
| 5 | 272 | 1,030 | Missed pass after derez, resolved in E108 |
| 8 | 330 | 550 | Skipped private program search |
| 10 | 85 | 551 | HQ trash order before hiding Archives |
| 11 | 135 | 653 | Shuffled the agenda before install reactions |
| 11 | 254 | 1,312 | Card order during replacement payment |
| 12 | 343 | 827 | Rejected identity blanking with a modified win goal |
| 15 | 420 | 871 | Same skipped private search |

**Fresh development check.** With the same frozen CPU policies as E107,
use E108k, `--deals audit-e109 --rotations 109 --seed 2663` in
`native_coverage.py`. Both policies finished 432/432 directly. Their
registered deck pairs span all 613 prints. Scratch produced 335,226
steps and 148,485 voluntary decisions. Imitation produced 313,751 steps
and 166,237 voluntary decisions. These are self-play audits. No weights
were updated and no strength claim follows from them.

The final E109d build also matched the stored TypeScript evidence for
those games by fixed-action replay. Including the E108 regression set
and the rest of Reuse A Scratch control, 59,184 games, 25,832,019
policy inputs and 49,462,643 steps agreed. No stop or disagreement
occurred on accepted trajectories. The first 432-game control rollout
was also expanded locally with the private listener tape. Count it
only once. Keep the original simulator pinned in the live experiment.

| E109d partition | Games | Executable SHA-256 |
| --- | ---: | --- |
| Windows including fresh deals | 30,240 | `d18a3d162a5a3d81522205acaeb0c27dcb5aac9916d132c69b0513d7912abc9c` |
| Linux under WSL | 28,944 | `5a95e3720a2d44fbcc1b83baaf68e9406a540e164a140cbf98de33b5fa5c2ce2` |

### E110 · Reuse A Scratch on the retained RTX 4090

Both arms started from the same teacher-free Scratch model at 245,760
games. Round zero agreed on the actions, behavior digest and referee
output across 432 games and 142,940 voluntary decisions. Each arm
trained on 16 rounds of 432 games using E107d. The completed bundle
SHA-256 is `898662564d08aa02744a08c8cb54d2efa900ee4667c704b3bd4265730833ec34`.

| Passes per rollout | Training wall | PPO | Voluntary decisions/s | Games/h | Hours per million at this rate |
| --- | ---: | ---: | ---: | ---: | ---: |
| Two | 682.13 s | 385.34 s | 3,615 | 36,478 | 27.41 |
| One | 464.90 s | 187.24 s | 5,237 | 53,523 | 18.68 |

Wall time includes trainer overhead as well as the iterations in E109.
It excludes the four TypeScript development panels (808.46 s combined),
provisioning and archiving. Game length and opponent mix can change.
The following counts compare the same 144 openings. Transfer combines
Medium, Guarded and the reserved Past rival. Paired 95% intervals use
the opening as the unit. Changes are one pass minus two in percentage
points. The preselected early control uses 12 rounds (5,184 games,
507.74 iteration seconds) against 460.60 iteration seconds for one pass.

| Seat and opponent | Initial | Two early | Two final | One final | vs two final | vs two early |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp transfer /432 | 249 | 289 | 296 | 280 | −3.7 [−8.2, +0.8] | −2.1 [−7.0, +2.8] |
| Runner transfer /432 | 201 | 231 | 242 | 216 | −6.0 [−11.7, −0.3] | −3.5 [−8.6, +1.7] |
| Corp Hard /144 | 36 | 49 | 57 | 50 | −4.9 [−14.8, +5.1] | +0.7 [−8.7, +10.1] |
| Runner Hard /144 | 33 | 38 | 46 | 43 | −2.1 [−9.2, +5.0] | +3.5 [−3.9, +10.8] |

Keep two passes as the learning baseline. One pass increased games
per hour by 46.7%, but it gave up 26 Runner transfer wins at the same
game count. Seventeen of those came against Guarded. All four shorter
control comparisons include zero, and the time budgets differ by about
10%. The intervals describe variation across deals in a single training
pair. Keep the shorter training setting available for further trials
at equal time. The independent confirmation deals remain unused.

**Recovery check.** The pinned one-pass arm replaced three games. The
first (round 6, deal 211) was another private program search. Round 12,
deal 183 stopped while resolving a rez outside a run. Round 15, deal
334 skipped World Tree's private search before access. E110d matched
all three original prefixes (1,351, 810 and 849 steps) and all seven
from control. On the rejected rez, also extend the original TypeScript
path through step 850 with three replies to Ob. Declining, searching
without installing and installing a Grid all matched. These extensions
are diagnostic and excluded from training.

**Checkpoint cadence.** The six verified Scratch snapshots contained
1, 8, 16, 17, 29 and 32 completed updates. The longest interval between
publications was 498 s. At one observation all 32 updates were present
on the worker while 29 were committed in R2. A four-minute interval
before the next eligible upload does not bound lost work. Packing,
transfer, full readback and pruning also take time. The complete bundle
was 935 MB. Prefer transferring only newly committed rounds in future
larger runs, while retaining the manifest and verified restore checks.

On the operator, recomputing the 40 comparisons from the 16 archived
panel files reproduced every count and paired interval. Each panel had
2,160 games including shared controls. An R2 listing after publication
contained only the markers and corresponding payloads for generations
4–6. All three matched their stored sizes and ETags.

**Ordinary release replay.** Both arms add 13,824 accepted games to
the pre-Reuse archive. Counting the 864 fresh E109 games once, E110e
replayed 66,096 games with 28,623,998 policy inputs and 54,909,990
steps against stored TypeScript digests. No stops or discrepancies.
The E110d audit build also passed the 944 scenarios, 1,024 random
games and expanded 432-game cloud rollout from E109. These extra
checks are separate from the fixed-action replay total.

| E110e partition | Games | Executable SHA-256 |
| --- | ---: | --- |
| Windows | 29,376 | `19620dbff0fd31906a14af061069fbb196182041c3b1d7659c30f745ce2585dd` |
| Linux under WSL | 36,720 | `99b356cc45c9c657722950002215ebb78048f7bdd8d8259ab6d60ef8f3e776a5` |

After warmup, alternating the two Windows builds over the first six
native-b blocks in each lane with four threads gave 206.7 games/s on
E107d and 204.1 on E110e (90.7k and 89.5k policy inputs/s). Each
replayed the same 5,184 games and 4,382,497 steps. Block timings varied
under concurrent CPU work, so this small difference is inconclusive.
These rates exclude neural inference, independent verification and PPO.

### E111 · Reproduce the original Imitation stops

The first four Reuse A Imitation control rounds on E107d contained
1,728 games and 1,282,001 steps. Three games needed full TypeScript
replacement before PPO, all during the first two rounds. There were
no disputes on completed games. Recovery took 4.19 s out of 170.56 s
of training iterations. The matched experiment keeps E107d throughout.

The first published bundle, SHA-256
`4fbceb65180b3e0ff58e64206594fbdb1b9db66c20e94a3b25350811b223ef83`,
contains all three rejected paths. Follow the E109 procedure on their
original choices. E111a matched the recorded states, ordered actions
and policy inputs through all 1,460 available decisions.

| Round | Deal | Prefix | What interrupted play |
| ---: | ---: | ---: | --- |
| 0 | 46 | 704 | Starlit Knight had 2 printed rows and 63 granted by tags. |
| 0 | 208 | 623 | Trashing the accessed Ganked! prompted Ob before the forced encounter. |
| 1 | 214 | 133 | World Tree trashed its host Muse during the successful-run window. |

The original tapes stop mid-game. Extend each using the TypeScript
oracle, asserting the complete prefix before comparing the new moves.
Use `randomChoice(seed, step, actions)` after the prefix except for
the explicit choices below. The first matched to the end at 1,146
steps. Accepting and declining Ob in the second gave two complete
matches of 1,039 and 845 steps. For the third, a decline and an
install matched 175 steps each. A sampled continuation agreed through
its terminal state at 593 steps. The extra branches test the simulator
only. They do not enter PPO or the game count.

**Coverage.** E111a passed all 944 reaction scenarios (69,031
decisions). All 350 instrumented registrations matched and fired.
The 19 other registrations in 15 event types still lack that direct
check. The expanded random and cloud tapes also matched all states,
menus and policy inputs (1,024 games with 671,394 decisions and 432
games with 325,974 decisions respectively).

**Release replay.** Add the first two Imitation control rounds to the
E110 archive. E111b reproduced all 66,960 accepted games, 29,009,284
policy inputs and 55,544,128 steps without a stop or mismatch. This
compares the fixed actions, input digests, step and pass counts and
winners. The expanded checks above also exercise internal state and
listeners. Neither test estimates the recovery rate on unseen deals.

| E111b partition | Games | Executable SHA-256 |
| --- | ---: | --- |
| Windows | 29,376 | `2733b91d4790decf1b54a9d47d404b2ae584d986564ca59dfbd83e0acdb46a82` |
| Linux under WSL | 37,584 | `2bbaf0494317d89ca07edb0356fc91a91c49dedec0b0070e84b3dff652749e35` |

### E112 · PPO catalogue padding

**Index B on an RTX 4090.** Each lane collected the first 128 deals
of Native C2 round 0 with E97a and compact 6 forced passes. TypeScript
verified all 256 games without repairs. Each trial reset the model,
AdamW and shuffle seed (17) and reused that lane's trajectories.
Times include resident staging and two BF16 PPO epochs (batch 1,024,
length 16). After one cold pass, the benchmark ran all six variants
in reverse order and then forward. The table gives median warm seconds and
dense time divided by padded time from the R2-verified Index B logs.

| Lane | Policy inputs | Dense | Padding | Speedup |
| --- | ---: | ---: | ---: | ---: |
| Scratch | 52,468 | 7.415 s | 5.854 s | 1.27x |
| Imitation | 58,859 | 7.864 s | 6.103 s | 1.29x |

Padding was the only alternative that matched dense in all three
trials per lane. Epoch metrics and state hashes agreed. Maximum absolute
differences in parameters, optimizer tensors and the fixed FP32
policy and value probe were zero. Embedding alone reached 1.50x and
1.51x but changed the probe by up to 0.00159 and 0.01738 respectively.
All three variants sharing registration rows also changed results.

**Two consecutive CPU rounds.** Start each lane from its Native C2
`0007.pt` with fresh AdamW. Compare dense with `--catalogue-padding`
on E111b, seed 17, learning rate 3e-6 and two epochs per round.
Use resident PPO, packed rollouts, entropy 0.003 and KL penalty 0.2.
Use `policy_probe.ts --seed pad112-fresh --rounds 2 --shards 1 --shard 0`
and keep the first two Standard pairs and last two lessons in each
round, with four parallel games. All 32 streamed TypeScript checks
passed without recovery. Across 16 matched pairs, each arm had
12,660 steps including 4,992 automatic passes. All 7,668 accepted
action indices, outcomes, rollout and behavior hashes and PPO metrics
matched. At all four round boundaries, all 104 model and 300 optimizer
tensors were byte-identical. Checkpoint metadata recorded the flag.

Whole CPU iterations summed to 25.59 s dense versus 24.20 s padded
for Scratch and 26.75 s versus 35.24 s for Imitation. The unchanged
Imitation rollout also slowed, from 8.88 s to 12.49 s. This single
CPU comparison checks parity. The GPU replay excludes rollout, audit
and saving, and never uses updated weights to choose another action.
End-to-end GPU throughput and playing strength remain unmeasured.

### E112 · Reuse A Imitation and Submit B

**Reuse A.** The verified Imitation archive has SHA-256
`d02798703d90fb29912a4c66e10e73de022eb34ea3a630067c9a21bf885e91aa`.
Recomputing all 40 comparisons from the 16 development logs agreed
with the report. Both arms made the same 170,146 initial decisions.
Four rounds of 432 games took 174.63 s with two PPO passes and
121.29 s with one (35,624 and 51,289 games/h). The four 2,160-game
TypeScript panels took another 720.76 s combined, including controls.
Pair by opening across the same 144 deals. Transfer pools Medium,
Guarded and Past. The last column compares one pass to two at equal
games, in percentage points.

| Seat and opponents | Initial | Two passes | One pass | Paired difference and 95% interval |
| --- | ---: | ---: | ---: | ---: |
| Corp transfer /432 | 261 | 270 | 273 | +0.7 [−4.4, +5.8] |
| Runner transfer /432 | 222 | 221 | 214 | −1.6 [−7.0, +3.8] |
| Corp Hard /144 | 44 | 53 | 46 | −4.9 [−12.7, +2.9] |
| Runner Hard /144 | 40 | 35 | 37 | +1.4 [−6.6, +9.3] |

Using the nearer iteration time instead (three control rounds in
126.82 s versus four single-pass rounds in 117.59 s), Corp against
Hard fell from 59 wins to 46 (−9.0 points [−16.7, −1.3]). This
compares different game counts in one training pair. Keep the
two-pass default while testing learning per hour on fresh deals.

**Submit B.** The on-demand 4090 ran baseline, queued, queued and
baseline on identical 432-game inputs per lane with E111b. The
harness checked action prefixes, PPO metrics, weights and optimizer
state against the first run. Scratch needed no recovery. In each
Imitation run the referee replaced the same disputed deal 280
(step 499) before training. Baseline time divided by queued time
was 1.048 and 1.053 for PPO, falling to 1.025 and 1.030 for the
whole process in Scratch and Imitation respectively. These are
two repetitions per arm, with no playing-strength comparison.

| Verified archive | SHA-256 |
| --- | --- |
| submit-b-scratch | `a7e0ffa2de0dca16487d5e78cc0649e95cc30ed31f07eec1ceb1bba6e5e1008f` |
| submit-b-imitation | `23ed57a85c13766c6f574106257918122a879972851d6cc9d7f97d14eb160319` |

### E112 · Full listener coverage

The [Rust suite](../rust/README.md#e112--listener-coverage-and-interrupted-payments)
now covers the remaining 19 printed listeners across 15 events. E112a
(`375784e486a5a98d12b9f68c4aa74750530bcf69ca3aa1b94d46c116c9bee899`)
passed all 974 TypeScript scenarios with 70,682 decisions, 71,656
states and 2,509 reaction windows. All 369 registered listeners
matched and fired. The ordering checks cover 243 distinct pairs in
both orders and 13 same-card pairs. The suite fails on an uncovered
registration. This covers each registration individually. Multiple
Saci effects during a derez payment can still require recovery.

Regenerating 81 archived tapes preserved the original rows after
accounting for the private audit fields and format version. E112a
matched every transition, ordered menu and policy input in 1,024
complete random games (671,394 steps, 15,358 windows), 432 complete
cloud Scratch games (325,974 steps, 8,348 windows) and the available
steps in 31 diagnostic inputs, including prefixes and continuations.

The ordinary E112b build replayed the E111 accepted corpus with zero
unsupported or mismatched games across 66,960 games, 55,544,128 steps
and 29,009,284 policy inputs. This retrospective test excludes the
new Submit B rollout. Keep the independent TypeScript referee before
each PPO update.

| E112b partition | Games | Executable SHA-256 |
| --- | ---: | --- |
| Windows | 29,376 | `620153a9d95b46214bd2d683fdce66177b6b670ff007c98a1edcf9d01098dd77` |
| Linux under WSL | 37,584 | `f06181b6119f2eb193cd7a5ca9e771c8c79146f6921bf0b3b15f0083c1cf2b15` |

### E113 · Replay the Submit B disagreement

All four Imitation repetitions disputed the same game, deal 280.
The first invalid reply at step 499 followed a state divergence at
step 483. The Runner hosted a rezzed AMAZE on Cupellation, then stole
an agenda. Rust granted two tags and a Reality Plus choice. The
TypeScript listener trace had neither. Rust had cached the upgrade at
breach entry. The shared registry now retains a snapshot when the
Runner actually trashes an eligible accessed root. Run end also
checks the sources still active at the attacked server.

The corrected audit build matched the 499-step prefix and the complete
742-step accepted trajectory, including the private listener trace.
The expanded suite passed 975 scenarios and 70,722 decisions, with all
369 registrations exercised. All four arms in each lane had identical
accepted actions and referee records. One Linux release replay per
lane using `f472749741e3d69a28e1cab463174c42276931f38c6d53d95045b03bc2f34ce0`
matched every recorded digest, outcome and step count. Scratch had
432 games and 332,810 steps. Imitation had 432 games and 315,104 steps.
These are replays of accepted games. The running E111b comparison
continues with its frozen simulator and TypeScript recovery.

### E114 · Clock A Scratch

The uncertainty clock lost transfer wins in both seats. Each arm
started from the same compact 6-pass transfer of Scratch at 245,760
and trained for eight matched rounds of 432 games. The first accepted
actions, referee results and baseline credit matched. On the treatment
trajectories the clock changed the sign of 20.8% of Runner advantages
and raised their RMS from 0.103 to 0.195. Peak epoch KL rose from
0.000719 to 0.000792 and peak clipping from 0.51% to 0.58%.

Recomputed from 144 matched `clock-a-dev` deals per opponent at
temperature 0.6, with identical controls and no caps. Each cell gives
control → uncertainty wins and the paired change in percentage points
with a deal-clustered 95% interval. Transfer combines Medium, Guarded
and Past. The intervals cover deal variation for one training seed.

| Opponent | Corp | Runner |
| --- | --- | --- |
| Medium | 82 → 77, −3.47 [−10.28, +3.33] | 64 → 55, −6.25 [−15.56, +3.06] |
| Guarded | 108 → 98, −6.94 [−13.82, −0.07] | 80 → 74, −4.17 [−11.62, +3.28] |
| Past | 89 → 86, −2.08 [−10.38, +6.22] | 84 → 85, +0.69 [−8.26, +9.65] |
| Transfer /432 | 279 → 261, −4.17 [−8.38, +0.05] | 228 → 214, −3.24 [−8.32, +1.84] |
| Hard | 50 → 56, +4.17 [−3.53, +11.86] | 42 → 40, −1.39 [−9.11, +6.33] |
| All four /576 | 329 → 317, −2.08 [−5.78, +1.61] | 270 → 254, −2.78 [−7.07, +1.52] |

One RTX 4090 took 256.58 s for control and 262.18 s for uncertainty,
including startup. Together that is **47,967 accepted games/h** and
4,630 voluntary decisions/s. Mean seconds per 432-game round were
8.48 native sampling, 1.63 remaining audit, 0.02 recovery, 1.24 credit,
0.85 staging, 19.81 for two PPO epochs and 0.03 saving. At the same
decision density, 100,000 games/h requires 15.55 s per round including
startup amortization, or 9,651 voluntary decisions/s (2.08×).
PPO alone exceeded that time budget.

Including both development panels (144.67 and 102.87 s), about 97 s
from receipt of the final log to archive publication and 5 s of other
overhead, the job took 868.35 s, **28,656 accepted games/h** (3.49×
to target). Two earlier backups overlapped the job. One control game
needed recovery. `trial_replay.py` verified all 6,912 accepted games
from archive SHA-256
`af0942e4d7c2846548b01d3049f2dd3754bb0cd0ddb3a0558db84f6af78c900d`.
E113b Linux matched all 16 transcripts, 5,333,674 steps and 2,728,736
policy observations.

### E114 · Clock A Imitation

Transfer rose by six Corp wins and twelve Runner wins, with eight of
the Runner gains against Past. Corp lost nine wins against Hard.
Every paired interval includes zero. The gains reverse direction
from Scratch, so keep the standard clock pending replication.

Both arms started from Imitation at 131,072 transferred to compact
6-pass. The eight-round schedule, development deals, controls and
interval calculation were the same as for Scratch. There were no
caps. First-round actions, referee results and baseline credit matched
across arms. On the treatment trajectories the clock changed the sign
of 25.8% of Runner advantages and raised their RMS from 0.105 to 0.237.
Peak epoch KL rose from 0.000770 to 0.000822 and peak clipping from
0.80% to 0.88%.

| Opponent | Corp | Runner |
| --- | --- | --- |
| Medium | 84 → 88, +2.78 [−4.94, +10.49] | 63 → 66, +2.08 [−7.07, +11.24] |
| Guarded | 103 → 107, +2.78 [−5.17, +10.73] | 84 → 85, +0.69 [−7.61, +9.00] |
| Past | 90 → 88, −1.39 [−10.65, +7.87] | 73 → 81, +5.56 [−4.25, +15.36] |
| Transfer /432 | 277 → 283, +1.39 [−4.26, +7.03] | 220 → 232, +2.78 [−2.19, +7.74] |
| Hard | 54 → 45, −6.25 [−15.15, +2.65] | 38 → 40, +1.39 [−6.33, +9.11] |
| All four /576 | 331 → 328, −0.52 [−5.31, +4.27] | 258 → 272, +2.43 [−1.92, +6.79] |

The same RTX 4090 took 277.03 s for control and 286.42 s for uncertainty,
or **44,162 accepted games/h** and 5,045 voluntary decisions/s combined.
Mean seconds per round were 9.40 native sampling, 1.40 remaining audit,
1.49 credit, 1.02 staging, 21.52 for two PPO epochs and 0.03 saving.
At this decision density, 100,000 games/h requires 11,424 voluntary
decisions/s (2.26×). Including evaluation (102.28 and 102.18 s), about
84 s from final log receipt to archive publication and 7 s of other
overhead, the job took 858.25 s, **28,993 accepted games/h** (3.45×
to target). Two earlier backups overlapped the job.
All 6,912 games passed the referee without recovery. Archive SHA-256
`63720939145dfb4b109952e39edbf5822ac7679355d3019ae9411c895b6c907a`.
Independent TypeScript replay verified the same 6,912 games. The
[updated Rust release](../rust/README.md#e115--ordered-reactions-during-derez)
matched all 5,266,278 steps and 3,204,686 policy observations and
also matched the entire accepted Scratch archive.

### E115 · Scratch allocation

Pause new Imitation training at Clock A. Keep the archived weights and
evaluation-only Past rival. The histories differ in budget and recipe.
The next [Scratch studies](architecture.md) measure how quickly
teacher-free self-play improves general play at fixed training cost.
Use concurrent identical Scratch padding benchmarks for the new host,
then run independent Critic B and C replications. Each GPU runs both
gradient shares on its own seed. Separate new algorithm results from
the effect of the hardware move.

### E115 · Repeated board projections

On the 3,456 Clock A Scratch control games, 95,704,812 of 124,475,141
live board rows per pass (76.89%) repeated within a single seat's
16-step history block. Both endpoints of a link stayed distinct.
Across both epochs, this removes 60.33% of the original 317,254,224
allocated rows before counting any avoided padding. In the first
round the inverse map reconstructed all 38,193,440 allocated slots
and their original links from 6,795,228 projections including dummy
rows. The 4,187,130 action pointers to duplicate rows in the full
pass still require their exact original slots.

The first timing check used the [board benchmark](README.md#measuring-repeated-board-processing)
on CPU with eight newly audited games from Native C2 Scratch, two epochs,
one warmup and one repeat in reverse order. There were 2,874 voluntary
decisions. Unrelated CPU work overlapped this diagnostic.

| Mode | Warm staging + PPO (s) | Dense time / mode time |
| --- | ---: | ---: |
| Dense | 14.213 | 1.00 |
| Catalogue padding | 14.982 | 0.95 |
| Registration prefix | 14.425 | 0.99 |
| Board reuse | 10.894 | 1.30 |
| Board reuse + padding | 11.105 | 1.28 |

Board reuse projected 149,834 of 881,072 allocated rows across both
passes. The maximum absolute FP32 changes were 2.42e−7 in parameters,
3.03e−9 in optimizer state and 7.75e−7 in fixed probe outputs. Padding
alone reproduced the original update exactly. Check BF16 on the target
GPU, staging on complete rounds and strength on fresh paired deals
before changing the training path.

For the first 432 Clock A Scratch control games, the optional Rust
layout builder matched every NumPy boundary, retained source and inverse
index across 14,614,760 live rows, of which it retained 3,397,447.
Single-thread CPU medians from three alternating warm trials after
a cold pair were 2.291 → 0.395 s for building the layout and
3.087 → 1.102 s for all resident staging. This test used accepted actions,
recorded board data, placeholder targets and 16-wide placeholder histories.
It measures CPU assembly only. The Linux library built for the paired
GPU test passed a separate block and pointer check.

### E116 · Rate A Scratch

Keep 3e−6 as the reference and replicate 1e−5. The larger step
helped both seats on transfer, but most of the Runner gain came from
Guarded. Both Hard point estimates fell. All four paired intervals
for higher versus control include zero.

Transfer the full 245,760-game teacher-free parent to compact 6-pass
and train two independent forks of that direct copy for 16 rounds
of 432 games with two PPO epochs. The first 149,884 voluntary choices,
behavior hashes, sampled actions and referee records matched. Evaluate
the parent, direct copy and both final checkpoints on the same 144
development openings per opponent with fixed controls. No games hit
the cap. Recomputing from the raw games reproduced all 60 paired
comparisons. Intervals cluster opponents within a deal for this one seed.

| Seat and opponent | Full | Direct | Control | Higher | Matched Hard | Higher − control, pp [95%] |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Corp vs Medium | 86 | 72 | 92 | 89 | 112 | |
| Corp vs Guarded | 92 | 92 | 104 | 109 | 124 | |
| Corp vs Past | 78 | 70 | 80 | 90 | 110 | |
| Corp transfer /432 | 256 | 234 | 276 | 288 | 346 | +2.78 [−2.19, +7.74] |
| Corp vs Hard | 45 | 43 | 53 | 46 | 89 | −4.86 [−13.99, +4.27] |
| Runner vs Medium | 64 | 49 | 69 | 66 | 85 | |
| Runner vs Guarded | 76 | 62 | 67 | 83 | 105 | |
| Runner vs Past | 79 | 69 | 82 | 87 | 95 | |
| Runner transfer /432 | 219 | 180 | 218 | 236 | 285 | +4.17 [−0.73, +9.06] |
| Runner vs Hard | 39 | 30 | 40 | 37 | 55 | −2.08 [−10.61, +6.44] |

Conversion alone cost the Runner 9.03 transfer points [−14.31, −3.75].
Relative to the full parent the higher-rate arm gained 7.41 points
[+1.25, +13.56] as Corp and 3.94 [−2.05, +9.92] as Runner. Leaving
out any one own or opposing family kept both transfer gains over
control positive. Median second-epoch behavior KL increased from
0.000404 to 0.000986 and clipping from 0.176% to 0.879%. Neither
escalated over the last four rounds.

The single 4090 trained on 13,824 accepted games and 5,014,225
voluntary decisions in 1,053.08 s, **47,258 games/h** or 4,762
decisions/s. Mean seconds per round were 8.673 native, 1.421 residual
audit, 0.175 recovery, 1.040 credit, 0.827 staging, 20.545 PPO and
0.032 saving. Including four panels and final archive publication,
the job took 1,784.47 s (**27,889 games/h**). Each arm recovered
two games before updating. The final verified R2 archive SHA-256 is
`2f6f1c48f857a4c243f3061509e31f6a72fabbb9273344d082fcebbb64795ba2`.

The [E116 Linux build](../rust/README.md#e116--reusing-a-printed-choice-outside-an-encounter)
subsequently matched every accepted deal, including the four recovered
during training. This is replay coverage. The training times above
still include recovery and independent verification.

### E117 · Dual GPU development

All five single-device jobs reached terminal R2 archives. The operator
restored and checked them, confirmed closure of the previous rental,
then acquired one on-demand host with two RTX 4090s and 32 effective
CPU threads. The daily estimate for continuous service at the accepted
rate includes both GPUs and 48 GB of disk.

| Component | USD/day |
| --- | ---: |
| Both GPUs and host | 16.64 |
| Vast disk | 1.39 |
| Transfer allowance | 2.50 |
| R2 allowance | 1.00 |
| **Total including allowances** | **21.53** |
| Margin under the $30 project limit | 8.47 |

The [rolling check](CLOUD.md#budget-and-the-migrated-comparison-queue)
also accounts for recent project rentals. These are reservations,
not a provider billing guarantee. The first dual queue compares
catalogue padding under concurrent load, then runs two independent
Scratch replications of the critic experiment. The next staging
benchmark compares NumPy and Rust assembly on the same archived
trajectories. Neither repeated replays nor evaluation games count
toward the target of 100,000 accepted games per GPU-hour.

### E118 · Grouping recurrent blocks by size

Reconstructing Rate A reproduced the original board and action
allocation counts for all 64 passes and the 32 saved post-round shuffle
states. Across both epochs per round, the control arm used 5.714 million
of 5.920 million time slots. There is more waste within a time step.
Only 30.129 million of 120.829 million action slots were live.

Keep each sequence of 16 steps intact, together with its recurrent
state. The original scheduler orders windows of 16 minibatches by
eight-action bands and then board size. The alternative sorts all
complete blocks in the pass by six-action bands and board size, then
shuffles complete groups. Both keep the original randomly selected
partial tail. NumPy's shallow Generator copy shares its random stream.
The alternative reproduces the old window draws and uses a separate
deep copy for the pass-wide permutation. Python Random copies already
have independent state.

| Rate A arm | Board slots, original → alternative | Action slots, original → alternative |
| --- | ---: | ---: |
| Control | 660,558,128 → 579,619,120 (−12.25%) | 120,829,440 → 101,096,960 (−16.33%) |
| Higher | 665,183,680 → 585,497,024 (−11.98%) | 122,336,016 → 101,932,816 (−16.68%) |

These are allocations on recorded games. Regrouping changes PPO
updates. For example, the fraction of complete control minibatches
with over 90% of blocks from one seat rose from 47.3% to 57.7%.
Require fresh transfer tests in each seat before adopting the schedule.
The default trainer retains the original order.

Use `index_bench.py RUN --iteration 0 --arms pass-six --epochs 2 --repeat 2`
with the original checkpoint, simulator and runtime. Repeat on a second
round. The benchmark times staging and learning with independent replay
before the first update. It discards the resulting weights. Compare
repeated trials within each arm for determinism, then compare wall times,
padding and probe drift across arms. Do not pool replayed games with
new training throughput.

Two CPU integration checks on eight games each from Native C2 rounds
0 and 1 did reproduce both arms independently. On these very short
passes, the new bands increased board padding. One warm run per arm
took 13.81 → 14.25 and 13.69 → 13.96 seconds. Maximum absolute
fixed-probe changes were 0.00190 and 0.00046. Full-size timing remains
necessary because these checks never reach a 16-minibatch window.

### E119 · Paired catalogue timing on two RTX 4090s

Run Scratch B and C concurrently on the same 432 openings, seed 17,
from the 245,760-game parent. Each GPU used 384 slots, six simulator
threads, 12 TypeScript validators, compact 6, forced passes and two
PPO epochs. In order, each device ran one dense, two padded and one
dense process. The padded mode spreads unused embedding lookups over
128 rows with detached gradients. These are repeated timing trials.
They supply 432 unique deals and no strength comparison.

| GPU and mode | Rollout s | Staging s | PPO s | Iteration s | Games/h | Voluntary choices/s | Games/h with startup |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| B, last dense | 16.21 | 5.11 | 25.16 | 48.38 | 32,146 | 3,061 | 29,376 |
| B, both padded | 16.21 | 3.64 | 19.79 | 41.47 | 37,498 | 3,571 | 33,896 |
| C, last dense | 16.04 | 5.06 | 23.94 | 46.88 | 33,176 | 3,159 | 30,347 |
| C, both padded | 16.06 | 3.67 | 19.72 | 41.29 | 37,669 | 3,587 | 34,080 |

Pool by total games over total seconds. Times for the two padded runs
are per iteration. The iteration includes rollout, verification,
recovery, credit, staging, learning and saving. The last column also
includes process startup. Neither clock includes panels or remote
backups. The first dense runs reached 23,969 and 24,334 games/h,
including 23.34 and 22.18 seconds of staging. Using both dense runs
gives 1.365× and 1.342× for padding. Against the last warm dense
run alone the gains shrink to 16.65% and 13.54%. A longer study
needs alternating first arms and new training deals.

Both R2 archives passed `dual_report.py` for deal seed `submit-b/0/0`.
Each run had 332,810 steps, 148,091 voluntary decisions and zero
recoveries. The actions, audits, behavior, rollout and PPO records
matched. Each mode's serialized checkpoint matched across both GPUs.
All 403 tensor storage entries were byte-identical between modes.
The serialized metadata and serialization ID differ. The worker
also checked optimizer state and continuation after accounting for
the treatment flags. Repeat over multiple consecutive updates before
making catalogue padding the default.

The original launch telemetry covered 106 paired polls over 210.02
seconds. GPU busy time averaged 37.49% and 37.56%. Both exceeded
or met 80% in four polls. Each peaked at 8,728 MiB. The container
averaged 9.19 CPU cores under a 30.72-core quota, with throttling
in 18.62% of reported scheduling periods. These readings cover
setup and gaps between subprocesses. They cannot identify a single
bottleneck or establish GPU compute saturation.

Sustaining 100,000 accepted games/h per GPU requires 15.55 seconds
per 432 games. Both the rollout with verification and the two PPO
epochs individually exceed that budget. Measure board assembly,
recurrent batching and optimizer time separately, retain the
two-pass control and track transfer strength per GPU-hour.

### E120 · Reusing weights during checkpoint transfer

Repack recorded archives using a local reference set of checkpoint
members. Keep the full tar contents and validate the new compressed
archive before publication. All three restored tar streams matched
the original SHA-256, including member order, timestamps and logs.

| Archive | Referenced .pt files | Full MB | Sent MB | Prepare s | Reconstruct s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Submit B Scratch | 4/4 | 115.47 | 0.85 | 1.50 | 3.62 |
| Clock A Scratch | 14/17 | 471.99 | 90.35 | 8.11 | 16.16 |
| Rate A | 28/33 | 934.87 | 133.59 | 15.07 | 31.23 |

These are local CPU transport replays with the first 2, 14 and 28
checkpoint members as references. Submit B repeats both weights.
The prepare time includes local indexing and running the worker
helper in a second process. Decimal MB measure SSH payload only.
The private store still receives a complete independent generation
and the controller still reads it back. See [operator settings](CLOUD.md#sending-only-new-weights).

For the live B recovery, the original Submit B dense weights matched
the worker's digest. The padded file differed in its metadata. Fetching
92,992 bytes of encoded metadata and combining it with the matching
tensor bytes reproduced the independent padded SHA-256. Neither file
was loaded into the local model. With these two references the final
SSH transfer for B was 848,211 bytes. The operator checked the raw tar,
reconstructed a 115,470,024-byte archive and verified the R2 readback.
This excludes earlier partial downloads, the reference setup, protocol
overhead and R2 traffic. Fresh training weights still transfer in full.
The first critic replication had already started on C while B waited
for its archive. Compare GPU-hour efficiency with that start lag visible.

### E121 · Legal move packing

Replay the first eight accepted Scratch games from each of Native C2
rounds 0 and 1. Verify all 16 against the rules engine, retain two PPO
epochs and compare against the same recorded round start, minibatches
and optimizer. All arms bypass the unused auxiliary head. The first
two columns of times use dense action processing. The last two skip
padded slots at the readout alone or at encoding and readout together,
both with catalogue padding. Each time is one warm CPU replay after
one cold replay in reverse order. Units are seconds including staging.

| Round | Choices once | Real / allocated move slots over two passes | Dense | Catalogue | Readout | Both |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 2,874 | 34,716 / 178,208 | 13.857 | 13.939 | 11.922 | 11.492 |
| 1 | 2,927 | 36,252 / 210,528 | 13.515 | 13.484 | 11.781 | 11.624 |

Packing both stages took 17.6% and 13.8% less time than catalogue
padding alone. Most of that gain was already present at the readout.
Catalogue padding reproduced the dense result exactly. Both packed
layouts were repeatable within each arm, with maximum absolute changes
against dense of 4.07e-7 in parameters, 9.32e-10 in optimizer state and
5.97e-7 on the FP32 probe (upper bounds rounded up). These tiny CPU
samples check the implementation. They cannot establish a GPU speedup,
end-to-end throughput or strength. The [GPU protocol](README.md#legal-move-packing-during-ppo)
uses the full 432 games in each round. Keep normal inference and
training defaults unchanged.

### E122 · Expanding a trained Scratch policy

The [protocol](architecture.md#expanding-a-trained-scratch-policy)
starts from Long F at 245,760 games and the lagged 243,712-game
opponent. Use full v2, two PPO passes, 1,024 games per rollout,
2,048 per block and 4,096 per arm. Freeze separate development and
training namespaces latents-a and latents-b, respectively using seeds
103 and 107. Compare 8 learned tokens, 16 identical copies, 16 split
copies and 32 split copies at fixed width 192 and depth three. Each
seed uses 144 development openings per opponent per seat. Keep Hard
separate from Medium, Guarded and Past and leave confirmation sealed.

On CPU the real parent with a 16-token bank has 2,611,843 parameters.
An independent four-game check per arm reproduced the same first
rollout digest for the 16-token Copy and Split models. After two PPO
passes over 449 voluntary choices, sibling queries were identical in
Copy and differed by up to 0.01339 in Split. Another four games
resumed from Split without rearming and retained all 104 AdamW
parameter histories. A dry run of all eight jobs checked the two
post-anchor block schedules, the first training command and matching
assignments within each seed. These checks measure initialization and
recovery. Playing strength and GPU cost require the full comparisons.

### E123 · Scratch critic replications

**Keep the original gradient as the reference.** Quarter share helped
Runner against Hard in all three repeats. Corp transfer declined in
all three and Corp against Hard was mixed. Every within-seed 95%
paired interval included zero. There is no clear two-seat improvement.
Continue with the separate context experiment. Keep confirmation sealed.

The two new seeds repeated [E107](#e107--reaction-coverage-and-credit-assignment)
from the same 245,760-game Scratch parent, using 8,192 games per arm.
Only the value gradient entering the shared network was multiplied by
0.25. No change to the value head's own gradient. All three pairs
verified the same initial rollout within a seed, independent opening
namespaces across seeds, full assignments and fixed evaluation controls.
Each cell below gives control and quarter wins, followed by the change
in percentage points and its paired interval. Each seat has 144 games
against Hard and 432 against the other three opponents on the same
144 openings. The unit for uncertainty is an opening within one seed.

| Seed | Corp vs Hard | Runner vs Hard | Corp transfer | Runner transfer |
| --- | --- | --- | --- | --- |
| 17 | 60 to 62, +1.4 [-7.9, +10.6] | 53 to 63, +6.9 [-2.6, +16.5] | 301 to 286, -3.5 [-8.4, +1.5] | 267 to 280, +3.0 [-2.4, +8.4] |
| 29 | 58 to 63, +3.5 [-5.9, +12.8] | 49 to 53, +2.8 [-6.3, +11.8] | 281 to 280, -0.2 [-5.6, +5.1] | 277 to 268, -2.1 [-7.2, +3.1] |
| 43 | 63 to 57, -4.2 [-13.8, +5.5] | 55 to 60, +3.5 [-7.4, +14.3] | 286 to 284, -0.5 [-5.6, +4.6] | 265 to 267, +0.5 [-4.7, +5.6] |

| Opponent | Mean Corp change, pp | Mean Runner change, pp |
| --- | ---: | ---: |
| Hard | +0.23 | +4.40 |
| Medium | -0.46 | +1.39 |
| Guarded | -3.01 | -1.39 |
| Past | -0.69 | +1.39 |
| Transfer | -1.39 | +0.46 |

The reduced critic won 182/432 as Corp and 176/432 as Runner against
Hard. Both are far below the target. Equal-seed averages summarize
three policy pairs only. Do not pool all games as independent trials.
Against Hard the two new Runner differences were smaller than the
original. Against Guarded the Corp results consistently favored control.

For efficiency, sum each arm's changes from the shared starting policy
in percentage points over the three seeds and divide by the sum of
trainer hours. The following are short-run measurements over 8,192
games per seed. A and the replications ran under different host loads.
Neither the sign nor the magnitude can be extrapolated to another hour.

| Seat and field | Control pp per 8,192 | Quarter pp per 8,192 | Control pp per training GPU-hour | Quarter pp per training GPU-hour |
| --- | ---: | ---: | ---: | ---: |
| Corp Hard | -1.39 | -1.16 | -8.69 | -7.32 |
| Runner Hard | -0.46 | +3.94 | -2.90 | +24.89 |
| Corp transfer | +1.70 | +0.31 | +10.62 | +1.95 |
| Runner transfer | +1.31 | +1.77 | +8.20 | +11.23 |

#### Two-GPU utilization

Both new pairs used the same two 4090s, TypeScript full v2 league
play, selective breaking and two PPO passes. Across 32,768 games
there were 3,344 curriculum exercises, zero incomplete games and
4,516,024 fresh voluntary learner decisions. [Recompute the timings](README.md#testing-the-critics-influence-on-shared-features)
with the controller's terminal receipts. Include launch, validation
and saving in the training clock, then report panels separately.

| Slot, seed and arm | Training s | Rollout s | PPO s | Games/h | Choices/s | Panels s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 0, 29 control | 603.95 | 346.79 | 233.54 | 48,831 | 1,870 | 194.50 |
| 0, 29 quarter | 597.36 | 348.06 | 226.64 | 49,369 | 1,909 | 75.50 |
| 1, 43 control | 580.23 | 335.56 | 222.71 | 50,827 | 1,922 | 188.43 |
| 1, 43 quarter | 587.69 | 339.22 | 225.70 | 50,181 | 1,924 | 80.45 |

Control paid for both the parent and end panels. Quarter reused the
parent results. Elapsed time from first panel launch through the last
panel was 1,806.36 seconds, or 65,305 games/h combined, including
panels and intervening gaps. The union of training windows was
1,623.12 seconds, or 72,678 games/h combined. Both slots were in
training windows for 746.10 seconds, with at least 690.26 seconds
of trainer overlap. For whole blocks inside the other slot's training
window, slot 0 reached 49,276 games/h (3 blocks) and slot 1 reached
50,621 (5 blocks). The two rates cover different windows.

Among 368 joint training polls spanning 729.93 seconds, GPU busy
averaged 36.9% and 35.2%, with both at least 80% busy in 5.4% of
samples. Peak allocations reported by the device sampler were 16,316
and 16,606 MiB. The container averaged 12.31 CPU cores of its 30.72
quota with throttling in 1.84% of periods. These observations cover
interpreter startup and gaps within training blocks. They show room
to improve overlap but cannot locate a bottleneck by themselves.
These games use a different schedule and observation format from
audited Rust self-play. Keep [E119](#e119--paired-catalogue-timing-on-two-rtx-4090s)
as the separate native comparison.

### E124 · Board projection reuse on two 4090s

**Keep catalogue padding alone as the speed candidate.** Stop scaling
this implementation of repeated board projections. Rust reduced the
time to find duplicates, but even with zero staging time both board
variants would have been slower than the complete padding trial.

Replay all 432 independently verified Native C2 round-zero games on
each GPU from the same saved model and optimizer. No recoveries or
disputes. Count the 154,795 voluntary choices once. Each arm ran two
BF16 epochs over 176,028 learner steps per pass. Each device ran
one cold pass through all five arms, then two warm passes in opposite
orders. The table gives median warm seconds over the two repetitions.
Times cover staging and both PPO epochs. They exclude rollout, audit
and saving. The staging implementation differs only in the final two
rows. Hardware assignment and staging implementation are confounded
between columns.

| Layout | GPU 0 setup | PPO | Total | GPU 1 setup | PPO | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Dense | 1.722 | 25.535 | 27.257 | 1.890 | 25.648 | 27.538 |
| Catalogue padding | 1.949 | 20.153 | 22.102 | 1.733 | 20.271 | 22.005 |
| Registration sharing | 2.568 | 25.127 | 27.695 | 2.417 | 25.342 | 27.758 |
| Shared board | 6.813 | 29.981 | 36.794 | 2.307 | 29.876 | 32.184 |
| Shared board and padding | 6.513 | 28.253 | 34.766 | 3.495 | 27.987 | 31.482 |

GPU 0 used NumPy for the shared board layout and GPU 1 used Rust.
The board layout projected 8,607,742 of 42,892,032 allocated rows
across both passes. It skipped 79.9% of allocated projections.
Gathering and restoring rows still require work. A time breakdown
inside those kernels would be needed to attribute the overhead.

The two completed archive hashes matched the controller receipts.
The metrics and full trained state digest repeated exactly within
each arm and across devices. Catalogue padding matched dense.
Registration sharing changed the FP32 probe by at most 0.002110
and shared board processing by 0.001510. No live policy or training
default changed. The same games and repeated passes provide no new
strength evidence. See [the replay procedure](README.md#measuring-repeated-board-processing).

### E125 · Depth at fixed width and token count

Both [five-block variants](architecture.md#depth-at-fixed-width-and-token-count)
have 3,500,035 parameters, up 34.1% from 2,610,307. On the 245,760-game
Scratch parent, logits, value, belief predictions and recurrent state
matched exactly on six synthetic CPU observations from the two seats.
The three models then played the same four full v2 league games using
`depth-check-126`, seed 109, a single Bun worker, four slots and the
243,712-game past policy. The three rollout hashes agreed on all
945 voluntary decisions. Each model trained on them for two epochs.
The two-read child resumed for another four games with 583 voluntary
decisions. All 132 AdamW slots were present in the expanded checkpoints.

These checks establish the starting behavior on a small sample. Keep
the three-block baseline pending the two paired development runs.

### E126 · Legal move packing on two 4090s

**Keep packing opt-in.** Catalogue padding reproduced the dense metrics,
parameters, optimizer state and FP32 probe exactly on both workloads.
Packing the encoder and readout together improved warm staging plus PPO
time by 3.4% and 11.0% over catalogue padding. Both packed paths changed
the update. Readout alone showed no consistent time advantage.

Replay Native C2 Scratch rounds 0 and 1 on separate 4090s, each from
its own saved starting model and optimizer. Both archives matched the
terminal controller receipts. The TypeScript verification passed all 432
games per round without recovery. The rounds contained 154,795 and
159,677 voluntary decisions. For each layout, run one cold trial, then
two warm trials in reverse and forward order. Every trial trains for
two BF16 epochs. Within each layout and round, all three trials agreed
on the full trained state digest and all training metrics. The entries
are median warm seconds across the two repetitions.

| Layout | Round 0 setup | PPO | Total | Round 1 setup | PPO | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Dense | 2.557 | 25.335 | 27.892 | 2.809 | 25.731 | 28.540 |
| Catalogue padding | 3.390 | 19.909 | 23.299 | 3.015 | 20.737 | 23.752 |
| Readout plus padding | 3.113 | 20.251 | 23.365 | 2.580 | 20.903 | 23.484 |
| Encoder and readout plus padding | 3.497 | 19.002 | 22.498 | 1.917 | 19.231 | 21.148 |

Over both passes the packed readout kept 1,983,620 of 7,630,400 slots
in round 0 and 2,028,828 of 8,112,416 in round 1. Relative to catalogue
padding, packing both stages saved 4.6% and 7.3% of PPO time alone.
Setup varied, particularly in round 1. The operator also reconstructed
upcoming input archives during these trials. The two rounds used
different games, devices and checkpoints. Peak absolute changes across
both packed arms were 0.000286 in model parameters, 0.000052 in AdamW
state and 0.002384 on the FP32 probe, rounded up.

Even the fastest update exceeds the 15.552 seconds available for an
entire 432-game round at the target rate. No new training games,
evaluation games or evidence of strength came from these replays.
The next test isolates [host and server messages](README.md#bounding-link-updates-in-ppo).

### E127 · Limiting the source range for host and server links

Test the [two message channels](README.md#bounding-link-updates-in-ppo)
without packing the board or changing the attention layout. Reconstruct
the two PPO passes of Native C2 round 0 with the original length 16
and batch size 1,024. The archived choices and audits matched for 432
Scratch and 432 historical Imitation games. On these shapes, the number
of routed elements falls from 4,152,595,968 to 2,053,307,136 for Scratch
and from 4,428,546,048 to 2,004,885,504 for Imitation. The projections
still process every slot. Do not infer runtime savings from the counts.

On four separately audited games per lineage, both CPU PPO passes
reproduced the dense parameters, moments, training metrics and FP32
probe exactly in the catalogue, bounded and combined layouts.
These were disposable replays. New training stays on Scratch.

For the GPU comparison, keep the E126 paired inputs and order. Compare
both link layouts with their respective unbounded references. Check
BF16 repeatability and the exact final state before considering any
change to full self-play. Prioritize the comparison against catalogue
padding, which was faster than dense and exact in both E126 rounds.

### E128 · Credit through recurrent memory

Test [32-step training](architecture.md#how-far-can-a-later-loss-train-earlier-memory)
with the GRU state passed across step 16 in both arms. A CPU gradient
test using loss only from the second half confirmed that only Connected
propagates into the first half. Predictions match exactly before the
first update. The tests also cover missing tail steps and independence
of the two seats.

The legacy parent at 245,760 games omits sequence length. Its stored
source digest matched the frozen Long F training code. The driver
used the trainer's default length of 16. All three arms shared the
checkpoint digest beginning `783c9547ac8e` and the same AdamW state.
With deal prefix `memory-check-128`, seed 127 and four CPU games,
the first rollout matched across all three arms. Both PPO passes
saw 525 voluntary choices across 635 real observations.

| Seat | Real steps | Steps past midpoint | Voluntary choices past midpoint |
| --- | ---: | ---: | ---: |
| Corp | 307 | 144 | 116 |
| Runner | 328 | 157 | 135 |

The later halves held 251 of 525 voluntary choices (47.8%). Restarting
Detached from the saved checkpoint completed another four games with
698 voluntary choices. This checks the training path, counting and
restart. There is no strength estimate from these games.

### E129 · Compute credit while the referees finish

On [Rate A](#e116--rate-a-scratch), mean credit took 1.04 seconds and
the residual audit 1.42 seconds per 432 games. Hiding all credit behind
the referee would save at most 1.04 seconds of the 32.91-second average
if everything else stayed fixed. CPU contention and late disputes can
erase the gain. Measure both devices using the
[paired benchmark](README.md#preparing-credit-during-verification)
with opposite run orders and both PPO passes.

The CPU integration check used the E112b Windows simulator, Bun, the
245,760-game Scratch parent, compact 6, seed 53 and two rounds of two
games. The serial and overlapping runs matched on all 2,447 steps,
1,293 voluntary decisions, referee records, PPO inputs and epoch
metrics. Both resumable checkpoints matched byte for byte. The trial
reused credit in both rounds. A separate simulated late dispute changed
the winner, choices and forced passes. Recomputing on the corrected
histories reproduced the ordinary training state. An audit refusal
prevented staging and publication. These are correctness checks only.

The two initial control arms of Heads B and C used the serial
implementation and the dense catalogue. The following bounds use
the first eight committed rounds per device, as of the second backup.
For each round with no replay, take the smaller of the observed credit
and residual verifier times. Count zero savings on a recovered round.
The verifier also has to close its round, so the entire wait may not
be available for overlap.

| Control | Iteration total s | Credit s | Exposed audit s | Optimistic saving s | Optimistic rate gain |
| --- | ---: | ---: | ---: | ---: | ---: |
| B | 322.119 | 14.781 | 14.480 | 13.115 | 4.24% |
| C | 330.180 | 12.610 | 12.342 | 10.330 | 3.23% |

These estimates exclude startup, panels and archiving. Each control
trained on 3,456 games. The timing ceiling motivates testing overlap
alongside further work on PPO, which took 61.3% and 57.5% of iteration
time respectively. No concurrent GPU gain has yet been measured for
this change.

### E130 · Expend and the Heads controls

A single game in the two new Scratch control arms needed TypeScript
recovery. On Heads C round 6, deal 262, all 281 provisional choices
matched the accepted trajectory. At rule step 790 Expend dealt meat
damage. The original simulator attempted net damage without a supported
continuation. The [shared trash and damage handlers](../rust/README.md#expend-and-interrupted-meat-damage)
now match the complete 1,403-step game. The new builds are separate
from both locked experiments.

Regenerate each Heads schedule from the local plan, check it against
the second verified backup, then replay the accepted actions through
Bun and each new release. The Windows and Linux builds matched all
6,912 control games, including the recovery. The following are
**replays**, not games added to the training budget.

| Source | Games checked | Rule steps | Policy observations | Originally recovered |
| --- | ---: | ---: | ---: | ---: |
| Heads B and C controls, Windows and Linux | 6,912 | 5,401,957 | 2,759,679 | 1 |
| Rate A and both Clock A lineages, Windows | 27,648 | 21,689,827 | 11,659,665 | 5 |

The second check used existing TypeScript evidence for six historical
arms. Neither check had a new mismatch or unsupported step. The same
deals can recur across treatment arms. Keep the independent TypeScript
audit and recovery enabled for all new games.

### E131 · Action attention replications on Scratch

**Retain the baseline.** The Runner gain against Hard was 21 wins
over the compact control and just two over the original full parent.
Against Medium, Guarded and Past together the attention model lost 11
wins relative to Control and 46 relative to Full. The Corp lost three
against Hard and five in transfer relative to Control. The apparent
Runner benefit against Hard does not justify making this the default.
Investigate how to retain full-model information through conversion
before scaling the compact policy. Keep Hard out of the training loop.

Follow the [Heads B and C plan](architecture.md#replicating-direct-action-attention).
Both independent Scratch seeds matched all first-round trajectories,
behavior hashes and audit evidence between arms. Both used all 613
print IDs every round. No panel game hit the cap. Neither seed changed
the initial weights or fixed controls between treatments.

Counts below sum two equal-sized development panels. Each opponent
has 144 openings per seed per seat. Transfer repeats those openings
against three opponents. Hard control is the matched Hard pilot in
the learner's seat. Its Hard row is Hard versus Hard.

| Seat and opponent | Games | Full | Direct | Control | Attention | Hard control |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp vs Hard | 288 | 102 | 82 | 94 | 91 | 170 |
| Corp vs Medium | 288 | 169 | 135 | 152 | 151 | 234 |
| Corp vs Guarded | 288 | 209 | 182 | 198 | 193 | 251 |
| Corp vs Past | 288 | 168 | 137 | 172 | 173 | 212 |
| Corp transfer | 864 | 546 | 454 | 522 | 517 | 697 |
| Runner vs Hard | 288 | 86 | 53 | 67 | 88 | 118 |
| Runner vs Medium | 288 | 130 | 110 | 116 | 118 | 177 |
| Runner vs Guarded | 288 | 159 | 132 | 149 | 135 | 214 |
| Runner vs Past | 288 | 172 | 144 | 161 | 162 | 198 |
| Runner transfer | 864 | 461 | 386 | 426 | 415 | 589 |

Attention minus Control in percentage points. Intervals cluster games
by opening within each trained pair. The two-seed mean is descriptive.
No multiple-comparison correction or independent confirmation.

| Seat and opponent | B, seed 71 [95%] | C, seed 89 [95%] | Mean |
| --- | ---: | ---: | ---: |
| Corp vs Hard | +3.47 [-4.35, +11.30] | -5.56 [-14.77, +3.66] | -1.04 |
| Runner vs Hard | +5.56 [-3.25, +14.36] | +9.03 [+1.32, +16.73] | +7.29 |
| Corp transfer | +0.23 [-5.14, +5.60] | -1.39 [-6.03, +3.25] | -0.58 |
| Runner transfer | -1.85 [-6.95, +3.25] | -0.69 [-5.13, +3.74] | -1.27 |

Leaving out any one own or opposing family kept the Runner advantage
over Control against Hard positive, at least +2.27 points for B and
+7.58 for C. Against Full the Runner gained just one Hard win in
each seed (+0.69 points with intervals [-8.67, +10.06] and
[-7.61, +9.00]). Transfer against Full fell by 6.48 and 4.17 points.
The Runner lost to Guarded more often than Control on both panels.
Heads A's Corp improvement against Guarded did not repeat consistently.

**Training costs.** One 4090 per seed, concurrent on the same host.
Each arm completed 3,456 games with eight audited updates and two PPO
epochs per update. Each pilot used ordered training phases so the time
difference can include startup and host contention. The table includes
training startup, verification, repairs, staging, updates and saves.
Every run completed in one segment.

| Arm | Seconds | Accepted games/h | Voluntary decisions/s | Staging s | PPO s | Recovered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| B Control | 327.33 | 38,009 | 3,748 | 10.48 | 197.62 | 0 |
| B Attention | 351.66 | 35,379 | 3,475 | 29.91 | 206.09 | 1 |
| C Control | 335.07 | 37,131 | 3,587 | 31.31 | 189.86 | 1 |
| C Attention | 351.89 | 35,357 | 3,442 | 33.06 | 204.22 | 0 |

The 13,824 accepted games contained 4,862,216 voluntary decisions.
Summing games over training hours across the two runs gave 37,565
games per GPU-hour for Control and 35,368 for Attention. Per seed,
the full job through R2 readback took 1,782.44 and 1,792.13 seconds,
including evaluation, an SSH reconnect and archiving. These short
arms pay for four panels per seed and are poor estimates of sustained
self-play cost.

Learning since Direct. For each arm divide the sum of within-seed
gains by the total games or training hours. The short runs include
recovery of the conversion loss. Do not extrapolate to another hour.

| Seat and opponent | Control pp/1k | Attention pp/1k | Control pp/h | Attention pp/h |
| --- | ---: | ---: | ---: | ---: |
| Corp vs Hard | +1.21 | +0.90 | +45.29 | +31.98 |
| Runner vs Hard | +1.41 | +3.52 | +52.84 | +124.37 |
| Corp transfer | +2.28 | +2.11 | +85.55 | +74.62 |
| Runner transfer | +1.34 | +0.97 | +50.32 | +34.35 |

The verified terminal SHA-256 digests are
`250008e45bd2747624f7585d8b8d20710e03e08be1588655fc0d974debb28d81`
and `541da656e10476fad1fd510e7db59b69fcfb6c3afb0bc298c7c9828fbed065a7`.
Recompute with `heads_replicates.py`. Both panels are development only.

### E132 · Replay both attention replications on Windows and Linux

Heads B Attention round 4, deal 290 stopped when Paladin Poemu trashed
Bling with a hosted event at step 507. Removing the host must also
empty it, dismiss its pending expiry and resolve a memory shortfall
before the next upkeep. See [Companion upkeep and hosted events](../rust/README.md#companion-upkeep-and-hosted-events)
for both orderings.

The 240 original choices first differed from the accepted recovery
at zero-based decision 113. Replaying the accepted trajectory alone
misses the bug. Expand the original prefix in TypeScript and check
through the stop. The new Windows build matched all 512 steps, menus
and tensors and 368 chance samples. The tape ends there and remains
incomplete. Do not count it as a completed game.

Regenerate the two attention schedules from the trusted inputs and
recheck the accepted trajectories against TypeScript. Together with
E130's controls, both new Rust releases matched all 13,824 games,
including the two recovered trajectories. Each replay checked
5,522,950 observations and 10,790,701 rule steps without a mismatch
or unsupported step. Counts include common opening trajectories.
No training results were replaced and no additional games were learned.

| Release | SHA-256 |
| --- | --- |
| Windows | `cd29cf22dbb0f06efed6512569c46743ea5a34dcedbf5a702e32b130e2eb7020` |
| Linux x86-64 musl | `62c606a80b9a96d44814682dfdf1ba18e4c0961b55b612f5b5407a04a006fe47` |

### E133 · Recurrent block order on two 4090s

The pass-wide schedule from E118 saved 14.6% and 13.0% of warm
staging and update time. It changed the trained model in each round.
Keep the original order for all learning comparisons until a matched
strength test supports changing it.

Replayed Native C2 Scratch rounds 0 and 1 concurrently, one device
per round. The original model, moments, chosen actions and behavior
digests matched E126. The TypeScript referee verified 432 games on
each device without recovery. Dense reproduced E126's trained state.
Each schedule reproduced its own trained state and both epochs'
reported metrics on one cold and two warm trials. The table uses
median warm seconds in reverse and forward order, including setup.

| Round | Schedule | Board slots | Action slots | Setup s | PPO s | Total s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | Original | 42,892,032 | 7,630,400 | 1.429 | 25.585 | 27.013 | 4,337 |
| 0 | Pass-wide | 37,168,896 | 6,396,480 | 1.411 | 21.662 | 23.073 | 4,262 |
| 1 | Original | 44,453,728 | 8,112,416 | 1.492 | 26.021 | 27.513 | 7,050 |
| 1 | Pass-wide | 38,968,160 | 7,002,400 | 1.492 | 22.456 | 23.949 | 7,002 |

Both passes together used the same number of live rows. The maximum
absolute changes on the fixed FP32 probe were 0.02248 and 0.04011,
substantially larger than E126's changes. Neither schedule met the
15.552 seconds available for a whole 432-game round at 100k games/h.
These timings exclude self-play. No resulting weights were kept.
The two terminal report SHA-256 digests were
`a905e241a5d04f389a14a9ff7dc233c81ae691e6e60711282ba06cbfe3bb3d8f`
and `a23da2ced9c2769cf0a7a689054127106d8bbf97a22975fe2646b18db12244ee`.

The timings were close to catalogue padding on the original order
in E126. Test whether their savings overlap by running both changes
on the same GPU in the same trials.

```sh
python -B bench/neural/index_bench.py .neural/native-c2/scratch --iteration 0 \
  --device cuda --exe .neural/progress-e116b --runtime bun --audit-workers 12 \
  --epochs 2 --repeat 2 --arms padding pass-six pass-six-padding
```

Repeat at iteration 1 on the second device. `exact` continues to compare
each update to the original dense schedule. `verified_order` checks
that within one schedule, padding preserves the model, AdamW state,
reported metrics and fixed probe across all trials. `padding_speedup`
divides the unpadded median time by the padded median within each
schedule. A change in scheduling alone may change the learned policy.
Do not use `--require-exact` across schedules.

On CPU with eight audited games per round, both schedules reproduced
their own final model, optimizer, metrics and probe with and without
padding on cold and reversed warm trials. The two schedules differed
from one another on each round. These small batches test the controls.
GPU timing for the combined treatment is pending.

### E134 · Which inputs account for the loss during conversion?

Use the first 12 training games from round zero of Heads B and C
after the E132 audit. Those rounds precede the first update. The
two treatments share them, so count each opening once per seed.
There are 11 distinct Corp and seven Runner identities per seed.
Freeze the 245,760-game full Scratch model. Follow the recorded legal
moves regardless of its predictions. Compute every representation
from the acting seat's projection and registered lists. Rebuild each
seat's recurrent history separately for each variant. The full
reference always consumes every timing prompt.

**How often did the most likely move differ from the full model?**
Each entry counts voluntary choices. The full model reproduced itself
exactly. KL uses the full distribution as reference at temperature 0.6.

| Compact 6 with changes shown | Corp / 2,174 | Corp KL | Runner / 5,919 | Runner KL |
| --- | ---: | ---: | ---: | ---: |
| Skip sole Continue | 200 (9.20%) | .12605 | 326 (5.51%) | .10831 |
| Restore visible board and links | 197 (9.06%) | .11476 | 162 (2.74%) | .02655 |
| Restore text | 169 (7.77%) | .10450 | 296 (5.00%) | .10060 |
| Restore run history | 200 (9.20%) | .12606 | 273 (4.61%) | .08943 |
| Restore global state fields | 196 (9.02%) | .12104 | 328 (5.54%) | .10887 |
| Restore action preview | 193 (8.88%) | .11770 | 324 (5.47%) | .10830 |
| Process all prompts | 114 (5.24%) | .07070 | 244 (4.12%) | .09529 |
| All prompts and full board links | 96 (4.42%) | .05436 | 40 (0.68%) | .00854 |
| All prompts and full text | 66 (3.04%) | .05109 | 215 (3.63%) | .08748 |

The first six rows bypass a sole Continue. Each restoration changes
one group relative to the first row. With bypass, the board change
reduced Runner disagreement from 5.42% to 2.65% on B and from 5.58%
to 2.81% on C. Corp changed from 8.08% to 7.26% and from 10.12%
to 10.54%. The board treatment includes visible facts, remembered
cards and the matching action pointers together. It does not isolate
one cause. Processing every prompt also updates the previous action
and observable history. It increases input rows from 9,143 to 18,319.

First isolate which visible board facts and links matter with bypass
retained. Separately test the cost of passing timing information to
the next observation. The sample contains correlated choices from 24
games. No new moves were played or weights updated. Check win rates
on fresh development games and measure audited cost before selecting
an encoder. Keep the full model as a control.

To reproduce from `game/`, use the independently verified E132
round-zero schedules and choices in the two control folders below.
The schedules must carry `forced_passes` and `run_history` even when
the model under test processes every prompt.

```python
from pathlib import Path
from types import SimpleNamespace
import sys
import torch

sys.path.insert(0, "bench/neural")
import restore as r

torch.set_num_threads(2)
torch.use_deterministic_algorithms(True)
source = Path(".neural/long-f/scratch-245760.pt")
assert r.digest(source) == "783c9547ac8eafcfa077464874a8cbbf86975a57f4d29304b3f552dabb74de29"
net, _ = r.load(source, r.schema(2, "bun"), "cpu")
net.eval().requires_grad_(False)
with torch.inference_mode():
    for seed in ("b", "c"):
        trace = Path(f".neural/ts-129-heads-{seed}/control")
        for bypass in (True, False):
            opts = SimpleNamespace(trace=trace, games=12, runtime="bun", forced_passes=bypass,
                                   live_ice=True, captions=True, run_history=True)
            histories, counts = r.prepare(net, r.replay(opts), bypass)
            groups = ["compact", "text", "board_links"]
            if bypass:
                groups = ["full", *groups, "state", "preview", "run_history"]
            for group in groups:
                score = r.epoch(net, (r.restored(h, group) for h in histories))
                assert all(score[k]["decisions"] == v["voluntary"] for k, v in counts.items())
                print(seed, bypass, group, score)
```

### E135 · Isolate the Runner's access choices

Repeat E134 on the same histories with sole Continue bypassed. In its
reproduction script, set `groups` to the names below. Each row adds
only that substitution to compact 6. All link changes carry both
one-based card pointers and their site and position. Check that the
two layouts agree on the ordering, host and server of each face
before copying any addresses. Keep a newly computed recurrent state
for each variant and seat.

| Substitution | Runner choices changed / 5,919 | Runner KL | Corp changes / 2,174 |
| --- | ---: | ---: | ---: |
| `compact` | 326 | .10831 | 200 |
| `access_links` | 267 | .06096 | 200 |
| `action_links` | 252 | .05132 | 194 |
| `focus_links` | 255 | .05108 | 195 |
| `server_history` | 273 | .08943 | 200 |
| `remembered_roots` | 326 | .10831 | 200 |
| `known_cards` | 325 | .10830 | 199 |
| `run_source` | 326 | .10870 | 199 |
| `faces` | 250 | .09001 | 202 |
| `board_links` | 162 | .02655 | 197 |

The access-only intervention copies the full menu's links for kinds
112 through 115 when both destinations fit in the common face prefix.
The next row permits all kinds. The focus variant also restores the
reference focus row, so it can transfer the remaining links safely.
These counterfactuals keep the original compact previous-action row.
They measure sensitivity on fixed histories. They neither estimate
win rates nor specify how a native actor would compute each link.

Access alone closed 44% of the Runner's distribution gap by KL.
Server history recovered a similar number of top choices and much
less KL. Remembered root substitutions did nothing on these traces.
Test linking basic access actions to an existing visible card first.
The new actor must compute the link using only seat-visible information
and carry the chosen action into memory as usual.

### E136 · Does the critic need its own context projection?

Context A and B ran together on two RTX 4090s. Each started from
the same 245,760-game full Scratch parent. Train 4,096 games with
the shared projection, then repeat from the parent with an independent
copy for the value head. Keep both passes, critic share 1, league
opponents and their checkpoints, curriculum, deal schedule and
optimizer state fixed within each pair. The first rollouts matched
within seeds. A and B had different first rollouts, disjoint schedules
and fresh development grids of 144 openings covering 12 by 12 families.
No training or evaluation games reached the step cap.

Counts are wins per 144 games except Transfer, which combines Medium,
Guarded and frozen Past over the same openings (432 games). The final
column compares separate minus shared in percentage points. Intervals
pair the same openings within each seed. They do not capture training
seed uncertainty or correct for searching across opponents.

| Seed | Seat | Rival | Parent | Shared | Separate | Difference, paired 95% |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 97 | Corp | Medium | 94 | 99 | 98 | -0.7 [-9.7, +8.3] |
| 97 | Corp | Guarded | 103 | 94 | 94 | 0.0 [-8.9, +8.9] |
| 97 | Corp | Past | 94 | 96 | 92 | -2.8 [-12.6, +7.1] |
| 97 | Corp | Transfer | 291 | 289 | 284 | -1.2 [-6.3, +4.0] |
| 97 | Corp | Hard | 63 | 67 | 77 | +6.9 [-2.2, +16.1] |
| 97 | Runner | Medium | 78 | 74 | 66 | -5.6 [-15.0, +3.9] |
| 97 | Runner | Guarded | 87 | 94 | 94 | 0.0 [-7.7, +7.7] |
| 97 | Runner | Past | 97 | 104 | 92 | -8.3 [-17.1, +0.4] |
| 97 | Runner | Transfer | 262 | 272 | 252 | -4.6 [-9.8, +0.5] |
| 97 | Runner | Hard | 50 | 44 | 43 | -0.7 [-10.3, +8.9] |
| 101 | Corp | Medium | 97 | 92 | 94 | +1.4 [-7.5, +10.2] |
| 101 | Corp | Guarded | 100 | 103 | 103 | 0.0 [-8.6, +8.6] |
| 101 | Corp | Past | 95 | 97 | 97 | 0.0 [-7.5, +7.5] |
| 101 | Corp | Transfer | 292 | 292 | 294 | +0.5 [-4.0, +5.0] |
| 101 | Corp | Hard | 67 | 61 | 55 | -4.2 [-13.4, +5.1] |
| 101 | Runner | Medium | 80 | 69 | 73 | +2.8 [-7.6, +13.2] |
| 101 | Runner | Guarded | 88 | 89 | 81 | -5.6 [-13.5, +2.4] |
| 101 | Runner | Past | 92 | 90 | 104 | +9.7 [+0.8, +18.6] |
| 101 | Runner | Transfer | 260 | 248 | 258 | +2.3 [-3.0, +7.6] |
| 101 | Runner | Hard | 54 | 59 | 47 | -8.3 [-17.7, +1.0] |

Keep the shared projection. The Corp gain against Hard reversed, the
Runner lost ground there twice, and both seats changed direction on
transfer. The isolated Runner gain against Past reversed across seeds
as well. Across the two seeds, shared won 128/288 Corp and 103/288
Runner against Hard. Separate won 132 and 90. For context, Hard playing
its own mirror won 177 Corp and 111 Runner on these deals.

| Seed | Projection | Training seconds | Games/h | Choices/s | Transfer change per training hour, Corp / Runner (pp) |
| --- | --- | ---: | ---: | ---: | ---: |
| 97 | Shared | 291.76 | 50,540 | 1,926 | -5.7 / +28.6 |
| 97 | Separate | 297.67 | 49,536 | 1,892 | -19.6 / -28.0 |
| 101 | Shared | 296.34 | 49,760 | 1,927 | 0.0 / -33.7 |
| 101 | Separate | 295.46 | 49,907 | 1,931 | +5.6 / -5.6 |

These rates include trainer startup and saves, excluding evaluation.
They use full TypeScript curriculum games. Measure the independently
audited native speed target separately. Per-hour changes normalize
short experiments and should not be extrapolated. The controller recorded 509
overlapping job samples with zero sampling errors. GPU activity averaged
32.6% and 32.5% across that overlap including evaluation. Neither GPU
was saturated.

Recompute with `python -B bench/neural/context_replicates.py ATTEMPT
--controller CONTROLLER_LOG` using the E118 plan directory containing
attempt `f92899d206e446388d533c1ecaf2c696` and the E116 operator's
`after7.log`. The worker checked the model and optimizer. The local
reader verifies all six archived receipts, checkpoint hashes, schedule,
settings, rollout digests and controls, then scores the underlying
games without loading remote weights. Confirmation stays sealed.

### E137 · Keep the access card linked to the Runner's choice

Compact 8 starts from compact 6. When the Runner sees the exact copy
in HQ, Archives or a server root, a basic steal, trash or leave can
now point to its face on the board. Retain the synthetic access row,
including as a fallback. No tool actions, hidden copy matches or
R&D positions are inferred. No change to the menu or reward. The
Runner's next encoded prompt remembers the action actually encoded.
This is separate from the Corp captions in compact 7.

**Frozen trajectories.** Repeat E134 with `bypass=True`, add
`access_links=True` to the replay options and use only the
`compact` group. Disagreements on the 5,919 Runner choices fell from
326 (5.51%) to 268 (4.53%). Mean KL fell from .10831 to .06599,
a 39% reduction against the full policy. The Corp stayed at 200/2,174
and .12605. These are actual model inputs. The more permissive E135
substitution had given .06096 Runner KL.

**Development games.** Use the [profile and native commands](README.md)
with the same teacher-free full v2 weights for all three challengers.
Sample at 0.6 with manual timing and both registrations open on 48
fresh `access-a136-dev` openings. Bypass a sole Continue in both
compact profiles. Reuse all 336 controls including Past and run all
384 candidate games in every panel. All control outcomes, including
lengths, matched exactly. No stalls. The reference fingerprint was
`c6e1fc2bfc2c6fff1c570492eb67031f3d4d1b2daafe2bac8fd2970ad5b54ab9`.
The later HQ integration test changes the code fingerprint because
it includes test files. Do not force reuse across fingerprints.

| Seat | Rival | Hard control | Full | Compact 6 | Compact 8 | 8 minus 6, paired 95% (pp) |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| Corp | Medium | 34 | 26 | 27 | 27 | Same outcomes |
| Corp | Guarded | 39 | 33 | 35 | 35 | Same outcomes |
| Corp | Past | 40 | 29 | 28 | 28 | Same outcomes |
| Corp | Transfer / 144 | 113 | 88 | 90 | 90 | Same outcomes |
| Corp | Hard | 34 | 20 | 11 | 11 | Same outcomes |
| Runner | Medium | 26 | 21 | 20 | 23 | +6.25 [-4.52, +17.02] |
| Runner | Guarded | 36 | 22 | 24 | 25 | +2.08 [-7.12, +11.29] |
| Runner | Past | 28 | 21 | 26 | 27 | +2.08 [-10.28, +14.45] |
| Runner | Transfer / 144 | 90 | 64 | 70 | 75 | +3.47 [-3.61, +10.55] |
| Runner | Hard | 14 | 12 | 10 | 12 | +4.17 [-4.00, +12.33] |

All 192 compact Corp games had unchanged winners and lengths. Of 192
Runner games, 115 changed length and 25 changed winner, with 16 gains
and nine losses. Results favor testing on a larger grid. Every Runner
interval still covers zero. Against Hard the new Runner only tied
the full parent. Both compact Corp variants lost nine wins against
the full parent (paired difference -18.75 pp, interval -36.88 to
-0.62). This small pilot does not justify switching training profiles.
Check the Corp loss on fresh development deals and isolate sole
Continue bypass from input compression. No confirmation games.

### E138 · Verify the access profile in both simulators

Keep the E132 action sequences fixed across two Heads seeds and both
arms. First replay compact 6 with the new Windows release against the
original evidence. All 13,824 passed, including both previously recovered
games. For compact 8, retain all registration schedules and choices.
Regenerate TypeScript evidence independently. Verify that winners, deal
numbers, steps and bypass counts agree with the old evidence. The
observation digest changed for 13,695 games, as expected for a new
representation. Replaying these fixed actions measures parity only.

| Release | SHA-256 | Games | Inputs | Steps |
| --- | --- | ---: | ---: | ---: |
| Windows | `e6feb8ab8028b519a9133231cdb90cdb9fcb7035cfa1c62276d052e01459f0bb` | 13,824 | 5,522,950 | 10,790,701 |
| Static Linux x86-64 in WSL | `5cddc6a9c853a70fa94ada54c344cc34d145e2ebde3954d0e57a7be0fe1f39c7` | 13,824 | 5,522,950 | 10,790,701 |

Both matched the same 32 batches of 432 games. For reproduction
on the E132 archives, use the following from `game/` for each
four-digit round file `source` and a new output path `dest` with
the same basename. Use Bun on PATH. Keep the diagnostic evidence
separate from accepted training data.

```python
import json, subprocess, sys
from pathlib import Path

sys.path.insert(0, "bench/neural")
from native_audit import _schedule, _can_replace
from native_replay import replay

def access_replay(source: Path, dest: Path, exe: Path):
    spec = json.loads(source.read_bytes())
    assert spec["run_history"] and spec["forced_passes"] and not spec.get("corp_text")
    choices = source.with_suffix(".choices.json").read_bytes()
    old = json.loads(source.with_suffix(".audit.json").read_bytes())
    dest.parent.mkdir(parents=True, exist_ok=True)
    with dest.open("x") as f:
        json.dump(dict(spec, access_links=True), f)
    dest.with_suffix(".choices.json").write_bytes(choices)
    _, n, _, cmd = _schedule(dest, "bun", 1)
    requests = "".join(json.dumps(dict(deal=i, choices=x, complete=True)) + "\n"
                       for i, x in enumerate(json.loads(choices)))
    raw = subprocess.check_output(cmd, input=requests.encode())
    rows = [json.loads(s) for s in raw.splitlines()]
    assert n == len(rows) == len(old["checked"]) == 432
    for i, (a, b) in enumerate(zip(old["checked"], rows, strict=True)):
        assert _can_replace(i, b) and "digest" in b
        assert dict(b, digest=a["digest"]) == a
    evidence = dict(checked=rows, replayed=old["replayed"], disputed=old["disputed"])
    dest.with_suffix(".audit.json").write_text(json.dumps(evidence))
    assert replay(dest, exe)["complete"] == n
```

The recorded run sharded the same requests across seven TS processes.
A separate CPU training smoke test used the first and last games
of two new 432-game schedules. All four games finished with 3,702
steps and 1,802 decisions. Both two-pass PPO updates passed the
independent verifier before learning. No retries or disputes. Do not
use smoke timings as GPU or strength evidence.

Fresh randomized games also passed with the independent TypeScript
oracle. See the [compact 8 commands](../rust/README.md) for seeds
and flags. The ordinary release and the listener-audit build agreed
on all reports after removing the optional listener counters.

| Pool | Games | Steps, menus and observations | States | Chance samples |
| --- | ---: | ---: | ---: | ---: |
| Standard | 96 | 61,516 | 61,612 | 19,463 |
| Varied | 96 | 63,238 | 63,334 | 18,877 |

No mismatches, unsupported cases or truncations. The audit build
(`016c27004da3a53b5bb64dca624693a5bf04eececfbdd1c9fc31efda2fbfc30f`)
checked 2,959 reaction windows, 3,297 matches and 3,293 firings across
186 distinct registrations. Neither this sample nor the archived
replays prove coverage of every card combination. Keep the independent
referee on all updates.

### E139 · Replicate access links and isolate forced prompts

Use a new 12 by 12 development grid `access-b139-dev`, 144 openings,
eight CPU workers and 144 parallel slots. Freeze the E137 parent
and Past opponent again. Retain the exact full, compact 6-pass,
compact 8-pass comparisons and 0.6 sampling temperature. All inputs
come from an independent snapshot of the evaluation code. Rebuild
the 1,008 controls once for the new openings and check their outcomes
within every comparison. Use separate candidate panels.

Include a fourth challenger with compact 6 and every timing prompt
processed. Compare against full to estimate the input change alone
and against compact 6-pass to isolate processing a forced Continue.
The deal generator, rules, manual windows, action sampling and
checkpoint stay fixed. This additional comparison was specified
after the 48-opening pilot. No confirmation games. Check both seats
on ordinary transfer and Hard separately. Do not use a small gain in
one seat at the expense of transfer in the other to select a profile.

### E140 · Route card messages by matrix multiplication

The E127 source bounds leave the scatter operations intact. Test
whether a batched matrix multiply can replace them. Within each
observation, compare the one-based host and server pointers with
all destination slots. Make one incidence matrix over the union of
the validated source ranges. Sum both link indicators in message
precision before multiplying. A card linked twice to one destination
must send two copies. Null links and padding send zero. This matrix
costs extra temporary memory proportional to the product of board
width and the number of source slots. The logged link element counts
refer to the comparable scatter workload, not matrix FLOPs.

Use the E133 source snapshot with only `index_bench.py` replaced.
Keep the original minibatches, two passes, AdamW state and rollout
per arm. Every trial uses the original dense implementation for the
post-update FP32 probe. Report parameter, optimizer and probe hashes
independently, their largest absolute differences and all training
metrics. Cold and warm repeats within each arm must agree. A change
between arms is reported as inexact and fails `--require-exact`.
The alternative is limited to this benchmark.

```sh
python -B bench/neural/index_bench.py .neural/native-c2/scratch --iteration 0 --device cpu --audit-workers 2 --exe EXE --games 8 --epochs 2 --repeat 1 --arms links-padding incidence-padding
```

Repeat for iteration 1. The two local eight-game smoke runs used
the E138 Windows simulator. Times are seconds including staging
for one warm CPU repeat under contention. These are correctness
diagnostics. The small samples cannot estimate GPU performance.

| Iteration | Choices | Dense | Bounded scatter + padding | Matrix + padding | Exact match to dense |
| --- | ---: | ---: | ---: | ---: | --- |
| 0 | 2,874 | 14.90 | 15.24 | 15.06 | Both |
| 1 | 2,927 | 16.12 | 17.14 | 17.04 | Scatter only |

On iteration 1, matrix reduction changed parameters by at most
1.19e-7, AdamW state by 9.31e-10 and probe outputs by 3.87e-7.
All three digests changed despite matching reported metrics. The
two-game preflight of each frozen worker input passed exact checks,
so those smaller probes would have missed the drift. Retain the
ordinary reduction. The two-GPU benchmark is staged locally under
`cloud-incidence-e140` for both 432-game iterations with two warm
repeats and 12 verifier workers per device. Record speed, peak memory
and numerical drift before considering any separate learning trial.

### E141 · First-pass coverage with the frozen access profile

Run fresh self-play with the E137 Scratch evaluation copy, the
Windows E138 release and no gradient updates. Use `--scratch-only`
to measure a single frozen policy. With `--imitation` the existing
two-policy diagnostic still requires matched observation profiles,
separate ancestry and the same registration schedule for each.

```sh
python -B bench/neural/native_coverage.py .neural/coverage-e141 --scratch-only --scratch .neural/access-a136/scratch-v8-pass.pt --runtime BUN_EXE --exe EXE --deals coverage-e141-fresh --seed 149 --rotations 0
```

Compare the union of cards and identities in the generated
`plan.json` with `data/cards.json`. All 613 designs were registered,
including 28 Corp and 22 Runner identities. Seventy of 432 pairs
included at least one banlisted card. The union included all 32
bans in the repository's `standard_balance_update_26_08`. The
registration check does not establish that each effect fired.

| First pass | Recovered | Disputed | Steps | Observations | Voluntary choices |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 432 / 432 | 0 | 0 | 350,298 | 174,745 | 152,389 |

The independent TS audit agreed on every fresh trajectory. The
static Linux binary in WSL also reproduced every digest and outcome
on replay. Corp won 219, Runner 213 in self-play. This tests first-pass
coverage on one rotation. It cannot estimate strength against Hard or
end-to-end GPU training speed. Keep full verification and recovery.

### E142 · Eight latent tokens versus 16 identical copies

This is the first completed contrast in the four-arm E122 study.
The [archive reader](architecture.md) verified the first six of 18
terminal receipts for attempt `9d30d953319542d18be1a9c43b6f9467`.
Read Base and Copy as paired comparisons within each seed. Defer
selection until the two remaining treatments finish. The original
eight-token model and the 16-token copy start from the same
245,760-game Scratch model, registered lists and optimizer history.
Their first rollout digests differed on both seeds. Doubling identical
queries preserves the intended mathematical function but can change
floating-point operations. These arms measure the whole expansion
procedure. The planned Copy versus Split comparison has equal shapes
and requires identical starting rollouts.

Each arm trained 4,096 full TypeScript curriculum games on one 4090.
Both seeds ran concurrently. The table includes trainer startup and
saves and excludes evaluation. Values in the last column are changes
against Medium, Guarded and Past from the parent in percentage points
per training hour. None of these rates measure audited native speed.

| Seed | Tokens | Train seconds | Games/h | Choices/s | Transfer pp/h Corp / Runner |
| --- | ---: | ---: | ---: | ---: | ---: |
| 103 | 8 | 298.17 | 49,454 | 1,920 | +36.3 / -39.1 |
| 103 | 16 | 292.53 | 50,407 | 1,943 | -2.8 / -19.9 |
| 107 | 8 | 294.32 | 50,101 | 1,933 | +31.1 / -5.7 |
| 107 | 16 | 288.11 | 51,180 | 1,972 | +5.6 / -55.0 |

There were no capped games. Each rival has 144 openings. Transfer
combines three rivals and clusters by opening. The paired intervals
describe opening uncertainty within a seed.

| Seed | Seat | Rival | Eight | Sixteen | Difference, paired 95% (pp) |
| --- | --- | --- | ---: | ---: | ---: |
| 103 | Corp | Medium | 88 | 84 | -2.78 [-13.17, +7.61] |
| 103 | Corp | Guarded | 110 | 102 | -5.56 [-12.73, +1.61] |
| 103 | Corp | Past | 98 | 96 | -1.39 [-10.85, +8.07] |
| 103 | Corp | Transfer | 296 | 282 | -3.24 [-8.83, +2.35] |
| 103 | Corp | Hard | 55 | 51 | -2.78 [-11.19, +5.63] |
| 103 | Runner | Medium | 73 | 67 | -4.17 [-13.60, +5.27] |
| 103 | Runner | Guarded | 77 | 84 | +4.86 [-2.94, +12.67] |
| 103 | Runner | Past | 93 | 99 | +4.17 [-5.47, +13.80] |
| 103 | Runner | Transfer | 243 | 250 | +1.62 [-3.93, +7.17] |
| 103 | Runner | Hard | 44 | 46 | +1.39 [-7.25, +10.02] |
| 107 | Corp | Medium | 93 | 96 | +2.08 [-7.07, +11.24] |
| 107 | Corp | Guarded | 106 | 102 | -2.78 [-11.62, +6.06] |
| 107 | Corp | Past | 103 | 98 | -3.47 [-12.20, +5.25] |
| 107 | Corp | Transfer | 302 | 296 | -1.39 [-6.96, +4.18] |
| 107 | Corp | Hard | 68 | 72 | +2.78 [-6.87, +12.42] |
| 107 | Runner | Medium | 80 | 72 | -5.56 [-14.97, +3.86] |
| 107 | Runner | Guarded | 84 | 85 | +0.69 [-8.26, +9.65] |
| 107 | Runner | Past | 105 | 95 | -6.94 [-16.34, +2.45] |
| 107 | Runner | Transfer | 269 | 252 | -3.94 [-9.19, +1.32] |
| 107 | Runner | Hard | 56 | 47 | -6.25 [-16.14, +3.64] |

Hard's mirrored control won 88 Corp and 56 Runner on seed 103's deals,
82 Corp and 62 Runner on seed 107's. Against Hard, Copy gained four
Corp wins on one seed and lost four on the other. Its Runner changed
by +2 and -9 games. Every paired interval includes zero. With identical
initial queries, the copies can continue learning the same role.
Split tests breaking that symmetry after the first optimizer update.

### E143 · Server and breaker attention

The two optional [relation heads](architecture.md#attention-between-visible-cards)
test local reasoning from a trained Scratch policy. Neither uses examples
from another pilot or extra information about the opponent. Keep the
full v2 reference unchanged. The local queue is `cloud-relations-e143b`,
with 12 jobs and 597 files. Its dual plan digest is
`ee1f8af368556d51262a3c022e344057e08af2ebbfdf1fc1c8c2cf647fe65d82`.
Each arm starts from the same 245,760-game parent
`783c9547ac8eafcfa077464874a8cbbf86975a57f4d29304b3f552dabb74de29`.
Dry runs of the six scale commands verified the training seed, four
assignments per arm, both league opponents and two-pass settings.
Assignments match within a seed and differ across the two seeds.

| CPU check, seed 151 | Parameters | AdamW tensors with history after training | First four games, choices | Next four after reload |
| --- | ---: | ---: | ---: | ---: |
| Base | 2,610,307 | 104 | 681 | Not run |
| Server | 2,634,883 | 106 | 681 | 741 |
| Breaker | 2,634,883 | 106 | 681 | 741 |

A small CPU test used the staged trainer and Bun with four concurrent
games, two workers, two PPO passes and FP32. All three first trajectories
had digest `6c3795f3177188186fc290f336018787b2393d2ac40e54cdaa9192466840615e`.
Both heads learned nonzero output weights, reloaded the complete
optimizer and finished a second update. Both played the same second
trajectory on this tiny sample. A trajectory hash checks menus, actions
and results. It cannot establish identical distributions or gradients.
Separate CPU tests check neutral initial predictions, local addresses,
padding and resume rejections. These are preflight results. GPU time,
numerical agreement on the cloud workload and strength remain open.

### E144 · Does breaking symmetry help 16 tokens?

For both seeds the two 16-token policies had the same first rollout
hash. Split applied a centered perturbation of 1% of the original
query norm after the first optimizer step. Copy kept identical
starting queries. The E122 reader verified 12 of 18 terminal receipts,
including both within-shape comparisons, with no capped games.
Each policy trained for 4,096 games with two passes per update.
Changes compare Split to Copy within each seed. Each individual
rival contributes 144 openings per seat. Transfer groups 432 games
by opening for paired intervals.

| Seed | Seat | Rival | 8 tokens | Copy | Split | Split minus Copy, paired 95% (pp) |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 103 | Corp | Medium | 88 | 84 | 87 | +2.08 [-7.47, +11.64] |
| 103 | Corp | Guarded | 110 | 102 | 101 | -0.69 [-9.44, +8.05] |
| 103 | Corp | Past | 98 | 96 | 95 | -0.69 [-9.65, +8.26] |
| 103 | Corp | Transfer | 296 | 282 | 283 | +0.23 [-5.10, +5.56] |
| 103 | Corp | Hard | 55 | 51 | 60 | +6.25 [-1.77, +14.27] |
| 103 | Runner | Medium | 73 | 67 | 76 | +6.25 [-3.45, +15.95] |
| 103 | Runner | Guarded | 77 | 84 | 75 | -6.25 [-15.15, +2.65] |
| 103 | Runner | Past | 93 | 99 | 91 | -5.56 [-14.77, +3.66] |
| 103 | Runner | Transfer | 243 | 250 | 242 | -1.85 [-7.42, +3.72] |
| 103 | Runner | Hard | 44 | 46 | 41 | -3.47 [-11.98, +5.04] |
| 107 | Corp | Medium | 93 | 96 | 94 | -1.39 [-11.24, +8.46] |
| 107 | Corp | Guarded | 106 | 102 | 101 | -0.69 [-10.25, +8.87] |
| 107 | Corp | Past | 103 | 98 | 96 | -1.39 [-10.65, +7.87] |
| 107 | Corp | Transfer | 302 | 296 | 291 | -1.16 [-7.28, +4.96] |
| 107 | Corp | Hard | 68 | 72 | 57 | -10.42 [-20.02, -0.81] |
| 107 | Runner | Medium | 80 | 72 | 82 | +6.94 [-1.83, +15.72] |
| 107 | Runner | Guarded | 84 | 85 | 87 | +1.39 [-7.67, +10.45] |
| 107 | Runner | Past | 105 | 95 | 98 | +2.08 [-6.44, +10.61] |
| 107 | Runner | Transfer | 269 | 252 | 267 | +3.47 [-1.42, +8.36] |
| 107 | Runner | Hard | 56 | 47 | 49 | +1.39 [-7.67, +10.45] |

Copy trained at 50,407 and 51,180 games per hour, Split at 48,455
and 49,819, including process startup and saves but excluding evaluation.
These are full v2 development runs with selective timing. There is no
isolated estimate of the cost of the one-time perturbation here.

Corp against Hard gained nine wins on seed 103 and lost 15 on seed 107.
The latter nominal interval excludes zero, with many comparisons and
opposite signs across seeds. Relative to eight tokens, Split lost 13
and 11 Corp transfer wins and one and two Runner transfer wins. The
eight-token comparison also changes tensor shape and first trajectories.
The two 16-token arms provide no replicated improvement across seats.
Wait for the separate 32-token results before assessing expansion.

### E145 · Replication on 144 access openings

**Keep the full v2 strength reference.** Access links recovered 13
of the 56 missing Runner transfer wins in this panel. The estimate
remains uncertain. Processing all forced prompts with compact 6
still lost 45 Runner and 36 Corp transfer wins against Full.

Run from `game/` on the four completed E139 arms. Use `--partial` to
inspect progress without publishing comparisons from unfinished arms.

```sh
python -B bench/neural/access_trial_report.py .neural/access-b139 --continue-arm .neural/continue-b139a
```

All 104 state entries matched before evaluation, with the same
teacher-free Scratch weights at 245,760 games. The reader checks
their archived digests, the frozen rival, panel settings, control
results and deal schedule without deserializing weights. Each of
144 family pairs has one opening. Match by seed, index, identities
and registered lists. Starting hands are not recorded. Each candidate
played 1,152 games with no caps. Full generated 1,008 isolated
controls. The next three arms each reused all 1,008. The reference
fingerprint was `b6eb32abbe758deadd500080720f33a1814c550bdcc255e5ce38945f72fe1b5a`.

Each seat played 144 games against each opponent. Transfer combines
Medium, Guarded and Past with uncertainty clustered on the opening.
Hard control uses Hard in the candidate seat. Both profiles marked
Pass bypass only a sole Continue. Changes are paired percentage
points with nominal 95% intervals. Read this separately from the
48-opening pilot in E137.

| Seat | Rival | Hard control | Full | 6 all | 6 Pass | 8 Pass | 8 Pass minus 6 Pass | 8 Pass minus Full |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- | --- |
| Corp | Medium | 105 | 83 | 77 | 83 | 83 | Unchanged | +0.00 [-9.85, +9.85] |
| Corp | Guarded | 127 | 103 | 94 | 92 | 92 | Unchanged | -7.64 [-16.08, +0.80] |
| Corp | Past | 108 | 86 | 65 | 72 | 72 | Unchanged | -9.72 [-19.25, -0.20] |
| Corp | Transfer | 340 | 272 | 236 | 247 | 247 | Unchanged | -5.79 [-11.45, -0.13] |
| Corp | Hard | 79 | 51 | 47 | 41 | 41 | Unchanged | -6.94 [-16.54, +2.65] |
| Runner | Medium | 88 | 73 | 57 | 51 | 62 | +7.64 [+0.65, +14.62] | -7.64 [-17.87, +2.60] |
| Runner | Guarded | 113 | 88 | 79 | 77 | 76 | -0.69 [-7.24, +5.85] | -8.33 [-17.29, +0.62] |
| Runner | Past | 103 | 94 | 74 | 71 | 74 | +2.08 [-5.51, +9.68] | -13.89 [-23.07, -4.70] |
| Runner | Transfer | 304 | 255 | 210 | 199 | 212 | +3.01 [-0.90, +6.92] | -9.95 [-15.75, -4.16] |
| Runner | Hard | 65 | 51 | 27 | 38 | 39 | +0.69 [-6.13, +7.52] | -8.33 [-17.89, +1.23] |

Bypassing Continue on compact 6 gave Corp +2.55 points in transfer
[-3.00, +8.09] and Runner -2.55 [-8.01, +2.92]. Against Hard the
respective changes were -4.17 and +7.64 points. Both intervals
included zero. The Runner gain from the access link was concentrated
against Medium (+11 wins), with -1 against Guarded and +3 against Past.
All 576 Corp winners matched between the two Pass profiles.

Against Full, 8 Pass lost Runner transfer wins in eight of 12 Runner
families. Omitting any one family on either side left a Runner deficit
of 7.8 to 11.9 points. Six of 12 Corp families lost transfer wins.
These are exploratory counts with only 12 opposing openings per family.

| Input | Live CPU arena seconds | Live games/s | Candidate rows against scripted opponents | Skipped Continue vs Past |
| --- | ---: | ---: | ---: | ---: |
| Full | 454.9 | 2.53 | 300,051 | 0 |
| 6 all | 476.4 | 2.42 | 300,410 | 0 |
| 6 Pass | 330.8 | 3.48 | 160,594 | 47,117 |
| 8 Pass | 341.3 | 3.38 | 164,480 | 47,280 |

The live times exclude the controls. Past includes inference for both
pilots. Other jobs overlapped these CPU sessions, and game lengths
differ. Measure GPU training throughput separately.

### E146 · Do the links and forced prompts interact?

After inspecting E145, complete the two-by-two comparison with an
exploratory fifth arm on the same grid. Compact 8 now processes all
prompts. Estimate the effect of processing all prompts with 8 minus
the same effect with 6 on each deal. Compare against the earlier
full baseline and keep both seats and Hard separate. Reuse only
the control set specific to these openings. No confirmation games.

```sh
python -B bench/neural/access_trial_report.py .neural/access-b139 --continue-arm .neural/continue-b139a --access-continue-arm .neural/continue-e146
```

The fifth panel reused all 1,008 controls and played all 1,152 live games
with zero caps. All 104 model tensors matched the Full checkpoint.
The original four-arm comparisons were unchanged. With all prompts,
access links left the winner unchanged in all 576 Corp games.

| Runner | 6 all | 8 all | Full | 8 all minus 6 all, paired 95% (pp) |
| --- | ---: | ---: | ---: | --- |
| Medium | 57 | 66 | 73 | +6.25 [+0.71, +11.79] |
| Guarded | 79 | 87 | 88 | +5.56 [-0.17, +11.28] |
| Past | 74 | 83 | 94 | +6.25 [-1.29, +13.79] |
| Transfer | 210 | 236 | 255 | +6.02 [+2.40, +9.64] |
| Hard | 27 | 28 | 51 | +0.69 [-4.94, +6.32] |

Processing every prompt changed Runner transfer by +5.56 points
with the links and +2.55 without. The paired interaction was +3.01
[-1.93, +7.95]. Against Hard the two prompt effects were both
-7.64 points, interaction 0.00 [-8.85, +8.85]. Both Corp interactions
were zero. This leaves the interaction uncertain even though restoring
links with all prompts improved Runner transfer against all three
opponents. Keep this information available when training a new
representation. Full remains the reference.

Against Full, 8 all lost 36 Corp transfer wins (-8.33 points)
and four against Hard (-2.78). Runner lost 19 in transfer (-4.40)
and 23 against Hard (-15.97). The live CPU arena took 417.2 seconds.
The candidate processed 302,847 rows against scripted opponents.
The archived field `v8_all_minus_bypass` uses probabilities and the
same 144 openings as E145. These five arms are one development study.

### E147 · Complete four-way query expansion

**Keep eight latent tokens for subsequent trials.** Training 32 queries
for another 4,096 games failed to improve both seats consistently on
either Hard or transfer. On 103 the larger model gained eight transfer
wins as Runner but lost 13 as Corp. On 107 it lost 18 in each seat.
Every transfer interval for Wide versus Base includes zero.
The three transfer opponents contribute 432 games clustered by
opening. Inspect both seeds. This tests a short expansion of a trained
model. Starting a larger network from random weights remains open.

Use the [E122 reader](architecture.md) on the E142 attempt with
`--load --json` and without `--partial`. All 18 terminal archives and
10 paired comparisons passed their checks. No capped games. E142
and E144 contain the earlier arms. The 32-query model uses the same
1% split as the 16-query Split arm. The initial rollout digests differ
from the 8- and 16-query models on both seeds. Treat these results
as effects of the entire expansion procedure, including any numerical
differences. Intervals below are nominal paired 95% in points.

| Seed | Seat | Rival | Base 8 | Split 16 | Wide 32 | Wide minus Base | Wide minus Split |
| --- | --- | --- | ---: | ---: | ---: | --- | --- |
| 103 | Corp | Medium | 88 | 87 | 86 | -1.39 [-10.45, +7.67] | -0.69 [-10.82, +9.43] |
| 103 | Corp | Guarded | 110 | 101 | 99 | -7.64 [-14.89, -0.39] | -1.39 [-9.11, +6.33] |
| 103 | Corp | Past | 98 | 95 | 98 | +0.00 [-7.73, +7.73] | +2.08 [-7.47, +11.64] |
| 103 | Corp | Transfer | 296 | 283 | 283 | -3.01 [-7.82, +1.81] | +0.00 [-5.46, +5.46] |
| 103 | Corp | Hard | 55 | 60 | 57 | +1.39 [-7.25, +10.02] | -2.08 [-11.24, +7.07] |
| 103 | Runner | Medium | 73 | 76 | 67 | -4.17 [-13.41, +5.07] | -6.25 [-16.33, +3.83] |
| 103 | Runner | Guarded | 77 | 75 | 84 | +4.86 [-4.47, +14.19] | +6.25 [-2.85, +15.35] |
| 103 | Runner | Past | 93 | 91 | 100 | +4.86 [-5.24, +14.96] | +6.25 [-3.83, +16.33] |
| 103 | Runner | Transfer | 243 | 242 | 251 | +1.85 [-3.86, +7.57] | +2.08 [-3.83, +7.99] |
| 103 | Runner | Hard | 44 | 41 | 45 | +0.69 [-8.05, +9.44] | +2.78 [-6.27, +11.83] |
| 107 | Corp | Medium | 93 | 94 | 88 | -3.47 [-12.82, +5.87] | -4.17 [-13.60, +5.27] |
| 107 | Corp | Guarded | 106 | 101 | 106 | +0.00 [-8.42, +8.42] | +3.47 [-5.04, +11.98] |
| 107 | Corp | Past | 103 | 96 | 90 | -9.03 [-17.65, -0.41] | -4.17 [-13.41, +5.07] |
| 107 | Corp | Transfer | 302 | 291 | 284 | -4.17 [-9.15, +0.82] | -1.62 [-7.02, +3.78] |
| 107 | Corp | Hard | 68 | 57 | 60 | -5.56 [-14.57, +3.46] | +2.08 [-7.47, +11.64] |
| 107 | Runner | Medium | 80 | 82 | 74 | -4.17 [-13.60, +5.27] | -5.56 [-14.36, +3.25] |
| 107 | Runner | Guarded | 84 | 87 | 84 | +0.00 [-8.64, +8.64] | -2.08 [-9.17, +5.01] |
| 107 | Runner | Past | 105 | 98 | 93 | -8.33 [-18.09, +1.42] | -3.47 [-13.02, +6.07] |
| 107 | Runner | Transfer | 269 | 267 | 251 | -4.17 [-9.06, +0.73] | -3.70 [-8.22, +0.81] |
| 107 | Runner | Hard | 56 | 49 | 49 | -4.86 [-14.58, +4.86] | +0.00 [-8.85, +8.85] |

**Wall time.** Both RTX 4090s ran all four arms in sequence, each
with two PPO epochs and full v2 observations on selective timing.
All eight Runner transfer scores were below their respective parent.
For example, on seed 107 Base went from 271 to 269 and Wide from
271 to 251. Increasing the query count did not fix that decline.
Check the league and the balance between seats over a longer horizon.

| Seed | Arm | Games/h | Choices/s | Rollout s | PPO s | Training s | Transfer gain per training hour, Corp / Runner (pp) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 103 | Base | 49,454 | 1,920 | 174.59 | 112.12 | 298.17 | +36.3 / -39.1 |
| 103 | Copy | 50,407 | 1,943 | 169.69 | 111.50 | 292.53 | -2.8 / -19.9 |
| 103 | Split | 48,455 | 1,865 | 176.48 | 116.25 | 304.31 | +0.0 / -41.1 |
| 103 | Wide | 48,320 | 1,864 | 175.90 | 117.41 | 305.17 | +0.0 / -16.4 |
| 107 | Base | 50,101 | 1,933 | 172.85 | 109.64 | 294.32 | +31.1 / -5.7 |
| 107 | Copy | 51,180 | 1,972 | 166.50 | 110.31 | 288.11 | +14.5 / -55.0 |
| 107 | Split | 49,819 | 1,936 | 173.87 | 110.82 | 295.98 | +0.0 / -11.3 |
| 107 | Wide | 50,468 | 1,937 | 170.76 | 110.33 | 292.17 | -20.0 / -57.0 |

The hourly gains normalize short, noisy changes. Do not extrapolate.
Games/h includes both training processes, initialization and saves.
Across 16,384 games per GPU, seeds 103 and 107 achieved 49,144 and
50,387 games/h and 1,897 and 1,944 voluntary learner choices/s.
Rollouts took 58.1% and 58.4% of those envelopes. PPO took 38.1%
and 37.7%. From the first device dispatch to that lane's last paired
receipt on the controller, wall time was 1,897.0 and 1,864.0 seconds.
That includes panels, comparisons and overlapping backups, giving
31,092 and 31,644 games/h. Initial machine setup is outside both.
These selective-timing experiments cannot establish the independent
verification target of 100,000 full-timing games/h per GPU.

**Load.** Use the worker's clock for sampled utilization. The separate
telemetry log has 960 samples at two-second intervals and zero errors.
Over each lane's own training windows, mean busy time was 37.10%
and 36.33% on 601 and 586 polls. Peak sampled memory was 14,756 and
13,240 MiB. The 550 polls inside both windows after dropping the
boundary intervals gave 34.96% and 37.94%. Only 4.36% of those polls
had both devices at least 80% busy. During that overlap the container
used 12.70 of its 30.72 CPU cores on average. The joint statistic
drops different phases from each lane and reverses the apparent
ordering. These are poll averages. They do not measure achieved FLOPs
or identify the cause of the idle time.

### E148 · How often does the baseline lose Runner strength?

Return to the seven unmodified full v2 control arms in E123, E136
and E147. Count each seed once. The four variants in each Latents
trial share a parent, schedule and evaluation grid. Treating them as
four independent replications overstates the evidence for a trend.
Reread the complete local archives with `critic_replicates.py`
(`--scratch-only`), `context_replicates.py` and `latent_replicates.py`.
The parent and reserved rival hashes match across the seven controls.
All seven training seeds, deal namespaces and sets of training
assignments are distinct.

Counts are changes in wins from the parent on each control's own
development grid. Hard uses 144 per seat. Transfer combines Medium,
Guarded and Past for 432 games per seat. Each cell compares the
same openings before and after training.

| Study | Seed | Games | Corp transfer | Corp Hard | Runner Medium | Runner Guarded | Runner Past | Runner transfer | Runner Hard |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| context-a | 97 | 4,096 | -2 | +4 | -4 | +7 | +7 | +10 | -6 |
| context-b | 101 | 4,096 | +0 | -6 | -11 | +1 | -2 | -12 | +5 |
| latents-a | 103 | 4,096 | +13 | +4 | +0 | -2 | -12 | -14 | -4 |
| latents-b | 107 | 4,096 | +11 | +15 | +1 | -10 | +7 | -2 | +3 |
| critic-a | 17 | 8,192 | +10 | -2 | +6 | -7 | +4 | +3 | -1 |
| critic-b | 29 | 8,192 | +11 | +1 | +6 | +19 | -4 | +21 | -6 |
| critic-c | 43 | 8,192 | +1 | -5 | +2 | -4 | -5 | -7 | +5 |

At 4,096 games Runner transfer fell on three of four seeds. Its
largest loss across the four was against Medium (14 net lost wins).
At 8,192 it rose on two of three seeds, with a net gain of 14 against
Medium. Hard Runner fell by two net wins in each set. Corp transfer
added 22 net wins in each set. The sets have different seeds,
evaluation grids and sample counts. They cannot estimate the effect
of doubling training length. All started at the same 245,760-game
policy, so these observations cannot establish long-run behavior or
variation across independently initialized networks.

### E149 · Measure four horizons in the same Scratch runs

Use a single uninterrupted sequence per seed to separate the question
in E148 from differences in opponents and openings. Keep Scratch's
ordinary eight-token full v2 architecture, recent league, full critic
gradient, ordinary belief supervision and two PPO passes. Prioritize
transfer in each seat and report Hard separately. Neither Hard nor
the reserved neural rival participates in training. The Imitation seed
path is an immutable experiment input for the scale driver. It does
not supply the Scratch initial model or the learner's targets.

Start at long-f 245,760. Use seeds 163 and 167 with independent deal
prefixes `horizon-a` and `horizon-b`. Keep one 144-opening development
grid per seed for all five panels. From `game/`, run the following
command in the pinned training environment and use the B prefix and
seed 167 throughout the second command.

```sh
python -B bench/neural/scale.py .neural/horizon-a-scratch-base --from-run .neural/long-f --at 245760 --total 262144 --lane scratch --imitation .neural/study/imit-v2.pt --rival .neural/long-d/imitation-049152.pt --deals horizon-a --runtime bun --control-cache .neural/horizon-a-controls --eval-games 144 --games 1024 --workers 16 --parallel 1024 --binary --registration-prefix --headless --persistent --bucket --bf16 --deterministic --cuda-graphs --ordinary-beliefs --temperature .6 --resident --training-seed 163 --eval-every 4096
```

Compare each checkpoint to the common starting panel. The primary
endpoint is +16,384 games. The three intermediate checkpoints at
+4,096, +8,192 and +12,288 help distinguish early declines from
persistent declines. Keep all five measurements. No early selection,
change in opponents or picking a preferred checkpoint using Hard.
Report the wall time including the intermediate panels separately.

The local package `cloud-horizon-e149` has dual plan digest
`bade3d071d5e540fe346fe308f9636e3fc3d8890e115cbf575b0f2ae05d372c8`.
Both staged scale commands passed preflight with 16 distinct training
assignments per seed, eight league blocks and the planned endpoints.
This verifies scheduling only. The default schedule elsewhere still
checks 4,096 games, absolute multiples of 16,384 and the final point.
A non-default interval is relative to the start of the fork and is
pinned for resumption.

Use the research Python environment to check the pinned plan before
launch and compare the five panels after completion.

```sh
python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e149 --preflight
python -B bench/neural/horizon_replicates.py ATTEMPT --controller LOG --json
```

The reader expects eight training blocks, five matching panels and an
uninterrupted command log per completed run. Its training clock stops
at the launch of each panel and restarts with the next training process.
Use `training.with_intermediate_panels_s` from the first training launch
to the final panel launch for the clock including three intervening
evaluations. Each `curve[].inclusive_s` starts at the parent panel
launch and includes evaluations through the given checkpoint. It ends
at the next training launch or the last write of the archived worker
report. Verify that report against the receipt and require its final
summary to match the endpoint. Without a usable terminal timestamp,
the final inclusive time and rate are unavailable. All clocks exclude
remote staging before launch and subsequent archive transfers.

`--partial` accepts one fully completed seed while the other runs.
A resumed run with missing original launches needs separate analysis.
The reader authenticates checkpoint files against the controller's
receipts without loading model tensors. A synthetic archive exercised
all eight blocks and the five measurements before launch.

### E150 · Four consecutive audited updates with catalogue padding

**Use catalogue padding for the next comparable native Scratch run.**
Set `--catalogue-padding` explicitly. Keep all frozen comparisons and
existing resume settings intact. Each PPO pass spreads empty rows over
128 copies with no gradient. A real hidden card at index zero keeps its
own gradient. Inference and independent TypeScript checks stay fixed.

Run the existing verifier on `cloud-padding-e124` from `game/`.

```sh
python -B bench/neural/dual_pair_report.py .neural/cloud-padding-e124/attempt-0845d06ab98d45a5bf87cc641093a1b1 --controller .neural/cloud-board-e116/after7.log --json
```

Use the full v2 parent at 245,760, transferred to compact 6 Pass,
seed 53, four consecutive 432-game batches from `padding-d`, 384
slots, six simulator threads and 12 referee workers per GPU.
The two RTX 4090s tested opposite orders on the same machine.
Count the 1,728 distinct games once. Each execution had 1,359,688
steps and 612,965 voluntary decisions. No replay or dispute. Across
all four updates, both orders and both devices, the verified actions,
independent checks, behavior and rollout hashes, both epoch records
and numbered tensor storage bytes matched. This includes model
and optimizer tensors. Configuration metadata differs by treatment.

The process clock includes startup, simulator, referee, recovery,
credit, staging, two PPO passes and saves. The warm rate pools the
last three iteration clocks. It excludes startup. The rows below
are repeated measurements of one workload.

| Slot | Mode | Process s | Games/h | Choices/s | Warm games/h | PPO s | Stage s | Peak allocated MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | Dense first | 177.25 | 35,095 | 3,458 | 36,930 | 99.86 | 13.11 | 6,705 |
| 0 | Padding second | 154.16 | 40,353 | 3,976 | 41,517 | 81.81 | 13.19 | 6,710 |
| 1 | Padding first | 157.52 | 39,491 | 3,891 | 41,454 | 81.47 | 12.70 | 6,710 |
| 1 | Dense second | 166.82 | 37,291 | 3,674 | 39,149 | 100.50 | 9.06 | 6,705 |

Process throughput rose 15.0% and 5.9%. PPO time fell 18.1% and
18.9%. Other phase timings varied, especially staging on slot 1.
Both devices ran jobs during 164 of 243 polls. Mean GPU busy time
in those polls was 50.6% on both. There were zero sampling errors.
This includes different treatments and phases. The controller took
460.75 s from the simultaneous first dispatch to the second verified
terminal backup, including both arms and the cross-checks. No strength
panel ran during this timing trial. Verify again after changing model,
encoder, device or update settings.

At this workload 100,000 games/h needs 62.21 s per 1,728 games.
Even the faster padded PPO alone took 81.47 s. Padded rollout with
verification took 48.27 and 51.09 s. Reducing those costs together
is necessary. Next measure the independent effects of bounded links,
credit overlap and recurrent batching. Preserve both PPO passes.
Physical timing alone cannot justify relaxing independent verification.

### E151 · Do shorter link ranges justify changing the learner?

The E127 run used two independent Scratch captures on the same
dual 4090 worker. Each lane regenerated 432 Native C2 games from
its own initial checkpoint and seed schedule. The worker reported
432 TS verifications per lane, no repairs, disputes or graph OOMs.
Use the following offline check from `game/` with the corresponding
controller log. It reads one size-limited text member per archive,
checks the plan and receipt hashes and recomputes the warm summaries.

```sh
python -B bench/neural/index_replicates.py .neural/cloud-links-e127/attempt-db202f4750344eeabf300e70acb8a1ea --controller .neural/cloud-links-e127/after9.log
```

Both the rollout evidence and trained dense controls match the
corresponding earlier Moves captures. The archives contain no action
tapes for an additional independent replay. Each clock below includes
staging and two BF16 PPO passes at length 16 and batch 1,024. It
excludes generation, verification and the final FP32 probe. Discard
the first run per arm and take the mean of two warm runs, with order
reversed between repeats. Compare within a slot.

| Slot | Dense s | Bounds s | Padding s | Padding + bounds s | Routed elements retained | Throughput change from padding |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 26.764 | 26.380 | 21.734 | 21.047 | 49.26% | +3.26% |
| 1 | 27.362 | 27.462 | 22.597 | 22.991 | 48.94% | −1.71% |

All 24 trials reproduced the dense state and training metrics for
their own capture. Maximum reported parameter, optimizer and probe
drift was zero. Adding bounds to padding cost 0.410 and 0.379 extra
seconds of staging. Update time changed from 20.389 to 19.292 s
on slot 0 and 21.130 to 21.145 on slot 1. The paired warm throughput
ratios were 0.991 and 1.078 on slot 0, 0.993 and 0.973 on slot 1.
Only one of the four repeats sped up. Keep padding alone for the
next integrated comparison. There were 159 overlapping polls out
of 176, zero errors and mean GPU busy fractions of 63.7% and 62.1%
on those polls. Those measurements include different phases.

#### Skip the projections too

An isolated `prefix-padding` benchmark computes the earliest source
or destination of either message channel across each minibatch.
Skip the preceding rows in both projections. Preserve every address
and destination, including collisions, then pad the zero delta before
normalization. With no links, retain one row so both projections still
participate in backward. The original dense path handles the probe.

```sh
python -B bench/neural/index_bench.py .neural/native-c2/scratch --iteration 0 --device cpu --exe EXE --runtime BUN_EXE --games 4 --audit-workers 1 --epochs 2 --repeat 1 --arms links-padding prefix-padding --require-exact
```

This strict check **rejected** the new arm on four audited Scratch
games, 1,757 rows and 1,589 voluntary choices per pass. It skipped
157,888 of 545,696 message rows (28.9%). Rounded metrics agreed and
the repeats reproduced themselves. Maximum absolute differences
were 1.60e−7 in parameters, 9.31e−10 in AdamW and 4.77e−7 on the
probe. Changing matrix dimensions can change gradient summation.
One warm CPU trial cannot establish accelerator speed. Leave this
out of training. The more consequential opportunity is still reducing
the cost of processing live and padded board rows through attention.

### E152 · Does compact conversion lose information in memory or in the row?

Replay the same 12 + 12 Heads B/C opening trajectories as E134.
Freeze long-f Scratch at 245,760 games. In the commands below, TRACE
is `.neural/ts-129-heads-b/control` or the equivalent C directory.
The original reference hash for the replay was
`977eb969715b709e188d55c96151e86adcf36c452b6f455316df8a52f0cc02b8`.
E155 later changed the evaluation driver. No labels, scripted moves
or parameter updates entered these probes.

```sh
python -B bench/neural/memory_drift.py TRACE --checkpoint .neural/long-f/scratch-245760.pt
python -B bench/neural/memory_drift.py TRACE --checkpoint .neural/long-f/scratch-245760.pt --forced-passes
python -B bench/neural/pass_facts.py TRACE --checkpoint .neural/long-f/scratch-245760.pt
```

For each seat and game, start two zeroed GRUs. Follow the same recorded
choices with full and compact 8 inputs. Full always consumes every
prompt. At each retained decision, take each GRU state **before**
the current observation. Exchange those states for one forward step
and discard the result after scoring. Only the uninterrupted streams
advance. The current row includes explicit memory such as the previous
action, server history and prompt fields. These are sensitivity tests
on fixed trajectories. The mixed representations cannot be played
as policies. Their effects can interact.

Each cell gives changes in most likely move from full and mean
forward KL at temperature 0.6, pooled by voluntary decision. Each
column uses the same 2,174 Corp or 5,919 Runner decisions.

| Seat | Compact processing | Both compact | Only prior GRU compact | Only current row compact |
| --- | --- | ---: | ---: | ---: |
| Corp | Skip sole Continue | 200 / .12605 | 90 / .02113 | 166 / .10030 |
| Runner | Skip sole Continue | 268 / .06599 | 85 / .00621 | 253 / .06536 |
| Corp | Every prompt | 114 / .07070 | 16 / .00063 | 114 / .07033 |
| Runner | Every prompt | 184 / .04537 | 20 / .00025 | 178 / .04376 |

The current-row change produced greater KL in 24/24 Corp histories
and 23/24 Runner histories with bypass, and all 48 histories without
it. Replaying each stream with its own prior passed the logit and
value tolerance checks. One full Corp top choice changed under
single-step batching in each comparison, zero compact or Runner
choices. Tiny counts should be interpreted accordingly.

After at least one sole Continue, changing the prior alone produced
mean KL .03513 in 1,166 Corp decisions and .03253 in 914 Runner
decisions with bypass. Elsewhere those figures were .00494 and
.00140. The kinds of decisions following passes can differ.

#### Keep explicit observations without running the GRU

Generate compact 8 inputs with and without bypass. Require identical
full rows and check that the only retained-row differences are the
previous action, Runner visits, success or root age. Swap the two
groups of facts independently. Keep the compact action encoding.
All four comparisons process 2,515 Corp and 6,628 Runner rows. This
is 9,143 neural rows instead of 18,319 when observing every prompt.
The last action differed on 1,411 Corp and 1,133 Runner rows. The run
history differed on 252 Runner rows.

| Facts retained from sole Continue | Corp changes | Corp KL | Runner changes | Runner KL |
| --- | ---: | ---: | ---: | ---: |
| None | 200 | .12605 | 268 | .06599 |
| Last action | 169 | .09464 | 222 | .04974 |
| Run history | 200 | .12605 | 265 | .06112 |
| Both | 169 | .09464 | 208 | .04527 |

The last action reduced disagreement on both seeds for both seats.
Runner KL with both records was close to processing every prompt,
although 24 more top choices differed. Check actual play separately.

### E153 · Split visible links, face attributes and run history

Use compact 8 without bypass to isolate the remaining input changes.
Use the E152 replay protocol and temperature. Recompute a separate
recurrent history for every condition. No restored layout may
redirect a pointer to a previous action or subroutine. When the
full and compact focus differ, replace the focus and all its
addresses together. Keep compact captions, previews, state, choice
ordinal, root age and subroutine rows unchanged.

```sh
python -B bench/neural/structure_probe.py TRACE --checkpoint .neural/long-f/scratch-245760.pt
```

| Restored fields | Corp changes | Corp KL | Runner changes | Runner KL |
| --- | ---: | ---: | ---: | ---: |
| Compact 8 | 114 | .07070 | 184 | .04537 |
| Current action and focus | 114 | .06219 | 155 | .02446 |
| Last action identity and coordinates | 115 | .07071 | 186 | .04521 |
| A. Both link changes | 114 | .06192 | 157 | .02428 |
| Face attributes | 99 | .06407 | 164 | .04455 |
| Server traversal | 116 | .07139 | 184 | .04543 |
| B. Both board changes | 101 | .06483 | 165 | .04462 |
| Visits and success | 114 | .07070 | 184 | .04537 |
| Unresolved stops | 114 | .07070 | 115 | .03140 |
| C. Both history changes | 114 | .07070 | 115 | .03140 |
| A + B | 101 | .05645 | 134 | .02339 |
| A + C | 114 | .06192 | 85 | .00967 |
| B + C | 101 | .06483 | 89 | .03087 |
| A + B + C | 101 | .05645 | 56 | .00902 |

The joint changes reduced Runner disagreement from 91 to 29 on B
and 93 to 27 on C. The current action and focus accounted for most
of the link effect. The unresolved-stop field is derived from the
full player's retry logic. Its sensitivity suggests testing learned
memory of observed run events. Do not import the scripted retry
heuristic into teacher-free learning. The joint treatment left
substantial Corp disagreement and measures fidelity to a frozen
policy, with no evidence yet about learning speed or wins.

### E154 · Fresh manual-timing replay with reaction listeners

Use the E138 listener-audit executable and Bun preload. Generate
eight non-overlapping shards per pool with `--start` values 0 to 896
in increments of 128. Use `standard` or `varied` consistently
for POOL in both flags. Stream the TypeScript oracle directly to
the Rust verifier.

```sh
bun --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --pool POOL --seed e154-fresh-POOL --mode random --games 128 --start START --access-links --listeners | EXE verify -
```

| Pool | Completed | Menus and observations | States | Chance samples |
| --- | ---: | ---: | ---: | ---: |
| Standard | 1,024 | 687,463 | 688,487 | 199,360 |
| Varied | 1,024 | 665,323 | 666,347 | 201,971 |

All 16 shards passed with zero mismatches, unsupported cases or
truncations. The 613 registered designs cover the printed catalogue.
Listener checks covered all 1,354,834 states. Across 30,980 windows
there were 34,217 matches on 301 distinct registrations and 34,152
firings on 300. These are random legal games with compact 8 and
every timing prompt. They do not prove that all effects fired or
that a trained policy follows the same distribution. Keep independent
verification on every rollout.

### E155 · Do the explicit Continue records improve play?

After E152, run the [two CPU development panels](README.md) with
the same frozen Scratch copy, fresh `pass-facts-a155-dev` openings,
eight Bun workers, 96 slots and temperature 0.6. Keep manual timing,
the full Past rival and both registered lists. Both policies bypass
a sole Continue without a recurrent step. Only the second records
the selected action and public run observations. The original pilot
is unchanged unless `--pass-facts` is explicitly requested.

The two panels played 384 challenger games each. All 336 controls
were run once, then reused with identical full outcomes including
lengths. Zero caps. The reference fingerprint was
`05d38332d469ddf22ba1ee1f0d6793c56da0bc3128ed7565f48c570b6fc40ad4`.
Compare 48 openings per opponent and seat, 144 games for the three
transfer opponents together. Intervals are nominal paired 95% in
percentage points, clustered by opening.

| Seat | Opponent | Hard control wins | Skip wins | Explicit wins | Explicit minus skip |
| --- | --- | ---: | ---: | ---: | --- |
| Corp | Medium | 40 | 23 | 27 | +8.33 [−6.92, +23.59] |
| Corp | Guarded | 43 | 33 | 24 | −18.75 [−33.81, −3.69] |
| Corp | Past | 36 | 18 | 23 | +10.42 [−4.16, +24.99] |
| Corp | Transfer | 119 | 74 | 74 | 0.00 [−8.48, +8.48] |
| Corp | Hard | 26 | 11 | 12 | +2.08 [−12.78, +16.95] |
| Runner | Medium | 31 | 16 | 21 | +10.42 [−8.26, +29.09] |
| Runner | Guarded | 36 | 23 | 21 | −4.17 [−20.63, +12.30] |
| Runner | Past | 36 | 28 | 28 | 0.00 [−17.51, +17.51] |
| Runner | Transfer | 103 | 67 | 70 | +2.08 [−9.65, +13.82] |
| Runner | Hard | 22 | 18 | 12 | −12.50 [−29.64, +4.64] |

Live arenas took 104.13 and 105.75 seconds in that order. Against
scripted opponents the candidates processed 51,681 and 55,948 rows.
Against Past they omitted 16,498 and 16,612 neural calls respectively.
Game lengths and concurrent CPU work varied. These are diagnostic
clocks with no estimate of native training speed.

Keep the original bypass behavior. The lower replay KL did not yield
a clear transfer gain in either seat. The Guarded Corp loss and the
Runner result against Hard warrant caution, particularly with multiple
opponents and only 48 openings. This is one frozen transfer without
training. Leave the Rust profile and active comparisons unchanged.

### E156 · Two more Scratch controls before changing depth

The Windows controller log contains a localized dash before the
first launch record. The offline readers now start at the first
`dual plan` line and decode the protocol strictly as UTF-8.
The original bytes remain in place. Corruption within the protocol
still fails. Use this partial report until both seeds finish.

```sh
python -B bench/neural/structure_replicates.py .neural/cloud-depth-e125/attempt-afe17a06040746fd9d628d5c1c2c4fcf --controller .neural/cloud-links-e127/after9.log --partial --json
```

The first two terminal archives matched the controller digests.
Both controls trained from full v2 Scratch at 245,760 with the
original three blocks. Each used 4,096 games. The assignments were
disjoint between seeds. Each row compares wins before and after
the continuation on that seed's development openings. The Hard
opponent uses 144 games per seat. Transfer includes Medium, Guarded
and Past for 432 games per seat. Brackets give paired 95% intervals
on the change in percentage points.

| Seed | Seat | Transfer | Transfer interval | Hard | Hard interval |
| --- | --- | --- | --- | --- | --- |
| 109 | Corp | 285 → 303 | [−1.18, +9.51] | 65 → 62 | [−10.61, +6.44] |
| 109 | Runner | 249 → 251 | [−5.00, +5.93] | 51 → 57 | [−5.07, +13.41] |
| 113 | Corp | 283 → 297 | [−1.84, +8.32] | 58 → 66 | [−3.25, +14.36] |
| 113 | Runner | 240 → 229 | [−7.74, +2.65] | 52 → 59 | [−4.47, +14.19] |

The seed 113 Corp game against Guarded on opening 24 reached the
3,000-step development cap at turn 118. It counts as a nonwin.
The two training windows were 302.68 and 297.39 seconds, equivalent
to 48,716 and 49,584 games/hour. Both are full-v2 selective timing
runs with the TypeScript engine. They do not measure audited native
throughput. Wait for the matched forks before judging depth.

### E157 · Width at a fresh Scratch start

**Question.** Does increasing width at fixed depth improve transfer
early enough to justify its cost? A 256-wide network cannot inherit
the full 192-wide tensors without choosing a conversion. Start both
from scratch. This is a learning speed test over 32,768 games per
arm. It cannot settle eventual strength after long training.

| Development deals | Training seed | Device | First | Second |
| --- | ---: | ---: | --- | --- |
| width-a | 173 | 0 | 192 | 256 |
| width-b | 179 | 1 | 256 | 192 |

Use full v2 with eight latents, eight heads, three backbone blocks,
ordinary shared belief and mechanics losses, two PPO passes and the
original lag schedule. These widths have 2,610,307 and 4,496,211
parameters. Changing width also changes head dimension and recurrent
capacity. The new `--scratch-width` arms initialize from their own
training seed. Zero only the last actor and value projections for
uniform legal choices and zero value on the first rollout. Start each
optimizer empty. Hash the supervised file for provenance only.
Reserve the separate frozen Imitation network for evaluation.
The initial rollout must match across widths within seed. Expect
their later policies and their own past opponents to diverge.

Use `width_replicates.design()` for the exact jobs and lane order.
The frozen package retains E149's TypeScript rules and evaluation
code, changes only `scale.py` and adds `width_start.py`. The GPU
uses Bun 1.4.4, selective timing and 16 simulation workers per job.
This comparison uses the TypeScript reference throughout. Its rate
does not count toward the native audited throughput goal.

```sh
python -B bench/neural/width_replicates.py .neural/cloud-width-e157 --preflight
python -B bench/neural/width_replicates.py .neural/cloud-width-e157/attempt-... --controller .neural/cloud-width-e157/after13.log
```

The preflight matched all 32 assignment digests within each pair,
64 distinct across seeds. Each block contains two 1,024-game
rollouts. Evaluate only at zero and 32,768 on the same 144 fresh
openings per seed. Report Medium, Guarded, Past, their combined
transfer result and Hard by seat. Use paired opening intervals,
compare gains per training hour and report completed games alongside
scheduled games. Keep both seeds separate and confirmation sealed.
The process clock covers the first trainer launch through the final
panel launch. It includes saves and restart overhead between blocks.
A missing earlier launch record invalidates that timing comparison.

At resume verify the initial bytes, the chain of parent and opponent
digests, teacher-free ancestry, parameter layout, update counts and
AdamW state. A partial backup can omit the untrained model. Rebuild
it only when its SHA-256 matches the original experiment. The
operator reads checkpoint bytes as hashes and requires all 17
snapshots for terminal scoring. Use `--partial` only for completed
jobs at the front of each device's queue. Compare after both widths
on that seed have terminal receipts.

A CPU smoke run at seed 173 completed two games, restarted, then
completed two more at each width. The first rollouts had identical
hashes and 181 voluntary decisions. Both optimizer clocks advanced
from two to four. These checks carry no strength evidence.

A second CPU check used the frozen package at seed 179. Both widths
finished all six scheduled games in three blocks of two. The assignment
digests matched between arms in every block. Each third block used its
own verified game-two model as the lag opponent and its own game-four
model as the parent. These tests do not measure GPU learning speed.

### E158 · Which physical card does the prompt refer to?

Replay the two Heads control traces from step zero using the original
action indices. Compare compact 8 against the seat-visible action and
focus links from E153. Resolve the exact projected copy, including a
separate focus row when that copy is off the board. Never use print
identity to choose between copies. Leave all other compact features
and the previous choice supplied to both projections fixed. The
diagnostic keeps its own linked history per acting seat.

```sh
bun test bench/rust/link_probe.test.ts
bun bench/rust/link_probe.ts --start 24 --games 48 .neural/ts-129-heads-b/control .neural/ts-129-heads-c/control
```

Repeat with `--forced-passes` to bypass lone Continue prompts. The
first two exploratory samples used 12 games per seed at offsets zero
and 12. Of 1,198 and 1,749 changed action rows, 1,018 and 1,313
respectively lacked their visible focus as the source. The table uses
only the next 96 games, 48 per seed. It includes every timing prompt.

| Acting seat | Options | Changed rows | Changed chosen rows | Missing focus as source | Changed voluntary menus | Focus-only menus |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp | 118,303 | 3,197 | 1,286 | 3,197 | 1,695 / 10,244 | 209 |
| Runner | 132,834 | 3,304 | 913 | 2,185 | 1,942 / 25,809 | 2,405 |

Of those 5,382 missing sources, 1,713 involved a visible duplicate.
The Runner also had two existing sources redirected to focus, 20
access-tool links, 1,090 single-server run targets and seven dynamic
targets for ice now in Archives. All 377 quoted ice targets matched.
No trigger subject appeared naturally. Explicit tests exercise target
precedence, detached focus, duplicate cards, a moved ice and history.

Bypassing forced Continue preserved every changed-option count.
The number of menus carrying changed previous-choice features went
from 1,224 to 1,219 as Corp and 870 to 868 as Runner. Prioritize
physical focus resolution separately from the synthetic access
placeholder. Measure the resulting player on fresh openings before
changing a default. No learner, policy or deployed encoder changed.

### E159 · Two extra blocks and a third board read

**Keep three blocks for continued training.** Expanding to five
blocks with two board reads raised Corp wins against Hard in both
seeds, but Runner lost ground against Hard in both. Corp transfer
fell slightly in all four comparisons with the original. A third
read did not reproduce the Corp gain. A short intervention on a
trained parent leaves open whether depth helps from a fresh start.

Use the [depth design](architecture.md#depth-at-fixed-width-and-token-count)
and the original terminal archives. Both seeds matched the starting
panels, controls, first rollout and all four training assignments
within seed. Training draws were disjoint across seeds. Both devices
completed all scheduled training games. Keep the single capped
baseline development nonwin from [E156](#e156--two-more-scratch-controls-before-changing-depth).

```sh
python -B bench/neural/structure_replicates.py .neural/cloud-depth-e125/attempt-afe17a06040746fd9d628d5c1c2c4fcf --controller .neural/cloud-links-e127/after9.log --load --json
```

Endpoint wins sum the two development seeds for description only.
Each opponent column uses 288 games per seat. Transfer sums Medium,
Guarded and the reserved Past network over the same openings. The
Hard control uses the identical lists and deals with Hard replacing
the candidate. Count it once per seed.

| Seat | Blocks / reads | Hard | Medium | Guarded | Past | Transfer / 864 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Corp | 3 / 2 | 128 | 203 | 203 | 194 | 600 |
| Corp | 5 / 2 | 142 | 199 | 199 | 193 | 591 |
| Corp | 5 / 3 | 124 | 201 | 192 | 199 | 592 |
| Corp | Hard control | 183 | 238 | 229 | 220 | 687 |
| Runner | 3 / 2 | 116 | 139 | 167 | 174 | 480 |
| Runner | 5 / 2 | 107 | 140 | 166 | 188 | 494 |
| Runner | 5 / 3 | 109 | 135 | 162 | 179 | 476 |
| Runner | Hard control | 105 | 172 | 196 | 177 | 545 |

The two-read Runner gain of 14 transfer wins came entirely from
Past. Medium rose by one and Guarded fell by one. Against Hard the
original Runner beat the matched control by 11 wins even though its
absolute rate was only 40.3%. The matched Corp control won 63.5%.
The 70% target remains an absolute requirement in each seat.

Differences from three blocks are in percentage points. Each paired
95% interval clusters on that seed's 144 openings. There are many
comparisons and only two training seeds.

| Seed | Reads | Seat | Hard change | Transfer change |
| ---: | ---: | --- | ---: | ---: |
| 109 | 2 | Corp | +2.78 [−6.67, +12.23] | −1.39 [−6.16, +3.38] |
| 109 | 2 | Runner | −2.08 [−11.03, +6.87] | −2.08 [−8.06, +3.90] |
| 113 | 2 | Corp | +6.94 [−2.25, +16.14] | −0.69 [−5.58, +4.19] |
| 113 | 2 | Runner | −4.17 [−13.41, +5.07] | +5.32 [+0.03, +10.62] |
| 109 | 3 | Corp | +0.69 [−8.05, +9.44] | −0.93 [−6.23, +4.38] |
| 109 | 3 | Runner | −1.39 [−10.85, +8.07] | −3.24 [−8.52, +2.04] |
| 113 | 3 | Corp | −3.47 [−13.40, +6.45] | −0.93 [−5.91, +4.06] |
| 113 | 3 | Runner | −3.47 [−12.41, +5.47] | +2.31 [−2.90, +7.53] |

Comparing five blocks directly, the third read cost 3 and 15 Corp
wins against Hard and gained one Runner win on each seed. The seed
113 Corp change was −10.42 points [−20.77, −0.07]. Runner transfer
fell by 5 and 13 wins. Keep these as exploratory results.

Sum each terminal report's `own_families` wins over seeds. Every
family has 24 Hard games and 72 transfer games. The original Corp
ranged from 1 to 18 Hard wins per family and Runner from 4 to 16.
Five blocks with two reads improved 7 of 12 Corp families against
Hard, tied three and lost two. Runner improved only two, tied four
and lost six. Against the matched Hard control the expanded Corp
led in only two families. At 24 games per family individual ranks
are uncertain.

| Seed | Blocks / reads | Training s | Games/h | Choices/s | PPO s | Peak allocated MiB |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 109 | 3 / 2 | 302.68 | 48,716 | 1,863 | 120.0 | 7,104 |
| 109 | 5 / 2 | 311.46 | 47,343 | 1,809 | 126.3 | 7,336 |
| 109 | 5 / 3 | 307.34 | 47,978 | 1,807 | 121.7 | 7,774 |
| 113 | 3 / 2 | 297.39 | 49,584 | 1,892 | 116.5 | 4,944 |
| 113 | 5 / 2 | 308.71 | 47,766 | 1,842 | 125.7 | 5,192 |
| 113 | 5 / 3 | 306.14 | 48,166 | 1,827 | 120.1 | 7,532 |

Both GPUs were inside verified training windows for 446 samples
covering 886 seconds. Mean GPU busy time was 37.4% and 36.3%.
Both reached 80% on 6.1% of samples. This measures kernel activity.
The rates exclude evaluation and remote backup. The TypeScript
selective-timing workload differs from the audited Rust workload.
No confirmation deals were opened.

### E160 · Overlap credit calculation with the last independent checks

**Use `--overlap-credit` alongside `--catalogue-padding` for the next
comparable native Scratch trial.** Keep the checks before staging,
both optimizer passes, frozen queues and existing resume settings.
The three-second to four-second process gains merit replication on
fresh workloads. They do not close the gap to 100,000 games/h.

```sh
python -B bench/neural/dual_pair_report.py .neural/cloud-credit-e129/attempt-9cfe23beb81d4632847e720584b132a8 --controller .neural/cloud-credit-e129/after14.log --json
```

The two devices ran opposite orders on the same 1,728 games as
[E150](#e150--four-consecutive-audited-updates-with-catalogue-padding).
Use four updates of 432 games with seed 53, compact 6 Pass, six
simulator threads, 384 slots and 12 independent referees per device.
The offline reader verified the launch, both archives, ordered
registrations, choices, independent audit records, behavior and
rollout hashes, PPO metrics and checkpoint bytes at all four update
boundaries across all four executions. Each execution had 612,965
voluntary choices, zero replays and zero disputes. All eight
speculative batches survived verification. The separate E129
repair tests cover discarded calculations. No strength panel ran.

| Slot | Mode | Process s | Games/h | Choices/s | Warm games/h | Rollout + credit s | Residual audit s | PPO s |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | Serial first | 164.28 | 37,868 | 3,731 | 39,547 | 63.63 | 7.02 | 78.77 |
| 0 | Overlap second | 159.91 | 38,902 | 3,833 | 40,970 | 56.49 | 0.24 | 81.47 |
| 1 | Overlap first | 157.50 | 39,496 | 3,892 | 41,510 | 57.62 | 0.37 | 79.59 |
| 1 | Serial second | 160.63 | 38,726 | 3,816 | 40,885 | 61.34 | 7.21 | 79.44 |

Process time includes startup, independent verification, credit,
staging, two PPO passes and saves. Warm rates pool rounds 1 to 3.
Audit wait is inside rollout. Credit includes 7.56 and 8.05 seconds
of early work in the overlap arms. Process throughput rose by
2.73% and 1.99%. Warm throughput rose by 3.60% and 1.53%. Both GPUs
had jobs active for 160 telemetry samples with mean busy times
45.8% and 45.6%. Allocation peaked at 6,900 MiB per process.
At 100,000 games/h this batch needs 62.21 seconds. PPO alone still
takes longer. Prioritize the next sequence batching and aggregation
measurements before larger timing studies.

The operator clock from simultaneous dispatch until both R2
receipts was 956.12 seconds, including two runs per GPU, comparisons
and backup. A direct SSH failure sent the two 231 MB transfers over
the Vast relay. The samples cover 493 polls in total. A transient
telemetry fetch failed and a later read recovered the series. Keep
the transfer cost visible separately from the training clock.
All four runs reuse the same games. Do not add either their games
or their rates to estimate independent training volume.

### E161 · Checkpoint reuse without an earlier archive

A terminal Credit comparison saves four identical checkpoint pairs.
In the original E160 transfer the empty local cache prevented the
worker from checking for duplicate bytes within the first snapshot.
For newly started controllers with snapshot deltas enabled, scan
these paired jobs even on an empty cache. Keep the first occurrence
of each byte sequence and refer to it by digest and length. Rebuild
and verify the entire tar before publication. Retention and restore
still use complete archives.

Repacked both verified E160 archives offline with an empty index and
restored each independently. The input and restored uncompressed tar
SHA-256 matched, including every header, training log and optimizer
state. Each reused four checkpoints. Both tests ran locally.

| Slot | Original bytes | Transfer bytes | Pack s | Restore s |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 230,950,390 | 116,332,097 | 4.80 | 7.34 |
| 1 | 230,950,231 | 116,332,134 | 4.78 | 7.28 |

The reduction was 49.63% of wire bytes in both cases. No live
transfer used the change. A fast connection can make the extra
local processing more expensive than the saved network time.
Only byte-identical updates qualify. Separate fresh width runs
do not share their checkpoints.

### E162 · Give both registered decks a direct path into the latent state

The [deck-context comparison](architecture.md) tests whether a direct
read of the two registrations helps a Scratch policy that already sees
every design and count in both decks. Designs gives equal weight to
each design within a side. Copies weights each by its fraction of that
side's registration. Both add 18,432 parameters to the 2,610,307
parameter control and initialize the extra output to zero.

On the frozen source, started each arm at 245,760 games, restored its
optimizer, played four CPU games, saved, restored and played four more.
Seed 181 and deal prefix `decks-check-162` produced the same rollout
hashes across all arms in each block. Each of two passes included
747 voluntary decisions in the first block and 682 in the second.
Both new projections updated and both new AdamW slots survived resume.
These games check wiring and recovery only.

Queued on the retained pair after Width. Each device runs all three
arms on the same eight training assignments within a seed, 4,096
games per arm. Seeds 181 and 191 use independent training and development
deals. Compare each pair on 144 openings per seed, in both seats against
Medium, Guarded, frozen Past and Hard. No confirmation games.
The preflight verified the twelve jobs and their matched assignments.
Launch digest
`76e6e2294b4091406f36ff6a1178e42b0b40c9e4d0f15fcf73b2f75f25a05f74`.

### E163 · Do pass-wide ordering and catalogue padding save different work?

Each 4090 replayed one Native C2 Scratch capture with 432 independently
verified games. Both captures and dense updates matched Moves. The
rounds contain 154,795 and 159,677 voluntary decisions. Seconds below
include staging and two BF16 PPO passes per trial. Exclude the cold trial
and take the median of the two warm trials in opposite orders.

| Round | Dense | Padding | Pass-wide | Both | Both vs padding, time saved |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0 | 26.830 | 21.815 | 22.684 | 21.748 | +0.30% |
| 1 | 27.478 | 22.632 | 23.712 | 22.744 | −0.49% |

Padding alone saved 18.7% and 17.6% of dense time with identical
trained state and metrics. The combined schedule changed model and
optimizer state with the same maximum absolute FP32 probe differences
as pass-wide alone, 0.02248 and 0.04011. The warm paired throughput
ratios versus padding were 1.005 and 1.001 on one device, 0.999 and
0.991 on the other. Keep padding and the original update order.

These component timings exclude collection, auditing and saves.
Even with free rollouts, reaching 100,000 games per hour would require
cutting another 28.7% and 31.3% from the two padded times to fit
15.552 seconds. Prioritize the remaining per-update work. This trial
provides no strength evidence for changing update order.

```sh
python -B bench/neural/index_replicates.py .neural/cloud-bands-e133/attempt-0b605ceaba884d2a9a508a9516be138d --controller .neural/cloud-credit-e129/after14.log
```

### E164 · Read the linked cards and previous action directly during PPO

The action readout needs a source, a target and at most one previous
action per observation. The original update pads an extra zero row
onto every board and multiplies a one-hot history mask by the full board.
Test each replacement separately and together. Gather source and target
within the observation, mask null pointers after the gather, and keep
the two gradient paths joined. Gather the previous action and round it
as the original autocast matrix multiply did. A duplicate history row
fails the lookup. Inference and belief losses use the original path.

From `game/`, repeat for iteration 1 on a separate GPU.

```sh
python -B bench/neural/index_bench.py .neural/native-c2/scratch --iteration 0 \
  --device cuda --exe .neural/progress-e116b --runtime bun --audit-workers 12 \
  --epochs 2 --repeat 2 --arms padding padding-pointers padding-prior padding-both
```

The frozen package uses E140 inputs and replaces only the benchmark
and model modules, adding `pointer_read.py`. A Windows CPU test of the
frozen learner used the local E136 executable, iteration 0, four games,
one audit worker, one warm repeat and `--require-exact`. All four games
passed independent replay. Both passes saw 1,757 observations and
1,589 voluntary decisions each. The combined treatment covered 244,416
pointer addresses and 545,696 board slots across the two passes.
All ten trials matched the metrics, model, optimizer and dense probe
with zero maximum difference. The state digest began `13308ef74f10`.
One warm CPU trial cannot resolve the speed effect.

Queued two separate 432-game captures after Decks, still on the same
dual worker. Use `index_replicates.py` on the Pointers attempt with the
`after16.log` controller. Check the baseline against Moves, the measured
read counts against the actual allocation, and the model, optimizer and
probe hashes independently. GPU gathering of repeated addresses can
change the gradient reduction order. Require direct evidence before
using it for training.

### E165 · Can Rust locate a prompt's projected card without its referee ID?

The [focus verifier](../rust/README.md#check-which-card-a-prompt-refers-to)
tests the physical link needed in E158. Development used offsets 72–83
of the Heads B and C controls. After freezing the resolver, replayed
offsets 84–179 in each archive, in twelve-game groups. All 192 games
and 144,334 steps passed the compact 8 checks. Of 10,291 focused
prompts, 8,217 had an exact link, zero had an incorrect link and 2,074
were unresolved. Some access prompts have no physical row in the
projection. Detached faces account for 1,529 of the unresolved prompts.

| Seat | Exact / on board | Detached | Exact / on board in choice phase | Exact / options that use focus in choice phase |
| --- | ---: | ---: | ---: | ---: |
| Corp | 2,977 / 3,357 | 68 | 2,977 / 3,357 | 4,778 / 5,545 |
| Runner | 5,240 / 5,405 | 1,461 | 1,837 / 2,002 | 3,338 / 4,024 |

Of 380 Corp misses with a row, 252 were agenda prompts with the focus
in a score area. The reaction queue knows which copy fired. Keep that
address on the selected reaction through suspension, rebasing it when
cards move. The Runner's 165 misses with a row include 132 in rig
choices. Test each fix on unused tapes. This measures address coverage
on two recorded Scratch workloads. It does not establish parity for
every printed card or measure playing strength.

### E166 · Baselines for the longer memory trial

Both 16-step controls in [the memory trial](architecture.md#how-far-can-a-later-loss-train-earlier-memory)
finished. The reader verified the frozen manifests, original Scratch
parent, terminal archives, four training assignments per seed, two
PPO passes per rollout, both panels and zero capped evaluations.
The two seeds had no training assignments in common.

| Seed | Seat | Hard / 144 | Paired change, pp 95% | Medium / 144 | Guarded / 144 | Past / 144 | Transfer change, pp 95% |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 127 | Corp | 63 → 77 | [−0.91, +20.36] | 102 → 95 | 104 → 107 | 97 → 92 | [−6.82, +2.66] |
| 127 | Runner | 57 → 56 | [−9.65, +8.26] | 73 → 78 | 91 → 83 | 100 → 93 | [−7.45, +2.82] |
| 131 | Corp | 56 → 60 | [−6.47, +12.03] | 87 → 89 | 96 → 104 | 94 → 91 | [−3.38, +6.62] |
| 131 | Runner | 42 → 55 | [−0.01, +18.07] | 76 → 83 | 72 → 84 | 93 → 95 | [−0.33, +10.05] |

The endpoints against Hard sum to 137/288 Corp and 111/288 Runner.
Hard playing the same seat won 170/288 and 118/288. Transfer sums
to 578/864 Corp and 516/864 Runner, against 673 and 560 for the
matched Hard control. Each interval clusters games by opening
within its seed. The two seeds give different answers about transfer.
Keep both for the paired comparisons with the 32-step arms.

Each full v2 continuation used 3,682 ordinary games and 414 practice
starts. The rates here count both types. With both GPUs working,
training including startup and saves took 298.32 and 294.37 seconds,
49,430 and 50,092 training starts per hour. The corresponding 561,684 and
571,761 voluntary decisions give 1,883 and 1,942 decisions per second.
Evaluation and remote checkpoint transfers are outside that clock.
Full v2 uses the TypeScript engine and has a different prompt distribution
from the audited manual compact runs. These rates measure the cost of
the controls. They do not change the E160 throughputs.

### E167 · Keep the selected agenda's physical origin through reactions

Pending triggers already stored the source. The active frame now keeps
it after selection. A removal shifts addresses above the removed slot
and invalidates a removed source without cancelling the active ability.
A tracked agenda returning to HQ can retain its new hand position.
The resolver looks only at the top resolving frame and the visible
subprompt. It cannot borrow an address from a suspended parent.

Froze the E165 and changed Rust executables. Fed the same TypeScript
trace to both on Heads B and C control deals 180–275, grouped by 12
as in E165. Both verified all 192 games and 145,301 steps. Both had
zero wrong addresses. Each count below compares the same prompts.

| Seat | Physical links before → after | Options using focus in choice phase before → after |
| --- | ---: | ---: |
| Corp | 3,130 → 3,389 / 3,544 | 5,327 → 5,710 / 6,328 |
| Runner | 4,903 → 4,909 / 5,202 | 2,774 → 2,785 / 3,402 |

All 265 additional links came from agenda prompts. The 259 Corp gains
include 192 in the Corp score area and 39 in the Runner score area.
There were also six more Runner links. Corp still missed 72 agenda
prompts in score areas. Leave them unknown. The stored origin increases
the data per active reaction. There is no speed or strength estimate
from the audit and policy observations remain unchanged.

### E168 · Attend to the preceding eight decisions

The [recent-history model](architecture.md#attention-over-a-seats-recent-decisions)
adds 14,592 parameters, for 2,624,899 total. It preserves both
registered lists and the original 16-step training length.
Only the new residual reads the eight stored records.

Two CPU recovery checks used the ordinary 245,760-game Scratch parent
and the 243,712-game league opponent. Each compared Base to Recent
on four games and then four more after restarting. The rollout digests
matched in each block. The first seed had 706 and 203 voluntary
decisions per PPO pass, the second 772 and 439. The new projection
received updates. After restart the new model had 108 populated AdamW
slots compared with 104 for Base.

A local CUDA check of the mixed ensemble initially found up to 0.00116
difference in GRU state. Without deterministic algorithms, repeated
calls on the same baseline also differed. With the experiment's
deterministic algorithms and cuBLAS workspace setting, repeated
baseline and neutral fork matched exactly. The final package also makes
the ensemble's per-member states contiguous for FP32 GRU calls. Both
member orders passed ten BF16 steps. CUDA graph replay matched eager
inference on changed game slots. A synthetic two-update CUDA check
gave nonzero gradients for all four added tensors on the second update.

The paired jobs use 4,096 games per arm and the same 144 development
openings per seed. Both start at 245,760 games. Preflight verified all
eight assignments and the six jobs. Compare the first GPU rollout
before accepting a strength result. CPU neutrality cannot guarantee
the same GPU action sequence. The final launch digest is
`cf58bfd71327cb6436ca65785024f86c20c0bac0d63e469fba2baaac731d16a1`.
No change to the default model.

### E169 · Retain the source when paying for a Runner ability

An installed source may be trashed before its prompt opens. Record the
heap position when that copy moves. A host enters before its attachments.
Rebase the address on removal, invalidate it if that copy leaves, and
suspend the parent's address while a nested prompt is active. A live
ability can still use its own rig slot. Never match on print.

Compared E167 and the changed resolver on the same 192 fresh games
from the Heads B and C controls, offsets 276–371. Both versions verified
all 155,744 steps. The Runner resolved 5,283 of 5,385 physical addresses,
up from 5,117. The gains split into 133 in the heap and 33 in the rig.
Of 4,313 options using focus in choice prompts, exact links rose from
3,727 to 3,934. Corp stayed at 3,563 of 3,676 physical addresses.
Neither version produced a wrong link. Of 102 unresolved physical
Runner prompts, 80 occurred at tolls. Detached faces remain separate.

These are new samples for each change. Adding the improvements across
E165, E167 and E169 would mix different workloads. The audit leaves
the compact 8 wire format and policy unchanged. Check future model
changes separately on full trajectories before training.

### E170 · Does longer gradient flow help Scratch?

**Keep 16-step training.** The clean comparison is Connected minus
Detached. Both carry the first 16 steps of memory into the next 16
steps in the same batch. Connected lets the later loss update the
earlier states. We found no repeatable improvement on development
openings. Longer training from a different parent remains an open
question.

```sh
python -B bench/neural/memory_replicates.py .neural/cloud-memory-e128/attempt-a5eba85868664f9d85c9595a125ba849 --controller .neural/cloud-credit-e129/after14.log --load --json
```

All twelve jobs verified. Each of the three arms ran 4,096 starts on
each of two training seeds. The 24,576 starts include 22,092 ordinary
games and 2,484 practice starts. The arms within a seed
shared the first rollout, training assignments, starting panel and
controls. The seeds used disjoint training assignments. Both runs had
zero capped games. Connected placed 524,163 of its 1,129,809 voluntary
decisions after the 16-step boundary (46.4%).

| Seed | Seat | Connected − Detached against Hard, pp [95%] | Against transfer, pp [95%] | Own families up / down / tied on transfer |
| --- | --- | --- | --- | --- |
| 127 | Corp | −5.56 [−16.10, +4.98] | 0.00 [−5.23, +5.23] | 7 / 5 / 0 |
| 127 | Runner | −2.08 [−11.44, +7.27] | −1.16 [−6.52, +4.21] | 5 / 7 / 0 |
| 131 | Corp | +4.86 [−5.05, +14.77] | −1.39 [−6.65, +3.88] | 5 / 4 / 3 |
| 131 | Runner | +4.17 [−5.27, +13.60] | −2.78 [−7.95, +2.39] | 3 / 7 / 2 |

Intervals cluster paired outcomes by opening within each seed. Each
family has only 12 openings and therefore 36 transfer games in a seat.
Use the family counts descriptively. The archive readers now report
each seat's own family, matched Hard controls and the counts of paired
wins gained and lost. They reject changed openings and controls.

Endpoint wins below sum the two seeds for description. Hard, Medium,
Guarded and Past each have 288 games per seat. Transfer combines
the latter three on the same deals. Reuse the control once per seed.

| Seat | Arm | Hard | Medium | Guarded | Past | Transfer / 864 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Corp | Base | 137 | 184 | 211 | 183 | 578 |
| Corp | Detached | 122 | 195 | 195 | 193 | 583 |
| Corp | Connected | 121 | 189 | 208 | 180 | 577 |
| Runner | Base | 111 | 161 | 167 | 188 | 516 |
| Runner | Detached | 106 | 148 | 181 | 200 | 529 |
| Runner | Connected | 109 | 151 | 168 | 193 | 512 |

Longer batches alone change the update schedule. The Detached Runner
gained 13 transfer wins over Base, with 14 more against Guarded, 12
more against Past and 13 fewer against Medium. Against Hard the two
seeds disagreed on direction. Connected Corp lost 18 of 144 against
Hard relative to Base on seed 127 (−12.50 pp, paired 95% interval
[−22.51, −2.49]) and gained two on seed 131. These secondary contrasts
are exploratory.

| Seed | Arm | Training seconds | Starts/h | Voluntary decisions/s |
| --- | --- | ---: | ---: | ---: |
| 127 | Base | 298.32 | 49,430 | 1,883 |
| 127 | Detached | 306.20 | 48,157 | 1,861 |
| 127 | Connected | 311.07 | 47,403 | 1,801 |
| 131 | Base | 294.37 | 50,092 | 1,942 |
| 131 | Detached | 302.15 | 48,803 | 1,878 |
| 131 | Connected | 311.26 | 47,373 | 1,830 |

As in E166, these are full TypeScript training windows including saves,
excluding panels and external transfers. Each rate counts 414 exercises
as well as 3,682 ordinary games. Counting ordinary games alone over the
same training time gives 44,434 and 45,029 games/h for Base. Keep this
mixed workload separate from the audited native speed target.

Connected needed 4.27% and 5.74% more time than Base. Across 434 simultaneous training samples,
GPU busy time averaged 36.6% and 38.3% and the container averaged
12.16 CPU cores. These samples do not measure achieved FLOP/s.
The two Base runs spent 172.28 and 170.63 seconds collecting, then
114.29 and 112.35 seconds on PPO. Connected spent 171.56 and 171.93
seconds collecting and 127.82 and 127.99 seconds on PPO. The extra
cost was concentrated in the learner.
Keep the separate recent-observation attention experiment at length
16 to avoid mixing these effects.

### E171 · Joint source tracking on unused tapes

Compared the original E165 resolver at `51c77038` and the version
including both E167 and E169 at `ce7dfd18`. Used all remaining
Heads B and C control offsets, 372–431 per archive. The same expanded
oracle input went to both binaries per group of twelve games. Both
replayed 120 games and 92,007 steps without a wrong address or
a gameplay mismatch. No confirmation matchups were used.

| Seat | Correct physical rows before → after | Unresolved rows after | Correct fallback options before → after |
| --- | --- | ---: | --- |
| Corp | 1,858 → 2,064 / 2,148 | 84 | 2,958 → 3,232 / 3,585 |
| Runner | 3,276 → 3,352 / 3,370 | 18 | 1,909 → 2,051 / 2,159 |

Combined physical coverage rose from 5,134 to 5,416 of 5,518 prompts
(93.0% to 98.2%). All 282 additional links came from agenda or rig
choices. There were another 983 prompts with no physical row.
Including those, 1,085 of 6,501 prompts still lack an address.
The rate is specific to these two Scratch controls. The next replay
sample needs a different archive. Keep the model observation unchanged
until the linked action input itself agrees with the TS projection.

### E172 · Matrix aggregation on the paired 4090s

Keep the original aggregation with catalogue padding. E140's
incidence matrices saved 0.240 s on one capture and cost 0.027 s on
the other. Across two repetitions on each device, changing how we
aggregate card messages saved too little to warrant a new training
path. The earlier CPU mismatch also remains unexplained.

The retained worker ran both captures concurrently with 126 of
150 polls overlapping and zero telemetry errors. The signed archives
and both E126 input and dense fingerprints passed `index_replicates.py`.
Each device used its own 432-game capture, a cold run and two warm
runs in opposite order. Peak MiB is the maximum across the three
runs of that arm. Times include staging and both updates. Exclude
rollout, verification, checkpointing and probes from these times.

| Slot | Dense s | Bounded scatter + padding s | Matrix + padding s | Matrix prep + PPO s | Paired speed ratios | Peak MiB dense / bounds / matrix |
| --- | ---: | ---: | ---: | --- | --- | --- |
| 0 | 27.488 | 23.256 | 23.016 | 2.891 + 20.124 | 1.005 / 1.016 | 4,339 / 4,361 / 4,372 |
| 1 | 28.364 | 24.220 | 24.247 | 3.204 + 21.042 | 1.008 / 0.990 | 7,072 / 7,074 / 7,089 |

All 18 trials matched their own dense parameters, AdamW state,
metrics and FP32 probes. Maximum reported drift was zero. Padding
alone previously took 21.734 and 22.597 s on the same inputs in a
different run. It was absent from this order-balanced comparison,
so use bounded scatter with padding as the direct control. The
matrix updates alone exceeded the entire 15.552 s budget per 432
games for 100,000 accepted games per GPU-hour by 29% and 35%.
Even with free simulation a larger PPO improvement would be necessary.

### E173 · Replicate the native Scratch learning rate

Use the E116 full teacher-free Scratch parent at 245,760 games
and its compact 6 Pass transfer. The independent Past benchmark
is the 49,152-game Imitation snapshot. Keep it separate from the
learner. Compare 3e−6 and 1e−5 for 16 × 432 accepted self-play
games each. Use training seeds 211 and 223 with deal prefixes
`rate-b` and `rate-c`. Both arms within a replication use the same
registration schedule, initial weights, training seed and deal
prefix. Initial trajectories must agree. Later play may diverge.

Use `native_trial.py --rate scratch --run-history --persistent-audit
--packed-rollout --defer-hashes --overlap-credit --catalogue-padding`
with Bun, 384 slots, six Rust threads and 12 independent TS workers
per GPU. E160's overlap and padded catalogue reads apply to both arms
and both optimizer passes. Require the saved run settings to match
the request. Credit is provisional until the audit finishes. Discard
and recompute it on recovery. The evaluation uses the four original
full, direct, control and higher panels with 144 openings for each
opponent and seat. Keep each seed's complete set of controls fixed
at `rate-b-dev` or `rate-c-dev`. Compare paired Hard and other
opponent changes separately, stability and strength per training
hour. Do not select by combined wins or pool the older pilot as an
independent confirmation.

The two 6,912-game schedules passed complete-pool validation. A
two-game CPU run with 607 voluntary choices per fork ran through all
four six-opening panels and six paired comparisons using a fixed
Windows build. A separate interruption test restored mid-treatment
and matched uninterrupted checkpoint bytes. The first package lacked
the evaluation driver's architecture helper. The replacement uses
the matching E128 helper and E160 worker. An earlier smoke attempt
detected a local executable rebuild and declined to score. Repeating
with the immutable copy passed. The Linux package uses the E174
simulator, with the same policy protocol. Both jobs are queued under
`cloud-rate-e173c` on the original dual worker after Recent.
They have separate caches, round checkpoints and R2 namespaces.
The launch fingerprint is
`857395124926b7c76d2f0638149562fc14249b60471be36aa2f438d8e22fc5a2`.
No new Imitation training or confirmation games are part of this study.

### E174 · Compare every legal option to the acting seat's projection

Rebuild each 12-game batch from 0 through 420 in round 1 of the
Heads B and C control archives. Their 432 matchups are paired
across seeds. Round 0 was used for earlier diagnostics. The
`focus` command first verifies the underlying game, complete menus
and compact 8 tensors. It then checks proposed action tuples against
`--links` labels computed independently from the projected view
before selecting a move. The extra columns are print, source,
target, server and position. Preserve explicit sources and targets.
Only fill an empty source from a resolved physical address with a
visible print. Do not infer identity by matching a print to a copy.

```sh
bun bench/rust/focus_trace.ts .neural/ts-129-heads-b/control --round 1 --start 0 --games 12 --oracle --links > trace.jsonl
EXE focus trace.jsonl
```

Keep the privileged tape temporary. Compare every option, including
ones never chosen. The initial run failed two underlying state or
view checks. The Runner event order and hosted ice projection fixes
are in [the Rust notes](../rust/README.md#physical-card-order-and-hosted-ice).
Regenerating all 72 batches reproduced every input hash and all
70 previously passing summaries. All 864 games now matched across
669,756 steps. No caps or rejected prefixes were dropped.

| Seat | Options | Different before | Repaired | Still different | Menus before → after | Wrong changes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp | 1,030,249 | 29,316 | 26,935 | 2,381 | 14,916 → 937 | 0 |
| Runner | 1,100,080 | 26,315 | 16,609 | 9,706 | 15,473 → 7,663 | 0 |

The resolver located 39,634 of 40,552 physical prompt sources.
It abstained on 918 physical and 6,585 detached prompts. Residual
Corp differences split into 1,418 unresolved and 963 detached.
Runner had 8,053 target or coordinate gaps, 989 detached, 490
unresolved and 174 explicit source or print differences.
The proposed changes affect copies of the actions only. No policy,
memory or existing profile changed. The source recovery rate cannot
establish how often the policy would change its move.

### E175 · Time the handoff from credited trajectories to PPO

```sh
python -B bench/neural/stage_bench.py .neural/native-c2/scratch --games 96 --exe EXE --repeat 4
python -B bench/neural/stage_bench.py .neural/native-c2/scratch --games 8 --iteration 0 --exe EXE --fresh --runtime bun --audit-workers 2 --check-ppo
```

Repeat the second command for iteration 1. Compare the existing
Resident cache with seat-wise assembly using the earlier PackedHost
implementation. Both start with credited rows. Omit the redundant
second rollout hash and time four alternating warm repeats after
one cold run, then one extra instrumented run. Check the sequence
index, shape, stride and content of every staged tensor. Separate
host construction from optional upload. Do not time verification,
cache hashing or the two subsequent disposable PPO passes.

| CPU replay | Rows | Staged bytes | Ordinary median ms | Seat-wise median ms | Ratio |
| --- | ---: | ---: | ---: | ---: | ---: |
| Archived 96, synthetic behavior | 38,166 | 255,594,712 | 229.5 | 152.2 | 1.51× |
| Fresh 8, round 0 | 3,235 | 20,198,200 | 16.21 | 13.04 | 1.24× |
| Fresh 8, round 1 | 3,302 | 20,711,376 | 13.88 | 9.33 | 1.49× |

All cache fingerprints matched. The two fresh runs also matched
model and AdamW state, metrics and dense FP32 probes across both
passes with 2,874 and 2,927 voluntary choices per pass. In the
larger extra trial array joins took 91.9 versus 111.4 ms while
other host work fell from 179.0 to 80.4 ms. Most of the benefit
came from processing fewer individual rows in Python. Scaling the
observed median difference linearly to 174,000 rows gives roughly
0.35 seconds per update. That estimate excludes upload and host
contention. There is no measured GPU or end-to-end gain yet.

### E176 · Do recovered sources affect decisions?

Use the E153 frozen full Scratch model on the same 12 + 12 Heads
B and C round 0 games. The two reference rows below reproduce
E153. Score all 18,319 prompts without bypass. Only prompts with
multiple legal options count toward disagreement. Keep separate
recurrent state per seat per variant. The actual game follows
the recorded choices throughout. Each row of the Rust treatment
uses only the original compact input and sparse predictions from
the successful E174 verifier. Require the same seat, step, option
index, original tuple and visible physical print. No hidden labels
or extra past-action records enter this treatment.

```sh
python -B bench/neural/focus_probe.py .neural/ts-129-heads-b/control --exe EXE --checkpoint .neural/long-f/scratch-245760.pt --games 12
```

Repeat with Heads C. Pool by number of voluntary decisions. KL is
relative to the frozen model on its original full observations.
The last row in each seat restores every current link and the focus
from the full seat projection as a diagnostic reference.

| Seat | Input | Different first choices B | C | Total | KL |
| --- | --- | ---: | ---: | ---: | ---: |
| Corp | Compact 8 | 36 | 78 | 114 / 2,174 | .07070 |
| Corp | Rust sources | 28 | 87 | 115 / 2,174 | .06554 |
| Corp | Full current links | 28 | 86 | 114 / 2,174 | .06219 |
| Runner | Compact 8 | 91 | 93 | 184 / 5,919 | .04537 |
| Runner | Rust sources | 79 | 87 | 166 / 5,919 | .03634 |
| Runner | Full current links | 72 | 83 | 155 / 5,919 | .02446 |

The resolver changed inputs on 312 Corp and 200 Runner menus.
It recovered 18 of the 29 net Runner disagreements removed by the
broader diagnostic. Corp moved in opposite directions across tapes.
Keep this limited to diagnostics until independent audited games
test the resulting decisions. Next isolate the remaining Runner
target and detached-focus fields. Neither a correct link nor
agreement with the original model guarantees a win.

### E177 · Apply the value projection after pooling

The two board reads project the entire board and legal menu into
keys and values, even though a head needs only eight output tokens.
For head h with the usual linear weights, compute a score for
source vector x and query q as

```text
((q Wk) x + q bk) / sqrt(24)
```

Apply the original validity mask and softmax. Use these weights
to average the original x vectors, then apply Wv and bv. Retain
the key bias in the gradient computation. Return zero for a fully
masked read including the value bias. Leave the residual, feed
forward, self-attention, action readout and evaluation paths alone.

At 120 source rows, width 192, eight heads and eight tokens, the
affected products use 3,538,944 multiply-accumulates per read
instead of 9,216,000. This estimate excludes the unchanged layers,
biases, masks, softmax, intermediate storage and backward pass.
Materializing scores and using different kernels could offset those
savings. Check gradients and the actual runtimes.

```sh
python -B bench/neural/index_bench.py .neural/native-c2/scratch --iteration 0 --device cpu --exe EXE --runtime bun --games 8 --audit-workers 2 --epochs 2 --repeat 1 --arms padding pooled-padding
```

Repeat on iteration 1. Use fresh verified trajectories with both
PPO epochs and the same optimizer, minibatches and initial weights.
Run dense, padding, pooled with padding, then reverse for the warm
repeat. All fixed FP32 probes use the original forward pass.
Both stock controls matched exactly. Maximum differences below
are versus dense. The affected product ratios use the actual
allocated observations and source rows, including padding.

| Round | Dense s | Padding s | Pooled s | MAC ratio | Max parameter / AdamW / probe difference |
| --- | ---: | ---: | ---: | ---: | --- |
| 0 | 13.563 | 13.431 | 10.312 | 36.90% | 2.16e-7 / 1.86e-9 / 5.36e-7 |
| 1 | 13.559 | 16.062 | 12.949 | 36.84% | 1.19e-7 / 1.86e-9 / 3.58e-7 |

These are one warm CPU timing per arm with concurrent checks.
FP64 forward and gradient tests passed. Both FP32 runs changed the
trained state. Require direct quality measurements before any change
to training. The new arm is available only in the offline benchmark.

The frozen package passed a two-game CPU trial per input, including
the checks for both cross reads at every allocated step. Repeat on
both 4090s in `cloud-pooled-e177`, using the two E164 captures and
simulator, 12 independent verifiers each and two warm repetitions.
`index_replicates.py` checks the launch and archives, original
E126 capture and dense fingerprints, coverage, metrics, peak
memory and separate parameter, optimizer and probe hashes. Report
timing against padding and keep the numerical comparison separate.
Use `--require-exact` when testing an exact replacement.

### E178 · What does the Runner target?

Use the same Windows release for all checks, SHA-256
`54b5302be7fc6d1004e9545c4ec42ed6f84a074dd1290adeb9eaae50b6057014`.
Reconstruct all of round 2 from Heads B and C with the
[independent target resolver](../rust/README.md#runner-destinations).
Earlier rounds informed the resolver. B and C have matching registered
lists and separate trajectories. From `game/`, repeat both commands
with `ts-129-heads-c`.

```sh
python -B bench/neural/focus_suite.py .neural/ts-129-heads-b/control --exe EXE --round 2 --workers 2
python -B bench/neural/focus_probe.py .neural/ts-129-heads-b/control --exe EXE --checkpoint .neural/long-f/scratch-245760.pt --round 2 --games 12 --targets
```

The TypeScript oracle streamed directly to Rust. All 864 games,
655,674 steps and 2,081,712 legal options passed the underlying
compact 8 replay. Neither experiment changed any correct tuple or
introduced a wrong field. Count each experiment against the original
five-field action tuple. A changed tuple must match the projection
in every edited field.

| Seat | Options | Field | Differences in that field before | Repaired | Remaining |
| --- | ---: | --- | ---: | ---: | ---: |
| Corp | 994,216 | Source | 27,672 | 25,234 | 2,438 |
| Corp | 994,216 | Target | 0 | 0 | 0 |
| Runner | 1,087,496 | Source | 18,434 | 16,784 | 1,650 |
| Runner | 1,087,496 | Target | 8,416 | 8,376 | 40 |

Of 54,522 divergent tuples, 42,018 were fully repaired by a source
edit and 8,376 by a target edit. The two sets of repairs cannot
overlap here because the latter leaves the source unchanged.
The 40 Runner target abstentions split 19 and 21. These results cover the tested
positions only. Keep recording gaps, including any interactions
between source and target on new games.

For the second command, follow the archived decisions of the first
12 games per seed. Score all 17,203 prompts using separate recurrent
states per seat and treatment. No bypass. Compare the highest
probability action and mean KL at temperature .6 against the same
frozen full Scratch policy. Exclude single-option prompts from both
denominators. The projected current links row also restores focus.

| Seat | Input | Disagreements B | C | Combined | Mean KL |
| --- | --- | ---: | ---: | ---: | ---: |
| Corp | Compact 8 | 57 | 62 | 119 / 2,259 | .06684 |
| Corp | Rust sources | 61 | 64 | 125 / 2,259 | .06442 |
| Corp | Projected current links | 60 | 65 | 125 / 2,259 | .06319 |
| Runner | Compact 8 | 68 | 91 | 159 / 5,799 | .05014 |
| Runner | Rust sources | 61 | 86 | 147 / 5,799 | .04201 |
| Runner | Rust targets | 56 | 82 | 138 / 5,799 | .03233 |
| Runner | Both | 49 | 77 | 126 / 5,799 | .02420 |
| Runner | Projected current links | 49 | 74 | 123 / 5,799 | .02198 |

The new targets affected 237 voluntary Runner menus. Joint repair
removed 33 of the 36 net Runner disagreements removed by projecting
all current links. Corp has no target edits and still shows mixed
evidence for sources. Actions were never resampled. Test playing
strength on new openings before changing any training observation.

### E179 · Server and breaker attention on fresh development deals

**Keep the baseline.** Both new heads gained Runner wins against the
three transfer opponents on each seed. The Server gain is worth a
longer replication if it persists during the Horizon baseline. Both
heads lost aggregate Corp transfer wins. Neither established gains
against Hard across seeds. Do not combine them yet.

```sh
python -B bench/neural/structure_replicates.py .neural/cloud-relations-e143b/attempt-f45a89e48eea4fb087bc4c6d057764d4 --controller .neural/cloud-credit-e129/after14.log --load --json
```

All 12 [E143](#e143--server-and-breaker-attention) archives verified.
Use 4,096 starts per seed and arm, each from the same full v2
teacher-free 245,760-game Scratch parent. Each seed shared its
first rollout, assignments, initial panel and controls across arms.
The two training schedules were disjoint. There were no incomplete
training starts or capped evaluation games. The common parent limits
what this can say about different initializations.

Sum wins across the two 144-opening grids for description. Each
rival appears 288 times per seat. Transfer combines Medium, Guarded
and the frozen Past. The last line in each seat replaces the learner
with frozen Hard on the same deals. Count each control only once.

| Seat | Policy | Hard | Medium | Guarded | Past | Transfer / 864 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Corp | Start | 104 | 186 | 205 | 196 | 587 |
| Corp | Base | 131 | 190 | 203 | 193 | 586 |
| Corp | Server | 132 | 183 | 206 | 193 | 582 |
| Corp | Breaker | 133 | 179 | 209 | 188 | 576 |
| Corp | Hard control | 180 | 227 | 248 | 211 | 686 |
| Runner | Start | 100 | 147 | 168 | 199 | 514 |
| Runner | Base | 98 | 156 | 167 | 188 | 511 |
| Runner | Server | 108 | 153 | 175 | 201 | 529 |
| Runner | Breaker | 100 | 151 | 183 | 189 | 523 |
| Runner | Hard control | 108 | 184 | 205 | 196 | 585 |

Server's 18 additional Runner wins over Base came from Guarded (+8)
and Past (+13), with three fewer against Medium. Breaker gained 15
against Guarded and one against Past, losing four against Medium.
Against Hard both had a worse Runner result than Base on seed 151 and
a better result on 157. Even the Base Corp gained 27 wins against
Hard relative to the starting model while losing one on transfer.

Compare each arm to Base in percentage points with paired 95%
intervals clustered by opening within seed. Each family field counts
wins for that seat's own registration across 36 transfer games.
Every interval below includes zero.

| Arm | Seed | Seat | Hard, pp [95%] | Transfer, pp [95%] | Families up / down / tied |
| --- | ---: | --- | --- | --- | --- |
| Server | 151 | Corp | +0.69 [−8.87, +10.25] | −1.62 [−6.10, +2.86] | 5 / 6 / 1 |
| Server | 151 | Runner | −2.08 [−11.03, +6.87] | +0.93 [−3.85, +5.70] | 6 / 3 / 3 |
| Server | 157 | Corp | 0.00 [−8.85, +8.85] | +0.69 [−4.71, +6.10] | 5 / 3 / 4 |
| Server | 157 | Runner | +9.03 [−0.01, +18.07] | +3.24 [−1.96, +8.44] | 8 / 3 / 1 |
| Breaker | 151 | Corp | −0.69 [−9.86, +8.47] | −0.93 [−5.83, +3.98] | 5 / 6 / 1 |
| Breaker | 151 | Runner | −5.56 [−14.77, +3.66] | +2.31 [−2.08, +6.71] | 8 / 4 / 0 |
| Breaker | 157 | Corp | +2.08 [−7.07, +11.24] | −1.39 [−7.21, +4.44] | 4 / 8 / 0 |
| Breaker | 157 | Runner | +6.94 [−2.45, +16.34] | +0.46 [−4.73, +5.65] | 4 / 6 / 2 |

Use process clocks including both training launches, two optimizer
passes and checkpoint writes. Exclude panels and external transfers.
The last two columns divide the observed change from the starting
policy by training hours. These noisy short-run ratios cannot
predict an hour of training.

| Seed | Arm | Seconds | Starts/h | Ordinary games/h | Voluntary choices/s | Corp transfer pp/h | Runner transfer pp/h |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 151 | Base | 294.50 | 50,070 | 45,204 | 1,939 | +8.5 | −11.3 |
| 151 | Server | 302.39 | 48,764 | 44,026 | 1,903 | −11.0 | 0.0 |
| 151 | Breaker | 301.73 | 48,870 | 44,121 | 1,895 | −2.8 | +16.6 |
| 157 | Base | 286.14 | 51,532 | 46,638 | 1,978 | −11.6 | +2.9 |
| 157 | Server | 305.82 | 48,217 | 43,638 | 1,860 | −2.7 | +40.9 |
| 157 | Breaker | 304.20 | 48,474 | 43,870 | 1,867 | −27.4 | +8.2 |

Of 24,576 starts, 2,361 were exercises (398 and 389 per arm).
These TypeScript runs used selective timing. Keep them separate from
the native throughput target. The 428 simultaneous training polls
showed 35.8% and 36.0% GPU activity and mean use of 12.37 of 30.72
CPU cores, with throttling in 1.69% of measured periods. They cover
different phases on the two devices. Confirmation remains sealed.

### E180 · Replicate the destination check on round 3

Repeat [E178](#e178--what-does-the-runner-target) unchanged on round
3 with the same verifier and Scratch checkpoint. Use `--round 3`
in both commands and `--games 24` in the second. The new tapes have
432 games per seed. They matched TypeScript on 682,573 steps with
zero incorrect edits and no regressions.

| Seat | Options | Divergent tuples | Repaired by source | Repaired by target | Unresolved |
| --- | ---: | ---: | ---: | ---: | ---: |
| Corp | 1,051,408 | 28,119 | 25,659 | 0 | 2,460 |
| Runner | 1,127,511 | 26,315 | 16,612 | 8,123 | 1,580 |

Of the 8,163 missing targets, 40 were unresolved. The matching
19 and 21 abstention counts per archive across the two rounds
do not identify a cause. Investigate by role and projected zone.

Score 38,694 prompts in the first 24 games per archive. Preserve
both recurrent states and all recorded actions as in E178.

| Seat | Input | Disagreements B | C | Combined | Mean KL |
| --- | --- | ---: | ---: | ---: | ---: |
| Corp | Compact 8 | 201 | 177 | 378 / 4,992 | .15079 |
| Corp | Rust sources | 192 | 144 | 336 / 4,992 | .14235 |
| Corp | Projected current links | 188 | 139 | 327 / 4,992 | .13194 |
| Runner | Compact 8 | 265 | 234 | 499 / 12,617 | .06098 |
| Runner | Rust sources | 236 | 207 | 443 / 12,617 | .05133 |
| Runner | Rust targets | 237 | 203 | 440 / 12,617 | .04546 |
| Runner | Both | 208 | 177 | 385 / 12,617 | .03581 |
| Runner | Projected current links | 206 | 178 | 384 / 12,617 | .03379 |

Runner improved on both tapes with either source or destination.
The two repairs together removed 114 of the 115 net disagreements
removed by the broader projected treatment. Corp moved in the
opposite direction from round 2. Across both samples the Runner
disagreement count fell from 658 to 511 of 18,416 choices.
The same frozen parent and related training schedules make these
diagnostics correlated. Keep the active training profile fixed.

### E181 · Protect the Horizon comparisons from stalled controls

One of 720 scripted controls in the first Horizon grid did not
finish. The original Horizon A worker refused to score the parent
and did no training. Preserve the failed attempt. Leave every
opening and update in Horizon B intact. Read B separately with
`horizon_replicates.py ATTEMPT --controller LOG --partial` only
after the terminal archive verifies. Never substitute a backup
in progress for a completed trajectory.

In `horizon-a-development`, opening 31, Hard Corp versus Guarded
Runner, the Runner repeatedly ran Archives into Sleipnir. Hard
replenished R&D. The score stayed at 0–5 from step 3,000 (turn 100)
through step 12,000 (turn 369). Raising the step cap did not resolve
it. Retain 3,000 steps for this selective-timing comparison. Do not
drop the opening, guess a winner, alter either scripted pilot or
admit incomplete controls to the cache.

Use two additional independent prefixes with the original E149
inputs. Run C and D concurrently with their own matched panels.
Read each against its own starting panel. Use training seed 227
for `horizon-c` and 229 for `horizon-d`. Evaluate every 4,096
starts and keep the +16,384 endpoint. The input archive SHA-256
remains `e06ff7bc15836e696fb6c88f7a842c5afe171940a8bdccab3c3199607d7b354c`.
The new launch digest is
`a4f2f67edb09142df74c9bd7de9f0740e7c57f7922c8fbb16f5ce81f84d21b73`.
Only the prefixes, training seeds, job and output names changed.
Both training schedules and all 1,440 purely scripted controls
passed preflight. No strength outcomes were inspected to choose
these fields. Requiring terminating controls conditions these
development samples. Keep independent confirmation sealed.

```sh
python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e181 --preflight
bun bench/neural/preflight_controls.ts --deals horizon-c-development --games 144
bun bench/neural/preflight_controls.ts --deals horizon-d-development --games 144
```

For a frozen package, use the matching simulator revision and panel
prefix. Reproduce the A failure with `--deals horizon-a-development`.
The scripted check covers both seats against Medium and Guarded,
plus one shared Hard mirror. It does not run the neural challenger
or frozen Past. The experiment still runs and verifies its full
control set at panel time. No preflight game enters the cache.

We also ran the preflight with each queued simulator's pinned
`sim.ts` via `preflight(args, { play, setup })` and Bun 1.4.4. All
5,760 scripted games completed. Use the prefixes `width-a`,
`width-b`, `decks-a`, `decks-b`, `recent-a` and `recent-b`
with the `-development` suffix and selective timing. For the full
manual timing check use `--manual`, 6,000 steps, and the literal
prefixes `rate-b-dev` and `rate-c-dev`. These results exclude Past.
The two offline PPO experiments have no development panel.

### E182 · Does the CPU quota explain GPU idle time?

Read `load.jsonl` from the exact E150 and E160 attempts. The host
exposed 128 CPUs with a shared quota of 30.72 cores. Use adjacent
two-second polls with both jobs active at both ends. Skip pairs
with errors or elapsed times outside (0, 4] seconds. No sample
errors were reported. Divide the change in container
`usage_usec` by elapsed microseconds. Compare the changes in
`nr_throttled` and `nr_periods` over the same intervals. For each
pair average the two GPU utilization percentages at the later poll.

| Attempt | Shared time | At most 3 cores | At least 28 cores | Throttled periods at ≥28 cores | Mean GPU activity at ≥28 cores |
| --- | ---: | ---: | ---: | ---: | ---: |
| E150 Padding | 326 s | 148 s | 10.0 s | 98 / 101 | 22.5% |
| E160 Credit | 318 s | 174 s | 22.1 s | 193 / 221 | 24.8% |

On E160, 21 of 159 intervals contained some throttling. Their
42 seconds are the length of the observation windows. They do
not measure time lost. In 138 seconds of intervals both GPUs'
average busy fraction was below 50% with **zero** throttled
periods. E150 had 124 such seconds. Processor quota contention
can explain only part of the observed gaps. These polls can
also cover setup, verification or transfer. Match the individual
training phases before attributing stalls.

One low-risk comparison for a future integrated trial is to start
one independent trainer 18 seconds later, then swap the lead.
Compare simultaneous launches on the same 16-round inputs.
Include the initial delay in combined elapsed time, leave the
two PPO passes and independent verification unchanged and require
identical audited decisions and parameter and optimizer bytes.
Check actual phase overlap throughout. An offset can decay after
a single long verification or evaluation. Keep the scheduled
learning-rate comparison unchanged. The PPO clock alone still
exceeds the total target budget in E160.

### E183 · Show the Runner the only quoted server

At revision `babc41cb`, repeat the two
[compact panels](README.md#replay-all-accepted-manual-games) immediately
above the replay instructions. Use Bun 1.4.4, CPU with two threads,
144 openings on a balanced 12 by 12 development grid and all four
opponents. Keep manual timing and the compact 8-pass bypass fixed.
Use the same public lists in each seat. No training or search.
All 104 model entries were identical to the full teacher-free
245,760-game Scratch parent. The new option only supplies the
address, site and position of a single server absent from the
current Runner menu for an eligible play or ability. History still
uses the ordinary selected row. This first trial excludes dynamic
abilities, including the resource actions identified in E184.

**Keep the current training profile.** Of 576 Runner outcomes,
185 changed in at least one recorded field, such as step count.
Only 37 changed winner. There was no net gain across non-Hard
opponents. The 576 Corp outcomes and 1,008 control records were
identical, including steps and finish reasons. Both arms played
all 1,152 challenger games. The second reused every control.
The four opponent logs totaled 604.82 s cold and 382.68 s with
cached controls, with other work on the CPU. Do not attribute
this timing difference to the extra observation.

| Runner rival | Games | Original | Quoted | Hard control | Change in pp, paired 95% |
| --- | ---: | ---: | ---: | ---: | --- |
| Medium | 144 | 58 | 59 | 88 | +0.69 [-3.83, +5.22] |
| Guarded | 144 | 83 | 82 | 102 | -0.69 [-3.06, +1.67] |
| Past | 144 | 77 | 77 | 99 | 0 [-5.11, +5.11] |
| Transfer | 432 | 218 | 218 | 289 | 0 [-2.32, +2.32] |
| Hard | 144 | 47 | 46 | 64 | -0.69 [-4.79, +3.40] |

Five Runner families gained transfer wins, three lost wins and
four tied. Omitting each own family in turn gave changes from
-0.76 to +1.01 pp. Against Hard one family gained, one lost
and ten tied. Corp won 87, 101, 73 and 44 against Medium, Guarded,
Past and Hard respectively. Hard in the same Corp seat won 117,
129, 110 and 80. Neither evaluation changes how the net learned.
E187 expands the diagnostic to include resource actions and
does not retroactively change this result.

### E184 · Compare individual destinations against the projected menu

Run `python -B bench/neural/focus_suite.py .neural/ts-129-heads-b/control --exe EXE --round 2 --workers 2 --destinations`
and repeat for C and rounds 3 and 4. Use the Windows release
`c52b563f107de91e182afc9d03e7451d53e67b8803baeea44f2344f444b824b7`.
The reference uses the acting seat's projected UID and legal menu.
The TS treatment is exactly the E183 code. Independently, Rust
predicts changes using its own state before reading the labels.
Require full sparse coverage of every target difference. Reject
wrong edits or changes to existing addresses.

| Round | Steps | Runner options | Target gaps | Both restore | Rust only | Neither |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 655,674 | 1,087,496 | 8,416 | 8,363 | 13 | 40 |
| 3 | 682,573 | 1,127,511 | 8,163 | 8,104 | 19 | 40 |
| 4 | 676,809 | 1,130,278 | 8,880 | 8,815 | 14 | 51 |

All 2,592 games completed. No target differed on the 3,082,166
Corp options. Every one of the 25,282 TS changes matched Rust in all
three destination fields. Another 46 Rust proposals matched the
sole quoted server but the TS switch abstained. Inspection of
all 13 such round 2 cases found a dynamic resource action with
one run destination. In 131 options both approaches omitted the
ice now present in Archives, zone 7. All round 2 examples were pumps
during encounter or movement. Physical identity must survive the
trash and any subsequent removal from Archives. A matching print
alone does not identify a copy.

These counts measure encoding coverage. They say nothing directly
about game wins. The original compact replay, including skipped
steps and the original chosen actions, still passed independently.

### E185 · Keep authorized workers during a transport outage

An SSH timeout just after claiming a handoff ticket could leave the
new controller without a connection to probe. A second failure during
the final GPU check could also bypass the transaction that retains
a supervised worker. Both paths now recheck the contract, watchdog,
active deadline and remaining project budget. A previously pinned
project with an unknown job state gets an inspection ticket only.
The 102 focused offline tests cover interrupted and successful
handoffs, a renewed deadline, contract changes, an absent watchdog,
authentication failures and a denied reservation. The running
operator retained its loaded code. See [operations](CLOUD.md).

### E186 · Measure the cost of filling unused PPO allocations

Keep the deterministic algorithm setting, collection, verification,
staging, optimizer and two passes fixed. Disable automatic sentinel
writes to uninitialized allocations only inside the disposable PPO
epochs. Restore the global setting before the independent FP32
probe, including on exceptional exit. Dense and padded controls
keep the sentinel writes. Reject a treatment unless metrics and
the hashes of model parameters, AdamW state and fixed probe match
the dense control on every cold and warm trial. No change to active
learning, inference or checkpoint formats.

```sh
python -B bench/neural/index_bench.py .neural/native-c2/scratch --iteration 0 --device cpu --exe EXE --runtime bun --games 8 --audit-workers 2 --epochs 2 --repeat 2 --require-exact --arms padding padding-no-prefill
```

Repeat for iteration 1. Each arm starts from the same freshly
audited capture and optimizer as its control. Each round runs
one cold and two warm repetitions, reversing order on the first
warm trial. All 18 trials passed the exact checks. The two captures
had 3,235 and 3,302 rows per pass, including 2,874 and 2,927
voluntary decisions. CPU median warm seconds including staging
were 19.24 and 18.33 for padding versus 21.30 and 18.93 without
prefill, under concurrent CPU work. No CPU speed gain established.

For the pending dual 4090 run use the E177 input package with
only the benchmark changes applied. Keep that package's original
compact 5–7 capture logic and both original Native C2 inputs. The
packaged harness also passed a separate two-game CPU smoke test.
Use 432 games and 12 independent verifiers on each GPU, different
iterations on the two devices. Verify both terminal archives
with `index_replicates.py ATTEMPT --controller LOG --json`.
The immutable launch digest is
`6c2d580a70285a2ae275117d961a7dc031d38cc32f62e4c7a0cf04ab9ea7ce99`.
This comparison covers staging and learning. Measure accepted
games per hour separately if the GPU results merit integration.

### E187 · Follow a visible ice copy when it leaves play

In E184 the server treatment excluded all dynamic actions. Admit
a resource action if it has exactly one public run quote and the
other destination checks pass. Preserve explicit targets and
exclude breaker pumps. E183's match results used the earlier,
more restrictive setting. Keep the expanded flag experimental.

Rust now records the approached installation's exact slot when
the ice enters Archives faceup. Rebase or remove it as cards leave
the pile, including while a run is suspended. Only the offline
target resolver uses it. Never locate the copy by design, a
replacement ice, or the last card in Archives. The public row
and the same approach must still be present. Do not grant a
delayed advancement or change the compact policy observation.

Repeat E184 with `--destinations` on rounds 2, 4 and 5 with release
`f442d0b1aaadde688ec8328e33f8815b2b3545573374a8d439e203e8be7abf85`.
Round 5 was fresh for this resolver. The TS sources ran from an
isolated copy during E183. The tensor, link and trace files were
checked against the final working tree. Rounds 2 and 4 retained
the original input hashes, action counts and step counts.

| Round | Steps | Runner options | Both supplied server | Rust supplied archived ice | Wrong or missing targets |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 | 655,674 | 1,087,496 | 8,376 | 40 | 0 |
| 4 | 676,809 | 1,130,278 | 8,829 | 51 | 0 |
| 5 | 682,586 | 1,149,137 | 8,037 | 43 | 0 |

All 2,592 underlying trajectories passed. On 6,440,744 legal
options across both seats, the offline Rust changes restored all
25,376 differing targets with no regressions. The server-only
TS treatment and Rust agreed on all 25,242 server edits. All
134 additional Rust edits matched the full projected address and
coordinates. This verifies a particular field on the tested
tapes. Other differences, including unresolved source links,
remain. No speed or strength improvement follows from this check.

### E188 · Does more full-profile Scratch training transfer?

Use Horizon B as a completed single-seed measurement. Horizon A
never trained. C and D are independent replications, with the
same parent and other settings, launched after B's terminal
archive was read back from R2. Their future results must be
compared with their own parent panels. Do not tune on these
openings, pool them with compact manual games or treat these
results as independent confirmation.

```sh
python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e149/attempt-401d58b4e2384e3eac33f85c30a92a43 --controller .neural/cloud-credit-e129/after14.log --partial --json
```

The terminal digest was
`68c31da2ff12b948c2d0482b12136ca703d6faccb3b6e6a67fa6733ef8b0e1a2`.
Only B has a completed receipt in this pair. All eight training
blocks and five panels verified. No training starts or panel games
were incomplete. Compare the same 144 development openings in each
seat against each rival at every point. Transfer pools Medium,
Guarded and the reserved Past. Hard control replaces the candidate
on the same deals against the same opponent.

| Games | Training s | Including panels s | Corp vs Hard / 144 | Runner vs Hard / 144 | Corp transfer / 432 | Runner transfer / 432 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 245,760 | 0 | 115.72 | 62 | 37 | 295 | 254 |
| 249,856 | 299.33 | 499.66 | 58 | 48 | 302 | 259 |
| 253,952 | 593.09 | 877.32 | 61 | 40 | 292 | 258 |
| 258,048 | 881.58 | 1,246.59 | 68 | 41 | 278 | 245 |
| 262,144 | 1,178.17 | 1,627.42 | 69 | 47 | 297 | 251 |
| Hard control | | | 83 | 61 | 342 | 291 |

Endpoint against parent, by seat and opponent. Change and paired
95% intervals are in percentage points, clustered by opening.

| Rival | Corp wins | Corp change | Runner wins | Runner change |
| --- | ---: | --- | ---: | --- |
| Medium | 98 → 98 | 0 [-8.64, +8.64] | 76 → 77 | +0.69 [-8.05, +9.44] |
| Guarded | 102 → 107 | +3.47 [-5.47, +12.41] | 81 → 83 | +1.39 [-8.27, +11.04] |
| Past | 95 → 92 | -2.08 [-11.24, +7.07] | 97 → 91 | -4.17 [-13.80, +5.47] |
| Transfer | 295 → 297 | +0.46 [-4.22, +5.15] | 254 → 251 | -0.69 [-6.18, +4.79] |
| Hard | 62 → 69 | +4.86 [-3.63, +13.35] | 37 → 47 | +6.94 [-1.83, +15.72] |

Omitting any one own family left Hard gains of 3.03 to 7.58 pp
for Corp and 5.30 to 8.33 for Runner. On transfer both seats
improved in five own families, tied one and declined in six. The
ranges after dropping an own family were -1.01 to +2.02 pp and
-2.78 to +0.76. The JSON now includes `families` by both axes
against Hard and on transfer. `adjacent` compares directly with
the preceding checkpoint using the interval's training clock.
The last 4,096 games regained 19 Corp transfer wins and six Runner
wins. Both paired intervals still included zero. The recovery
makes a long-run extrapolation from any one segment unreliable.

Seed 167 used full v2 selective timing. Its 16,384 games and
2,281,564 voluntary decisions took 1,178.17 seconds of training,
about 50,063 games/h and 1,937 choices/s. Including all five panels
gives 36,243 games/h. Exclude cloud setup and off-host backup from
both rates. The other GPU's A run had already stopped. These
numbers cannot establish dual-load throughput or the audited
manual Rust target. Retain the baseline pending replication.
This seed shows no evidence of broad gains from scaling alone.

### E189 · Include imported rules in the control cache

Rebuilding the simulator in an isolated directory exposed imports
outside the old rule digest. The catalogue imports physical cards
and the match engine imports turn history and scenario setup.
Hash TypeScript under `heist/`, `puzzles/` and `story/` in addition
to the earlier inputs. This conservative boundary can invalidate
a reference after an unrelated edit in these trees. It preserves
the original cache isolation between development and confirmation.
Existing packaged experiments retain their own sources.

With both scripted and frozen rivals, the control regression
checked a change to one file per tree, including a nested chapter.
Line ending normalization preserved the key. A content change
forced the controls to run. Two small CPU panels on two openings
ran 16 challenger games each. The first played all 14 controls
and the second reused every one with identical outcome records.
This was a wiring check, with no strength inference.

### E190 · Verify complete action references and the acting prompt

Rust now tracks the address of a selected listener through a move,
separately from eligibility of the other listeners. A paid ability
can keep an address across a child window even when there is no
parent reaction. Store the selected score slot and remaining counter
count for scored abilities. Rebase discarded sources, distinguish
host and child, and follow the public departed ice through approach,
encounter and movement. Clear the link on loss of that copy. Do not
pick an identical card by print.

The independent TypeScript reference uses the acting projection.
Rust proposes a menu before reading those labels. Check all five
fields on every action, the visible marker on every prompt and the
entire detached face when it exists. A facedown Archives row can be
addressable but must retain its zero design ID. A synthetic face
can occupy the right row number and still fail. The original policy
and its seat-local history stay on compact 8.

```sh
python -B bench/neural/focus_suite.py .neural/ts-129-heads-b/control --exe bench/rust/target/release/trace7-sim --round 0 --current --destinations --require-exact
```

Repeat with Heads B and C on rounds 0 through 7. Each file
has 432 archived training trajectories. Keep the input hashes.
Omit `--require-exact` to report uncovered cases. Wrong edits
always abort, including a previously correct option damaged by
a new rule. This is an offline check on sampled positions. It
does not establish full rules coverage or a speed gain.

Round 1 initially missed 51 markers even after restoring every
differing menu option. Of these, 47 were paid scored abilities.
Fresh rounds 6 and 7 exposed additional missed sources in damage
prevention, rez choices, advancement tolls and choosing an ice
subroutine. The second run also caught the anonymous Archives
case. On the first combined replay of round 0 the C archive still
had three missing markers and four unresolved option tuples.

The same Warm Reception issue recurred in round 3. Where the
selected listener paid by replacing itself, move its selected
address to Archives without changing pending listeners. For ice
that left the server, check the approached instance and require an
uninterrupted public link to its current slot. Reuse that test
for both the detached subroutine and the breaker's destination.

| Round | Decisions | Options | Different options resolved | Detached faces |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 669,753 | 2,119,670 | 53,322 | 6,904 |
| 1 | 669,756 | 2,130,329 | 55,631 | 6,585 |
| 2 | 655,674 | 2,081,712 | 54,522 | 6,732 |
| 3 | 682,573 | 2,178,919 | 54,434 | 6,415 |
| 4 | 676,809 | 2,166,820 | 56,003 | 6,430 |
| 5 | 682,586 | 2,192,212 | 56,656 | 6,947 |
| 6 | 692,170 | 2,213,089 | 55,100 | 6,518 |
| 7 | 672,636 | 2,146,957 | 56,512 | 6,236 |
| All | 5,401,957 | 17,229,708 | 442,180 | 52,767 |

The first clean set used release SHA-256
`894c10544a215ed4257ef4cc126b4966a167ce7da5dd4b98ea1d8b23f707b556`
for 14 files and
`8537e0042db5e335a23d404f852940eb5f037977e57fc9d6feccf20ba72dc530`
for C round 0 and B round 3.

One final release replayed all 16 files after sharing the public
ice lookup between paid windows and detached subroutines. Its
SHA-256 was
`564df227bb9b113d3f82f5fb1d6315ba3752e05beba841562a58aff4f691d395`.
Verified all three input hashes and the trace digest for every
file and required exact coverage by seat. Corp matched 2,496,655
menus with 228,135 repaired options. Runner matched 2,905,302
menus with 214,045 repaired options. All 6,912 games passed with
no missing markers, wrong edits or unresolved options. Keep the
independent TypeScript referee for new trajectories.

Separately, run `oracle.ts --mode random --pool standard --seed
e190-regression-standard --limit 6000 --games 128 --access-links`
through the native `verify` command and repeat with `varied` in
both the pool and seed. Standard game 5, step 80 exposed a rules
mismatch. Light the Fire! blanked an installed Blood in the Water
during the run. Native projection retained the intrinsic adjustment,
showing a requirement of one instead of zero. Limit blanking to
the affected server and preserve own and opposing visibility.
The corrected runs matched all 88,975 Standard and 77,807 varied
steps, including 166,782 tensor checks across 256 complete games.

### E191 · Do complete current links help a frozen network?

On CPU, use [the matched development commands](README.md#compare-current-action-references-on-a-frozen-policy)
and compare with `curve.py .neural/current-e191/linked --against
.neural/current-e191/base --families`. The challenger was the
245,760-game Scratch parent loaded as compact 8-pass, identical
weights in both arms. The frozen Past was the reserved 49,152-game
Imitation checkpoint. Keep the two ancestries separate. Bun, eight
workers, 96 slots, deterministic sampling at temperature 0.6,
full manual timing and 6,000 steps. These are the same 144 balanced
openings as E183, a diagnostic on the development field.

Change only the challenger's current prompt and options in the
acting projection. Retain the old prior-action encoding. Each arm
played 1,152 challenger games. Baseline generated all 1,008 controls
and treatment reused every one, including both seats against Past.
All 1,008 control outcome records matched. No game hit the limit.
Paired 95% intervals in percentage points use the opening as the
unit. The individual opponents each have 144 games per seat.

| Rival | Corp wins | Corp change | Runner wins | Runner change |
| --- | ---: | --- | ---: | --- |
| Hard | 44 → 48 | +2.78 [−4.69, 10.24] | 47 → 42 | −3.47 [−9.07, 2.13] |
| Medium | 87 → 86 | −0.69 [−8.54, 7.15] | 58 → 56 | −1.39 [−7.79, 5.01] |
| Guarded | 101 → 98 | −2.08 [−10.16, 5.99] | 83 → 87 | +2.78 [−3.31, 8.87] |
| Past | 73 → 73 | 0 [−7.73, 7.73] | 77 → 81 | +2.78 [−4.69, 10.24] |
| Transfer / 432 | 261 → 257 | −0.93 [−5.74, 3.89] | 218 → 224 | +1.39 [−2.41, 5.19] |

Matched Hard won 80 and 64 against itself and 356 and 289
on transfer. The four added Corp wins against Hard disappear
when removing the fourth Corp family. Runner transfer improved
in seven own families, with six net wins in the tenth alone.
Keep the current profile unchanged. The effect of learning with
the corrected references is still open. The Rust diagnostic is
independent of this TypeScript sensitivity test.

### E192 · Reuse registered card projections during inference

Run `registration_cache.py` with a frozen compact 6-pass policy,
the recorded manual choices and a compatible replay executable.
This CPU FP32 test uses one thread and deterministic operations.
Cache the first 24 canonical registration rows by design, owner
and multiplicity. Reuse normalized rows and the key and value
projections in each board read. Keep every original pointer, mask
and summation shape. Reject inbound board references, unsupported
layouts, training mode, mixed precision and stale model versions.
Rebuild after weight writes, including direct storage changes.

```sh
python -B bench/neural/registration_cache.py .neural/cloud-a/scratch/initial.pt .neural/e114-clock-s/control/0000.json --exe .neural/progress-e112b.exe --repeat 4 --join out
```

Repeat with `--join cat`. All 432 games passed original replay.
One real batch for each of 15 padded shapes had identical logits,
values and recurrent output under both variants, using seeded
nonzero histories. Weight the median forward time per shape by
its frequency across 1,129 frames. These represent 163,345 of
164,493 rows, including 145,217 voluntary decisions. Exclude six
dynamic fallback frames. Each variant has its own dense reference.

| Method | Dense s | Cached s | Speedup |
| --- | ---: | ---: | ---: |
| Concatenate projected rows | 368.30 | 368.43 | 1.000× |
| Write directly to a shared buffer | 393.03 | 378.70 | 1.038× |

These are shape-weighted estimates. The second method needed
144 MiB of scratch and 13.47 MiB of cached data, with one 13.45 ms
refresh. The small improvement only affects inference. Defer
GPU work on this isolated optimization until a profile supports
it. Training, simulator and data movement are outside this timer.

### E193 · Replicate the longer Scratch baseline

The two new seeds each ran eight 2,048-game blocks from the
245,760-game parent to 262,144 using the same full v2 recipe as
[E188](#e188--does-more-full-profile-scratch-training-transfer).
Check the terminal receipts, archived weights, rollout histories,
rival and training schedules before comparing the endpoints.

```sh
python -B bench/neural/horizon_compare.py .neural/cloud-horizon-e149/attempt-401d58b4e2384e3eac33f85c30a92a43 .neural/cloud-horizon-e181/attempt-8d04571d3df540ad96b52da847519eee --b-controller .neural/cloud-credit-e129/after14.log --cd-controller .neural/cloud-horizon-e181/after20.log --load --json
```

C (227) and D (229) each used their own 144 development openings,
one per family pair. Each opening was repeated within a seed across
checkpoints and opponents. All five panels completed on each run.
Use the last against the first. Each entry below shows parent wins
→ final wins, with the matched Hard control in parentheses.

| Seed and seat | Hard | Medium | Guarded | Past | Transfer / 432 |
| --- | ---: | ---: | ---: | ---: | ---: |
| C Corp | 68 → 61 (87) | 88 → 95 (119) | 106 → 105 (110) | 92 → 93 (95) | 286 → 293 (324) |
| C Runner | 47 → 49 (57) | 76 → 86 (86) | 79 → 77 (104) | 91 → 104 (102) | 246 → 267 (292) |
| D Corp | 55 → 59 (92) | 93 → 97 (111) | 97 → 106 (114) | 99 → 102 (95) | 289 → 305 (320) |
| D Runner | 47 → 58 (52) | 64 → 70 (83) | 88 → 88 (105) | 92 → 100 (89) | 244 → 258 (277) |

Paired changes in percentage points with 95% intervals by opening.
The last column is the descriptive mean and sample SD over B, C
and D. This spread includes both training and development deal
variation. All three runs share an ancestor. Avoid a pooled interval.

| Seat and field | C | D | B/C/D mean ± SD |
| --- | --- | --- | --- |
| Corp vs Hard | −4.86 [−13.99, 4.27] | +2.78 [−7.06, 12.62] | +0.93 ± 5.12 |
| Runner vs Hard | +1.39 [−7.87, 10.65] | +7.64 [−0.80, 16.08] | +5.32 ± 3.43 |
| Corp transfer | +1.62 [−3.78, 7.02] | +3.70 [−1.37, 8.78] | +1.93 ± 1.64 |
| Runner transfer | +4.86 [−1.07, 10.80] | +3.24 [−2.20, 8.68] | +2.47 ± 2.86 |

Runner transfer improved in 9 of 12 own families for C and 7 of
12 for D. Dropping any one own or opposing family left a positive
change on both runs. Medium and Past supplied the gains. Guarded
was flat or slightly worse. Corp vs Hard fell on C even when
dropping any single family and rose on D. The Hard control won
87 and 92 as Corp on these deals. Runner was six wins above the
Hard control on D and eight below it on C. More play looks
promising for Runner. No seat has reliable evidence for the 70%
target or a reason to open confirmation. Keep the predeclared
architecture comparisons and preserve the shared parent.

The seat advantage varies with the deals. Relative to Hard playing
the same seat against Hard, final Scratch had 14, 26 and 33 fewer
Corp wins in B, C and D, respectively. Runner was 14 below, eight
below and six above. Against the other three rivals, Scratch
trailed the corresponding Hard controls on all three panels in
both seats. The Corp gaps were 45, 31 and 15 wins out of 432.
The Runner gaps were 40, 25 and 19. Each seed is a separate fork
and set of openings. Their order carries no learning trend.

| Seed | Voluntary decisions | Training s | Games/h | Decisions/s | Games/h with panels |
| --- | ---: | ---: | ---: | ---: | ---: |
| C | 2,290,786 | 1,199.80 | 49,160 | 1,909 | 36,208 |
| D | 2,254,030 | 1,193.02 | 49,440 | 1,889 | 35,988 |

Both GPUs ran training commands concurrently for 1,181.95 of
1,210.87 seconds with either training. Aggregate throughput across
the union was 97,422 games/h. Including intervening evaluation
gaps gives 81,710. Including every panel gives 71,974. Exclude
setup and off-host backup. Rollout took 691 and 689 seconds, PPO
462 and 456. Keep these full v2 measurements separate from the
100,000 per GPU manual Rust target with independent verification.

On these particular workloads, 100,000 games/h allows 589.824
seconds per 16,384 games. Rollout alone took 691.23 and 689.25
seconds. Even subtracting all recorded PPO time with every other
duration fixed would leave 79,934 and 80,075 games/h. Improving
PPO alone cannot reach the goal here. Measure simulation, batching
and inference together on the independently audited workload before
deciding which optimization to scale. These arithmetic limits
assume unchanged rollout times and exclude evaluation.

With `--load` intersect the separate local monitor with both
verified command clocks. Exclude one sampling interval at each
block boundary, breaks and polls without two active slots.
On 569 simultaneous samples, C and D averaged 36.53% and 36.24%
device activity. The 95th percentile was 87% for each. Both
reached at least 80% together on 27 polls and never reached
90% together. Peak memory in those samples was 13,966 and 15,856
MiB. Average power was 112 and 138 W. The container used 12.66
CPU cores on average against a 30.72 quota. Throttling occurred
in 2.27% of observed CPU periods. The monitor is outside the
terminal archive digests. Sampling cannot measure achieved FLOPs
or attribute idle time to specific pipeline stages.

Verified terminal archive SHA-256 digests for C and D, respectively.

```text
80e6361d49c83c141a3791bec81069db2d9266e08d2e5f105a1a3093568ac235
48a01e3eb99f236b39ee7eda89b8c9e0c80de81db9cedba90035477424938d4f
```

### E194 · Check catalogue padding under belief supervision

Horizon C and D spent 918.34 of 2,392.82 training seconds in
PPO (38.4%). E150 distributed reads from the computed catalogue
for padded rows in a separate manual workload. With belief
supervision enabled, the ordinary model deliberately uses the dense
path. Arbitrary derivatives on padded belief scores can affect
parameters. This separate CPU experiment checks the narrower
case of BCE applied only to known targets.

```sh
python -B -m unittest discover -s bench/neural -p test_belief_padding.py -v
python -B bench/neural/belief_padding_probe.py .neural/long-f/scratch-245760.pt
```

At each dense Resident gather, check zone and action kind
against physical counts, pointers against board bounds and
the selected index against the legal menu size. Require ignored
belief labels on padding and invalid tails. Leave genuine
design zero rows alone, including hidden cards and actions
without a printed source. Reuse the existing detached catalogue
rows for physical padding only. Read the same belief head on the
shared features and keep targets outside the policy.

The synthetic checks exercised duplicates, singleton menus,
three repeated tail rows, positive and negative labels, reversed
block order, practice-only updates and malformed batches. In the
real-data probe use the 245,760-game Scratch weights and AdamW
state for both arms. Four complete Standard self-play games on
Bun, seed `belief-padding-194`, yielded eight seat histories with
911 decisions and 763 voluntary choices. Two FP32 passes at
length 16 and up to 256 steps per minibatch produced eight
exactly matched updates. Check outputs, training metrics,
gradients before and after clipping, weights and optimizer state
at every step. No checkpoints were written. Rollout row SHA-256
was `3370e7195888b2f9c62efadf2c724f5c2ef16e7f162395549eb8fab6985e476f`.

This verifies the masked loss on a small CPU sample. It gives
no GPU timing estimate. Before enabling the change, compare
two consecutive representative blocks on each GPU, reverse
order, check all artifacts again under the actual precision
and include staging and rollout in the speed decision.

### E195 · Train with projected current references

Compact 9 puts the acting seat's current five action fields, prompt
marker and visible detached face on the training wire. Keep compact 8
history after the choice. The shadow verifier derives the same inputs
from TypeScript independently of Rust. Bind the profile to training,
recovery, resume and evaluation. Preserve older checkpoints and locked
runs. The new path is opt-in and requires independent verification for
native PPO.

Transfer the teacher-free 245,760-game Scratch model into v8-pass and
v9-pass with the same weights and no optimizer transfer. On eight
development deals (`profile-current-195-dev`, sampled at 0.6, four Bun
workers, 32 slots), compare v8-pass with the explicit E191 switch to
v9-pass from metadata. Both seats played Hard, Medium, Guarded and Past.
All 64 challenger records and 56 fixed control records agreed after
excluding the profile, checkpoint and intervention identifiers. These
paths are supposed to agree. This gives no evidence about strength.

Run the two-update CPU example in the README. The four training games
comprised 1,797 steps, 846 decisions and 744 voluntary choices. No
replacements. Train with two PPO passes and repeat the second update
using the first checkpoint and its SHA-256. The 405 tensor storages,
metadata, RNG and optimizer state agreed exactly after reload. The
serialized files can have different hashes. Resuming under v8 failed
before creating an output. This exercise used Rust build
`2e52ee9b38f4bdd895b9811e1ba6f027fbaacacb98f5a8a6c685497deb4c9266`.

On the first 432 fresh games that build retired one game. At step 293
of deal 336 in `current-195-fresh/9/0`, The World Tree left play with
its host. The following search still needed the physical source in the
heap. Track a selected rig card through removal, including child
windows and memory enforcement. Rebase on earlier heap removals and
invalidate on removal of the tracked copy. Replay all 436 games on the
corrected build. They completed directly in 329,975 steps with 169,372
policy rows. The new build SHA-256 was
`0cdd68dd4ceebb39bcf3e651beca71f5378b9b86f1efbc758234337572571adb`.

With the frozen v9-pass transfer, run `native_coverage.py` with
`--scratch-only --deals current-195-fresh --rotations 9 10 --seed 251`.
Both rotations completed directly. TypeScript verified all 864 games,
657,793 steps and 298,597 decisions. Rotation 9 reproduced every accepted
choice and digest including the recovered game. The registrations cover
all 613 prints. Some registered cards never reached play. Independently,
128 random Standard games and 128 varied games with the current tensor
oracle matched across 86,436 and 77,598 steps respectively.

For a fixed-action cost check use `current_replay.py` on the
Heads B control round 0 and Heads C control round 7. First reproduce
each original compact 6 audit. Then hold its decisions, automatic
passes, chance and outcomes fixed. Verify both new profiles independently
in Bun before timing two warm repetitions in alternating order.

| Tape | Steps | Rows | Rust 8 s | Rust 9 s | TS audit 8 / 9 s |
| --- | ---: | ---: | ---: | ---: | ---: |
| B | 339,060 | 172,437 | 1.663, 1.771 | 1.684, 1.737 | 12.36 / 15.02 |
| C | 337,877 | 175,583 | 2.003, 2.021 | 2.128, 2.202 | 13.51 / 16.71 |

Every game changed its observation digest between profiles. All repeats
matched the corresponding new digest. These local runs used six Rust
threads and eight audit workers with other CPU activity. They exclude
inference and learning. Check the referee cost in overlapping rollout
before scaling. The strength experiment still needs matched training
from identical weights with both seats on fresh development openings.

### E196 · Measure padding and genuine zero-design gradients

Replay the Clock A control's first 432 verified games on CPU. Use
the real sequence order for two PPO passes (seed 17, length 16,
1,024 rows per learner batch). Across 164,493 policy rows and 334
minibatches, count all allocated reads including repeated tails, and
identify the ones that can contribute a gradient.

```sh
python -B bench/neural/catalogue_backward.py .neural/e114-clock-s/control/0000.json --exe .neural/progress-e112b.exe --proof .neural/cloud-a/scratch/initial.pt
```

| Lookup | Allocated | Live | Eligible to skip | Live design zero |
| --- | ---: | ---: | ---: | ---: |
| Board | 38,193,440 | 29,229,520 | 23.47% | 4,340,558 |
| Action | 7,081,120 | 1,737,714 | 75.46% | 655,560 |

After E150 dispersion no dummy index was the longest reduction.
Summing the longest lengths over minibatches gives 4,512,958 board
and 666,694 action reads before compaction. After compaction design
zero is always longest. It includes hidden cards and moves without a
printed source. The compact FP32 gradients alone would occupy 23.78 GB
cumulatively. Any savings need to cover selection and movement costs.

On deal 0 (350 decisions), recompute recurrent state and log
probabilities in FP32. With fresh AdamW, all 8,628 live zero board
reads and 1,378 live zero action reads received gradients over two
passes. Both simple compaction and a stable-order segment sum for
design zero reproduced gradients, parameters, optimizer and metrics
exactly. A separate mask-and-expand path changed the gradients by up
to 9.55e-9 and AdamW state by 7.57e-10. Drop that variant from the
exactness trial. Test the other two on CUDA with precomputed indices
before any rollout. This is a diagnostic only.

### E197 · Locate idle GPU time during simultaneous Width training

Read the first two terminal archives of the locked E157 crossover.
Widths and seeds differ here. Defer any strength comparison until
the other two trials finish. These are full v2 Bun games with
curriculum practice and two PPO passes. Keep them separate from
the manual Rust target with independent verification.

```sh
python -B bench/neural/width_replicates.py .neural/cloud-width-e157/attempt-08bd27590e854ae2a5a18b4633687e77 --controller .neural/cloud-horizon-e181/after20.log --partial --load
```

Both slots finished 32,768 games. The clock includes startup,
rollout, staging, learning and saves across 16 training launches.
Exclude evaluation and archive transfers. The report without
the new load section is unchanged.

| Slot, width, seed | Practice | Choices | Wall s | Rollout s | PPO s | Choices/s | Games/h |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0, 192, 173 | 6,302 | 3,261,574 | 1,946.73 | 1,093.67 | 761.62 | 1,675 | 60,597 |
| 1, 256, 179 | 6,135 | 3,370,598 | 2,111.14 | 1,171.72 | 836.42 | 1,597 | 55,877 |

Of 912 simultaneous in-training polls, 394 can be assigned to
both phases after allowing for rounding, all unmeasured time in
each launch and the monitor interval. Leave 518 unassigned.
Average GPU busy across all 912 was 35.2% and 40.4%, respectively.
Compute mean container CPU from contiguous counter intervals only.
The quota was 30.72 cores.

| Slot 0 / slot 1 | Polls | GPU 0 busy | GPU 1 busy | CPU cores |
| --- | ---: | ---: | ---: | ---: |
| Rollout / rollout | 167 | 17.7% | 20.4% | 20.87 |
| Rollout / PPO | 87 | 17.3% | 77.9% | 11.95 |
| PPO / rollout | 79 | 73.3% | 22.5% | 11.46 |
| PPO / PPO | 61 | 74.9% | 79.4% | 2.50 |

Each device remains much less busy during rollout even while
the other is updating. In simultaneous rollout, just 0.07% of
measured CPU quota periods throttled. The conservative phase
sample can underrepresent short phases and transitions. Activity
measures time with kernels running. It cannot identify which
kernels or host operations limit throughput. Prioritize a
timeline of ready rows, actor and verifier work, transfers and
inference gaps under the audited manual workload. Continue to
measure end-to-end wall and matched learning quality.

### E198 · GPU activity and CPU contention during verified Rust self-play

Repeat the E150 and E160 offline reports with `--load`. Verify the
pinned launches, terminal archive hashes, both ordered device slots,
the four updates per process and all earlier equality checks before
joining the monitor file. Use the monitor's elapsed header time to
align its monotonic readings with worker dates. This correction left
the E197 Width report unchanged. Keep the telemetry separate from
the authenticated archive evidence.

```sh
python -B bench/neural/dual_pair_report.py .neural/cloud-padding-e124/attempt-0845d06ab98d45a5bf87cc641093a1b1 --controller .neural/cloud-board-e116/after7.log --json --load
python -B bench/neural/dual_pair_report.py .neural/cloud-credit-e129/attempt-9cfe23beb81d4632847e720584b132a8 --controller .neural/cloud-credit-e129/after14.log --json --load
```

The worker wrote the arguments before the first update and its final
log after the last. The interval between their archived modification
times exceeded the four measured updates by 32–37 ms across eight
processes. Allow that entire slack on either side of each phase.
Native starts with primary collection and includes streaming checks
through saving the sampled choices. Add rollout and credit once, then
subtract native to isolate the remainder. This handles speculative
credit during verification. Exclude that remainder, staging and saves
from both labels. PPO covers just the two optimization passes.

The table keeps the other slot inside a training process even if its
phase is unknown. Use the sorted UUIDs, ensure both jobs are active
and discard a sampling interval at both ends of each window.

| Trial and slot | Native polls | Mean busy | PPO polls | Mean busy |
| --- | ---: | ---: | ---: | ---: |
| E150 slot 0 | 25 | 42.3% | 69 | 71.2% |
| E150 slot 1 | 24 | 42.2% | 74 | 71.1% |
| E160 slot 0 | 33 | 38.0% | 57 | 69.3% |
| E160 slot 1 | 27 | 38.6% | 63 | 68.8% |

Now require both phases to be known. Classify 59 of 149 simultaneous
polls in E150 and 62 of 147 in E160. The CPU quota was 30.72 cores.
Count CPU deltas only between adjacent valid polls in the same pair
of phase windows.

| Trial | Slot 0 / slot 1 | Polls | CPU sample s | Mean cores | Throttled periods |
| --- | --- | ---: | ---: | ---: | ---: |
| E150 | Native / native | 5 | 7.97 | 29.36 | 76.3% |
| E150 | Native / PPO | 9 | 12.04 | 14.88 | 0% |
| E150 | PPO / native | 16 | 18.11 | 13.35 | 0% |
| E150 | PPO / PPO | 29 | 43.96 | 2.04 | 0% |
| E160 | Native / native | 15 | 18.02 | 24.70 | 38.1% |
| E160 | PPO / native | 2 | 0 | — | — |
| E160 | PPO / PPO | 45 | 73.95 | 2.02 | 0% |

These samples support a test for contention during simultaneous
collection. The fraction of quota periods with throttling cannot
measure lost wall time. Just 20 polls caught two native phases.
The same 1,728 games and four update boundaries were repeated in
both studies. Across all eight executions, reconstruct identical
queue widths from the ordered decisions, checking the call counts,
peaks and row totals against the logs. Of 5,869 calls, 3,355 (57.2%)
had fewer than 64 rows but processed only 33,172 of 694,124 rows
(4.8%). Median width was 28, mean 118.27, with 384 available slots.
Each execution uploaded 7.65 GB and read back 0.64 GB. Measure the
cost of these small calls before changing batching or policy freshness.

Project the E182 delay once at the start, preserving all durations
and the gap between processes. Give each interval its full timing
uncertainty. Bounds below describe simultaneous primary collection
in seconds. Extra time is the change in the later final log timestamp
relative to the original start.

| Trial | Recorded overlap | Delay slot 0 | Extra s | Delay slot 1 | Extra s |
| --- | ---: | ---: | ---: | ---: | ---: |
| E150 | 19.89–20.10 | 13.23–13.50 | 18.00 | 32.18–32.59 | 10.68 |
| E160 | 60.75–61.31 | 0 | 18.00 | 2.76–2.83 | 12.44 |

The same deliberate 18-second separation could increase overlap
when process lengths diverge. Keep both lead orders in a live test.
Measure combined elapsed time including the delay, two-pass PPO,
verification, recovery and saves. Retain synchronized starts as
the control. No GPU speedup or learning result follows from shifting
these timestamps. Neither the running queue nor its policy changed.

### E199 · Time collection by actual dispatch size

Start both forks from the teacher-free 245,760 parent, on E160's
four ordered compact 6 workloads of 432 games each. Fix seed 53,
384 slots, 12 independent audit workers, streamed verification,
recovery, overlapping credit, padding and two PPO epochs. Swap
stock-first and actor-first between devices. The treatment skips
PyTorch's deterministic fill of uninitialized allocations only
inside primary collection, including graph capture. Keep strict
deterministic algorithm selection. Restore the setting even on
error, before repairs or optimization. Run in disposable processes.

Use deltas of the original arena clocks. Separate the first frame of
each round and all captures. Group the rest by actual row count with
inclusive upper bounds 1, 8, 32, 63, 128, 256, 384, then overflow.
The final result-only read has no inference batch. Charge it in
elapsed time. Cross-check counters, transfers, order-sensitive
shape hashes, audited trajectories, recovery and checkpoints.
Judge the full process and report collection separately. Reject
a graph allocation failure or any changed execution evidence.

CPU preflight on the first 72 deals matched all 56,014 steps,
28,577 policy rows, 25,256 voluntary decisions and the resulting
checkpoint without repair. Of 964 calls, 779 held fewer than 64
rows. Stock took 161.42 s and the treatment took 177.20 s, including
26.53 and 35.83 s in primary collection. Other CPU work overlapped.
Two more four-game checks used reverse order across two updates
and the newer compact 9 profile in forward order. Both matched
each checkpoint without repair, across 2,447 and 1,797 steps
respectively. Re-reading E150 and E160 with telemetry reproduced
their complete prior reports. CUDA timing and exactness remain open.

### E200 · Reduce gradients for live catalogue entries

Compare dense, padding, padding-live and padding-segment from the
same two archived Scratch captures used for E186, one per device.
The final two variants preserve the forward pass and route only
physical rows of valid sequence steps through the gradient sum.
Keep genuine design ID zero, including server and action rows.
The segment variant sums these IDs separately. Include building
the selection indices, transferring them and both PPO epochs.
Run all arms cold, then in reverse and forward warm order. The
worker must reject drift in metrics, parameters, optimizer state
or probe. In particular, CUDA summation order is unverified.

In a four-game CPU check, both epochs together reduced board
entries from 545,696 to 303,478 and action entries from 122,208
to 17,598 while retaining 44,448 and 7,246 valid zero IDs.
All 1,757 policy decisions, including 1,589 voluntary choices,
passed the referee. The frozen package also ran two games per
capture. All 24 trials matched exactly. The table shows mean
warm time in seconds including preparation.

| Capture | Policy rows | Voluntary | Dense | Padding | Live | Segment |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 844 | 765 | 4.492 | 4.155 | 4.427 | 4.199 |
| 1 | 923 | 835 | 5.664 | 5.865 | 5.895 | 5.955 |

Neither variant saved time against padding on these two small CPU
captures. Keep the existing trainer unchanged. A GPU win would
still need a complete audited run to establish games per hour.

### E201 · Measure compact 9 projections in Rust and the referee

Use E195's accepted choices from rotations 9 and 10. Both rules
engines must match all 864 deals, 657,793 steps and 338,638 policy
rows. In Rust, index immutable subroutine effects and reuse the
visible-row buffer. Recompute live effects and seat-dependent
positions. Skip extra menu copies only when the acting view has
no prompt or synthetic access. Keep the compact 8 memory record.
In Bun, reuse the projected view only if there is no prompt focus.
Check the links against the original rows before reduction.

The timing builds were `profile-e195c` and
`ef74481b3501ca9665f2a86a4c2605a701404361f0bc39ef013b36b2a26b80f8`.
With `TRACE7_POLICY_THREADS=1`, reverse the four-run order between
rotations. Python driving and checking the Rust wire averaged
2.916 → 2.697 s per tape (−7.5%, with individual reductions of
0.7% and 13%). Feeding the same recorded answer streams to
`shadow-policy` with the output discarded averaged 1.201 → 1.079 s
(−10.2%, eight replays per build including both orders on both tapes).
The untimed verification compared the actual returned data.

Use [the independent audit crossover](../rust/README.md#measure-the-independent-typescript-audit).
Warm each of four Bun workers on six games, alternate order within
each tape and reverse it on the next pass. Both passes matched all
digests, outcomes, steps and passes. Summed replay worker time fell
from 354.848 to 329.730 s (−7.08%). These clocks overlap during
training. Do not add the reductions or apply them to games per hour.

### E202 · Locate a set-aside access without changing seat history

A random varied game stopped at deal 78, step 309. Both E201 timing
builds rejected the same unsupported prompt. Khusyuk had set aside
an Urtica Cipher. Compact 9 needed the marked public card in Corp's
other area, while compact 8 retained its synthetic access face.
Locate the chosen physical slot within the visible set-aside group
after earlier public cards. Never guess from the print. Preserve
explicit tools and the older action history. Reject stale addresses.

Independently, the E201 binary required one recovery in a fresh
432-game v9-pass Scratch rotation. Deal 241 stopped at step 200 with
Shipment from Vladisibirsk in the third public slot. The corrected
binary replayed all 1,296 archived games across the three rotations
without a stop or mismatch, including that recovery (988,864 steps,
506,153 policy rows). The binary SHA-256 was
`36494fa4d1152beadfbb13a3a0a616339650cc0391b6771aa9605b7a69abf95d`.

```sh
bun bench/rust/oracle.ts --mode random --pool varied --seed current-index-a-varied --limit 6000 --games 128 --tensors --current-links | EXE verify -
bun bench/rust/oracle.ts --mode random --pool standard --seed current-index-a-standard --limit 6000 --games 128 --tensors --current-links | EXE verify -
```

Both random suites completed on the corrected build. The varied
suite matched 78,609 tensors and menus and Standard matched 82,623.
The original witness matched all 690 steps under both compact 8
and compact 9. These tests sample card interactions and leave the
locked training runs unchanged.

Run the E195 v9-pass Scratch transfer with `native_coverage.py`,
`--scratch-only --deals current-201-fresh --rotations 11 12 --seed 263`.
All 613 prints appeared in registered lists in each rotation.
Rotation 11 now completed all 432 games directly. It reproduced
the E201 schedule, moves, accepted referee evidence and rollout
hash. The behavior hash differed after removing recovery and its
single-game inference batches. A second direct run of rotation 11
matched both hashes exactly, including the float32 behavior data.
Treat the two versions as different training conditions. On rotation
12 the verifier disputed one observation (E204). Overall 863/864
games completed directly. The independent replay supplied the
remaining accepted game. No optimizer steps were taken.

### E203 · Compare width from a common initial policy

Read all four E157 terminal archives using the E197 command without
`--partial`. Both orders completed. Check each arm's original rollout,
neutral evaluation outcomes, training assignments, controls, weights
and timings before comparing widths. Both independent seeds had
matched starts and distinct initialized weights. There were no
incomplete games or capped panel results. The 32,768 training games
per arm include 6,302 practice games in A and 6,135 in B. Each
endpoint faced four rivals on 144 fresh paired development openings
per seat with fixed controls. No confirmation openings were used.

| Seed | Width | Parameters | GPU min | Choices | Training games/h |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 173 | 192 | 2,610,307 | 32.45 | 3,261,574 | 60,597 |
| 173 | 256 | 4,496,211 | 35.31 | 3,371,002 | 55,674 |
| 179 | 192 | 2,610,307 | 30.75 | 3,155,139 | 63,937 |
| 179 | 256 | 4,496,211 | 35.19 | 3,370,598 | 55,877 |

Both GPUs were in training during 1,778 polls, averaging 38.8%
and 38.2% busy. Peak memory use was 23,490 and 23,062 MiB. These
full v2 Bun clocks exclude evaluation and transfers. Keep them
separate from the audited manual Rust throughput target.

Entries below show wins with width 192 → 256. Transfer counts
wins over Medium, Guarded and Past combined. All other columns
use 144 games each. The Hard control is Hard in the same seat
against Hard on the same openings.

| Seed, seat | Hard | Hard control | Medium | Guarded | Past | Transfer /432 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 173 Corp | 6 → 7 | 85 | 29 → 26 | 14 → 13 | 23 → 18 | 66 → 57 |
| 173 Runner | 7 → 12 | 59 | 10 → 14 | 25 → 22 | 19 → 14 | 54 → 50 |
| 179 Corp | 6 → 7 | 86 | 18 → 24 | 3 → 12 | 24 → 25 | 45 → 61 |
| 179 Runner | 8 → 15 | 58 | 19 → 14 | 28 → 24 | 21 → 19 | 68 → 57 |

For each opening, take each model's change from the shared start
divided by its measured GPU hours, then subtract 192 from 256.
Keep repeated rivals together. Use a paired normal interval with
sample variance across 144 openings, conditional on seed and wall
times. The last column gives the range of the equal-game effect
when omitting each Corp or Runner family in turn.

| Seed, seat | Field | Change pp [95%] | Extra gain pp/h [95%] | Omit one family pp |
| --- | --- | ---: | ---: | ---: |
| 173 Corp | Hard | +0.69 [−3.83, 5.22] | +0.66 [−7.35, 8.67] | −0.76 to 2.27 |
| 173 Runner | Hard | +3.47 [−1.79, 8.73] | +5.38 [−3.79, 14.54] | +2.27 to 5.30 |
| 179 Corp | Hard | +0.69 [−3.83, 5.22] | +0.16 [−8.10, 8.42] | −0.76 to 2.27 |
| 179 Runner | Hard | +4.86 [−0.71, 10.44] | +7.61 [−2.53, 17.74] | +3.79 to 6.06 |
| 173 Corp | Transfer | −2.08 [−6.22, 2.05] | −5.45 [−12.81, 1.90] | −3.03 to −1.01 |
| 173 Runner | Transfer | −0.93 [−4.89, 3.04] | −3.03 [−10.07, 4.00] | −2.27 to 0.00 |
| 179 Corp | Transfer | +3.70 [−0.57, 7.98] | +4.32 [−3.41, 12.06] | +2.78 to 5.30 |
| 179 Runner | Transfer | −2.55 [−5.96, 0.87] | −7.13 [−13.35, −0.91] | −3.54 to −1.52 |

Keep width 192 for routine experiments. Width 256 took 8.8% and
14.4% longer. The direction of the Runner gain against Hard repeated
and survived every single-family omission. Both Runner transfer
changes went the other way. All eight equal-game intervals above
include zero. The per-hour difference in one cell is exploratory
given multiple comparisons. These are early learning rates, with
only two independent seeds. They cannot rank converged models or
predict performance after scaling. Compare longer independently
replicated runs if later evidence favors added capacity.

### E204 · Keep the parent encounter during an interrupted install

In E202 rotation 12, the Rust and TypeScript executions of the
original moves on deal 260 ended with the same winner after 1,213
steps. Their policy digests differed. Reject the whole trajectory
and rerun with the independent referee. Both Bun projections agreed
on both sets of choices. The new game ended after 1,251 steps with
a Runner win. The first action difference was policy index 435,
at step 1097. Keep both transcripts for the differential test.

The expanded states and views first differed on the run phase at
that same step. Event Horizon left play, Ob triggered an install
and the Runner was deciding whether to use Lago Paranoá Shelter.
The Rust view had advanced to movement. The active installation
still belonged to the encounter. Read its saved timing point during
child prompts, including a nested draw. Leave the ordinary transition
to movement intact once the window returns.

The revised binary
`f1ebc1959536e4a0c0c015d6c932183ea86300193941fab586e46aab3e6925bc`
passed both expanded trajectories with no tensor differences.
Separately, replay all 432 games with each version of the deal.
The two tapes matched their own referee evidence over 170,553
and 170,564 policy rows. Running `native_replay.py` over all four
accepted rotations from E195 and E202 reproduced 1,728/1,728 games,
1,326,294 steps and 676,717 policy rows. No stops or mismatches.

Finally rerun `native_coverage.py` with the same E202 settings and
`--rotations 12` alone. The corrected build generated 432/432 games
directly, 337,430 steps and 149,943 voluntary choices. No games
stopped or required replacement. Every choice and referee record
matched the accepted rotation, including the Runner win in deal 260.
The rollout hash matched. As in rotation 11, the behavior hash
changed between the repaired and direct versions. This checks
rules and observations on the measured games. It gives no guarantee
of byte-identical updates after a replay or exhaustive card coverage.

### E205 · Verify the interrupted-install repair on Linux

Cross-built the E204 simulator for the training host from f40aa933.
The static Linux executable (SHA-256
`0a1ef0fd73439dba4104f39b83f02068937b81abd1a8feed1a4b650bc6664123`)
and Windows release produced the same records across the two E202
accepted rotations, 864 games, 668,501 steps and 338,079 policy rows.
Also replayed the earlier disputed tape (432 games, 337,392 steps)
and E141 v8-pass (432 games, 350,298 steps). The two disputed
observations now agree with the TypeScript referee on both builds.
Count overlapping replay sets separately. Retain independent verification
on every rollout. Local build manifest and parity driver in
`.neural/linux-e205`. Keep the previous frozen studies intact.

### E206 · Group catalogue gradients by destination

CPU feasibility check in `.neural/derivative206`. For a 432-game
Clock A rollout, 14,614,760 of 19,096,720 board slots per pass
were live. Registered lists accounted for 6,901,738 of those live
slots (47.2%). Build a reverse list of source positions per embedding
ID and sum upstream derivatives with embedding bags. Across both
passes E200 would gather 29,229,520 live board rows and 1,737,714
action rows of width 192. Omitting those FP32 intermediates avoids
23.78 GB of cumulative tensor payload, or 47.57 GB assuming one write
and one read. The reverse lists cost 126 MB and about 0.36 s to build
after gathering IDs. Peak VRAM and actual GPU memory traffic remain
unmeasured for this change.

Replayed native-c2 with `bench.py 0 4 2 padding actions reverse`
and `bench.py 1 2 2 padding segment reverse`. All 18 CPU trials matched
including gradients before clipping and restored optimizer state.
Four-game warm staging plus PPO took 8.28 s with padding vs 8.26 s
with reverse lists. Two-game restored runs took 4.12 vs 4.10 s.
No clear speedup. Revisit on CUDA only if E200 shows a material
reduction cost. Watch summation order and the long zero-ID group.
Discard the sparse text projection, which changed gradients for
a small fraction of the work.

### E207 · Measure concentration of policy updates

On E195c rotation zero, measure each voluntary decision at behavior
policy before PPO. On 48 sampled games, the final ten decisions
accounted for 58.2% of Corp and 54.6% of Runner squared logit
gradient norms, despite only 10.0% and 3.9% of decisions respectively.
For advantage A and policy p this quantity is
`A² (1 - 2 p[chosen] + sum(p²))`. Check this finding on a different
64 games by using the actual final policy layer inputs h, measuring
`A² ||h[chosen] - sum(p h)||²`. The top 1% of decisions contributed
51.6% and 61.8% of the squared norms. These sums omit cancellation
between decisions. Large contributions might carry useful information.
E209 tests the effect of changing weights on play.

### E208 · Compare public access history with current card links

Run `native_trial.py --link-order access-first --training-seed 277`
and reverse with `--link-order current-first --training-seed 281`.
Each pair transfers Scratch 245,760 independently to v8-pass and
v9-pass, with the same optimizer reset. Both encode access history.
Only v9 projects the acting seat's five current action fields, prompt
marker and visible detached face into the observation.
No assumption of identical opening actions. Compare endpoint wins
and paired changes from the respective starting policies. Report
both seats and Hard separately from Medium, Guarded and frozen Past.
Use 144 development openings per seed, shared controls within each
suite, 16 updates of 432 games per arm and two PPO passes. Both
schedules cover all 613 printed card IDs. Past
is confined to evaluation. The reserved confirmation suite stays closed.

Local CPU smoke with Bun, packed inputs and persistent verification
completed four games per arm in two updates, 3,806 and 2,997 steps,
no disputes or replays. Tested interrupted restoration in the second
arm and order reversal. The pinned `queue_links.py` launcher uses
the E205 binary and checks both frozen worker scripts. Two full
pairs (27,648 games) queued after E200 on the same supervised lease.
Smoke scores are unsuitable for comparing strength.

### E209 · Compare bounded voluntary credit with ordinary PPO

The E207 full-layer sample used the second slice of a seed-17
permutation of E195c rotation zero. Run
`python -B .neural/e207/diagnose.py explore` and repeat with
`holdout`. The latter refers to 64 disjoint diagnostic games from
the same rollout, unrelated to confirmation. Measure the last linear
layer in FP32 before the first update. Cap voluntary advantages at
±0.25, then use one positive factor per seat across the whole rollout
to restore the sum of absolute advantages. The final values can exceed
0.25. Do this once before partitioning into minibatches. Keep forced
rows, critic targets, entropy and PPO ratio clipping unchanged. Shared
parameters and global gradient clipping can still change other updates.

| Frozen diagnostic | Corp | Runner |
| --- | ---: | ---: |
| Voluntary decisions above the cap | 460 / 6,089 | 449 / 14,989 |
| Scale after clipping | 1.165 | 1.083 |
| Largest 1% share of squared norms | 51.6% → 31.5% | 61.7% → 49.4% |
| Last ten share of squared norms | 46.2% → 21.8% | 29.5% → 14.6% |
| Median cosine between two 32-game gradients | .294 → .354 | .222 → .220 |

The last line uses 512 random splits and does not suggest better
Runner agreement. There were no sign flips. The treatment may suppress
rare informative decisions. Judge it by playing strength on independent
deals, including the cost per GPU-hour, without changing any rewards.

For the test, transfer the same 245,760-game Scratch parent to v9-pass
for both arms. Compare `native_trial.py --current-links --bounded-order
control-first --training-seed 283` and reverse the order on seed 293.
Each seed has its own 16 × 432 games per arm, two passes, learning rate
0.000003, 144 paired development openings and four opponents in both
seats. Only the treatment invokes `native.py --robust-actor`. The paired
check compares the first rollout including the raw credit digest before
clipping. Later rounds use the respective updated policies. Require
independent verification, including any replacement games, before PPO.
Use the same worker and flags on restoration. The CPU end-to-end check
ran the bounded arm first, four games per arm in two updates, 2,208 steps
and 1,134 voluntary choices per arm. No disagreements or repairs. Raw
round-zero inputs matched, transformed inputs differed. This verifies
the comparison machinery only. Both full replications are queued after
E208 on the original node.

### E210 · Check a fresh rotation on the projected profile

Use the E209 frozen source and the Windows counterpart of E205.
From `game/`, with two CPU math threads and CUDA disabled, run

```sh
python -B .neural/cloud-bounded-e209/overlay/.neural/bounded-ab-source/bench/neural/native_coverage.py .neural/e210-pinned --scratch-only --scratch .neural/validate-e209-bounded-a/scratch.pt --exe .neural/events-target/release/trace7-sim.exe --runtime .neural/runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe --deals current-210-fresh-dev --rotations 137 --seed 307
```

The independent TypeScript verifier accepted 432/432 directly, with
no stops, replacements or disagreements. Of 335,484 steps, 162,979
were forced passes, leaving 172,505 policy rows including 152,070
voluntary decisions. Wall time was 145.65 s on CPU with no PPO.
The entire rotation registered 613 card IDs. This measures sampled
play and cannot establish that every interaction occurred. The chance
seeds are new. Deck lists can recur, with 269 of 432 pairings outside
the first 16 training rotations. The first attempt correctly rejected
a changed source fingerprint during development of an offline reader.
Its actions, referee records and rollout and behavior hashes matched
the frozen rerun. Count one rotation only.

### E211 · Which opponents benefit from reading both registrations?

Read the six completed jobs through the first comparison per E162 seed.
Each seed has independently verified terminal archives for the base
policy, a direct mean over distinct registered designs and their paired
report. Verified both terminal base archives again by restoring them
from private object storage and comparing SHA-256 against the original
local files and controller receipts. Each retained two generations.

```sh
python -B bench/neural/structure_replicates.py .neural/cloud-decks-e162/attempt-c6b1681521f443e799998455fe55491e --controller .neural/cloud-horizon-e181/after20.log --partial --json --sensitivity
```

Both arms start at Scratch 245,760, agree on the opening rollout
and train for 4,096 games. Each row has 144 matched openings per
opponent. The transfer column combines Medium, Guarded and Past
on those same openings. No evaluation reached the cap.

| Seed and seat | Hard | Medium | Guarded | Past | Transfer | Hard control vs Hard |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 181 Corp | 70 → 65 | 98 → 97 | 99 → 107 | 89 → 102 | 286 → 306 | 89 |
| 181 Runner | 49 → 58 | 75 → 82 | 86 → 77 | 93 → 99 | 254 → 258 | 55 |
| 191 Corp | 65 → 60 | 102 → 92 | 98 → 107 | 92 → 97 | 292 → 296 | 84 |
| 191 Runner | 51 → 53 | 71 → 66 | 79 → 86 | 94 → 108 | 244 → 260 | 60 |

Compute paired differences in percentage points, clustering by
opening. For sensitivity, remove each Corp or Runner family in turn.
The table reports the range across all 24 omissions. The hourly
difference uses each arm's change since the common starting panel
divided by its own training time. It is a local rate over a short
block and should not be extrapolated.

| Seed and seat | Hard [95%] | Transfer [95%] | Transfer omit one family | Extra transfer pp/h |
| --- | ---: | ---: | ---: | ---: |
| 181 Corp | −3.47 [−12.41, 5.47] | +4.63 [−0.74, 10.00] | 3.28 to 6.06 | +55.9 [−8.7, 120.5] |
| 181 Runner | +6.25 [−3.45, 15.95] | +0.93 [−3.98, 5.83] | −0.76 to 1.77 | +12.0 [−47.1, 71.0] |
| 191 Corp | −3.47 [−12.62, 5.67] | +0.93 [−3.93, 5.78] | 0.00 to 2.27 | +10.6 [−47.6, 68.8] |
| 191 Runner | +1.39 [−8.46, 11.24] | +3.70 [−1.45, 8.86] | 1.52 to 5.56 | +44.2 [−17.8, 106.2] |

All four transfer estimates are positive. The frozen neural rival
accounts for 38 of the 44 extra wins. Medium and Guarded together
changed by +7, −2, −1 and +2 wins out of 288 in table order.
Against Hard the Corp lost five wins in each seed. This direction
survives removing any one Corp or Runner family. All eight equal-game
intervals and the four hourly intervals in the table include zero.
Keep the baseline for now and complete the copy-weighted comparison.
Reserve confirmation.

| Device, seed | Training seconds | Games/h | Voluntary choices/s |
| --- | ---: | ---: | ---: |
| 0, 181 | 304.22 → 295.03 | 48,470 → 49,980 | 1,903 → 1,952 |
| 1, 191 | 303.50 → 296.44 | 48,586 → 49,743 | 1,896 → 1,942 |

Both devices ran the base arm first. This is the Bun curriculum
with selective timing and practice games, including training process
startup but excluding evaluation. Do not infer a causal speedup or
compare the counts directly with the audited full-timing Rust target.

### E212 · Complete the registered-deck comparison

Both E162 seeds completed all six jobs per device. Verified all
12 terminal receipts against the frozen plan and local archives.
Use the E211 command with `--load` in place of `--partial`. Each of
six training runs used 4,096 games, totaling 24,576. The new
projection weights each design by copies divided by the side's
registered deck size. The base already sees both complete lists.
No development game hit the cap. Keep confirmation sealed.

| Seed and seat | Hard | Medium | Guarded | Past | Transfer | Hard control vs Hard |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 181 Corp | 70 → 66 | 98 → 100 | 99 → 96 | 89 → 97 | 286 → 293 | 89 |
| 181 Runner | 49 → 53 | 75 → 76 | 86 → 77 | 93 → 99 | 254 → 252 | 55 |
| 191 Corp | 65 → 70 | 102 → 104 | 98 → 96 | 92 → 103 | 292 → 303 | 84 |
| 191 Runner | 51 → 49 | 71 → 70 | 79 → 80 | 94 → 94 | 244 → 244 | 60 |

Rows compare base → copies on 144 matched openings, 432 games
for the three transfer opponents combined. Intervals and hourly
effects follow E211. The column excluding Past keeps the other
two opponents on each opening.

| Seed and seat | Hard pp [95%] | Transfer pp [95%] | Without Past pp [95%] | Extra transfer pp/h [95%] |
| --- | ---: | ---: | ---: | ---: |
| 181 Corp | −2.78 [−13.52, 7.97] | +1.62 [−3.54, 6.78] | −0.35 [−6.79, 6.10] | +19.2 [−42.1, 80.5] |
| 181 Runner | +2.78 [−6.67, 12.23] | −0.46 [−5.69, 4.77] | −2.78 [−9.45, 3.90] | −5.4 [−67.5, 56.7] |
| 191 Corp | +3.47 [−4.59, 11.53] | +2.55 [−2.23, 7.32] | 0.00 [−6.11, 6.11] | +30.2 [−26.2, 86.5] |
| 191 Runner | −1.39 [−9.81, 7.03] | 0.00 [−5.79, 5.79] | 0.00 [−6.96, 6.96] | +0.4 [−67.9, 68.7] |

Summing the two seeds descriptively, Copies won 136/288 Corp and
102/288 Runner against Hard. The base won 135 and 100. The matched
Hard control won 173 and 115. Copies gained 25 wins against Past
and lost nine net against Medium and Guarded together. Compared
with Designs, Copies won 11 more Corp and nine fewer Runner games
against Hard. The four paired Hard intervals comparing Copies to
Designs also span zero. Neither deck projection gives a reproducible
two-seat advantage across the field. Retain the baseline and both
registered lists. The comparison is short and shares one ancestor.

On slots 0 and 1 respectively, Copies took 302.30 and 306.91 s
(48,778 and 48,045 games/h, 1,911 and 1,874 voluntary choices/s).
All three arms together averaged 49,067 and 48,781 games/h in
the measured training processes, 1,922 and 1,903 choices/s. Across
433 simultaneous training samples the two GPUs averaged 37.4% and
34.3% busy. Mean host use was 12.52 of 30.72 cores. These summaries
do not establish compute saturation. The controller took 1,471.58 s
from first trainer dispatch to the last verified comparison backup,
about 30,061 starts/h per device including panels and transfers.
These are full-v2 curriculum starts. Preserve the separate audited
manual-timing benchmark.

### E213 · Preserve the original queue after a duplicate runtime member

E162 handed back the original worker. Before E164 launched a
learner, the incremental input builder rejected an unexpected path.
E164, E177 and E186 had each inherited `bun` as a manifest entry
and the old builder wrote it again after the final source. The two
regular members within each file had identical canonical headers
and SHA-256. Verified every expected member and compressed archive
for all nine remaining plans. The writer now emits Bun once.
Regression coverage builds both a base and a target containing
a redundant incoming runtime and recovers identical compressed
bytes. The normal incremental decoder still rejects duplicates.

The operator verified all 12 E162 receipts, the matching E164
repair scope, the budget and watcher, then reused the original
two-GPU lease with the exact full E164 archive. The SSH connection
dropped once. Reconnected through Vast, rechecked the 655,360-byte
prefix and resumed. No second rental. Use `cloud-pointers-e164/after25.log`
under `.neural/` for receipts of the resumed sequence. The earlier
log ends at setup failure and cannot establish training completion.

For upcoming inputs the operator tested reconstruction from verified
Incidence and Decks caches. First build a single-runtime archive.
For the two affected future plans only, reproduce the final copy
of the canonical first member in an isolated staging file. Compare
the entire compressed SHA to the original plan before publishing.
Use no replacement of existing paths and keep the live deployment
separate. The frozen plans, backup format and recovery points do
not change. All eight local reconstructions matched byte for byte.
All eight remote reconstructions passed the original archive hashes.
Their full archives total 1,109,079,433 bytes. Reserved 16,443,363
bytes including helpers for the first transfer. That session dropped
after Recent. The next session verified Recent again and reserved
another 16,330,004 bytes for the other seven plans. The total
reservation was 32,773,367 bytes (2.96% of full staging), counting
the failed attempt in full. Retain the complete upload fallback.
The separate full E164 recovery above is outside those eight plans.
The controller independently checked and reused all 180,609,222
bytes of Recent on its next handoff. Its ordinary staging guard
reserves the full fallback size before checking the prefix, even
on a complete hit. This additional reservation is separate from
the cache preparation figure.

### E214 · Estimate the limits of overlapping two independent learners

Use `python -B .neural/overlap214/schedule.py` from `game/` to recheck
the E160 launch, archives and phase observations. Pair two four-update
timing traces, each for 1,728 games. Alternate primary collection from
one trace with PPO from the other. Charge both startups, staging, saves,
remaining credit and drain separately. Apply the assumed saving to
the shorter phase in seven windows. Reverse the lead. These are the
same games repeated in a scheduling calculation. There was no new
training or simultaneous single-GPU measurement.

| Fraction of shorter phase hidden | Seconds for 3,456 games | Projected games/h per GPU |
| --- | ---: | ---: |
| 0% | 317.41 | 39,197 |
| 50% | 276.67–277.48 | 44,838–44,969 |
| 75% | 256.30–257.51 | 48,315–48,542 |
| 100% | 235.93–237.55 | 52,375–52,733 |

Even a schedule that hid the entire shorter trace for free would
still take at least 159.91 s if neither learner accelerated. The
100,000 target allows 124.416 s. With opposite leads on two devices,
the last scenario projects 84.59 s of concurrent primary collection.
A 12 s delay cuts that to 13.54 s but adds 12 s wall time. The
estimate omits the effect of contention on phase lengths.

The device monitor sampled 14,350 MiB during later native phases on
each 24,564 MiB GPU, despite at most 1,115 MiB in the pre-stage
allocator statistic. Test whether the first learner can release memory
after saving before admitting the second learner. Require memory
headroom, bound the number of active referees, retain independent
on-policy updates, and compare every trajectory, audit, optimizer
state and continuation against each seed's serial reference. The
current evidence does not justify doubling processes per device.

### E215 · Does longer Scratch training generalize beyond Past?

E211 and E212 motivated an exploratory reanalysis of the E188
and E193 terminal archives. Use the same controller and attempt
paths as E193. The first command admits the verified Horizon B
trial after A stopped. Require both C and D in the second command.

```sh
python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e149/attempt-401d58b4e2384e3eac33f85c30a92a43 --controller .neural/cloud-credit-e129/after14.log --partial --halves --json
python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e181/attempt-8d04571d3df540ad96b52da847519eee --controller .neural/cloud-horizon-e181/after20.log --halves --json
```

Use the 245,760, 253,952 and 262,144 checkpoints. Pair the raw
outcomes again at each boundary. Keep Medium and Guarded together
within each opening. The table shows the change in wins out of 288
for each 8,192-game half and the full 16,384 games. Last column
gives the total net wins out of 144 against Hard separately.

| Trial and seat | First half | Second half | Both | Both pp [95%] | Omit one family pp | Hard |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| B Corp | −5 | +10 | +5 | +1.74 [−4.25, 7.72] | 0.00 to 3.79 | +7 |
| B Runner | +2 | +1 | +3 | +1.04 [−5.54, 7.63] | −1.89 to 2.65 | +10 |
| C Corp | −12 | +18 | +6 | +2.08 [−4.24, 8.41] | −0.38 to 3.41 | −7 |
| C Runner | 0 | +8 | +8 | +2.78 [−4.44, 9.99] | 1.52 to 4.92 | +2 |
| D Corp | −4 | +17 | +13 | +4.51 [−2.17, 11.20] | 2.65 to 6.06 | +4 |
| D Runner | +20 | −14 | +6 | +2.08 [−4.24, 8.41] | 0.00 to 4.17 | +11 |

Every final change against these two opponents was positive, yet
every Corp run was down halfway through. D Runner gave back most
of its early gain. The longer-run signal justifies another check
of the unmodified learner before selecting architectures on short
pilots. No individual interval excludes zero. The three trials
share a parent and the two-opponent subset was selected after
seeing the deck results. Keep all original panels and the reserved
confirmation protocol unchanged.

Proposed next control after the locked comparisons, subject to
their outcomes, uses two independent 32,768-game Scratch runs
with the E193 full-v2 curriculum. Preselect the start, midpoint
and end. Measure the second 16,384 games against the midpoint
within each seed, retaining Hard, Medium, Guarded and Past
individually, the three-rival field and the two-rival subset.
Use different development openings for each seed. Keep all of
these controls separate from manual Rust timing studies.

### E216 · Exact action reads on both RTX 4090s

Reproduce E164 using the recovered queue's receipts from E213.

```sh
python -B bench/neural/index_replicates.py .neural/cloud-pointers-e164/attempt-31c8f38f9c774fe28f05623d0f77c5af --controller .neural/cloud-pointers-e164/after25.log --json
```

Both 432-game captures passed their worker audits and matched the
earlier Moves inputs and dense digests. Each GPU ran all five arms
cold, then twice warm in opposite orders. All 30 trials reproduced
the dense metrics, model, AdamW state and FP32 probe. The largest
reported difference was zero. The worker monitor recorded 184 of
229 polls with both jobs active and zero sampling errors.

The control uses catalogue padding. Links gather the source and
target. Prior gathers the previous action. Values are median seconds
for staging and both PPO passes. Ratios compare the control time to
each treatment in the same warm repeat. Values above one are faster.

| Slot | Dense | Control | Links | Prior | Both | Links ratios | Prior ratios | Both ratios |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| 0 | 26.877 | 21.852 | 20.784 | 20.934 | 21.522 | 1.098 / 1.009 | 1.110 / 0.985 | 1.037 / 0.995 |
| 1 | 27.477 | 22.620 | 22.546 | 22.928 | 22.978 | 1.005 / 1.001 | 0.990 / 0.983 | 0.983 / 0.985 |

Links saved 4.89% and 0.33% including preparation. The second
capture spent 21.186 s on optimization alone, up from 21.144 s.
Keep Links as a replication candidate. Do not combine it with Prior
or change the reference learner. Even the fastest warm median PPO
phase (19.485 s) exceeded the full 15.552 s budget for 432 games at
100,000 games/h per GPU. These timings exclude collection, verification,
credit and saving. Repeated passes over a frozen capture do not add
accepted training games or establish playing strength.

### E217 · Where the padded learner spends time

Freeze E200's original two independent Native C2 Scratch captures,
changing only the profiling harness. Use iteration 1 on the second
device. Keep collection, independent verification, staging and
checkpoint publication outside the learner clock.

```sh
python -B bench/neural/ppo_clock.py .neural/native-c2/scratch --iteration 0 --device cuda --exe .neural/progress-e116b --runtime bun --audit-workers 12 --profile-batches 12
```

Run both epochs unobserved to establish a reference, time them on a
second clone, and clock each update on a third. Reject a change in
learned state, AdamW or metrics. On the fourth clone trace twelve
optimizer steps after three warm-up steps and repeat the equality
check. The first capture starts with fresh AdamW, the second restores
moments. Compare each with its own E216 digest.

The clock uses markers on one CUDA stream without synchronizing at
each boundary. Time from gather to the first block includes board and
move projections. Memory starts at the GRU and ends at action readout.
Loss starts on return from the model. Measure both catalogue indexing
nodes in backward and remove their spans from the other backward time.
Report time between optimizer steps and the next gather separately.
Marker intervals can include host gaps. Check instrumented versus plain
wall time before interpreting small effects.

Earlier operator summaries could mix framework attribution and the
same kernels as separate entries. Keep these two views independent.
Use the union of CUDA activity within observed profiler steps for
busy time. If kernels are unavailable, keep the event clock and
report the missing timeline. Never infer compute utilization from
a sum of overlapping device operations.

The CPU check used the E136 executable, one audit worker, six games
and two profiled steps per capture. The shorter five-game second
capture had too few updates for the requested trace. Both frozen
six-game runs reproduced the working source rollouts, weights,
optimizer and metrics. Kineto reported no local GPU with CUDA
hidden. These are CPU protocol tests.

| Capture | Steps per pass | Voluntary | Updates | Board slots | Action slots | Plain s | Clocked s | State prefix |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 0 | 2,588 | 2,288 | 6 | 772,864 | 172,032 | 12.056 | 12.443 | d8f736144c8e |
| 1 | 2,169 | 1,915 | 6 | 570,704 | 137,056 | 8.874 | 8.552 | 256dbcbb60fe |

Queued the two full GPU captures after Bounded on the existing
worker. Plan `4f46dc0da6bf63cbb385275bfb2f1a448166e944a4d71e39819e4b0ff56ddbbe`.
Local reconstruction from Catalogue reused 603 of 606 members and
matched all 105,832,471 compressed bytes. These repeated updates
do not contribute games to either training lineage.

Use `index_replicates.py ATTEMPT --controller .neural/cloud-clock-e217/after26.log --json`
to read both E217 terminal logs. The verifier checks the original
capture and dense result fingerprints, both pass populations and
activity-window totals. Tested it against E216's real source and
trained state with synthetic timing records. Expect 358 and 370
updates and 42,892,032 and 44,453,728 allocated board slots.
A record with no physical trace must retain that status.

### E218 · Can we isolate the busiest card embedding cheaply?

Replay three 432-game archives on CPU using the local
`.neural/zero217/counts.py` diagnostic. Across the two passes,
design zero had the most physical reads on the board and menu
in all 358 and 372 minibatches of the two archived Native C2
Scratch rounds and all 334 Clock A batches. These archives
differ from fresh policy captures. Include repeated short tails.

Try redirecting zero in backward to the existing dummy destinations,
then sum only its ordered source gradients directly. On Clock A
this needs 20.72 MB of offsets and reads 3.98 GB of derivatives
again, compared with a 23.78 GB gathered intermediate in E206.
It still needs the ordered sum. Many zeros in the input are real
hidden cards and cannot be dropped.

Run `.neural/zero217/proof.py --games 4 --repeat 6` with one CPU
thread and CUDA hidden. Check fresh independently verified games
from both starting states, including restored moments. Both trials
matched the reference gradients before and after clipping, optimizer
updates, FP32 probes and final state. Seconds below are converted
to milliseconds and summed across eight lookups per capture, using
six repetitions in alternating orders.

| Capture | Steps per pass | Gathered zero sum | Direct zero sum | Original full backward lookup | Redirect plus direct | Extra setup |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 1,757 | 24.94 | 7.46 | 69.81 | 81.17 | 2.11 |
| 1 | 1,558 | 21.90 | 6.50 | 51.94 | 59.91 | 1.50 |

The isolated sum sped up but the full operation took longer on CPU.
Keep the padded learner. Use E217 to establish the size of the GPU
bottleneck before investing in a custom reduction.

### E219 · Does ordinary Scratch keep learning after 16,384 games?

Register two independent extensions of the E193 control, one on each
GPU. Both start at the original 245,760-game parent. Use the same
frozen source, optimizer, curriculum, league and evaluation opponent
as C and D. Only the training seed, deal namespace, duration and
panel interval change. E uses 307 and F uses 311. No selection on
previously observed deals and no change to the held-out protocol.

| Panel | Parent | Midpoint | End |
| --- | ---: | ---: | ---: |
| Total games | 245,760 | 262,144 | 278,528 |
| Completed 2,048-game blocks | 0 | 8 | 16 |

Compare end with midpoint first, pairing wins within each of 144
fresh development openings per seed and keeping both seats separate.
Report Medium and Guarded together, both individually, Past, all
three combined, and Hard separately with its matched control. Check
the same measures against the parent and show the cost of evaluation.
Require improvement beyond Past across seeds before inferring broad
progress. These are full-v2 curriculum starts with selective timing.
Keep the audited native throughput comparison separate.

```sh
python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e219 --preflight
python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e219/attempt-... --controller .neural/cloud-clock-e217/after26.log --json --halves
```

Preflight verified the original input archive and 64 distinct
1,024-game assignments. The reader handles eight training blocks
between panels and checks every checkpoint. Reanalysis reproduced
the shorter B, C and D effects in E215. The 35,439-byte incremental
bundle reconstructed the complete 180,602,598-byte input from E181.
The supervised queue waits for E217 after the original nine job
groups finish and their terminal archives are checked. Neither new
plan can acquire a second rental.

### E220 · Settle hardware uses at the end of an ability

The Rust verifier previously stopped on seven complete legal
TypeScript traces when The Back was active. The hardware receipt
now uses the shared per-turn rule from credit and breaker effects.
Carnivore pays both cards first. Award power before any nested
grip-trash recovery. Buffer Drive records the use on selection,
including its paid ability. Declining the optional recovery is
not a use. Flip Switch resumes after remove-tag triggers or
settles before ending the run. A standalone breach never consumes
the first in-run use.

All seven cases completed with identical ordered menus and compact
9 tensors on 3,048 decisions. The debug listener audit agreed at
all 3,055 states, including the combined Carnivore and Buffer Drive
case and the interrupted tag removal. Evidence is in the local
`.neural/parity217/results.json` and its seven full action tapes.

| Independent control seed | Games | Decisions | States | Disputes |
| --- | ---: | ---: | ---: | ---: |
| timing-e217-standard | 128 | 90,525 | 90,653 | 0 |
| timing-e217-varied | 128 | 85,526 | 85,654 | 0 |

Before and after reports matched byte for byte on both controls.
Run the four new regressions with the Rust library tests. No change
to any executable in a locked plan. Simultaneous unsupported charge
windows still stop for independent recovery. This check does not
establish parity for every card combination.

### E221 · Eight-decision memory and Runner transfer

Both E168 arms carried the same 192-wide GRU. Recent also attends
to the last eight decisions for this seat in this game. No opponent
state or future actions enter the memory. Check the initial rollout
using the first acknowledged archive of each job and again with
the terminal receipts. The first command exits 2 while a pair is
pending, 1 on mismatch and 0 when both pairs agree. The second
command requires completed comparisons and recomputes outcomes.

```sh
python -B bench/neural/recent_replicates.py .neural/cloud-recent-e168b/attempt-731136f9b21a4004897f85a31f52e874 --controller .neural/cloud-pointers-e164/after25.log
python -B bench/neural/structure_replicates.py .neural/cloud-recent-e168b/attempt-731136f9b21a4004897f85a31f52e874 --controller .neural/cloud-pointers-e164/after25.log --load --json --sensitivity
```

The first 1,024 games matched within each pair. Initial trajectory
digests began `309196cd62f0` for seed 197 and `8e2539938299` for
199. Both arms had identical per-seat counts, rounded advantage
RMS and ordinary-game Brier scores. This checks sampled trajectories.
Equality of every prediction was not measured.

The comparisons used 4,096 games per arm from Scratch 245,760.
Across the two seeds all four training archives and both comparison
archives verified. No evaluation game hit its cap. Each cell shows
base → Recent wins on 144 development openings. Parentheses give the
matched Hard control. The rightmost column combines the three
opponents other than Hard.

| Seed and seat | Hard | Medium | Guarded | Past | Transfer /432 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 197 Corp | 61 → 60 (86) | 96 → 99 (115) | 99 → 96 (117) | 93 → 94 (107) | 288 → 289 |
| 197 Runner | 56 → 60 (58) | 68 → 80 (90) | 83 → 98 (102) | 92 → 88 (97) | 243 → 266 |
| 199 Corp | 51 → 62 (76) | 87 → 87 (115) | 102 → 95 (120) | 89 → 92 (112) | 278 → 274 |
| 199 Runner | 49 → 55 (68) | 67 → 73 (86) | 81 → 89 (103) | 102 → 96 (95) | 250 → 258 |

Use paired outcomes within each seed. Differences in percentage
points and 95% intervals are clustered by opening. No adjustment
for the many development experiments. Per-hour gains condition on
the observed training times and start at the common parent.

| Seed and seat | Hard | Transfer | Medium and Guarded | Medium and Guarded extra pp/h |
| --- | ---: | ---: | ---: | ---: |
| 197 Corp | −0.69 [−9.44, 8.05] | +0.23 [−4.78, 5.24] | 0.00 [−5.79, 5.79] | −0.5 [−69.7, 68.7] |
| 197 Runner | +2.78 [−6.87, 12.42] | +5.32 [0.19, 10.46] | +9.38 [3.50, 15.25] | +111.5 [41.4, 181.7] |
| 199 Corp | +7.64 [−2.03, 17.31] | −0.93 [−6.54, 4.69] | −2.43 [−9.14, 4.28] | −30.1 [−113.2, 53.0] |
| 199 Runner | +4.17 [−4.87, 13.20] | +1.85 [−3.49, 7.19] | +4.86 [−1.27, 10.99] | +60.1 [−15.7, 136.0] |

Against Medium and Guarded, Runner won 315 games at initialization,
299 after baseline training and 340 with Recent out of 576. The
41-win gap includes both avoiding an early decline and gaining 25
over the parent. Corp went 381 → 384 or 377. Across seeds Runner
improved with ten of twelve Runner families, tied one and lost one.
It gained against ten opposing families and tied two. To reproduce
the family totals from each `without_past` row subtract 264 times
the omitted-family difference from 288 times the complete difference
and divide by 100. These totals are descriptive. Removing any one
family kept both Runner effects positive.

Recent Runner lost ten against Past while gaining ten against Hard.
The two new models combined won 122/288 as Corp and 115/288 as Runner
against Hard. The matched Hard controls won 162 and 126 respectively.
Both Hard intervals include zero in each seed. Keep confirmation sealed.

All four runs totaled 16,384 full-v2 curriculum starts and 2,233,818
voluntary choices. Base took 298.00 and 291.31 training seconds.
Recent took 304.90 and 290.63, 1.06% more in aggregate. Both lanes
ran base first, so small timing differences can include order effects.
The 282 simultaneous training polls averaged 33.4% and 37.3% GPU
activity. Keep the separate full-timing audited performance target.

### E222 · Independent replication of Recent

Repeat E168 with training seeds 313 and 317 under separate deal
namespaces recent-c and recent-d. Keep the 245,760-game starting
weights, both open registrations, training opponents, learning rate,
4,096-game budgets, eight-decision memory, 16-step training length
and all panels unchanged. Check the first trajectories before
interpreting wins. Each seed uses a fresh set of 144 openings and
its own control cache. No confirmation data enter this experiment.

The primary replication question is whether Runner again improves
against Medium and Guarded combined. Retain both individually, the
three-opponent aggregate, Past and Hard separately. Report the full
Corp comparison and include elapsed costs even if the Runner result
replicates. A cost to Corp or a persistent regression against Past
would motivate testing a seat-specific readout or longer matched
training before adoption. Do not tune on the original grid.

```sh
python -B bench/neural/structure_replicates.py .neural/cloud-recent-e222 --preflight
python -B bench/neural/recent_replicates.py .neural/cloud-recent-e222/attempt-... --controller .neural/cloud-recent-e222/after27.log
python -B bench/neural/structure_replicates.py .neural/cloud-recent-e222/attempt-... --controller .neural/cloud-recent-e222/after27.log --load --json --sensitivity
```

The two preflights agree on the model configurations, reference,
parent, evaluation rival and source hash. The sixteen assignments
across all four seeds are distinct and shared within each seed.
The complete 180,609,222-byte frozen input archive is identical to
E168. New plan `81da9a9d29e8f91aaedbbba14ad4a553eeafefb741ea8544ec984fc218a3a3c1`.
Wait for the original lease to complete E219. Verify the previous
receipts and clean handoff before launching either replication.

### E223 · Carry Recent through audited compact self-play

Can the E221 memory intervention start from the same compact policy
as a native control? Test its initialization and recovery separately
from the E222 playing-strength replication. The active cloud jobs
still use their frozen sources.

Use `native.py` with the same already converted compact Scratch parent,
`--checkpoint`, `--resumable`, audit workers and two PPO passes in both
arms. Add only `--recent-seed 319` to the treatment. This is a seed for
the new 14,592 parameters, independent of the training seed. Each arm
starts with fresh AdamW as in other native transfers. The additional
output projection starts at zero. This path rejects direct conversion
from the full learner, Imitation parents and an existing relation head.
To restart, replace the initial checkpoint with `--resume` and its
trusted `--resume-sha256`, retaining the seed and total schedule.
The restored optimizer includes the trained residual.

E208's compact 9 Pass fixture paired two rounds of two games from
the same 245,760-game parent. Use seed 277, packed rollout, resident
PPO, catalogue padding, 16-step sequences, batch 1,024, 3e−6, three
streaming Bun referees and overlapped credit. Save every audited
boundary. Each arm played 2,997 steps with 1,332 voluntary decisions,
no repair and no dispute. Round zero matched all 698 voluntary choices,
all ordered actions and both independent transcripts. Verify with
`native_trial.check_prefix(recent, control, 1, identical_updates=False, standard_credit=True)`.
The comparison digest binds the selected log probabilities, values,
192 GRU features, returns and advantages. Only the extra 256 features
of observed history are omitted there. The actual PPO digest still
includes them, so the full input digests differ as expected.

The residual output norm reached 0.000466 and then 0.000759. Starting
from the first checkpoint reproduced the second round, including
all model tensors, AdamW, generator state and metadata, exactly.
The shared PPO inputs already differed after the first update even
though the policies sampled the same second-round actions. CPU protocol check only.
The 2,624,899-parameter model also completed a manual timing panel
in both seats against all four opponents. No strength conclusion
from four openings. Test CUDA graphs, PPO throughput and matched
multi-seed transfer before selecting an architecture.

### E224 · Overlap independent development opponents

The first two E173c panels take roughly nine minutes per GPU before
the first update. For seconds 30 through 530 of the two-worker load
trace, mean device activity was 6.1% and 6.0%, using 11.2 CPU cores
across both workers. There is room to test concurrent evaluation
without relaxing the TypeScript rules, controls or batching.

Add `--overlap-past` to a deterministic `panel.py` development run.
A spawned process runs the frozen neural rival in parallel with
Guarded then Medium. Both must finish before Hard starts. Each
opponent retains the original seed, slots, worker count, inference
precision and cache identity. Each process owns its simulator pool. Both CUDA
contexts point to the same assigned GPU. Record the launch flag with timing data.
The evaluation plan still describes the same games. Keep the serial
default, especially for confirmation, ensembles, planning or when
the extra simulator workers or GPU allocations would cause contention.

CPU smoke checks used one opening on the E173 compact 6 Pass and full
v2 fixtures. All four sets of results and reports were byte-identical.
The compact independent cold runs generated identical cache files.
Warm runs reused all seven controls. A second check used the E223
compact 9 Pass model, three workers, 32 slots and four E208 openings.
It matched the entire plan, report and all four JSONL files across
serial and concurrent runs. Each warm run reused all 28 controls and
replayed all 32 candidate games. Warm plan-to-report wall time was
23.88 s serial and 20.79 s concurrent in one pair with other CPU
work in flight. Do not extrapolate from these timings. Measure both
directions on the same warm cache under simultaneous GPU load,
verifying parity and peak memory, before changing any scheduled run.

### E225 · Verify live learning-rate trials from completed backups

Read Rate B and C before either trial reaches the final panel.

```sh
python -B bench/neural/rate_progress.py .neural/cloud-rate-e173c/attempt-... --controller .neural/cloud-pointers-e164/after25.log
```

Use only the latest matching backup receipt per seed. Pin the
launch, files and worker settings, check each contiguous saved
iteration against its actual schedule, action counts, replay and
audit receipts, PPO samples, timings and recovery state. Require
the same initial trajectory within each learning-rate pair as soon
as both arms appear. The two seeds share weights and registrations,
with independent actions and deals. A new archive visible before
its receipt fails closed. Recheck after upload. No unpickling or
second simulation here. This depends on the worker's original
independent TypeScript verification. Use `heads_replicates.py`
for final endpoint and paired playing-strength results.

First two committed rounds per concurrent RTX 4090, control rate
3e−6, 432 games per round, both PPO passes, 384 slots and 12
referees per GPU. Each row includes worker startup, rollout and
verification, credit, staging, updates and saves. Panels, backup
transfers and downtime are separate. Round two ends the measured
prefix. No repairs or disputes in these 1,728 games.

| GPU | Steps | Wall s | Rollout s | PPO s | Accepted games/h | Voluntary choices/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| B | 663,745 | 71.34 | 21.65 | 39.19 | 43,602 | 4,071 |
| C | 676,407 | 71.74 | 23.11 | 39.21 | 43,355 | 4,193 |

These are early training rates. A budget of 31.104 seconds for
864 games would meet 100,000 games/hour. PPO alone takes over
39 seconds. Even making rollout free would miss the target.
The next systems experiments must address learning and rollout
together. Keep both passes and every referee check.

### E226 · Suspend tag removal across both players' reactions

Removing a tag during a run can interrupt the paid ability for
several listeners on both sides. The Runner may first order hardware
and resource reactions. The Corp can then install from HQ, including
ICE on the attacked server. That install can itself require a
replacement choice and a Runner reaction. A suspended removal used
to hide the nested Runner menu even outside a run.

Keep the original run phase with the removal frame through the
reaction window. Only the listener actively asking a question owns
the prompt. Use that same predicate for the legal menu, resolution,
focus and current references. Consume an accepted Amanuensis hardware
use before a possible draw interruption and the next listener.
Finish the initiating ability through its existing continuation
once both players are done. Unrelated nesting still stops for the
referee. There is no change to the production rules engine.

Checked 59 legal branches from `timing-e223-synapse`, indices 5395,
2586 and 2066. Varied Flip Switch and No Free Lunch, listener order,
root and ICE installs, replacement and declines, draw interruptions
and Lago Paranoá Shelter from initiation to success and outside a
run. The old executable stopped on 56 and disagreed on three
off-run menus. All now finished with 28,468 matching ordered menus
and compact tensors plus 28,527 state comparisons. These branches
share openings and cannot estimate a population error rate.
Another 32 games each from `timing-e223-standard` and
`timing-e223-varied` finished with 46,164 matching menus and
tensors. Run the Rust tests with `--features listener-audit` for
the private checks. No active experiment changed binaries.

### E227 · Replay the first two Rate C recoveries

The second verified backup holds 10 × 432 games from each E173c
control. B accepted 4,320 in 354.38 s (43,885/h, 4,254 voluntary
choices/s). C accepted 4,320 in 360.58 s (43,130/h, 4,208 choices/s).
These worker times include verification, recovery, both PPO passes
and saving. They exclude evaluation and external transfers. Learning
used 200.55 and 200.99 seconds respectively. B had no recoveries.
C replaced two games in iteration 8 and verified both before PPO.
Keep the original weights, action arrays and timings unchanged.

* In `rate-c/8/0/252` The Nihilist trashed the top of R&D. That
  action reached Runner trash listeners but missed a separate flag
  for the next Corp turn. The first different menu at 669 omitted
  Oppo Research. At 673 the referee could no longer consume the
  choices. Set the turn flag in the common Runner trash window,
  including effects outside a run. Check both outcomes of the
  ability through the next Corp operation menu, including Active
  Policing and Bring Them Home.
* In `rate-c/8/0/419` Nanisivik Grid revealed Brân 1.0 in Archives.
  The first arrow fired at step 819. An inward install needs an
  installed source. The shared printed instruction now distinguishes
  that situation from both an Archives reveal and Zato's sacrificed
  source. Finish the firing reactions even without an install.
  The compact 9 prompt points to the exact revealed Archives copy,
  including among duplicates. The installed instruction retains its
  original candidates. Borrowed installed instructions still stop
  when a safe source position cannot be represented.

For deal 252 the accepted 1,750-step replacement matched end to end.
A separate continuation using the first 673 original steps finished
at 930. Another diagnostic kept the intended advance actions by
moving offsets 244 and 245 from index 11 to 12 on a disposable
copy. That game matched all 1,719 steps. It cannot substitute for
the accepted tape. For 419 the original 820-step prefix now clears
the interruption. The 1,133-step replacement and four deterministic
continuations of the prefix under each of compact 6 and 9 all
matched. The eight diagnostic continuations checked 10,186 menus
and tensors and 10,194 listener states. All of these continuations share the same two original deals.

The local TypeScript referee independently reran all 432 accepted
games from round 8 of C, including both replacements. Then
`native_replay.replay` on the release build checked each of the 20
original round manifests with its accepted choices and TS receipts,
including forced-pass bypass. All 8,640 completed. The ordered
observation and action digests, transcript, steps, passes and winners
matched over 6,744,152 steps and 3,444,456 policy rows. Zero unsupported
games or mismatches in that replay. Elapsed local time was 44.23 s
without neural inference or training. Use that time only for fixed-action replay. The active cloud trials retain their
original simulator binary and independent verification.

### E228 · Coordinate operator storage during two simultaneous backups

The Rate C operator reported an OSError after receiving its
176,613,992-byte delta. B retried the same stage and later published
its complete control arm. The Windows volume had only 646 MB free
when inspected. Temporary space for two expanded archives and their
compressed replacements exceeded that. The live monitor logged only the exception class. After B finished,
the operator traceback confirmed `OSError: [Errno 28] No space left on
device` while closing the temporary archive in `snapshot_delta.restore`.
Both GPU jobs continued on their original worker.

Freed space from generated debug builds and older incremental Rust
compiler caches. Kept checkpoints, transcripts, pinned input bundles
and the running dual-worker lease. The existing controllers had loaded
their modules before this change. A separate standby follows only
the original interrupted jobs after the old owners exit. Use the
actual log for each attempt. The initial launch was under Pointers
`after25.log`. The recovery controller is Rate `after28.log`.

Future operators [account for local space](CLOUD.md#sending-only-new-weights)
between download and reconstruction. The estimator covers the raw
tar, a conservative compressed bound and space for small supervisor
records. Keep retries local through a space error. The publication
gate and all archive fingerprints are unchanged.

Used the verified 299,423,643-byte Rate C backup as both the source
and its own checkpoint cache to exercise the exact restore path
offline. Its transfer was 3,558,923 bytes and it expanded to
342,087,680 bytes. Simulated 1,093,371,904 bytes available for two
concurrent requests without filling the physical drive. Only one
rebuild ran at once. Both returned the original compressed digest
and all ten markers in 26.98 s combined. The cache in this test
already contained every weight. Do not use this as an estimate of
savings on an advancing run.

The third B receipt also completed the 6,912-game baseline. It
took 580.73 s including startup, checks, two PPO passes and saving.
That is 42,848 accepted games/h and 4,243 voluntary choices/s.
Replayed the six additional rounds with the E227 release binary.
All 2,592 matched, bringing the distinct control transcripts
checked to 11,232 games, 8,825,868 steps and 4,541,311 policy rows.
This combines all sixteen B rounds with the first ten from C.

### E229 · Recover local working space and detect slow checkpoint transfers

The operator needed both enough scratch space to rebuild snapshots and
a way to handle an SSH route that stayed connected at a very low rate.
After the initial emergency cleanup, free space on the project volume
was 31.0 GB. [Pruning](CLOUD.md#sending-only-new-weights) 75 isolated
Cargo debug profiles removed 123.88 GB of logical cache files in two
passes. Kept top-level simulator executables, all release builds,
checkpoint archives and the locked queues. A second preview had no
remaining candidates at the 30-minute threshold.

On the Windows operator, used NTFS compression in place on 391
historical JSONL files, starting with a single 573 MB trial. Checked
the uncompressed SHA-256 before and after for each file. Kept original
paths and bytes. The volume ended at 207.25 GB free. These are volume
readings during concurrent work, not per-file block reservations.

During the last Rate C transfer the first relay session delivered
25,165,824 of 638,944,422 bytes in about nine minutes. The operator
verified that prefix before resuming. A fresh direct read matched
the first MiB but took 6.81 seconds. A parallel diagnostic returned
short segments and was discarded. An initial fast SSH handshake alone
does not establish file throughput. New controllers can opt in with
`TRACE7_SNAPSHOT_FAILOVER=1`. Tests cover the progress window, short
tails, reservations, single-switch limit, fresh host pin and reconnect
scope. The in-flight controller still uses its original retry logic.

The same worker held a copy of the input bundle and unpacked Bun
binary for each past lane. Compared the 94 terminal local archives
of 15 completed dual plans to the published digests, checked the
local bundles against the plan and hashed Bun inside each bundle.
For each corresponding worker directory, checked the jobs manifest,
every job's successful exit, absence of a live marker and the two
regular files' SHA-256 hashes. Only after all checks passed, removed
the 60 duplicate files from those exact directories. Verified their
absence and measured free space rising from 16,567,930,880 to
24,053,174,272 bytes. The shared input cache, all results, checkpoints,
the interrupted Rate transfer and the pending queue's bases remained
in place. No local training bundles or R2 backups were removed.

### E230 · Two more Scratch learning-rate comparisons

Keep 3e−6 as the reference. Test 1e−5 on longer independent runs.
The higher rate gained Runner wins against **each** transfer opponent
in both replications. The evidence for Corp is mixed across opponents.
Neither seat is close to the 70% Hard target here.

For each seed, start both rates from the same compact 6-pass transfer
of teacher-free Scratch 245,760. Train 16 rounds of 432 games with two
PPO passes. Use fresh 12 by 12 development grids, the same four panels
within each grid and one locked control per deal and matchup. Full is the
parent before transfer. Direct is the transfer before training. No
confirmation games were used. The paired intervals below cluster all
opponents on a deal within a seed. Do not infer a population interval
from two seeds.

| Seed and comparison | Full | Direct | Control | Higher | Hard control | Higher − control in points [95%] |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| B Corp transfer /432 | 264 | 234 | 285 | 289 | 349 | +0.93 [−4.83, +6.68] |
| C Corp transfer /432 | 268 | 229 | 278 | 288 | 361 | +2.31 [−3.29, +7.92] |
| B Runner transfer /432 | 233 | 189 | 217 | 240 | 293 | +5.32 [−0.20, +10.85] |
| C Runner transfer /432 | 239 | 167 | 218 | 238 | 275 | +4.63 [−0.55, +9.81] |
| B Corp vs Hard /144 | 48 | 47 | 49 | 63 | 92 | +9.72 [about 0, +19.44] |
| C Corp vs Hard /144 | 50 | 45 | 54 | 56 | 85 | +1.39 [−7.46, +10.24] |
| B Runner vs Hard /144 | 40 | 28 | 37 | 45 | 52 | +5.56 [−4.06, +15.17] |
| C Runner vs Hard /144 | 38 | 31 | 40 | 40 | 59 | 0.00 [−8.20, +8.20] |

Pooling counts descriptively, higher versus control added 16 Corp wins
against Medium, lost four against Guarded and added two against Past.
Runner added 17, 12 and 14 respectively. Each opponent had 288 games
per seat per arm. Against Hard, higher won 119/288 Corp and 85/288 Runner.
E116 had a different Hard result. Avoid choosing by the best seed.

Both full archives and receipts passed `heads_replicates.py`. For C,
the worker's 25-file score export and final weights arrived first.
After verifying all 77 wire ranges and the raw tar digest, rebuilt
the full archive, checked all 32 markers and every checkpoint, and
published step three with complete R2 readback. Reran both seeds
against the combined launch and recovery receipts in the E232
`closure/rate-recovery.log`. Matched parents, raw outcomes, controls,
all 60 paired contrasts and training logs. The full audit confirmed
the early estimates, with no caps in either seed.

| Trial | Games | Training s | Games/h | Voluntary decisions/s | Replayed |
| --- | ---: | ---: | ---: | ---: | ---: |
| B | 13,824 | 1,139.57 | 43,671 | 4,319 | 0 |
| C | 13,824 | 1,169.41 | 42,557 | 4,240 | 4 |

These are per-GPU sums of the two training intervals including verification,
recovery, updates and saves. Evaluation and transfers add wall time.
The comparison does not establish a throughput benefit from a higher rate.
PPO used 659 s in B and 667 s in C. Startup and staging varied with arm
order.

### E231 · Share the board cast across two PPO projections

`shared_cast.py` tests whether both board reads can reuse one BF16
allocation. It keeps two autograd edges and widens each derivative
before summing. Only the isolated update probe installs the hooks.
Run `python -B bench/neural/shared_cast.py --cast-only` for the
microbenchmark. For a replay, use an audited compact-pass run and
the same simulator and Bun arguments as `pack_bench.py`.

On one CPU thread with CUDA hidden, replayed iteration zero of
`native-c2/scratch` with the E116b simulator, one game and one audit
worker. TypeScript verified 441 decisions, 393 voluntary, plus 458
omitted forced passes. Width 192, batch cap 1,024, two PPO passes
and CPU BF16 autocast. Both cast pairs covered 26,370,048 elements.
Metrics, model and AdamW state and a full precision probe matched.
Combined SHA-256 was
`2495e073f8a1d3ab81303ad9bc046f0d5f731d6746a4e50aed9bf27c0bb0aa4d`.

Cold replay took 73.605 s versus 73.626 s. The isolated
1,024 × 144 × 192 cast avoided 54 MiB of duplicate storage per pair.
Four alternating warm trials measured 48.42 versus 32.78 ms median
with equal gradients. This did not improve full CPU learner time.
Keep the change isolated until a CUDA replay measures the effect on
production shapes and two-pass training throughput.

### E232 · Move training off the slow checkpoint route

The old dual 4090 host showed slow transfers over three paths.
One 41.94 MB PUT took about 22 minutes. Four concurrent ranges moved
33.55 MB in 396 s. A separate Vast copy to the replacement delivered
21.50 MB in 1,252 s before cancellation. This implicates the path out
of that host. These measurements cannot distinguish physical machine
trouble from routing or upstream congestion.

Kept the old contract for recovery under the temporary project cap.
The handoff reservation was $36.38 including rolling history, both
authorized terms and storage and traffic allowances. The replacement
costs $0.76/h including disk. A steady day with one rental reserves
$21.74 including $2.50 for traffic and $1 for R2. Keep the ordinary
$30 limit outside this handoff. The replacement has two 4090s,
30.72 CPU equivalents under the container quota, and 64.6 GB of RAM.
An isolated signed multipart PUT of 16.79 MB took 4.50 s through HEAD,
4.95 s including full readback. Verified its digest and removed the probe.

The replacement started E209 on separate GPUs while E208 completed
on the old machine. Asynchronous transfer uses the same operator and
R2 account on both hosts. Back up immutable generations independently
of scheduling, verify full readbacks and keep the consumer checks in
[CLOUD.md](CLOUD.md#temporary-dual-worker-handoff). Both E209 jobs
reached 14 verified rounds. First-generation snapshots of 39.64 and
39.75 MB took 18.5 and 17.3 s from seal through logged receipt.
The next pair of 414.90 MB each took 83.9 s together, measured from
the earlier freeze to the later receipt. During training the next
Horizon plan staged 67.44 MB of a 180.60 MB input archive.

| E209 prefix | Games | Training s | Games/h | Voluntary choices/s | Replayed | Disputed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A control | 6,048 | 476.94 | 45,651 | 4,546 | 5 | 1 |
| B bounded | 6,048 | 474.76 | 45,861 | 4,611 | 2 | 0 |

Used the second verified snapshots. Checked the ordered workloads,
registration hash, worker and optimizer settings, ready file digests,
action tapes, audit records and both PPO passes for every accepted
round. The training clock covers startup, rollout with independent
verification and recovery, credit, staging, PPO and saves. It excludes
development panels and the subsequent asynchronous transfer. The two
prefixes have different seeds and treatments. Do not use their speed
difference to select an algorithm or infer a host training speedup.

PPO took 252.90 and 255.80 s. Even zero rollout cost leaves PPO alone
above the 217.73 s budget for 6,048 games at 100k/h. Keep both passes
and benchmark the learner itself alongside simulator changes.

The old contract closed after 75.2 minutes of overlap. The operator
verified all four complete archives locally and through fresh R2 GETs,
then checked idle GPUs, provider absence and the replacement. A second
inventory confirmed just one project machine. Receipt histories retained
three generations for each Rate and Bounded job and both generations
for each Links job. Deleted 2.16 GB of verified redundant local transfer
files. Retained the full archives and their evidence.

Reallocated $1.33 of the $2.87 unused handoff reservation to the
replacement. That covered a projected gap while older project
contracts' traffic allowances aged out of the rolling window. The
combined reservation decreased from $36.38 to $34.84, with ordinary
renewal projected at $28.92. No further rental. Figures include
conservative traffic allowances. The scoped project key lacked access
to itemized Vast charges.

### E233 · Do current card links improve transfer?

Verified both complete E208 step-two archives with
`link_replicates.py ATTEMPT --controller ATTEMPT/campaign.log`.
The earlier `links_progress.py` checks used compact rescues with only
the declared hashes for 30 intermediate checkpoints in each job.
The full archives supplied all omitted bodies. All 20 paired rows,
control hashes, endpoint hashes, capped counts and training reports
matched exactly. The compact reader remains useful while a transfer
is in progress.

Both seeds trained 6,912 games per arm from Scratch 245,760. The v9
projection exposes current visible action and prompt information in
addition to v8 access history. Each cell below compares v9 against
v8 on the same deals. Transfer combines Medium, Guarded and frozen
Past with equal weight. Intervals pair deals within each seed and
exclude training-seed variation. No capped games.

| Seed | Seat | Panel | v8 wins | v9 wins | Endpoint change in pp [95%] | Change in gain since transfer in pp |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 277 | Corp | Hard | 56/144 | 52/144 | -2.78 [-12.23, 6.67] | -4.17 |
| 281 | Corp | Hard | 54/144 | 55/144 | +0.69 [-8.87, 10.25] | -1.39 |
| 277 | Runner | Hard | 42/144 | 39/144 | -2.08 [-10.61, 6.44] | -5.56 |
| 281 | Runner | Hard | 43/144 | 47/144 | +2.78 [-5.17, 10.73] | +2.78 |
| 277 | Corp | Transfer | 284/432 | 277/432 | -1.62 [-7.06, 3.82] | -0.46 |
| 281 | Corp | Transfer | 272/432 | 292/432 | +4.63 [-0.55, 9.81] | -0.46 |
| 277 | Runner | Transfer | 226/432 | 247/432 | +4.86 [-0.04, 9.76] | +0.23 |
| 281 | Runner | Transfer | 258/432 | 242/432 | -3.70 [-8.70, 1.29] | -6.71 |

All four endpoint comparisons reverse sign between seeds. Equal-seed
changes against Medium, Guarded and Past were +1.04, -2.43, +5.90 pp
as Corp and +0.35, +1.39, 0.00 pp as Runner. The Corp increase against
Past came with weaker gains against Guarded in both seeds. Most of
the Runner lead in seed 277 was already present before updates.
These runs give no reproducible reason to prefer v9 on playing strength.
Preserve the locked recipes for follow-on trials. Confirmation stays sealed.

### E234 · Where could PPO reuse exact CUDA graph shapes?

Run `python -B bench/neural/ppo_shapes.py .neural/native-c2/scratch --exe .neural/progress-e116b/release/trace7-sim.exe --exact-stages --capacities 1 4 8 16` on Windows.
Also replayed E208 Links A access with the E205 Windows simulator.
For that run use an isolated directory containing `access.log`,
`access/args.json` and the sixteen numbered workload, choices and
audit JSON files from the verified E233 rescue. Use `access` as the
lane. No model objects are loaded. Both sets reproduced the recorded
actions, outcomes, observation digests, shuffle and live and allocated
slot totals for every epoch. No unsupported games were skipped.

Fit the most common full-batch shapes on the first round of each run
only. Leave short batches eager. Hold eight shapes per module with
no extra padding. The whole model depends on both board and menu
width. Each dense cross-attention sees their concatenated length.
The middle self-attention block and GRU with context have separate
parameters but each needs just one shape for full batches. The ordinary
readout attends over a fixed latent bank and varies with menu width.
The last column weights readout coverage by allocated action slots.

| Scratch workload | Remaining batches | Whole | Cross | Fixed | Readout | Readout slots |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Native C2, seven rounds | 2,648 | 10.6% | 13.0% | 99.5% | 91.2% | 77.3% |
| Links A access, fifteen rounds | 5,546 | 11.1% | 13.8% | 99.5% | 88.7% | 77.1% |

These are independent shape coverage estimates. Graphs for multiple
modules require separate captures and buffers. Coverage alone says
nothing about time saved or gradient parity. Check the E217 timeline
for launch gaps at these boundaries. If substantial, try the fixed
modules first, then the eight common readout widths. Time graph setup,
copies, misses and replay across multiple updates. Compare all model,
optimizer and metric digests before changing the training path.

### E235 · Bounded advantages across both training orders

E209 finished both 13,824-game jobs on the replacement. Ran
`bounded_replicates.py ATTEMPT --controller ATTEMPT/campaign.log`
using the attempt for the frozen Bounded plan in the E232 operator
manifest. Both verified step-five archives pass. Initial raw credit,
rollout and action digests match within each seed. Training order was
reversed. No capped development games. Both PPO passes, all 64
ready records and the independent audits were checked.

Keep ordinary PPO. With the bounded advantage transformation, Corp
transfer declined in both runs. The largest consistent change was
against Medium. Runner wins against Past also declined in both runs.
Effects on Hard changed sign between seeds in each seat. There is
little evidence here that clipping the largest voluntary advantages
then restoring absolute mass improves playing strength.

| Seed | Seat | Hard wins, control → bounded | Change in pp [paired 95%] | Transfer wins, control → bounded | Change in pp [paired 95%] |
| --- | --- | ---: | ---: | ---: | ---: |
| 283 | Corp | 48 → 53 | +3.47 [-6.45, 13.40] | 286 → 285 | -0.23 [-5.56, 5.10] |
| 293 | Corp | 55 → 49 | -4.17 [-12.10, 3.77] | 299 → 278 | -4.86 [-9.50, -0.22] |
| 283 | Runner | 54 → 47 | -4.86 [-12.67, 2.94] | 227 → 235 | +1.85 [-3.45, 7.15] |
| 293 | Runner | 40 → 43 | +2.08 [-6.66, 10.82] | 245 → 234 | -2.55 [-7.32, 2.23] |

Each seat and seed used 144 games against Hard plus 144 each against
Medium, Guarded and frozen Past. The last three comprise 432 transfer
games. Equal-seed changes for those three were -7.29, -1.04 and +0.69
pp for Corp, +2.43, +1.39 and -4.86 pp for Runner. The intervals above
condition on the training seed. Keep confirmation closed.

| Job | Training s | Games/h | Voluntary choices/s | Recovered | Disputed | Start to final seal s | Games/h to seal |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 1,084.00 | 45,910 | 4,544 | 14 | 6 | 1,813.21 | 27,447 |
| B | 1,092.03 | 45,572 | 4,604 | 8 | 2 | 1,824.41 | 27,278 |

Training uses both arms' full worker intervals. The wider clock starts at
the operator's launch acknowledgement, includes development panels,
polling and packing, and ends at the terminal freeze. Both GPUs ran in
parallel. The sampler observed both activity markers for 886 of 918
samples with no errors. Activity markers alone cannot measure GPU load.
Horizon E and F started 5.4 and 6.9 s after their respective Bounded
freezes. Both starts preceded the terminal R2 receipts by more than
five minutes. A 32-round recovery point and the terminal archive had
nearly identical sizes in each job. Further transfer work should
explore reusing verified ranges while retaining the last recovery
point throughout evaluation.

### E236 · Can Scratch learn beyond the initial compact transfer?

Register Rate D and E before training. In E230 the higher rate
gained 15 and 14 Runner wins over control across Medium and Guarded
(148 vs 133 and 144 vs 130 out of 288). Adding Past, the same policies
were only seven wins above and one win below the original full parent
out of 432. The gap between two training rates can reflect how quickly
each recovers from the initial conversion.

Reuse the E173c package byte for byte. Start each arm with the same
teacher-free 245,760-game Scratch policy converted to compact 6.
Compare 3e−6 with 1e−5 over **32 updates of 432 games per arm**.
Keep both PPO passes and the independent TS checks before learning.
D uses training seed 337 and E uses 347. The two schedules passed
the frozen trainer's CPU validation. All 32 rotations match across
seeds, cover 613 prints per round and have distinct chance names.
The first 16 rotations match Rate B. No new Imitation training.
The frozen Imitation rival participates only in evaluation.

Score both arms after 6,912 and 13,824 games on the same fresh
144-opening grid within each seed. Use different grids across seeds.
Run the extra halfway panels from committed weights after both endpoints
to keep training order and timing intact. The four opponent groups share
isolated control references within each grid. Read back the cached
controls, match the initial training trajectories and check every ready
record before interpreting any learning curves.

Primary measures are Runner wins over Medium and Guarded together
at the endpoint versus control and versus the original full parent,
separately for each seed. Also report each opponent, all three transfer
rivals, Hard separately, both seats, change from halfway, family
sensitivity and gain per training hour. Look for improvement against
both references across both seeds without a consistent cost to Corp.
Use paired intervals by opening. Keep confirmation sealed.

From `game/` with the archived B/C inputs available locally, create
the new plan once. Omit `--prepare` to verify it without writing.
Neither command contacts Vast.

```sh
python -B bench/neural/rate_extension.py --prepare
python -B bench/neural/rate_extension.py
python -B bench/neural/heads_replicates.py ATTEMPT --controller ATTEMPT/campaign.log --json
```

The longer reader admits the 13,279,065-byte workload only under the
extended limits, binds both workload hashes and retains the older
bounds for historical trials. Rechecked both E230 archives against
their original verified digests, including all four cached controls
per seed. The earlier and pending experiment signatures are unchanged.

### E237 · Check exact-shape PPO replay one module at a time

E234 suggests the middle latent block and the action readout can
reuse shapes across many updates. Test their forward and backward
passes separately and together, keeping AdamW, the surrounding
network, the original two passes and all padding intact. A menu
outside the selected widths or a short batch takes the ordinary
path. Every timed trial starts from a clone. Check every epoch's
metrics, model parameters, optimizer state and a separate FP32
policy probe against the padded reference.

Use `partial_graph.py` only on a disposable capture. First measure
the E217 timeline on the cloud worker. If CPU launch gaps are
material, run the following on a compatible deployment, then
repeat on iteration 1 with `--widths` set to the widths chosen on
iteration 0. Report setup, warm replay, peak allocation and misses.
The four-round estimate assumes one setup and four repeats with
unchanged shapes. It does not include collection or staging.

```sh
python -B bench/neural/partial_graph.py .neural/native-c2/scratch --iteration 0 --device cuda --exe .neural/progress-e116b --runtime bun --audit-workers 12 --slots 8 --repeat 2 --arms middle readout both
```

CPU routing passed on two audited four-game captures (1,589 and
1,394 voluntary choices), including a restored optimizer. The first
also passed with a single fixed width of 32, two short batches and
one unselected menu width. CPU uses eager modules throughout.
Actual BF16 CUDA capture, replay equivalence and speed are untested.
The live trainer is unchanged.

### E238 · The second 16,384 games help Corp more consistently

Both E219 extensions completed. Ran `horizon_replicates.py` with
`--halves --json` on attempt `f8e4e7263b2c4bf4aa19de9ae70052e7`
and its `campaign.log`. All six development panels passed on the
final verified archives. No capped games. No confirmation deals.
Each cell below gives wins at 245,760 → 262,144 → 278,528 games.
Each individual opponent had 144 openings per seed and seat.

| Seed and seat | Medium | Guarded | Past | Transfer /432 | Hard | Hard control against Hard |
| --- | --- | --- | --- | --- | --- | ---: |
| 307 Corp | 91 → 97 → 108 | 102 → 103 → 104 | 107 → 103 → 105 | 300 → 303 → 317 | 60 → 64 → 69 | 88 |
| 311 Corp | 91 → 89 → 102 | 95 → 94 → 102 | 88 → 87 → 93 | 274 → 270 → 297 | 63 → 62 → 62 | 85 |
| 307 Runner | 73 → 68 → 71 | 83 → 83 → 90 | 99 → 97 → 100 | 255 → 248 → 261 | 51 → 45 → 44 | 56 |
| 311 Runner | 73 → 78 → 79 | 76 → 86 → 78 | 96 → 94 → 106 | 245 → 258 → 263 | 44 → 38 → 46 | 59 |

The primary contrast pairs the endpoint with the midpoint. Group
Medium and Guarded on each opening to estimate uncertainty. Leave
one family out at a time for the sensitivity column. All changes
are in percentage points. Intervals condition on one training seed.

| Seed and seat | Medium + Guarded wins /288 | Second half [95%] | Omit one family | Second half vs Hard [95%] | Full run vs Medium + Guarded [95%] |
| --- | --- | --- | --- | --- | --- |
| 307 Corp | 193 → 200 → 212 | +4.17 [−2.20, 10.54] | +1.89 to +5.68 | +3.47 [−6.07, 13.02] | +6.60 [+0.17, 13.02] |
| 311 Corp | 186 → 183 → 204 | +7.29 [+0.96, 13.62] | +4.55 to +9.09 | 0.00 [−9.66, 9.66] | +6.25 [−0.43, 12.93] |
| 307 Runner | 156 → 151 → 161 | +3.47 [−2.98, 9.93] | +1.89 to +5.68 | −0.69 [−9.44, 8.05] | +1.74 [−4.77, 8.24] |
| 311 Runner | 149 → 164 → 157 | −2.43 [−9.28, 4.42] | −4.92 to 0.00 | +5.56 [−3.86, 14.97] | +2.78 [−3.76, 9.31] |

Corp won 33 extra games against Medium and Guarded in the second
half, 24 of them against Medium. Both seeds retained positive
differences after omitting any single family. Runner gained only
three net wins there. In seed 311 the transfer aggregate hides
a loss of seven against Medium and Guarded behind twelve additional
wins over Past. Keep evaluating all rivals. Pooling endpoints only
for description, Hard wins reached 131/288 (45.5%) as Corp and
90/288 (31.3%) as Runner. The respective parents won 123 and 95.
There is no consistent Runner improvement against Hard here.
Continue the general learning and memory tests before a larger
allocation to the same baseline.

| Seed | Training seconds | Games/h | Voluntary decisions/s | Rollout s | PPO s | Games/h with panels |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 307 | 2,490.46 | 47,367 | 1,870 | 1,618.80 | 792.80 | 42,868 |
| 311 | 2,467.82 | 47,801 | 1,854 | 1,636.55 | 770.76 | 43,273 |

The 65,536 completed games include 6,675 curriculum exercises.
These are full-profile TS runs with selective timing. Their games/h
do not count toward the audited full-timing Rust target. Across 1,364
simultaneous samples the two GPUs averaged 33.5% and 32.0% busy,
with 15.6 CPU equivalents used. This includes evaluation. Busy time
alone cannot measure achieved GPU arithmetic throughput.

The two 461 MB final snapshots reached verified R2 receipts within
138.6 seconds of the first freeze. Recent D and C started on their
respective GPUs 4.6 and 7.4 seconds after each freeze. All seven
paired backup intervals finished within the seven-minute cadence.
Checked both final R2 object sizes and ETags and matched local
archive SHA-256 against each published receipt. Both retained
generations 5, 6 and 7. The E236 controller is waiting for a clean
handoff of the same project worker after the existing sequence.

### E239 · Verify the Rust fixes beyond the recovered games

Use the [compact 9 replay procedure](../rust/README.md#replay-repaired-compact-9-deals).
The E209 recovery subset now agrees with TypeScript on 22 of 22
accepted full games, up from 11. Also replayed every available
original decision up to the first disagreement. Where a provisional
game ran out of decisions, a deterministic continuation exercises the
rules without estimating what the policy would have done.

Compared both the previous simulator and the updated release build
on 128 fresh random games. Generated each TS tape once and sent the
same bytes to both executables. For each of `standard` and `varied`,
use seed `e239-projection-POOL` with the pool name substituted and
start indices 0 through 56 in steps of eight.

```sh
bun --no-env-file --no-install --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --mode random --seed e239-projection-standard --pool standard --start 0 --games 8 --current-links --listeners | EXE verify -
bun --no-env-file --no-install --preload ./bench/rust/listener_preload.ts bench/rust/reaction_suite.ts --listeners --verify EXE
```

| Pool | Completed on both builds | Matched menus and tensors | Matched states | Chance samples |
| --- | ---: | ---: | ---: | ---: |
| Standard | 64/64 | 45,340 | 45,404 | 13,031 |
| Varied | 64/64 | 44,931 | 44,995 | 13,393 |

Neither build showed a disagreement or unsupported action on those
fresh deals. The new build also matched all 1,022 reaction scenarios,
73,493 decisions and 74,515 state checks, including all 369 listener
registrations. Keep the independent pre-PPO audit and verify the new
build separately with neural policies. Existing GPU experiments
continue with their pinned simulators.

### E240 · Recent repeats a smaller Runner gain over the trained control

Both E222 replications completed. Each arm trained 4,096 games
from teacher-free Scratch 245,760. Confirmed the same first 1,024
games in each pair with `recent_replicates.py` on the early receipts.
The trajectory hashes began `0ba5023f57f9` and `59b220b57a35`
respectively. Both matched again on the final archives. No capped
games. Recomputed the four older arms from E221 independently.

Use `structure_replicates.py ATTEMPT --controller ATTEMPT/campaign.log --sensitivity --json`
for E222 attempt `4855f1645f244a3a9186555c2997b08f`. The following
cells show baseline → eight-decision memory (matched Hard control)
in wins per 144 games. Transfer combines Medium, Guarded and Past.

| Seed and seat | Hard | Medium | Guarded | Past | Transfer /432 |
| --- | --- | --- | --- | --- | --- |
| 313 Corp | 67 → 64 (79) | 104 → 93 (120) | 100 → 94 (108) | 95 → 91 (103) | 299 → 278 |
| 313 Runner | 46 → 44 (65) | 72 → 81 (94) | 89 → 87 (110) | 92 → 95 (101) | 253 → 263 |
| 317 Corp | 59 → 64 (91) | 93 → 97 (104) | 94 → 106 (119) | 104 → 89 (100) | 291 → 292 |
| 317 Runner | 46 → 52 (53) | 76 → 79 (85) | 81 → 83 (99) | 91 → 101 (93) | 248 → 263 |

Primary comparison uses Medium and Guarded together. Pair the
two rivals within each opening. All differences below use points
of win rate, each interval conditional on one training seed.

| Seed and seat | Parent → baseline → memory /288 | Memory − baseline [95%] | Hard [95%] | Transfer [95%] | Extra primary points/h [95%] |
| --- | --- | --- | --- | --- | --- |
| 313 Corp | 194 → 204 → 187 | −5.90 [−12.05, 0.24] | −2.08 [−11.03, 6.87] | −4.86 [−10.13, 0.41] | −72.9 [−148.3, 2.5] |
| 313 Runner | 164 → 161 → 168 | +2.43 [−4.28, 9.14] | −1.39 [−10.65, 7.87] | +2.31 [−3.21, 7.84] | +29.8 [−52.4, 112.0] |
| 317 Corp | 184 → 187 → 203 | +5.56 [−0.56, 11.67] | +3.47 [−5.47, 12.41] | +0.23 [−5.06, 5.52] | +64.7 [−8.3, 137.7] |
| 317 Runner | 171 → 157 → 162 | +1.74 [−4.70, 8.17] | +4.17 [−4.23, 12.56] | +3.47 [−1.20, 8.15] | +22.1 [−54.5, 98.8] |

The extra history improved Runner versus the trained control in
all four seeds. The two new gains were just 12 wins combined versus
41 in E221. Omitting one family kept the gain positive for 313
but could reverse 317. On these new openings the Runner count
went from 335 at the parent to 318 at baseline and 330 with memory.
For Corp it went 378 → 391 → 390. Across all four seeds, Runner
went 650 → 617 → 670 out of 1,152 on the primary rivals, and
206 → 197 → 211 out of 576 on Hard. Much of the apparent benefit
comes from avoiding an early decline. Keep the GRU as the reference.
Test longer training before adopting this architecture. Keep the
new rate study independent of this change.

Training took 286.0 → 299.6 s for 313 and 297.7 → 307.1 s for 317.
That is 51,552 → 49,210 and 49,526 → 48,015 games/h per GPU.
Times exclude development panels. The baseline always ran first
and paid the cold control cost. Do not credit that difference to
the architecture. Confirmation remains sealed.

### E241 · How much time can larger actor batches recover?

E199b finished on both 4090s. Reproduce from `game/` with
`python -B bench/neural/dual_pair_report.py ATTEMPT --controller ATTEMPT/campaign.log --json --load`.
Use `.neural/cloud-actor-e199b/attempt-2dc9a1a975644ff6a68873e59cbd9bd9`.
Each of the four processes repeated the same 1,728 games with
612,965 voluntary decisions. All actions, independent audits, both
PPO passes and all four checkpoints matched. No repairs. The reader
also checks the increments of the cumulative graph counters against
each round's primary and repair batches. All four had 17 captures,
5,821 replays including the capture calls and 48 dynamic fallbacks.

| Slot and order | Primary collection s | Audit wait s | PPO s | Warm games/h | Process s | Process games/h | Voluntary/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 stock first | 43.01 | 13.26 | 67.72 | 45,465 | 144.07 | 43,178 | 4,255 |
| 0 skip fill second | 53.52 | 17.53 | 64.68 | 41,945 | 157.17 | 39,579 | 3,900 |
| 1 skip fill first | 54.47 | 7.01 | 64.80 | 47,401 | 140.61 | 44,241 | 4,359 |
| 1 stock second | 72.25 | 5.89 | 63.04 | 42,603 | 154.74 | 40,203 | 3,961 |

Warm covers updates 1–3. Process includes startup, all updates and
saves. The second process was slower on both devices, with much of
the change outside inference. Summed times were 298.81 s stock and
297.79 s skipping fill. Keep ordinary initialization. This repeat
provides no new evidence of playing strength.

Of 5,869 calls, 3,355 had fewer than 64 rows. Separate the 20
first or capture calls, which include six of the small batches.
The other 3,349 small calls consumed 7.28, 11.12, 5.01 and 9.60 s
in table order. Sum read, packing, inference and recording once.
Inference includes overlapping hashes and synchronous readback.
Exclude the terminal read with no policy call. This totals 3.6–7.1%
of process time in small calls outside setup. Eliminating those
costs alone would leave both the main collection and PPO bottlenecks.

During 14 simultaneous collection samples the container averaged
25.18 cores with no recorded quota throttling. During 33 simultaneous
PPO samples it averaged 2.09 cores. GPU busy time with a known phase
and the other process running averaged 33% and 24% in collection
and 84% and 86% in PPO. For 100,000 games/h the whole process has
62.208 s. PPO alone exceeded that on both devices. Prioritize the
E217 learner profile and retain the four independent update boundaries.

### E242 · Resume rez after a nested tag

The [Rust regressions](../rust/README.md#e242--tags-during-a-free-rez)
exercise both paid and free rez, both players' tag reactions and later
listeners. Fourteen independent TypeScript checks of prefixes with
shared openings matched 984 menus and tensors and 998 state and listener
checks. Ten prefixes stopped on the earlier build. The wider reaction
suite passed 1,022 scenarios and 73,493 steps. No frozen package changed.

### E243 · Which decisions should train the value estimate?

In a teacher-free Scratch rollout the Runner often sees successive
timing prompts with one effectively certain action. Test whether the
value estimate learns more at other prompts. Keep every observation,
forced step, recurrent state, action, GAE target and actor advantage.
On each real row use the logged distribution before sampling. Weight
the value error by 0.25 when the largest probability exceeds 0.99,
otherwise 1. Multiply by N/(N − 0.75Q) separately for each seat over
the entire accepted rollout, where Q of N rows passed the threshold.
Freeze this mask for both passes. Keep the original minibatch
denominator, value coefficient, raw MSE and optimizer. Log Brier errors
by seat and subset. Outcomes enter the diagnostic only after assigning
the weights. This differs from reducing the whole critic's contribution
to shared layers.

Reconstructed FP32 gradients from E195c on CPU with two threads.
Run `python -B bench/neural/critic_focus.py --games 32 --runtime BUN`
from `game/`. Seed 17 permutation positions 112 through 143 follow the
earlier sample. Replayed the 32 complete accepted games against TS.
Measured 13,362 prompts, 11,841 voluntary, over 14 batches and
2,068,464 shared parameters before clipping and AdamW.

| Seat | Forced | Other >99% | Total rows | Actor norm | Ordinary critic norm | Weighted norm | Critic cosine |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp | 451 | 664 | 3,765 | .02664 | .04351 | .04534 | .984 |
| Runner | 1,070 | 3,628 | 9,597 | .02142 | .05046 | .04848 | .945 |

Actor alignment with its own critic went from .0333 to .0372 for
Corp and .0019 to .0123 for Runner. Runner alignment with the joint
critic fell from .0501 to .0417. Splitting by deal gave mixed signs.
A second reconstruction reproduced the numerical report. This is
enough change to test, with no evidence of better play yet.

A separate two-update CPU check using four games per round and real
Rust and TS matched all 1,406 initial voluntary choices and the original
credit digest. Both arms ran without repair. The focused arm hashes
the actual weights separately and requires its original recipe on
resume. Both orders recovered byte-identical checkpoints after
simulated interruption in the worker tests.

Register two fresh compact 9 pairs with seeds 353 and 359. Use
`native_trial.py --decision-critic-order control-first` for A and
`focused-first` for B, both with `--current-links`. Use the same
245,760-game teacher-free parent, 3e−6 rate, two passes and 16 × 432
games per arm as E209. Within a pair reuse the exact initial deals,
then let actions diverge. Pair the 144 fresh openings per seed
across the full parent, direct conversion and both trained policies.
Measure Runner transfer against Medium and Guarded together first,
then Corp, individual opponents, Past and Hard separately. Compare
paired opening intervals, seat costs, seed variation, and wins gained
per training hour. Use only development openings. Require repeated
transfer gains before considering a default change.

Run `python -B bench/neural/focus_plan.py --check` to revalidate the
frozen plan. Without `--check` it builds a fresh package from the E209
archive and refuses overwrites. The Windows CPU preflight and pinned
Linux Bun agreed on both complete schedules. The two-game package
check used 1,721 steps and 782 voluntary choices per arm. Both passes
saw 906 rows and the initial baseline credit matched. The bundled
Linux Rust simulator and Bun replayed both tapes without dispute.

Read completed pairs with
`python -B bench/neural/bounded_replicates.py ATTEMPT --controller ATTEMPT/campaign.log --json`.
The control does not log the additional menus. The reader checks the
focused arm's per-seat counts and reports row-weighted Brier scores
from the worker. The archived tapes alone cannot reconstruct those
scores. The original E209 report still has the same digest.

### E244 · Which learner changes survive both captures?

Used the pinned E177, E186, E200 and E217 packages on two 4090s.
Each device used a different 432-game Scratch capture verified by
the worker. Both replay inputs and dense controls matched the earlier
Moves evidence. These benchmarks carry worker verification counts,
without action tapes. Repeating them adds no training games or
strength evidence. Check both receipts and inputs with
`python -B bench/neural/index_replicates.py ATTEMPT --controller ATTEMPT/campaign.log`.

| Trial | Slot 0 padded → variant, s | Slot 1 padded → variant, s | Time saved by slot | Exact |
| --- | ---: | ---: | ---: | --- |
| E177 project after pooling | 17.672 → 18.463 | 18.163 → 18.949 | −4.48%, −4.33% | No |
| E186 skip PPO sentinel fill | 17.620 → 15.810 | 18.151 → 16.268 | 10.27%, 10.38% | Yes |
| E200 live only | 17.749 → 18.371 | 18.188 → 18.859 | −3.50%, −3.69% | Yes |
| E200 separate design zero | 17.749 → 16.846 | 18.188 → 17.406 | 5.09%, 4.30% | Yes |

Each cell averages two warm runs with opposite orders and includes
staging and both PPO epochs. Exact means identical metrics, model,
AdamW and FP32 probe hashes on the checked repetitions. Pooled
projection changed the probe by up to .00279 and .00148. Drop it.
The E186 improvement repeated in all four warm comparisons. Test it
only inside the epoch, with ordinary fill everywhere else. Removing
the sentinel can expose reads of uninitialized memory. Require whole
rollout and checkpoint equality through successive updates.

E200 saw 35.48M of 50.52M and 37.06M of 52.57M allocated lookups
on real rows, including 5.37M and 5.52M for design zero. Keeping
these entries in a separate sum added 142 and 148 MB of selectors.
Staging cost an extra .43 and .47 s. PPO fell from 16.74 to 15.40 s
and 17.23 to 15.98 s. Peak allocation was 4,342 and 7,054 MiB.
Do not add these savings to E186 without a matched combination test.

In E217, plain epochs took 16.740 and 16.686 s. Instrumentation
increased those times by .48% and .72%. Catalogue backward took
2.33 and 2.34 s, about 14% of measured phases. Other backward
took 8.11 and 7.96 s, input preparation 3.91 and 4.00 s. Backbone
forward took about .70 s on each. Short twelve-update traces covered
about .602 s per device. Elementwise kernels and indexing together
accounted for roughly 64% of kernel time. Matrix kernels accounted
for roughly 11%. Neither active kernel time nor memory allocation
measures achieved memory bandwidth. Keep measuring the full pipeline.
At 100,000 accepted games/h each 432-game update has 15.552 s total.
Even the best isolated staging plus learning times here exceed that.

### E245 · Test segmented catalogue gradients during actual self-play

Build with `python -B bench/neural/segment_plan.py` once or recheck
with `--check`. Use the original E199b compact 6 Scratch learner,
frozen E113b simulator, four updates of 432 and seed 53. Both arms
keep ordinary actor initialization, overlapping credit, full independent
verification and two PPO passes. Stage the live selectors once per
round in the treatment. Route only the training gradients. Swap order
across devices. Include all staging and saves in the process comparison.

The packaged CPU check used the first two openings of the first
two rotations. The two arms matched both checkpoints and all 2,447
steps, 1,454 policy rows and 1,293 voluntary decisions. Zero repairs.
Both bundled Linux binaries reproduced the Windows CPU choices
and audit digests. A second package build was byte-identical. The
worker uses a verified 47,166-byte delta for the 125,251,138-byte
package when starting from the existing actor and catalogue inputs.

Run `python -B bench/neural/dual_pair_report.py ATTEMPT --controller ATTEMPT/campaign.log --load --json`
after both terminals. Reject changes to actor dispatch, graph counts,
credit reuse, audit and recovery, actions, PPO metrics or any checkpoint.
Check every lookup count against the actual allocation on both passes.
Report stage plus PPO, complete process rate and simultaneous load.
Keep the earlier full-path default until these checks pass.

### E246 · Return to the remaining run-end listeners

Window of Opportunity now uses the shared rez continuation.
Envelopment adds four power counters on each rez and keeps its
earlier counters. See the [Rust notes](../rust/README.md) for the
two Links disputes and the four targeted TypeScript prefixes.
Six of eight checks stopped on E242. All eight now match across
3,169 menus and tensors and 3,177 state and listener checks.

### E247 · Keep the visible timing and the precise Archives target

Capture Ob's displayed phase before paying a trash cost. Resolve
Nanisivik Grid with the revealed Archives position carried on
the reaction stack and updated when cards move. Rechecked the
original Rate C higher 9/137 and Links B current 4/386 trajectories
plus their accepted replacements. All four matched on 4,861 steps.

A wider replay checked 27,866 menus and tensors and 27,892 state
and listener comparisons over 13 pairs. All accepted replacements
reached terminal. Eight original traces used deterministic follow-up
choices. Rate C control 8/252 included just the 673-step legal
prefix through 245 of the 775 recorded choices. Matching a prefix
does not certify the remainder. Neither repair was retrofitted into
the pinned training runs. Measure the next build on fresh deals.

### E248 · Does skipping PPO sentinel fill help the full process?

Use `python -B bench/neural/prefill_plan.py --check` for the frozen
package. Omit `--check` to build it once. Reuse the E199b 1,728-game
schedule in both orders. Compare padding with ordinary initialization
against the same learner skipping the deterministic sentinel writes
only during each PPO epoch. Keep deterministic algorithms enabled.
Require restoration on every exit, including exceptions. The actor,
credit, independent verifier and recovery always keep ordinary fill.

The packaged CPU comparison matched both checkpoints across two
updates of two games, including 1,454 policy rows, 1,293 voluntary
choices and 2,447 steps per arm. No repair. Also verified those
tapes using the pinned Linux Rust and Bun binaries. On the GPU
require the same evidence as E245, verifying both epoch markers
per round. Use the same `dual_pair_report.py` command. Keep the
treatment isolated until the full-process comparison is complete.

The retained worker queue runs Rate D and E, E245, E243 and E248
in order. Each pair has separate attempts and backups. When the
immediate predecessor uses another simulator build, delta staging
can also use an earlier matching package on the same lease. Rehearsed
the three preceding packages locally. Reusing 609 of 611 members
reconstructed all 125,248,002 bytes of E248 with a 43,767-byte
delta and an exact compressed digest. This excludes the standalone
reconstruction helper. Verified cache hits skip both a new network
reservation and an extra on-disk copy of the archive.

### E249 · Check Rate D and E while training

Run `python -B bench/neural/rate_progress.py ATTEMPT --controller
ATTEMPT/campaign.log` against the local E236 attempt. Identify the
schedule from the registered root. Require the matching launch,
extended workload digest, trainer arguments, GPU, monotone backup
receipt and exact committed prefix. The first higher-rate checkpoint
requires all 32 control updates. Cross-check the stored independent
audit, ordered tapes, repairs, resume record and both PPO epochs
before reporting. This reader neither loads the checkpoint nor
repeats the audit. Use E236's terminal analysis for strength.

The two first-generation receipts covered two updates each on the
replacement pair. Both were 3e−6 controls. Worker seconds include
startup, independent verification, repair and saves through the last
committed update. Exclude panels, transfer, downtime and orchestration.

| Seed | Games | Voluntary decisions | Repaired | Worker s | PPO s | Games/h | Decisions/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| D 337 | 864 | 298,728 | 0 | 71.05 | 35.07 | 43,778 | 4,205 |
| E 347 | 864 | 300,788 | 1 | 73.43 | 33.37 | 42,360 | 4,096 |

The first 69.57 and 69.68 MB snapshots went from seal to verified
R2 receipt in 30.78 and 39.46 seconds respectively, with both
complete 45.81 seconds after the earlier seal. This includes local
verification. These short prefixes describe throughput during
training. Sustained rental utilization and the effect of changing
the learning rate remain open. Inspect the full trial before drawing conclusions.

### E250 · Keep the original priority through a displaced ice window

In Rate E control update 0 deal 277, Arruaceiras Crew trashed
the encountered Flyswatter. The Corp used M.I.C. in the remaining
paid window. At step 465, the Runner's click decision showed
movement in TypeScript and encounter in E247. The verifier sent
the disputed game through the independent recovery path before PPO.

Capture the priority phase and whether the approached or encountered
ice was already gone when the ability began. Keep both facts through
Ob, the benefit of the trash, a Runner choice and run prevention.
If the cost itself displaced the ice, defer the change in visible
timing to the next priority offer. Restore the original priority
after the interruption.

The local audit build reproduced both the original 814-step and
accepted 870-step paths through terminal. Across these and the
E247 regression set, 29,550 menus and seat tensors and 29,578
state comparisons matched in 28 spans. The same eight deterministic
continuations and one partial original from E247 still apply.
The live comparison retains its pinned simulator and verifier.

### E251 · Physical ice during interrupted movement

The second E236 receipts include the first 14 control updates on both
devices. E249's two initial rounds are unchanged and count once here.
Both training clocks include verification, recovery, two PPO passes and
saves. They exclude the two initial evaluations and background backups.

| Seed | Games | Voluntary decisions | Repaired | Worker s | PPO s | Games/h | Decisions/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| D 337 | 6,048 | 2,141,043 | 1 | 478.87 | 238.93 | 45,467 | 4,471 |
| E 347 | 6,048 | 2,148,160 | 2 | 473.03 | 228.91 | 46,028 | 4,541 |

Both 416 MB snapshots reached verified R2 receipts within 169.91 s
of the first freeze. Fresh metadata checks agreed with both retained
generations per job. The final archives will be larger. Measure their
cadence again. These are intermediate control results. Wait for both
rates and the matched panels to compare strength.

All three original tapes completed with the pinned engine but failed
the independent digest check. PPO consumed their verified replacements.
E250 matched D 5/199 and E 0/277. In E 12/252 the choices and game
state already matched. At steps 1328 and 1329, Arissana's install
and replacement choices during inward movement incorrectly applied
Chromatophores to the next ice before its approach. The nested prompt
and the jack-out window can both say movement.

The physical copy recorded by the approach now determines when
to encode live subtypes outside an encounter. The inward window
clears that reference even when a choice temporarily owns priority.
The regression failed on E250 and passed after the change. Both
versions of each of the three games then matched through terminal,
with all recorded choices and no generated tail. The running E236
comparison still uses the frozen package.

Across 32 spans the audit build matched 34,234 menus and tensors
and 34,266 state comparisons. Six full E236 tapes accounted for
6,368 steps. The earlier regression set includes the same eight
generated continuations and one partial prefix described in E247.

### E252 · Test the Linux simulator on fresh deals

At `77c8bd8c`, the ordinary musl build matched the archived E202
streams. Both builds matched the recent recovery checks described
in [the Rust notes](../rust/README.md#e252--linux-parity-on-a-fresh-registration-round).
Fresh TypeScript play exposed three missed cases in 432 games.
Standard 130 differed in Archives. Varied 81 stopped during a copied
install and Varied 261 lacked a prompt source. The decks registered
613 designs including all 32 Standard bans. This measures registration
coverage. It does not count how often each ability fired.

### E253 · Does the Runner memory gain survive longer training?

E240 found 53 additional Runner wins in 1,152 Medium and Guarded
games versus the trained control. Results against the original parent
and as Corp were mixed. Compare the ordinary GRU with the additional
eight-decision history from the same teacher-free Scratch 245,760.
Use fresh seeds 367 and 373. Each of the four arms trains for 16,384
games in eight blocks. Fork-specific lagged Scratch opponents enter
from block three. The frozen Imitation 49,152 rival remains reserved
for evaluation. Use 144 paired development openings per seed at
the parent and every 4,096 games as both Corp and Runner. Compare
Medium and Guarded first, and report Hard and Past separately.
Keep confirmation sealed.

From `game/`, check the original E222 learner and new schedule with
`python -B bench/neural/recent_plan.py --check`. Each GPU owns one
control, its memory variant and the comparison, in that order.
Check the initial rollout match with `recent_replicates.py`.
At completion use `structure_replicates.py ATTEMPT --controller
ATTEMPT/campaign.log --sensitivity --json`. Re-reading E222 through
both readers reproduced its previous outputs byte for byte.

### E254 · Route only occupied board links in PPO

`edge_scatter.py` builds selectors during staging and routes real
host and server links in the original order. Leave padding, bias,
optimizer and both passes in place. Include selector construction
in total time. Four-game CPU checks on the two starting positions
reduced routed elements from 52.39M to 3.77M and 34.81M to 3.49M.
Warm times moved from 7.987 to 7.803 s and 6.819 to 6.805 s.
Metrics, model, AdamW and the FP32 probe matched. These small
checks exercise correctness and cannot establish a GPU speedup.

Verify the package with `python -B bench/neural/replay_plan.py --edges
--check`. Compare cold and two alternating warm replays on each E217
432-game capture. Use `edge_results.py ATTEMPT --controller
ATTEMPT/campaign.log --json` on the receipts. This comparison keeps
ordinary padding fill.

### E255 · Separate fixed-width graph replay from cast reuse

Check the second package with `python -B bench/neural/replay_plan.py
--check`. On the same E217 captures compare ordinary padding, E231
shared BF16 cast, the middle block graph, the readout graph and
both graphs together. Use a cold pass, then reverse and forward
warm orders. Count setup separately. These times cover the learner
only. Check results with `graph_results.py ATTEMPT`.

Choose widths 16, 24, 8, 32, 15, 78, 31 and 23 by historical
frequency on E234's archived C2 round zero, breaking ties by smaller
width. The historical coverage was 336/356 and 341/370 full batches.
Use eager execution on tails and unselected widths. Keep the actual
shapes. Reject any metric, model, optimizer or FP32 probe difference
before comparing times.

On CPU, four games in slot zero tested dispatch at widths fitted
to the sample. A four-game slot one sample had no matching frozen
width and the coverage guard rejected it. Eight games gave four
hits at 16, two misses and two tails in 6,816 steps. All eight
ordinary and graph dispatch trials per successful sample matched.
These CPU checks omit CUDA capture and the BF16 cast treatment.

### E256 · Confirm the toll on an Alarm Clock run

At Rate D control round 18 deal 10, accepting Alarm Clock's HQ run
skipped Earth Station's payment prompt in Rust. Resume the ordinary
run request inside the suspended turn-start reaction. Accepting and
declining payment both preserve the remaining turn income exactly
once. E251 diverged at step 478. The first 128 original picks match
after the change. TypeScript has no legal pick 129 from the recorded
list, so the evidence stops at 485 steps. The accepted replacement
matched through all 989 steps and 374 picks.

Replayed both third-generation Rate controls with the E256 and
E258 changes. All 23,328 accepted games matched the stored TypeScript
checks through 18,785,600 steps and 9,832,588 policy rows, including
six recovered games. This uses archived hashes and choices. The
simulator in the active comparison stays pinned.

### E257 · Keep the same physical card eligible in Archives

The access restriction from Adrian Seis follows the selected card.
After trashing the Archives root, its new discard slot is eligible.
An older copy and unrelated arrivals remain excluded. Standard 130,
the other seven games in its shard and E141 deal 344 matched both
Linux builds after the change. The ordinary build also matched the
original E141 and E202 policy streams. See the [reproduction
instructions](../rust/README.md#e257--accessing-a-trashed-root-in-archives).

### E258 · Restore both identities after Direct Access

Allow Thule through the existing blanking path. During Direct Access
record the steal and suppress identity reactions, then restore both
identities for the next steal. Rate E control 24/36 matched the
accepted 1,529-step trace. Its 909-step original includes a generated
tail after 275 picks, at step 432. Two paired checks on Standard 24
confirmed that Thule and Tāo react when active, remain silent during
Direct Access and return after the run. Across the four tapes all
3,224 menus and tensors and 3,228 states and listener rows matched.

### E259 · Resume a copied Mycoweb install

Varied 81 stopped at step 382. Keep the borrowed source with the
pending choice and reuse the existing encounter continuation for
the free install from Archives, including optional replacement.
Checked the original 980 steps and four legal variations through
terminal. These include installing elsewhere, removing either copy
and keeping both. All 4,247 menus and tensors and 4,252 states and
listener rows agreed. The five paths share their opening.

### E260 · Rate D and E, first matched higher-rate updates

Use the E249 reader on the fourth receipts. The previously measured
27 control rounds per device remained identical. Each arm starts
with matching weights and first rollout within a seed. Different
seeds have distinct openings. The table includes each round once.

| Seed | Rate | Updates | Accepted games | Worker s | Games/h | Voluntary/s | Replayed | Disputed |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| D | 3e-6 | 32 | 13,824 | 1,110.14 | 44,829 | 4,595 | 3 | 3 |
| E | 3e-6 | 32 | 13,824 | 1,089.40 | 45,682 | 4,689 | 4 | 2 |
| D | 1e-5 | 4 | 1,728 | 123.74 | 50,274 | 4,777 | 0 | 0 |
| E | 1e-5 | 5 | 2,160 | 158.74 | 48,987 | 4,736 | 2 | 1 |

Includes independent verification, recovery, credit, staging, both
epochs and saves. Evaluation and asynchronous transfers are outside
the worker clock. The two control learners spent 570.05 and 554.97 s
on PPO. The higher-rate rows are short prefixes with fewer decisions
per game. Defer strength comparisons to the complete panels.

The 1,050,566,033 and 1,079,743,006 byte snapshots took 201.09
and 193.29 s from freeze to verified publication. Matched both
local digests against the journal and checked R2 size and ETag for
all six retained objects. The active worker remained on the ordinary
project budget.

### E261 · Verify all five fixes together

Maglectric Rapid (748 Mod) lost its compact 9 prompt address when
it trashed itself. Use the heap location from the running success
reaction. The test includes a duplicate and checks that access
resumes. Varied 261 now matches through 710 steps.

Rebuilt Linux from the same 130 inputs for the ordinary and
listener-audit executables. Regenerated every TypeScript batch and
required the E252 SHA-256 before comparing it. Both builds matched
all 432 games to terminal, up from 429. Each checked 285,268 menus
and seat tensors, 285,700 states and 84,076 chance samples. Audit
also checked all 285,700 listener rows. There were 7,191 firings
across 233 listener keys. Of 613 registered designs, 475 appeared
in card actions. This includes 17 of the 32 registered bans.

| Sample | Games | Steps | States | Chance samples |
| --- | ---: | ---: | ---: | ---: |
| Standard | 161 | 113,897 | 114,058 | 32,171 |
| Varied | 271 | 171,371 | 171,642 | 51,905 |

The ordinary Linux build also reproduced E205's raw wire hashes
for 1,296 accepted games (1,018,799 steps and 512,824 policy rows)
and the original disputed block separately.

For an independent regression workload use the verified E260
archives. Group each plan and arm separately and check the hashes
of each round's workload, accepted choices and audit before using
`native_replay.replay`. The Windows release build without LTO
matched all 31,536 accepted games from 73 rounds, including nine
recoveries. Zero disagreements or unsupported stops in 25,381,368
steps and 13,284,712 policy rows. This includes E256's prefix.
The 66.36 s four-process replay against stored evidence excludes
inference, fresh auditing and learning. Continue checking every live
game against TypeScript before PPO.

### E262 · Distinguish checkpoint transfer from GPU training time

The fifth published snapshots contain both full E260 controls and
19 higher-rate updates per device. The E260 prefixes match exactly.
D added a total of 8,208 higher-rate games in 579.29 worker seconds
(51,008 games/h, 5,014 voluntary decisions/s). E has 8,208 in
594.82 s (49,677 games/h, 5,010 voluntary decisions/s). These higher
rate counts include the earlier four and five updates respectively.

Across 44,064 accepted games in 3,373.65 summed worker seconds the
weighted rate was 47,020 games per GPU-hour and 4,770 voluntary
decisions/s. The differing arm lengths make this a workload summary.
No training default changes on this evidence.

| Stage | Summed seconds | Share |
| --- | ---: | ---: |
| Two PPO passes | 1,783.94 | 52.88% |
| Rollout including audit and recovery | 1,248.71 | 37.01% |
| Credit | 184.96 | 5.48% |
| Staging | 136.59 | 4.05% |
| Saving and outside iterations | 19.45 | 0.58% |

At 100,000 games/h these games have a budget of 1,586.30 s.
Even a zero-cost learner leaves 1,589.71 s in this serial profile.
Preserving both passes requires improvements on both sides or
measured overlap. Keep verification and update boundaries fixed
while comparing the queued work.

On the replacement dual 4090 lease, the two snapshots totaled
2,967,084,251 bytes. From the earlier freeze to the later verified
R2 receipt took 391.02 s, or 7.59 MB/s combined. Each typically
finished four 8 MiB ranges in about 4.5 s. The longest observed
gaps were 94.4 and 98.0 s. Both jobs kept training and both transfers
recovered. Size and ETag matched for all six retained payloads,
and the two local archive digests matched their receipts. This
measurement includes operator verification.

Operator uploads have a different path. During training, staged
E248, E253, E254 and E255 in separate input directories from older
verified archives. Reconstructing 517,533,537 exact bytes required
40,690,025 upload bytes including helpers. Kept the entire 45 MB
reservation on the traffic ledger. E254 took 269.69 s, so doing
this at a GPU handoff would have been expensive. The other three
took 27.0, 29.7 and 14.28 s respectively. No new rental or change
to an active package was required.

### E263 · Recheck accepted trajectories from the Rate receipts

From `game/` in the native training Python environment, run

```sh
python -B bench/neural/rate_progress.py ATTEMPT --controller ATTEMPT/campaign.log --replay EXE --workers 4
```

Use a trusted local simulator. The ordinary progress report still
reads only the published evidence. The optional replay requires both
receipts. It takes each round's workload, choices and audit from the
same verified archive read. Staging is temporary and excludes the
models, executable files and provisional or disputed moves. The
report retains the simulator digest, one result per job, arm and
round, and aggregate counts. Incomplete replay exits unsuccessfully
after printing the diagnostic. This compares against the archived
TypeScript digests. Continue running the live independent verifier.

The E261 simulator completed 44,063 of 44,064 accepted games in
the E262 sample. The one stop was a previously recovered game in
D, higher-rate update 13, deal 290. Beta Build installed Hush on
Sleipnir and an earlier program left play to make room. The mark
follows the installed copy through slot changes. Use the same
non-trash uninstall as a return to grip to detach the hosted card,
clear its modifiers and respect Nanuq's removal. Do not substitute
a new copy if the original has already left play.

The expanded compact 6 replay matched TypeScript through all 774
steps, 775 states and listener checks and 410 chance samples.
Two compact 9 Nanuq scenarios checked the different orders of the
run-end reactions. These are short shared prefixes.

Using the updated Windows build, the same command matched all
44,064 games, 35,347,892 steps and 18,480,990 policy rows including
all 12 recoveries. No unsupported cases, mismatches or regressions.
The report excluding replay was identical to E262 for both builds.
Neither local executable replaced the pinned cloud simulator.

### E264 · Higher rates recovered Runner strength sooner, then tied

E236 finished with two separate Scratch seeds and four matched
two-pass arms. Read both seventh-generation receipts with the E236
command. Every candidate played every scheduled game. No evaluation
caps, new teacher data or confirmation deals. Compare within each
144-opening development grid. Medium and Guarded share the openings,
so pair on the deal across opponents. Intervals below are paired 95%
intervals in percentage points for each seed separately.

| Runner vs Medium + Guarded | Full | Converted | 3e-6 halfway → end | 1e-5 halfway → end | Higher minus control at end | Higher minus full at end |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| D, 337 | 137 | 113 | 131 → 149 | 141 → 144 | −1.74 [−7.72, +4.25] | +2.43 [−4.14, +9.00] |
| E, 347 | 143 | 119 | 137 → 139 | 144 → 144 | +1.74 [−5.65, +9.12] | +0.35 [−6.38, +7.07] |

Each entry is wins out of 288. At 6,912 games the higher rate gained
3.47 and 2.43 points over control. After another 6,912 games it gained
just three more wins on D and none on E. Control added 18 and two.
Both endpoint totals were 288/576, eight wins above the parent across
the two grids. The higher rate gained 8.14 and 1.14 points per training
hour over Full, versus 13.50 and −4.59 for control. The signs versus
control change with the seed. Dropping one opposing family at a time
gave [−3.41, −0.38] on D and [−1.52, +4.55] on E. The higher rate beat
Full on seven of 12 own families in each grid. Its leave-one-own-family-out
range was [+0.38, +4.17] on D and [−1.14, +1.89] on E.

Endpoint wins out of 144. Each tuple gives Full / 3e-6 / 1e-5 / matched
Hard control, playing in the indicated seat. Past is frozen Imitation.

| Seed and seat | Medium | Guarded | Past | Hard |
| --- | --- | --- | --- | --- |
| D Runner | 57 / 74 / 64 / 93 | 80 / 75 / 80 / 108 | 88 / 86 / 90 / 110 | 44 / 37 / 44 / 68 |
| E Runner | 69 / 68 / 69 / 85 | 74 / 71 / 75 / 101 | 89 / 95 / 95 / 95 | 31 / 32 / 41 / 58 |
| D Corp | 93 / 84 / 77 / 106 | 103 / 105 / 113 / 134 | 75 / 95 / 92 / 102 | 42 / 57 / 52 / 76 |
| E Corp | 91 / 96 / 90 / 114 | 108 / 110 / 119 / 135 | 79 / 85 / 86 / 105 | 49 / 57 / 57 / 86 |

On the three transfer rivals, higher minus control was −1 and +5 wins
for Runner, −2 and +4 for Corp out of 432 per seed. Against Hard the
Runner gain was +7 and +9 wins, with Corp at −5 and zero. Keep the
current default. Both conversion recovery and evaluation against Hard
alone would overstate the evidence for scaling the higher rate.

| GPU and arm | Full training seconds | Accepted games/h | Voluntary decisions/s | Recovered |
| --- | ---: | ---: | ---: | ---: |
| D control | 1,111.48 | 44,775 | 4,589 | 3 |
| D higher | 1,074.66 | 46,309 | 4,655 | 3 |
| E control | 1,090.39 | 45,641 | 4,685 | 4 |
| E higher | 1,099.68 | 45,255 | 4,743 | 5 |

The terminal training clocks include startup beyond the update spans
reported in the progress tables. Across the four arms epochs took
2,235 of 4,376 seconds and collection with verification took 1,664.
The two concurrent jobs each took about 3,202 seconds through final
freeze including evaluation and packaging, about 31,100 training games
per GPU-hour at this panel frequency. The two GPU activity counters
averaged about 42% and 41% during concurrent sampling. Peak memory
was 22,057 and 23,361 MiB. These counters include the evaluation
panels and cannot establish instruction throughput. The operator
verified all 14 generations, retaining the latest three for each job.

### E265 · Keep both registered lists and recurrent state on device

The offline actor benchmark replays the accepted dispatch order from
fixed actions. Each seat gets its own recurrent slot. Cache the public
registration prefix on first sight, check every subsequent prefix and
pack the remaining features and all available moves into a single host
buffer. Reconstruct the exact padded inputs on device. Dynamic shapes
retain the original path. Keep the existing synchronous behavior record
including history so differences can be checked before any PPO test.

From `game/` run this with the local E114 data and a PyTorch interpreter.

```sh
python -B bench/neural/actor_compact.py .neural/e114-clock-s/control/0000.json --exe .neural/progress-e112b.exe --checkpoint .neural/cloud-a/scratch/initial.pt --layout-only
```

All 432 games replayed (320,968 steps, 164,493 policy rows in 1,135
dispatches). All 163,345 graph-compatible inputs matched exactly.
1,148 rows took the unchanged dynamic path. Logical upload volume
fell from 1,797,252,752 to 604,334,288 bytes including 2,318,144 bytes
of setup. Packing and populating on CPU took 0.865 + 1.102 seconds
versus 0.449 + 1.711. Replacing the last flag with
`--games 4 --repeat 2` checked 1,434 FP32 actor rows across 659
dispatches. All six behavior hashes agreed including all eight final
histories. The two warm trials summed to 10.180 vs 10.119 seconds and
the winner changed with order. No CPU speed claim. Test CUDA separately.

### E266 · Follow one physical installation through delayed effects

Give each effect an installation target that survives slot renumbering
and expires on removal. Keep targeting separate from listening. A muted
listener stops reacting while its physical target still exists. Resolve
nested effects against their own successful install. A second install
of the same print cannot inherit the effect of a removed copy. Apply
this to the run-end Arissana and Beta Build paths, Simulchip, World
Tree and the affected credit reactions.

The Rust suites passed 1,078 tests normally and 1,081 under listener
audit. All 127 TS comparisons matched through 7,776 steps. These
include both orders of the Arissana and Mayfly decisions and both
Nanuq orders. The new Arissana prefixes also passed on E263.

Repeat the E263 archive command using the final E236 receipts and
the E266 release simulator. All 55,296 accepted games matched across
44,681,417 steps and 23,488,310 policy rows, including all 15 recovered
games. No unsupported transitions, mismatches or regressions. The
four-worker replay took 98.08 seconds locally. This checks accepted
transcripts only. Keep the independent TS verifier before PPO and
the original binaries in all locked comparisons.

### E267 · Overlap the backup of one pair with the next pair

The two E236 final snapshots were 1.859 and 1.860 GB. Both were
frozen within a second of each other. The last receipt followed about
337 seconds later. Both E245 jobs started within 72 seconds of that
receipt. SSH setup and the previous plan's upload were both on the
critical path at this boundary.

Use the [paired stream](CLOUD.md) for E245, E243, E248, E253, E254
and E255 on the retained replacement. Keep the original selections,
job hashes, per-plan measurements, device order and resource limits.
Within this sequence, each new pair can start once both prior terminal
snapshots are frozen on the worker and journaled on the operator.
Transfers and readback can continue during the next jobs. Preserve
the single shared outbox, bound pending work and drain before returning
the lease. A failure stops the other lane at its next safe boundary.
The next controller watches the head attempt, which owns the claim.

### E268 · Paired CUDA measurement of the compact actor

Use `python -B bench/neural/actor_plan.py --check` to verify the
packaged E217 model sources and original native-c2 transcripts. Both
Linux simulator replays matched all 432 games per slot. The workloads
cover 176,688 and 183,615 rows with zero and three recoveries. The
full CPU layout checks found 26 and six dynamic dispatches. These are
fixed historical actions. Neither policy gets to alter its trajectory.

Run one cold pair and two warm pairs with opposing orders across the
devices. Read both terminal receipts with
`python -B bench/neural/actor_results.py ATTEMPT`. Require identical
behavior digests including recurrent history and all fallback counts.
Each device holds both actors across 17 graph buckets. Check memory
feasibility on the worker. Time inference including synchronous readback.
Exclude simulator, audit, sampling and PPO. Only consider a training
experiment if the benchmark saves time at identical behavior.

Staged the 106,121,401-byte input archive on the retained worker from
606 unchanged E255 members and a 333,438-byte delta. The transfer
including the helper cost 344,485 bytes within a 750,000-byte traffic
reservation. The entire remote archive matched its pinned digest.
E268 waits for the E267 sequence owner to return the lease.

### E269 · The segmented gradient saved less than four seconds per run

The E245 command with `--json --load` accepted both receipts and the
monitor. The two opposite orders used separate 4090s simultaneously.
Each arm used the same four 432-game updates. All actions, audits,
training metrics and checkpoint tensor bytes matched. Count this as
one set of deals for strength. Keep two PPO passes.

| Device and order | Staging + PPO (s) | Rollout + credit (s) | Process (s) | Games/h | Voluntary/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0 padding first | 69.43 | 88.63 | 161.30 | 38,567 | 3,800 |
| 0 segmented second | 66.09 | 90.54 | 159.91 | 38,902 | 3,833 |
| 1 segmented first | 65.39 | 89.09 | 157.94 | 39,388 | 3,881 |
| 1 padding second | 68.19 | 90.04 | 161.59 | 38,497 | 3,793 |

PPO alone sped up by factors of 1.072 and 1.082. Including staging
reduced these to 1.051 and 1.043. The whole-process factors were
1.009 and 1.023. Across the last three updates of each arm they were
1.003 and 1.025. The layout is a candidate for combination with
other verified changes. Keep the pinned comparison recipe unchanged.

Each arm made 5,869 actor calls, with median batch 28. The 3,355 calls
below 64 handled only 33,172 of 694,124 rows. During overlapping
training, mean device activity on the native actor path was 25.0%
and 22.3% across 54 and 50 samples. During PPO it was 86.1% and 85.6%
across 44 and 45 samples. At 100,000 games/h the entire allowance
for 1,728 games is 62.21 seconds. Each of the two main phases alone
exceeded it even with segmented gradients. Even perfect overlap at
these fixed timings would leave the slower phase at 89–91 seconds.
Keep measuring both paths. Larger dispatches must preserve the
432-game update boundary in this comparison.

Both E243 jobs started 39.6 and 41.2 seconds after the last E245
snapshot froze. The E245 receipts followed the second launch by 6.6
and 26.5 seconds. The uploader reused the same worker and completed
both 231 MB backups independently of starting the new jobs.

### E270 · Resume World Tree installations on the original run

A fresh 432-game differential run included 161 Standard and 271 varied
games, all 613 prints in the registrations and 243 distinct listener
registrations fired. All 286,522 decisions matched before and after
the change. None of these games reached the four guarded installs.

Eight legal [targeted paths](../rust/README.md#e270--install-during-a-successful-run)
reached the unsupported choices. Removing the guard alone exposed a
second error. Rust labelled a Corp tag reaction as run end during a
successful run. The active install now retains the correct phase for
both players through the interruption. Both regular and audit builds
matched all eight paths. The listener suite passed 1,030 cases with
74,075 choices and 75,105 listener rows. All 369 listener registrations
fired somewhere in the suite. The Rust suites passed 1,079 ordinary
and 1,082 audit tests. This does not exhaust the combinations of cards.

### E271 · Share a card and zone sum across PPO rows

Form the FP32 sum once per possible pair in the current minibatch.
Index the resulting table on the board. Preserve the original separate
gradient reductions including design zero and the 128 padding sentinels.
Never reuse a table across optimizer steps.

Run `python -B bench/neural/zone_catalogue.py .neural/native-c2/scratch/0000.json --exe .neural/progress-e112b.exe`
and repeat with `0001.json`. The two archived rotations replayed all
864 games. The small FP32 update checks used 845 and 777 rows from
two games apiece. Outputs, gradients before and after clipping and both
AdamW states agreed through two updates with fresh and restored moments.

Across the original two-pass schedules, 43.26 and 44.94 million board
slots would require 8.50 and 8.83 million pair sums. Counting only
the FP32 forward reads and writes in this path gives 232.55 → 86.03
and 241.59 → 89.38 GB. These are logical volumes. Actual traffic also
depends on caching, indexing and other kernels.

### E272 · Project occupied actor slots

Use bounded groups of occupied rows inside the original inference
shapes. Keep the attention masks, move positions and small final
policy projection in the original layout. Changing the shape of that
last narrow matrix changed CPU rounding. Keep stock handling for
overflow and dynamic calls.

The E245 capture matched 1,728 games and 694,124 policy rows over
5,869 dispatches. The combined path covered 630,673 rows. It cut
final feed-forward projections from 43,595,043 to 9,524,643 rows
and key/value projections per read from 186,979,102 to 90,132,382.
The CPU comparison matched on 28 observed shapes and separately on
6,447 decisions from 16 complete E114 games through four passes.
This establishes scope for savings, with GPU behavior still to check.

### E273 · Opposing forecasts as training data

From game/, run `python -B bench/neural/paired_forecast.py --runtime BUN --exe SIM --out NEW_DIR`
then `python -B bench/neural/paired_credit.py NEW_DIR`. E266 matched both
E195c no-update rotations against the archived audits. Together they
have 864 games, 657,793 steps and 338,638 policy rows. Reconstruct
each seat separately with CPU FP32 and the local compact9 transfer
of the 245,760-game Scratch parent. Only after collection, join each
voluntary decision to the last strictly earlier opposing forecast,
sign reversed. Forced prompts refresh that forecast. Fall back to
the acting seat's estimate until the other player acts. The player
never sees an opposing estimate.

| Seat and rotation | Voluntary | Own Brier | Equal mix | Paired change and 95% interval |
| --- | ---: | ---: | ---: | --- |
| Corp 0 | 43,468 | .196617 | .191635 | −.004981 [−.007667, −.002295] |
| Corp 1 | 44,217 | .187518 | .184014 | −.003503 [−.006609, −.000398] |
| Runner 0 | 104,796 | .186393 | .187994 | +.001601 [−.001268, +.004470] |
| Runner 1 | 106,116 | .174601 | .174102 | −.000499 [−.002962, +.001964] |

Fitting a single opponent weight on rotation zero gave .89103 for
Corp and .07324 for Runner. With affine recalibration on the same
fit sample the second rotation's Corp Brier score fell from .186471
to .183691 when adding the opposing estimate, paired change −.002780
[−.007393, +.001833]. Runner fell from .175148 to .175002, −.000146
[−.000258, −.000033]. Both calibrated Runner estimates were worse
than the raw one. Intervals here and below are normal approximations
clustering complete games, conditional on the policy and any fitted
coefficients. They omit variation from retraining.

An equal mix used only as a baseline **increased** the sum of squared
actor logit gradients on rotation one by 9.54% and 31.12% respectively.
Changing the bootstraps as well reduced that sum but changes the
training target. E277 fits directly to the existing short-horizon credit.

### E274 · GPU trial of joint print and zone lookup

`python -B bench/neural/zone_plan.py --check` verifies the frozen
608-file package. E217's resident two-pass PPO schedule compares the
original padded implementation to E271 with identical reductions.
Reverse the arm order across GPUs. Test fresh and restored AdamW
moments, one cold and two warm runs and two extra instrumented
replays covering 11 phases. Run `python -B bench/neural/zone_results.py ATTEMPT`
to check archived move hashes, updates, optimizer state and timings.

Two CPU smoke workloads of two games apiece matched on 844 and
923 policy rows, including 765 and 835 voluntary choices, with no
recovery. The timings were mixed. The paired GPU job is queued.

### E275 · Check in-progress critic comparisons in either arm order

`python -B bench/neural/rate_progress.py ATTEMPT --controller ATTEMPT/campaign.log --replay SIM --workers 3`
checks the operator's verified generations. Reuse the final comparison's
input and weighting checks. Check seed, prescribed order, increasing
counts, behavior before and after weighting, and the accepted game
transcripts. Focus B starts with the treatment. Use
`bounded_replicates.py` for final scoring once both arms finish.

The first Focus receipts covered two control updates and one focused
update. E266 reproduced 1,296 games, 1,004,390 steps and 513,944
policy rows with zero recoveries. Previous E236 progress fields were
unchanged outside replay, and the completed E209 comparison passed
revalidation.

### E276 · GPU trial of projection on occupied slots

`python -B bench/neural/slots_plan.py --check` verifies the 613-file
package. The pair of native-c2 tapes has 864 games, 749,756 steps and
360,303 policy rows, including three recovered games. Compare stock
with both E272 reductions on both GPUs, reversing cold order, with
two warm repeats. Check graph coverage, behavior digests and peak
PyTorch allocation against the lower of 21 GiB and 90% of device
memory. Use `python -B bench/neural/slots_results.py ATTEMPT`.
CPU preflight covered 2,664 rows in eight real frames, overflow and
dynamic fallback. The GPU comparison follows E274 on the same lease.

### E277 · Fit a pre-action baseline for the actual actor credit

Run `python -B bench/neural/actor_baseline.py NEW_DIR` on E273's
outputs. Fit the existing .8-lambda advantage on the first rotation
by weighted least squares. Weights are the squared logit gradient
norm of the chosen log probability, `1 − 2 p(chosen) + sum(p²)`.
Subtract the fitted quantity from the actor advantage. Rewards, value
targets and bootstraps stay fixed. The coefficients below multiply
the constant, own value and sign-adjusted opposing value minus own
value, with a zero gap until the first opposing prompt.

| Seat | Intercept | Own | Gap | Advantage sign changed |
| --- | ---: | ---: | ---: | ---: |
| Corp | −.008294 | −.004348 | .173980 | 10.79% |
| Runner | −.010177 | −.017201 | .115756 | 13.51% |

Freeze each fit before scoring rotation one. Changes are in summed
squared policy logit gradient before entropy, clipping and optimizer
effects. The own-only and gap-only models are separately fitted.

| Seat | Own only | Gap only | Joint and 95% interval | Joint vs own only |
| --- | ---: | ---: | --- | --- |
| Corp | −0.65% | −3.42% | −3.67% [−5.18, −2.16] | −3.04% [−4.44, −1.64] |
| Runner | −2.23% | −5.97% | −6.70% [−8.88, −4.52] | −4.57% [−6.37, −2.78] |

### E278 · Do the reductions survive cancellation within games?

Run `python -B bench/neural/actor_head_credit.py ATTEMPT --fit NEW_DIR/0000.json --runtime BUN --exe SIM`
on the E243 receipts. The script pins the numerical fit data, local
teacher-free policy and first accepted action transcript of each
seed. The six fits matched the original file-based run exactly.
E266 matched 864 games, 680,471 steps and 347,403 policy rows from
the two opening rotations, before either learner updated. These are
a subset of E279. Both had zero recoveries. A and B share all 432
ordered deck pairs with different random seeds. Report them separately.
Two slots have the same ordered pair as the E195c fit rotation.

Reconstruct FP32 forecasts on the recorded BF16 actions. Differentiate
the final linear policy weight by subtracting the probability-weighted
mean input from the chosen input. Multiply by the advantage. The prompt
column sums squared norms. The game columns first sum vectors within
each game and seat, then take the squared norm. Report relative changes
from the original actor unless the comparison names the own-only fit.

| Seed and seat | Joint by prompt | Joint by game and 95% interval | Joint vs own by game |
| --- | ---: | --- | --- |
| A Corp | −3.63% | −3.88% [−6.34, −1.41] | −2.55% [−4.74, −0.37] |
| B Corp | −3.90% | −3.85% [−5.82, −1.88] | −2.12% [−3.90, −0.33] |
| A Runner | −8.16% | −7.88% [−9.82, −5.94] | −4.16% [−5.88, −2.43] |
| B Runner | −7.52% | −7.57% [−9.95, −5.19] | −5.54% [−7.43, −3.65] |

The effect survived within-game cancellation and the own-only control
for this layer. This second moment omits the shared backbone, the
difference between BF16 and FP32, and the nonlinear effect of PPO
clipping after the first update. A strength test requires independent
learning runs. No controls were exposed to the player or used to pick
actions. Confirmation remains sealed.

### E279 · E270 release replay across two campaigns

Use the E275 progress command with the E270 release. For E236 the
four completed Rate arms reproduced 55,296 games, 44,681,417 steps
and 23,488,310 rows in 124.64 s with four local replay workers.
All 15 previously recovered games passed. The second E243 receipts
reproduced 9,936 games, 7,836,383 steps and 4,067,432 rows in 40.90 s
with three workers, including six recoveries. The initial E275 rounds
were unchanged in both receipts. In all, 65,232 accepted games matched
with no unsupported trajectories, mismatches or regressions. These
local replay timings exclude GPU inference, training and TS checking.

| Focus prefix | Updates | Accepted | Training s | Games/h | Voluntary/s | Rollout s | Credit s | Staging s | PPO s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A control | 12 | 5,184 | 490.02 | 38,085 | 3,777 | 238.04 | 32.49 | 20.79 | 195.72 |
| B focused | 11 | 4,752 | 453.59 | 37,715 | 3,767 | 226.94 | 33.19 | 12.69 | 177.77 |

These simultaneous training windows include verification, recovery,
both passes and saves. Evaluation and upload time are separate.
The two rows use different seeds and arms. Wait for both crossovers
before comparing the effect of focus weighting.

### E280 · Does the frozen baseline help Scratch learn?

Use `python -B bench/neural/paired_plan.py --check` from game/ for the
617-file package. Both launch signatures use exact file bytes.
For reproduction in an isolated tree keep CRLF for jobs.json,
lanes.json and queue_catalogue.py, and LF for queue_pack.py,
queue_native.py, queue_focus.py, queue_paired.py and gpu_load.py.
The builder normalizes the four Python files inside the new overlay
to LF. Keep the original controller files intact on a live queue.
Run the E275 progress reader and the terminal
`bounded_replicates.py ATTEMPT --controller ATTEMPT/campaign.log --json`
with the Paired attempt. These are development trials only. Freeze
the original E243 training environment, including its simulator,
teacher-free compact9 transfer, 3e-6 rate, independent referee,
two passes and 432-game update boundary. Use fresh seeds 379 and 383.
Each arm gets 16 updates per seed. A starts with control, B with
joint. Every candidate plays the full development grid of 144
openings in each seat against Medium, Guarded, Past and Hard.
Keep the Imitation rival frozen and outside all learning.

Both arms count previous opposing prompts during collection. Wait
for all TS adjudication and repairs before computing credit. Disable
speculative overlap for both. Pair the final seat sequences by accepted
deal order, including retries with subset-local indices. Reconstruct
the move order from the two count histories. Check every selected
index and recompute the accepted SHA-256 over the ordered original
observations and moves. Matching moves alone could hide a swap of
repeated prompts. Reject incomplete or ambiguous histories.

In the joint arm only, subtract E277's frozen linear correction from
each voluntary actor advantage after ordinary GAE. Use the stored
pre-action values, including earlier encoded forced prompts. With no
opposing prompt, the gap is zero. Leave forced rows, rewards, policy
inputs, log probabilities, bootstrap estimates, critic returns and
optimizer settings unchanged. Save both ordinary and actual PPO
digests. Check opening equality on the former and on the per-seat
population. Check every update's counts against both PPO passes.
Refuse a mode change on restart.

Two local CPU tests used actual TS verification, the local E270 Rust
release and one update per arm. A tested the first and last deals of
the opening round with control first. B tested them with joint first
using the frozen scripts and the cloud queue wrapper. Omit evaluation
only for these smoke tests. Both arms agreed on all accepted moves,
observations and ordinary credit inputs before the treatment.

| Smoke | Steps | Voluntary | Corp sign changes | Runner sign changes |
| --- | ---: | ---: | ---: | ---: |
| A | 2,763 | 1,474 | 97 / 437 | 110 / 1,037 |
| B | 1,542 | 876 | 23 / 146 | 52 / 730 |

No retries were needed. Reopening both completed B arms preserved
identical ready markers. Separate synthetic tests exercised repairs
and mid-run optimizer restart. The GPU study is queued behind E276.
Decide by paired transfer on fresh openings, by seat, seed and
opponent, and by improvement per unit of training time. A smaller
score second moment alone is insufficient.

### E281 · Third Focus receipts and the per-GPU time budget

Rerun the E275 progress check on generation three. Both previous
prefixes were identical. The E270 release matched 16,416 games,
13,000,421 steps and 6,771,609 policy rows in 42.17 s with three
local replay workers. All eight recovered games matched. Combining
this larger prefix with the disjoint E236 run gives 71,712 games,
57,681,838 steps and 23 recoveries, with no replay failures. Count
the earlier Focus prefixes once.

| Focus arm | Accepted | Training s | Games/h | Voluntary/s |
| --- | ---: | ---: | ---: | ---: |
| A control | 6,912 | 660.72 | 37,661 | 3,794 |
| A focused | 1,728 | 142.43 | 43,675 | 4,208 |
| B focused | 6,912 | 657.07 | 37,870 | 3,806 |
| B control | 864 | 71.60 | 43,439 | 4,308 |

Across these unequal windows the time-weighted rate is 38,580
accepted games per GPU-hour and 3,862 voluntary decisions/s.
The 1,531.83 summed training seconds included 722.21 for rollout
(559.73 native, 137.54 audit, 24.85 recovery), 109.10 for credit,
54.50 for staging, 633.76 for PPO, 1.50 for saving and 10.76 outside
iterations. Intervals exclude evaluation. At 100,000 games/h the
same games have 590.98 seconds available. Both PPO and rollout must
improve even under ideal overlap. Repair alone consumed 1.62%.
These times combine two concurrently active training processes.

The two direct uploads were 530.28 and 588.10 MB. R2 receipts
followed their freezes by 107.15 and 113.36 s, respectively. From
the first freeze to the last receipt was 116.41 s. Training was
already in the second arm on both GPUs. The measured interval includes
operator readback and integrity checks.

### E282 · Recover a historical simulator failure without changing the learner

Focus A finished 16 control and 11 focused updates before E205
reported an empty policy menu in focused/0011. The frame reader then
reported EOF. The network and lease were healthy. The failed schedule
and original action prefixes are preserved separately under
`.neural/parity-e282`. In deal 135, after 288 sampled moves and 681
rules steps, the earlier untag flow still existed with no active
question. It intercepted the Runner's Shelter decision during the
nested install. E226 already checks prompt ownership. E270 accepted
all 106,471 saved choices over the 432 incomplete or completed games.
Both legal responses at that prompt matched the TS menus, projected
tensors and transitions through termination after 805 and 711 steps.
Those continuations test rules and give no evidence about strength.

Kept the same machine, GPU, original source and optimizer. Verified
each existing ready marker and every file hash it named before retry.
Preserved the original logs, failed prefix and previously generated
panels outside the packed results. Rerun the candidate panels with
the original cached controls. The controller can reattach to the
same claim, ordered plan list and asynchronous outbox once its old
process exits. An explicit retry must preserve the assignment and
the original claim and check the failed exit was definitive.

`queue_focus_recovery.py` is limited to this exact failure. It runs
the normal TS retry path with all 432 original ordinals for the
interrupted round, then submits the results to the separate streaming
TS auditor before allowing PPO. No provisional fragment receives
credit. The generation and verification processes for this round
share the TS rules implementation. The offline readers check the
recovery script digest, original failed prefix, schedule and ordinal
manifest. The original timer named native_s measures TS collection
in that one round. Report it separately and exclude that round from
any estimate of Rust throughput. Partial and terminal receipt times
also omit downtime and re-executed panels. A local two-game check
using the first two registrations verified 991 policy rows over
1,933 steps with the independent audit process.

Focus B completed normally. Its 935.30 MB snapshot took 155.53 s
through the verified terminal receipt. Focus B and the last pre-failure
A receipt accounted for 22,464 accepted games, 17,805,619 steps and
9,294,687 policy rows with 13 recovered games. E270 matched them all.
On the B development openings, wins are out of 144 for each opponent.

| Seat | Rival | Full | Converted | Control | Focused | Change in points and paired 95% interval |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| Corp | Medium | 84 | 84 | 83 | 89 | +4.17 [−4.44, +12.78] |
| Corp | Guarded | 101 | 100 | 109 | 108 | −0.69 [−6.65, +5.26] |
| Corp | Past | 77 | 82 | 90 | 92 | +1.39 [−7.87, +10.65] |
| Corp | Hard | 58 | 46 | 47 | 52 | +3.47 [−4.82, +11.76] |
| Runner | Medium | 59 | 68 | 60 | 63 | +2.08 [−6.87, +11.03] |
| Runner | Guarded | 78 | 69 | 83 | 79 | −2.78 [−11.19, +5.63] |
| Runner | Past | 97 | 88 | 95 | 81 | −9.72 [−19.44, −0.003] |
| Runner | Hard | 35 | 38 | 44 | 39 | −3.47 [−11.53, +4.59] |

Against the three transfer opponents the B change was +1.62 points
[−3.42, +6.66] for Corp and −3.47 [−8.65, +1.71] for Runner. Past
accounts for 14 of the 15 net lost Runner wins. Individual intervals
are unadjusted for multiple comparisons. Keep the ordinary objective.

### E283 · Verify the corrected simulator on Linux

Built E270 with Rust 1.97.0, default features, release mode,
x86_64-unknown-linux-musl and rust-lld. The 4,661,520-byte static
binary has SHA-256
`17e05338512b2fdfaa153dab556f92b89502e161d12f7ec6bae88d0950a396bd`.
The build command, source checksums and Linux results are under
`.neural/linux-e283`. In two WSL runs it matched 1,296 accepted
games from the first two E202 rounds and E141 round zero. The
1,018,799 steps comprise 512,824 policy inputs and 505,975 forced
passes. The original wire hashes matched. The E282 continuations
and eight World Tree prefixes also matched their TS comparisons.
The checks use recorded moves and provide no live training rate.

### E284 · Use the corrected build for both upcoming actor arms

Run `python -B bench/neural/paired_plan.py --updated --check` to
verify the replacement. The original E280 package remains available
with `--check` alone. Only the executable differs among the 617
inputs. Only the path passed to `--exe` changes in each command.
All 500 non-Python source and data files in the source subtree
matched the current checkout allowing for line endings. Both arms
retain E280's original seeds, deals, losses, audits and evaluations.
The original unclaimed local waiter was replaced after verifying
its predecessor had yet to start. E284 occupies its slot after E276.
There is no second run of the same training comparison.

### E285 · Select the scored copy that owns a run-start trigger

In Focus A, focused update 0013 deal 268, Rust offered the Corp two
Lightning Laboratory triggers. Choosing the second and spending its
counter updated the first available scored copy. The next trigger
then had no source. Both E205 and E270 reproduced the error. The
active listener now supplies the exact scored slot, including after
a target selection suspends the reaction. The regression covers
both orderings and a run with and without a legal ice target.

The new simulator matched the 487 recorded choices up to the failed
step, including 1,368 menus, tensors and 1,369 states and listener
sets. Four TS continuations covering either trigger first and both
responses to the other trigger finished in 6,698 steps combined.
The original trace ends at the failure. Only the continuations test
what happens later.

Retained all 29 committed updates. `queue_focus_finish.py` binds the
restart to the failed trace and registration schedule. It rechecks
the completed full, direct and control panels against the same
checkpoint identities, options and deals. The original E205 binary
ran the remaining three updates with its rule-rejection fallback
enabled. The rejected game enters ordinary TS recovery and the
separate verifier before credit. The terminal reader checks the
wrapper identity, schedule and hashes of all 15 retained panel
files against `rejections.json`. The controller reattached to the
existing six-study claim. Count both interruptions in operational
elapsed time. Exclude this arm from clean simulator timing comparisons.

### E286 · Roll the scored-copy correction into the next paired study

Built static Linux x86_64 musl and Windows releases. The Linux file
is 4,661,576 bytes, SHA-256
`85ad85b49e1c2f67210d2f636e4aa63c0b26486f2feef5ffc66748aae00f4cde`.
Both releases matched the E283 check on the same 1,296 games,
1,018,799 steps and 512,824 policy rows. Also checked E282 and E285
continuations and the eight World Tree prefixes on both platforms.
Build instructions, source manifest and replay evidence live in
`.neural/linux-e286/`.

From `game/`, run `python -B bench/neural/paired_plan.py --release 286 --check`.
Versions 205 and 283 still verify their own frozen packages.
The new package replaces only the simulator among 617 inputs and
its path in each command. It uses the same two seeds, reversed
orders, learning objectives and audits. Replaced the dormant E284
waiter after checking the preceding Slots plan had no claim.
Only E286 is queued for this comparison.

### E287 · Focusing the value loss failed to improve both seats

Both E243 terminal archives passed `bounded_replicates.py`. Point it
at the Focus attempt and pass `--controller` with its `campaign.log`.
The four arms each trained on 6,912 games from teacher-free Scratch,
using 16 rounds of 432, two PPO epochs and the same compact profile.
Both seeds shared the converted starting weights, with the order of
control and treatment reversed for B. The table uses independent
development openings across seeds and matched openings within each
seed. No evaluation reached the step cap. E282 gives the B breakdown.

| A seat | Rival | Full | Converted | Control | Focused | Change in points and paired 95% interval |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Corp | Medium | 74 | 76 | 82 | 86 | +2.78 [−6.27, +11.83] |
| Corp | Guarded | 105 | 96 | 116 | 116 | 0.00 [−5.79, +5.79] |
| Corp | Past | 77 | 75 | 93 | 92 | −0.69 [−9.44, +8.05] |
| Corp | Hard | 48 | 40 | 53 | 54 | +0.69 [−7.61, +9.00] |
| Runner | Medium | 64 | 66 | 70 | 70 | 0.00 [−9.66, +9.66] |
| Runner | Guarded | 82 | 74 | 86 | 79 | −4.86 [−11.91, +2.19] |
| Runner | Past | 85 | 89 | 85 | 95 | +6.94 [−2.84, +16.73] |
| Runner | Hard | 46 | 41 | 49 | 41 | −5.56 [−13.23, +2.12] |

| Both seeds | Control wins | Focused wins | A change (pp) | B change (pp) | Mean (pp) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Corp vs Hard | 100/288 | 106/288 | +0.69 | +3.47 | +2.08 |
| Runner vs Hard | 93/288 | 80/288 | −5.56 | −3.47 | −4.51 |
| Corp vs Medium, Guarded and Past | 573/864 | 583/864 | +0.69 | +1.62 | +1.16 |
| Runner vs Medium, Guarded and Past | 479/864 | 467/864 | +0.69 | −3.47 | −1.39 |

The A transfer intervals were [−3.55, +4.94] for Corp and
[−4.48, +5.86] for Runner. Each interval conditions on the training
seed. Two seeds are too few to infer a reliable size for the effect.
The Hard changes have opposite signs between seats on both seeds.
Runner also fell against Guarded twice. Keep ordinary value weighting.

The weighting rule touched 25.07% and 24.93% of Corp rows and 48.58%
and 48.71% of Runner rows. For Runner the Brier error on the
downweighted rows was 0.1755 and 0.1770 versus 0.1440 and 0.1452
elsewhere. An almost certain move can still leave the game outcome
uncertain. Only the treatment logged these forecasts, so this
difference cannot measure the effect of reweighting on calibration.

The 935.64 MB A terminal archive took 257.14 s from multipart upload
start through R2 verification. The E248 workers started 36.61 and
38.17 s into that interval. Both were already active for the final
218.97 s. The 32-update receipt checks the full recovery chain.
Storage and verification overlapped the next study. The preceding
evaluation and staging still cost wall time.

#### Check the corrected release on two full campaigns

Run `rate_progress.py` once per attempt with its campaign log,
`--replay .neural/parity-e285/win286.exe --workers 3` and the E236 or E243
attempt directory. Both archives passed the provenance and TS evidence
checks. E236's trial data exactly matched E270. E243 preserved the
previously reported prefix in both arms of both seeds.

| Study | Complete games | Steps | Policy rows | Earlier individual recoveries |
| --- | ---: | ---: | ---: | ---: |
| Rate D and E | 55,296 | 44,681,417 | 23,488,310 | 15 |
| Focus A and B | 27,648 | 21,964,776 | 11,471,434 | 20 |
| Total | 82,944 | 66,646,193 | 34,959,744 | 35 |

No unsupported replay, mismatch or regression. Focused A update
0013 matched all 432 accepted tapes, including its one recovered
game. The separate 432-game TS primary at 0011 also matched.
These are fixed-action replays of previously accepted games. They
exclude aborted prefixes, fresh inference and learning. They cannot
establish complete card coverage or the live failure rate. Keep
independent TS checking in front of every PPO update.

### E288 · Removing PPO sentinel writes saved time in both orders

Run `python -B bench/neural/dual_pair_report.py ATTEMPT --controller
ATTEMPT/campaign.log --load --json` on E248. Both terminal receipts
passed. The seed, workload, parent, simulator, accepted action hashes
and checkpoint tensor storage hashes for all four rounds also matched
E269. Each of the four processes covered the same 1,728 games and
612,965 voluntary decisions, with zero recoveries or disputes. The
two PPO passes and independent verification are included. Report
this as repeated timing on one workload. It adds no independent
strength observations.

| Device and order | PPO s | Process s | Games/h | Voluntary/s | Warm games/h |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0 ordinary first | 64.61 | 158.14 | 39,338 | 3,876 | 42,560 |
| 0 skip second | 57.40 | 144.52 | 43,044 | 4,241 | 45,182 |
| 1 skip first | 57.46 | 150.51 | 41,330 | 4,072 | 44,511 |
| 1 ordinary second | 65.35 | 151.38 | 41,093 | 4,049 | 42,874 |

PPO speedups were 1.126× and 1.137×. Full process speedups were
1.094× and 1.006×. Warm results use the last three iterations.
Pooling the equal game counts over summed device seconds gave
40,196 → 42,170 games per GPU-hour (+4.9%). The spread across
orders justifies a longer matched check. Retain the change as a
candidate for combination with E269 and check the combination
against the faster single intervention. Require the same action,
optimizer and tensor evidence on fresh workloads. Keep ordinary
initialization outside the PPO scope.

The 140 samples covering 275.97 s of overlapping update interiors
put mean GPU busy time at 48.5% and 46.1%. During native play it
was 25.5% and 29.7%, during PPO 87.1% and 83.8%. Both GPUs peaked
at 14,354 MiB. Across those samples the container averaged 14.4
of 30.72 CPU equivalents. Neither measure establishes utilization
of individual compute units. The median inference batch remained
28 rows. Of 5,869 calls, 3,355 held fewer than 64 rows. They
accounted for only 33,172 of 694,124 rows.

At 100,000 games per GPU-hour the budget for 1,728 games is 62.21 s.
The faster treatment averaged 147.52 s. Staging and PPO alone took
62.16 s and everything else took 85.36 s. Accelerating either half
alone cannot reach the target under the same serial schedule.
Measure the pending actor, staging and graph changes independently
before testing overlap. Preserve the rollout policy version, every
audit and both PPO passes.

### E289 · Compare the two PPO changes together against the faster one

E288's larger single speedup sets the control. Compare skipping
deterministic sentinel writes inside PPO with the same change plus
E269's segmented catalogue gradient. Run the control first on GPU 0
and the combination first on GPU 1. Keep the same 1,728 games,
starting parameters, order of moves, graph shapes, credit, two
passes and independent audits. The segmented arm stages selectors
once per rollout. Count that cost. Collection, repair and saving
retain ordinary fill. This test measures timing and equality on the
existing workload. A fresh workload is needed before wider use.

From `game/` use `python -B bench/neural/prefill_plan.py --combined --check`
for the frozen package. Omit `--check` to build it once from E199b.
Of its 614 files, 610 match E248. The E245 catalogue implementation
and worker are unchanged. The remaining two files are the combined
worker and the generated comparison harness.

Both execution orders passed the packaged CPU check. Each arm had
two updates of two games, 2,447 steps and 1,293 voluntary decisions.
Both checkpoints were byte-identical within each pair. Accepted
actions, audit evidence excluding clocks, and all checkpoint tensor
bytes matched E248. A different parent path affected serialized
metadata. Repeating with E248's original parent path matched the
entire checkpoint files. Neither order needed a recovery.

After both receipts run `dual_pair_report.py ATTEMPT --controller
ATTEMPT/campaign.log --json --load`. Report both devices' process,
warm, staging plus PPO and PPO-only ratios from
`no_prefill_over_combined`. The reader also checks the pinned workload,
actions and checkpoint tensor storage from E269 and E288. This
catches common drift even if all four new runs match each other.
Both prior reports including device load reproduced in full.
The preflight and queue entry do not establish a GPU speedup.

### E290 · Start verifying a game before its last decision

The production training interface still submits whole games. In this
offline trial, `incrementalAuditor` retains each Match, both seats'
previous decisions, run history, pending view, step and pass counts,
and rolling digest across consecutive chunks of one deal. Offsets
count policy choices. A prefix only acknowledges its new offset.
Only a sealed terminal can emit a result. Reject gaps, overlaps,
extra choices after a win, premature seals and reuse after any error.
An empty final seal handles the last exact multiple of the chunk
size. This API shares the projection and hashing implementation
with the original whole-game and diagnostic entry points.

From `game/` run Bun 1.4.4 with `--no-env-file --no-install
bench/rust/bench_chunked_audit.ts --games 36 --repeat 2` followed
by `.neural/actor-e272/segment-a/0000.json` through `0003.json`
in order. The benchmark reconstructs the original slot refill
schedule for all four rounds, 1,728 games, 694,124 decisions and
5,869 dispatches. Eligibility is the fraction of decisions whose
choices could already have been sent to the independent verifier.
It does not measure when they were actually checked.

| Submission | Requests | Eligible at 50% | At 75% | At 90% | Warm s | Peak sampled MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Whole game | 1,728 | 6.61% | 27.14% | 55.05% | 49.69 | 278 |
| Every 64 | 11,711 | 42.71% | 69.87% | 87.71% | 49.27 | 282 |
| Every 128 | 6,294 | 30.44% | 63.45% | 86.16% | 47.24 | 277 |

Timing uses 36 stratified games per round. Each of two repetitions
replayed the same 144 games, 116,350 steps and 59,109 choices per
mode. Check every result against the archived deal, winner, counts
and digest. All matched, including interleaved games. Results are
in `.neural/chunks-e290/typed.jsonl`. The individual trials varied
from 4.64 to 8.37 s. No speedup is established. The test excludes
IPC, actor contention, recovery and learning.

Try 128 choices first in a transport experiment. Require bounded
per-referee queues and in-order delivery within a deal, invalidate
unfinished cursors on retirement, and retain whole-game verification
of every replacement. Validate the workload generation at open and
seal. Compare total accepted throughput under concurrent training.
Additional CPU work early in rollout may erase the shorter wait.

### E291 · Verify the rejected paths and resume an interrupted rez

Accepted tapes can hide the original failure. In Focus A focused
0015/382, the replacement diverged at choice 51. Replaying the
original exposed a Nanisivik Grid prompt targeting Envelopment in
Archives. E247 had already corrected the distinction between the
listener and the target. E286 matched the original prefix and its
legal continuation.

The remaining failure among the 20 individual Focus recoveries was
A focused 0008/204. During a breach, Tucana installed and rezzed
Stavka. Rust could not offer the optional sacrifice while another
effect held priority. Use the same interrupted rez frame as other
ice prompts. Release the prompt slots before trashing a card so
a delayed Ob search or installation can ask another rez question.
Preserve the original seat, phase and installed instance. Apply
the strength increase only during an active run, then resume the
pending steal. Keep the separate Mycoweb encounter continuation.

| Original recovery type | Games | Original choices checked | Steps through terminal |
| --- | ---: | ---: | ---: |
| Incomplete provisional tapes | 14 | 4,657 of 4,657 | 17,120 |
| Complete legal disputed tapes | 3 | 1,041 of 1,041 | 2,806 |
| Disputes with a TS-illegal suffix | 3 | 971 of 1,648 | 2,999 |

Use deterministic legal continuations for the 14 truncated tapes
and from the first illegal action in the last three. Those cutoffs
were A focused 0002/204 at step 526, A focused 0015/52 at step 498
and B control 0014/53 at step 668. Only the three unmodified complete
disputes test the original terminal digests. Six additional branches
from the interrupted rez covered choosing, declining and resolving
Ob. The 26 traces totaled 30,881 steps including common prefixes.
Both Windows builds also matched 110 targeted prefixes over 9,643
steps. Evidence and replay commands are under `.neural/gap-e290/`.

The new Windows release matched all 82,944 accepted tapes in E287,
including the 35 individual recoveries, with 66,646,193 steps and
34,959,744 policy rows. No mismatch, unsupported stop or regression.
Replace the executable in E287's replay commands with
`.neural/gap-e290/win291.exe`. The Linux release under
`.neural/linux-e291/` has SHA-256
`32d5f7464e534d9dba6efddc4121a990f29b208c48e1ba74f357b9398c956a84`.
It matched the same 26 completions, the four earlier Focus branches,
eight World Tree prefixes and the E283 set of 1,296 archived games.
Existing jobs keep their locked binaries.

### E292 · First 4,096 games of the longer memory controls

The second verified E253 snapshots cover three 2,048-game blocks
per seed. The most recent completed development panel in each is
at 249,856. Use `recent_replicates.py` to verify the first 1,024
games against the pinned schedule. An independently uploading fork
can finish its backup ahead of its base. Check launch order and
require the terminal base receipt in the same trusted attempt
before interpreting a fork. The upload order alone cannot establish
training order. Rechecked both completed E222 pairs.

For these interim results run `first_panel_e292.py` stored with
the E253 attempt from `game/`. It uses the frozen structure protocol
and verifies the first two blocks through the panel launch, their
rollout hashes, checkpoint files, controls, all 144 paired openings
and both panel reports. It ignores the third block for timing and
strength. Each seed uses fresh development deals. The full v2
baseline uses the ordinary GRU. The additional history is still
pending. This is a comparison against each run's parent.

| Seat and field | E parent → 4,096 | F parent → 4,096 | Combined 4,096 | Matched Hard control |
| --- | ---: | ---: | ---: | ---: |
| Corp vs Hard | 54 → 57 | 59 → 56 | 113/288 | 164/288 |
| Runner vs Hard | 46 → 44 | 42 → 57 | 101/288 | 124/288 |
| Corp vs Medium and Guarded | 205 → 206 | 193 → 200 | 406/576 | 464/576 |
| Runner vs Medium and Guarded | 139 → 163 | 165 → 166 | 329/576 | 392/576 |
| Corp vs Past | 95 → 93 | 94 → 82 | 175/288 | 214/288 |
| Runner vs Past | 92 → 88 | 94 → 98 | 186/288 | 185/288 |

Runner gained 24/288 against Medium and Guarded on E, with paired
95% interval [+1.71, +14.95] points, and 1/288 on F [−5.80, +6.49].
Against Hard the same seat lost 2/144 on E [−10.02, +7.25] and
gained 15/144 on F [+2.29, +18.55]. These are unadjusted intervals
conditional on one seed at an interim look. The larger gains
appeared on different opponents. Avoid choosing a model on them.

The two training envelopes took 319.93 s and 316.57 s excluding
panels. The first panel alone took 120.54 s and 123.43 s up to
the first training launch. Keep these TypeScript full-profile rates
separate from the audited native compact throughput series.
Wait for matched treatments at equal games and compare training cost.

### E293 · Send policy decisions to the independent referee during play

Use `native.py --audit-workers 4 --stream-audit --persistent-audit
--repair-mismatches --joint-recovery --audit-chunk 128` for the
experimental transport. Omit the last option to keep the usual
whole-game queue. The choice of transport is portable when resuming
from a verified update. Preserve the same recovery settings and
learning recipe. Existing plans keep their original inputs.

Count sampled choices, excluding forced passes. A deal stays on the
same child through terminal or retirement, including when Rust runs
two cohorts. Limit each pipe to one active request and its queue to
64 outstanding packets. Keep an immutable copy of the choices sent
and compare it to the complete submitted tape. A completed deal may
need an empty final packet. Require acknowledgements at the exact
offsets and a matching schedule digest and generation. Invalidate the
batch on any missing prefix, malformed response or unsettled cursor.

Only a terminal returns evidence. A divergent cursor remembers the
first mismatch, continues checking the framing and reveals the
disagreement at terminal. Abandon incomplete games explicitly.
Recover both seats together from the original deal, then independently
verify the entire replacement. Check the counts at seal and verify all
results before admitting any trajectory to an optimizer update.

Run `python -B bench/neural/bench_chunk_audit.py --runtime bun
--workers 4 --rate 12000` followed by the four E290 schedules in
order. This uses real persistent pipes, an unpaced warmup per mode
on the first schedule and reversed order on alternating rounds. The
clock for offering work follows cumulative policy rows in slot order
at a synthetic rate. After backpressure it catches up to that clock.
Compare total time including submission stalls. Draining the queues
alone misses the cost of a blocked actor. All games must reproduce
the archived receipts exactly. This replay excludes GPU work.

### E294 · Preserve an empty search's shuffle and its chance sequence

In Rate E higher 0006/127, Secure and Protect paid its cost with
16 cards in R&D and no ice. TypeScript shuffled and advanced the
random draw count from 179 to 194 at step 788. Rust finished the
operation early. The first invalid recorded choice came much later.
Use the same shuffle path as Simulation Reset on an empty search.
Check the no-target, declined and installed cases separately.

E291 reproduced one failure among 15 E236 recovery entries on each
of compact 6 and 9. Two entries used the same opening and actions.
E294 matched all 15 on both profiles, on Windows and Linux. For
each profile the totals were 18,327 legal menus and projections,
18,342 states including terminals, 10,720 automatic passes and
7,607 policy choices. Seven tapes were complete. For five retired
and three invalid tapes retain the recorded prefix and continue
with deterministic legal TS choices. In all, 5,950 choices came
from the originals. The repaired example used 507 original choices
and finished on step 1,369. Re-encoding the same games under compact
9 checks addressing without adding independent openings.

Reproduce from `.neural/gap-e294/` using the archived extraction,
wire and verification scripts. Check both ordinary and listener
audit builds. The Linux executable under `.neural/linux-e294/`
has SHA-256
`d65d97de64ddcb68bbed575bd2836604b7c3e56d22137c992cf9f1edfce7466d`.
The source manifest has SHA-256
`66e3d689ba979c12d1514d3c65f05230314808eca587f13a8406e15cce83583b`.
That build also matched the E291 wire hashes on 1,296 accepted
games covering 512,824 decisions and 1,018,799 steps. Keep the
existing frozen plans intact. These checks address known failures
and a regression sample. Keep the independent verifier active.

### E295 · The 16,384-game Recent controls end close to the parent

Both E253 full v2 reference arms completed on the replacement.
Run `base_terminal_e295.py` from the attempt under `cloud-recent-e253`
with the game directory as the working directory. Verify terminal
receipts, pinned plans, learner metadata, all eight checkpoint
digests, 16 rollout hashes, commands and ordered launch times per
seed. Reconcile the E292 prefix. Compare all five development panels
against identical controls on each seed's 144 paired openings.
The E and F deals differ. Only the reference arms are scored here.

| Wins on E and F combined | Parent | 4,096 | 8,192 | 12,288 | 16,384 | Hard control |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp vs Hard /288 | 113 | 113 | 127 | 117 | 115 | 164 |
| Runner vs Hard /288 | 88 | 101 | 89 | 99 | 91 | 124 |
| Corp vs Medium and Guarded /576 | 398 | 406 | 411 | 415 | 420 | 464 |
| Runner vs Medium and Guarded /576 | 304 | 329 | 299 | 301 | 310 | 392 |
| Corp vs Past /288 | 189 | 175 | 185 | 190 | 191 | 214 |
| Runner vs Past /288 | 186 | 186 | 196 | 182 | 183 | 185 |

| Seat and opponent | E parent → final | Paired 95% change, pp | F parent → final | Paired 95% change, pp |
| --- | ---: | ---: | ---: | ---: |
| Corp vs Hard | 54 → 51 | −11.64 to +7.47 | 59 → 64 | −6.64 to +13.59 |
| Runner vs Hard | 46 → 42 | −12.03 to +6.47 | 42 → 49 | −4.27 to +13.99 |
| Corp vs Medium | 99 → 110 | −1.44 to +16.72 | 94 → 95 | −9.25 to +10.64 |
| Runner vs Medium | 64 → 69 | −6.07 to +13.02 | 78 → 74 | −11.62 to +6.06 |
| Corp vs Guarded | 106 → 107 | −7.83 to +9.22 | 99 → 108 | −2.44 to +14.94 |
| Runner vs Guarded | 75 → 81 | −4.23 to +12.56 | 87 → 86 | −8.77 to +7.39 |
| Corp vs Past | 95 → 94 | −8.30 to +6.91 | 94 → 97 | −8.22 to +12.39 |
| Runner vs Past | 92 → 91 | −9.86 to +8.47 | 94 → 92 | −11.97 to +9.19 |

Endpoint intervals condition on each training seed. Across Medium,
Guarded and Past, Corp gained 11 and 13 wins per 432. Runner gained
10 and lost 7. At 12,288 the Runner change against Medium and Guarded
was +18/288 on E and −21/288 on F. The final changes were +11 and −5.
The intermediate peaks give an optimistic picture of sustained gains.
Keep both complete reference curves for comparison with Recent and
leave confirmation sealed.

Training excluding evaluation took 1,274.26 and 1,272.01 seconds
at 46,288 and 46,369 games per GPU-hour. These use the full TypeScript
profile. Compare compact audited throughput separately. Both GPUs
started their next job 3.10 and 2.37 seconds after the corresponding
base snapshot froze. Direct uploads and operator verification of
the two approximately 231 MB archives finished 47.33 and 49.33
seconds after freezing. Both terminal receipts were checked.

### E296 · Trade recent detail for longer turn coverage at the same state size

A run can generate enough prompts to displace all eight prior
observations in Recent. Test a second selection rule while keeping
the same weights and eight 32-word FP32 records per seat. Keep
the newest four prompts and the last observation of each of the
four latest distinct turn numbers in the older prefix. The newest
older record can share a turn with the recent four. Use the raw
visible turn counter, which advances at Corp start. One turn number
can therefore include both players' turns. Store observations only.
Compute keys and values again under the current parameters.

The standalone `turn_memory.TurnMemory` uses a separate kind so a
future fork must distinguish the selection rule explicitly. It
is outside the current learner registry. To check this module run
`python -B bench/neural/test_turn_memory.py --archive` from `game/`
with the Scratch 245,760 parent and the Heads B/C target tapes.
Use a nonzero readout and compare full histories, blocks of 16 and
individual steps. Test future perturbations, seat isolation and
gradients separately. Across 24 games with 10,663 Corp and 12,461
Runner expanded prompts, FP32 histories matched exactly, the largest
FP32 residual difference was 8.35e−7 and BF16 residuals matched
exactly. These checks use the same recorded actions and contexts.

A single-thread CPU timing of the module alone used six warmups and
30 alternating pairs. Median forward time for 432 single steps rose
from 6.90 to 7.84 ms. Forward and backward on 64 sequences of length
16 rose from 12.24 to 14.32 ms. Other local work was active. Measure
the complete cost on CUDA before deciding whether to scale. The risk
is losing older details within a long run. Compare against ordinary
Recent and the GRU using the same openings and credit rule on fresh
training seeds. Require transfer across both seats. This exercise
does not establish a strength gain.

### E297 · Verify chunked learning and measure the whole queue

On the four E290 rounds all 1,728 games and 694,124 policy choices
per mode reproduced the original TS receipts. The E293 command used
four Bun workers per mode and one unpaced warmup apiece. Raw results
are in `.neural/bench-e293.log`. Time starts after opening each
schedule and includes submission, waiting and final verification.

| Mode | Packets | Submit s | Drain s | Total s |
| --- | ---: | ---: | ---: | ---: |
| Whole | 1,728 | 57.86 | 256.35 | 314.21 |
| Every 128 | 6,294 | 274.65 | 30.68 | 305.34 |

The four paired whole/chunk time ratios were 1.173, 1.011, 0.759
and 1.285. The queues hit backpressure at a synthetic 12,000
choices/s. Of the 225.67 s saved at drain, 216.79 s moved into
submission. The 2.9% pooled throughput difference is small relative
to the variation. Local builds and tests overlapped the comparison.
Retain whole games by default. Try earlier dispatch only in a paired
training comparison that includes actor stalls, independent replay,
recovery, both passes, saving and impact on the second GPU.

Reproduce the CPU learning check from `game/` using
`python -B bench/neural/native.py .neural/e199-2.json OUT` with
the following common arguments.

```text
--exe .neural/gap-e290/win291.exe --runtime bun --audit-workers 2
--stream-audit --repair-mismatches --joint-recovery --run-history
--forced-passes --seed 53 --iterations 2 --parallel 2 --epochs 2
--device cpu --defer-hashes --packed-rollout --batch 1024
--lr 3e-6 --resident --entropy .003 --kl-penalty .2
--persistent-audit --overlap-credit --catalogue-padding
```

Use a single CPU thread, the local frame and board libraries and
`--resumable --transfer --checkpoint .neural/long-f/scratch-245760.pt`
for each fresh arm. Add `--audit-chunk 128` only to the treatment.
Restart a third arm with just the common arguments and `--resume`
pointing to the first chunked checkpoint plus its trusted
`--resume-sha256`. Outputs under `.neural/ipc-e293/` use `stock`,
`prefix` and `resume` respectively.

Across two rounds there were four accepted games, 2,447 steps,
1,454 policy rows, 1,293 voluntary choices and no repairs. Actions
and audit receipts matched E289. Both fresh checkpoints were
byte-identical across modes at each update. Restarting under the
ordinary verifier reproduced all actions and receipts of the second
round. The restarted checkpoint file differed in serialization.
All tensor storage bytes, recursively compared metadata, parameters,
optimizer and restart state matched exactly after loading.

The live E253 comparison separately passed the initial matching
check in `recent_replicates.py`. Use the first treatment receipts
recorded in `first-treatment-e297.json`. The two independent
teacher-free seeds each matched their reference arm on the first
1,024 games' rollout digest, seat counts, rounded Brier errors and
advantage RMS. Wait for treatment panels to assess strength.

### E298 · Compare two memory spans at fixed capacity

#### Recheck the early signal across six seeds

Use `recent_replicates.py ATTEMPT --controller LOG --through 4096`
on E168b, E222 and E253. The reader checks receipts and the full
experiment configuration before selecting a prefix. Require a
subsequent committed block or a terminal receipt in every arm
to avoid racing a panel. Check exact checkpoint population, training
commands, metadata and rollout evidence. At each equal budget
require matching assignments, the same initial rollout and the
same parent, rival, controls and 144 openings. The six seeds use
the same parent, learner and evaluation implementation. E253 is
scheduled to run longer. Use `.neural/turn-e298/six_seeds.py` to
repeat the calculation. The original readout is in `six-seeds.json`.

| Through 4,096 games | Hard control | Parent | GRU | Recent | Recent minus GRU, pp | Across-seed 95% |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp vs Medium and Guarded /1,728 | 1,382 | 1,157 | 1,181 | 1,157 | −1.39 | −5.57 to +2.79 |
| Runner vs Medium and Guarded /1,728 | 1,161 | 954 | 946 | 996 | +2.89 | −1.14 to +6.92 |
| Corp vs Hard /864 | 496 | 359 | 351 | 360 | +1.04 | −3.07 to +5.16 |
| Runner vs Hard /864 | 368 | 294 | 298 | 314 | +1.85 | −1.77 to +5.47 |
| Corp vs Past /864 | 636 | 555 | 556 | 571 | +1.74 | −7.10 to +10.58 |
| Runner vs Past /864 | 571 | 581 | 563 | 566 | +0.35 | −5.50 to +6.19 |

These are exploratory Student t intervals across six paired seed
differences, with five degrees of freedom. Each seed also changes
the development deals. Do not count individual games as independent
training replicates. Runner's six changes against Medium and Guarded
were +27, +14, +7, +5, −5 and +2 wins per 288. Both new Corp arms
lost ground on that field while beating the controls against Past.
The gain against Past alone would give a misleading selection signal.

#### Next comparison

Prepare with `python -B bench/neural/turn_plan.py` from `game/`.
Use `--check` to verify the immutable package. Start from E253,
retaining its TypeScript rules and all registered input weights.
Of 600 files the only changes are the policy, the two memory
modules, the fork validator and the reference fingerprint in the
original training worker. Include both implementations and the
validator in the reference key. Check all three treatments against
the same controls within each development suite. Use seed 607 on
one GPU and 617 on the other. Both lanes run the ordinary GRU,
eight most recent observations and the four recent plus four
turn-based observations in that order, with all three pairwise
comparisons. Each starts independently from teacher-free Scratch
245,760 with its optimizer and trains for 16,384 games. The
comparisons fix the deal streams and opponent lag. Lagged weights
evolve within each treatment. Keep the Imitation rival reserved.

The two memory variants each have 2,624,899 parameters and 448
state words. Use the same projection initialization. A distinct
`turn_memory` fork is required in both checkpoint metadata and
model configuration. Test the full v2 profile only. The parent and
the existing compact experiment keep their original schemas.

The archived CPU smoke in `.neural/turn-smoke-e298/smoke.py`
verified the package, used the local Windows Bun and checked two
games per arm with two PPO passes. All three initial rollouts
matched with 388 voluntary choices and rows from both seats. After
reload each arm trained two more games with 253 choices and
completed a paired development deal against Hard in both seats.
This checks integration and optimizer continuity only.

For the retained queue require the previous E289 claim. The plan
cannot acquire another rental. Verify the first rollouts with
`recent_replicates.py`, then the three pairwise worker reports
with `structure_replicates.py --json --sensitivity` on the same
attempt and campaign log. Assess Medium and Guarded together as
the primary transfer field at equal games and per training hour.
Report Hard, Past, each seat and both seeds separately. Compare
the same endpoints against the parent and account for execution
order when interpreting timings. Keep confirmation sealed.

### E299 · Resume interrupted Runner trash through the shared reaction window

Three archived pairs exposed the same missing operation. Stargate and
The Nihilist can trash cards from R&D. Climactic Showdown can trash
a physical installation. Route each action through the window used
for non-access trash. Move the card to Archives, match and order the
intrinsic and player reactions with the correct sources and first-use
history, then resume the specific interrupted effect after the window
drains. A lethal event ends the game. Installed and deck trash differ
in listener eligibility. In particular, the presence of Ob alone
cannot demand an install prompt. A rezzed Hostile Architecture can
deal damage even when no Runner listener is present.

The E294 build stopped on six original prefixes (482 choices).
In the separate nine-case TypeScript regression suite it stopped
six times on ordering and twice on the Ob guard. The remaining case
silently skipped damage. The new native releases and listener audits
agree with TypeScript on all nine, including two lethal terminals,
727 choices, 736 states and 22 windows. Both orders are exercised.
The full Windows listener suite passes 1,039 cases with 74,802
decisions and 2,667 window matches. All 369 registrations fire
and all 263 measured order pairs have a reverse branch. This is
coverage of those scenarios, not proof over all printed interactions.

The Linux release reproduces E294's 1,296 accepted archive games
(1,018,799 steps, 512,824 policy rows). Both Windows and Linux
reproduce the 15 earlier Rate gaps under each of v6 and v9, with
18,327 steps and 7,607 policy rows per encoding. Default and audit
Rust tests, formatting, Clippy and focused TypeScript checks pass.
Keep existing comparisons on their frozen binaries. Evidence stays
under `.neural/reaction-e298` and `.neural/linux-e299`. Linux
release SHA-256 is
`3570ded587d4991d4e5e474040a57bb02af7ae2456a1b3a575eb666d9706f6e9`.

### E300 · Can sparse menu gradients save a measurable fraction of PPO?

Reconstruct the four E288 rounds with the E294 simulator and seed 53.
The two passes over 1,728 accepted games contain 694,124 policy rows
and 1,408 minibatches. Only 7,316,326 of 60,105,568 allocated source
and destination addresses point to cards. Both channels together
reach 4,743,916 of 160,070,368 allocated board slots (2.96%).
Separate padded FP32 gather gradients at width 192 have a cumulative
nominal size of 248 GB. This describes tensor shapes, not measured
traffic or live VRAM.

In `menu_pointer.py` leave inference alone. For ordinary training
read from the physical board and zero absent results. Backward starts
with one zero board gradient. Only the first occurrence of an address
across source and target writes that slot. Sum duplicate moves in
original order separately per channel, then add the two sums once.
Merging them earlier changed 838 gradient elements in a diagnostic.
Reject incompatible layouts and check the counts of reads and writes
against both epochs of every round.

The retained 4090 image has Torch 2.9.1+cu128 and Triton 3.5.1 but
no host C compiler. The interpreter and ahead-of-time compilation
passed before the ordinary Triton launcher failed to build. Use
Torch's version-specific CUDA module loader with the compiled binary,
checking the launch signature, warp count and zero scratch requirements
before accepting it. No host installs. This path is experimental and
fails closed on unverified versions.

On the 4090 seven synthetic shapes including duplicates, one-sided
moves, empty rows and non-contiguous inputs matched ordinary FP32
values and gradients exactly. Eight recorded menus at 1,024 rows and
width 192 with random board values and upstream gradients matched all
62,914,560 output and 183,435,264 gradient elements on CPU and GPU.
In a short shared-host CUDA event probe alternating order, three
warm repetitions per shape, the sum of the eight mean forward plus
backward times fell from 50.874 to 10.773 ms. The host was serving
other work and timings varied substantially. This is evidence for a
paired run only. Local scripts and shapes stay in `.neural/eff-e298`.

Build with `python -B bench/neural/menu_plan.py`, then recheck with
`--check`. Both CPU orders reproduced E288's two small checkpoint
files. Schedule behind E298 on the retained lease, using launch
`8547d89374d6aa03e02233de705723b11b23779dffa7017c2a1224be4256341b`.
Both arms disable allocation prefill. Reverse their order across
the two GPUs. Each arm runs the original four rounds on the E288
simulator with independent verification and two PPO passes. Require
`dual_pair_report.py ATTEMPT --controller ATTEMPT/campaign.log --load`
to match E269/E288 action sequences and checkpoint tensor bytes,
graph use, credit, actor dispatch and measured shapes. Count cold
startup and compilation as well as warm performance. Do not promote
this change on kernel timing alone.

### E301 · Recent helps Runner more than Corp over 16,384 games

Both E253 Scratch pairs finished the eight scheduled blocks. All
six terminal archives including the two worker comparisons verified.
Run `structure_replicates.py ATTEMPT --controller ATTEMPT/campaign.log
--sensitivity --load --json` and compare all four prefixes with the
E298 reader. The independent recalculation in
`.neural/turn-e298/check301.py` matches every trial, opening count,
opponent, checkpoint and paired delta. No panel caps. Use the same
144 development openings for both arms of a seed and distinct
openings between E and F. Pool only equal budgets. Do not add games
across checkpoints for uncertainty estimates.

| Endpoint wins E + F | Parent | GRU | Recent | Difference E / F | Hard control |
| --- | ---: | ---: | ---: | ---: | ---: |
| Corp vs Hard /288 | 113 | 115 | 121 | +10 / −4 | 164 |
| Runner vs Hard /288 | 88 | 91 | 104 | +13 / 0 | 124 |
| Corp vs Medium /288 | 193 | 205 | 198 | −10 / +3 | 224 |
| Runner vs Medium /288 | 142 | 143 | 149 | +5 / +1 | 182 |
| Corp vs Guarded /288 | 205 | 215 | 203 | −2 / −10 | 240 |
| Runner vs Guarded /288 | 162 | 167 | 182 | +5 / +10 | 210 |
| Corp vs Past /288 | 189 | 191 | 194 | +5 / −2 | 214 |
| Runner vs Past /288 | 186 | 183 | 201 | −1 / +19 | 185 |

Recent minus GRU against Medium and Guarded over successive 4,096
game increments was −16, +6, −19, −19 for Corp and −3, +23, +16,
+21 for Runner per 576. Conditional paired 95% intervals for Corp
at the endpoint were −9.92 to +1.59 pp and −9.14 to +4.28 pp.
Runner intervals were −3.33 to +10.28 and −3.02 to +10.65 pp.
The Runner gain against Hard on E (+9.03 pp, +0.19 to +17.86)
did not repeat on F (0 pp, −10.22 to +10.22). Leave GRU as the
reference. Compare memory span on both new E298 seeds. Avoid
choosing the peak or fitting a seat-specific rule to these deals.

| GPU and arm | Training s | Games/h | Voluntary/s | Rollout s | PPO s |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0 GRU | 1,274.26 | 46,288 | 1,766 | 864.77 | 378.85 |
| 1 GRU | 1,272.01 | 46,369 | 1,798 | 863.12 | 375.34 |
| 0 Recent | 1,251.53 | 47,128 | 1,836 | 807.49 | 408.16 |
| 1 Recent | 1,238.51 | 47,624 | 1,837 | 813.26 | 393.60 |

Training time includes startup and saves, excluding interleaved
development panels and asynchronous transfers. These are full TS
training runs. Both references went first. Tiny kernel checks ran in
selected low-use periods during Recent. Attribute no causal speedup
to the memory. PPO was slower in both cases.

The original load reader spanned the gaps between training blocks,
counting 2,952 seconds of simultaneous work despite at most 2,525
training seconds per GPU. Split blocks at every gap and break CPU
deltas there, including gaps shorter than the polling interval.
Recomputed simultaneous coverage was 1,216 polls over 2,415.90 s.
GPU activity averaged 34.73% and 34.28%, with 15.59 of 30.72 CPU
equivalents. Recalculate older multi-block load reports before
reuse. Training clocks and wins are unaffected. E288's separate
interior measurements reproduced exactly.

### E302 · Reject the compact link reduction on both 4090s

E254 passed the CPU fixtures but failed the frozen CUDA comparison
on both captures. Each logged the ordinary cold result before the
first compact result failed the exact check for model state, AdamW,
metrics and the FP32 probe. No candidate timings qualify. Filtering
the links and flattening the scatter axis can change the grouping
of contributions at repeated destinations. The failed worker
logged no candidate deltas, so the first difference remains unknown.
Keep the ordinary operation. If revisited, record component hashes
and maximum errors before the guard, then isolate forward and backward
with real mixed-precision inputs. Keep the exact gate intact.

The paired controller originally stopped on this result. The
replacement stayed rented and all 36 earlier snapshot receipts and
12 terminal archives were intact. Both exits and failure log hashes
were independently checked. Resume the exact same sequence on the
same devices using the narrow rejection rule in [CLOUD.md](CLOUD.md).
The graph study uses the original dense model and has its own checks.
No E254 completion, weight or recovery generation was published.

The two E253 terminal training archives were 232.44 and 232.47 MB.
Freeze through verified receipt took 54.97 and 55.79 seconds. Both
subsequent comparison jobs started before those uploads completed.
The first E254 timing job preceded the last E253 receipt by 12 s.
Keep checkpoint upload and verification off the GPU scheduling path.

### E303 · Partial PPO graphs leave most of the cost intact

Run `graph_results.py ATTEMPT` over E255. Both E217 captures
reproduced their model, AdamW, metrics and FP32 probe. Each row
is the average of two warm repetitions per device, including
setup for a new round. The two devices used different 432-game
batches and the full two-pass schedule.

| Configuration | GPU 0 s | GPU 1 s | Mean s |
| --- | ---: | ---: | ---: |
| Catalogue padding | 16.242 | 17.098 | 16.670 |
| Shared cast | 16.214 | 16.733 | 16.474 |
| Middle graph | 16.571 | 17.244 | 16.907 |
| Readout graph | 16.580 | 16.975 | 16.777 |
| Both graphs | 16.618 | 17.027 | 16.823 |

Even removing setup entirely brings the two graphs to 16.469 s,
a 1.2% reduction. The entire allowance for a round at 100k/h
is 15.552 s. Preserve the simple implementation and address
the larger costs of simulation, verification and training.

### E304 · Interleave independent learners on a single GPU

Run `memory_phases.py ATTEMPT --verified ATTEMPT/with-load-e301.json`
on E253. Verify archived blocks and use both GPUs' training windows.
The 65,536 scheduled completions include 6,500 exercises. Across
5,036.30 device seconds the pooled rate was 46,846/h and 1,809
voluntary choices/s. Rollout and credit took 3,348.64 s (66.5%),
resident staging and two PPO passes 1,555.95 s (30.9%). Even free
learning would leave about 67,800 games per device hour.

| Phase while both train | GPU 0 polls | GPU 0 active | GPU 1 polls | GPU 1 active |
| --- | ---: | ---: | ---: | ---: |
| Rollout | 703 | 14.2% | 694 | 13.0% |
| PPO | 249 | 87.6% | 260 | 87.2% |
| All training | 1,216 | 34.7% | 1,216 | 34.3% |

The full row includes setup, boundaries and unassigned polls.
Both devices were collecting on 615 interior polls (1,165.68 s),
using 23.26 CPU equivalents, versus 2.25 during 171 simultaneous
PPO polls (279.96 s). Only 33 interior polls saw a mixed pair.
Device activity measures time with a running kernel. It cannot
measure achieved FLOPs or predict the cost of concurrent workloads.

Build and verify with `phase_plan.py` and `phase_plan.py --check`.
The only new file over the 599 E253 inputs is the timing driver.
Replay the first two 1,024-game updates of the GRU controls for
seeds 367 and 373 on each device. Compare serial training to
alternating collection E0, F0, E1, F1. Start an independent rollout
as the previous rollout enters learning. Permit at most one rollout
and one learner per device. Require each seed to finish both passes
and save its own update before collecting again. Retain the same
full TS simulation, two-seat assignments, teacher-free weights,
frozen league and 613 prints. Both modes use a 44% per-process
CUDA allocator limit. The overlapping jobs also release unused
cached blocks after each update. Count that overhead.

Run serial first on GPU 0, overlap first on GPU 1. Use
`phase_results.py ATTEMPT` after both terminal receipts. Require
original rollout hashes, deal schedules, CUDA graph events, PPO
metrics and final tensor storage. Compare both saves including
metadata across modes and devices. Charge both Python launches,
all waits and saves. Treat repeated games exclusively as timing
data. No training checkpoint is promoted by this study.

On CPU, run the packaged driver with `--cpu-smoke` and `--order`
set to each of `serial-first` and `overlap-first`. At four games
per update the paired clocks were 39.550 → 27.034 s and
38.074 → 24.718 s. Both orders produced the same evidence.
These tiny CPU checks exercise the barriers and equivalence gates.

### E305 · Compact actor transfers and a joint zone lookup

Use `actor_results.py ATTEMPT` on E268 and `zone_results.py ATTEMPT`
on E274. The two 432-game actor captures covered 176,688 and
183,615 policy rows. Both matched all required signatures. Compact
transfer reduced input traffic from 2,009.81 to 718.00 MB and
2,108.64 to 763.68 MB. Packing grew by 68 and 54 ms. The warm
actor clocks moved from 5.259 to 5.191 s on GPU 0 and 4.760 to
4.783 s on GPU 1. The joint zone lookup also matched exactly,
taking 17.449 vs 17.488 s and 18.375 vs 18.275 s for two-pass
learning. Neither change saved time consistently. Retain the
original paths.

### E306 · Reject changed projection signatures and repair the handoff

E276 rejected the first comparison on both 4090s in opposite
orders. Graph and fallback counts passed. At least one of the
behavior and history digest, upload volume or readback volume
differed. The first completed mode alone was logged on each
device. No timing qualifies. Keep the unmodified actor. Retain
the two failed logs separately and use the paired rejection rules
in [CLOUD.md](CLOUD.md). No job generated weights.

The original independent successor referenced the last step of
a two-plan sequence. Only the first attempt can return the lease.
Validate the campaign head on admission and during the wait.
Replace unclaimed waiting attempts only after confirming process
ownership and that they have no work. Preserve every plan digest,
the original owner and all evidence. E304 now follows that owner,
then E286, E289, E298 and E300, with the same spending guards.

### E307 · Cache immutable registration bytes in the independent verifier

Cache the two lists separately for each seat and game, using the
first complete TS projection and a frozen registration identity.
Recompute the live board, action order and history at each step.
Restore absolute host, server, actor and target addresses including
the prior action. Hash every byte of the complete original wire
format. The verifier receives no cached input from Rust.

Compare the pre-change and new auditors locally with Bun on the
E272 segment-a and E195c Scratch first schedules. Select the first
144 deals in stride-19 order modulo 432. Interleave the two paths,
reverse the lead each game and repetition, exclude six warmup
games per repetition. Each pass checked 228,451 steps and 119,222
policy choices across 288 games. All digests, winners and counts
matched their archived receipts.

| Two repetitions | Previous s | Cached s | Throughput change |
| --- | ---: | ---: | ---: |
| Compact 6 | 35.079 | 33.314 | +5.3% |
| Compact 9 | 43.461 | 40.394 | +7.6% |
| Pooled | 78.539 | 73.708 | +6.6% |

435 of 576 paired timings improved. Only single-worker verification
was measured. Existing frozen payloads keep their original referee.

### E308 · Remove projection work for forced Continues

The headless verifier asks Match for the current acting seat's
sole Continue key. Require a live game and both manual timing
settings. Derive the public key from the existing generation.
When there is any choice, project the entire view. Keep a single
non-Continue decision in the policy input too. Apply every action
with the ordinary engine, including the same step limit and forced
pass count. The baseline referee and policy wire keep projecting
every window. There is no player-facing timing change.

Replay the E307 deals against the registration-cached verifier
at commit 353fed01. Interleave both arms per deal and reverse
the lead on repetition two. Exclude six disjoint warmups per
profile. Both repetitions matched every archived receipt.

| Two repetitions | Cached s | Skip forced views s | Rows/s gain |
| --- | ---: | ---: | ---: |
| Compact 6 | 31.049 | 24.867 | +24.9% |
| Compact 9 | 33.639 | 27.719 | +21.4% |
| Pooled | 64.688 | 52.587 | +23.0% |

A single local Bun 1.4.4 worker went from 3,686 to 4,534 policy
rows/s. 557 of 576 paired games ran faster. Use the within-run
control because other local work varied. Keep this separate from
the E307 estimate and any future end-to-end result.

A separate replay compared every acting seat and wire key on
228,451 steps. All matched. The optimized path projected 119,222
policy rows and skipped exactly 109,229 singleton Continue views
(70,397 Corp and 38,832 Runner). The opposite seat never received
a key. Local diagnostic drivers are under
`bench/rust/target/continue301/`. Use `bench.ts 144 2` and
`proof.ts 144` with the two schedule stems from E307. The committed
audit tests also compare against the full policy wire.

### E309 · Reserve GPU memory according to the phase

E304 hit its per-process CUDA allocation limit in the PPO readout.
Both trainers requested another 96 MiB with 10.38 GiB allowed.
The serial device still had 12.66 GiB free. The overlapping device
had 6.14 GiB free, with 6.47 GiB used by the other process.
The PyTorch errors reported 4.97 GiB in private pools. Both
attempts ended before comparison. Preserve both logs and count
zero timing or strength evidence. No usable weights were lost.
The attempt under `cloud-phase-e304` remains pinned to 353fed01.

Build a fresh `cloud-phase-e309` with `phase_plan.py` and verify
with `phase_plan.py --check`. Retain the 599 E253 inputs, all
historical digests and the E304 schedule. Both serial and
overlapping arms now allow 37% per actor and 56% for the single
active learner. Lower that limit before signalling a completed
save. Leave at least 7% outside the two PyTorch allocators.
Synchronize and return unused cache blocks during each handoff.
Keep captured graphs across the two collections, then release
them after the final replay counters are recorded. Require the
same rollout, replay counters, AdamW state, model and learning
metrics. The timing reader checks the smaller memory envelope at
the handoff boundaries too. Compare process clocks only after
both terminal receipts and device samples pass `phase_results.py`.

The intervention measures independent jobs sharing each GPU.
It cannot make a dependent learner start before its own update
has finished. Keep the two-pass algorithm, independent rule
checks and checkpoint ancestry intact. Use a separate new plan
to test any benefit with the Rust simulator and E307–308 verifier.

### E310 · Test the independent verifier in complete Rust training

#### Local benchmark

From `game/`, run the following and repeat with `--control reference`.

```sh
bun --no-env-file --no-install bench/rust/audit_speed.ts --workers 1 --repeat 2 --warmup 6 --games 144 --stride 19 --control registrations .neural/actor-e272/segment-a/0000.json .neural/coverage-e195c/scratch/0000.json
```

Both controls project all actions. The registrations control
retains E307, isolating the sole Continue optimization. The
reference control uses uncached policy observations, including
the complete current-links path. The two comparisons overlap in
what they measure. Keep their ratios separate.

| Local control | Compact 6 s | Compact 9 s | Pooled throughput gain |
| --- | ---: | ---: | ---: |
| Registrations | 30.228 → 23.915 | 35.563 → 29.137 | +24.0% |
| Reference | 33.359 → 25.198 | 42.489 → 30.255 | +36.8% |

Each comparison matched all 288 original receipts on both passes.
An independent count on 24 games showed exactly 19,953 projected
views on the registrations path and 10,262 on the optimized one.
The difference equalled the 9,691 singleton Continues. Changing
an archived digest made the benchmark stop.

#### End-to-end comparison

Use `python -B bench/neural/menu_plan.py --referee` and repeat
with `--check`. Building needs the original E248 inputs and
the local Git object for d817edb2. The 614-file payload contains
the original E248 referee and the E308 pair of audit and tensor
modules under separate filenames. Both arms share the same Match
implementation with the new acting-seat method. Only E308 uses
it. Select the referee within the disposable training process,
never from a game or a policy. Use the unchanged E288 learner
with allocation prefill disabled only inside PPO.

Run four 432-game updates in each arm, reversing the order
between devices. Require the same independent verification,
actor, rollout digests, graph activity, credit, optimizer and
two PPO passes. Use `dual_pair_report.py ATTEMPT --controller
ATTEMPT/campaign.log --load --json` on the completed attempt.
Check the TS script hash against the input manifest on every
round and the actions and tensor storage against E269/E288.
Report `no_prefill_over_referee` process and warm ratios,
native and audit waits, peak memory and device activity.
A faster single worker can leave total throughput unchanged
if the actor already hides verification. No new strength
evidence comes from these repetitions.

The two CPU orders used the E297 two-game fixture, seed 53,
two updates, two audit workers, parallelism two, one CPU thread,
the E248 Scratch parent and local E195c executable. The 2,447
steps, 1,293 voluntary choices, action tapes and both checkpoint
files exactly reproduced the original local E288 pair. No
repairs were needed. Rechecking the unmodified E300 package
also reproduced its launch digest.

### E311 · Start replay early without synchronized bursts

On the E286 second receipts, `rate_progress.py ATTEMPT --controller
ATTEMPT/campaign.log` verified 14 control and 13 joint updates across
the two different training seeds. The 11,664 games took 955.05
trainer seconds. Independent replay after collection used 87.60 s.
Removing the entire wait would buy about 10% throughput on this
prefix. Staging and two PPO passes used 531.52 s. This workload
keeps credit after independent replay. Do not interpret the two
different seeds as a treatment comparison.

Add `--staggered-audit` to the E297 chunked training command on the
current sources. The first offer arrives after 128 + (73 × deal mod 81)
choices. The second follows 192 choices later. Choose the shortest
queue at the first actual send. Keep each live cursor on that child.
Decline an optional send with two outstanding requests. Send all
remaining choices at terminal regardless of load. Only verified
terminal results count. Never lose an unchecked prefix on retirement.
This transport remains opt-in and portable across verified restarts.
The two-update CPU check under `.neural/stagger-e311/train` matched
the E297 whole-game controls including both checkpoint files, all
choices and independent receipts byte for byte.

Run E293's `bench_chunk_audit.py` with `--staggered --chunk 128
--runtime bun --rate 12000`, `--workers 7` and then `--workers 4`,
on the first three E290 schedules. Use the E308 verifier in all
arms. Warm each pool once, then rotate the three orders. The clock
includes submission, backpressure, drain and verification. The
original 1,296 complete games and 520,045 choices matched in every
arm. Figures are sums over the three measured rounds.

| Workers | Submission | Packets | Submit s | Drain s | Total s |
| --- | --- | ---: | ---: | ---: | ---: |
| 7 | Whole | 1,296 | 43.34 | 6.79 | 50.13 |
| 7 | Every 128 | 4,717 | 43.34 | 1.34 | 44.68 |
| 7 | Staggered | 2,814 | 43.34 | 4.16 | 47.49 |
| 4 | Whole | 1,296 | 43.34 | 13.54 | 56.88 |
| 4 | Every 128 | 4,717 | 44.43 | 4.48 | 48.91 |
| 4 | Staggered | 2,256 | 43.34 | 8.90 | 52.24 |

The staggered path sent 1,518 and 960 of 1,829 possible prefixes.
Its reduced packet count left more replay at the end. Every 128
won all six comparisons with the whole and staggered paths.
Other local checks overlapped portions of these trials. They
use a synthetic offer rate and exclude real actor contention,
inference and learning. Prefer the fixed size in a future matched
GPU transport trial. Retain ordinary submission in locked plans.

### E312 · Alternate independent Rust collectors and learners

From `game/`, run `python -B bench/neural/interleave_plan.py`, then
repeat with `--check`. Start from the 614 frozen E310 inputs. Add
the unmodified E309 clock helpers and `native_interleave.py`.
Run only in a disposable package. For the CPU test pass
`--cpu-smoke ABSOLUTE_GAME_PATH --order serial-first` to the
packaged driver and repeat with `overlap-first`. Use E310's
two-game workload, CPU simulator and libraries. The CPU check
binds the same historical tensor stores. The relative checkpoint
source differs from E310's absolute CPU source in resume metadata.
Require identical full checkpoint evidence across the new copies.

On each GPU run two separate copies of the four E288 updates
from Scratch 245,760. Repeat with the same copies interleaved.
Use E310's fast independent verifier and retain both epochs,
catalogue padding, credit overlap and disabled PPO prefill.
Reverse mode order on the second 4090. Fixed work repeats the
same 1,728 games and 612,965 voluntary decisions per copy.
Only the order of collections and updates changes. Count all
startup, cache release, synchronization, recovery checks and
both saves per pair of updates. Exclude post-run log analysis.

Before opening each verification round, wait for the other
collector to finish verification and credit. Allow only one
learner through resident staging, both passes and durable save.
The other process may collect during that whole interval.
Do not begin another rollout on the same copy until its own
weights are saved. Each collector has a 26% device allocator
limit. The active learner may use 66%. Leave the remainder
for CUDA contexts and other untracked allocations. Require
memory at each handoff to fit the smaller limit. No panels,
extra rentals or weight promotion.

Both CPU orders reproduced 1,293 voluntary choices per copy
and passed verification. Serial → overlap was 29.78 → 20.45 s
and 29.85 → 21.76 s, including the two Python launches.
These tiny trials measure the protocol on CPU. Use
`interleave_results.py ATTEMPT` for accepted GPU results.
Check both launches and archives, full trainer timelines and
monitor coverage against the frozen plan. The GPU signatures
bind both earlier E288 processes including the complete ordered
schedule, actions, independent receipts, graph use, PPO metrics,
tensor stores and resume metadata. No changed game or update can
contribute a timing win. Queued on the current lease after the
five-plan campaign beginning with E309.

### E313 · Avoid unused challenger observations in compact evaluation

Enable `fastContinues: true` only in a headless manual development
batch with one compact-pass challenger. Consult the acting seat's
existing sole Continue check before constructing that challenger's
normal observation. The original compact policy already bypasses
memory and inference there. Still apply the legal action and count
its step. All other actions, scripted pilots and full Past use their
ordinary views. Exclude search, timing diagnostics, pass features,
side experiments, supervision, control batches and confirmation.

From `game/` with the local frame and board packers, use one CPU
thread, Bun 1.4.4 and the following command.

```sh
python -B bench/neural/panel_continue_bench.py --runtime bun --checkpoint .neural/e223-recent3/0001.pt --past .neural/long-d/imitation-049152.pt --deals links-a-smoke-dev --games 2 --repeat 4
```

On two openings in both seats against four opponents, both sampled
paths matched all 4,328 challenger-game policy rows, selected indices
and outcomes over 12,666 steps. The 14 separately replayed controls
matched on 1,619 rows and 10,502 steps. Four alternating repetitions
of fixed challenger answers on warm workers gave these totals.

| Opponent | Original s | Skip unused view s |
| --- | ---: | ---: |
| Guarded | 2.336 | 2.179 |
| Past | 3.543 | 3.371 |
| Medium | 3.399 | 3.216 |
| Hard | 2.562 | 2.402 |
| Total | 11.840 | 11.167 |

The 5.7% saving covers simulation, binary IPC and hashing on this
small local sample. Part of the test overlapped local checks.
It excludes inference, controls and startup. Keep this experimental
option separate from E298's full observations. No active panel,
control cache, frozen input package or game server changed.

### E314 · Recheck paid breaker strength after reactions

E286, paired-a, joint update 4, deal 145 first diverged at step 595.
The later invalid selection at step 1,029 hid the initial error. Paying
for Rising Tide through Shackleton Grid damaged the Runner. After
Steelskin Scarring resolved, Penrose in the heap had changed the
breaker's strength. The initial pump quote is a limit. Recompute
strength after each paid boost, stop buying boosts when strong enough
and leave the subroutine intact if the limit runs out first. The
paired unit case replaces Penrose with Sure Gamble and checks the
extra credit spent.

The old trajectory retained 602 of 626 selections before the first
illegal one. A deterministic legal suffix finished in a Runner win
after 1,514 steps. The independently accepted replacement remained a
Corp win after 1,045 steps. Verified both against TypeScript, with
2,559 menus and tensors and 2,561 listener comparisons. Only the
originally accepted replacement counts for training.

### E315 · Resolve simultaneous free rez selections by instance

E286, paired-a, control update 7, deal 268 stopped while Lightning
Laboratory rezzed two copies of unique Týr. Resolve uniqueness after
each pick. Look up later selections by physical instance as slots
move. Keep both rez occurrences even when the first copy has moved
to Archives. Rebase the ice position on removal and refresh it at
the end of the run-start reaction window.

The original 654 selections through step 923 now replay. A legal
continuation finished with a Corp win at step 1,234. The accepted
repair still wins as Runner at step 1,418. Also tested both orders
when rezzing two copies at once and both orders with an older active
copy on the attacked server. In that last case the run position
moved from three to two. These six terminal traces matched TypeScript
over 8,628 steps and 8,634 listener comparisons, including repeated
prefixes. Retain explicit stops for an intrinsic rez effect on a
copy already retired within the group or a Brasília boost targeting
such a copy. The referee and recovery path remain required.

The two static x86-64 Linux binaries built from the E315 manifest
`4e0ca4713535c594e2202a537b56c926cc8b2cb333e3ac64f2504613b9340ea7`
matched E299's previous regular and listener results exactly and
passed all four E314–315 cases. Reproduction inputs and logs are
under `.neural/linux-e315/`. SHA-256 for the training binary is
`45cb8465caced455b729757c6dfee97741eff46e47c8bd4b8cf10e66a88a74cd`.
For the listener build it is
`e19f1094e9e05bfa04821e77b5c8a2fd1b44292ec783a34e6aced5c1a9d09a5f`.

On Windows, repeat with `rate_progress.py ATTEMPT --controller
ATTEMPT/campaign.log --replay EXE --workers 5` against both E286
final receipts. All 27,648 accepted games, including both replacements,
matched over 22,003,840 steps and 11,470,250 policy rows. No mismatch
or unsupported step. The 45.46 seconds are fixed-answer native replay
only. Active cloud inputs stayed frozen.

### E316 · Opposing pre-action values did not improve both seats

Both E286 final R2 receipts verified. All eight panels recomputed
exactly. E280's reader had inherited the E243 control fingerprint,
but the packaged arena changed to collect the opposing history.
Recompute the Linux reference from verified inputs before launching.
The three Paired packages share the same new reference. All three
pass `paired_plan.py --release N --check` for N = 205, 283, 286,
and E298 passes `turn_plan.py --check` with the same fingerprint
implementation. Existing archives, references for earlier studies
and caches are unchanged.

From game/ use `python -B bench/neural/bounded_replicates.py ATTEMPT
--controller ATTEMPT/campaign.log --json` with the completed E286
attempt. Each arm trained on 6,912 games per seed from the same
Scratch parent. Both independent first-round rollout and ordinary
credit comparisons matched. Development wins out of 288 games per
opponent per seat follow. Transfer totals the three opponents other
than Hard. No cap adjudications or confirmation deals.

| Seat | Opponent | Control | Joint | Change in points | Seed 379 | Seed 383 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Corp | Medium | 197 | 192 | −1.74 | −2.08 | −1.39 |
| Corp | Guarded | 219 | 227 | +2.78 | +2.08 | +3.47 |
| Corp | Past | 172 | 176 | +1.39 | −1.39 | +4.17 |
| Corp | Transfer | 588 | 595 | +0.81 | −0.46 | +2.08 |
| Corp | Hard | 99 | 113 | +4.86 | +6.25 | +3.47 |
| Runner | Medium | 128 | 124 | −1.39 | −7.64 | +4.86 |
| Runner | Guarded | 145 | 155 | +3.47 | +6.94 | 0.00 |
| Runner | Past | 193 | 171 | −7.64 | −8.33 | −6.94 |
| Runner | Transfer | 466 | 450 | −1.85 | −3.01 | −0.69 |
| Runner | Hard | 86 | 86 | 0.00 | +3.47 | −3.47 |

All per-seed paired 95% intervals include zero. Corp Hard intervals
are [−1.99, +14.49] and [−5.67, +12.62] points. Runner Hard intervals
are [−4.59, +11.53] and [−12.20, +5.25]. For transfer they are
[−6.33, +5.40] and [−2.29, +6.46] as Corp and [−8.32, +2.30] and
[−5.58, +4.19] as Runner. Keep ordinary GAE. The Hard gain as Corp
does not carry over to Runner, and both seeds lost Runner transfer.

The complete trainer clocks total 2,302.87 device-seconds, or
43,221 accepted games/hour and 4,344 voluntary decisions/s per GPU.
The earlier progress clock ended at each final marker, omitting
5.72 seconds of trainer shutdown across the four arms.

| Phase | Device-seconds |
| --- | ---: |
| Rollout with independent checks and repairs | 875.46 |
| Credit | 131.37 |
| Staging | 106.45 |
| Two PPO passes | 1,167.85 |
| Saving | 2.58 |
| Outside updates | 19.17 |

The independent audit tail accounted for 223.73 seconds within
rollout. Even hiding every phase except staging, learning and
saving would leave 19.95 seconds per 432 games, about 77,950
games/hour. Reaching 100,000 requires those phases to fall by
at least 22% to 15.55 seconds with no other exposed time.

The two-second monitor sampled 945 and 922 active job polls.
Mean GPU kernel activity including panels was 35.4% and 35.2%.
Within common training interiors the first 198 samples averaged
50.6% and 53.5%, the next 223 averaged 53.8% and 52.5%.
The two first-to-last active poll intervals (1,888 and 1,842
seconds) give about 26,684 games per device-hour including panels.
This excludes a further 345.57 seconds from the last terminal
freeze until both R2 receipts, with another 65.43 seconds until
the first E309 launch. The isolated controller had to finish
before the next one could claim the worker. Put independent work
inside the same streaming schedule where possible. Only the
journaled freeze and the timed-pair barrier need to block the
next experiment inside a schedule. Keep final upload verification
and the lease guard.

### E317 · Attribute GPU samples to overlap only when both phases ran

The offline E309 and E312 readers now split each device's schedule
at every rollout, collection, learning and save boundary. Report
activity, memory and power separately for rollout alone, learning
alone and simultaneous work under `interiors`. Use the worker's
monotonic clock anchored to its wall clock. Exclude one monitor
interval on each side of a phase boundary, all uncovered time and
idle polls. An interval too short to measure contributes no
samples. Keep gaps out of elapsed sample coverage and verify
whole-process coverage independently. The inclusive time still
counts waiting, staging, startup, synchronization and saving.

Run `python -B bench/neural/phase_results.py ATTEMPT` on E309
or `python -B bench/neural/interleave_results.py ATTEMPT` on E312
after both terminal receipts. A high activity fraction can coincide
with slower phases under contention. Decide by total accepted games
and voluntary choices per wall time at matching training evidence.
No timing copies enter the training lineage.

### E318 · Overlapping independent Scratch updates increased throughput by 34.9%

The E309 experiment passed in both orders on the retained dual 4090
machine. Both final R2 receipts and the shared device monitor verified.
Use the E317 phase reader on the E309 attempt ending in `9cf0`.
Both schedules produced identical deals, actions, graph counters,
PPO metrics, resume metadata and checkpoint tensor bytes including
AdamW. The pinned E253 trajectories and final tensor storage matched
as well. These are timing duplicates. They add no strength evidence.

Each device did the same work twice, including both trainer starts,
collection, credit, two PPO passes per update and local saves. E and F
each made two updates of 1,024. Their first archived E253 base logs
(`scratch-247808.*.log`) match the ordered schedule and rollout hashes
and record 107 + 110 and 102 + 97 practice starts respectively.
Each timing therefore covers 3,680 ordinary games, 416 exercises and
563,858 voluntary decisions. Use the whole elapsed time for both rates.
This uses the original TypeScript learner workload. The Rust path with
independent TypeScript verification has its own E312 measurement.

| 4090 | Schedule | Seconds | All starts/h | Ordinary games/h | Choices/s | GPU active | Polls |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | Serial first | 317.37 | 46,462 | 41,743 | 1,777 | 33.0% | 159 |
| 0 | Overlap second | 230.21 | 64,052 | 57,547 | 2,449 | 48.8% | 115 |
| 1 | Overlap first | 235.88 | 62,514 | 56,165 | 2,390 | 45.6% | 118 |
| 1 | Serial second | 311.37 | 47,357 | 42,547 | 1,811 | 34.5% | 156 |

Throughput rose 37.9% and 32.0%. Pooling device-seconds, ordinary
games rose from 42,141 to 56,847/hour. All starts rose from 46,905
to 63,274/hour and decisions from 1,794 to 2,420/s. Sample-weighted
activity rose from 33.75% to 47.14%. The process results exclude
evaluation, cloud publication and queue handoff. Both devices shared
the host in opposite orders. A sustained all-overlap campaign could
see different CPU contention.

| Schedule and phase | 4090 #0 activity (polls) | 4090 #1 activity (polls) |
| --- | ---: | ---: |
| Serial rollout | 13.8% (97) | 13.1% (94) |
| Serial learner | 83.9% (42) | 84.9% (42) |
| Overlap rollout alone | 15.0% (41) | 10.3% (46) |
| Overlap learner alone | 84.4% (9) | 84.0% (10) |
| Both phases together | 75.7% (47) | 79.1% (45) |

Concurrent work covered 104.80 and 102.18 seconds. Learning slowed
from 99.94 to 128.05 seconds and 97.66 to 126.15 seconds, while
collection still took 202.90 and 208.69 seconds. Peak sampled device
memory rose from 12,928 to 21,397 MiB on each GPU. The main remaining
gap is the time spent collecting alone. Favor this scheduling
direction for independent compatible trainers. Keep the E298 memory
study fixed. Check E310's faster referee and E312's independently
verified Rust interleave before adopting either change in a new
strength experiment.

The last E309 freeze preceded the first E310 launch by 34.00 seconds.
Publication began during that handoff and the small timing receipts
finished before launch. This checks the grouped handoff. It does
not measure transfer overlap with a gigabyte training archive.

### E319 · Faster independent verification in full Rust training

Read both E310 terminal archives with `python -B bench/neural/dual_pair_report.py
ATTEMPT --controller ATTEMPT/campaign.log --json --load`. Each process
accepted 4 × 432 compact-6 games, 612,965 voluntary decisions, no
disputes or replacements. Both orders reproduced the archived training
trajectory. Both arms kept the same PPO allocation settings. The only
intervention was the E308 TypeScript verifier with cached registrations
and the shortcut for a sole Continue.

| 4090 | First arm | Games/h, original → E308 | Decisions/s | Residual audit seconds | Native rollout seconds |
| --- | --- | ---: | ---: | ---: | ---: |
| 0 | Original | 41,868 → 43,161 | 4,125 → 4,253 | 9.15 → 0.40 | 66.13 → 69.54 |
| 1 | E308 | 41,845 → 43,281 | 4,123 → 4,265 | 13.72 → 1.37 | 60.21 → 65.53 |

Pooling device time, residual wait fell 92.3%. Full process throughput
rose **3.26%** from 41,857 to 43,221 games/h per GPU. Process time
includes startup, verification, credit, staging, both PPO passes and
saves. Evaluation and publication are separate. Warm rates rose
45,328 → 46,139 and 44,848 → 46,826. Mean device activity was 48.5%
and 46.0% over 137 joint polls. Both peaks were 14,354 MiB. Most of
the old verifier work already overlapped the actor. The primary rollout
also took longer in both treatment processes. Favor the new verifier
for the next matched study, with no inference about playing strength.

### E320 · Preserve reaction identity when an ice leaves play

Lightning Laboratory can rez two unique copies before opening the
reaction window. Uniqueness can move the first to Archives. Keep its
installation identity for the pending occurrence. Give the public
menu an Archives label only for a visible card and rebase its slot
when Archives changes. Preserve the Lycian Multi-Munition subtype
choice, including all seven options, and the Brasília Grid window
even when the surviving copy can be derezzed. Check Hush and
interrupted resolution in the same sequences.

E315 stopped on ten intrinsic prompts and four Grid cases. All 14
legal games now agree with TypeScript through 20,937 decisions,
ordered menus and tensors and 20,951 listener states. The six earlier
games and two prefixes also agree. Six additional Cloud Eater cases
still reach the explicit guard. Keep those separate under
`.neural/pending-unique-e320/cloud/` for a follow-up. The other
trace inputs and logs are in the parent directory.

Both Linux builds passed the differential cases. SHA-256 pins follow.

- Manifest `dd15f60be546d8e51683a8224fa0d38db61629f7467c83006a8e82b55b581df1`
- Training `0449ecddb7bad7d537b58ed43b6718003db99f3cf8a4b771148a0c005d03e479`
- Listener `24cb386d3e58f6bf841c0b125f9ab952b9d5fb5a1c9ab0d49ba39bd5928e2682`

Repeat the E315 Windows fixed-answer check using the new executable.
All 27,648 accepted E286 games, 22,003,840 steps and 11,470,250
policy rows matched again. This regression set contains the accepted
repairs and cannot establish coverage on unseen games. Both Rust
suites passed (1,090 and 1,093 tests), as did formatting and Clippy.

### E321 · Pack messages by destination for the learner

From `game/`, run the following on CPU, then repeat with iteration 1.

```sh
python -IB bench/neural/inbox_bench.py .neural/native-c2/scratch --iteration 0 --device cpu --exe .neural/progress-e112b.exe --runtime ABSOLUTE_BUN --audit-workers 1 --games 4 --repeat 2
```

Compact each destination's incoming routes in original order, preserve
zero rows and use a matching backward operation. The two full native C2
archives gave 864 verified games including three repairs and 360,303
rows. Selectors retained 28.83% and 30.28% of route slots. They used
49.9 and 54.4 MB with 0.493 and 0.547 s of host work per update before
transfer. All 12 small CPU comparisons agreed on two epochs of metrics,
model, fresh or restored AdamW state and FP32 probe. Example warm
times fell 9.421 → 8.856 and 9.158 → 8.572 seconds. Small runs varied.

Six real layouts also agreed over 34,124,544 random payload elements
per precision (FP32 and BF16) including the E254 CPU layout. That
earlier approach passed CPU checks and failed on CUDA. Require exact
CUDA values and gradients first. Demand more than 1.4–1.5 ms saved
per minibatch to pay for staging alone before a full leased trial.

### E322 · Front-load learning after conversion to compact observations

The faster constant rate gained 13, 15, 14, 10 and 7 Runner wins on
Medium and Guarded at the compact-6 midpoint across E116, E230 and
E264 (726 vs 667 of 1,440, +4.10 points). On the two longer runs
the arms tied at 288/576 after 13,824 games. E316's compact-9
Runner went 288 → 258 → 273 from full parent through conversion to
trained control against Medium and Guarded, but 172 → 162 → 193
against Past. Test whether a faster start followed by the ordinary
rate helps recover independent transfer. This pair cannot distinguish
the switch from a constant higher rate at the endpoint.

Use `python -B bench/neural/boost_plan.py --check` to validate the
618-file package derived from E286. Both arms start from the same
teacher-free 245,760-game Scratch parent and use E320, E308, the same
613 registrations, two PPO epochs and deterministic algorithms.
Disable allocation fill only inside each epoch and restore it before
the next rollout. Use seeds 389 and 397 with reversed arm order and
matched deals within each pair. Run 32 × 432 games per arm per seed,
55,296 in total.

| Arm | Updates 1–16 | Updates 17–32 |
| --- | ---: | ---: |
| Control | 0.000003 | 0.000003 |
| Boost | 0.000010 | 0.000003 |

Use the global round after a restart. Apply the rate after lazy AdamW
restore and reset the nominal rate on epoch exit. Read each round's
`timing.effective_lr`, since the arm header records the base rate.
Two CPU pilots on the old and new simulator and referee pairs swapped
arm order on seed 389 and used two updates of two games. Actions,
credit, PPO and checkpoint tensor storage agreed across pilots
(582/794 decisions control, 582/538 boost). The interrupted schedule
fixture also recovered the same checkpoints, metrics and choices on
both sides of the switch. These checks do not pass the 432-game
evidence gate.

Commit both endpoints before scoring their pinned midpoints. Compare
the full and directly converted models and both arms after 16 and 32
rounds, on 144 matched development openings per seat per rival per
seed with cached independent controls. Use `rate_progress.py` for
accepted updates and `bounded_replicates.py ATTEMPT --controller
ATTEMPT/campaign.log --json` for the final paired curve. Prioritize
Medium and Guarded by seat, check for regressions on both sides,
and report Past and Hard separately. Include the cost of conversion
and wall time. Keep confirmation sealed.

### E323 · Segmented catalogue gradients save less time across the whole process

Use the E319 report command on both completed E289 archives. Each
arm again matched the E269/E288 trajectory through four updates,
1,728 accepted games and 612,965 voluntary decisions with no repairs
or disputes. Both arms already skip allocation fill during PPO.
Add the segmented catalogue gradient in the treatment only.

| 4090 | First arm | Process games/h | PPO seconds | Staging seconds | Warm games/h |
| --- | --- | ---: | ---: | ---: | ---: |
| 0 | Control | 40,161 → 40,349 | 57.50 → 52.76 | 4.99 → 6.24 | 42,940 → 43,086 |
| 1 | Combined | 39,822 → 41,074 | 56.79 → 52.13 | 5.07 → 6.78 | 42,760 → 43,729 |

PPO ran 1.09× as fast on both devices. Including staging, that
became 1.059× and 1.050× across updates and 1.037× and 1.018× warm.
Pooling process time gives 39,991 → 40,708 games/h per GPU (+1.79%).
Mean device activity was 42.6% and 42.8%. Keep the simpler PPO path
for E322. E319 and E323 used separate runs. Their gains cannot be
added. Neither reaches 100,000 accepted games/h per GPU.

Both E289 jobs began 7–13 seconds before the last E310 backup
receipts. Both E298 memory jobs began 5–7 seconds before the last
E289 receipt. The queue moved on while publication finished.
These were small benchmark archives.

### E324 · Write each observation once for CPU staging

From `game/` with CUDA disabled, set `OMP_NUM_THREADS`,
`MKL_NUM_THREADS` and `TRACE7_POLICY_THREADS` to 1. Repeat for
`0001.json`.

```sh
python -IB bench/neural/page_bench.py .neural/actor-e272/segment-a/0000.json --exe .neural/progress-e112b.exe --repeat 2
```

Keep valid observations in a single int16 allocation with alignment
gaps. Every menu begins on a 288-word boundary. This allows 32-word
board and 36-word menu views to share storage. Keep the actor packer
and original seat order. Index only the credited rows after recovery.
On a device the entire storage would have to transfer once before
creating views. Uploading both views separately would double the cost.

The replay matched 864 games, 682,407 steps, 348,293 observation rows
and 308,326 voluntary decisions. Check the recorded rows, GAE, behavior
digest, logical board and menu contents, metadata and samples from two
shuffled passes. Test replacement of one deal separately. Neither
rotation needed a repair. Both layouts used the same synthetic scores
and histories. Exclude transport, inference, verification and PPO.

| Rotation | Stage seconds | CPU pack, record, credit and stage seconds | Extra upload |
| --- | ---: | ---: | ---: |
| 0 | 0.841 → 0.143 | 3.304 → 2.599 | 98.7 MB |
| 1 | 0.954 → 0.153 | 3.540 → 3.081 | 100.7 MB |

Each row uses the medians from control, page, page, control. A repeat
of rotation 0 after simplifying the offset expression and ordering the
sampled batches gave 3.366 → 2.526 s. The first two medians imply
about 0.58 s saved per rotation before extra transfer. This alone
does not justify a GPU trial. Keep the prototype out of training.

### E325 · Fire a retired Cloud Eater without changing the survivor

An archived Cloud Eater still enters the shared rez window in the
original order. Its turn marker cannot affect a later encounter from
Archives. The next move clears it. Do not set the marker on the copy
still on the server. Exercise Brasília Grid before and after the live
copy's reaction and check suppression by Hush. Retain the rejection
for an unrecognized printed rez effect and for unsupported nested
removals.

Use `verify.py` and `summarize.py` under
`.neural/pending-unique-e325/` with the new listener build. The
six E320 stops now agree through 8,993 decisions. Across the old and
new cases, excluding one duplicate tape, TypeScript and Rust agreed
on 46,292 menus and tensors and 46,325 state and listener checks in
31 complete games and two prefixes. The Rust suites passed 1,091
and 1,094 tests including the new ordering regression. Both Clippy
runs and scoped formatting passed. E322 remains pinned to E320 with
the existing independent verification and recovery path.

Windows release replay of E286 using E315's command also passed all
27,648 accepted games, 22,003,840 steps and 11,470,250 policy rows
with zero stops, disagreements or regressions. The replay took 44.16 s
on five workers. This excludes inference and PPO. The executable
SHA-256 was `c03cdf7565738543a119db5462892a2545378cb96f28eb1f2c428b0acdeff481`.

### E326 · How much time must the actor recover?

On the first three committed E298 control blocks per GPU, use the
second verified backup from the attempt ending in `e286` under
`cloud-turn-e298`. Read the six 1,024-start updates in the
247808, 249856 and 251904 training logs. Count ordinary finishes,
exclude practice from the numerator, sum the first PPO pass's choice
counts and use both passes in elapsed time. These are TypeScript
iteration clocks excluding process launches, panels and publication.

| 4090 | Ordinary | Practice | Voluntary | Elapsed s | Read s | PPO s | Ordinary/h |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 5,532 | 612 | 843,087 | 473.35 | 235.55 | 141.46 | 42,073 |
| 1 | 5,554 | 590 | 850,882 | 468.46 | 238.16 | 137.25 | 42,681 |

The read metric includes waiting, simulation and decoding. It
accounts for 49.8% and 50.8% of elapsed training time. Leave this
paired memory comparison unchanged.

Separately, consider the E319 Rust measurements. At 100,000 games/h
each process has 62.208 seconds per 1,728 games in steady state.
Rollout including residual verification plus credit took 78.71 and
76.81 seconds. Staging, both PPO passes and saves took 62.15 and
63.90. With exactly one actor and one learner in flight, unlimited
independent updates, no startup, no drain and no contention, the
longer phase would limit throughput to 79,036 and 80,986 games/h.
These are conditional calculations. E312 measures the actual schedule.
Even in that ideal case the collectors need 1.27× and 1.23× their
measured rate, and GPU 1's learner still needs 1.03×. Account for
slowdowns during overlap before sizing further changes.

E322 was selected after E312 and staged as a 2,062,664-byte input
delta against E286. The worker reproduced the full 125,060,699-byte
archive. The previous memory, menu and interleave jobs retain their
own input hashes and share the same supervised lease deadline.
Before admitting more output, retire only worker duplicates from
completed jobs. For E236 and E286, check pinned plan selections,
terminal journals, local archive and per-step hashes, live R2
completion markers, object sizes and ETags, job exits and inactive
slots. Recheck files against the worker markers under each freeze
lock. The 176 intermediate worker copies freed 5,507,777,152 bytes.
Midpoints and endpoints remain on the worker and all generations in
the four verified terminal archives remain recoverable.

### E327 · Avoid repeated allocation and subtype parsing in Rust

Append little-endian words without zeroing the destination first.
Cache the printed barrier, code gate and sentry flags by visible print.
Dynamic subtypes still take precedence. Neither change alters what
the player can see. This build is separate from the locked experiments.

Replay Paired A blocks 0004 and 0007 from E286 with pre-recorded
inputs, 432 deals each. The old and new executables emitted identical
streams (1,141,477,082 and 1,209,202,176 bytes, 355,838 decisions total)
and matched the archived deal receipts with one and four threads.
Time with output discarded, excluding Python decoding and inference.
Windows one-thread medians fell from 1.024 to 0.891 and from 1.023 to
0.934 seconds. All 14 pairs improved. Four-thread medians fell from
0.341 to 0.335 and 0.382 to 0.360 seconds, with 12 of 14 faster.
Replaying both full E286 archives with the E315 procedure checked
27,648 accepted games, 22,003,840 steps and 11,470,250 decisions,
including two recoveries. No disputes or early stops.

### E328 · Does recent memory help especially on longer games?

Run `python -B bench/neural/transfer_probe.py --json` with NumPy.
Use the six paired 4,096-game Recent and GRU seeds from E168b,
E222 and E253. Split openings by the median step count of the
independent Hard control within opponent, seat and seed. Split ties
fractionally. This avoids conditioning on when the candidate ended
its own game. As a sensitivity check, classify the same openings by
the other independent opponent's control. Intervals use the six
paired seed differences and Student's t with five degrees of freedom.
These are exploratory development comparisons.

Against Medium and Guarded, Corp went from 1,181 to 1,157 wins out
of 1,728 and Runner from 946 to 996. Recent minus GRU in percentage
points on short and long openings, then long minus short with 95%
intervals, gave the following results.

| Seat | Short | Long | Difference | Other opponent's split |
| --- | ---: | ---: | ---: | ---: |
| Corp | −0.52 | −2.26 | −1.74 [−7.97, +4.49] | +1.16 [−7.17, +9.49] |
| Runner | +1.39 | +4.40 | +3.01 [−4.62, +10.63] | −2.78 [−11.64, +6.09] |

Runner's long minus short estimates against Hard and Past were
+4.63 [−2.84, +12.10] and −0.23 [−9.51, +9.05]. At 16,384 games
on seeds E and F, the independent opponents gave 420 to 401 Corp
wins in 576 games (21 fewer points wins, two more flatlines) and
310 to 331 Runner wins (30 fewer opposing scores, nine more
flatlines). The Runner difference fell from +4.86 to +0.35 when
switching splits. Duration mixes opponent behaviour, decks and
openings. This evidence does not justify a duration curriculum.
No G/H results or confirmation deals entered this analysis.

### E329 · Can preparing credit in parallel hide the cost of hashing?

Run `python -IB bench/neural/credit_bench.py` on E272 segment A
blocks 0000 and 0001 with `--exe .neural/progress-e112b.exe --repeat 3`.
Set OMP_NUM_THREADS, MKL_NUM_THREADS and TRACE7_POLICY_THREADS to
one. Replay fixed choices with synthetic policy statistics and history.
Both implementations matched the digest on 348,293 rows including
308,326 voluntary choices. Stock and threaded times were 0.857 and
0.808 seconds, then 0.888 and 0.860 seconds. The mean saving was
39 ms. Isolated hashing took 0.575 and 0.598 seconds over 1.117 and
1.146 GB. The digest starts with the outcome, so computing this same
digest must wait for the last result. Leave training unchanged.

### E330 · Compare ways to move large simulator responses

Build both `bench/rust/Cargo.toml` and `bench/rust/bridge/Cargo.toml`
using `cargo build --release --offline --locked --manifest-path PATH`.
The separate library exposes a synchronous benchmark callback. The
borrowed buffer is valid only during that call. Keep it out of training
because a native failure would also bring down the Python process.

Use six policy threads and `python -IB bench/neural/bridge_bench.py`
on E272 segment A blocks 0000 through 0003 with `--exe EXE --library LIB
--repeat 2`. The Windows callback matched all 1,728 archived deals and
the dispatch order. Wall time was 13.66 s by pipe and 12.53 s in
process, with individual speed ratios 0.97, 1.13, 1.13 and 1.15.
The library stays loaded. Process launch contributes to these times.

On Ubuntu under WSL compare E327's 0004 and 0007 tapes with
`--wire-sha256 HASH --repeat 4` and either `--library LIB` or
`--alternative large-pipe` or `--alternative socket`. Alternate order
within each pair. Verify the whole response on every run. Output hashes
were `011e3b2596f97d5d54edf85bd400afceb6c415645c8192bda9225c778e914a65`
and `17e83f08a7da5e0881c2993f66bae6b31bff4e3bca7cfe2287b336867d0f2aaf`.

| Transport | 0004 speed relative to pipe | 0007 |
| --- | ---: | ---: |
| In-process callback | 1.666× | 1.766× |
| 1 MiB pipe | 1.341× | 1.316× |
| Anonymous Unix socket with 1 MiB requested send buffer | 1.554× | 1.503× |

These timings include simulation, communication and hashing. They
exclude inference, independent verification and learning. Background
CPU load varied between experiments. The socket keeps the Rust
worker isolated and merits a paired GPU test.

### E331 · Test the socket on the two-GPU training path

`python -B bench/neural/menu_plan.py --socket --check` pins the E310
compact-6 actor and fast independent verifier. Only the shadow-policy
response channel changes. Record the installed buffer size. Keep the
same policy, training inputs, six actor threads, 384 slots, 12 audit
workers and both PPO passes. Each GPU runs both modes in opposite
orders, four blocks of 432 games per mode. Compare digests, actions,
graph use, recovery, updates and checkpoints before interpreting time.
Use `dual_pair_report.py ATTEMPT --controller ATTEMPT/campaign.log
--json --load` on the completed pair.

With the actual pinned Linux executable and wrapper on E272 segment A,
both paths matched all 1,728 deal receipts, 694,124 action rows, batch
boundaries and full wire hashes. The kernel reported a 2 MiB buffer.
Fixed-action replay with per-deal and full-stream hashing took 11.11 s
by pipe and 8.25 s by socket. This preflight cannot predict the gain
under simultaneous GPU training and verification.

### E332 · GRU controls on independent G and H openings

Both E298 Scratch controls started at 245,760 games. Seeds 607 and
617 each completed 16,384 scheduled starts and five development
panels without hitting the step cap. At the endpoint each seat had
288 paired games per opponent across the two seeds.

| Rival | Corp parent → control | Runner parent → control |
| --- | ---: | ---: |
| Hard | 126 → 127 | 97 → 101 |
| Medium | 184 → 172 | 156 → 146 |
| Guarded | 200 → 201 | 179 → 170 |
| Past | 179 → 186 | 198 → 192 |

Against the three transfer rivals, Corp went from 563 to 559 of 864
and Runner from 533 to 508. Paired changes in percentage points on
G and H were −1.85 [−6.75, +3.04] and +0.93 [−4.65, +6.50] as Corp,
−4.17 [−9.39, +1.06] and −1.62 [−6.54, +3.30] as Runner. Runner
transfer fell on both seeds at all four checkpoints. The individual
95% intervals all include zero. Wait for matched memory arms before
drawing conclusions about the architecture.

The two trainers used 2,563.26 device seconds including 1,763.14 for
rollout and credit and 739.29 for PPO. This gives 1,760 voluntary
choices/s and 46,021 starts per GPU-hour. Of 32,768 starts, 3,257
were exercises. Counting ordinary games only gives 41,447/h.
These rates exclude evaluation and backup. The next two learners
started within four seconds of freezing the controls while their
verified uploads finished in the background.

### E333 · Send both registered lists once per deal

On the Rust shadow stream only, `TRACE7_WIRE_LISTS=1` selects an
alternative header. Send both complete public registrations on the
first observation of a deal. Compare every encoded prefix with those
registrations before omitting it on later observations. Keep all
live rows including identities, counters, links and menu positions.
Reconstruct the original bytes before the normal validation, per-deal
hash, seat memory and training paths. Release the cached prefix at
the terminal record. This experiment leaves replay, split cohorts,
the in-process bridge, ordinary policy and TypeScript unchanged.
E322's builder takes its original reader from 8815c05f. The E312,
E322 and E331 packaged inputs and launch digests still verify.

Use six policy threads. For Ubuntu under WSL, run the following for
each E327 action tape with the whole-stream hashes listed in E330.

```sh
python3 -IB bench/neural/lists_bench.py TAPE.json --exe EXE --wire-sha256 HASH --sockets --repeat 4
```

Rotate all four orders. Every trial rebuilds and hashes the canonical
frame, including headers, terminals and dispatch order. Across 864
games and 355,838 action rows the two streams matched exactly. The
bytes per sweep fell from 2,350,679,258 to 1,393,051,162 (−40.7%).
The results below are seconds. The first two rows give medians and
the last sums all eight runs of each configuration.

| Tape | Pipe | Pipe with reuse | Socket | Socket with reuse |
| --- | ---: | ---: | ---: | ---: |
| 0004 | 2.276 | 1.936 | 1.458 | 1.602 |
| 0007 | 2.477 | 2.287 | 1.669 | 1.837 |
| Total | 18.768 | 16.836 | 12.508 | 13.714 |

On Windows repeat the E272 segment A workloads 0000 through 0003
using the same script with `--exe EXE --repeat 2` and a CPU PyTorch
interpreter. This uses the training reader and verifies archived
TypeScript digests and outcomes, as well as batch order. All 1,728
games and 694,124 rows matched. Pipe time fell from 16.099 to
15.874 seconds overall, with two of the four blocks slower.

Some local checks ran concurrently. These are fixed-action CPU
replays. Reuse helped Linux pipes but added 9.6% to total socket
time. Keep the original full rows for E331. Spend the next GPU
comparison on the socket alone and leave list reuse disabled.

### E334 · Share the first Corp reveal across effects

Use Hyoubu's turn history for searches, installed cards, grip
reveals and Expend payments. A blanked first reveal consumes that
occurrence. A declined or empty reveal does not. Expend pays its
cost before gaining the credit. Tucana attempts to rez before
revealing the installed ice if that attempt fails.

The 19 selected legal Open games under `bench/rust/target/e334/full`
include both choices of optional searches, an identity blanked by
Direct Access and three distinct Expend effects. The baseline finished
4, stopped at guards on 9 and disagreed on credits in 6. With the
repair all 19 matched the independent TypeScript games through
terminal, including 8,781 menus and compact-9 tensors, 8,800 states
and listener boundaries and 2,154 chance samples. This selected
suite says little about the frequency in self-play. Additional
Tucana costs and Wave shuffles during earlier R&D accesses retain
their existing restrictions.

Both Rust test configurations passed, 1,099 default and 1,102 with
listener audit. Both passed Clippy with tests and denied warnings.
To repeat locally, use the listener preload with the E334
`complete.ts` cases, then run the listener build's `verify` on
each resulting JSONL. Existing GPU packages retain their original
executables.

### E335 · Recheck Runner transfer by opposing family

Use the local CPU scripts `read.py`, `compact.py` and `holdout.py`
under `.neural/generalization-e335` on the verified GRU controls.
These use only development panels. Across A–H, after 4,096 games
Runner went from 1,289 to 1,265 wins against Medium and Guarded
in 2,304 games. The eight paired seed differences average −1.04
percentage points [−4.46, +2.38] at 95%.

For E–H, at the parent and each 4,096-game interval, the same
count was 639, 648, 616, 620 and 626 of 1,152. At the endpoint
161 new wins offset 174 lost wins. Dropping any one own or
opposing family still gives −2.37 to −0.38 points. Grouping the
openings into thirds by opposing family difficulty measured only
at the A–D parent, E–H went from 144, 218, 277 to 153, 207, 266
of 384 from hardest to easiest. Of 171 early gains, 86 survived
through the endpoint. In 446 openings the outcome flipped at least
twice. The common parent, stochastic outcomes and exploratory splits
preclude a claim of forgetting.

### E336 · Count distinct matchups before changing rotation

Generate E322's `boost-a` and `boost-b` schedules with Bun and
`bench/rust/policy_probe.ts --seed SEED --rounds 32 --shards 1 --shard 0`.
The registration pairs are identical across seeds. Training and
chance draws differ. Group by identity and sorted card lists using
`.neural/matchup-e336/coverage.py`. Within each round keep 161
Standard, 269 Open and two lesson starts. As a counterfactual
shuffle only the Runner lists within each format and round.

In 5,152 Standard games the schedule had 5,152 distinct list
pairs versus 4,609 shuffled, and 425 versus 386 identity pairs.
For 8,608 Open games the counts were 8,603 versus 8,400 and
434 versus 439. This gives no strong reason to prefer that
shuffle. The experiment measures variety, without training.

### E337 · Compare seat-specific critic horizons

Replay the 288 E195c games at indices [144, 432) of permutation
17 with the CPU scripts `probe.py` and `summary.py` under
`.neural/horizon-e337`. Check the original TypeScript trajectories
and frozen FP32 behavior. Keep actor lambda at .8 for both seats
and Corp critic lambda at .95. The 29,241 Corp and 69,013 Runner
voluntary decisions imply different elapsed times per decision.
At a common game instant the average remaining horizons suggest
a Runner critic lambda of .98078 [.97926, .98215].

Using .98 in place of .95 reduced the mean absolute difference in
terminal coefficients from .16536 to .12742. The paired change
was −.03795 [−.05097, −.02470] in a 5,000-draw game bootstrap,
improving 214 of 288 games. This raised Runner critic target MSE
against frozen predictions from .04227 to .09234 and pre-tanh
critic derivative RMS by a factor of 1.489 [1.470, 1.508].
These are output derivatives. They cannot establish a gain in
strength or a network gradient norm. Isolate this from changes
to actor credit or training speed.

### E338 · Spend the same number of updates on fewer recurrent blocks

[Ataraxos](https://arxiv.org/pdf/2511.07312) describes filtering on
advantage magnitude. Here the aim is to reduce the work per update
while preserving the original full-minibatch gradient in expectation
before gradient clipping. Keep full self-play, replay, repair, credit,
resident staging, original shuffle, shape buckets, minibatch count and
two epochs. Leave full PPO as the default.

In `native.py`, use the compact-9-pass Scratch recipe with streamed
audits and `--block-sample uniform` or `--block-sample priority`.
Compute the Euclidean norm over each block's chosen-logit proxy
`A(1-p)` for voluntary actions and critic output derivative
`.5(V-y)(1-V²)` for all rows. Use the original behavior throughout.
Pair high with low scores within each full minibatch. Choose one
whole block uniformly or in proportion to score, bounding either
probability to [.2, .8]. Keep the odd middle block. Draw afresh
per pass with a separate stream keyed by training seed, iteration
and epoch. Preserve hidden states and following-state targets.
Weight all losses by inverse inclusion probability and use the original
full-batch denominators. Clipping, parameter drift and AdamW can
still change the learning trajectory.

Report the actual steps and choices seen by each pass. The nested
`block_sample` receipt binds the complete population, selected
blocks, order and weights. Do not use the full-coverage study
readers for partial-epoch results. The exhaustive CPU gradient
test includes padding, forced actions, entropy, KL and mechanics.

From `game/`, with CPU PyTorch and Bun on PATH, run
`python -IB bench/neural/block_probe.py .neural/coverage-e195c/scratch`.
Rebuild the 432 archived games and FP32 behavior. Estimate the
variance for the final policy projection by integrating over both
alternatives within each pair. Average over 32 separate partitions
per seat in groups of 64 recurrent blocks of length 16.

| Seat | Steps | Voluntary | Blocks | Priority / uniform error variance | Expected voluntary coverage |
| --- | ---: | ---: | ---: | ---: | ---: |
| Corp | 49,576 | 43,468 | 3,303 | .391 | 49.8% |
| Runner | 118,950 | 104,796 | 7,639 | .429 | 49.9% |

For positions with at least 80 voluntary decisions left, coverage
fell to 42.0% and 48.0%. For the last ten it was 53.9% and 55.5%.
This proxy omits the rest of the network, real mixed-seat batch
shapes, other losses, optimization and subsequent updates.

The local `.neural/block-e338/pilot.py` test compared two four-game
updates per arm. All 24 games passed independent verification with
no replacements. The opening 1,499 choices and behavior matched.
Full PPO saw 1,679 rows twice, uniform saw 858 and 837, priority
870 and 870. Repeating priority's second update after restoring
the first reproduced the final weights, optimizer and metadata
exactly. Measure GPU time and matched development strength before
using either mode for further training.

### E339 · Compare recent memory on four longer development runs

Run `python -IB .neural/turn-e298/progress-g-h/pooled339.py` with
NumPy. Recheck paired E–H archives after 16,384 games, including
E301. Each seat and rival has 576 fresh development games across
the four seeds. Compare Recent with the GRU control on identical
openings and schedules. Intervals use four paired differences
and Student's t with three degrees of freedom.

| Seat and rivals | GRU wins | Recent wins | Change in points [95% interval] |
| --- | ---: | ---: | ---: |
| Corp Hard | 242 | 238 | −0.69 [−17.26, +15.87] |
| Corp Medium and Guarded | 793 | 786 | −0.61 [−5.70, +4.48] |
| Corp Medium, Guarded and Past | 1,170 | 1,172 | +0.12 [−3.62, +3.85] |
| Runner Hard | 192 | 207 | +2.60 [−4.29, +9.50] |
| Runner Medium and Guarded | 626 | 668 | +3.65 [+2.05, +5.24] |
| Runner Medium, Guarded and Past | 1,001 | 1,059 | +3.36 [−1.07, +7.78] |

Runner gained 10, 11, 14 and 7 wins on Medium and Guarded across
E–H. Against Medium, Guarded and Past individually the four seeds
added 18, 24 and 16 wins. Corp gained 8, lost 15 and gained 9.
These exploratory intervals have no multiplicity correction.
No evidence here establishes gains on both seats against Hard.
The Turn comparison and the independent confirmation remain separate.

### E340 · Submit the complete actor batch before Python row decoding

Rechecking E301's four terminal archives with `training_phases.py`
puts 1,906 of 2,432 joint training device polls inside an identifiable
phase after trimming two seconds at boundaries. Across both GPUs,
activity averaged 13.64% in rollout (1,397 polls) and 87.41% in
learning (509). Of the sampled inactive fraction within those
classified polls, 94.96% came from rollout. These are whole-device
activity samples. They do not measure SM occupancy or FLOPs.
E319's separate Rust evidence also places the gap in collection.
During 41 simultaneous collection polls, GPU 0 and 1 averaged
27.68% and 25.71% versus 86.39% and 86.76% during 38 PPO polls.

Build `bench/rust/frame_pack.rs` as described in `frame_pack.py`.
Use `--early-frame PATH` with a trusted local library for a single
packed Rust shadow stream with streaming verification. Once the
whole body is present, validate and pack it in Rust. Issue inference
before Python finishes decoding the rows. Check the exact deal, seat,
pilot and bytes of every row in order before accepting the result.
Use the same single batch, pre-action history, policy draws, hashing
and TypeScript checks. Keep ordinary recovery. Abort on any
disagreement. The host library path stays outside portable state.

The arena reports launch and packing time inside `read_s`.
`early_pack_s` is included in `early_submit_s`, which also covers
enqueueing the model. On CPU this includes actual inference.
Use end-to-end time to compare the two modes.

Run `python -IB .neural/early-e340b/pilot.py` with CPU PyTorch and
Bun on PATH. On two four-game compact-9 updates the 2,701 voluntary
choices, behavior, referee evidence apart from timings, PPO and both
complete checkpoint states matched. No recoveries. On these tiny
synchronous batches the two collection times summed to 4.70 versus
5.23 seconds. CPU cannot overlap the model this way.

### E341 · Measure early launch on both 4090s

From `game/` on Ubuntu under WSL build the packer with
`rustc --edition 2024 --crate-type cdylib -O -C codegen-units=1 --out-dir .neural/linux-e341 bench/rust/frame_pack.rs`.
Use Rust 1.97.1. Run `python -B bench/neural/menu_plan.py --early`
and repeat with `--check`. The plan pins the Linux library, both
orders, E288 actor inputs and E310 faster TypeScript verifier.
Only the primary treatment uses early launch. Both modes count
CUDA graph captures since the previous dispatch so an earlier
capture cannot disappear from the measurements.

Run `.neural/early-e340b/preflight.py` locally with CPU PyTorch,
`frame_pack.dll` and the E272 segment A tapes. All 1,728 games
matched the archived TypeScript digests and outcomes. Both packers
agreed byte for byte on all 5,869 batches, 694,124 policy rows and
7,647,482,856 padded bytes including seat addresses. The Rust packing
calls took 0.943 s and Python packing took 1.443 s across this
single Windows sweep. Both ran on the same frames in fixed order
under other local load. This excludes GPU execution and cannot
predict an end-to-end saving.

The packaged CPU preflight (`.neural/early-e340b/paired.py`) used E312's tiny workload in both
orders. All four processes agreed on 1,293 voluntary choices in
four games with both PPO passes. Each treatment launched all 1,089
batches early. On the retained worker run four rounds of 432 games
per arm in opposite orders on the two devices, after E331.
Use `dual_pair_report.py ATTEMPT --controller ATTEMPT/campaign.log --json --load`
to check identical work and report throughput. Bind the active
referee, transfer counts, graph activity, decisions, metrics and
checkpoint state before interpreting differences. Do not use this
timing repetition as playing-strength evidence.

### E342 · Attribute GPU activity to each timing arm

Use `dual_pair_report.py ATTEMPT --controller ATTEMPT/campaign.log
--load --json`. For each entry in `load.runs`, `activity` reports
the same device during the training window, the native collector
and PPO. Require both devices in measured training commands, trim
one polling interval at the boundaries and keep the slot assignment
from the monitor. Count an ambiguous phase only in the overall
training sample. Exclude gaps between processes. Preserve empty
phase groups with zero observations and no mean. Reconcile the
per-run counts against each slot's combined sample.

Rereading both E310 archives reproduced the original E319 report
after removing the new activity fields. The table gives whole-device
activity in percent, pooled by poll within each mode. Each device
ran the opposite order. Collection here excludes remaining verification
and credit. The training window excludes launch and shutdown.

| Mode | Training (polls) | Native (polls) | PPO (polls) |
| --- | ---: | ---: | ---: |
| Original referee | 45.20 (137) | 27.07 (45) | 87.38 (40) |
| Faster referee | 49.23 (137) | 25.39 (51) | 85.54 (41) |

Training activity rose on both devices, 45.62 to 51.28 and 44.78
to 47.16. Different amounts of time in each phase can change the
overall mean even when neither phase improves individually. Keep
E319's accepted process throughput as the primary outcome.

For E341, the exact Linux simulator and library in the pinned
archive also passed the independent WSL replay in
`.neural/linux-e341/paired.py`. All four SHA-256 digests of the
seat addresses and padded tensors match the Windows replay, with
identical per-game referee digests and outcomes. This covers 1,728
games and 1,359,688 steps. The paired 4090 comparison remains
queued after E331 on the retained worker.

### E343 · Resume interrupted Corp installations after reactions

Reanimation Protocol and Tucana now retain the physical installation
through the shared install reactions, including A Teia, then price
the rez using current credits. Taking the Grid payout enabled a
Karuna rez where drawing left it unrezzed. Mercia moves only the
surviving original. Ablative Barrier can resume an installation
during approach. Unmodeled additional costs and breach contexts
remain guarded.

Among 20 constructed Open games, 17ff78f7 matched two controls,
stopped explicitly in ten and silently skipped eight Tucana menus.
All 20 now match TypeScript through terminal, covering 9,387 menus
and compact-9 tensors, 9,407 states and listener checks, and 2,001
chance samples. Nine adjacent suites matched 196/196 prefixes and
18,583 decisions. These cases probe known edges and cannot estimate
population failure rates. The locked GPU comparisons retain their
original engine.

From `game/`, run `cargo test --offline --locked --manifest-path
bench/rust/Cargo.toml --features listener-audit teia`. In the retained
local evidence directory `bench/rust/target/e343`, compare
`baseline.json` and `fixed.json`. Replay each `full/<case>.jsonl`
using `audit.exe verify` or `before.exe verify`. To regenerate the
cases from `game/`, run

```
bun --no-env-file --no-install --preload ./bench/rust/listener_preload.ts bench/rust/target/e343/probe.ts r r-skip r-central rg rg-draw rg-trash t t-central t-skip tg tg-draw tg-costly ts ts-skip tm m m-trash m-skip b b-skip
```

Use the same Bun flags on `known.ts` for the adjacent suites.
Both modes passed formatting, Clippy with warnings denied and
all 1,102 default and 1,105 listener-audit tests.

### E344 · Test recurrent block sampling on matched development games

Use `python -B bench/neural/sample_plan.py` from `game/` with the
retained E322 inputs, then repeat with `--check`. The plan locks
620 files. It retains the E322 policy inputs and simulator. Each
of Scratch seeds 419 and 431 starts three independent runs from
the same conversion. Use the usual fixed 3e-6 rate, 16 rounds of
432 audited games and two PPO passes. Compare full coverage with
E338 uniform and priority sampling, 41,472 training games in total.
Reverse order on the second GPU. Uniform always runs second, so
timing by position remains a possible confound.

Require matching first rollout, recovery, credit, training deals
and registered lists. Compare priority to uniform as well as both
to full PPO. The evaluation uses the same four fixed controls within
each seed, both seats and 144 development deals per opponent.
Read the predetermined midpoint and endpoint at 3,456 and 6,912
games. No confirmation data are involved. Use
`python -B bench/neural/sample_replicates.py ATTEMPT --controller
ATTEMPT/campaign.log --json` on terminal archives. Report all three
paired contrasts, intervals within each seed, the range over seeds,
Hard separately, and changes since direct conversion per 1,000 games
and per full training hour at the endpoint.

The sampled reader keeps the accepted action tapes as the source
of total rows. It checks the population and the smaller selected
subset separately. Selection receipts alone cannot reconstruct
the draws. Sampled entropy, clipping and KL summarize selected rows.
A CPU rehearsal ran the priority-first plan for two rounds of two
games per arm, including all panels and ten recorded contrasts.
Each sampled arm restored from the first ready marker and reproduced
the second batch's actions, behavior, losses, sampling receipts and
complete model and optimizer file byte for byte. Audit clocks vary.
This checks restart mechanics only. Keep both full passes as default
pending evidence on quality and cost.

### E345 · Longer turn history did not consistently improve transfer

Read E298 with `structure_replicates.py ATTEMPT --controller
ATTEMPT/campaign.log --json --sensitivity --load`. G and H each used
16,384 starts per arm. Counts combine two independent 144-opening
development panels. No capped outcomes occurred.

| Seat | Opponents | Games | GRU | Recent | Turn |
| --- | --- | ---: | ---: | ---: | ---: |
| Corp | Medium and Guarded | 576 | 373 | 385 | 386 |
| Corp | Past | 288 | 186 | 192 | 195 |
| Corp | Hard | 288 | 127 | 117 | 122 |
| Runner | Medium and Guarded | 576 | 316 | 337 | 311 |
| Runner | Past | 288 | 192 | 190 | 198 |
| Runner | Hard | 288 | 101 | 103 | 119 |

Against Hard, Runner gained 6.25 points over GRU, with individual
paired 95% intervals of −4.86 to +14.58 and −1.84 to +17.12.
Against Medium, Guarded and Past combined, Runner gained one win
over GRU and lost 18 relative to Recent. Corp gained 22 over GRU
there and lost five against Hard. Keep the longer span experimental.

The two devices averaged 34.98% and 33.90% activity over 1,848
simultaneous training polls. Across 48 blocks, rollout used
5,124 of 7,493 update seconds (68.4%) and PPO used 2,290 (30.6%).
The 98,304 starts include 9,771 practice starts. Compare the
throughput target on independently verified full games separately.

### E346 · Sparse menu gradients reduce PPO cost on both devices

Use E342's reader on the completed E300 attempt. Both GPUs ran
both modes in opposite order. Each mode repeated the same 1,728
verified games, 612,965 voluntary choices and two passes per update
on each device, with no repairs. All four checkpoint hashes matched
between modes and devices. These repetitions measure compute only.

| Mode | GPU 0 games/h | GPU 1 games/h | Pooled games/GPU-hour | Choices/s | PPO s summed |
| --- | ---: | ---: | ---: | ---: | ---: |
| No prefill | 42,262 | 46,181 | 44,135 | 4,349 | 118.88 |
| Sparse menu | 47,779 | 43,841 | 45,725 | 4,506 | 106.58 |

Total process time fell from 281.90 to 272.09 GPU-seconds.
PPO fell 10.35%, but overall throughput improved only 3.60%.
The warm comparison excluding first updates was 47,599 to
49,691 games/GPU-hour. Collection used 110.50 and 110.14 seconds
in aggregate. Host variation across the two slots was substantial.

Mean training activity actually fell from 49.74% to 46.59%
(126 polls per mode). Native collection averaged 30.00% and
31.62% on 34 and 39 polls. PPO averaged 84.93% and 82.64% on
40 and 36. Shortening a busy phase can reduce average activity.
Use verified throughput and repeat with the faster verifier before
changing the default. The version-specific sparse kernel remains
an opt-in experiment.

### E347 · Overlap and reference serialization on the two 4090s

E312 finished both schedules on both devices. Each repeated the same
1,728-game, 612,965-choice trajectory twice per schedule. Both jobs
exited 1 on the final comparison. Preserve these runs as **rejected**.
The controller records the error and both original log hashes. It
requires a disposable pair with no outputs, no recovery records,
no pending backups and the exact recognized failure. It never marks
a failed trial complete. After the monitor drained, E322 took over
the same healthy machine.

Reproduce the separate diagnostic with
`python -B bench/neural/interleave_results.py E312_ATTEMPT
--diagnose-against E310_ATTEMPT` from `game/`. The original
success reader still requires its original receipts. All eight
runs match the original schedule, action, graph, referee, loss
and ordered tensor evidence. All eight also match one another
on the serialized checkpoint signature. Only the comparison
against the older serialization failed.

E310 used a command-line device name. E312's in-process command
uses the literal `cuda`, shared with the RNG key. The protocol 2
pickle encodes the second occurrence as a reference. Independently
start with each of the two verified E310 archives. Reproduce the
original signature for every arm, inspect the opcodes, substitute
that single shared reference and shift the later memo indices
in memory. Do not execute the pickle. This predicts the exact
observed complete signature for both schedules on both 4090s.
No tensors, training inputs or logical metadata values change.

| GPU | Order | Serial → overlap games/h | Serial → overlap mean activity | Change |
| --- | --- | ---: | ---: | ---: |
| 0 | Serial first | 47,069 → 64,227 | 53.34% → 73.48% | +36.45% |
| 1 | Overlap first | 47,614 → 64,076 | 51.79% → 72.77% | +34.57% |

Across 262 serial and 194 overlapping polls the means were 52.57%
and 73.12%. Peak device memory rose from 13,372 to 17,471 MiB.
These are whole-device polls. E345's 35% comes from a different
training recipe. The matched timing diagnostic rose from 47,340
to 64,152 games/GPU-hour and from 4,665 to 6,321 voluntary choices/s.
All repeated work is excluded from the unique training count.
The schedule changes neither on-policy freshness nor audit coverage.

Across both slots, wall time fell from 525.63 to 387.88 GPU-seconds.
Concurrent work hid 245.49 s. Collector time increased from 247.06
to 284.41 s and learning from 264.69 to 341.83 s. There were only
0.05 seconds between successive learner windows in the overlapping
trials. Do not open another collector earlier on this evidence.
At these measured phase costs, eliminating all idle time would
still cap the alternating schedule at about 72,795 games/GPU-hour.
To reach 100,000 for 6,912 games the total allowance is 248.83
GPU-seconds. Even assuming perfect overlap, learning needs to take
at least 27.2% less time and collection at least 12.5% less.
Measure faster PPO under concurrent load.

### E348 · Run independent Scratch streams on each device

From `game/`, run `python -B bench/neural/duplex_plan.py` followed
by `--check` on the existing E344 package. Both devices use the
same pinned Scratch 245,760 conversion and compact-9 control
settings. Use four fresh chance streams and policy seeds 457/461
and 463/467, with identical ordered registered deck pairs covering
all 613 prints per round. Each learner independently plays four
rounds of 432 games with two full passes, for 6,912 new games in
the pilot. No imitation targets, shared rollout buffers, policy
lag, tactical overrides or development scores enter training.

Each device has a separate pair of interpreters. Allow one collector
and one learner at a time. Release the next collector after the
current audit, repairs and credit. Release the next learner only
after the preceding optimizer and model have a durable ready marker.
The allocator caps remain 26% per collecting process and 66% for
the one learning process. Keep both streams in one recoverable job.
Revalidate both prefixes before either starts. Only the first lane
may be ahead by one commit. A new invocation starts with empty
coordination files and never reuses a prior timing window.

CPU smoke used both orders in separate disposable copies of the
package. Add `--smoke` to the first `queue_duplex.py` command with
the local simulator path, then also add `--serial` in the other
copy. The two learners took 1,593 and 1,171 voluntary decisions
over four games each. There were no repairs. All four updates
reproduced the serial action tapes, rollouts, losses and checkpoint
bytes. The coordinator measured 28.47 s serial and 18.98 s overlapping
with 6.94 s of concurrent phases. Tiny CPU timings validate the
protocol and cannot establish useful GPU throughput.

Read both terminal archives with `python -B bench/neural/duplex_results.py
ATTEMPT`. Require distinct initial trajectories and endpoints, full
ordered workload evidence, verified repairs and both passes. Check
the four phase boundaries against each commit and the sampled GPU
windows. Count both streams once per coordinator clock, including
process starts, waits, verification, learning, saves and child exit.
Conversion and archiving are separate. A resumed run can retain
learning progress but does not qualify for this speed comparison.
The pilot is queued behind E344. Confirmation stays sealed.

### E349 · Measure ordered menu gradients under concurrent load

Repeat E312 with overlap and the same fast independent verifier in
both arms. Change only E300's sparse ordered training gradients.
Run the two orders on opposite GPUs. Before any GPU measurement pin
the exact serialized signature predicted in E347, alongside the
original tensors, PPO losses, audit and action signatures. Require
the previously measured E300 menu population on every experimental
pass. No diagnostic substitution can satisfy this comparison.

Build or recheck from `game/` with
`python -B bench/neural/overlap_menu_plan.py [--check]`.
The resulting 618 inputs were verified on the retained worker and
queued after E348. Use `python -B bench/neural/overlap_menu_results.py
ATTEMPT` after both jobs finish. Invalid timing or training evidence
fails the trial. A recognized checkpoint comparison failure can only
clear a disposable job with no outputs, recovery or backups.

In the isolated CPU package use `overlap_menu.py --order control-first
--cpu-smoke GAME` and repeat with `menu-first`, where GAME is the
absolute checkout game directory. Each arm replayed the same 1,293
choices twice. All eight proofs matched. CPU times in execution order
were 20.62 / 20.42 s and 19.96 / 21.75 s. Treat these as protocol
checks. The repeated workload contributes no new training games.

### E350 · Resume interrupted root installs during a breach

Rust now preserves the exact installed copy, origin and enclosing
install when a card enters the root of the server under breach.
The Runner makes the CR 7.4.6a decision before either side's install
triggers. The optional prompt reveals neither a new card ID nor a
focus target. Send a Message into Ablative Barrier now uses the
ordinary HQ departure and install paths. This also covers a Grid draw
adding an eligible card before the next random HQ access.

On 36 constructed Open games the E343 binary stopped at 12 A Teia
guards and seven HQ multiaccess guards and returned 13 different
menus involving Tucana or Vaporframe. Four controls passed. E350
matched all 36 through terminal, including both trigger orders and
Shelter. The oracle compared 17,297 menus and compact-9 tensors,
17,333 states and listener checks, and 3,496 random samples.
All 20 E343 regression games also passed. These targeted counts
do not estimate failure frequency in ordinary play.

From `game/bench/rust` run the breach tests in
`src/run/breach_cards.rs` and the full default and listener-audit
suites. Both modes passed formatting and Clippy with 1,104 and
1,107 tests respectively. The reaction suite matched all 1,039
cases over 74,802 steps and exercised all 369 registrations.
Local scripted deals and comparison reports are retained under
`target/e350`. Recheck each `full/*.jsonl` with
`target/e350/audit-final.exe verify`. Existing queued packages
retain their sealed simulators.

### E351 · Estimate how long the outcome influences Runner values

Reconstruct E286 paired-a control rounds 0, 8 and 15 for seed 379
using the model before each update. Run `bench/neural/runner_horizon.py`
with `--archive` pointing to that paired-a archive,
`--exe .neural/reaction-e298/win299.exe`, `--runtime` pointing to Bun
and `--out` pointing to a fresh directory. All 1,296 games matched
their archived TypeScript audit digests and endpoints. All fixed
trajectory FP32 actor advantages stayed identical.

There were 130,100 Corp and 337,458 Runner voluntary decisions.
The ratio was 2.594 [2.525, 2.662]. Matching the remaining decision
horizon implied Runner value λ of .98284. Moving from .95 to .98
reduced the game-mean absolute terminal coefficient gap from .17389
to .12227, a change of −.05162 [−.05707, −.04620]. It fell in 1,040
games. Runner MSE against the frozen values rose from .05249 to
.11386 and 13.99% of residuals changed sign.

The pre-tanh output derivative RMS ratio was 1.473 with equal game
weight. Its reciprocal was .67891 [.67090, .68678]. Pooling the
387,565 Runner value rows gave .65869 [.65479, .66277]. The former
rounded to .68 restores equal-game RMS to 1.002× but leaves pooled
RMS at 1.032× and mean absolute derivative at 1.122×. E353 uses .66
because PPO computes the loss over valid rows. This gives 1.002×
pooled RMS and .972× equal-game RMS. Neither predicts the shared
gradient or optimizer step. Intervals are 5,000 paired whole-game
resamples within three blocks of one seed. In ten CPU pairs with
reversed orders, median credit time was .10615 vs .10595 s, excluding
the cost of calculating both sets of targets and staging weights.

### E352 · Merge board gradients only where moves need them

Start from the byte-checked E300 model. Read source and destination
through local pointers. Read the previous action once per observation
instead of multiplying a one-hot mask by the board. Preserve BF16
rounding at the old matrix product. Copy the live attention gradient
once, add the previous action gradient, then add the two ordered menu
sums together. Never mutate the attention slice. Test shared targets,
empty rows and cancellations that reveal changes of summation order.

Run `python -B bench/neural/board_adjoint.py .neural/actor-e272/segment-a
--exe .neural/gap-e294/win294.exe` with CUDA disabled and one policy
thread. The four accepted tapes contain 1,728 games, 694,124 observations
and 1,440,032 allocated recurrent steps across 1,408 minibatches.
Of 160,070,368 allocated board slots, 4,743,916 were menu destinations
and 1,433,120 held a prior. There were no collisions on these tapes,
so their union is 3.86%. Counting nominal FP32 reads and writes for
the merge alone gives 864.182 GB for E300 and 255.356 GB for a fused
implementation. These figures exclude other operations, caches and
the CPU reference's sparse work buffers. They do not measure bus traffic.

On two real deals the stock, menu and joint CPU graphs agreed on
outputs, pre- and post-clip gradients and AdamW state across both
FP32 passes. BF16 covered selected 32-row batches from both seats,
including tails. A full-size CPU BF16 pass was stopped for cost.
Also compare hostile overlapping menu and prior fixtures in both
precisions. There is no change to inference.

### E353 · Test longer Runner credit without changing action credit

Add `--runner-critic LAMBDA WEIGHT` to the ordinary compact-9
teacher-free Scratch run with streaming audits, forced passes,
resident training, no prefill and two full passes. The three settings
are `.95 1`, `.98 1` and `.98 .66`. Keep both actor decays at .8
and Corp value decay at .95. Keep the original denominator for the
weighted value loss. The scaled Runner coefficient is .165. Reject
mixed credit treatments, changed resume settings and any change in
actor advantages on a fixed rollout. Bind both the original behavior
and actual targets and weights to the record. Pin the earlier trainer
for E344 and E348 so their sealed packages remain reproducible.

For a CPU smoke use the two E348 lane commands with the new trainer
and each setting in a fresh directory. In each arm both learners
completed two rounds of two games. All 24 games passed independent
verification without repairs. The reference reproduced E348's four
sets of losses, model tensors and AdamW state exactly. Across the
three arms, initial actions, trajectories and original behavior were
identical within each lane. The longer decay changed 1,030 of the
first 1,037 Runner targets across the lanes. Restoring with one
scaled learner a round behind reproduced the uninterrupted final
choices, checkpoints, PPO records and RNG states exactly.

No playing-strength result follows from these tests. Compare both
longer-horizon variants against the common control on paired training
seeds and development deals, tracking both seats and independent
opponents alongside Hard. Keep confirmation sealed.

### E354 · Guard the GPU merge at the observed rounding boundary

Keep E300's FP32 board and local pointer checks. Use a single writer
for each destination among both move channels and the previous action.
Add a previous action at most once. Two prior markers overflow the
local board and are rejected by gather without a host read. Preserve
the separate ordered channel sums and clone the live attention slice.

The first CUDA attempt disagreed with ordinary deterministic padded
gather in 106 of 176,256 gradient elements on 49 identical pointers,
with maximum absolute error 3.815e−6. On the worker in FP32 and BF16
the ordered joint and E300 implementations agreed with each other.
The first tested difference from ordinary gather was at 32 repetitions
on a single destination. Preserve that failed case. The largest
multiplicity in the four measured E300 tapes was 15. E300 remains
a replay study with full training signatures required.

In `board_device.py` fall back to ordinary shared padded gather for
both move channels whenever the padded menu has 32 or more entries.
This conservative bound needs no CPU readback. Keep the individual
prior read. E352's layout then gives 1,235 narrow minibatches and 173
wide, with 133,297,376 out of 160,070,368 board slots (83.3%) still
eligible for the fused merge. The all-sparse traffic estimate in E352
does not apply to this hybrid.

Run `python -B bench/neural/test_board_device.py` for the CPU checks.
With `TRITON_INTERPRET=1` the same tests exercised the actual kernel
on CPU under Triton 3.5.1. All four passed including the boundary,
collisions, accumulation order and alias checks. The binary compiled
for SM89 and passed ABI checks at column buckets 1, 16, 32, 64, 128,
256, 512 and 1,024. Use the explicit `--cuda` test in a separate
process before accepting any E355 timing. The first live retry was
deferred when the second pair of training runs started.

### E355 · Compare the guarded board adjoint during overlap

Build with a Torch-enabled Python from `game/` using
`python -B bench/neural/board_plan.py`. Recheck with `--check`.
After both jobs finish pass `--results ATTEMPT`. The worker reuses
the two E349 orders. Its internal menu arm now runs the guarded
joint adjoint. The report labels it joint. Before either clock starts
require the standalone parity test in FP32 and BF16 on that GPU.
Then require the exact narrow and wide batch and slot populations
from E354 on each experimental stream, along with both E349 passes,
actions, audits and complete optimizer and model evidence. A missing
or failed device proof cannot qualify.

On CPU the stock-first order took 19.71 s stock and 19.13 s joint.
The reverse order took 19.71 s joint and 18.74 s stock. All eight
streams matched on 1,293 voluntary choices and complete signatures.
This is a protocol check only. Queue both orders after E349 on the
retained worker. The device proof, full GPU equivalence and throughput
are still pending.

Separately, the first 30 and 31 updates preserved by E322's third
verified snapshots accounted for 26,352 new accepted games. Both
passes consumed 55.5% of training wall time on each slot. Rollout
took 34.2% and 34.9%, including residual audits and repairs. Credit
took 5.7% and 5.5%. Staging took 4.1% and 3.5%. The first two 32-round
arms later reached 52,108 and 52,199 games/GPU-hour on worker markers.
These intermediate rates exclude evaluation and do not compare playing
strength. Keep the reversed arms and endpoint panels intact.

### E356 · Separate training decisions from captions

Merge origin/main at 4ea0c0d8 with the research branch at ab359510.
Keep both the zero-based engine decision counter used for opponent
sampling and the manual headless referee shortcut. No automatic timing
policy was added. Keep old experiments on their pinned engines and
opponent snapshots. New scripted opponents use the new decision seed.
Regenerate their controls and remeasure a baseline under the new
engine before comparing win rates. Never splice these games into
the old panels.

Read structured, seat-visible history. The transcript now offers
`eventWindow(side)` for offline audits that need the events and their
count without rendering a log. The run audit follows that stream
after every applied step. Stack and reveal memory use the upstream
per-seat cursor, including silent movement. Drop stale knowledge at
gaps, rewinds and seat changes. The projected events are already
audience-filtered. Never infer attribution from caption positions,
the last visible line or privileged game objects. Logging changes
must also leave belief examples and sampled worlds invariant.

The full encoder now uses common pick purpose and choice limit
in state 44–45, required HQ discards in action 18 and a public mode,
ability mode, trigger or dynamic discriminator in action 22–23.
Otherwise indistinguishable printed answers keep a local ordinal.
Selection and execution still use the original ordered legal menu.
Compact rules keep their existing discriminator, slots and historical
coordinates, including fixed server codes independent of UI labels.
The compact-9 prior action remains the seat's compact-8 selection.
The diagnostic oracle no longer serializes question or answer text.

The old full-v2 and new full-v2 observations are different. Keep
full loads strict and use the original source to evaluate an old full
player. The existing explicit `--transfer` can still initialize a
compact learner. Only the pre-merge to post-merge fingerprint pair
on manual compact 6 and 9 with forced passes is recognized as the
same compact input. Check every other field and the printed card
feature checksum as before. Never rewrite a stored schema. The
archived compact-9 checkpoint at E286 round 7 loaded with all 104
model tensors identical. The original full Scratch 245,760 checkpoint
initialized compact-9 with explicit transfer. Direct full load, implicit
conversion and an unverified compact profile all failed as expected.

| Archived manual profile | Games | Encoded decisions | Forced passes | Total steps |
| --- | ---: | ---: | ---: | ---: |
| Compact 6, E300 | 1,728 | 694,124 | 665,564 | 1,359,688 |
| Compact 9, E286 | 1,296 | 536,754 | 490,980 | 1,027,734 |

All post-change fast referee replays matched their archived digests,
sampled indices, lengths and winners. A separate original-versus-merged
reference pass compared the ordered compact-9 menus through all
1,027,734 steps, including 2,582 order prompts and 180 psi prompts.
All 3,294,609 offered entries matched on 29 identity and cost fields.
There were 2,802 new break quotes and 94 new terms. The executable
selective-break plans did not change. These counts describe the
tested deals. They cannot establish parity on every possible board.

From `game/`, the retained local scripts in `.neural/causal-e356/`
are `replay.py verified6`, `v9.py verified`, `v9.py semantic` and
`summary.py`. Run the TypeScript tests in `bench/neural`,
`bench/rust`, `tests/ai/neural*.test.ts` and the engine event,
decision, Corp outcome and steal-cause tests. Update the listener
hook to the structured prevention flow. The unchanged E350 binary
matched all 1,039 scenarios over 74,802 steps with 369/369 listener
registrations exercised. The coverage report was byte-identical.

Separately, during the E322 evaluation gap the corrected E354 device
proof matched ordinary forward and backward tensors exactly in FP32
and BF16 on eight shapes, including widths of 31, 32 and 49 moves and
the 516-move stress case. The queued E355 job repeats the device proof
before timing. Reclaimed 1,860,962,401 bytes by checking and removing
only duplicate input bundles from 14 completed worker plans. All local
packages, live inputs and checkpoints remain intact.

### E357 · A faster start did not improve both seats

E322 finished on the pinned pre-E356 engine with separate development
deals for seeds 389 and 397. Both terminal R2 receipts passed readback,
64 committed updates apiece. Reproduce from `game/` with
`python -B bench/neural/bounded_replicates.py ATTEMPT --controller ATTEMPT/campaign.log --json`.
Read `curve[0]` for the 6,912-game midpoint and `curve[1]` for the
13,824-game endpoint. Order reversed across seeds. All 12 panels
used every opening without hitting a cap. No confirmation games.

Each seed contributed 144 independent development openings per seat
and rival with one deal per family pairing. Below, full is the
245,760-game Scratch parent. Direct is the same player immediately
after conversion to compact 9. Rates are 3e-6 throughout for control
and 1e-5 then 3e-6 for boost, switching after 16 updates.

| Seat | Opponent | Games per column | Full | Direct | Control | Boost | Boost minus control, pp |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp | Medium and Guarded | 576 | 390 | 358 | 425 | 408 | −2.95 |
| Corp | Past | 288 | 182 | 153 | 180 | 183 | +1.04 |
| Corp | Hard | 288 | 102 | 76 | 115 | 110 | −1.74 |
| Runner | Medium and Guarded | 576 | 301 | 268 | 303 | 311 | +1.39 |
| Runner | Past | 288 | 180 | 161 | 189 | 186 | −1.04 |
| Runner | Hard | 288 | 68 | 69 | 88 | 99 | +3.82 |

Endpoint differences below have paired 95% normal intervals clustered
by opening. They condition on one training seed. No pooled interval.

| Seat and rival | Seed 389, pp | Seed 397, pp |
| --- | ---: | ---: |
| Corp vs Medium and Guarded | −2.78 [−8.47, +2.92] | −3.13 [−8.52, +2.27] |
| Corp vs Hard | −4.86 [−13.78, +4.06] | +1.39 [−8.07, +10.85] |
| Runner vs Medium and Guarded | +3.13 [−2.69, +8.94] | −0.35 [−6.34, +5.65] |
| Runner vs Hard | +6.25 [−2.44, +14.94] | +1.39 [−7.87, +10.65] |

At midpoint boost trailed on Medium and Guarded in both seats
(393 vs 412 Corp, 298 vs 310 Runner). At endpoint it lost 8 and
9 Corp wins across the seeds. The corresponding Runner changes
were +9 and −1. Runner won more against Hard in both seeds, with
9 of the 11 extra wins on seed 389. The endpoint effect on Hard
includes zero for each seat on both seeds. Keep the steady rate.
Neither arm establishes the 70% target. Use new controls for E356.

**Throughput.** Count 55,296 accepted games and 20,668,043 choices
over 3,814.66 training device-seconds, including verification,
nine recoveries (three disputed), credit, staging, two PPO passes
and saving. Use the final worker process durations. Stopping at the
last ready marker omits 5.17 device-seconds. Rates on GPU 0 were
52,035 and 52,280 games/h in control then boost order. GPU 1 gave
52,133 and 52,290 games/h in boost then control order. Combined
training per GPU-hour was 52,184 games or 5,418 choices per second.

| Training phase | Device-seconds |
| --- | ---: |
| Native play | 1,223.85 |
| Remaining rollout and credit | 302.37 |
| Staging | 144.49 |
| PPO | 2,118.58 |
| Save and other process time | 25.38 |

Local `.neural/phase-e357-terminal.py` rechecks both digests against
the report and controller. Use each round's workload file time and
ready marker time as bounds. Apply `native_load.intervals` and
`training_phases.bounded`, excluding one two-second poll on each
edge and requiring the other GPU to be training. On 927 common
training polls, the GPUs averaged 59.78% and 57.96% activity.
Inside native play they averaged 49.66% and 46.86% (180 and 167
polls), inside PPO 75.18% and 76.64% (385 and 397). Device busy
samples cannot measure delivered FLOPs. Short phases lose coverage.

The 12 panels took 2,019.13 device-seconds. Both jobs froze within
2,994.94 seconds of the first device dispatch. Generation 6 already
held all training updates. Generation 7 still sent two full terminal
archives with final evaluation evidence, totaling 3,718,931,482 bytes.
The last freeze to last verified receipt added 454.48 s, including
queueing, upload and operator readback. First dispatch through both
receipts gave 28,855 games per GPU-hour. The first E331 dispatch
followed 79.14 s later on the retained worker. For future independent
experiments group compatible plans with `--then` so the next pair can
start once both archives are frozen. Keep already pinned comparisons
intact. Keep training and end-to-end costs separate.

### E358 · Reuse printed instructions outside the original encounter

Audit the nine E322 recoveries with E356 and the Rust listener build.
Unleash now resolves Diviner and Karunā through the ordinary net damage
and reaction path. Without a run there is no end-run or jack-out
follow-up. Anvil's instruction owns the choosing seat and who trashes
the card in an encounter, through Unleash or when fired from Archives.
A Runner trash still counts for cards such as Boi-Tatá. No printed
effects are inferred from the wording of a prompt.

Reproduce locally from `game/` with `python -B .neural/e358-rules/read.py`
and `bun --no-env-file --no-install --preload ./bench/rust/listener_preload.ts
.neural/e358-rules/more.ts .neural/e358-rules/audit.exe`. The referee
reproduced all nine accepted records and three disputed records.
The new Rust binary matched eight accepted trajectories (7,990 steps)
and four of the six extended provisional lines (2,872 steps). A legal
suffix after a stop tests the fix. Only accepted trajectories count
as evidence for the original training data.

The unresolved accepted case was B control 6/42, Calvin trashed by
Charm Offensive. The original Game Over multiple-target stop and
three original disputes (Crew target, Event Horizon movement position,
Seraph in Archives) require separate work. Preserve all original audit
records. Both Rust configurations passed tests and Clippy, 1,108
ordinary tests and 1,111 with listener auditing. The five existing
probe suites matched all 57 cases and 3,256 steps. Twelve focused
replays completed over 10,398 steps and five intentional prefixes
matched all 276 steps. Do not change the queued simulator binaries.

### E359 · Check sparse host and server message reductions

From `game/`, run `python -B bench/neural/link_census.py
.neural/actor-e272/segment-a --exe .neural/gap-e294/win294.exe`.
Reconstruct E300's 1,728 accepted games, 694,124 observations and both
PPO passes, including repeated tail states. Across 1,408 minibatches
with 160,070,368 board slots, 26,016,140 of 320,140,736 possible
messages were live (8.13%). They reached 9,785,132 distinct slots.
No destination received both types on these tapes. The maximum
contributors including null sends to self were 26 and 28.

`link_reduce.py` assigns each occupied destination one writer,
visiting each channel in source order. A channel with at least 32
contributors retains the ordinary operation. Keep the sign of empty
gradients. Six original layouts with seeded synthetic messages and
gradients matched CPU bytes in both directions on 69,834,240 scalar
positions per direction across FP32 and BF16. The four CPU tests also
cover the surrounding learned projections and two AdamW steps.

The first CUDA variant disagreed on 19 FP32 scalars with 11 slots and
three senders, maximum difference 4.77e-7. In deterministic CUDA,
accumulate the server channel separately before adding the rounded
host result. Keep the CPU order distinct. On the retained 4090,
`python -B bench/neural/link_reduce.py --cuda` then passed all eight
ordered and four fallback comparisons, including mixed destinations
and cancellation. This was isolated from training during the E344
starting panels. The proof checks values synchronously. Timing needs
a staged eligibility check and complete audited update comparisons.

### E360 · Find public choices the encoders cannot distinguish

Run `bun bench/neural/choice_equivalence.ts
.neural/e210-pinned/scratch/0000.json --games 54 --start 0
--stride 17 --perturb 4` from `game/`. Repeat with 108 games
and start 54. The samples are disjoint for this rotation. All 162
reference receipts matched over 125,224 steps, 62,210 observations
and 54,556 voluntary menus with 323,877 options. In a second history
with changed captions and no projected log, neither encoder changed
on the 2,384 voluntary menus checked.

Both compact 9 and full v2 had 119 groups with identical action rows
in 56 menus. All involved different copies. Another 45 groups relied
on local answer order. After resolving addresses to projected pieces
and their incoming messages, the ordinary linked policy had structural
ties on 9,052 menus in compact 9 and 8,949 in full v2. Of 17,191 tied
compact groups, 107 did not tie in full. No full-only group appeared.
These comparisons neither test trained logits nor establish that
copies are interchangeable.

Two limitations deserve a controlled input experiment. On deal 360,
decision 148, only one of two Arruaceiras Crew copies had spent its
once-per-turn effect. Full board column 18 distinguishes them while
compact 9 loses it. Across different states, Valentina's second option
can mean declining or removing a tag with the same 36-column action
row. The state and menu still differ. Test public limit flags and
versioned public answer roles separately before changing any frozen
inputs. Keep private engine data and presentation strings out.

### E361 · Reuse verified checkpoint ranges inside R2

Keep complete, independently restorable objects. Order the native
weights before changing evidence, stabilize the gzip header and use
the operator's verified prior object for matching 8 MiB ranges. See
[CLOUD.md](CLOUD.md) for the receipt, digest and transfer checks.
Worker grants are still limited to missing parts. Keep the same full
operator readback, marker checks and three-generation retention.

Test the final two snapshots using the E322 boost-a terminal tree,
including 65 weight files. Construct the periodic snapshot with all
64 ready markers and the complete one with all controls. Both use
terminal logs, so this is a reconstruction. The compressed archives
were 1,858,553,365 and 1,859,499,096 bytes. Packing took 55.39 and
55.81 seconds locally. All 404 terminal members matched the accepted
archive by path and SHA-256. The first 220 of 222 ranges matched.
This leaves 14,005,336 worker bytes, a projected 99.25% reduction
for this final upload with unchanged weights. Earlier generations
adding new models will save less. This does not measure GPU speed,
remote packing time or final readback time.

In an isolated R2 check, copy three 8 MiB ranges and upload a new
9,360-byte tail through the same presigned path from the operator.
Multipart assembly took 2.94 seconds. After removing the source,
the replacement passed a full digest and weight comparison. Verify
the test namespace is empty after cleanup. Exercise missing, damaged,
interrupted and unacknowledged parts with the worker and async tests.
E344 is the first live deployment. Older frozen packages and
in-flight archives keep their original restore path.

### E362 · Two actor scheduling trials on the same two devices

Read the E331 and E341 terminal archives with
`python -B bench/neural/dual_pair_report.py ATTEMPT --controller
ATTEMPT/campaign.log --json --load` from `game/`. Each device
played the same four rounds of 432 compact-6 games under each mode.
Of 694,124 observations, 612,965 required voluntary choices.
Independent referee evidence, action tapes, PPO passes and training
tensors matched the paired reference. Do not count repetitions as new learning or infer strength.

| Treatment | GPU | Reference → trial games/h | Reference → trial activity | Actor time, s |
| --- | --- | ---: | ---: | ---: |
| E331 socket | 0 | 44,128 → 44,654 | 49.18% → 50.14% | 64.24 → 68.02 |
| E331 socket | 1 | 44,685 → 45,082 | 47.98% → 48.89% | 61.05 → 65.47 |
| E341 early launch | 0 | 44,518 → 44,647 | 49.33% → 52.76% | 64.83 → 64.67 |
| E341 early launch | 1 | 44,273 → 45,555 | 48.92% → 50.12% | 62.85 → 60.61 |

Pool equal games over the two device clocks per mode. Throughput rose
1.04% with sockets and 1.58% with early launch. Socket residual audit
wait fell from 1.42 to 0.43 s and 2.01 to 0.51 s while actor time rose.
Early launch moved time across the measurement boundary. Reported
inference fell from 25.59 to 13.43 s and 25.11 to 12.50 s while receive
rose from 20.94 to 39.27 s and 20.11 to 36.95 s. Neither single pair
establishes a repeatable improvement. Retain the original actor.
Prioritize measuring independent learning streams under overlap and
reducing the cost of both PPO passes.

### E363 · Resume trash reactions from the selected source

Use the active reaction frame for Calvin and Nanoetching Matrix
during access or a Runner trash batch. Obtain the actual discarded
copy, provide its legal answers, resolve draw or credits and resume
the interrupted window. No outstanding access is required. Keep
Vaporframe and Plaza outside access guarded. For Game Over, move all
direct program targets before hosted descendants. Preserve attribution
for Corp trash and Runner self-trash. Unsupported simultaneous
non-program and opaque hosted removals still require referee recovery.

With the listener binary at `.neural/e358-rules/post.exe`, repeat
the E358 Bun invocation with `after.ts`, then `saves-full.ts`. All
nine accepted recoveries matched through terminal (8,677 steps).
Six provisional prefixes matched on 2,747 recorded steps and reached
4,795 steps with generated continuations. Four further Game Over
payment and ordering branches matched to terminal. Keep these separate
from the accepted training count. The original Crew, Event Horizon
and Seraph disputes still differ. No archived evidence was rewritten.

Both Rust modes passed formatting, Clippy and 1,110 ordinary or 1,113
listener tests. With the same preload run `bench/rust/reaction_suite.ts
--listeners --verify .neural/e358-rules/post.exe`. All 1,039 scenarios
and 74,802 steps matched, covering 369 of 369 listener registrations.
Keep existing queued comparisons on their pinned executables.

### E364 · Time sparse messages with eligibility checked during staging

Build `python -B bench/neural/link_plan.py` and rerun with `--check`
from `game/`. The 620 files retain the E349 actor, padded menus, two
passes, training deals and fast independent verification. The new
comparison changes only the host and server reductions during PPO.
The internal menu label now denotes the links arm. Confirm E359 device
parity in a separate process before starting the clocks. Reject a
wide group, a cross-observation link or an unverified board. Scan the
exact CPU table once per rollout before transfer, including null sends
to self. Include the scan and CUDA compilation in learner time.
The per-batch kernel has no host read for validation.

Run `link_trial.py --order control-first --cpu-smoke GAME` and then
`--order menu-first` inside a disposable extraction of this package
with the absolute original game directory as GAME. The CPU rehearsal
reproduced all eight streams on 1,293 voluntary choices apiece,
including the historical trajectory, audit and full training state.
The first order measured 19.57 s ordinary and 18.48 s sparse. The other
measured 19.25 s sparse and 19.02 s ordinary. This checks the protocol
only. The CPU route has its own reference implementation.

Queued behind E355 on the same supervised worker. On completion use
`python -B bench/neural/link_plan.py --results ATTEMPT`. Require all
694,124 observations, 1,408 minibatches and 160,070,368 board slots
per experimental stream, plus the exact E349 read counts, action,
referee, PPO and saved state signatures. Count no repeated games as
new learning. Retain ordinary reductions pending the GPU measurement.

### E365 · Resolve the three original E322 divergences

Track the physical ice of an access encounter separately from
the access source and the approached installation. If the ice moves
to Archives, keep a pump's target linked to that public copy only.
Do not reveal a hidden copy or link another instance of the same
print. Retire the reference on return to the breach or run end.
Update the attacked route on each batch of ice removals independently
of the current encounter. During an Archives breach add newly
discarded installations to the remaining accesses without reopening
previous visits.

| Development game | First disagreement | Verified replay |
| --- | --- | --- |
| A control 22/184 | Step 697, pump address 0 vs 69 | All 640 recorded choices, 974 steps |
| A control 27/76 | Step 958, position 2 vs 1 during Ob | 603 recorded choices, legal continuation from step 972 through 1,243 steps |
| B boost 12/283 | Step 503, four vs five Archives options | 276 recorded choices, legal continuation from step 510 through 525 steps |

In the latter two cases a recorded index became illegal after the
first divergence. Preserve the original disputes and verify only the
valid prefixes followed by deterministic referee choices. No invalid
suffix qualifies as training data. The nine accepted recoveries still
matched through 8,677 steps. The other six provisional test branches
matched through 4,795 steps including continuations. A separate E344
control recovery at update 12, deal 397 also matched all 692 accepted
steps and a 592-step test branch including all 148 provisional choices.

From `game/` use the E358 Bun preload and listener build with
`.neural/e358-rules/check365.ts` and `.neural/e365-fresh/fresh.ts`.
The updated reaction suite matched 1,039 scenarios, 74,802 steps
and 369 of 369 listener registrations. Two Lamplighter tests previously
ended the breach immediately. Reference play confirmed a third access
after both Tao orders and the Ob decline. Require its single legal
leave action. Formatting, Clippy with warnings denied, 1,112 ordinary
and 1,115 listener tests passed. This closes the observed cases only.
Continue auditing new deployments against the independent referee.

### E366 · Verify the first live repeated R2 uploads

Read E344's second published receipts, local archive SHA-256 values,
ready markers and campaign ranges. For each job independently compare
the cumulative hashes of both verified generations at 8 MiB boundaries.
The copied range count matched the entire common prefix. The remaining
range numbers each appeared once, through the final partial range.

| Job | Ready updates | Final bytes | Copied in R2 | Worker payload | Freeze to receipt |
| --- | ---: | ---: | ---: | ---: | ---: |
| A | 1 → 15 | 443,570,069 | 33,554,432 | 410,015,637 | 74.9 s |
| B | 2 → 16 | 472,314,251 | 58,720,256 | 413,593,995 | 75.7 s |

Together these two uploads saved 88 MiB of worker traffic (10.07%).
The arms had added 28 new updates since the small starting snapshots.
Do not extrapolate the E361 terminal projection to periodic generations.
The two uploads overlap, and both receipts include full operator
readback. No timing advantage is inferred without a matched control.

Through these verified markers, count the uninterrupted worker
`wall_s` through each last update, including training startup,
independent audit, recovery, both passes and saves. Exclude panels,
archiving and process exit. Read only committed records. The active
log can contain part of a later iteration.

| Arm | Games | Voluntary decisions | Seconds | Games/GPU-hour | Decisions/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| A control | 6,480 | 2,338,117 | 479.14 | 48,687 | 4,880 |
| B priority | 6,912 | 2,527,974 | 413.14 | 60,229 | 6,119 |

There was one recovered game in A and no disputes in either prefix.
The seeds, work per pass and lengths differ. These clocks are an
operational check only. Wait for both orders and both evaluation
points to assess learning quality.

### E367 · Compare Runner value horizons on the structured engine

Build from `game/` with the research PyTorch interpreter, Bun and
`python -B bench/neural/horizon_plan.py`. Recheck with `--check` and
`python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e367 --preflight`.
The 629-file package takes the E344 source allowlist, adds the new
dependencies, reads Git objects at 4df156ec and replaces the trial
and initialization scripts. Keep the five previous launches pinned.
This is a fresh development comparison with E356 semantics and E365
rules. Never pool its controls or evaluation wins with old panels.

Build the Linux x86-64 musl simulator and Windows rehearsal executable
with the sources at 0948bbd2. The local reproduction files are in
`.neural/linux-e367/` with `prep.py`, `build.ps1`, `windows.ps1`,
`ts.ts` and `check.py`. Use Bun for the TypeScript oracle and run
the checker under Windows and WSL. On the 20 expanded lines both
builds agreed over 17,498 steps, 17,518 states and 9,708 policy rows.
Two original disputed tapes needed legal continuations after 603
of 772 and 276 of 355 original choices. Include the replacements
only in the expanded lines. Separately, on Linux the archived E202
rounds 0–1 and E141 round 0 reproduced the E320 wire evidence across
1,296 games, 1,018,799 steps and 512,824 policy rows. The Linux
binary SHA-256 is
`e7771ac08da3f36fc74e482207a601d5148971fd85ce6ee39dace20114002c92`.

Use the verified E356 compact-9 forced-pass equivalence for training.
Take all 104 tensors from the original teacher-free Scratch 245,760
parent and initialize a fresh optimizer. For the two full evaluation
references, start from the historical Scratch and reserved Past
weights and neutralize only the changed direct inputs. Zero state
columns 44–45 and action columns 18, 22 and 23 (option projection
columns 14, 18 and 19). Keep shared projections and previous-action
weights unchanged. These are new opponents or baselines. Neither copy
initializes training. Leave the original files intact and omit the
historical Past checkpoint from the package. Local repeated preparation
reproduced both references and the compact initialization byte for byte.

Run G and H on seeds 479 and 487 in opposite arm orders. Each arm
plays 16 updates of 432 games with both registrations, 384 slots,
12 audit workers and two complete PPO passes. The ordered registrations
cover all 613 prints every round. Compare the three E353 Runner
treatments, ordinary (.95, 1), longer (.98, 1) and scaled (.98, .66).
Keep actor credit and Corp value decay fixed. Compare matched opening
actions and unmodified credit before the first update. Check the
changed Runner return counts against the pinned trainer. The arrays
themselves are not archived. Count 41,472 new training games if both
orders complete.

For rehearsal unpack into an empty directory with the three queue
scripts, substitute the Windows binary for the Linux path and use
`--smoke --device cpu` with iterations, workers, games, parallel and
slots each set to two, and threads set to one. Under both orders all
24 games were independently verified without recovery. Both copies
retained all training tensors and ran eight panels each. First update
trajectories and baseline credit matched within each seed. Increasing
the decay changed 714 of 717 opening Runner rows in G and 755 of 758
in H in both treatments. These tiny games only check execution.

Queued after E364 on the existing two devices. When both receipts are
terminal, use `python -B bench/neural/horizon_replicates.py ATTEMPT
--controller ATTEMPT/campaign.log --json`. Compare 3,456 and 6,912
games on each seed's 144 paired development openings in both seats
against Hard, Medium, Guarded and Past. Report interval estimates
within each seed, the spread across seeds and endpoint gains per
training hour. Keep confirmation sealed.

### E368 · Preserve the public ice link through an interrupted encounter

E344 A uniform round 11, deal 88 exposed a single different input.
Konjin forced a Flyswatter encounter, Crew trashed that physical
copy, and the three Rising Tide pump actions still named the ice.
At step 951 the expected address was 60. Rust encoded zero. An
earlier copy already in Archives is a different target. The original
winner, 669 choices, 346 forced passes and 1,015 steps all agreed.
Keep the independently accepted 802-step recovery in the study.

Give the suspended encounter its own departed installation reference.
Use it ahead of the outer approach or access when recording the trash
and projecting a visible Archives slot. Clear the link on resumption.
Do not mark the outer ice as live during the displaced window. The
extended Crew test failed on the old build and now covers both passes,
a hidden slot, another copy and restoration of the outer encounter.

From `game/` run `wsl.exe -d Ubuntu --exec python3 -B
.neural/diagnostic-e368/repair-linux/replay.py` against the new Linux
executable. It reproduced the complete independent digest for the
original disputed tape and the accepted repair, plus the accepted
and provisional control 12/397 lines. All 3,101 menus and tensors,
3,105 states and 1,886 policy rows matched. The listener executable
also matched these and the three E365 disputed lines over 5,843 steps.
All 1,039 reaction scenarios passed over 74,802 steps. Formatting,
Clippy with warnings denied, 1,112 ordinary and 1,115 listener tests
passed.

Keep E344 and the queued E367 under their original hashes. Their
independent TypeScript checks still reject such differences before
learning. Use the new binary in future packages.

### E369 · Separate GPU activity during play, optimization and development

After both terminal receipts, add `--load --json` to the E344 or
E367 result command. Preserve the ordinary result path for a restored
or interrupted run. Never use a missing measurement as a zero.
Check the launch, archives, registered deals, accepted updates,
recovery files, opponent logs, controls and comparisons as before.

Use the worker file times within the checked archives. Bound each
arm between its trainer arguments and last ready marker. These are
interior windows for telemetry. Continue to use the full measured
training wall clock for speed, including startup and saves. Bound
each update separately between its predecessor and ready marker
with 10 ms slack on each edge. Compare consecutive durations with
the worker monotonic clock. Reject a segment change or a discrepancy
above 20 ms. The largest observed discrepancy in the 90 consecutive
E344 pairs was 2.07 ms. Training starts and timer records share a
host. No workstation or SSH timestamps enter this alignment.

Use the guaranteed interior of the primary native rollout and of
the two PPO passes. Count streamed verification during collection
in the first phase. Leave late verification, credit, recovery, staging
and saves outside both phases. Measure each evaluation from its
plan to its report. Require a full polling interval on each side
of a sample and the device's active worker flag. The other device
may be between trials. Report busy time as sampled GPU activity.
It cannot measure useful arithmetic throughput or memory bandwidth.

The candidate and control counters come from separate arena records.
Require all challenger games even on a warm cache. In both two-deal
rehearsals each order had 128 live candidate games, 14 cold controls
and 98 hits over eight panels. No confirmation deals enter this reader.

The fifth E344 backup also exposed a second occurrence of E368
in B control round 9, deal 179. Only step 359 differed in the original
tape. The inner ice had a public address of 54. With the same fixed
Linux executable the original and independently repaired games matched
through 1,193 and 2,152 steps. Replay with `wsl.exe -d Ubuntu --exec
python3 -B .neural/diagnostic-e368/gen5/linux.py` from `game/`.

### E370 · Half the training examples sped up PPO with a Runner tradeoff

Run `python -B bench/neural/sample_replicates.py ATTEMPT --controller
ATTEMPT/campaign.log --load --json` on E344 attempt
`attempt-88a2593482e24a27955a4f0dd61c2218`. Two independent Scratch
seeds, opposite orders, fresh development panels. Each arm trained
on 6,912 games per seed with matching first credit and action tapes.
All 41,472 games were accepted including three recoveries. E368 and
E369 cover the two disputed tapes. No capped outcomes occurred.
Each seat played all 144 openings per seed against each rival.
Confirmation stays sealed.

| Treatment | Choices in two passes | Games/GPU-hour A | B | Pooled | Voluntary/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full | 100% | 48,774 | 48,870 | 48,822 | 4,932 |
| Uniform | 50.0% | 53,430 | 55,069 | 54,237 | 5,465 |
| Priority | 50.0% | 60,807 | 60,078 | 60,441 | 6,098 |

Pool equal volumes over both complete trainer clocks. Priority
increased throughput by 23.8% while sampling half the available
voluntary decisions across two passes. Uniform always ran second.
PPO time alone fell further for uniform, but collection took longer.
Do not attribute differences in collection entirely to the optimizer.

| Seat and group | Games | Direct | Hard control | Full | Uniform | Priority |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Corp Medium | 288 | 163 | 217 | 170 | 176 | 177 |
| Corp Guarded | 288 | 183 | 252 | 218 | 216 | 216 |
| Corp Past | 288 | 145 | 208 | 192 | 171 | 180 |
| Corp Hard | 288 | 82 | 166 | 108 | 109 | 109 |
| Runner Medium | 288 | 141 | 187 | 156 | 152 | 146 |
| Runner Guarded | 288 | 160 | 210 | 170 | 167 | 161 |
| Runner Past | 288 | 184 | 210 | 189 | 182 | 195 |
| Runner Hard | 288 | 91 | 122 | 97 | 93 | 93 |

Through 3,456 games, the full, uniform and priority transfer counts
out of 864 were 529, 544 and 514 as Corp and 504, 476 and 484 as
Runner. The corresponding Hard counts out of 288 were 96, 106 and
101 as Corp and 91, 87 and 96 as Runner. Endpoints below compare
priority minus full, in points with paired 95% intervals within seed.

| Endpoint | Seed 419 | Seed 431 |
| --- | ---: | ---: |
| Corp Medium + Guarded | +2.43 [−3.47, 8.33] | −0.69 [−6.49, 5.10] |
| Corp transfer including Past | 0.00 [−5.39, 5.39] | −1.62 [−6.45, 3.21] |
| Corp Hard | +3.47 [−5.47, 12.41] | −2.78 [−11.62, 6.06] |
| Runner Medium + Guarded | −1.04 [−6.54, 4.46] | −5.56 [−11.36, 0.25] |
| Runner transfer including Past | +0.69 [−4.01, 5.40] | −3.70 [−8.86, 1.45] |
| Runner Hard | −2.78 [−10.96, 5.40] | 0.00 [−7.73, 7.73] |

Priority lost 19 Runner wins relative to full across Medium and
Guarded and gained six against Past. Hard fell by four. On Medium
and Guarded the mean Runner gain from conversion per 1,000 games
was .63, .45 and .15 points for full, uniform and priority. The same
short gains normalized per training hour were 30.69, 25.06 and 9.00
points. For Corp those rates were 51.52, 62.80 and 71.33 points.
These are short-run slopes. No extrapolation or claim of a
statistically established loss. Keep both complete passes as the
reference. Test systems changes with full learning coverage first.

| Interior activity | A, polls | B, polls | Both |
| --- | ---: | ---: | ---: |
| Primary play | 35.2%, 202 | 35.3%, 188 | 35.3% |
| PPO | 70.1%, 189 | 69.1%, 177 | 69.6% |
| All training | 45.5%, 681 | 43.9%, 676 | 44.7% |
| Development | 9.1%, 643 | 8.3%, 624 | 8.7% |

Active-device means with evaluation included were 27.5% and 26.5%.
Across both devices training took 2,760.3 s, the 16 panels 2,597.3 s
from plan to report. The 18,432 live challenger games took 2,412.4
arena seconds, including 1,324.0 in simulator receive and decode.
Past accounted for 878.4 arena seconds. Each seed generated 1,008
controls once and reused 7,056. Keep all candidate games and identity
checks. Prioritize testing panel overlap with independent work and
watch contention with the TypeScript verifiers.

From first dispatch to both freezes speed was 27,131 games/GPU-hour.
Through the final verified receipt it was 26,237. All 12 generations
totaled 10,286,728,476 bytes. R2 copied 7,381,975,040 bytes internally.
The final two alone reused 98.49% and required 42,132,237 new bytes
from the worker. Full operator readback remains part of verification.

### E371 · Measure two independent learners per GPU

Read the E348 archives with `python -B bench/neural/duplex_results.py
.neural/cloud-duplex-e348/attempt-da71545609ec468bb5b6ace7fb49452e`.
Count each GPU's coordinator clock once. Check both training streams
against the four pinned workloads, distinct opening actions, rollouts,
training inputs and final weights. Include startup, synchronization,
self-play, verification, recovery, credit, staging, both full optimizer
passes, checkpoint saves and child exit. Exclude conversion, transfer
and evaluation. No development result follows from this scheduling test.

A useful point of comparison is the ordinary E344 full control on the
same machine, simulator and compact-9 learner. Read just `control.log`
in the verified terminal archives. Select the 16 primary 432-game
arenas per seed. Each also had a separate one-game recovery.

| E344 full control | Seed 419 | Seed 431 |
| --- | ---: | ---: |
| Primary inference calls | 20,074 | 21,298 |
| Mean policy rows per call | 142.8 | 135.7 |
| Simulator receive and decode, s | 54.75 | 54.04 |
| Packing, s | 25.28 | 25.28 |
| Inference including synchronization, s | 81.10 | 79.57 |
| Sampling and recording, s | 12.03 | 11.98 |
| Primary arena total, s | 183.24 | 181.01 |

These actors had 384 slots. They sent 63.14 GB and received 5.25 GB
combined. The counts include forced policy rows. Compare voluntary
decisions separately. E348 starts four learners and uses different
training seeds and shorter runs. This comparison cannot isolate the
effect of scheduling alone.

| Device | A | B |
| --- | ---: | ---: |
| Coordinator wall, s | 234.14 | 235.88 |
| Collection windows, s | 188.46 | 187.58 |
| Learner windows, s | 203.15 | 206.93 |
| Overlap, s | 160.58 | 161.69 |
| Outside both windows, s | 3.11 | 3.06 |
| Accepted games/h | 53,137 | 52,745 |
| Voluntary decisions/s | 5,134 | 5,181 |
| GPU activity | 61.4% | 55.9% |
| Active polls | 117 | 118 |
| Peak sampled memory, MiB | 14,041 | 13,607 |

All 6,912 games passed independent checks without recovery.
The streams produced 2,424,166 voluntary decisions. Across 470.02
GPU-seconds the two devices averaged 52,940 games per GPU-hour
and 5,158 voluntary decisions per GPU-second. Relative to the
two E344 full controls this is +8.4% in games per hour and +4.6%
in voluntary decisions per second.

The clocks overlap for 68.6% of the combined time. A and B each
still took over 200 seconds in learning windows alone. Even fully
hiding the two collection streams at these durations would miss the
124.42-second budget for 3,456 games at 100,000 per hour. Gates
accounted for 56.11 and 54.58 total child waiting seconds. These
waits can coincide with useful work in the other stream. Never
subtract them again from coordinator time.

Retain overlap for a matched comparison with serial execution on
the same four workloads. Check both orders, both devices, the input
and action digests, both passes and final learned tensors. Keep
ordinary PPO as the reference. The next independent measurements
test ordered menu and sparse board gradients under overlap.

### E372 · Isolate the cost of alternating two Scratch learners

E344 and E348 changed several variables together. The two full E344
controls processed 5,758,028 primary policy rows. E348 processed
2,754,762. Mean inference batches were similar at 139 and 143 rows,
yet the primary arena took 63.26 and 110.09 microseconds per row
respectively. Two PPO passes took 87.35 and 127.76 microseconds per
row. Overlapping work can slow down each process even when the
combined rate improves. Measure total time on the same deals.

Run `python -B bench/neural/cycle_plan.py` from `game/` to prepare
two plans, or add `--check` to revalidate both. Each uses the same
620 E348 inputs. Launch keys cover raw bytes. For reproduction,
keep CRLF in the two generated JSON manifests, `queue_catalogue.py`
and `queue_duplex.py`. Keep LF in the other Python payloads.
Run the two plans in order with the paired
`stream_follow.py --then` barrier. Each slot keeps its own device,
Scratch parent, two independent seeds, registrations, deals,
simulator, referee, credit rule, two PPO passes and memory caps.
Each learner still saves after every 432 games.

| Slot | Seeds | First plan | Second plan |
| --- | --- | --- | --- |
| 0 | 457, 461 | Serial | Overlap |
| 1 | 463, 467 | Overlap | Serial |

Both child processes stay resident throughout each trial. Serial
collection starts only after the previous update is saved. Overlap
allows it after the previous collection is verified and credited.
Only one learner at a time can claim the larger CUDA allocation on
a given GPU. Keep the scheduling choice in a separate recovery
receipt. Refuse changed schedules on restart.

The CPU rehearsal used two updates of two games per child in each
order. All eight matched updates agreed on behavior, actions,
referee results, losses, generator state and checkpoint bytes.
All 16 games in each schedule passed without recovery. Verify
each raw audit against its own digest before removing the three
wall times for comparison. These short CPU runs test mechanics.

Both plans are queued behind E367. After completion run
`python -B bench/neural/cycle_results.py ATTEMPT_A ATTEMPT_B`
with `--controller LOG` for a shared control log. Require complete
uninterrupted clocks, fixed physical GPU assignments and exact
training evidence across schedules. Report 6,912 repeated games
per mode. Count coordinator time once, including process startup,
verification, staging, both passes, saves and exit. Keep the
13,824 replayed games out of the learning and strength totals.

### E373 · Ordered menu gradients save part of the PPO cost

Both E349 orders passed `overlap_menu_results.py`. The eight streams
matched the pinned action, audit, two-pass loss, learned tensor and
complete state signatures. The four experimental streams also matched
the locked E300 menu counts. Each arm repeats one 1,728-game workload
four times for 6,912 replays and 2,451,860 voluntary decisions. These
are timing results only. Keep them separate from E348 and E372,
which use different independent workloads.

| 4090, order | Control wall, s | Menu wall, s | Control PPO, s | Menu PPO, s | Rate gain |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0, control first | 212.33 | 200.02 | 171.29 | 160.34 | +6.15% |
| 1, menu first | 199.89 | 198.78 | 172.18 | 159.78 | +0.56% |
| Both, summed | 412.22 | 398.80 | 343.48 | 320.13 | +3.36% |

PPO time fell 6.8% while overlapping time fell from 293.16 to
273.64 seconds. The net saving was 13.42 GPU-seconds. Throughput
rose from 60,364 to 62,395 replayed games per GPU-hour and from
5,948 to 6,148 voluntary decisions per GPU-second. Mean activity
fell from 68.5% over 206 polls to 65.6% over 200. During intervals
entirely inside concurrent collection and learning it rose from
74.0% over 120 polls to 76.6% over 109. Fewer concurrent seconds
can lower whole-run activity even as jobs finish sooner. Two
orders on one host leave substantial uncertainty about the size
of the effect. Keep the change experimental.

### E374 · Prepare rollout tables while the other learner updates

After subtracting the learner wait, E348 spent 56.03 seconds staging
across 16 updates. Test how much of this can proceed during another
learner's PPO passes. In a private E348 copy, put `host_stage.py`
beside `duplex_worker.py`, and write `host_stage.inject(original_bytes)`
as the experimental worker. Never edit a running worker. The injection
checks the source hash and the dense v2 Resident layout. It runs
after verification, recovery and complete credit. It holds the host
tables until the learner gate grants the larger allocator limit.
All CUDA work for these tables stays after the gate.

Run `python -B bench/neural/test_host_stage.py` with the research
interpreter. The ten tensors, repeated tails, refusal path and two
AdamW updates passed. Repeating E372's overlap CPU rehearsal with
the specialized worker reproduced all 16 games and all eight
updates, including the committed checkpoint bytes. For the eight
updates, collection end to learning minus gate waits increased
from 0.43–0.62 ms to 3.87–5.21 ms. The interval includes bookkeeping
and synchronization. This shows work moved earlier, with no GPU
speedup established. Check peak host memory as well as throughput
before adoption because all CPU tables coexist during the wait.

### E375 · Joint board and menu gradients during concurrent training

Both E355 jobs passed `board_plan.py --results ATTEMPT`, including
FP32 and BF16 device checks, the guarded narrow and wide populations,
the locked E349 workloads, all audit signatures, two PPO passes and
the complete checkpoint checks. Device preflight ran outside each
clock. Both controls used stock gradients.

| 4090, order | Control wall, s | Joint wall, s | Control PPO, s | Joint PPO, s | Rate gain |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0, control first | 209.24 | 203.39 | 168.18 | 165.10 | +2.88% |
| 1, joint first | 204.09 | 197.14 | 177.22 | 158.83 | +3.53% |
| Both, summed | 413.33 | 400.53 | 345.40 | 323.93 | +3.20% |

Across the two devices, the joint version improved from 60,201 to
62,125 repeated games per GPU-hour and from 5,932 to 6,121 voluntary
decisions per GPU-second. Mean activity fell from 70.0% over 207
polls to 65.6% over 200 polls. Keep these repeats out of training
totals. The E373 menu-only gain was similar. Separate experiments
against stock cannot resolve the additional benefit of board
gradients. Prefer the simpler menu variant for a direct comparison
before adding complexity. Neither result measures playing strength.

### E376 · Preserve compact action inputs across display changes

The E356 event windows and E360 caption tests already cover rendered
prompts and logs. A separate dependency remained in compact profiles
with caption features. They mixed live print titles into the two
option codes and the acting seat's next previous-action row. A title
edit could change an old policy even when TypeScript and Rust agreed.

Keep `bench/rust/compact_titles.json` as the fixed vocabulary for
these legacy codes. Both encoders look up the visible print ID in
the same 613-entry map. Prices, destinations and public modes still
come from the decision. Keep existing values when editing display
titles. On a pool expansion add the new print IDs and review the
vocabulary test digest and checkpoint compatibility. Bundle the map
in new worker sources and include it in the evaluation control key.
Historical experiments continue to use their archived sources.

Changing a displayed operation title preserved its action pair
`[-23, 25]` and its next entry in zone 22 in policy and referee
observations. Rerunning E360 on 162 archived games verified 125,224
steps, 62,210 rows and 54,556 voluntary menus. The alternate history
with changed presentation matched on 2,384 sampled menus.

Recheck the whole rotation with `python -B bench/neural/current_replay.py
.neural/e210-pinned/scratch/0000.json --exe EXE --runtime bun
--workers 6 --repeat 1`. With the rebuilt E376 native debug executable
all 432 original transcripts passed, covering 335,484 steps and
172,505 policy rows with no recoveries. Fresh TypeScript verification
also passed for compact 8 and 9. Their projected digests differ on all
432 games, as expected for different address features. Reversing the
order reproduced each profile's own digests. Both preserved the exact
choices, voluntary and forced step counts and terminal results.

Registered-world search now restores per-card turn usage from the
complete ordered vector of visible limits. The four current multi-limit
definitions use one applicability condition per card. Reject a partial
vector because a filtered subset could identify the wrong ability.
Do not infer global event flags from labels. Two independent limits
were restored after actual play even with identical display labels.

The scripted Hard rival still uses the projected prompt as one
part of its optional-loop guard. Preserve that frozen opponent for
comparisons. This behavior is outside Scratch self-play. Keep the
opponent snapshot and regenerated controls tied to the engine revision
when measuring transfer across presentation changes.

### E377 · Sparse link reductions under concurrent load

E364 passed `python -B bench/neural/link_plan.py --results ATTEMPT`
on both devices. Each order passed the E359 preflight and the
historical workload, actions, referee, losses and complete training
state checks. The measured clocks include eligibility scans and
compilation during training.

| 4090, order | Control wall, s | Links wall, s | Control PPO, s | Links PPO, s | Rate gain |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0, control first | 214.09 | 197.59 | 174.28 | 155.50 | +8.35% |
| 1, links first | 195.40 | 203.08 | 166.73 | 162.08 | −3.78% |
| Both, summed | 409.49 | 400.67 | 341.01 | 317.58 | +2.20% |

The two-pass PPO time fell 6.9%. Total throughput rose from 60,767 to
62,104 repeated games per GPU-hour and from 5,988 to 6,119 voluntary
decisions per GPU-second. Mean device activity fell from 69.2% over
205 polls to 63.6% over 200. This is the same repeated workload as
E373 and E375. Keep the results out of the new self-play count.

All three candidate implementations shortened PPO on both devices.
The largest observed difference between their pooled rates was under
0.5%, smaller than the spread in their separate controls. Hold the
default unchanged. A longer direct comparison with independent
streams is needed to distinguish them. Avoid adding their speedups
together. The 100,000 target allows 248.83 GPU-seconds per 6,912
games. Even the lowest observed two-pass PPO total alone exceeds
that by 68.74 seconds. Work on learning cost as well as overlap.

### E378 · Separate upload and evaluation idle time from training

E367 staged a 21,996,947-byte input delta for a 115,711,297-byte
archive. Roughly four minutes elapsed between the staging marker and
the delta confirmation. That includes local preparation and remote
reconstruction. During one three-second interval the remote file
grew by 131,072 bytes. Both GPUs were idle then. The observation
does not establish whether the host, the route or the uploader
limited the transfer.

Prestage E372 from the E348 input directory on this worker. Both
E372 launches already use the same 125,070,599-byte archive. Their
verified shared input files are hard links to that immutable source.
Each plan still checks its own archive digest and copies the seed
to independent workspaces. No output, control or learner state is
shared. If an input is missing, use the normal staging path.

Recovered 3,722,679,884 bytes of duplicate input archives and Bun
runtimes from completed workers after checking terminal evidence,
inactive lanes, successful exits and matching input hashes. Recovered
another 2,440,950,096 bytes from 78 E344 intermediate worker copies.
Verified both local archive hashes, all 96 update hashes, terminal
journals, R2 completion markers, object sizes and ETags and the
selected worker files against their own receipts. Retained the
initial weights and updates 1, 8 and 16 on each worker, along with
both complete archives locally and on R2. Free space was 17.81 GB.

The structured E367 jobs then completed their full reference panels
and entered the transferred compact panels. The last 60 polls at
that check averaged 9.9% and 8.3% device activity. No training update
had committed in either job. Keep this time in the campaign clock
and separate from training throughput. Test scheduling immutable
reference evaluations alongside learning with independent CPU
budgets before changing any locked comparisons.

### E379 · Time a fixed reference panel during audited learning

E344's two checked terminal archives contain 2,760.30 device seconds
of training and 2,597.32 of evaluation. Evaluation used 48.5% of
that combined time. Interior device polls averaged 44.69% activity
during training (1,357 samples) and 8.72% during panels (1,267).
Of the panel time, 18,432 candidate games took 2,412.41 seconds,
2,016 cold controls took 143.73 seconds and 14,112 references
came from cache. The two immutable opening panels accounted for
386.56 and 377.17 seconds on the respective devices. Their combined
share of the campaign is an optimistic bound on savings from
overlapping just those panels. Keep the midpoint holdback intact.

Build from game/ with `python -B bench/neural/panel_pair_plan.py`,
then verify with `--check`. This reuses E367's exact 629 inputs.
Run `queue_panel_pair.py` from the recorded jobs, in separate
workspaces. For CPU recovery checks append `--smoke` and supply
the compatible local simulator via the existing `--exe` argument.
The two devices reverse the schedule order. A uses seed 491 and
B uses 499. Each device compares a warm compact development panel
followed by four updates with the same two workloads in parallel.
Both modes start new processes, reserve the same CUDA allocator
fractions (78% learner and 15% evaluator), and use the same 12
audit and 12 evaluation workers, 384 training slots, 144 openings
and two PPO epochs. The full reference populates the controls.
Each subsequent panel replays all 1,152 challenger games and
requires 1,008 control hits, including the frozen Past controls.
No confirmation data or new Imitation learner is involved.

Count 1,728 unique accepted games per device and 1,728 timing
repeats. Require identical ordered registrations, repairs, TS
receipts, choices, behavior and rollout digests, PPO records, RNG
states, checkpoint bytes and direct panel rows. Evaluate the shared
endpoint once. Compare the two complete child-process schedules
in `study.json`, including startup and final exit. The separate
full and endpoint panels are outside that ratio. Report learner
rates separately and include all panels for total research cost.
After recovery preserve committed updates, rerun evaluations and
withhold the timing result. Neither a resumed pair nor a fast panel
alone establishes an acceleration in sustained learning.

CPU checks on two 2-game updates per mode reproduced all four
checkpoints per seed. A repeated 1,598 voluntary decisions and B
2,157. Serial and concurrent schedules took 45.50 and 25.04 seconds
on A and 43.24 and 26.79 seconds on B. A second run from the final
bundled files measured 1.33× on A. B restored after one update and
returned no speed estimate. All eight checkpoint files matched
the originals. These small CPU runs establish correctness only.

For context, the first 16 updates in each E367 lane reached the
second verified backup. Each contributed 6,912 accepted games.
The control and scaled arms took 465.77 and 460.76 learner seconds,
including recovery, verification, two PPO passes, saves and the
marker overhead through the final update. That is 53,424 and
54,005 games/hour and 5,306 and 5,390 voluntary decisions/second.
Each recovered one game with no disputed result. The new reader
also passed on those real recovery records. PPO alone took 256.43
and 255.38 seconds per device. At this workload the 100,000 target
allows 248.83 seconds for the entire block. Improving evaluation
scheduling alone cannot reach it.

### E380 · Measure reuse inside changed checkpoint containers

A local transfer prototype used the E348 inputs to reconstruct the
E367 archive. Whole-member reuse needed 21,996,778 bytes. Matching
64-byte windows at 4 KiB intervals and extending only exact matches
in the two opaque weight files cut that to 2,781,041 bytes. All three
reconstructions matched the 115,711,297-byte compressed archive at
SHA-256 `ddf2bce2bc8ebb59de645844ffadb095c8e051bcf2d0a3b9e48951bf493ad387`.
The 44 ranges reused 20,728,235 raw bytes. With no Past donor the
E349-based comparison fell from 31,343,912 to 21,711,042 bytes.

These measurements cover local packaging only. The working uploader
still uses whole files. On a retained worker, identical inputs can
skip the data transfer entirely. E379 verified its shared E367 archive
on that worker before handoff. A range implementation would need
bounded spooling, independently verified donors, atomic fallback
and the existing final digest check. No checkpoint decoding belongs
in the transfer path.

### E381 · Audit structured memory through a change of presentation

Use `bun bench/neural/choice_equivalence.ts WORKLOAD.json --games 16
--stride 17 --perturb 16` on each of the first two compact-9 rounds
of E367 G control and H scaled. Supply the matching committed
`.choices.json` and `.audit.json` siblings. This test now changes
server and effect labels, removes projected messages and collapses
caption positions on the event stream. Typed causes, seat-local event
ordinals and ordered legal actions remain intact. Compare both
encoders and their independent per-seat histories on every encoded
step, including menus with one choice. Any changed row fails the
command. Private look, belief and sampled-world checks also exercise
collapsed caption positions.

The current TS referee matched all 1,728 games in these four rounds,
including 691,394 encoded decisions and 646,223 forced passes.
For the 64 stride-sampled games, both compact 9 and full v2 matched
on all 26,558 encoded rows over 49,276 steps. That included 23,508
voluntary menus and 130,662 options. A separate perturbation of
display titles also preserved those 64 compact audit receipts.

Keep the historical Guarded evaluator pinned. Changing projected
wording in an isolated single-decision diagnostic changed 174 of
5,291 Guarded selections across 16 fixed tapes. Hard and Medium
changed none on that sample. This diagnostic reset rival memory
at each position and applied the original taped action. It cannot
measure win-rate changes or exercise Hard's persistent optional-loop
guard. Do not mix controls or compare strength across changed
opponent snapshots without a fresh baseline.

### E382 · Resume the firing instruction after trashing its source

The first three E367 retries involved one missing rule. G control
and G longer stopped on round 2 deal 231 at step 159. H scaled
stopped on round 7 deal 102 at step 495. In each, Mycoweb's second
subroutine rezzed Stavka. The Corp then trashed the firing Mycoweb
to pay for Stavka's strength. The original GPU runs recovered those
games with the independent TypeScript worker before learning.

Use the existing trash window, including any Ob search and install.
Pay the strength bonus to the physical rezzed copy after returning.
Both a direct sacrifice and an install can remove the firing ice.
Use the same encounter continuation for both. Finish fire listeners
exactly once, skip the remaining subroutines of the departed piece
and restore the enclosing run. A surviving ice continues as usual.

The new unit test failed on the original refusal and passed with
immediate trash and with an intervening Ob choice. Rust passed 1,113
ordinary and 1,116 listener-enabled tests plus formatting and Clippy.
The TS reaction suite passed 1,039 cases, 74,802 decisions and
75,841 listener snapshots. Run with Bun, `--preload
./bench/rust/listener_preload.ts bench/rust/reaction_suite.ts
--verify EXE --listeners` and the listener-enabled executable.

Replay under `.neural/replay-e382` retained each accepted game and
the three actual failed prefixes of 47, 47 and 148 encoded decisions.
Complete the prefixes deterministically for diagnosis only. Windows
and the Linux training build matched all six TS traces over 6,602
steps and 6,608 states. The separate full-round Linux replay matched
all 1,296 accepted transcripts over 1,009,804 steps (518,724 encoded,
491,080 forced), including every policy digest and winner. Those are
existing games. Add none to the training count.

The Linux training executable SHA-256 is
`ed9901610137d68d75df0cdb14d6a21f9c5b00620d9328c1bc5843b2fe7b2179`.
Keep E367, E372 and E379 on their original inputs for comparison.

### E383 · Replicate short-term memory on the compact Scratch learner

E339 improved Runner against Medium and Guarded in four independent
full-profile starts. The comparison against Hard was inconclusive.
Test the same architecture in native compact-9 training, following
E223. Compare a GRU with the GRU plus attention over the preceding
eight observations of that seat. The additional 14,592 parameters
start with zero output. Keep both decklists and the original 245,760
game Scratch parent. Train both arms from that teacher-free source
with fresh AdamW. Past is an evaluation opponent only.

Build with `python -B bench/neural/compact_recent_plan.py` from
game/ and check with `--check`. Of 629 E367 archive members the
only replacement is the E382 Linux simulator. Run I (503) control
first and J (509) Recent first, with 319 for the new head alone.
Each arm has 32 full 432-game rotations covering all 613 prints,
13,824 games per arm and seed, 55,296 starts in total. The first
round repeats a matched opening in each pair. Use 384 slots, 12
streaming referees, credit overlap, two complete PPO passes at
3e-6, 16-step sequences and minibatches of 1,024. Both arms retain
ordinary prefill since the E367 no-prefill variant excludes relation
attention. Compare the matched arms for time and sample efficiency.

Check the complete common first rollout, actions, audit, value,
returns, advantages and the original GRU features. Preserve the full
augmented training hash separately. Use the native resumable boundary
for both arms, including optimizer, CPU and CUDA RNG and the extra
memory head. Replayed records must match their own committed files.
Report resumed timings separately. Keep comparisons within seeds.
Read the direct, 8-, 16- and 32-update panels only after both final
checkpoints commit. Use the same cached controls on 144 fresh
openings per seed. Report each seat against Hard and separately
against Medium, Guarded and Past. The primary replication measure
is the Runner change against Medium and Guarded at 32 updates.
Check both seats for regressions and keep confirmation sealed.

Two CPU rehearsals completed both arm orders, all 16 training games
and ten small development panels. The first 777 and 757 voluntary
decisions matched in each respective pair. The eight warm panels
reused all 112 controls and played all challenger games. In a separate
interruption check both arms reproduced the entire second checkpoint
byte for byte after restoring the first. These are execution checks.
The GPU learning effect and training cost are pending.

For the previous E379 timing study run
`python -B bench/neural/panel_pair_results.py ATTEMPT`. The reader
checks terminal hashes, workload pins, complete updates, reference
and endpoint games, controls and timing without loading weights.
It withholds the pooled comparison if either pair resumed.

### E384 · Two Runner value-horizon replications on the structured engine

G and H each completed three uninterrupted arms from the same
teacher-free transfer. Every arm committed 16 × 432 starts and two
complete PPO passes. The 41,472 accepted starts include the matched
first rollout three times per seed. Every later round also used the
same registrations and seed within that comparison. The verifier independently
recovered five stops and two disputes before training. No development games
reached the cap. Confirmation remains sealed.

Use the E367 result command with `--load`. On Windows, set
`$env:TRACE7_SCORE_WSL='Ubuntu-24.04'` for an exact Linux retry on
a score mismatch. In H longer-after, only the upper bound of the
Corp equal-mix paired interval differed on Windows, by one ULP.
The same Python scorecard under Linux reproduced all sixteen reports
exactly. The retry is opt-in and retains strict equality. Independently
verify the model, input, control, deal and audit hashes as usual.

Each cell below counts G / H wins at 6,912 games. Each rival supplied
144 paired openings per seed. Longer changes Runner critic decay from
.95 to .98. Scaled also changes its weight from 1 to .66. Initial is
the compact transfer before the first game.

| Seat | Rival | Initial | Control | Longer | Scaled |
|---|---|---:|---:|---:|---:|
| Corp | Hard | 47 / 42 | 48 / 52 | 46 / 53 | 54 / 56 |
| Corp | Medium | 82 / 78 | 86 / 88 | 95 / 80 | 97 / 86 |
| Corp | Guarded | 96 / 89 | 113 / 98 | 104 / 102 | 102 / 97 |
| Corp | Past | 77 / 72 | 87 / 88 | 90 / 94 | 88 / 95 |
| Runner | Hard | 35 / 46 | 37 / 45 | 38 / 53 | 48 / 44 |
| Runner | Medium | 51 / 67 | 72 / 67 | 70 / 72 | 68 / 75 |
| Runner | Guarded | 72 / 74 | 84 / 75 | 83 / 80 | 78 / 71 |
| Runner | Past | 93 / 93 | 101 / 100 | 102 / 94 | 106 / 105 |

Mean paired changes in percentage points versus control follow.
Each interval applies to the deals of one training seed. G and H
have independent openings. Two seeds give little information about
the distribution of training effects.

| Treatment | Seat | Rival | 3,456 | 6,912 | G endpoint 95% | H endpoint 95% |
|---|---|---|---:|---:|---:|---:|
| Longer | Corp | Hard | +6.6 | −0.3 | −9.6 to +6.8 | −7.6 to +9.0 |
| Longer | Runner | Hard | +2.4 | +3.1 | −7.2 to +8.5 | −3.0 to +14.1 |
| Longer | Corp | Medium + Guarded | +0.5 | −0.7 | −6.0 to +6.0 | −7.4 to +4.6 |
| Longer | Runner | Medium + Guarded | +1.0 | +1.2 | −6.6 to +4.5 | −1.9 to +8.8 |
| Scaled | Corp | Hard | +2.1 | +3.5 | −4.9 to +13.2 | −6.7 to +12.2 |
| Scaled | Runner | Hard | −2.4 | +3.5 | −0.6 to +15.9 | −9.4 to +8.1 |
| Scaled | Corp | Medium + Guarded | −1.0 | −0.5 | −6.3 to +6.3 | −7.0 to +4.9 |
| Scaled | Runner | Medium + Guarded | −2.4 | −1.0 | −9.4 to +2.5 | −4.8 to +7.6 |

Keep the original decay. Scaled gained 11 Runner wins against Hard
in G and lost one in H. It lost ten against Medium and Guarded
combined in G and gained four in H. Adding Past changed the mean
effect on that broader field to +0.5 points. Longer had a small
positive Runner estimate on both Hard and the field, with conflicting
seed effects on transfer. The large midpoint Corp estimate against
Hard disappeared. No policy is selected on this comparison.

| Endpoint gain per training hour, pp | Control G / H | Longer G / H | Scaled G / H |
|---|---:|---:|---:|
| Corp vs Hard | +5.4 / +43.6 | −5.2 / +57.7 | +30.3 / +75.8 |
| Runner vs Hard | +10.7 / −4.4 | +15.7 / +36.7 | +56.3 / −10.8 |
| Corp vs Medium + Guarded | +56.2 / +41.4 | +54.9 / +39.3 | +45.5 / +43.3 |
| Runner vs Medium + Guarded | +88.3 / +2.2 | +78.4 / +28.8 | +49.8 / +13.5 |

Rates divide change from the initial compact transfer by observed
training time. Arms took 462–578 seconds each. Do not extrapolate
these noisy rates to long runs. Total training wall was 3,035.02
GPU-seconds, including process startup, review of streamed games,
recovery and saves. That is 49,192 accepted starts per GPU-hour
(G 49,010 and H 49,375) and 4,911 voluntary decisions/s. The earlier
49,336 figure ended at the last update marker. PPO used 1,473.69 s,
rollout 1,203.98 s, credit 218.36 s, staging 108.35 s and saves
4.09 s. Both rollout and optimization need to improve for 100k.

GPU activity averaged 54.6 / 53.1% in training, 38.7 / 36.7% in
native play and 78.3 / 80.0% in PPO. It fell to 8.8 / 8.1% during
development matches. These are interior device polls. Development
played 18,432 challenger games and 2,016 controls, with 1,317 of
2,328 challenger arena seconds in read/wait. From device launch to
terminal backup, throughput fell to 25,571 starts per GPU-hour.
The next two jobs began about 142 and 92 seconds after their respective
receipts (24,584 starts per GPU-hour launch to launch). Check E372
and E379 for useful overlap before changing either schedule.

For the predeclared E383 memory trial run
`python -B bench/neural/compact_recent_results.py ATTEMPT` after
both terminal receipts. The reader checks the two distinct memory
digests, the common opening, training evidence and warm controls.
It recomputes paired changes from each rival's outcomes and uses
the actual checkpoint clock for each interval. Restarts suppress
hourly comparisons. Both orders, ten panels and the shared GRU
digests matched the CPU rehearsals.

### E385 · Recover the remaining horizon disagreements in Rust

Four of the seven E367 recoveries were the interrupted Mycoweb
case from E382, including the repeat in G scaled round 2. The
remaining three required different changes to shared simulator
state. All indexes here start at zero.

* G scaled 10/38 stopped at step 385. Charm Offensive selected
  Scatter Field with Hush attached. Use the normal uninstall path
  inside a Runner trash batch. Removing a host sends its programs
  to the heap in rig order, releases memory and retains the single
  offer for the actual trash targets.
* G scaled 15/137 matched the winner and all 1,413 steps. Two
  pump targets disagreed beginning at 1,258. Ob had replaced the
  unrezzed approached ice. Its physical copy remained an opaque
  Archives row. Preserve that address when rebasing the slot and
  clear it on removal. Only the visible target address survives.
  Changing the hidden print preserved the entire compact-9 frame.
* H control 3/39 lost a legal Archives access at step 1,389.
  Paying the SDS Drone Deployment cost removed Cupellation and
  released an upgrade hosted in an earlier breach. Share the
  single and batch release path. Keep track of which host just
  took its card from Archives in this breach, including across
  changes to rig positions. Releasing a card seen there this
  breach does not reoffer it. Releasing an older card or one
  accessed in the root adds the newly available choice.

The seven original inputs and seven independently accepted
replacements passed on Windows and Linux. There were 14 recordings,
13 distinct traces. Five original inputs stopped early. The disputed
H tape had 459 valid choices before an illegal index at step 1,429.
Use deterministic continuations only for diagnosis. All 16,151
menus and tensors and all 16,165 state and listener snapshots
matched. The Linux training executable also matched the original
audit digest, steps, passes and winner for every game in all seven
complete rounds, 3,024 archived starts and 2,363,631 steps including
1,225,007 encoded observations. The original accepted training data
and scores remain unchanged.

Rust passed 1,117 regular and 1,120 listener tests, Clippy in both
configurations and formatting. The TypeScript reaction comparison
matched 1,039 cases, 74,802 decisions and 75,841 listener snapshots.
The training binary SHA-256 is
`ec436033cb560eb6f5c8b5fc2d0d9b4c88f001bd1ecf0071640c2c0a842bd5b2`.
The 131 input manifest and operator replay checks are under
`.neural/linux-e385/`. Use the new simulator in a fresh plan only.
E372, E379 and E383 keep their predeclared builds.

### E386 · Pair serial and concurrent learning on each physical GPU

E372 compared one collector and one learner working in sequence
with simultaneous collection and optimization on independent
Scratch streams. Each device retained its own pair of seeds. The
other device ran the opposite schedule, then both switched. Each
schedule covered the same 6,912 accepted games, 16 full updates,
two PPO passes per update and all saves. Count the 13,824 timing
replays separately from new games. All matched actions, independent
TS audits, rollout and credit signatures, optimizer diagnostics,
generator states and saved checkpoint bytes had to agree.

Both orders passed `cycle_results.py` with complete clocks. Each
cell rates one device processing its own 3,456 matched game starts
in each schedule. Both schedules started and exited both child
processes. Each retained 2,424,166 voluntary decisions across the
two GPUs. The proof matched for every update.

| Device and order | Serial s | Concurrent s | Serial games/h | Concurrent games/h | Speedup |
|---|---:|---:|---:|---:|---:|
| 0 serial first | 266.44 | 204.20 | 46,696 | 60,928 | 1.305× |
| 1 concurrent first | 263.52 | 205.19 | 47,214 | 60,633 | 1.284× |
| Pooled per GPU | 529.95 | 409.40 | 46,954 | 60,780 | 1.294× |

The pooled times are sums of GPU-seconds. Voluntary decisions/s
rose from 4,574 to 5,921. Mean device activity rose from 50.4%
over 265 polls to 68.1% over 205. In 96 samples interior to the
overlapping phases it reached 80.1%. These are activity polls.
The experiment does not measure achieved FLOPS, steady-state
throughput over millions of games or evaluation throughput.

The schedules spent 248.16 GPU-seconds running both phases together
and saved 120.55 seconds overall. PPO alone grew from 240.77 to
325.17 seconds under contention. Native collection excluding the
scheduler wait grew from 198.08 to 264.64 seconds. Residual audit
wait fell from 30.49 to 7.26 seconds. Concurrent work left 51.94
seconds in collection alone, 103.20 in learning alone and 6.09 in
startup or gaps. At 100k games/hour the total budget for these
games is 248.83 seconds. Even perfect overlap at these measured
phase times would leave 351.36 seconds of learning.

Prefer concurrent independent streams in future compatible
training plans. Keep the one-learner memory gate and each stream's
own on-policy update boundary. Recheck exactness on longer jobs
and other model variants. Do not change pending E379 or E383
comparisons. Prioritize reducing PPO and simulator contention on
the same workload. GPU activity by itself is insufficient.

### E387 · Compare ambiguous action pairs across encoders

On each of the seven E385 workload files run E381's
`choice_equivalence.ts` with `--games 12 --stride 17 --perturb 12`
and `--start` equal to the recovered deal. All 84 accepted game
replays matched their receipts. Changing presentation, including
emptying the displayed log, preserved all 33,133 observations in
both encoders across 69,530 steps, 28,548 voluntary menus and
176,725 options. These are targeted replays with some common
openings. They give no population estimate.

For H control round 3 deal 124, at steps 158 and 161 full v2
grouped two Marjanah choices. Compact 9 grouped the same two plus
a third. Comparing entire groups counts one unmatched group on
each side. Comparing the actual pairs reveals two additional ties
in compact and none in full at each step. Keep the E360 metrics
and also count pairs in each partition minus those within its
intersections with the other partition. This needs one pass over
the grouped options per direction. A singleton omitted from the
other partition contributes no shared pairs.

Across the sample 81 compact groups and two full groups had no
exact group match. Compact alone tied 83 additional pairs. Full
alone tied zero. Both had 87 groups with exactly identical action
rows, all involving different physical copies. The proposed public
status experiment in E360 remains relevant. The diagnostic makes
no change to policy features, action order, game rules or results.

### E388 · Reduce catalogue gradients in encounter order on the GPU

E355 took the two read paths together. Here change just the backward
of the padded catalogue read in the original E349 learner. Encode
each design and its ordinal as a signed 32-bit sort key. Find the
start of each design by binary search. Use FP32 embedding bags to
sum the incoming gradients directly in that order, including real
zero IDs, detached dummy IDs and repeated tails. No index data has
to come back to the CPU. Reject more than 262,144 slots per lookup
or more than 8,191 padded identities. The two PPO passes, policy,
action order and simulator are unchanged. Never mix this historical
timing replay into new game totals or a strength comparison.

Run `python -B bench/neural/bag_plan.py` once beside the E349 package,
then `--check` to revalidate all 621 members and both launch orders.
The local CPU fixture is the E349 overlay with the pinned model
substitution and three additional modules from `bag_plan.BAGS`.
From that overlay run `bench/neural/bag_trial.py --cpu-smoke GAME
--order control-first` and again with `menu-first` (GAME is the
absolute game directory). Both orders matched across 32 tiny game
starts with final fingerprint
`fd6d28ed08f63694b02044c0379f6eab77b2b91ea4370e0cb6c450a2330eb788`.
The cancellation, strided, high-frequency and bounds fixtures passed
on CPU. The shared reader also reproduced E355 at 60,201 vs 62,125
games per GPU-hour.

Queued after E383. Require an independent CUDA preflight on **each**
device, two complete gradient reductions per minibatch, matching
rollouts and matching learning evidence before accepting any timing
via `bag_plan.py --results ATTEMPT`. A CPU proof or another trial's
proof is invalid. The old wire label `menu` maps to `bags` only in
this experiment. No CUDA result or speed claim yet.

### E389 · Warm panels and independent learning on the same GPU

Run `python -B bench/neural/panel_pair_results.py ATTEMPT` with
the E379 archives and device polls. On this Windows operator set
`TRACE7_SCORE_WSL=Ubuntu-24.04` for the exact Linux interval checks.
Both seeds finished without restore. The reader accepted all eight
paired updates, including both PPO passes, every action, repair,
referee receipt, behavior, RNG and saved checkpoint. Every direct
panel game matched byte for byte. Each seed used zero cached controls
at full and 1,008 at each subsequent panel. Both terminal archives
and all six transfers verified.

| Warm panel plus four updates | Sequential | Concurrent |
| --- | ---: | ---: |
| A elapsed seconds | 309.13 | 201.57 |
| B elapsed seconds, reverse order | 320.42 | 200.15 |
| Sum of learner process seconds | 276.26 | 332.34 |
| Sum of panel process seconds | 353.29 | 401.72 |
| Sum of elapsed GPU seconds | 629.55 | 401.72 |
| Accepted games per GPU-hour in window | 19,763 | 30,971 |
| Voluntary decisions per GPU-second | 1,931 | 3,026 |
| Mean polled device activity | 24.64% | 44.37% |
| Device polls | 315 | 200 |

Both orders favor concurrent work (1.53× and 1.60×, pooled 1.57×).
Count the same 3,456 accepted starts and 1,215,528 voluntary decisions
on each schedule. This includes the warm panel's time and excludes
its games. The evaluator finishes last on both devices. Concurrency
costs training speed when considered alone, from 45,036 to 37,436
games per GPU-hour including learner startup. Audited rollout time
rose from 118.18 to 153.78 seconds and PPO from 121.28 to 141.05.
Use overlap for a required panel on an immutable checkpoint. Let a
learner continue while a slow panel finishes where its result is
not a prerequisite. Keep promotion and confirmation boundaries.
Do not add extra panels to raise activity. E386's two-learner
schedule and this one have different workloads.

Full and endpoint panels cost another 466.84 and 298.00 summed
seconds. From full start to endpoint exit, A took 891.89 and B
906.80 seconds. Counting only 3,456 unique training games over
both schedules and all panels gives 6,917 per GPU-hour for the
whole measurement exercise, before provisioning and backups.
These are two short runs, insufficient for a sustained rate.

The direct compact parent and its four-update endpoint played
the same 144 development openings per seed and opponent.

| Seat | Hard /288 | Medium /288 | Guarded /288 | Past /288 |
| --- | ---: | ---: | ---: | ---: |
| Corp | 88 → 101 | 153 → 178 | 199 → 204 | 163 → 168 |
| Runner | 94 → 70 | 132 → 125 | 161 → 165 | 191 → 203 |

Both seeds lost Runner wins against Hard (46 → 39 and 48 → 31).
The three other Runner opponents combined rose from 484 to 493
wins in 864 games. These endpoint changes concern short training
and opponent transfer. The concurrent and sequential weights are
identical. Do not promote a model from this timing experiment.

### E390 · Which structured facts distinguish physical copies?

From game/ collect the seven E385 inputs in PowerShell with
`$inputs = Get-ChildItem .neural/replay-e382/horizon-*.audit.json |
Sort-Object Name | ForEach-Object { $_.FullName.Replace('.audit.json','.json') }`.
Run `bun bench/neural/copy_status.ts --games 24 --stride 17 --start replayed $inputs`.
Use 12 for the E387 subset and `--start 360 .neural/e210-pinned/scratch/0000.json`
for the Crew positive control. First verify each TS receipt. Replay
the recorded actions on the same two registrations. Rebuild each
seat's state at every encoded observation, including forced ones.
Count pairs of indistinguishable actions that a single additional
visible fact separates. A selection counts a menu where the actual
move belonged to a group split by that fact.

Read `transcript.eventWindow(side)` only at the acting seat's
decisions. Compare the retained suffix with a per-seat cursor that
remembers typed ability links to a physical copy since the turn
began. Missing turn starts, gaps and rewinds discard knowledge.
A linked action can have several events. These are binary flags,
never usage counts or a claim that an ability is now unavailable.
Handles join visible objects only and never become features.

All 168 games verified over 147,177 steps, 73,313 encoded observations,
63,950 voluntary menus and 384,633 options. Sampled openings overlap.

| Additional information | Compact pairs | Compact selections | Full pairs | Full selections |
| --- | ---: | ---: | ---: | ---: |
| Spent flag or ordered turn and run limits | 0 | 0 | 0 | 0 |
| Installed this turn | 179 | 11 | 0 | 0 |
| Typed ability link in visible suffix | 408 | 30 | 357 | 28 |
| Typed ability link retained by ordinal | 537 | 34 | 473 | 30 |
| Other actions on the copy | 0 | 0 | 0 | 0 |

Memory covered 11,086 of 11,089 compact tied menus back to turn
start, up from 10,152 with the suffix alone. All previous counts
reproduced after switching the diagnostic to direct transcript
access. Installation recency separated every compact-only pair
in both samples. Only 11 of the 169 affected menus picked a member
of a split group. The Crew control did distinguish a spent copy.
Keep these as information diagnostics. Training an extra input
solely to fix copy ties has limited support here. These counts
cannot measure a wider benefit of remembered board state or a
change in wins. No live policy or opponent changed.

### E391 · Train against an earlier version of the same Scratch learner

The E389 transfer split motivates a general opponent diversity test.
Use a current frozen clone in the control arm and an older clone in
the treatment. Neither arm trains on a teacher, a scripted opponent
or the reserved evaluation rival. Choose the rival seats before
seeing any draws, outcomes or actions. At 432 deals, use 324 ordinary
self-play games, 54 with the frozen Corp and 54 with the frozen Runner.
Each update retains 378 learner sequences per seat. Compare equal
games, learner decisions and elapsed time separately. The smaller
PPO population makes a direct comparison against ordinary two-seat
self-play insufficient to isolate the effect of the older weights.

The isolated overlay in `lagged_trial.inject` accepts the pinned
E367 training source. Use the standard queue_catalogue worker with
`--rival-lag 0` or `--rival-lag 8`, packed rollout and streamed audit.
Omit speculative credit. At iteration i (zero-based), read the
weights after max(0, i − lag) completed updates of this same arm.
Check the initial digest or the corresponding ready marker. Load
in place, keeping separate graph and recurrent storage for each
network. Both arms pay for the split. Sample the merged scores in
the original order. Use the original deal number to select the rival
on every TS recovery even when local game numbers change.

Record and verify both seats. Check terminal labels and bind the
ordered tensor bytes and actions to the accepted referee digest
before removing any seat. Keep the full rollout and unfiltered
behavior hashes. Publish the learner-only behavior hash and counts
for the optimizer. Both complete PPO passes must agree with this
population. An excluded seat contributes no losses or observations
to the learner's sequence. Its actions still affect the game.

Rehearse from game/ with a completed E379 CPU pilot, the same local
Bun and Rust binaries, one CPU thread per numerical library and
CUDA disabled. Run `python -B bench/neural/lagged_smoke.py
.neural/pilot-e379-2 .neural/lagged-e391-proof` with a new output
directory. The small fixture repeats the two registration pairs
four times with different deals. The first eight games matched
exactly across arms including model tensors, AdamW, the two PPO
reports and all 2,528 learner decisions. Metadata records different
lags, so the arm containers differ. On the next eight, only deal
index 2 changed, with the frozen Runner. The arms retained 3,505
and 3,504 decisions. Restoring the first control update reproduced
the second checkpoint byte for byte
(`42c6c47ddf39ed6b1857e069f1522c317140eb90c8356ec6769e5178e79d3347`).
The second control referee records, chosen moves, learning and RNG
matched. Timing naturally differed. The smoke reaches a one-update
age difference only. The schedule test checks the first transition
past eight updates. CUDA, sustained training and playing strength
remain to be measured on fresh rotations and multiple seeds.

### E391a · Recover a replay diagnostic and share access restrictions

In E383 J, recent update 23, deal 419 invoked Ansel 1.0's third
subroutine from Archives through Nanisivik Grid. Rust stopped at
the 586th selection (step 1,026). TypeScript supplied a complete
accepted retry. Its 407 choices are the training evidence. A separate
31-choice continuation of the failed prefix only exercises the
simulator. It contributes zero training games.

Represent the run's access restriction in the shared printed
instruction interpreter. The effect applies wherever the subroutine
fires, including copies. It leaves the run running, prevents trashing
and stealing throughout access, and does nothing outside a run.
The listener-enabled library suite passed 1,096 tests. The two
traces matched the frozen E367 and current TS engines over 1,909
ordered menus and tensors, 1,911 state and listener checks, and both
policy wire hashes. The locked E383 and E392 binaries stay frozen.

The worker inherited stderr from the JSON metrics writer. The
diagnostic about the unsupported row made the post-training summary
fail. All 32 updates had already committed. After checking every
file digest, 192 committed log records and the single extra line,
preserve the original logs separately and let the exact worker
reconstruct the metrics from its ready markers. J resumed on the
same GPU in its second arm. Keep the outcomes subject to the usual
final checks. Exclude the interrupted run from uninterrupted timing
comparisons. The new E392 worker stores diagnostics in separate
append-only log files and checks trainer exit before launching a
deferred panel.

### E391b · Restore hidden worlds independently of reminder text

Open-list search reconstructs installations and lasting declarations
before testing the legal menu. Previously, replacing only the English
Mitosis reminder changed a fixture from four valid worlds to zero.
Compare the multiset of visible physical source and target links,
server IDs and run-end flags after restoration. The restoration step
checks the typed suppression lifetime. Reject missing links, missing
or extra effects, ambiguous targets and declarations for which the
sampler has no reconstructible card or server. A rendered value
cannot stand in for the missing rule.

The four Mitosis samples survive changed text and reversed reminder
order, with both rezzes still locked. All four Klevetnik samples
preserve the suppression without the reminder. Missing-source and
missing-suppression cases fail closed. All 75 focused tests passed.
This only affects search with registered lists. The training actors
do not use this sampler for ordinary self-play. Leave the historical
rivals and their controls pinned. The Hard and Medium optional-loop
guard still includes projected text and Guarded reads prose. These
are evaluation dependencies separate from the policy tensors.

### E391c · Recover an interrupted summary and reclaim closed deployments

E383 I received another diagnostic on stderr in the second arm at
update 14, deal 279, step 327. All 64 updates checked against their
files. The 192 second-arm entries agreed with the markers. Preserve
the original report, exit marker and mixed log before resuming the
unchanged worker. Both histories now count as restored runs. Check
their development results independently of timing. The reattached
observer verified 60 I and 52 J updates in its latest snapshots.

Use `retire_inputs.retire(ssh, root, launch)` only on an inactive
deployment with verified terminal receipts, a complete local input
package and exclusive control of staging. Verify the exact plan and
archive before preview. The default keeps the shared delta seed.
For a retired base only, pass `seed=True` consistently to preview
and removal. Pass the resulting token as `commit` to recheck file
identity, digests, inactivity and terminal status. Leave any
unexpected path, link, replacement or changed marker alone.
No general workspace deletion or age cutoff. On this host six
completed plans released 1,788,225,276 bytes. A separate pass verified
the local and R2 archives for 22 more old checkpoint copies and
removed 688,473,104 bytes from the worker. Keep the original archives.

E388 is eligible for a recorded rejection only on a matched pair of
disposable timing jobs with empty output lists. The exact final
checkpoint mismatch message must be present. Keep the original
failure log and digest. A CUDA preflight failure, unrecognized
exception, missing receipt or failure of a learner still stops
the queue.

### E392 · Compare a current rival with an eight-update rival

E391 established the seat filter. Launch two independent development
rotations from the teacher-free 245,760-game Scratch checkpoint.
A uses seed 521 and control first. B uses 523 and the older rival
first. The control freezes a copy at each update. The treatment uses
the most recent verified weights available eight updates earlier,
clamped to the parent. Use the same 324 ordinary games plus 54 per
frozen seat, giving 756 learner sequences per update in either arm.
Require a common first update including actions, both full and masked
behavior hashes, model, AdamW, PPO reports and RNG. Use fresh AdamW at
3e-6, two PPO passes, 384 slots and 12 streaming referees. Disable
speculative credit and skip prefill. Each of 32 rotations per arm
covers all 613 training prints. Count 55,296 planned starts. Matched
first updates are repeated by design. No teacher, Hard strategy or
reserved Past weights participate in training.

Use the frozen E367 TS reference and the E385 native binary. The
registration fingerprint is the same as E383. Check each seat's
complete accepted trajectory before excluding the rival contributions.
The operator can recheck all receipt hashes and counts without loading
a checkpoint. The worker checks tensor equality at the common opening.
On restored runs omit comparative timings.

Per seed use 144 new development openings covering the 12 by 12 family
grid. Evaluate both seats against Hard, Medium, Guarded and Past on
the initial policy and each arm after 16 and 32 updates. Each panel
has 1,152 challenger games and 1,008 reference games, with all warm
references loaded from the seed's own cache. Compare both arms per
opponent and seat, including independent Medium plus Guarded and
transfer with Past. Compare paired intervals within each seed, gains
per hour, and learner decisions. Do not pool all openings as if they
were independent training replicates. Leave confirmation closed.

After a first committed update, overlap the initial panel with the
first learner. Pair the first verified endpoint with the other
learner. Cap the two CUDA allocators at 80% and 13%. Defer the panel
until training exits if resuming or the first update exceeds 16,384
MiB. One panel at a time owns the cache. The second endpoint and
both midpoints follow training. Keep training metrics and replay
diagnostics separate on failures and resumes. Overlap measures time
inside both child processes. E389 supplies the scheduling comparison.

From game/ build with `python -B bench/neural/lagged_plan.py`, then
revalidate with `--check`. All 632 members and the three preceding
packages and launchers checked. On CPU the two-round smoke used eight
distinct deals per update and two openings per panel. The matched
openings had 2,441 and 2,639 learner decisions. An uninterrupted A
and a restarted B (three of four updates already saved, no cached
panels) matched all eight checkpoint byte hashes, referee rows,
actions, PPO evidence, RNG and ten sampled panels against fresh
pilots. The smoke cannot establish the eight-update effect or CUDA
speed. The real pair is queued after E388. For complete terminal
receipts run `python -B bench/neural/lagged_results.py ATTEMPT`
with `TRACE7_SCORE_WSL=Ubuntu-24.04` on this Windows operator.

### E393 · Handle simultaneous Corp trash in the shared rig removal path

E383 I, recent update 14, deal 279 asked Game Over to trash hardware
when the Runner had no credits. The existing native guard supported
a subset of programs. Match the TS batch order for a whole set of
physical targets. Move direct targets first, then process the hosts
breadth first. At each host handle installed children before held
cards. Update modifiers once, preserve Corp attribution, and only
then renumber the survivors. Memory replacement uses the same
movement path. Retain the separate unsupported guard if subsequent
loss of memory forces an unresolved overflow.

The failed prefix with a diagnostic continuation (413 steps total)
and the independent 837-step accepted retry agree with TS over
1,250 ordered menus and tensors and 1,252 listener snapshots. The
accepted retry chose a draw instead of the failing line. The
diagnostic contributes no additional training games. All 1,098
listener-audit library tests passed, including a saved middle card,
the three unsaved hardware targets and held contents in host order.
Keep pinned comparisons on their original builds.

### E394 · Resume a Runner install at its original timing point

In E383 J, control update 30, deal 211 a rez from Send a Message led
to a Daily Casts install and an outside payment. The Corp had a
Shackleton Grid damage decision before the card could enter play.
Keep the physical source in focus, preserve the interrupted run phase
through any resulting damage, and return to the pending Runner install
after a decline or survival. A lethal result ends the game before
placement. Move the common timing resolver into `run/timing.rs` so
the engine, verifier and tensor encoder read the same rule state.

The first 175 recorded actions led to the interruption. Diagnostic
continuations took 335 steps for Yes (flatline) and 1,235 for No.
Only the separate accepted retry counts toward learning. It ran for
972 steps including 566 encoded decisions and 406 forced passes.
The frozen E367 and current TS referees and Rust agreed on menus,
observations, listeners and wire hashes. All 1,099 Rust library
tests passed, including a second parent where damage itself creates
a choice. J's logs were reconstructed from all checked updates on the
same worker after the diagnostic interrupted its second summary.

Extend `choice_equivalence.ts` to remove the persistent effect and
value reminders in addition to removing caption lines, changing
prompts and labels, and collapsing the caption offsets. Run against
the complete accepted tapes in E383 J recent 23, I recent 14 and J
control 30, each with `--games 432 --stride 17 --perturb 432`
and respective starts 419, 279 and 211.

| Round | Steps | Encoded rows | With reminders | Changed compact / full |
| --- | ---: | ---: | ---: | ---: |
| J recent 23 | 366,799 | 198,319 | 942 | 0 / 0 |
| I recent 14 | 357,612 | 191,314 | 1,069 | 0 / 0 |
| J control 30 | 362,508 | 196,450 | 1,517 | 0 / 0 |

All 1,296 receipts matched. Neither profile changed on any of the
586,083 encoded rows, including 503,309 voluntary menus and
2,897,639 options. These checks keep the legal action order and
seat-local typed evidence fixed. Changing order or removing a
semantic field is a separate compatibility question. The matched
outcomes are replay checks, with no new wins credited.

### E395 · Check the Linux training build on ten complete rotations

Build the uninstrumented release binary from commit `0a3c0424` using
Rust 1.97.0 for x86_64-unknown-linux-musl, offline with Cargo.lock,
the 132 source and data files normalized to LF, and the same remapped
paths as E385. The static executable is 4,713,224 bytes with SHA-256
`0007b07809fe047b5f23878a59cadc37772fb794a90b0e39a8478581368d20d9`.
The operator manifest digest is
`8ce2934b1a4414c2a0161385a17da600866255145d54be55c22c8ad52e757bd3`.
Build and diagnostic outputs stay outside Git.

From game/ on this operator run
`wsl -d Ubuntu-24.04 --exec python3 -IB .neural/linux-e394/check.py`.
Replay E394's three complete rounds and E385's seven complete
rotations with the original ordered actions. Require the v9 policy
wire, empty target channels, exact population and a terminal outcome
for every game. Hash each ordered decision frame and chosen index,
then compare the digest, winner, step and pass counts against the
TS referee. All 4,320 games matched over 3,450,550 steps, comprising
1,811,090 encoded decisions and 1,639,460 forced passes. The seven
earlier streams also matched E385 byte for byte by SHA-256. These are
accepted tapes. The failed prefixes and diagnostic continuations
have their own checks in E391a, E393 and E394. Keep E383 and E392 on
their frozen binaries.

One presentation limit remains measurable. In E394 each encoder
needed a local ordinal for alternatives in 386 of 503,309 voluntary
menus. A group member was selected in 376. The perturbation changes
captions and leaves that order intact. Reordering otherwise identical
alternatives needs a stable public semantic identifier before it can
be considered equivalent. Never substitute private choice values.

### E396 · Short-term attention did not replicate on compact Scratch

Both E383 terminal archives and all 13 R2 generations verified on
the original worker. Run `python -B bench/neural/compact_recent_results.py ATTEMPT`
from game/ with `TRACE7_SCORE_WSL=Ubuntu-24.04` on this operator.
The first 155,015 and 156,671 decisions matched within I and J,
respectively. All four arms passed 32 updates and two PPO passes per
update. The referee accepted 55,296 training starts with 20,806,291
voluntary decisions, including five replayed games, two disputed.
All 14 panels finished uncapped. Each seed played 1,008 fixed
controls once, then reused them six times. All 16,128 candidate
games were live. The scheduling and summary interruptions make
both pairs unsuitable for a per-hour comparison.

Each cell lists baseline GRU wins followed by GRU plus attention
wins at 13,824 training games. Each single rival has 144 openings
per seed and seat. Transfer combines Medium, Guarded and Past.

| Seat and rival | I (503) | J (509) | Recent minus GRU, pp I / J |
| --- | ---: | ---: | ---: |
| Corp Hard | 53 → 52 | 53 → 52 | −0.69 / −0.69 |
| Corp Medium | 90 → 99 | 86 → 82 | +6.25 / −2.78 |
| Corp Guarded | 119 → 117 | 110 → 106 | −1.39 / −2.78 |
| Corp Past | 88 → 99 | 96 → 91 | +7.64 / −3.47 |
| Corp transfer | 297 → 315 | 292 → 279 | +4.17 / −3.01 |
| Runner Hard | 49 → 45 | 52 → 52 | −2.78 / 0.00 |
| Runner Medium | 67 → 72 | 79 → 69 | +3.47 / −6.94 |
| Runner Guarded | 81 → 80 | 79 → 74 | −0.69 / −3.47 |
| Runner Past | 106 → 94 | 111 → 110 | −8.33 / −0.69 |
| Runner transfer | 254 → 246 | 269 → 253 | −1.85 / −3.70 |

The primary Runner comparison against Medium and Guarded was
148 → 152 of 288 in I (+1.39 pp, paired 95% interval −4.87 to
+7.64) and 158 → 143 in J (−5.21 pp, −11.22 to +0.80). The mean
was −1.91 pp. At eight updates the estimates were +2.08 and +1.74,
and at 16 they were −0.35 and +2.43. Every endpoint interval in
the table includes zero. These intervals group opponents within
each opening and condition on a single training seed.

Keep the ordinary compact GRU. The four earlier full-profile starts
in E339 used different observations. Do not pool them with I and J.
The baseline itself improved from 82 to 106 of 288 against Hard as
Corp and 83 to 101 as Runner. That leaves both seats well below the
70% target. Keep confirmation closed.

### E397 · Measure missed public runs between encoded observations

Compact 9 increments a server count when the observed target changes.
That approximation survives changes to captions but can miss a run
between decisions or count a redirect as another start. Compare the
same ordered actions against the Runner's structured event window
after **every** applied step. Reset on the Corp turn event, count a
start at its original server and a successful outcome at the actual
destination. An unsuccessful run can still reach a server. Check only
whether a server with a declared success is missing its reached flag.

From game/ run `bun bench/neural/run_evidence.ts --games 48 --stride 17 --start replayed .neural/nanisivik-e392/0023.json .neural/edge390-trash/0014.json .neural/shackleton-e393/0030.json`.
All 144 sampled development tapes verified across 114,331 steps,
45,742 encoded Runner decisions, 17,998 bypassed Runner passes,
2,922 run starts, four redirects and 2,187 successful outcomes.
Fourteen windows would have dropped intervening evidence if sampled
only at encoded Runner decisions. No per-step gap occurred.

| Voluntary Runner menu | Compact 9 | Also observe forced passes |
|---|---:|---:|
| Different visit count, all 38,770 menus | 890 | 14 |
| Different visit count, 7,565 actions outside a run | 370 | 6 |
| Missing reached flag after success, all menus | 130 | 130 |
| Games with any visit count mismatch | 73 | 4 |

Both diagnostic trackers see the same prior selected action. Neither
changes the learner or the Rust wire. Including passes eliminates all
878 undercounts in this sample. Fourteen menus include an overcount,
two of those also include an undercount on a different server. Account
for each redirect once. Test a separate profile using typed starts and
outcomes in TS and corresponding rule transitions in Rust before
changing historical checkpoint semantics. No strength inference follows
from the diagnostic.

### E398 · Train four independent Scratch learners under overlap

E386 timed four updates per learner. E396 found the compact GRU
improved over its initial transfer. Test whether improvement continues
beyond update 16 and how much of the scheduling gain survives longer
training. Use the common teacher-free Scratch parent at 245,760 games,
the same E367 transfer, compact 9 with forced passes and the E395
Rust simulator. Keep the full two passes of PPO, 3e-6 step size,
384 slots, 12 streaming TS referees per active collector, 16-step
sequences, minibatches of 1,024 and the no-prefill learner.

Use seeds 541 and 547 on A, 557 and 563 on B, with distinct chance
streams. Each schedule has the same ordered registration pairs,
covering 613 prints every update. Each learner plays 40 rotations
of 432 games, for 69,120 starts overall. The gates alternate collection
and learning on independent streams while preserving each learner's
own on-policy updates. The child deadline is 4,200 seconds. Only one
collector and one optimizer may run per GPU. Release both learner
processes before starting development panels. Measure verified games
and voluntary decisions per GPU-second from coordinator startup
through both exits, including gating, audits, repairs and saves.
Report panel costs separately. Withhold pooled speeds after any restart.

Read the direct transfer and each learner at 6,912 and 17,280 games.
The primary contrast is update 40 minus 16 on the same openings by
seat against Medium and Guarded together. Check each separately,
the complete transfer group, Past and Hard. Report each training seed
with its own paired interval. The two learners on a device share the
144-opening development grid and controls. There are only two distinct
grids. No pooling to manufacture narrower intervals. Confirmation
remains sealed.

Run `python -B bench/neural/curve_plan.py` in game/ and recheck
with `--check`. All 629 members and both original launch packages
(E383 and E392) checked. Each new schedule reproduced its full
16,598,764 bytes and the common registration digest. Two CPU
rehearsals completed all eight updates, 16 games and ten miniature
panels. The full CUDA duration and playing strength remain open.
After both terminal receipts, use
`python -B bench/neural/curve_results.py ATTEMPT` with
`TRACE7_SCORE_WSL=Ubuntu-24.04` on Windows.

The E383 handoff freed 3,779,077,688 bytes on the worker after
verifying both local terminal archives and the unchanged R2 objects.
The preview and commit agreed on 60 intermediate copies per GPU.
Both arms on each device retained their update 16 and 32 weights,
confirmed by a separate file listing. The complete archives retain
all updates. See [worker checkpoint cleanup](CLOUD.md#reclaim-completed-worker-checkpoints).

### E399 · Ordered catalogue reductions on the two 4090s

Both E388 terminal archives passed
`python -B bench/neural/bag_plan.py --results ATTEMPT`, including
the CUDA proof on each device and the original ordered action,
audit, PPO and complete checkpoint evidence. Count 6,912 timing
starts per variant and zero additional training games.

| Games per GPU-hour | Original | Ordered catalogue bags |
| --- | ---: | ---: |
| Device 0 | 59,007 | 61,190 |
| Device 1 | 62,463 | 62,381 |
| Pooled by GPU-seconds | 60,686 | 61,780 |

PPO dropped from 343.82 to 328.13 GPU-seconds (4.6%), with reductions
on both devices. Total elapsed fell from 410.03 to 402.77 GPU-seconds.
Voluntary decisions per second rose from 5,980 to 6,087. The overall
gain was 1.8%, with essentially no change in the second order.
Activity averaged 70.8% over 205 control samples and 68.1% over
201 treatment samples. For samples inside both concurrent phases the
respective means were 76.2% and 79.0%. The activity percentage alone
would have ranked these variants in the opposite order.

Keep E398 on its ordinary catalogue implementation. This short
measurement does not establish a sustained improvement. The
100,000 target would allow 248.83 GPU-seconds for this workload,
less than either the 348.65 seconds spent learning or the 317.67
seconds in rollout even if overlap were perfect. Further gains must
address both phases.

### E400 · Check the same public run transitions in both engines

For E397's same three rotations, collect the Runner's audience-filtered
typed events after every step. Emit the original destination of each
run start and actual destination of each successful outcome. Include
the one-based engine step, including forced passes, and preserve
multiple events on a single step. In Rust instrument the rules at the
initiation and success transitions under `listener-audit` only. Replay
the original registrations, seed and ordered choices. Reject a changed
event, step, server, outcome, extra or missing choice, repeated seed
or incomplete population.

From game/ use E397's command with `--games 432` and add
`--trace .neural/runs.jsonl` for a new create-only trace. In a shell
with stdin redirection run
`cargo run --offline --locked --manifest-path bench/rust/Cargo.toml --features listener-audit --example run_evidence -- 1296 < .neural/runs.jsonl`.
The three files concatenated in E397 order had SHA-256
`1a3904646fc2aacaa6f552e476f04a6188f1f7607a87e19fad1efb3892dc8aab`.
All 1,296 games agreed over 1,086,919 applied steps, 586,083 recorded
choices and 500,836 forced passes. Each of 49,249 run events agreed
at the exact step. The 81 redirects did not count as new starts.

| Public destination | Starts | Successful outcomes |
|---|---:|---:|
| HQ | 8,195 | 5,681 |
| R&D | 10,135 | 7,338 |
| Archives | 4,326 | 3,780 |
| Remote | 5,942 | 3,852 |
| Total | 28,598 | 20,651 |

Of 375,385 voluntary Runner menus, the compact count differed from
typed starts on 8,981 (2.39%). Including forced passes cut this to
334. Of 72,335 action menus outside a run, 3,676 differed, falling to
85. Neither approximation captured the reached flag after a public
success in 1,596 menus. There were 97 event-window gaps when checking
only encoded Runner rows. No per-step gap occurred. This supports
using the original transitions for future features while retaining
compact 9 for historical checkpoints. These games were already
counted in E394. Neither the policy nor the training binary receives
an event tape.

### E401 · Separate evaluation and training in the GPU activity samples

In the opening of E392 on the dual 4090 host, each learner had six
Rust policy threads and twelve streaming TS referees. Each concurrent
development panel added twelve TS workers. The shared CPU quota
allowed 30.72 cores. Compare the first twelve update markers per GPU
with the two-second monitor, keeping samples with both slots busy.
Use the later first update marker plus three seconds through the
earlier last direct panel file write minus three seconds as a proxy
for simultaneous panels. Start the second window six seconds after
the later last direct write. Include an update only if its entire
logged timer fits the window.

| Window | Samples | GPU 0 / 1 active | Mean cores | CPU periods throttled | Updates 0 / 1 | Games per GPU-hour |
|---|---:|---:|---:|---:|---:|---:|
| Both direct panels | 178 | 35.3% / 34.4% | 23.24 | 23.0% | 5 / 5 | 30,600 |
| After direct panels | 85 | 47.1% / 42.1% | 12.12 | 0% | 4 / 3 | 43,697 |

All included updates verified 432 games with zero replays. Mean
update duration fell from 50.82 to 35.59 seconds. Native collection
fell from 21.51 to 16.22 seconds, residual audit wait from 4.01 to
2.39 and the two PPO passes together from 17.73 to 13.15. Rates
divide verified games by summed update seconds. These provisional
windows exclude startup, partial updates and panel completion costs.
They cannot establish sustained throughput or the benefit of
serializing evaluation. Policies, deal lengths and warmup also vary.

Test lower CPU scheduling priority for evaluation workers against
ordinary overlap and serial evaluation. Hold the panel layout,
cold controls, seeds and learner constant. Compare full elapsed time
through both evaluation and training, verifying decisions, outcomes
and weights. Keep the locked E392 and E398 schedules unchanged.

### E402 · Train with exact seat-visible run history

`manual-compact-10-pass` is an opt-in observation profile. For the
Runner only, server column 16 counts actual starts at the original
destination this turn. Column 17 records a declared success at the
final destination. A redirect does not count as another start. A
breach without success no longer sets that bit. TS consumes the
Runner's structured event window after every applied move and rejects
gaps. Rust updates two counters at the corresponding rules transitions.
Neither changes previous-answer encoding, root age, the GRU clock,
legal moves, the Corp inputs or the two deck registrations. Existing
profiles and checkpoints keep their original meaning.

From game/ run `python -B bench/neural/current_replay.py --structured-runs --runtime bun --workers 6 --repeat 2 --exe SIM .neural/nanisivik-e392/0023.json .neural/edge390-trash/0014.json .neural/shackleton-e393/0030.json`
with the release policy binary. Both profiles matched the independent
TS wire for all 1,296 E400 tapes and repeated exactly in reversed order.
The projection changed for 263, 266 and 261 games respectively. All
586,083 answers, 500,836 bypassed passes and terminal results held.
These are fixed actions, with no claim about learned play.

For a matched comparison, call `horizon_inputs.prepare(Path.cwd(), model.schema(2, 'bun'))`
in an isolated workspace containing the two E367 originals. Use
`python -B bench/neural/native_trial.py OUTPUT --run-order structured-first --training-seed 569 --seed runs-402-a --deals runs-402-dev-a --scratch .neural/long-f/horizon-scratch.pt --past .neural/long-d/horizon-past.pt --runtime bun --exe SIM --packed-rollout --defer-hashes --persistent-audit`.
Use `current-first` for the reverse order. Both arms start from the
same original teacher-free Scratch parameters with fresh optimizer
state. The neutralized full policies are evaluation only. Keep the
manual two-seat development grid, fixed controls and two audited PPO
passes per arm. For standalone native training use
`--structured-runs --forced-passes` with an independent referee.

The CPU rehearsal used `--smoke --iterations 2 --device cpu --games 1 --parallel 1 --workers 1 --threads 2`.
All eight games verified with zero retries, four updates and five
miniature panels. The first rehearsal was discarded when a concurrent
source edit tripped the evaluation guard. Strength and sustained
throughput remain unmeasured for this profile. No active training job
or confirmation suite switched profiles.

For an independent evaluation check, run
`bun bench/neural/run_inputs.ts TAPE.jsonl` on E400's development
traces. Drive the same moves through compact 9, compact 10 and a
compact 10 stream with captions, labels, prompt text, reminders and
log positions removed or changed. Build the expected input from the
compact 9 frame and just the two server fields calculated from
public transitions already applied. No future event is an input.
The three rotations changed 5,143, 5,638 and 4,758 frames relative
to compact 9. All 586,083 frames matched the expected bytes, with
zero changes from presentation alone. Legal choice order stayed fixed.

### E403 · Rebase outstanding server accesses on removal

E392 B, older arm, zero-based update 13, deal 328 crashed in Rust
after the 300th answer. During an agenda steal, Tucana installed
Stavka and was then trashed. Its pending access survived the trash
and referenced a missing slot after Ob finished resolving. The
original simulator failed the same way after checkpoint restore.
E395 also reproduced it.

Move pending-access maintenance into root uninstallation, including
unique replacement, before resolving further reactions. Remove the
duplicate adjustment on Ganked. Reject an invalid queue through the
usual simulator error path before offering a stale choice. Both Ob
branches and both decisions about a new access on the same server
matched the TS menus and compact 9 tensors through four terminals
covering 4,099 steps. The Linux repair kept the original 109,269
answers over 300 frames of the entire failed rollout. Its wire
prefix SHA-256 was
`eda3d5fa9ecab8f991e385e345e3ca0c157e2b28eb7d3d172d3a0c81d3fdb2fa`.

Preserve the E385 build and apply only the runtime hunks for
`run.rs`, `run/breach_cards.rs` and `servers/roots.rs` to a separate
E385 source copy. Build offline as in E395. The resulting static
binary has SHA-256
`a03c6e152e7867cd2291d96db0b6cd125b5826bfce9421ff5dd13a40923df8be`.
The E402 profile is absent from this build.

Verify the original package, all 13 committed markers and checkpoint
files, preserve both failed attempts and restore the original state
on the same GPU. Launch `rotation_repair.py` with the original B
arguments and the separate binary at `.neural/access-e403`. The
launcher selects it for that one primary rollout. The TS audit,
recovery, lagged weights, seat assignments and optimizer are unchanged.
Archive `access-repair.json` with this run. The original queue pin
describes the base installation. Scoring B additionally requires the
repair record and exact repaired workload digest. Exclude its timing
from comparisons and label the replication as repaired.

The Linux repair replayed all 3,024 earlier E385 games with identical
digests over 2,363,631 steps. The accepted B rollout preserved every
failed-game prefix across the 432 deals. A separate local TS replay
from the verified R2 snapshot checked all 336,947 steps, including
159,054 forced passes, without a mismatch. Deal 328 ended with a Corp
win after 1,148 steps. The diagnostic forks above never entered PPO.

### E404 · Report exits and resume checkpoint checks after reconnecting

E392 B stopped at update 13 while A continued past 54 of 64 updates.
The operator only surfaced the exception after joining both lanes.
Log an unexpected exit as soon as a poll detects it. Let the healthy
lane keep advancing. After reattaching to the same attempt, check
for a new checkpoint in ten seconds even with prior receipts. The
old timer could add another full 420 seconds to the backup gap.
Skip unchanged counts. Preserve the normal interval, upload limits,
exclusive observer, lease and spending checks.

After the E403 repair the same worker and journal reached verified
R2 snapshots at 61 updates on A and 21 on B. These cover 26,352 and
9,072 accepted games respectively, with two TS replays on A and one
on B. These intermediate counts do not establish playing strength.

### E405 · Isolate CPU contention between replay and evaluation

Use the frozen E392 TypeScript source, the accepted E403 B update 13
and the 144 Hard vs Hard rows in E379 A's verified serial-direct panel.
Filter to the scripted pair and sort the JSON array by deal index.
From game/ on Linux with Bun 1.4.4 use
`taskset -c 0-15 python3 -B bench/neural/panel_cpu.py SOURCE 0013.json controls.json --bun BUN`.
Keep the corresponding choices, audit and ready files alongside the
round. Leave network inference and all GPU work outside this diagnostic.

Run 12 TypeScript referee processes on 432 complete games and 12
separate control workers. Use identical partitions, including 12
simultaneous games on each panel worker. Change only CPU scheduling.
Start fresh processes each time and reverse the order on the second
pass. All eight runs reproduced all 432 audit receipts and all 144
scripted outcomes, including seat, decks, steps and victory condition.

| WSL on 16 logical CPUs, means of two | Referee s | Panel s | Both finished s |
| --- | ---: | ---: | ---: |
| Sequential | 16.33 | 12.23 | 28.56 |
| Concurrent | 29.02 | 25.25 | 29.03 |
| Concurrent with panel nice +10 | 23.02 | 28.26 | 28.26 |
| Concurrent with panel on CPUs 0–5 | 30.18 | 30.45 | 30.99 |

Lower panel priority saved 20.7% of referee time but only 2.6% of
elapsed time in this CPU test. Restricting affinity made the second
run several seconds slower. This host lacks the rental's CPU quota
and the replay delivered full games to each worker at once. Check
the entire queue window with learner, GPU and real cold panels
before changing priorities.

### E406 · Combine ordered reductions during two-pass PPO

E373, E377 and E399 separately measured gradients for menu pointers,
host and server links, and catalogue reads. Combine them under the
same two concurrent Scratch processes per GPU used in E349. Keep
the action order, accepted games, complete independent TS audit,
learner, model, losses and two passes fixed. Count staging and setup.
The actor stays unchanged. Each PPO pass must see the same coverage
in all three reductions. Require equal actions, receipts, gradients
in the preflights, training diagnostics, generator state, model and
optimizer checkpoint digests. Keep the original menu-first wire
name for the combined arm. Reverse which arm runs first on GPU 1.

Run `python -B bench/neural/ordered_plan.py` from game/ to build,
then `--check` to recheck the frozen 623-member input package. For
CPU rehearsal use the extracted driver with `--cpu-smoke` and
`--order control-first`, then `--order menu-first` in a fresh process.
Both orders reproduced four games and 1,293 choices per learner,
with the same final digest across all eight processes. Each combined
worker counted six backward batches, 308,016 board slots and 119,824
action slots in each implementation.

The CUDA pair is queued after E398. Use
`python -B bench/neural/ordered_plan.py --results ATTEMPT` on the
operator for the complete comparison. Timing copies add zero new
training games. CPU agreement alone cannot establish CUDA parity
or a throughput gain.

Preflight on the idle first 4090 passed the pinned driver's
`--prove cuda` checks, including all four catalogue cases, the
ordered and fallback link paths and the mixed pointer gradient.
The worker reconstructed the 125,282,145-byte package with a
51,949-byte input delta and checked its original SHA-256. This
does not replace the two full timing arms on each device.

### E407 · Compare panel priority during real GPU work

Use a new deployment of the verified E379 A package plus
`panel_priority.py` at its root. Run the driver with the original
`panel-a` job arguments in an empty timing workspace. Each schedule
launches four full audited training updates and a cold direct
development panel. Compare ordinary concurrent execution, concurrent
execution with only the evaluator at nice +10, then a serial reference.
Allow no control hits. Require the same 2,160 outcomes including
1,152 candidate games and all 1,008 fixed references per schedule.
Compare the four checkpoint digests, actions, complete audit receipts,
behavior, PPO metrics and random states. Exclude interrupted schedules.
Keep these replay copies outside training progression.

This single-device pilot fits the opening after rotation A and before
the next dual campaign. The repaired B learner is working on the
second device. Its competing CPU demand can vary, so this cannot
substitute for a counterbalanced trial on both devices.

All three schedules completed. The first reporting pass rejected
the new `nice` label after the three evidence checks. Keep the raw
labels and apply the existing overlap clock to both concurrent modes.
Run `panel_priority.py --recheck` with the same arguments and the
original `reports/priority.log` on the worker. That path collected
the saved proofs again without launching any training or evaluation.
Each schedule matched the others on all 2,160 panel rows, four
checkpoints and the full update evidence. Against historical E379
A, the game rows matched after excluding the two cache identifiers
that bind the runtime path. Checkpoints and update evidence matched
the original digests. Leave the reference caches separate.

| Schedule, in run order | Learner s | Panel s | Wall s | Games/GPU-hour | Choices/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ordinary overlap | 177.26 | 262.42 | 262.42 | 23,705 | 2,312 |
| Panel nice +10 | 164.60 | 243.51 | 243.51 | 25,546 | 2,492 |
| Sequential | 129.60 | 196.50 | 326.10 | 19,076 | 1,861 |

Each denominator includes one cold evaluation through the last
child exit. Count only the 1,728 accepted training starts and 606,850
voluntary decisions per schedule. These timing replays contribute
no new policy training. Residual TS wait fell from 17.44 to 6.98
seconds with lower evaluator priority. The observed 7.8% throughput
gain merits a reversed-order replication. Keep ordinary priority as
the default until replicated. The serial arm ran last under different
competing load. These rates do not estimate uninterrupted training.

### E408 · Check the first opponent rotation and resolve its disagreement

E392 A completed 27,648 accepted starts across both arms on seed 521.
Its direct development panel had zero cached games. Each subsequent
panel reused all 1,008 references. No game reached the cap. The first
rotation matched across arms. After 13,824 starts in each arm:

| Opponent and seat | Parent | Current | Eight updates older | Older minus current, paired 95% in points |
| --- | ---: | ---: | ---: | ---: |
| Medium + Guarded, Corp /288 | 182 | 197 | 184 | −4.5 [−10.4, +1.4] |
| Medium + Guarded, Runner /288 | 145 | 158 | 165 | +2.4 [−4.1, +9.0] |
| Hard, Corp /144 | 37 | 56 | 52 | −2.8 [−10.7, +5.2] |
| Hard, Runner /144 | 42 | 50 | 54 | +2.8 [−6.1, +11.6] |

Against Past, Corp went from 90 to 103 wins and Runner from 101
to 104. Adding Past to Medium and Guarded gives equal Corp totals
of 287/432. No promotion from one seed. Keep B independent.

The two A learner processes consumed 2,161.65 seconds in all,
including rollout, verification, credit, two PPO passes and saving.
This is 46,045 accepted games per GPU-hour on A. All five panels
took 1,014.59 seconds, with 533.27 seconds inside a learner window.
The 2,645.83 seconds through final panel exit correspond to 37,619
accepted training games per GPU-hour. Do not count panel games or
R2 transfer time in those figures. The second arm had less concurrent
evaluation and the other GPU had a recovery. Avoid attributing the
arm timing difference to rival age.

Both replays occurred on the older arm. Only update 15, deal 61 was
a disagreement. A winning psi bid limited access to the physical
Adrian Seis on Archives. Eru changed the breach to R&D. Both engines
suppressed central access, but Rust offered an unrelated R&D root.
Apply the same access restriction when rebuilding a replacement
breach, including Beatriz. Leave breach triggers intact. Check the
accepted recovery (257 steps), an extension of the original 62-choice
prefix (514) and a tied bid (911). The repaired native engine matched
all 1,682 ordered menus and compact 9 frames against TS. This fix
does not change the archived training or any queued binaries.

### E409 · Recover workspace for the four longer Scratch runs

The first GPU probe found 11.62 GB available while the next dual
deployment required 12 GB at admission. Recheck the closed campaigns,
their drained journals, terminal archive digests, local input manifests
and worker copies. Retire only matching inputs. The eight successful
operations (E309, E310, E289, E300, E383, E388, E331 and E341) freed
4,482,164,758 bytes on the host. Four deployments failed the single-link
check and were left alone. A separate filesystem read showed 17.75 GB
available after cleanup. Preserve the recent delta bases and every
training output. See [reclaim deployed inputs](CLOUD.md#reclaim-deployed-benchmark-inputs).

### E410 · Resume a tag removal inside a successful-run installation

E392 A's remaining replay came from the older arm at update 21, deal
135. During Transfer of Wealth on HQ, the Runner gained a tag and
Sebastião installed Valentina. Her tag removal offered Synapse a
Corp install. Rust previously rejected this at step 638. For the
removal response use the suspended install's phase only when it
matches the saved timing. Resume both installation frames before
payout and breach. Check declining the response and installing
through Shelter, including the single payout and the run ending.

TS matched the accepted 1,070-step game, a 1,415-step continuation
of all 241 original decisions and four other choices through terminal
states. Together the six branches cover 6,953 steps and 2,609
decisions. Check the listener windows, menus and compact observations
as well as the final outcome. Keep the original accepted games intact.

### E411 · Keep a tag response inside its parent trash resolution

The Linux E410 build replayed all 27,648 starts in E392 A against the
accepted TS receipts. The B check reached a previously recovered
game at update 17 on the older arm, deal 31. At step 487, Charm
Offensive trashed a rezzed Public Access Plaza at run end. The
original simulator rejected its ability outside an access. Another
copy in Archives makes the source slot significant.

Share resolution of that printed effect between access and other
Runner trash batches. Check threat when the ability resolves and
resume the owning trash window after the tag. Preserve the independent
Corp order choice and nested responses. Keep access-only installation
effects guarded. Check both the accepted recovery and a continuation
of all 241 original decisions. Neither diagnostic changes training.

Replay both E392 rotations using the static Linux release simulator
from `3754f2eb` (SHA-256
`0b0c200a8aed7609e5ce0a5da3fe3ed910e7b0ead990e1fecdf8e26c79429177`).
Read each archived accepted choice tape and its independent TS audit.
For every game, match the digest of the ordered compact 9 frames and
answers, the winner, the step count and the number of forced passes.
All 128 updates matched, including games previously recovered in TS.

| Rotation | Accepted starts | Policy rows | Forced passes | Steps |
| --- | ---: | ---: | ---: | ---: |
| A | 27,648 | 11,870,655 | 10,589,924 | 22,460,579 |
| B | 27,648 | 11,934,817 | 10,467,096 | 22,401,913 |
| Total | 55,296 | 23,805,472 | 21,057,020 | 44,862,492 |

Starts include paired openings. Policy rows include menus with only
one option. The 87.43 s local replay with six processes excludes
inference, learning and fresh TS verification. This checks the recorded
paths only. Leave the binaries pinned for the ongoing comparisons.

### E412 · Results of the E392 rival rotations

Both terminal archives passed `lagged_results.py`. B resumed with the
E403 repair for older update 13 only. Report B as a repaired replication
and exclude its timing. Each seed used its own 144 development openings
in both seats. The eight warm panels reused all 1,008 controls each.
No evaluation games reached the cap. Confirmation remains sealed.

Endpoint wins after 13,824 starts per arm. Each triple gives the
initial policy, the current rival arm and the older rival arm.
Intervals are paired 95% intervals in percentage points for older
minus current on that seed's openings.

| Seed | Seat | Hard /144 | Difference [95%] | Medium + Guarded /288 | Difference [95%] |
| --- | --- | ---: | ---: | ---: | ---: |
| 521 | Corp | 37 / 56 / 52 | −2.8 [−10.7, 5.2] | 182 / 197 / 184 | −4.5 [−10.4, 1.4] |
| 521 | Runner | 42 / 50 / 54 | +2.8 [−6.1, 11.6] | 145 / 158 / 165 | +2.4 [−4.1, 9.0] |
| 523 repaired | Corp | 36 / 48 / 57 | +6.2 [−2.9, 15.4] | 172 / 214 / 204 | −3.5 [−9.0, 2.0] |
| 523 repaired | Runner | 35 / 41 / 37 | −2.8 [−11.2, 5.6] | 142 / 145 / 159 | +4.9 [−0.9, 10.6] |

The two endpoint contrasts agree in sign on Medium and Guarded
separately. Their combined mean shift was −3.99 points for Corp and
+3.65 for Runner. At 16 updates it was +2.60 and −1.56 respectively.
Adding Past to the endpoint comparison gives −2.43 and +3.59.
The Hard contrasts reverse between seeds for both seats. Keep the
eight-update rival experimental. Two seeds provide little evidence
about variation between training runs.

A completed 27,648 starts at 46,045 games/h inside training and
37,619 games/h through its last panel. Mean device activity during
the two training windows (including concurrent evaluation) was
49.8% and 55.2%. The three remaining evaluation windows averaged
8.3–8.6%. Across the full campaign's 2,152 samples, including the
B interruption and separate benchmarks, GPU activity averaged
33.3% and 26.4%. These aggregate measurements mix phases and jobs.
The last B snapshot took 134 s from frozen to verified. Use a shared
outbox for future independent plans known at admission so the next
pair can start while a terminal snapshot drains.

The retained worker started E398 on GPU 0 and GPU 1 within 85 s of
that receipt. Both first snapshots verified in R2 during training.
After the handoff, recheck both E392 terminal archives, the R2 objects,
worker exits and every duplicate digest with `retire_rounds.py`.
The bounded retirement removed 120 intermediate worker copies
(3,755,323,200 bytes). Keep both full archives, per-arm midpoints
and endpoints. The separate filesystem read showed 20.10 GB free.

### E413 · Measure learning from the structured Runner history

Pair compact 9 and compact 10 on the same E402 input change. Only
the Runner's two per-server run fields change. Start the two arms
from the original 245,760-game Scratch parameters with fresh AdamW.
Verify both original checkpoints and both E367 evaluation copies at
each launch. The full policies are references only. Do not pass Past
or any Hard actions to the learner.

Use seed 569 with structured first and 571 with current first. Each
arm has 16 updates of 432 games covering all 613 prints every update.
Keep the streaming TS audit, two complete PPO passes, 3e-6 learning
rate and the E411 native release. The paired total is 27,648 starts.
Use independent 144-opening development grids per seed. Compare full,
both direct transfers and both learned policies against Hard, Medium,
Guarded and Past with the same 1,008 controls per grid. Report both
seats, family effects and per-seed paired intervals. Keep confirmation
closed.

The primary learning contrast is the change in Runner wins against
Medium and Guarded under structured history minus the same change
under current history. Subtract each arm's own direct result on the
same opening. A change in inputs can change play before the first
gradient. Also report final win differences, Corp transfer, Hard
separately and gains per training hour.

From game/ run `python -B bench/neural/structured_plan.py` then
`--check` with Bun 1.4.4. The package pins 631 members at source
`a559bf53`, including the legacy title vocabulary. After both
terminal receipts use `python -B bench/neural/structured_results.py ATTEMPT`.
The CPU rehearsals used the Linux E411 release through WSL, two
updates of two games per arm, one evaluation opening and both orders.
All 16 starts passed the TS audit with no replays or disputes. Each
order produced five panels and eight contrasts. Restoring A's
structured worker from the first update reproduced the second
checkpoint, choices, referee outcomes, PPO metrics and RNG state.
Timing fields varied. These checks establish no playing advantage.

### E414 · Preserve the physical access through a forced encounter

When a discard leaves Archives, rebase pending slots in every affected
run, including suspended ones. Drafter recovering either of two adjacent
Ganked! copies used to invalidate a slot and crash E411. An access can
also leave its zone and return during the encounter. Track the copy by
slot, shuffle swaps and installation identity, independently of the ice
and the original breached server. Only the same copy in the original
zone can resume. Keep private HQ identity out of the policy. Tracking
the shuffle consumes no additional random draws.

Run `bun --preload ./bench/rust/listener_preload.ts bench/rust/access_encounter_probe.ts --verify EXE --listeners`
from game/ with a listener-audit build. All 22 cases matched through
return to priority (1,072 steps). The full `reaction_suite.ts` matched
1,053 cases and 75,480 decisions with all 369 listeners exercised.
The constructed cases end at the relevant decision. Eleven archived
games also matched through terminal across 9,888 decisions.

The static Linux build (SHA-256
`9522631c25e60726fbb6f8503244036fe5e7becdbf854ffa4fdae8422c5f9bc5`)
replayed these accepted compact 9 tapes with the recorded choices.
Require exact ordered frame and answer digests per deal, winner,
step and automatic pass counts. The independent TS checks were
collected with the original runs.

| Source | Games | Steps | Policy rows | Automatic passes | Differences |
| --- | ---: | ---: | ---: | ---: | ---: |
| E392, both seeds and arms | 55,296 | 44,862,492 | 23,805,472 | 21,057,020 | 0 |
| E398, first nine updates per learner | 15,552 | 12,111,533 | 6,254,263 | 5,857,270 | 0 |

### E415 · How much CPU staging could overlap the previous learner?

From game/ with Torch and psutil use
`python -IB bench/neural/host_stage_probe.py .neural/shackleton-e393/0030.json --exe EXE --repeat 2`.
Replay the 432 accepted games against stored TS digests, including
one repaired game. Use synthetic behavior values for this CPU timing
test. Construct the real credit and resident arrays, hash all ten
tensors with dtype and strides, then check the 199 gathers in each
of two shuffled passes. Use a fresh process and one Torch thread per
measurement, reversing order for the second pair.

All four runs matched over 362,508 steps and 196,450 policy rows.
The stock median was 0.960 s after the gate. E374 took 0.895 s before
it and 0.00010 s after it. Resident memory at the open gate rose by
1.22 GiB. Peak working set through gathers was 3.43 GiB in both arms.
This estimates movable CPU work. It excludes wait time, transfer to
the device, optimization and independent replay during collection.
Retain ordinary staging pending a full timing comparison.

### E416 · Freeze the shared board encoder during adaptation

Add `--freeze-board` to the audited two-pass native trainer only
when starting from a teacher-free compact 9 or 10 policy already on
the requested inputs. Hold card identity and text, zone, board fields,
input normalization and local link messages fixed. Card lookup and
input normalization are shared with the action encoder. Keep the
action-specific projections, attention, recurrent state and policy,
value and mechanics heads trainable. Both seats still see both lists.

Reapply the same freeze before constructing AdamW on restart.
Record the treatment in both the recipe and checkpoint metadata and
omit fixed weights from optimizer groups. Verify a complete restore,
an unchanged frozen subset and movement of trainable parameters. This
changes gradients and their joint clipping norm. Compare playing
strength as well as speed before considering adoption.

Use `encoder_plan.py` from game/ with Bun 1.4.4 and the E413 source
package. Build with `python -B bench/neural/encoder_plan.py` and
verify with `--check`. The only worker argument difference within a
pair is the freeze. Start from the same 245,760-game teacher-free
Scratch parent, fresh optimizer, compact 9 and two PPO passes.
Use seeds 577 and 587 with opposite arm order. Each arm has 16
updates of 432 games, all 613 prints per update. Require identical
opening behavior and audit before the first update. Measure the
original model and both arms after 8 and 16 updates on 144 development
openings per seed. Pair within seed, seat and opponent. Report Hard
separately, Medium plus Guarded for transfer, and Past separately.
Compare gains per training hour as well as at fixed game count.

The CPU rehearsals used E411, two games per update, two updates per
arm, both orders and five panels per order. The E414 Linux build
reproduced all 16 games, 10,506 steps and 6,031 policy rows. All 12
encoder tensors changed in the controls and stayed fixed in the
treatments. The optimizer advanced in every arm and restart reproduced
the next checkpoint byte for byte. After the real jobs finish, use
`python -B bench/neural/encoder_results.py ATTEMPT` to check the
worker evidence against the actual padded minibatch counts and
compare paired results. Suppress timing ratios on resumed pairs.

### E417 · Use the repaired simulator in the E413 comparison

Run E417 once in place of E413. Preserve the original package and
its verifier. From game/ build with
`python -B bench/neural/history_release.py` and recheck with
`--check`. A direct comparison of the two plans found 630 identical
inputs plus the replaced simulator. Only its path changes in worker
arguments. The seeds, deal schedules, registrations, order, TS
referee, controls and training code are identical. The E413 reader
selects the E417 pins from the attempt directory and validates the
launch and simulator digests. Do not pool these as independent runs.

On the retained dual worker the order is E398, E406, E417, E416.
The last two use a shared upload queue. Each comparison still needs
both terminal archives and its own control receipts before scoring.
Neither study uses confirmation deals.

### E418 · Compare complete observations across a presentation change

Use the same diagnostic scripts in both trees. Compare research
`2c8acec4` with its isolated merge of upstream `11c045ee`. The
upstream changes include localized card references, disabled actions
and earlier log entries. The active training and panel packages stay
pinned. For live engine projections, follow typed causes and
seat-local event ordinals. Legacy log offsets remain a compatibility
fallback for recordings that lack ordinals.

From game/ with Bun 1.4.4 run the two commands in each tree and
compare the complete JSON reports including `inputSha256`.

    bun bench/neural/choice_equivalence.ts .neural/shackleton-e393/0030.json --games 54 --stride 17 --perturb 54
    bun bench/neural/run_inputs.ts .neural/e400-runs.jsonl

- Full v2 and compact 9 matched across 20,085 rows in 54 games,
  including 16,955 voluntary decisions. The perturbation now also
  rewrites nested subroutine captions, choice verbs and cost explanations,
  and removes unavailable-action hints. Neither profile changed a row.
- Compact 10 matched across 61,067 decisions in 144 games. The two
  Runner history fields changed 1,513 rows relative to compact 9.
  Removing displayed log rows and offsets left all compact 10 bytes
  intact. These tests distinguish a deliberate feature change from
  renderer drift.
- Replay E398 streams A0 round 0 and B1 round 8 with `bench/rust/audit.ts`
  using the same choices and both registrations. All 864 original
  compact 9 receipts matched upstream. With `structured_runs` enabled
  on both trees the digests matched one another across 677,835 steps
  and 347,839 encoded rows. The two profiles differed in 532 games.
- Hard in both seats against Medium and Guarded reproduced the same
  48 action traces and results over 9,548 steps. Use development seed
  `presentation-e418-dev`, indices 0 to 143 by 13, automatic timing.
  This sample does not guarantee all scripted opponents are insensitive
  to captions. Continue to key controls by engine and policy source.

### E419 · Two different recoveries in the second E398 A learner

Use zero-based updates and deals from the verified generation at 54
updates. Replay each primary trace and its TS replacement separately.

- Update 19, deal 194 stopped in Rust on accepting Divested Trust
  during a multiaccess. An initial assumption that the recovered copy
  kept its visited identity gave a three-card sample space in place of
  four. Moving a scored agenda into a hidden zone in TS assigns a new
  identity. Append it to the remaining HQ pool without identifying it to
  the Runner. The test checks both the remaining slots and the Runner's
  visible hand with identical prints.
- Update 22, deal 18 had the same outcome and length in both engines
  but different policy bytes. LEO trashed the encountered Bumi, then
  a run-end installation interrupted cleanup. Another ice inherited
  the encounter marker. Update the position before removing ice, and
  mark a vacated approach by instance. Check removing the active ice,
  another copy and a Bioroid in the root at the same index.

In a Windows listener-audit build the four terminal TS traces matched
across 5,461 steps, including ordered menus, compact 9 inputs, chance
and listener checks. The first trace used its 577 recorded choices
(1,031 steps) followed by a deterministic TS continuation to 1,585 steps.
Its accepted replacement took 1,046. The other primary and replacement
took 2,161 and 669. An alternate ice selection also matched for 1,476
steps. All 1,053 cases in the listener suite matched for 75,480
decisions. Keep the original accepted games and locked worker builds intact.

### E420 · Check the other two E398 recoveries in the first A learner

Read only the committed training markers and their hash-matched
workloads, primary and replacement choices and TS audit records.
Use the original game indices, seeds, lists and both seats. Replay
each incomplete tape through its exact recorded prefix and then
complete it with a deterministic sequence of legal choices from TS.
Only the original independently checked replacement went into PPO.

- Update 34, deal 69. The run succeeds on Archives. Pinhole Threading
  accesses Ganked! on R&D. Its encounter uses the ice protecting R&D
  while the route stays at position zero on Archives. After the
  encounter, finish the single access without opening a second breach.
  The 423 primary choices span 744 steps through the rejected choice.
  The continued game took 1,306 steps and the replacement 1,012.
- Update 39, deal 334. Direct Access rejected Mirrormorph before
  the Runner could choose a server. Mirrormorph's action listener
  already uses the active identity and its tracker counts Corp
  actions. Enable this existing path and check both texts stay blank
  through the final choice, with both restored after either answer.
  The 28 primary choices span 94 steps. The continued game took 495
  steps and the replacement 1,042.

Together E419 and E420 matched all eight TS traces through terminal
over 9,316 steps. Two more Pinhole branches matched through terminal,
declining the encounter (1,168 steps) and resolving a subroutine that
costs a credit and lets play continue (1,332 steps). The full listener
suite matched 75,480 decisions in 1,053 cases. The 69,120 accepted
E398 starts contained three native retirements and one digest dispute.
Keep the TS checks in place. These are development traces and the
pinned training packages retain their original builds.

### E421 · Replay the full E398 training population on E420

Use the two R2-verified generation 6 training snapshots, both with
80 updates. Keep the later evaluation receipts separate. For each of
the four independent Scratch learners, verify its workload against the
original 40-round schedule, both optimizer passes, recovery records,
and recorded choices and referee digests. Rebuild the Linux simulator
from the 132 verified sources at `041741b8`. SHA-256 of the static
executable is `5dbc42972bed74b4aabf8ace8cf68ca207462ab9349597c1ca2bf95b7bd33f01`.

Use `shadow-policy` with the original batches of 432 games, one
simulator thread per replay process and eight independent processes
under WSL. Each frame contributes its length, ordered bytes and
answer index to the corresponding game's digest. Require exact
terminal seat, step count, automatic pass count and digest, consuming
every recorded answer exactly once. Policy rows include non-pass
forced moves. Voluntary decisions exclude them.

All 69,120 games matched over 56,706,958 steps including 30,040,640
policy rows and 26,666,318 automatic passes. Of these rows 25,946,159
were voluntary decisions. Fixed-choice replay ran without inference,
PPO or a live referee. Use its results for parity only.

For the original training timing, use the shared segment start through
the last saved update on each device. These estimates precede final
coordinator and evaluation accounting. They include simulation, TS
verification, recovery, optimizer steps, waits and saves. R2 transfers
ran in the background. Activity uses two-second device samples during
training. It measures kernel activity. Achieved compute throughput may differ.

| RTX 4090 | Accepted games | Voluntary choices/s | Games/h | Mean activity | Two PPO passes per update |
| --- | ---: | ---: | ---: | ---: | ---: |
| A | 34,560 | 6,221 | 59,691 | 72.6% | 23.75 s |
| B | 34,560 | 6,315 | 60,535 | 70.8% | 23.50 s |

At 100,000 accepted games/h the budget is 15.552 seconds per
432-game update. The two learners on one device overlap collection
with learning, and serialize their PPO work. Even with otherwise
perfect overlap, the observed PPO times need at least a 1.53× and
1.51× speedup respectively. Removing the 13.22 seconds of recovered
work on A alone cannot close the gap. Compare further speedups with
both passes, the independent referee and development transfer intact.

### E422 · How long does the E398 transfer keep improving?

Both terminal R2 archives passed `curve_results.py`. Each learner
started from the same teacher-free transfer. Each device used its own
12 × 12 development grid with both seats. The two learners on a device
share the grid. No game hit the evaluation cap. Each of the eight warm
panels reused exactly 1,008 controls. Confirmation stays sealed.

The triples give wins at transfer, after 6,912 games and after 17,280
games. Gains compare update 40 with update 16, paired by opening,
in percentage points with 95% intervals for that seed. There are only
two development grids. The four-seed averages below are descriptive.

| Seed | Seat | Medium + Guarded /288 | Gain [95%] | Hard /144 | Gain [95%] |
| --- | --- | ---: | ---: | ---: | ---: |
| 541 | Corp | 172 / 190 / 212 | +7.6 [2.1, 13.2] | 47 / 47 / 56 | +6.2 [−2.2, 14.7] |
| 541 | Runner | 129 / 138 / 144 | +2.1 [−4.0, 8.2] | 40 / 48 / 49 | +0.7 [−8.7, 10.1] |
| 547 | Corp | 172 / 201 / 200 | −0.3 [−6.3, 5.6] | 47 / 64 / 58 | −4.2 [−14.2, 5.8] |
| 547 | Runner | 129 / 142 / 137 | −1.7 [−8.7, 5.2] | 40 / 40 / 43 | +2.1 [−6.4, 10.6] |
| 557 | Corp | 173 / 196 / 217 | +7.3 [0.9, 13.7] | 49 / 54 / 58 | +2.8 [−6.3, 11.8] |
| 557 | Runner | 148 / 167 / 158 | −3.1 [−8.9, 2.7] | 40 / 53 / 54 | +0.7 [−8.5, 9.9] |
| 563 | Corp | 173 / 190 / 210 | +6.9 [0.8, 13.1] | 49 / 42 / 63 | +14.6 [6.4, 22.8] |
| 563 | Runner | 148 / 150 / 161 | +3.8 [−2.7, 10.3] | 40 / 49 / 54 | +3.5 [−5.3, 12.2] |

Break down the changes from update 16 to 40 in percentage points. Transfer combines Medium, Guarded and Past.

| Seed | Seat | Medium | Guarded | Past | Transfer |
| --- | --- | ---: | ---: | ---: | ---: |
| 541 | Corp | +2.1 [−7.7, 11.8] | +13.2 [5.2, 21.2] | −4.9 [−14.6, 4.9] | +3.5 [−1.8, 8.7] |
| 541 | Runner | +8.3 [−1.6, 18.3] | −4.2 [−11.4, 3.0] | +9.7 [1.2, 18.2] | +4.6 [−0.3, 9.6] |
| 547 | Corp | −2.1 [−11.0, 6.9] | +1.4 [−6.1, 8.9] | +13.2 [4.9, 21.4] | +4.2 [−0.7, 9.1] |
| 547 | Runner | −0.7 [−10.8, 9.4] | −2.8 [−11.6, 6.1] | +0.7 [−8.1, 9.4] | −0.9 [−6.3, 4.4] |
| 557 | Corp | +15.3 [5.8, 24.8] | −0.7 [−8.3, 6.9] | −2.8 [−12.4, 6.9] | +3.9 [−1.2, 9.1] |
| 557 | Runner | −5.6 [−13.9, 2.8] | −0.7 [−9.0, 7.6] | −1.4 [−9.3, 6.6] | −2.5 [−7.5, 2.4] |
| 563 | Corp | +4.2 [−4.7, 13.0] | +9.7 [2.2, 17.3] | +8.3 [−0.2, 16.9] | +7.4 [2.4, 12.4] |
| 563 | Runner | +2.8 [−6.1, 11.6] | +4.9 [−4.3, 14.0] | +0.0 [−8.4, 8.4] | +2.5 [−2.8, 7.9] |

Against Medium and Guarded, Corp increased from 67.4% to 72.8%.
Three of four paired intervals exclude zero. Runner moved from 51.8%
to 52.1%, with two seeds improving and two declining. Past accounts
for 13 of Runner's 16 additional transfer wins. Against Hard, Corp rose
from 35.9% to 40.8% and Runner from 33.0% to 34.7%. Every Runner
estimate against Hard was positive and each interval includes zero.
Longer training alone does little for Runner in this window. Keep
testing improvements against multiple opponents in both seats.

| Device | Accepted starts | Training seconds | Voluntary choices/s | Games/h | Five panels, seconds | Through panels, games/h |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 34,560 | 2,085.85 | 6,217 | 59,648 | 825.71 | 42,662 |
| B | 34,560 | 2,056.37 | 6,311 | 60,503 | 799.41 | 43,504 |

The complete coordinator clocks include both child exits. Across both
devices the two-pass rate was 60,072 accepted games per GPU-hour and
6,264 voluntary decisions per GPU-second before evaluation. Through the
five panels the rate was 43,079 games per GPU-hour. These clocks exclude
packaging, deployment, final archive transfer and the gap between jobs.
The training rate needs a further 1.66× to reach 100,000.

### E423 · Change the Corp opponent alone

E412's eight-update rival improved Runner transfer against Medium
and Guarded on both seeds but weakened Corp. E422's extra training
helped Corp far more than Runner. Test whether the older opposing Corp
can improve Runner without a comparable cost to Corp. Keep both sides
on the same shared policy and report any spillover to the other seat.

Return to the same E367 transfer. Use compact 9, two PPO passes,
384 slots and 12 TS auditors. Seed 593 runs control first, 599 runs
older first. Each arm gets 32 updates of 432 starts. In each update
the same 324 games supply both seats. Another 54 games train Runner
against a separate Corp clone. The remaining 54 train Corp against the
current Runner. Both arms mask the other seat in these last two groups,
giving 378 eligible games per seat. The control refreshes its Corp
clone each update. The treatment takes the same arm's checkpoint
eight updates earlier, using the common transfer until available.
All four learners are teacher-free. Evaluation opponents supply no
updates. Independently verify the assignment, the narrower dispatch
mask, the accepted tapes and the same-arm checkpoint chain.

Compare older minus current at 13,824 games on Runner against Medium
and Guarded together. Inspect both seed estimates and paired 95%
intervals. Flag a Corp decline of three points or more on either
seed. An interval reaching below that margin leaves the cost uncertain.
Use 6,912 games to assess learning speed. Report the opponents
individually, Past, Hard and training time separately. Generate new
controls on each 144-opening development grid. Keep confirmation sealed.

The Windows CPU rehearsal with E420 ran both orders, 64 accepted
games, 160 live panel games, 28 new controls and 112 reuses. A separate
32-game run reproduced byte-identical checkpoints after restarting
both arms. These rehearsals reach a one-update difference. Synthetic
32-round chains test the full lag and reject changed dispatch evidence.

Before any GPU run, replace E420 with E424 for both arms. Assemble
from game/ with `python -B bench/neural/corp_lag_plan.py` in the
training environment. Check all 633 inputs with `--check`. Use
`python -B bench/neural/corp_lag_results.py ATTEMPT` on the operator
after both archive receipts. Neither arm accepts the E392 simulator
exception. The original E392 package and reader reproduce their
prior pins and results.

Only one in seven eligible Runner seats directly faces the clone.
The matched comparison is within E423. New seeds, simulator and
inference batches preclude a paired comparison with E392.

### E424 · Check every reaction with the training representation

Before this check, the listener suite mixed several generations of
policy inputs. A change to a prompt link could escape detection even
when each fixture still verified its own profile. Use the same legal
registrations, seed, chance outcomes and choice indices. Reconstruct
each player's history from the opening in TypeScript. Fail on any
difference outside the requested tensor change. Derive alternate
branches from the original profile and listener settings. Count only
verified branches toward order and listener coverage.

On E420 the original suite passed but the compact 9 run failed in
one of 1,053 cases. In `steal_order_probe.ts --case 92`, step 42,
The Basalt Spire has already returned Tucana to HQ. The pending
steal ability still uses its public, rezzed snapshot. Both answers
point to the detached prompt in zone 18. Neither points into HQ.
Resolve from the selected frame and its persistent source index,
without matching a card by title or revealing a hidden slot.

The original and compact 9 runs now both pass all 1,053 cases with
75,480 decisions, including 66 alternate orders with 7,573 decisions.
The compact 9 run checked 76,533 listener records across 2,671 windows.
All 369 registrations fired. Run the commands in the Rust README with
a listener-audit build. The static Linux training build, SHA-256
`42e5f1f6fcb3fb9da43ffebbe16b44d438593761d13401a45d0a59ea9e8291c5`,
repeated the entire E421 fixed-choice check. All 69,120 games matched
over 56,706,958 steps. Keep the live referee. This check establishes
replay parity on existing trajectories only.

### E425 · E406 ordered reductions under concurrent load

The two terminal receipts passed `ordered_plan.py --results ATTEMPT`.
The link, catalogue and menu reductions passed CUDA preflight and
coverage checks. Both arms reproduced the pinned actions, TS receipts,
two-pass diagnostics, RNG state and final model and AdamW digests.
Each arm repeats the same 1,728 games in two processes on each GPU.
These are timing samples and add zero new training games.

| GPU and order | Games/h, original → ordered | PPO seconds per update | Total seconds | Mean GPU activity |
| --- | ---: | ---: | ---: | ---: |
| A, original first | 58,596 → 71,609 | 21.53 → 17.11 | 212.33 → 173.74 | 71.0% → 61.0% |
| B, ordered first | 63,115 → 67,484 | 20.75 → 17.75 | 197.13 → 184.36 | 70.6% → 55.0% |

Sum both device clocks. PPO time fell from 338.25 to 278.92 seconds
across 16 updates per arm. End-to-end throughput rose 14.3%, from
60,771 to 69,485 games per GPU-hour and from 5,988 to 6,847 voluntary
decisions per GPU-second. The sampled fraction of time with active
kernels fell on both GPUs as useful throughput increased. The gain
varied from 6.9% to 22.2% by device and order. The timed sample is
short and the phases overlap.

Test ordered reductions on longer independent Scratch streams with
the same audits and both passes before making them the default. Total
learning time was 310.90 seconds, or 19.43 seconds per update. The
15.55-second target still requires a 1.25× improvement in this part
alone. Collection averaged 18.27 seconds per update. Both stages need
work even at perfect overlap. For a separate fixed-work comparison,
test independent streams in one CUDA context against the two-process
scheduler. Hold policies, actor frames, PPO rows, sequence order and
staging constant. Include setup, synchronization and transfer costs.
Check model, optimizer, inference and recurrence before interpreting
a speed change.

### E426 · Repeat E424 with the upstream prompt and log changes

Fetch origin/main and use `git merge-tree --write-tree HEAD origin/main`
on research commit `a6a6d17d` and upstream `11c045ee`. In a fresh
directory extract the game scripts and data from the resulting tree
`a744c8723de41bea7d9249cc454413183a6c136c`. Run both compact 9
commands from the Rust README against the same listener-audit binary
as E424. There is no change to the development branch or packaged jobs.

Case 92 matched all 48 steps. The full upstream run matched Rust on
all 1,053 cases and 75,480 decisions. Its complete coverage report,
including the alternate orders and per-print firings, matched E424
byte for byte. Combine this with E418's direct input comparisons.
The tests hold legal menu order fixed and do not establish invariance
to permutations of the actions.

### E427 · Separate the evaluation activity gap from training

Recheck the SHA-256 of both E398 terminal archives against E422.
For each device, align two-second samples by `start_unix + t` from
`load.jsonl` with the coordinator and five panel intervals in
`study.json`. Count a sample at the left endpoint only. The last
column includes gaps between the coordinator and the end of the final
panel. Deployment and terminal transfer time are outside this clock.

| GPU | Training samples | Mean training activity | Panel samples | Mean panel activity | Mean through panels |
| --- | ---: | ---: | ---: | ---: | ---: |
| A | 1,043 | 72.60% | 413 | 8.36% | 54.30% |
| B | 1,028 | 70.92% | 400 | 7.79% | 53.16% |

These are kernel activity fractions. E425 shows why a faster
implementation can reduce that fraction. The panels used about 28%
of measured time even after reusing controls. Continue to evaluate
every candidate game. Measure the effect of running independent panels
during training with the admission checks from E392, keeping their
CPU contention and the time to the final score in the comparison.

During E417, stage just the immutable E416 and E423 inputs on the
same supervised worker. Both reconstructed archives passed SHA-256.
The two deltas were 60,178 and 2,003,009 bytes for final archives
of 144,549,156 and 115,741,588 bytes. The delta figures exclude the
helper and transport overhead. Staging took 24.8 and 33.4 seconds
while the first comparison ran. The normal launch rechecks the cache.
No training markers or development results are used as input deltas.

### E428 · Four longer independent Scratch streams with ordered PPO

Use `ordered_curve_plan.py` and `--check` from game/bench/neural
with game/ as the working directory. Start from the E398 package and
keep its transfer from teacher-free Scratch at 245,760 games, both
registered lists, compact 9, manual windows, 432 games per update,
two passes and the independent TS audit. Substitute the E424 simulator.
Change only the training reductions in the learner. The new model
source changes the control cache key, including for unchanged inference.
Keep every candidate game live.

On GPU A use 601 and 607 and on B use 613 and 617. The two learners
on each GPU alternate collection and learning with separate weights,
optimizers, random streams and recovery markers. At updates 16 and 40
compare against the initial transfer on the same 144-opening grid
for that GPU. Keep Hard, Medium, Guarded and Past separate by seat.
Report the E422 contrasts and coordinator throughput, including saves
and verification. The intended budget is 69,120 accepted games.
The new seeds, grids and simulator differ from E398. Use E425 for
the controlled timing contrast. E428 measures sustained performance
and checks for generalization. Confirmation stays sealed.

`ordered_learner.py` validates all observation-local host and server
edges before staging. At fan-in 32 or above keep the original link
operation. Above 256 board or menu rows keep the full original PPO
implementation. These paths preserve all observations. Require batch
and gradient counts and allocated board and action rows to agree
with the two passes. Check even the recovered prefix before panels.
Recheck the archived markers with `ordered_curve_results.py ATTEMPT`.
Per-learner seconds overlap. Exclude restarted launches from the
pooled throughput calculation.

A four-game CPU replay reproduced the original choices, optimizer
state, RNG state, diagnostics and both checkpoint files byte for byte,
including a restart after update one. Boundary tests cover fan-ins
31 and 32 and width 257. Both packaged CPU jobs also completed
together with 16 small-fixture games, 7,458 observations, 22 backward
batches and all ten miniature panels. All eight updates took the
ordered path. This exercises scheduling, audits and coverage on CPU.
Only E425 has measured CUDA parity so far.

### E429 · Check ordering by physical source and target

Run the E424 listener suite with `--physical-orders` in this tree
and in the E426 merge tree with the two updated test drivers. Use
the same E424 executable. Both runs passed with the same 53 report
lines after normalizing CRLF. The original 52 lines also agree with
E424. These are compact 9 comparisons from legal openings.

| Original menus | Menus | First choices before | First choices after |
| --- | ---: | ---: | ---: |
| Different triggers | 9 | 15 | 19 |
| Multiple copies | 49 | 68 | 114 |
| Different subjects | 20 | 24 | 66 |
| No unique visible address | 16 | 17 | 47 |

Keep the exact preceding decisions as part of the key. The 122
additional branches matched all 12,196 decisions including repeated
prefixes, 12,318 listener checkpoints and 335 windows. This covers
all 246 first options in these 94 observed menus. For the last group
we verify only the selected index. The continuation is bounded at
24 more decisions, so use complete games for long-range effects.

### E430 · Separate gains and losses on unchanged openings

From game/ use a Python environment with NumPy and run
`python -B bench/neural/turnover.py --json`. Read the six original
development archives by SHA-256 without loading model objects.
Match registrations, rival and opening at both checkpoints. Count
Medium and Guarded together. Report Past separately. Each row is a
descriptive total of 1,152 paired outcomes.

| Sample | Seat | Before | After | Gained | Lost |
| --- | --- | ---: | ---: | ---: | ---: |
| E398, updates 16 to 40 | Corp | 777 | 839 | 190 | 128 |
| E398, updates 16 to 40 | Runner | 597 | 600 | 172 | 169 |
| E392 and E383 controls, 16 to 32 | Corp | 777 | 816 | 170 | 131 |
| E392 and E383 controls, 16 to 32 | Runner | 602 | 609 | 156 | 149 |

Within E398, resample the 144 openings on each grid 10,000 times,
retaining both learners and rivals together. Runner gained one net
win on A and two on B. The paired 95% intervals in percentage points
were [−4.69, +5.21] and [−4.17, +4.69]. The two learners' changes
on the same opponent and deal correlated just 0.069 and 0.066.
These intervals condition on the two learners on each grid.

Against Past, Runner added 13 of 576 wins on E398 and 15 of 576 in
the shorter control window. The latter uses different schedules
and fresh openings. Treat it as a sensitivity check. Sorting E398
by the parent model's game duration against the same rival gives
−11, −1 and +15 net Runner wins by third. Sorting by the other
grid's duration on the same registrations flips those to +16, +2
and −15. Avoid a duration curriculum on this evidence.

The reversals could include ordinary trajectory variation. They
cannot by themselves establish forgetting. After the Corp age
experiment, test an independent teacher-free Corp at the same
training age. Preassign the opponent schedule by seed before seeing
its scores. Preserve the masked slots, own-policy data budget and
all audits. Report both seats on new development openings.

### E431 · Reclaim worker checkpoint space after a chained campaign

E417 and E416 share the E417 outbox. Neither project can establish
a full drain by examining only its own rows. Use `retire_sequence.py`
with a trusted operator connection after E423 has taken the stream
and deployed. The operator supplies the pinned predecessor, all
members in order, the verified local reports, and a guard for the
devices, lease, watchdog and spending limits. Acquire the completed
attempts' locks and the shared outbox lock. Leave the successor and
its outbox alone.

Require a valid journal checksum, ordered receipts, exact plan,
attempt and slot identity, and a terminal record for every job.
Match each independent result with its campaign receipts, rehash
each local archive, and check the latest R2 record, verified object
ETag and size. Run the original directory and checkpoint checks in
`retire_inputs.py`. Preview all plans before submitting any tokens.
Revalidate all four archives on the commit pass. A changed stream,
worker marker, backup or file identity stops cleanup. Each plan is
a separate operation. After interruption inspect the surviving files
and obtain new previews.

For this pair, allow only 28 numbered duplicates in each of four
finished directories. Keep updates 8 and 16, all receipts, the
deployment bases and both sets of complete archives. Expected
reclamation is about 3.5 GB. Confirm actual bytes from worker
receipts after the handoff.

### E432 · Does rearranging the menu change the observation?

Extend E418 with a third independently remembered projection. Reverse
all free menu slots on each decision. Keep each printed choice that
uses an ordinal in either full v2 or compact 9 in its original slot.
This preserves the fallback distinction for answers with the same
public features. Select the same action in the new projection, carry
its own history forward, and restore the row order for comparison.
Check state, board, action and previous-action inputs, including
the sole-action decisions. The original audit is still mandatory.

Run these commands from game/ with the E418 workload.

    bun bench/neural/choice_equivalence.ts .neural/shackleton-e393/0030.json --games 54 --stride 17 --perturb 54 --reorder
    bun bench/neural/choice_equivalence.ts .neural/shackleton-e393/0030.json --games 108 --start 54 --stride 17 --perturb 108 --reorder

| Sample | Encoded rows | Menus changed | Moved options | Selected index changed | Input mismatches |
| --- | ---: | ---: | ---: | ---: | ---: |
| 54 games | 20,085 | 16,886 | 94,840 | 16,463 | 0 |
| 108 additional games | 50,046 | 42,785 | 228,864 | 41,837 | 0 |

The first report matched byte for byte when repeated in the E426
merge tree with the updated diagnostic. Neither caption perturbation
nor this permutation changed either representation after alignment.
This covers 59,671 of the 59,844 voluntary menus with at least one
moved option. It does not establish invariance for arbitrary shuffles
of anonymous alternatives, policy sampling with a reordered cumulative
distribution, or encoders beyond those measured here.

### E433 · Where E398 training time goes

From game/ run `python -B bench/neural/curve_activity.py ATTEMPT VERIFIED_JSON`
with the original E398 attempt and the E422 local report. The same
reader accepts the E428 report after verification. Match monitor IDs
to deployment order, rehash each terminal archive and recheck the
coordinator timers against every checkpoint. Classify two-second
samples by the half-open interval containing the timestamp. Intervals
with both learners active count once. The learner gate covers staging,
both passes and saving. Collection includes verification and credit.

| Active phases | A seconds | B seconds | A kernel activity | B kernel activity |
| --- | ---: | ---: | ---: | ---: |
| Collector alone | 27.90 | 28.50 | 21.0% | 16.8% |
| Learner alone | 394.53 | 423.88 | 80.2% | 75.8% |
| Both | 1,658.98 | 1,599.80 | 71.9% | 70.8% |
| Outside both in training | 4.43 | 4.19 | 2.0% | 0.0% |
| Development panels | 825.71 | 799.41 | 8.4% | 7.8% |

Only 29 samples fell in collection alone. Device counters include
their own averaging window. Excluding observations within one second
of phase boundaries gives 73.4% and 72.5% activity during overlap.
The panel means remain 8.4% and 7.8%. Panels account for about 56%
of estimated inactive time through the end of evaluation. Including
panels reduces 60,072 accepted games per GPU-hour to 43,079.

The gates overlapped for 78.67% of training, with 19.76% in the
learner alone. With unchanged stage times even perfect overlap would
allow at most 61,030 games per GPU-hour on this workload. Collection
alone limits that calculation to 75,058 if learning were free. To
reach 100,000 each stage must average at most 15.55 seconds for 432
games. Prioritize reducing both stage times and moving independent
panels into spare capacity while checking contention. A static
rescheduling bound cannot predict how resource sharing changes
stage times. Compare accepted throughput, elapsed time to verified
scores and strength together.

### E434 · Recheck actual space as pending snapshots drain

E417 finished while its update 32 and terminal snapshots were in
flight. E416's initial space check failed before writing any staging
marker. Both E417 terminal archives completed. On the same supervised
lease, recheck E392 and E398 against both local and R2 receipts.
Retire only matching input copies in their completed deployment
directories, keeping the shared delta bases and every output. The
worker verified 618,910,604 and 618,858,470 bytes removed respectively.
Free space measured 16,884,846,592 bytes after the second cleanup
and concurrent snapshot drain. Reattach the identical two-plan
sequence. Both E416 jobs started with zero prior markers. Neither
E417 job repeated.

For subsequent chained campaigns, keep the 12 GB admission check
and let the independent uploader make progress while space is low.
Require a fresh filesystem measurement, continuing stream ownership
and a healthy upload queue. If uploads finish and space remains
insufficient, fail before staging as before. Exercise the wait,
last-receipt race, persistent shortage, upload failure and lease
loss using fixtures. The actual handoff used manual reattachment.
The automatic retry has only been exercised with the fake worker.

### E435 · Exact Runner history did not reliably improve transfer

Both E417 terminal archives passed `structured_results.py ATTEMPT`.
The two arms in each seed share a grid, registration schedule, initial
weights and all 1,008 reference games. Each arm trained for 6,912
games per seed. Neither seed required a training restart. The E434
controller reattachment occurred after all of these games. All ten
evaluation panels finished without capped games.

The primary contrast subtracts each arm's starting win count before
comparing its learning gain. Against Medium and Guarded each row
uses 288 paired outcomes per seed. Intervals in percentage points
condition on that seed and pair both rivals by opening.

| Seat and seed | Compact 9 | Compact 10 | Difference in gains, 95% interval | Gain pp/h, 9 and 10 |
| --- | ---: | ---: | ---: | ---: |
| Runner 569 | 130 → 142 | 131 → 150 | +2.43 [−2.80, +7.66] | 25.14, 47.35 |
| Runner 571 | 137 → 160 | 139 → 150 | −4.17 [−10.39, +2.06] | 58.36, 23.37 |
| Corp 569 | 179 → 212 | 179 → 198 | −4.86 [−10.18, +0.46] | 69.14, 47.35 |
| Corp 571 | 174 → 193 | 174 → 189 | −1.39 [−6.58, +3.81] | 48.21, 31.86 |

Descriptive endpoint wins across the two development grids, each
out of 288. The last column uses frozen Hard in the candidate seat
on the same openings. Hard against itself is also seat dependent.

| Seat | Opponent | Compact 9 | Compact 10 | Hard control |
| --- | --- | ---: | ---: | ---: |
| Corp | Medium | 180 | 173 | 233 |
| Corp | Guarded | 225 | 214 | 245 |
| Corp | Past | 181 | 184 | 230 |
| Corp | Hard | 108 | 107 | 164 |
| Runner | Medium | 136 | 135 | 154 |
| Runner | Guarded | 166 | 165 | 215 |
| Runner | Past | 200 | 201 | 227 |
| Runner | Hard | 90 | 98 | 124 |

Against Hard the Runner difference was −1 and +9 wins by seed,
with endpoint intervals [−9.22, +7.83] and [−1.77, +14.27] pp.
Corp changed by −10 and +9. On Medium and Guarded one of twelve
Runner families gained on both grids and one lost on both. The net
per-family differences ranged from −5 to +3 of 48 outcomes. For
Corp five families lost on both grids and one gained on both.
Keep compact 9 as the comparison profile. Continue reading typed
seat events for history and preserving causal links independently
of whether extra counts improve policy strength. No confirmation
openings were used.

The original single-learner runs accepted 45,688 and 45,654 games
per GPU-hour for compact 9 and 10. Sum each profile's committed
training clocks, including verification, both passes and saving,
excluding evaluation. The first arm was faster on both GPUs, with
opposite arm orders. Both profiles required one recovery and had
zero disputes. The recoveries were A structured update 11 deal 139
and B current update 1 deal 91, using zero-based indices.

Repeat E421 on the E424 Linux binary using the 64 archived batches,
432 games each. Check the protocol ID for each profile, the exact
sequence of frame lengths, bytes and choices against the original TS
digest, the terminal seat, step count and forced passes. The compact 9
stream matched 11,002,415 steps and 5,733,548 frames. Compact 10
matched 10,943,565 steps and 5,706,932 frames. This includes the
accepted replacements. It gives no guarantee for the original
rejected paths or policies with a different action distribution.

### E436 · Resume installed psi payments and trash hosted programs

Start with the two retired E417 paths, before the verifier replaced
them. E424 stopped at choice 666 plus 378 forced passes on A
structured 11/139, and choice 584 plus 841 passes on B current 1/91.
Reproduce the original compact 10 and 9 digests respectively, including
the last answer already chosen. A selected the second Muse holding
Propeller. B selected Penumbral Toolkit to pay one credit in an unequal
Letheia bid, opening Shackleton's response.

Use the shared Runner trash path for the host and its descendants.
For installed psi sources keep the same physical prompt while payment
receipts run, then resolve Adrian or Letheia once if the Runner
survived. Leave synchronous callers guarded. The prior replacement
trajectories diverged much earlier at choices 429 and 167.

- Seven TS continuations checked the selected host, the other Muse,
  the hosted program, flatline, declining damage, exhausting the
  Toolkit and paying from the pool. The expanded compact 9 listener
  checks matched all 12,621 steps. The training wire matched the TS
  digests and outcomes on those paths and the two original replacements.
  These continuations use diagnostic choices after the recorded history.
- The E429 report matched byte for byte on 1,053 cases and 122
  alternate orders. The ordinary and listener builds passed 1,135
  and 1,138 Rust tests respectively.
- Build the static Linux simulator as in E424. Source inventory
  `b7a4e7e4aef263f0c7f442dd98af16f1766858d4da8a8836769e48ed056df397`,
  ELF `dccddabc7c14ac70191ed8706468d1422e2a76830a06f0455d0e3c8ac0a1149b`.
  Repeat E435 and E421 from the archived inputs, choices and TS
  receipts. All 96,768 games matched, including 21,945,980 steps on
  E417 and 56,706,958 steps on E398. These are the historical accepted
  populations. Keep old packages, scores and recovery counts intact.

### E437 · Do the four Scratch policies move in the same direction?

From game/ with NumPy run `python -B bench/neural/policy_drift.py`.
Authenticate both E398 archives against E422 before parsing the
tensor layout. Read bounded FP32 storage without executing pickle,
including four GRU views in shared storage. Check 160 updates across
four learners. Use the 2,551,154 policy-path parameters only.
Cosines are between **displacements** from the same update age.

| Interval | Mean length | Mean cosine across six pairs | RMS spread about the mean |
| --- | ---: | ---: | ---: |
| 0–16 | 1.018 | 0.804 | 0.390 |
| 0–40 | 1.682 | 0.841 | 0.581 |
| 16–40 | 0.964 | 0.646 | 0.497 |
| 32–40 | 0.428 | 0.268 | 0.317 |

Across the first and last eight updates, average step length fell
from 0.1508 to 0.1338. The mean cosine between simultaneous steps
of learners sharing a device fell from 0.304 to 0.045. Within each
seed adjacent-step cosines fell from 0.239 to 0.044 over the first
and last eight pairs. A uniform average over updates 33–40 moves
the final policy by 0.216 on average, reducing RMS spread to 0.542.
The four-way endpoint mean preserves 94% of the mean displacement
length since transfer. The late differences could reflect useful
specialization. Test same-age averages against both constituents
on fresh openings before inferring anything about strength.

### E438 · Measure ordered actor links before changing inference

Rebuild the first E398 A0 and B1 updates on E420 from archived
choices and verify all 864 games against their independent TS
receipts. From game/ with one Torch thread and CUDA hidden, use the
command in `actor_speed.py`. For the second file use
`curve-b-1-0.json` and seed 563. Replace `--frames 24` with
`--messages-only` for the CPU delivery microbenchmark.

Of 333,702 rows in 2,333 batches, 331,376 fit an ordered graph.
Route 2,326 dynamic rows through ordinary inference. Count any
zero-link self write in the bound, measuring a maximum of 26 with
the fallback at 32. Only 5,904,744 of 137,688,562 possible sends
were live. Sending synthetic FP32 messages to the real destinations
matched 3,289,340,928 output scalars exactly. Ordinary delivery took
13.874 seconds. Sparse delivery took 3.707 plus 0.917 for validation.

Full CPU inference over 24 consecutive 384-row frames took 14.13
seconds on average with stock delivery, 14.39 ordered, 14.45 with
only deterministic allocation prefill disabled. Run each twice in
opposite orders after warmup. The behavior, memory and sampled
answer digests agreed. Also replay the E428 CPU smoke from its own
initial weights with `--frames 0 --repeat 1 --match-answers --reverse`.
All 635 sampled moves matched the archived first update of A0.
Keep the training actor unchanged. Test CUDA graphs including the
host validation, dynamic fallback and memory overhead before
making a decision. The isolated CPU speedup did not carry over
to the whole CPU policy.

### E439 · How much of the transfer budget buys restart points?

From game/ run `python -B bench/neural/curve_traffic.py ATTEMPT VERIFIED_JSON`
on E398 with the E422 report. Reconcile the drained journal, terminal
hashes, individual weight commitments and multipart ranges. Count
unique file bytes actually requested from the worker, excluding R2
prefix copies, input staging, retries and SSH protocol overhead.

For a separate offline estimate, recompress the original ordered
weights with the same gzip settings. At each observed freeze retain
the parent, the latest complete optimizer checkpoint per learner and
any already committed round 16 or 40 model. Keep every original
training receipt, action tape, audit and RNG state. Charge the full
terminal evidence tail at every freeze, including panels, without
taking any credit for tail copies. Reuse only whole 8 MiB immutable
weight prefix parts with identical cumulative hashes. The new manifest
and transport overhead are outside this estimate.

| E398 job | Freeze counts, including terminal | Observed MB sent | Estimated MB sent | Terminal MB, full → sparse |
| --- | --- | ---: | ---: | ---: |
| A | 1,18,36,54,72,80,80 | 2,446 | 592 | 2,324 → 149 |
| B | 1,18,36,54,73,80,80 | 2,440 | 589 | 2,324 → 149 |

In decimal GB this projects 4.886 → 1.181 for 69,120 games, or 76%
less worker payload. At 200,000 accepted games per hour combined,
the same **games per freeze** implies about 82 GB every 24 hours,
before other traffic. A different freeze schedule changes that
estimate. No changes to the rolling allowance, existing receipts
or active jobs. E437 needed the complete model series. Keep dense
exports for experiments measuring individual updates.

### E440 · Test the mean of two independently trained policies

Prespecify 541 with 547 and 557 with 563 at E398 update 40.
Compare each equal-weight mean to both parents separately, and to
their mean win rate. Primary outcome is Runner wins over Medium and
Guarded. Report Corp, individual opponents, Hard and Past separately.
Use one fresh 144-opening grid per pair, one control cache per grid,
reversing the order of the three candidates for B. Pair by opening
when computing 95% intervals. The two pairs share ancestry. Keep
confirmation untouched.

Run `python -B bench/neural/policy_pair.py` with the local training
Python and Bun 1.4.4. Check all sources against E398, read the policy
path without unpickling worker files, average each actor tensor in
FP64 and round once. Export inference-only copies with zero auxiliary
outputs and no optimizer. Every one of the 92 mean tensors per pair
matched an independent calculation. Nulling all 12 excluded tensors
preserved CPU logits and recurrent state on 192 observations per
model across both seats, with separate nonzero probes for the means.
No search or reward changes.

Stage a fresh Windows directory with
`python -B bench/neural/policy_pair_results.py .neural/duo-e440 --prepare`.
It validates the original E398 source and Past, the two local exports
and a standalone copy of `policy_pair_worker.py`. Run the local training
Python with each argument list in `start.json` from that directory.
The two `--cpu-dev` jobs leave both GPUs available for training.
Compare within this CPU regime only. For
each arm run every challenger match. Across both pairs there are
6,912 challenger games and 2,016 new controls. The two-opening smoke
uses disjoint seeds and passed all 96 challenger games, 28 new
controls and 56 cache hits. For completed results, from game/ run
`python -B bench/neural/policy_pair_results.py .neural/duo-e440`.
Verify every result, plan, cache and contrast before interpretation.

### E441 · Restart both learners with superseded optimizer states absent

Use `checkpoint_rehearsal.py` from game/ with the training Python, Bun
and CPU frame and board libraries. Pass a fresh directory under
`.neural/`, `--exe` with the E424 Windows simulator, and `--count 5`
or `--count 6`. Use `--check` on the directory to recheck both
populations. CPU only. Rebuild E428, changing the two-game smoke
from two to four updates per learner so an intermediate checkpoint
can be retired. Score updates 1 and 4. The local adapter keeps the
pinned cloud drivers intact.

The restore manifest binds the initial transfer and each original
ready marker including optimizer file commitment, RNG and shuffle
state. Supply the manifest digest separately to both child
processes. An omitted state is an explicit earlier commitment.
There is no assertion of byte verification for an absent file.
Require the latest optimizer of **each** learner, every scored model
so far and all non-weight evidence. Rerun the ordinary per-round
proof on materialized fields, including the original TS checks.
Validate every newly written checkpoint normally.

| Restored A/B | Omitted weights | New updates | New steps | Matched panels |
| --- | ---: | ---: | ---: | ---: |
| 3/2 | 1 | 3 | 2,412 | 5/5 |
| 3/3 | 2 | 2 | 1,220 | 5/5 |

All new checkpoint bytes including AdamW state matched uninterrupted
training. The evidence comparisons covered RNG, policies, ordered
choices, audits, both PPO passes and all 20 raw evaluation files per
pilot. Reject corrupt or unexpected retained files, missing mandatory
evidence, a modified receipt, or an attempt to omit the tip. A CPU
restore from a known local run cannot certify the cloud transport.
Before using a separate sparse protocol in production research,
bind exact progress and terminal status in the operator's publication,
restore and score readers. Keep legacy validators strict. The E439
estimates assume the original evidence sizes, excluding the manifest.

### E442 · Gate the ordered actor on complete fixed GPU workloads

Assemble `python -B bench/neural/actor_cuda_plan.py` from E428, then
repeat with `--check`. Use the E436 simulator, E398 A0 and B1 first
updates from E438, and the trusted locally produced E428 compact 9
transfer. The staged Linux package has 643 members and 125,889,035
bytes. The two jobs only write measurements. Queue on the retained
host after E428, with no training updates, panels or leases of their own.

| Workload | Observations | Voluntary | Batches | Full at 384 | Under 64 | Dynamic |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A0 | 165,752 | 145,541 | 1,182 | 144 | 589 | 20 |
| B1 | 167,950 | 147,275 | 1,151 | 124 | 538 | 0 |

Both CPU rehearsals reproduced the TS transcripts for all 864
games over 659,279 steps. Pin the ordered dispatches and answer
digests from those full replays. The CPU model checks used the
first four batches of 384 on each device workload and matched
across arms in both orders. CUDA BF16 parity and timing remain
separate measurements.

For the GPU trial time one cold pair then four warm pairs. Reverse
the order within each successive pair and start with opposite
arms on the devices. Use all rows including dynamic fallbacks and
late small batches. Measure packing, the CPU guard, forward,
log probabilities, and readback of values and state. Sampling and
hashing occur outside that timer. Both graph pools remain allocated.
Require identical histories, outputs and sampled actions across
arms and agreement with the archived draws. Record a numerical
rejection separately and withhold speedup in that case. From game/
use `python -B bench/neural/actor_cuda_results.py ATTEMPT` on the
terminal reports. Forward measurements do not count as accepted
training games or establish an improvement to end-to-end throughput.
