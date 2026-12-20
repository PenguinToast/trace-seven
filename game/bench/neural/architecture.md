# Scratch architecture experiments

The current allocation is teacher-free self-play. Keep all Imitation
checkpoints, their recovery records and the frozen evaluation opponent.
Pause new supervised starts and Imitation updates. The two histories
have different learning rates, game counts and development results.
This allocation does not establish which initialization is stronger.

## Reference and decisions

The full v2 reference has 2,610,307 parameters, shared card embeddings
and a shared backbone for both seats. Eight latent tokens alternate
between reading the board and actions, attending to each other and
reading the board and actions again. Width is 192 with eight attention
heads. A 192-unit GRU carries each player's private history. A separate
readout scores legal actions. Train on sequences of 16 observations
per seat. Record the observation profile for every comparison. A compact
transfer changes what the model sees, even when the weights are identical.

Run one change at a time. For compatible forks, copy the same parent
and optimizer history and check the first rollout before the treatment
can affect training. For changes that alter tensor shapes, compare fresh
initializations with paired training seeds, common deal schedules and the
same curriculum. Save the initial models. A longer horizon or additional
board read changes compute, so compare both equal games and equal
GPU-hours. Log parameter counts, peak memory, missing games, policy KL,
clipping, voluntary choices per second and accepted games per hour.

Keep the two-pass update, both registered lists, timing rules and
independent TypeScript verification fixed. Use the whole printed pool
for training, regardless of bans. A player sees only its own information
and public events. A target calculated from hidden state may supervise
a loss. It cannot become a model input. Keep the policy blind to the
opponent's controller. Each seat owns its own recurrent state.

### Separate move scoring by seat

E638 and E644 tested `native.py --seat-projection` on teacher-free
parents. Corp retains the policy's 192 by 192 hidden projection.
Runner receives an identical initial copy, including bias. The rest
of the policy and the entire critic remain shared. Each menu uses
the acting seat, including when legal rows are packed. Keep the flag
when continuing or resuming a split checkpoint. Adding Recent to a
split parent preserves the learned Runner projection and the order
of parameters expected by AdamW.

The split added 37,056 parameters. Neither seat improved on Hard or
the pooled transfer opponents in the short paired test. Keep the
shared projection as the default. Use `seat_projection.py` for the
matched comparison and `projection_effect.py` for the frozen weight
exchange. The exchange measures sensitivity of move probabilities
and cannot establish which other weights changed because of training.

## Order of experiments

