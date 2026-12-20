# Does a learned belief model help search?

**Keep the frozen policy as the reference.** On [two later Scratch checkpoints](study.md#e619--does-better-agenda-prediction-change-who-wins), learned search won 465 of 768 games and equal weighting won 464. Only three winners changed. Agenda predictions improved most on new remote servers, but the learned weights added little at this search depth. Equal weighting remains the comparison for any further belief model.

The sections below describe the earlier `search-a` development screen. Learned weighting matched equal weighting on Corp transfer wins and lost one of 144 Runner transfer games relative to equal weighting for each checkpoint. Neither checkpoint improved against Hard with learned search. The model ranked hidden assignments well in self-play, but its probability estimates for several important zones got worse.

[Sokota et al., *Scalable decision-making for games of imperfect information*](https://www.nature.com/articles/s41586-026-11036-y) inspired this experiment. Ataraxos learns beliefs from self-play and uses them to evaluate moves at decision time. Here we tested a much smaller intervention, comparing two actions in two sampled worlds while keeping all policy and value weights fixed.

## What changed between games

We froze the [scale study](study.md) checkpoints after 16,384 scheduled games. **Scratch** started without a teacher. **Imitation** started from demonstrations. Each played 48 matched development deals in each seat against Hard, Medium, historical Guarded and a separate frozen neural player, Past (`imit-ppo.pt`). Each of three conditions therefore had 384 challenger games per checkpoint. The deals, lists, policy sampling streams, opponents and Hard controls were matched. Outcomes can diverge after a changed move.

* **Base** samples a legal action at temperature 0.6.
* **Legal** compares that draw with the highest-scoring distinct menu entry. At the first eligible action decision each turn, up to six times per game, [the sampler](worlds.ts) attempts eight assignments from both registered lists. It respects observed identities, held cards, known draw positions, server occupancy and installation restrictions. The proposal already uses the existing remote agenda estimate. Equal weights apply to the resulting proposals.
* **Learned** uses a separate score for each proposed joint assignment. Both search conditions select two proposal indices without replacement using the [same keyed random draws](resample.ts). The two moves share those worlds. Each [branch](refine.ts) applies the move and follows forced prompts to a terminal result or the next real choice. The frozen critic uses the acting player's recurrent state for a same-seat choice and fresh memory for an opposing choice, reversing the latter value. A switch requires positive improvement in both worlds and mean improvement above 0.08 on the win-minus-loss scale.

Unsupported positions, insufficient proposals, empty targets or an incomplete pair budget leave the original draw in place. Neither search consults the real hidden cards. There is no full-game rollout or online update.

## Matched wins

Wins are **base / legal / learned**, out of 48 per opponent. Transfer averages Medium, Guarded and Past, with 144 games on the same 48 deals. Differences are percentage points calculated before rounding. Brackets show approximate paired 95% intervals, equally weighting deck-family pairs and clustering opponents by deal. A plain 0 means no observed variation in the paired differences, so the interval is omitted. These exploratory comparisons have no adjustment for multiple testing.

| Checkpoint and seat | Opponent | Wins | Legal − base | Learned − base | Learned − legal |
|---|---|---:|---:|---:|---:|
| Scratch Corp | Hard | 2 / 2 / 2 | 0 | 0 | 0 |
| | Medium | 8 / 9 / 9 | +2.1 [−2.0, +6.2] | +2.1 [−2.0, +6.2] | 0 |
| | Guarded | 2 / 5 / 5 | +6.2 [−0.7, +13.2] | +6.2 [−0.7, +13.2] | 0 |
| | Past | 11 / 12 / 12 | +2.1 [−2.0, +6.2] | +2.1 [−2.0, +6.2] | 0 |
| | Transfer | 21 / 26 / 26 | +3.5 [+0.6, +6.4] | +3.5 [+0.6, +6.4] | 0 |
| Scratch Runner | Hard | 5 / 4 / 4 | −2.1 [−6.2, +2.0] | −2.1 [−6.2, +2.0] | 0 |
| | Medium | 8 / 7 / 7 | −2.1 [−9.2, +5.0] | −2.1 [−9.2, +5.0] | 0 |
| | Guarded | 5 / 6 / 6 | +2.1 [−2.0, +6.2] | +2.1 [−2.0, +6.2] | 0 |
| | Past | 9 / 12 / 11 | +6.2 [−2.8, +15.3] | +4.2 [−5.9, +14.2] | −2.1 [−6.2, +2.0] |
| | Transfer | 22 / 25 / 24 | +2.1 [−2.0, +6.2] | +1.4 [−2.9, +5.7] | −0.7 [−2.1, +0.7] |
| Imitation Corp | Hard | 19 / 16 / 14 | −6.2 [−18.5, +6.0] | −10.4 [−22.4, +1.6] | −4.2 [−9.9, +1.5] |
| | Medium | 30 / 30 / 30 | 0.0 [−10.1, +10.1] | 0.0 [−10.1, +10.1] | 0 |
| | Guarded | 29 / 29 / 29 | 0.0 [−5.8, +5.8] | 0.0 [−5.8, +5.8] | 0 |
| | Past | 34 / 34 / 34 | 0.0 [−8.3, +8.3] | 0.0 [−8.3, +8.3] | 0 |
| | Transfer | 93 / 93 / 93 | 0.0 [−4.3, +4.3] | 0.0 [−4.3, +4.3] | 0 |
| Imitation Runner | Hard | 9 / 9 / 8 | 0.0 [−8.3, +8.3] | −2.1 [−9.2, +5.0] | −2.1 [−6.2, +2.0] |
| | Medium | 20 / 23 / 22 | +6.2 [−6.0, +18.5] | +4.2 [−8.8, +17.2] | −2.1 [−6.2, +2.0] |
| | Guarded | 30 / 31 / 29 | +2.1 [−12.8, +16.9] | −2.1 [−16.9, +12.8] | −4.2 [−9.9, +1.5] |
| | Past | 24 / 24 / 26 | 0.0 [−8.3, +8.3] | +4.2 [−5.9, +14.2] | +4.2 [−4.0, +12.3] |
| | Transfer | 74 / 78 / 77 | +2.8 [−3.9, +9.5] | +2.1 [−5.0, +9.2] | −0.7 [−4.3, +2.9] |

The clearest positive result, five extra Scratch Corp transfer wins, was shared by both searches. Imitation Corp fell from 39.6% to 29.2% against Hard with learned weights. The interval includes zero. The development sample cannot establish a reliable advantage or equivalence, and the independent confirmation field was not used.

## Search cost and decisions

| Checkpoint | Condition | Engine steps | Legal proposals | Searched / attempted | Rejected world pairs | Moves changed | Arena seconds |
|---|---|---:|---:|---:|---:|---:|---:|
| Scratch | Base | 81,976 | — | — | — | — | 61.2 |
| | Legal | 81,553 | 17,655 | 2,091 / 2,227 | 238 | 108 | 215.6 |
| | Learned | 81,681 | 17,663 | 2,094 / 2,228 | 234 | 104 | 76.0 |
| Imitation | Base | 89,288 | — | — | — | — | 71.4 |
| | Legal | 89,357 | 17,911 | 2,089 / 2,258 | 308 | 249 | 79.8 |
| | Learned | 89,958 | 17,937 | 2,092 / 2,261 | 308 | 249 | 77.3 |

Each completed search costs four candidate branches plus any forced steps. Rejections count worlds where at least one move could not be evaluated. Timings sum the four challenger arenas and exclude controls and fitting. **Concurrent runs confound wall time.** The 215.6 s outlier includes 159.1 s for Guarded alone. These measurements cannot establish a speedup or isolate the overhead of learned scoring.

Learned search changed 5.0% of searched moves for Scratch and 11.9% for Imitation. Of the original Runner run choices it changed 78/808 and 85/417 respectively. For Imitation Runner, changes occurred with newly seen remote cards in 67/386 decisions and older ones in 53/263, with new ice in 78/478 and older ice in 112/685. These indicators overlap. They describe what was observable when a move changed, without attributing the change or later outcome to a particular hidden card.

## What the model learned

Each frozen policy played itself on 813 varied training deals and 271 separately seeded validation deals. The [collector](collect_worlds.py) recorded at most one eligible decision per side per turn, requiring eight proposals. The [features](hypotheses.ts) include both lists, the acting projection, remembered cards, the latest 12 projected events and observed installation age. Targets cover unknown installed ice and roots, the unknown remainder of the opposing hand as a multiset, and unknown R&D and stack tops. Actual labels stay local until the game ends. All four manifests recorded zero contradictions. Scratch skipped 187 training and 112 validation observations as unavailable. Imitation skipped 717 and 228.

The [32-wide scorer](generative.py) learned to distinguish the actual assignment from eight alternatives using joint cross-entropy plus 0.2 times the zone loss. The diagnostic includes the truth among nine candidates. Chance top-one is 11.1%, uniform negative log likelihood is 2.197 nats. Calibration and effective sample size use only the eight proposals.

| Checkpoint | Training / validation observations | Held-out top-one | Negative log likelihood | Mean effective proposals |
|---|---:|---:|---:|---:|
| Scratch | 20,429 / 7,405 | 36.7% | 1.740 | 4.40 / 8 |
| Imitation | 21,590 / 7,080 | 42.2% | 1.646 | 3.54 / 8 |

**Agenda Brier scores** below use equal → learned probabilities. Lower is better. HQ measures at least one agenda among unknown copies. Each remote observation concerns one hidden root card. New means first observed this turn. Moving to a different server or zone, or disappearing, resets the age.

| Hidden location | Scratch agenda rate | Scratch Brier | Imitation agenda rate | Imitation Brier |
|---|---:|---:|---:|---:|
| HQ | 48.0% | .255 → .296 | 48.9% | .270 → .292 |
| R&D top | 20.9% | .191 → .216 | 21.2% | .195 → .230 |
| Remote, new | 62.5% | .293 → .310 | 52.0% | .133 → .148 |
| Remote, older | 89.9% | .276 → .259 | 15.7% | .054 → .056 |

Older remote cards had sharply different agenda rates in these two self-play populations. Age alone is a poor transferable rule. Card-identity Brier for ice also worsened, from .897 to 1.107 and .905 to 1.107. Eight proposals included the actual R&D top in only 42.6% and 40.2% of cases. Reweighting cannot recover a missing card. More diverse proposals and calibration on independent deals are worth testing before increasing search depth.

## Reproduce

From `game/`, inspect the saved panels with `python -B bench/neural/search_curve.py .neural/search-a`. The calibration figures come from the last JSON records in `.neural/search-a/{scratch,imitation}-fit.log` and the collection counts from `.neural/worlds-a/*.manifest.json`. The PowerShell commands below use fresh directories, the original frozen weights and the local Bun runtime. Collection needs CUDA. Use the same interpreter for all stages.

```powershell
$bun = '.neural/runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe'
$w = '.neural/worlds-replay'
$s = '.neural/search-replay'
New-Item -ItemType Directory -Path $s | Out-Null
foreach ($lane in 'scratch','imitation') {
  $ck = ".neural/scale-a/${lane}-016384.pt"
  foreach ($split in 'train','validation') {
    $n = if ($split -eq 'train') { 813 } else { 271 }
    python -B bench/neural/collect_worlds.py --checkpoint $ck --deals "worlds-a-$split" --games $n --output "$w/$lane-$split.jsonl" --proposals 8 --runtime $bun --workers 4 --parallel 128 --batch 192
  }
  python -B bench/neural/generative.py fit "$w/$lane-train.jsonl" --validation "$w/$lane-validation.jsonl" --output "$s/$lane.json" --epochs 6 --width 32 --batch 256 --lr .003 --seed 17 --breakdown | Tee-Object "$s/$lane-fit.log"
  $common = @('--checkpoint', $ck, '--past', '.neural/study/imit-ppo.pt', '--runtime', $bun,
    '--control-cache', "$s/controls", '--deals', 'refinement-screen-a', '--games', '48',
    '--parallel', '96', '--workers', '4', '--temperature', '.6', '--deterministic',
    '--sample', '--profile', '--selective', '--headless')
  $search = @('--proposals', '8', '--refine-limit', '6', '--refine-worlds', '2')
  python -B bench/neural/panel.py "$s/$lane/base" @common
  python -B bench/neural/panel.py "$s/$lane/legal" @common @search
  python -B bench/neural/panel.py "$s/$lane/learned" @common @search --generator "$s/$lane.json"
}
python -B bench/neural/search_curve.py $s
```

Each cell reports wins with **no search / equal sampling / learned sampling**
out of 24. Each panel replayed all 192 challenger games. All 168 control keys
and recorded outcomes agreed across all six panels, including frozen Past.

| Policy and seat | Medium | Guarded | Past | Hard |
|---|---|---|---|---|
| Scratch Corp | 3 / 3 / 3 | 2 / 2 / 2 | 4 / 5 / 5 | 1 / 0 / 0 |
| Scratch Runner | 5 / 5 / 5 | 6 / 6 / 6 | 4 / 4 / 4 | 2 / 3 / 3 |
| Imitation Corp | 13 / 15 / 15 | 14 / 12 / 11 | 18 / 17 / 17 | 9 / 9 / 9 |
| Imitation Runner | 12 / 13 / 13 | 16 / 12 / 12 | 12 / 13 / 14 | 10 / 10 / 10 |

Learned vs equal sampling flipped **0/192** Scratch winners and **2/192**
Imitation winners. It lost one Corp game against Guarded and gained a Runner
game against Past. Relative to no search, the learned method changed 5 and
25 winners respectively. Transfer wins across both seats were 24 / 25 / 25
for Scratch and 85 / 82 / 82 for Imitation out of 144. The sample is small
and clustered by deal. The Imitation learned-minus-equal paired intervals on
transfer were −1.4 [−4.1, +1.3] percentage points as Corp and +1.4 [−1.3,
+4.1] as Runner. This is an exploratory diagnostic on early checkpoints.

Challenger arena times in the same order were 36.0 / 51.4 / 48.3 seconds
for Scratch and 40.1 / 46.3 / 47.9 for Imitation, excluding controls and
startup. These are single CPU measurements during other local work.
Both methods searched 998 Scratch decisions and 1,044 Imitation decisions.
They changed the actor's selected move on 70 / 70 and 144 / 143 decisions
respectively. Equal and learned searches can visit different positions.

Keep the frozen actor as the reference. The improvement in marginal agenda
prediction bought no net wins here. Before scaling search, test whether the
decision actually depends on the hidden world. Reserve search for costly
run commitments and measure how often both alternatives reach a comparable
decision after the relevant hidden card can affect play.

## Calibrating the eight proposals

Run `python -B bench/neural/calibrate_search.py --json` on the saved
search-a and worlds-a files. For each frozen model, fit a single inverse
temperature on the first 135 validation deals by minimizing mean card
Brier score. Remove the actual assignment from the candidates. Score the
remaining 136 deals separately, averaging within games first. The earlier
search study already examined the whole validation set, so this is an
exploratory split. No blind confirmation games were used.

| Lane | Inverse temperature | Card Brier uniform / raw / calibrated | Agenda Brier uniform / raw / calibrated | Effective proposals raw / calibrated |
|---|---:|---|---|---|
| Scratch | .025 | .99166 / 1.13391 / .99122 | .23034 / .25455 / .22983 | 4.36 / 7.99 |
| Imitation | .100 | .98410 / 1.13554 / .98302 | .20376 / .22897 / .20218 | 3.62 / 7.83 |

Both fits favor weights close to uniform. Imitation improves card Brier
over uniform most clearly on remotes, by .0176 [.0124, .0228] on newly
observed cards and .0258 [.0159, .0356] on older ones. HQ agenda Brier
improved by .0051 [.0030, .0071], with no clear R&D change. Intervals are
paired normal 95% estimates across games. This measures assignment quality
before drawing worlds. It establishes no win gain for calibrated search.

## Fitting the distribution that two-world search samples

Run from `game/` with the same PyTorch interpreter as above. The command uses one CPU
thread and a fresh output directory. No new games, policy updates or confirmation
deals are involved.

```powershell
python -B bench/neural/pair_belief.py --models .neural/search-a --worlds .neural/worlds-a --output .neural/pair-belief-a
```

Keep the original six epochs, width 32, seed 17, AdamW learning rate .003,
batch size 256, both lists, checkpoint and self-play files for each ancestry.
The new loss is the sum of card and agenda Brier scores, each averaged over
eligible locations within games, then over eligible games. The scorer sees
only the eight independently proposed assignments. The true assignment goes
into the loss and offline scores. Repeated proposals retain their own mass.
One hand counts as one multiset. Its card target is a uniformly chosen copy.
The agenda target asks whether at least one unknown copy is an agenda in HQ,
on top of R&D or at one remote root position.

Search takes two indices without replacement. For first draw i and second
draw j, multiply the softmax probability of i by the probability of j after
masking i. Train on the predicted distribution of a random member of this pair.
Also compute the expected Brier score of the empirical 50:50 estimate across
all 56 ordered pairs. That second measure includes sampling variance. It can
favor concentrating the weights even when doing so worsens calibration.

**Exploratory validation.** 813 training deals and 271 validation deals per
ancestry at 16,384 games. Scratch supplied 20,429 training and 7,405 validation
observations. Imitation supplied 21,590 and 7,080. All methods see the same
proposals. The table gives Brier scores, lower is better. The interval uses
paired game differences for the new objective against uniform selection.

| Lane | Estimate | Uniform | Original contrastive | New objective | Difference [95%] |
|---|---|---:|---:|---:|---|
| Scratch | Agenda probability | .22852 | .23836 | .21852 | −.01000 [−.01182, −.00817] |
| Imitation | Agenda probability | .19861 | .20978 | .19465 | −.00396 [−.00519, −.00274] |
| Scratch | Card distribution | .99138 | 1.06851 | .99761 | +.00623 [+.00525, +.00721] |
| Imitation | Card distribution | .98141 | 1.05984 | .98377 | +.00236 [+.00136, +.00336] |
| Scratch | Two-sample agenda estimate | .29350 | .28135 | .27760 | −.01590 [−.01776, −.01404] |
| Imitation | Two-sample agenda estimate | .26166 | .24873 | .25456 | −.00710 [−.00834, −.00587] |
| Scratch | Two-sample card estimate | 1.26802 | 1.26200 | 1.26612 | −.00190 [−.00292, −.00087] |
| Imitation | Two-sample card estimate | 1.25391 | 1.23521 | 1.24880 | −.00512 [−.00614, −.00409] |

The new agenda forecasts improve most for newly observed Scratch remotes
(−.02329 vs −.00891 for older ones). Imitation improves similarly on both
(−.00494 and −.00478). On decisions labeled run, agenda Brier falls by
.01534 and .00591 respectively. The reports include more breakdowns by zone,
observed age, decision and recent visible events. These subsets overlap.
Both fitted models still lose to uniform on overall marginal card identity.
Scratch ice is a particular weakness (+.00926). No sampler wins all metrics.

Only archived positions with all eight proposals are represented. The
earlier sampler can miss some legal assignments, including ordinary assets
with counters. The original validation set has been examined before.
Search can have fewer surviving worlds and skip failed branches. These
numbers cannot establish a playing-strength gain. Before spending more on
search, repeat on corrected proposals and measure paired wins and cost with
identical frozen actors. The new model is restricted to two draws. Exported
Python and TypeScript scores on the first 96 validation positions per lane
agreed to within 5e−7 across 1,536 scores.

## Search state after the first study

The [open-list sampler](../../ai/simulation/position.ts) now keeps ordinary
assets possible when the Runner sees advancement counters. Mitosis can place
those counters without a basic advance. This is conservative when earlier
evidence of a basic advance is no longer available. Keep the existing remote
prior. In reconstructed games restore the score and rez locks from Mitosis,
the static effect of Hush and Klevetnik's public suppression and expiration.
Use the visible source and installation, reject unresolved restrictions, and
never repeat the original payments. This applies only to offline registered
lists. The normal game bots keep their existing sampler.

The [branch worker](refine.ts) records each seat's forced observations after
the root. When a voluntary choice is reached it sends only that seat's path.
The [arena](arena.py) advances a private recurrent state through that path in
order, starting with the live post-root state for the same seat, or zeros for
the simulated opponent. A simulated Corp may observe its own sampled HQ during
a start window before drawing. The Runner never receives that input. Terminal
results need no network call. No path changes live memory or advances a live
random stream. This still stops at the next voluntary choice, which can come
before a run has reached the ice.

### Rechecking play on corrected branches

`search-pair-a` is a small CPU screen with 24 fresh development deals and
four opponents in both seats. It uses the same original 16,384-game
actors, frozen Past and 6 × 2 search budget as `search-a`. Use the new
two-draw models trained on the archived proposals above. This tests transfer
to the corrected search conditions. It does not compare the two training
losses head-to-head. No deal from independent strength confirmation is used.
To reproduce, set `$bun` as above and use a new directory.

```powershell
$env:CUDA_VISIBLE_DEVICES = '-1'
$env:OMP_NUM_THREADS = $env:MKL_NUM_THREADS = $env:OPENBLAS_NUM_THREADS = '1'
$s = '.neural/search-pair-replay'
foreach ($lane in 'scratch','imitation') {
  $common = @('--checkpoint', ".neural/scale-a/${lane}-016384.pt", '--past', '.neural/study/imit-ppo.pt',
    '--runtime', $bun, '--control-cache', "$s/controls", '--deals', 'refinement-pair-a',
    '--games', '24', '--parallel', '48', '--workers', '2', '--temperature', '.6',
    '--deterministic', '--sample', '--profile', '--selective', '--headless')
  $search = @('--proposals', '8', '--refine-limit', '6', '--refine-worlds', '2')
  python -B bench/neural/panel.py "$s/$lane/base" @common
  python -B bench/neural/panel.py "$s/$lane/legal" @common @search
  python -B bench/neural/panel.py "$s/$lane/learned" @common @search --generator ".neural/pair-belief-a/$lane.json"
}
python -B bench/neural/search_curve.py $s
```