1. **Separate policy and value learning.** Repeat the
   [critic comparison](README.md#testing-the-critics-influence-on-shared-features)
   on seeds 29 and 43 from Scratch at 245,760 games. Scale only the
   value loss gradient entering the backbone. Then compare dedicated
   policy and value processing after a common representation.
2. **Action retrieval.** Replicate Heads A with stronger Scratch parents.
   Compare the original readout against direct attention from a candidate
   to the visible board and both registrations. Isolate retrieval of
   related cards, servers and deck context. The original transfer gain
   of 3.01 percentage points had an interval spanning zero.
3. **Compression.** Hold width 192 and depth three fixed. Compare
   8, 16 and 32 latent tokens. Check the effect of larger boards,
   long menus and hidden remotes on each seat.
4. **Depth.** Hold width and token count fixed. Compare three and five
   blocks. First append two latent self-attention blocks so both models
   read the board twice. Compare that five-block model with the alternating
   five-block model to isolate a third board read.
5. **Card relationships.** Compare summed messages with attention within
   each server over ordered ice, roots and hosted cards. Independently
   test two-way attention between breakers and ice. Preserve unknown
   identity slots and their positions. Use only visible card properties.
6. **Width.** Compare 192 and 256 at the same depth, token count and
   memory horizon. Report compute and memory in addition to strength.
7. **Memory and decks.** Increase the sequence length from 16 while
   controlling the number of observations per optimizer update. Separately
   test attention over recent seat-visible decisions, then explicit deck
   representations with counts and ownership. Reset history at game
   boundaries and respect shuffles and lost card tracking.
8. **Scale.** After replications, combine supported changes and rerun
   the original baseline. Additional scaling probes are width/depth/tokens
   of 192/5/16 with direct action attention, 256/6/16 and 384/8/32.
   A combined result cannot identify the effect of any one component.

## Selection

Use multiple independent training seeds and fresh development openings.
Each pair sees the same 144 deals per opponent in each seat, with fixed
controls. Report paired differences and deal-clustered intervals by seat
for Medium, Guarded, Past and frozen Hard. Show the non-Hard aggregate,
deck families and the spread across seeds. Track learning curves per
game and per GPU-hour. A gain against Hard alone cannot select a model.
Use the one-credit-short run and its funded counterpart only as diagnostic
probes. Leave move selection and rewards unchanged.

Measure progress towards 100,000 accepted games per GPU-hour during
simultaneous training on one host. Count verification, recovery, credit,
staging, both passes and saves. Report evaluation and backup time too.
Keep the [independent confirmation](study.md#independent-opponents-and-lists)
sealed until a frozen candidate is ready for the 70% target in each seat.

## Separating the value projection

For a full v2 Scratch fork, add `--separate-value-context` to the
treatment in a matched `scale.py` pair. Use the same teacher-free parent,
past opponents, deals, training seed, two epochs and update schedule.
Keep critic share at 1 and omit route features. Compare both pairs on
the four development opponents before trying a combination with reduced
critic gradients.

The default network uses one projection of the current board summary
and recurrent history. The treatment copies that projection and its
layer normalization for the critic. The policy and auxiliary tasks
continue using the original. The card encoder, latent blocks and GRU
still receive both gradients. This adds 74,304 parameters at width 192,
taking the reference from 2,610,307 to 2,684,611. Each of the four new
parameter tensors gets an independent copy of the corresponding AdamW
moments and step counter. No other optimizer slots move.

On CPU, the shared and split models produced identical initial outputs.
From the 245,760-game parent, the two four-game development smoke runs
reproduced the same opening rollout digest. The split model resumed
through game 245,768 with 108 optimizer slots. A separate restart test
reproduced the next weights and optimizer exactly. The smoke deals are
excluded from model selection.

The initial Context A and B plans use training seeds 97 and 101 and
independent deal prefixes `context-a` and `context-b`. Train 4,096 games
per arm from 245,760 in two blocks of 2,048. This keeps the opposing
checkpoints identical across arms, first 243,712 then 245,760. The
control runs first. Reuse its initial panels in the treatment and
compare the resulting directories with `fork_curve.py --lane scratch`.
Local preflight verified the parent, opponent sequence, all four
schedules and the expected model configuration before evaluation.

[E136](study.md#e136--does-the-critic-need-its-own-context-projection)
completed both seeds. Keep the shared projection. The split changed
Corp wins against Hard by +10 and -6 per 144 and Runner wins by -1
and -12. The transfer differences also reversed between seeds.
Defer combining this change with a reduced critic gradient.

## Replicating direct action attention

Heads B and C test the two relevant arms of
[Heads A](study.md#e106--action-attention-and-ppo-submission) from
Scratch at 245,760 games. Use the same full parent and frozen 49,152-game
Past opponent for both experiments. Past plays only in evaluation.
Use the E116 Linux simulator and the same TypeScript verifier in both arms.

```sh
python -B bench/neural/native_trial.py .neural/heads-b --heads scratch \
  --scratch .neural/long-f/scratch-245760.pt --past .neural/long-d/imitation-049152.pt \
  --exe .neural/progress-e116b --runtime bun --persistent-audit --packed-rollout \
  --defer-hashes --run-history --seed heads-b --deals heads-b-dev --training-seed 71 \
  --control-cache .neural/heads-b-controls --workers 12 --threads 6 --iterations 8 \
  --slots 384 --games 144 --parallel 144
```

For C, replace every `heads-b` with `heads-c` and use training seed 89.
The deal prefix selects registrations and game randomness. The numeric
seed selects torch initialization and PPO shuffling. Both arms start
with fresh AdamW state after the same compact 6-pass transfer, as in A.
Each trains on 3,456 accepted games. The trunk rate stays at 3e−6.
The treatment adds 49,536 parameters at 3e−4 with a zero output projection.
Check the actual optimizer groups, two passes, teacher-free ancestry and
first-round actions, policy inputs and audit records before accepting
the comparison. A disagreement invalidates the pair.

Score four policies on the same deals per seed. The full parent and
untrained compact copy measure the conversion cost. Compare trained
attention against trained control as the primary outcome. Report each
opponent separately because Guarded accounted for 13 of the 14 additional
Corp transfer wins in A. Examine speed and agreement across seeds before
combining this change with a larger network.

Both schedules passed local validation with all 613 print IDs in each
round, different workloads and byte-identical transferred weights.
A two-round CPU smoke run on separate deals completed both arms, four
audited games each and all four evaluation panels. The recovery test
also reproduced an uninterrupted attention checkpoint after restoring
the second AdamW group from a partial archive. These checks establish
the experiment setup only. See [E131](study.md#e131--action-attention-replications-on-scratch)
for the completed GPU comparison and the loss during conversion.

After both terminal R2 readbacks, run the following from `game/`.
Use the local controller log covering the named attempt.

```sh
python -B bench/neural/heads_replicates.py .neural/cloud-heads-e117/attempt-ID --controller LOG
```

The reader verifies the E117 plan, terminal digests, committed rounds,
initial trajectories, game counts and opponent controls. It hashes
checkpoint bytes without loading worker models. It recomputes the
paired score differences by seat from individual games. Add `--json`
to keep the machine-readable report. Each interval describes variation
in deals at a fixed seed. Report the range across seeds separately.
Timing includes committed training segments and recovery. Report
waiting for evaluation, backups and any discarded work separately.

The `Hard` column counts wins for a Hard pilot in the candidate's seat
on those same openings, including Hard vs Hard. The change and its
interval compare Attention with Control. The learning rates in the
report measure each arm's gain since the untrained compact copy
per 1,000 games and per training GPU-hour. These are descriptive
slopes over 3,456 games. A shorter job can amplify a noisy gain.

In the JSON output, `families.own` and `families.opposing` count
improved, tied and declined families. Their `leave_one_out` ranges
are fractions of games won or lost relative to Control after omitting
one whole family at a time. Each seed must contain the full 12 by 12
development grid. Check for changes driven by a single family before
deciding whether to run a larger comparison.

## Running the compression and depth controls

For new models, both `train.py ppo` and audited `native.py` accept
`--latent-tokens` and `--depth-layout`. These are the individual arms.
Use the same seed within each comparison and repeat with a fresh one.

| Arm | Additional options |
| --- | --- |
| Reference | `--width 192 --depth 3` |
| Larger bank | `--width 192 --depth 3 --latent-tokens 16` |
| Largest bank | `--width 192 --depth 3 --latent-tokens 32` |
| Two more self-attention blocks | `--width 192 --depth 5 --depth-layout two-read` |
| Third board read | `--width 192 --depth 5 --depth-layout alternating` |

Old checkpoints default to eight tokens and alternating blocks.
An explicit layout flag with an existing checkpoint must agree with
its saved config. For `native.py --resume`, repeat the original flags.
An equal parameter count cannot distinguish the two five-block layouts.
In a two-round CPU integration check, the five-block, 16-token two-read
model trained from scratch on four games in each engine. The audited
native restart reproduced the second round's sampled actions, weights
and AdamW state. This small combined configuration checks compatibility
only. No strength comparison has been made for it.

## Expanding a trained Scratch policy

A warm start asks whether additional latent capacity helps an existing
policy. Retain the separate random-initialization comparison for the
question of what representations emerge in the first place.

Use the full v2 eight-query Scratch policy with one complete AdamW
parameter group. `latent_fork.fork` copies each learned query two or
four times. In exact arithmetic this leaves attention and the mean
unchanged. Divide each replicated first moment by the repetition count
and each second moment by its square. Match the remaining parameters
by name, retaining their moments and step counts. The recurrent state,
number of board reads and legal choices stay fixed. Adaptive optimizer
epsilon, clipping and BF16 reductions can still change updates.

With `scale.py`, run a matched Scratch fork from the same league
boundary for each row. Use `--deterministic` and synchronous worker
dispatch. Specify a common training seed and a common split seed within
each set. Use the control panel at the anchor for all arms.

| Arm | Extra scale options for seed 103 | Question |
| --- | --- | --- |
| Base | none | Reference with 8 tokens |
| Copy | `--fork-latents 16 --split-fraction 0 --split-seed 103` | Does a larger bank drift without an explicit perturbation? |
| Split | `--fork-latents 16 --split-fraction .01 --split-seed 103` | Do distinct query directions improve on identical copies? |
| Wide bank | `--fork-latents 32 --split-fraction .01 --split-seed 103` | Does doubling the split bank again help? |

The perturbation is centered within each pair and has 1% of the
original query's norm. It runs once after the first AdamW update.
The immutable plan and checkpoint metadata pin the parent digest,
start, latent count, fraction and split seed. A full block restart
from the parent repeats the experiment. Loading a committed child
restores its optimizer without repeating the split.

Use `fork_curve.py BASE FORK --lane scratch --json`. It verifies
the parent, each logged block, past opponent, interventions and
development deals. For Copy vs Split it requires identical initial
rollout digests. For a change of shape it reports both digests and
whether they match. Even functionally equivalent networks can sample
different trajectories when a matrix size changes. Compare the
three larger arms to Base, Copy to Split and Split to Wide bank.

For the operator's E122 runs, use `python -B bench/neural/latent_replicates.py
ATTEMPT --controller CONTROLLER_LOG --json`. Supply the attempt under
`cloud-latents-e122` and the retained machine's E116 `after7.log`.
The reader verifies all 18 terminal receipts, locally pinned inputs,
training schedules, checkpoint hashes, controls, opening grids and the
five comparisons per seed. It recomputes paired gains and reports
training time including startup and saves. The paired jobs check the
optimizer and model on the worker. The local reader never opens
remote weights as models.

While training, `--partial` checks only completed jobs in the scheduled
order on each GPU. It reports missing jobs and omits cross-seed
comparisons until the experiment is complete. The baseline is an
eight-token control in each seed. Differences between those two
controls measure variation across seeds and openings. They cannot
estimate the effect of extra tokens.
Keep the relative effect of copying separate from the effect of
splitting. See [E122](study.md#e122--expanding-a-trained-scratch-policy).

## Depth at fixed width and token count

Use the full v2 teacher-free Scratch checkpoint at 245,760 games and
the same league schedule as the latent trial. Run seeds 109 and 113
on fresh development namespaces `depth-a` and `depth-b`. Each seed
has three arms of 4,096 games, each with four 1,024-game updates.
Use two PPO epochs, width 192, eight queries and critic share 1.
Measure both seats against the four development opponents on 144
openings each, with one fixed set of controls per seed. Share the
pre-training panel using `--initial-panels BASE`.

| Arm | Additional scale.py options | Reads of the board and menu |
| --- | --- | --- |
| Original | none | Blocks 1 and 3 |
| Five blocks with two reads | `--fork-depth two-read` | Blocks 1 and 3 |
| Five alternating blocks | `--fork-depth alternating` | Blocks 1, 3 and 5 |

For each seed, run `fork_curve.py BASE FORK --lane scratch --json`
against both expanded models. Compare the two five-block models
directly to isolate the third read. Use the training seed to initialize
the extra layers. Both new blocks start as identities with zero output
projections in the attention and feed-forward branches. Remap all 104
AdamW histories by parameter name. The 28 added parameter tensors
start without optimizer history. A resumed model must have the expected
layout, lineage, parent digest, game count and expansion record.
Mixed treatments, an altered initialization seed between layouts or
different pre-update trajectories invalidate the paired comparison.

See [E125](study.md#e125--depth-at-fixed-width-and-token-count)
for the CPU preflight. The [two development repeats](study.md#e159--two-extra-blocks-and-a-third-board-read)
favor keeping the three-block baseline. The five-block model with two
board reads improved Corp against Hard while losing Runner wins on
both seeds. Adding the third read did not resolve the tradeoff.
This tests growing a trained policy. Keep fresh random starts as a
separate question.

## A common starting policy for fresh width trials

Use the [E157 matched design](study.md#e157--width-at-a-fresh-scratch-start)
with `--lane scratch --scratch-width 192` or `--lane scratch --scratch-width 256`.
Run both widths from the same training seed and fresh development
namespace within each pair. Keep the two seeds independent. The first
uniform policy and zero values make the opening experience comparable.
Later policies can diverge. Scale both widths for the same number of
games and also measure the cost of each gain in GPU time. This
comparison includes the change in recurrent capacity that comes with
width. Four short training curves cannot establish the final ceiling.

The [two completed pairs](study.md#e203--compare-width-from-a-common-initial-policy)
favor keeping width 192 for routine work. At 32,768 games, width 256
helped Runner results against Hard on both seeds. It cost more time
and Runner results against the wider field fell in both pairs. Treat
the Hard result as a reason to check transfer at later checkpoints.
Avoid combining width with another change until the extra capacity
demonstrates a broader benefit.

For each complete pair, `width_replicates.py` reports the difference
in gains per training hour with a paired interval conditional on
the observed clocks. The separate `omit_family_pp` values recompute
the equal-game win difference after removing each family in turn.
They describe sensitivity across the development grid. Each seed
still counts as one training replicate.

## How far can a later loss train earlier memory?

The policy already carries a private GRU state through a whole game
for each seat. PPO normally replays 16 observations, starting at the
stored state from the game. A loss on observation 17 cannot teach the
GRU how to write memory on observation 16 across that boundary.
Longer training sequences also regroup minibatches and change how
frequently the hidden state is refreshed from the recorded state.
Use three arms to separate these effects.

| Arm | Additional scale.py arguments | Training behavior |
| --- | --- | --- |
| Base | none | Replay 16 observations per seat from the recorded state |
| Detached | `--memory-credit detached` | Replay 32 in two chunks, carry the new midpoint, stop gradients at it |
| Connected | `--memory-credit connected` | Use the same forward calls and allow gradients through the midpoint |

Use the [depth schedule](#depth-at-fixed-width-and-token-count) with
three original blocks and eight queries throughout. Use independent
training and development namespaces `memory-a` and `memory-b`, with
seeds 127 and 131. From 245,760 Scratch games train each arm to
249,856 in two 2,048-game blocks. Each block has two 1,024-game
rollouts. Use two PPO epochs per rollout with batches of 1,024
observations. Keep the same initial panel, registered decks, frozen
Past reference, past training policies and development opponents.
Do not change the history available at inference or between seats.

Run `fork_curve.py DETACHED CONNECTED --lane scratch --json` first.
Use each treatment against Base as a secondary comparison. All arms
must match the original rollout before training. The report checks
the arm tags, optimizer presence, assignments, two passes per rollout
and matching parent and past opponents. Its `training_blocks` counts
real learner steps, voluntary choices once, and the number of each
seat's steps and choices after the midpoint for both 32-step arms.
The last, padded part of a short game contributes no extra observations.
This is a measure of exposure. It cannot establish useful retention.

Compare per-seat transfer and frozen Hard on matched openings at
equal games and per training hour. Inspect how many decisions and
gradient updates fit in each wall-time budget. Keep the default at
16 until there is a reproducible benefit on independent opponents.
See [the starting checks](study.md#e128--credit-through-recurrent-memory).
Use the research Python environment for the pinned two-seed check.

```sh
python -B bench/neural/memory_replicates.py .neural/cloud-memory-e128 --preflight
python -B bench/neural/memory_replicates.py .neural/cloud-memory-e128/attempt-a5eba85868664f9d85c9595a125ba849 --controller .neural/cloud-credit-e129/after14.log --partial --json
```

A partial report requires at least one terminal receipt. A checkpoint
backup alone cannot count as a completed job. Replace `--partial`
with `--load` after all twelve receipts arrive. The reader checks
the local archive and checkpoint hashes. Tensor and optimizer checks
run on the pinned worker. Only compare Connected and Detached after
the corresponding paired job has completed.

## Attention between visible cards

Test whether a learned message between specific board positions helps
either seat. The model still receives both registrations, one seat's
observations, its own private history, and all legal actions. Keep
the existing messages and add one residual attention head of size 32.
All arms use the same eight latent queries and three backbone blocks.
This experiment measures the extra read on top of the existing sums.

| Arm | Additional scale.py arguments | Keys visible to each query |
| --- | --- | --- |
| Base | none | Original messages |
| Server | `--fork-relation server` | The server summary, ordered ice, root and hosted rows linked to the same summary |
| Breaker | `--fork-relation breaker` | Installed icebreakers read ice positions and ice positions read installed icebreakers |

Use only links in the projected observation. Unknown ice stays unknown.
The breaker test uses a printed subtype on an installed card, including
an installed hosted breaker. The model must learn costs and compatibility.
A zero key and value keep empty queries well defined and allow a query
to modulate the response to a single card. Form messages after restoring
all copies of the rows and their original one-based links. The mask
grows quadratically with padded board size. Check peak memory and time
on actual GPU workloads before adopting it.

Use the [depth schedule](#depth-at-fixed-width-and-token-count) with
`--deals relations-a --training-seed 151` and then
`--deals relations-b --training-seed 157`. Share the initial panel and
control cache within each seed. Set `--initial-panels BASE` on the
two forks. Each new head starts with zero output, a separately seeded
query, key and value projection and two fresh optimizer slots. Preserve
all 104 AdamW histories. Training includes the head in global clipping
so even the first update can change shared gradients. On resume check
the exact mode, seed, parent digest, optimizer and starting boundary.

Run `fork_curve.py BASE SERVER --lane scratch --json`, then compare Base
to Breaker and Server to Breaker. Require equal initial rollout digests.
Assess both seats on fresh development deals against Medium, Guarded
and Past, with Hard reported separately. Compare gains over the parent
per 4,096 games and per training hour. Use only full v2 checkpoints.
See [E143](study.md#e143--server-and-breaker-attention).

## Explicit context from both registered lists

Use the depth schedule for a three-way teacher-free comparison. Hold
the normal board rows, card embeddings, recurrent memory, legal action
set, shared losses and optimizer history fixed. The original network
already reads the registration and copy counts. This trial asks if a
dedicated summary helps it use that information.

| Arm | Additional scale.py arguments | Weight for each design |
| --- | --- | --- |
| Base | none | No additional summary |
| Designs | `--fork-relation designs` | Equal within each side |
| Copies | `--fork-relation copies` | Printed count divided by registered deck size |

Pool the projected registration rows separately for Corp and Runner.
Concatenate the two means in that fixed order, project to 32 features,
apply GELU and project back to width 192. Add that vector to every
latent before the first board read. Never pool live cards, prior actions,
observed accesses, deck order or belief labels into these means. The
second projection starts at zero. Each treatment adds 18,432 parameters.
Only the relative weighting changes between Designs and Copies. Count
is still an input feature of every registered row in both treatments.

For each of `decks-a` (seed 181) and `decks-b` (seed 191) run 4,096
games per arm from the ordinary 245,760-game Scratch parent. Compare
all three pairs at equal games and per hour on the same fresh 144
development openings per seed. Keep the four-opponent evaluation and
the 70% per-seat confirmation gate unchanged.

## Attention over a seat's recent decisions

Use `--fork-relation recent` with the ordinary full v2 Scratch parent.
Keep the GRU at 192 units and each PPO sequence at 16 steps. After the
GRU, query the preceding eight observations of the acting seat. The
new output projection starts at zero. Its residual affects the shared
policy and value context. The GRU state itself remains the first 192
words. At rollout and training boundaries keep eight additional records
in the same per-game, per-seat state. Every record has 32 FP32 words.

The columns are state indices 0 through 24, 26, 27, 38 and 39, the
prior action kind visible in zone 22, the legal option count and a
validity bit. A record describes what the player saw at that prompt.
It contains no answer to that prompt, card identity, hidden label or
server address. At step t the model reads t-8 through t-1. During
training it projects the raw records with the current parameters,
including when the history crosses a truncated sequence boundary.
The model excludes padding in the initial history and has an empty
attention option. The input wire format and board stay fixed.

Compare `recent-a` and `recent-b` to their own controls with seeds
197 and 199 respectively. Allow the extra 1,024 bytes per saved
observation when sizing batches. Keep the wider state out of older
GRU-only probes. Run `structure_replicates.py` using
`.neural/cloud-recent-e168b` for preflight. Repeat on the attempt
directory with the controller log to check first-rollout neutrality,
controls and paired gains.

For [audited compact training](study.md#e223--carry-recent-through-audited-compact-self-play)
start both arms with the same converted Scratch checkpoint in
`native.py --resumable` with independent audit workers. Give only
the treatment `--recent-seed SEED`. Repeat this flag on resume. Keep
the training seed and all optimizer settings equal. Compare the
first update's shared inputs before reading development results.
The compact and full v2 studies have different optimizer histories
and timing opportunities. Report them separately.

## Checking the depth and relation trials

From `game/` with the research Python environment, run the preflight
on `.neural/cloud-depth-e125`, `.neural/cloud-relations-e143b` or
`.neural/cloud-decks-e162`.
After a run, pass the actual attempt directory and the corresponding
controller log.

```sh
python -B bench/neural/structure_replicates.py QUEUE --preflight
python -B bench/neural/structure_replicates.py ATTEMPT --controller LOG --json
```

The preflight validates the pinned input manifest and archive, planned
configurations and four assignments per arm. It passed for all three queues.
The default report requires all 12 terminal receipts for one study.
During training `--partial` verifies the completed prefix per device and
waits for each paired worker before reporting that comparison. It checks
the full experiment record, all 144 family pairs, identical initial
trajectories and separate seeds. The local reader treats weights as
opaque bytes. Verification of the model configuration and optimizer
presence depends on the pinned paired worker. Compare the two seeds
separately before interpreting the descriptive mean.

## Training load across the two devices

Add `--load --json` to a complete Latents, Depth or Relations report
to match `load.jsonl` to the remote trainer launch times. The operator
needs the training Python environment for the readers. Directory names
and input fingerprints are fixed per trial. Device slots follow sorted
GPU UUIDs and may be in reverse order from the physical GPU indices.
Use only telemetry saved under the same attempt as the verified trials.
The monitor log sits outside the terminal archive digests.

* `load.by_slot` includes every usable poll in that lane's half-open
  training windows with its own activity flag. The other lane may be
  evaluating, starting or finishing independently.
* `load.simultaneous` includes only polls within both training windows
  and both activity flags. Omit one sampling interval on both edges
  of each window. `load.same_arm` applies that filter separately for
  each matching pair of architectures.
* Compare the games, choices and elapsed time over the whole training
  windows. The subset of simultaneous polls can miss different phases
  on each GPU. Utilization on that subset cannot establish the rate
  of games finished in parallel. See [E147](study.md#e147--complete-four-way-query-expansion).
* For paired benchmarks, parse both device assignments even when the
  controller wrote them on one line. Keep restored jobs distinct from
  freshly started jobs when interpreting timing.

## Checking longer baseline runs

[Horizon B](study.md#e188--does-more-full-profile-scratch-training-transfer)
had more wins against Hard in both seats with little overall change
against the three transfer opponents. [C and D](study.md#e193--replicate-the-longer-scratch-baseline)
both improved Runner transfer. Corp results against Hard varied
across seeds. Use the final +16,384 comparison
against that seed's shared parent panel. The three intermediate
checkpoints are correlated measurements of the learning curve.
Check both axes of the family report and the time per block.
Never pick the best intermediate Hard result as the endpoint.

```sh
python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e181/attempt-8d04571d3df540ad96b52da847519eee --controller .neural/cloud-horizon-e181/after20.log --json
```

Use the matched architecture and learning-rate comparisons before
allocating a longer training run. All individual endpoint intervals
in E193 include zero. Keep the two decisions separate. A faster
PPO implementation still needs independent rules checks, and an
architecture needs evidence of better learning per game or per
GPU-hour.

## Separating rollout and learning in Width

Use `width_replicates.py ATTEMPT --controller LOG --load`. With
`--partial`, require at least one completed and verified trial on
each slot. The simultaneous results use only those terminal trials.
Slot order follows sorted GPU UUIDs. Keep the monitor file with its
attempt. The archive hashes cover the training evidence separately.

For each launch, the pinned trainer logs rollout, staging plus PPO
and save in order. Subtract half of the reporting unit from every
duration to bound rounding. Find the latest possible start of a
phase by working back from launch completion, and the earliest
possible end by working forward from launch start. Sample only
inside the overlap with an extra monitor interval at both ends
on both slots. Preserve unclassified polls in the total. See
[E197](study.md#e197--locate-idle-gpu-time-during-simultaneous-width-training)
for the first partial measurement.

## Paired tests on the projected observations

E208 asks whether the policy benefits from projected references in
the current decision. Both arms retain the history of prior accesses.
Compare the initial effect of changing inputs separately from the
effect of learning. Subtract each policy's starting win rate from
its endpoint on the same openings, then compare these improvements.
Group repeated opponents on the same opening for the paired interval.
Trajectories may differ from the first choice.

E209 uses the same observation profile in both arms. It tests whether
limiting extreme actor advantages improves play. Match every first
rollout before applying the treatment. Interpret results separately
from E208 because the training seeds and deals differ. For either
test, compare both seats, report Hard separately and keep all three
transfer rivals. Two development seeds cannot establish convergence
or certify the 70% target.

Run the offline readers from `game/` with the attempt directory and
the controller log that actually launched it. They expect both
terminal archive receipts and the frozen schedules. Keep partial
logs out of treatment comparisons.

```sh
python -B bench/neural/link_replicates.py LINKS_ATTEMPT --controller LINKS_LOG --json
python -B bench/neural/bounded_replicates.py BOUNDED_ATTEMPT --controller BOUNDED_LOG --json
```

## Sensitivity to the evaluation field

Use `structure_replicates.py ATTEMPT --controller LOG --json --sensitivity`
for the Depth, Relations, Decks and Recent comparisons. For a running
study, `--partial` admits only pairs that already have a verified
comparison archive. Original rows remain intact. The extra rows
compare Hard, the full transfer group, then transfer after omitting
each individual rival. The same options work when the left arm is
another trained variant. Each comparison uses its actual clocks and
the common starting panel.

Each of the 144 paired openings contributes one observation, with the
selected opponents averaged within that opening. The per-hour interval
conditions on the two measured training times and one training seed.
The family section omits one entire row or column of the 12 by 12
grid at a time and recomputes the endpoint difference in percentage
points. These are exploratory checks. A large pooled gain due to a
single opponent is weak evidence for changing the baseline.
