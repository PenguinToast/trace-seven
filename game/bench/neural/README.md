# Training and evaluating a neural pilot

Run these commands from `game/`. This is an offline experiment. It uses the real Match engine and both registered decklists. It needs no database, saves, server, network service or recordings of people. The browser and production bots do not load PyTorch or these weights.

See the [paired training experiments](study.md), [independent belief model and search comparison](search.md), and [native simulator work](../rust/README.md). Full-pool training and strength measurements use the TypeScript referee. The [native PPO parity experiment](../rust/README.md#manual-policy-and-ppo-parity) uses a separate input schema and a restricted set of registered lists. The [audited simulator](../rust/README.md#audited-mixed-deck-rollouts) supports mixed lists by replaying every game through TypeScript before a PPO update.

For an isolated Linux GPU worker, see [Vast training and private recovery points](CLOUD.md). Neither the game nor normal local training needs cloud access.

The strength target is **at least 70% wins against frozen Hard as Corp and
at least 70% as Runner**. One independent 576-deal rotation requires 404
wins per seat. Keep the confirmation deals sealed during development.
The [evaluation protocol](study.md) also requires a convincing paired
improvement and checks for regressions against other opponents.

## What the planning experiments tell us

Keep scaling the recurrent Scratch learner as the comparison.
The practical question is whether a player making its own decisions
wins more after the same amount of experience and training time.
Both registered lists are public. Decisions and memory use only the
acting seat's observations. Hard is a frozen evaluation opponent.
Leave independent confirmation closed until the development scores
support the target in **both** seats.

| Question | Evidence | Research decision |
| --- | --- | --- |
| Is the one-credit setup a frequent mistake? | [E1198](study.md#e1198-does-one-setup-credit-change-ordinary-games) changed four clicks and zero winners in 1,152 paired games. The detector covered eight visible ice and breaker combinations. | Avoid a special reward or move override. The narrow test leaves other setup mistakes open. |
| Do specialist opponents help? | [E1247](study.md#e1247-single-opponent-sparring-versus-equal-budget-mixed-training) matched the extra 40 updates with 50/50 mixed training. The Corp advantage against a third Runner was +2.78 points, paired 95% interval −1.74 to +7.29. | No clear advantage. The experiment did not train Runners against those Corps. |
| Does the Runner miss valuable late plays? | [E1512](study.md#e1512-does-playing-the-newly-available-event-actually-help) changed 64 decisions across 306 games. Six losses became wins and five wins became losses. | Test how the learner prepares for and values the rest of the turn. There is little evidence here for increased play frequency on its own. |
| Does scaling help? | [E1358](study.md#e1358-what-did-another-million-games-buy) found a +9.23 point Runner trend against Hard over 1,036,800 games per learner. [E1407](study.md#e1407-ordinary-self-play-on-the-independent-development-shuffle) measured the next 103,680 games on two shuffles. Runner gained +0.69 and +5.03 points, pooled +2.86 [−0.70, +6.43]. | Track long spans. Use the same openings within a comparison, then test new shuffles. |
| Should we search for a two-turn plan during play? | [E1356](study.md#e1356-does-following-a-plan-into-the-next-turn-win-more-games) tested 5,184 games. Following the plan into the next turn added 0.87 points on Medium and Guarded, paired interval −3.65 to +5.21. [E1357](study.md#e1357-do-the-same-plans-look-good-in-another-sampled-world) found unstable rankings across hidden worlds. | Evaluate the learner unaided. A plan must survive new information and the opponent's responses. |
| Do new openings need another round of follow-through? | [E1515](study.md#e1515-do-changed-openings-work-better-with-another-turn-of-follow-through) tested 1,728 starts. The extra round changed the opening advantage by +0.04 points against Medium and Guarded and −0.66 against Hard. | Both intervals include zero. Test alternatives across several decisions while keeping the ordinary course. |
| Which decisions improve together? | [E1399](study.md#e1399-scaling-improved-runner-play-without-a-clear-handoff-penalty) found +8.51 points on Medium and Guarded over a million games. Switching policies within or across turns had no clear cost. [E1419](study.md#e1419-runner-growth-was-distributed-across-the-turn) attributed a separate +7.99 points across opening main decisions (+3.08), later main decisions (+2.13) and other decisions (+2.78). | Keep the entire turn in scope. These handoffs measure where the player improved, leaving the causes of remaining losses open. |

[Advance](study.md#e1530-how-much-does-scaling-explain-through-advance)
finished at 338/576 as Corp (58.7%) and 253/576 as Runner (43.9%)
against Hard. The same-seat Hard controls were 178/288 (61.8%)
and 110/288 (38.2%). The fitted Runner gain across twelve courses
was 8.31 points against Hard. It was 1.83 across the last six,
with a 95% family interval of −3.88 to +7.47. Voyage continues
all four original optimizers on fresh registered pairs.

[Finishing the planned turn](study.md#e1524-following-the-chosen-four-click-plan-changes-games-without-a-clear-gain)
cost two net wins against Medium and Guarded on 576 starts.
[Extending through the next turn](study.md#e1526-what-does-committing-to-the-next-runner-turn-add)
cost six against the same opponents. In
[E1529](study.md#e1529-does-a-ranked-plan-propose-the-same-move-after-the-corp-reply)
only 102 of 406 real substitutions reproduced an ordered pair of
actions from a forecast. Both actions could still be legal even
when the ranking changed. Test plans that track the intended
action and reconsider it using the new board before training on
their selections. The current experiments do not show a reliable
benefit over ordinary play.

On two development shuffles of the original league, ordinary Traverse
won 673/1,152 as Corp (58.4%) and 505/1,152 as Runner (43.8%) against
Hard. Hard playing the same seats won 349/576 (60.6%) and 227/576
(39.4%). Each control served two learners. Keep the
[expanded-deck comparison](study.md#e1467-does-training-across-the-catalogue-help-on-unfamiliar-decks)
separate because both the roster and the reference engine differ.

The main training experiment compares ordinary learning with two ways of
giving an opening action credit for what happens over two Runner turns.
One uses the played line. The other evaluates an extra legal choice at
the same opening, then independently verifies that line. Both follow the
frozen rollout policy through subsequent clicks and the Corp's responses. A line
that ends early uses its outcome. Otherwise the learner estimates the
remaining value at the next boundary. The alternative adds compute and
does not count as an accepted training game.

Read [equal games](study.md#e1370-compare-planning-with-ordinary-learning-on-paired-openings-and-gpu-time),
[fresh shuffles](study.md#e1376-measure-what-changes-on-the-second-shuffle)
and [similar training time](study.md#e1387-give-the-time-limited-policies-an-independent-field)
together. Compare the two planning treatments as Runner against Medium,
Guarded and Past, then check each against ordinary self-play. Report
Hard separately and check for a Corp regression. A gain that appears
only against Hard is insufficient.

[Both development shuffles](study.md#e1509-the-runner-gains-against-hard-shrink-on-the-second-shuffle)
are complete at equal training games. Against Hard, the one-line
and two-line learners each gained 21 Runner wins on the first
shuffle. They gained 2 and lost 16 respectively on the second.
Across the other three opponents, their combined changes from
ordinary were −17 and −1 in 3,456 Runner games per method.
Keep the ordinary course. The comparison leaves open whether a
policy can learn to coordinate the actions after its opening.

[Within the ordinary training time](study.md#e1513-does-two-round-credit-help-within-the-ordinary-time-allowance)
Single gained 27 Runner wins against the other three rivals
on fresh deals and lost one against Hard. Of the 27, 24 came
against Guarded. The family-based intervals include zero.
Both Paired runs restarted, so their elapsed times cannot
support a matched comparison.

## Current Scratch comparisons

- E900 completed 414,720 games. The direct TypeScript verifier
  sustained 83,181 games/hour per GPU on the matched measurement
  windows, with both PPO passes and all repairs. The complete mixed
  run averaged 79,290. Hard development results at the endpoint were
  306/576 Corp and 218/576 Runner. The new Rust executable matched
  all 960 archived updates including the three corrected games.
- E907 compares a shared next-menu forecast with a detached probe.
  Read a terminal report with `group_intervals.py FORECAST_VERIFIED_JSON`
  to pool paired outcomes by seat while keeping opponents clustered.
  E989 found 23.5% lower late training forecast error with shared
  gradients, but no reliable strength gain. Against Hard the shared
  arm scored 152/288 Corp and 108/288 Runner, compared with 147/288
  and 122/288 detached. Keep ordinary PPO as the default.
- E983 tests 3e-6 vs 6e-6 from identical E900 weights and AdamW
  state on each device. Use `forecast_progress.py ATTEMPT --tempo`
  for the first paired rollout and `tempo_results.py ATTEMPT` for the
  terminal comparison. E907 precedes it in the queue. Both experiments
  fork E900 directly. Count only one arm toward each learner's age.
  The first 40 rounds of the proposed E978 schedule belong to E983.
  E990 verifies the worker handoff and first two recovery points.
- E991 continues four E900 learners on 414,720 fresh games. Compare
  ordinary staging with one host packing job per update during credit
  and verification. See `credit_results.py ATTEMPT --progress` and
  `circuit_panels.py --credit ATTEMPT --follow`. CPU scoring can start
  from the sealed parents while both training GPUs finish E983.
- E992 removed 36 extracted copies from the completed E851, E859
  and E900 CPU fields. Use `circuit_panels.py ATTEMPT --through 240`
  with the matching course flag and no `--play` to restore them
  from the retained archives before a historical weight analysis.
- E993 measures a profile-guided Rust actor. It reduced Rust CPU
  time 14.5% and replay wall time 1.2% with a 5 ms response floor.
  E995 combines direct reads and delayed routing on Windows and
  reduced CPU replay wall time 11.9%. Neither measures GPU training.
- E994 prototypes a short memory of old policy targets on verified
  self-play histories. It has no access to rewards or old value
  targets in the replay loss. Keep it outside the production learner.
- E996 measures the effect of starting a sequence with older recurrent
  state. Top choices changed in under 0.5% of comparisons across a
  16-game sample. E997 verifies the E993 build against 69,984 games
  with `compiler_check.py ATTEMPT --workers 2`.
- E998 keeps the base rate after the E983 transfer screen. Training
  reached 85,785 accepted games/h per GPU including both passes and
  the independent referee. E999 records the E991 handoff and opening
  scores. Compare on the E991 grids at updates 120 and 240.
- E1000 retains each E900, E907 and E983 endpoint in R2. E1001 packs
  900 private early diagnostics into two local archives. From the
  operator game directory run `early_diagnostics.py` with Python 3.12
  and zstandard to check both, or add `--restore NAME` for one file.
- E1002, E1004–1006 and E1008 test a small memory of previous policy targets.
  E1005 shows that holding a historical gradient for half a PPO pass
  can make it stale. Keep the shorter refresh schedule experimental.
- E1003 times Linux packet ownership. E1007 replays the corrected
  set-aside access on seven paths with `credit_repair.py`. E1009
  records two staging comparisons, pending the full E991 result.
- E1010 compares historical policy replay to a zero-weight control at
  the same learning rate. From the operator game directory run
  `anchor_plan.py --check --deals` for the sealed package or
  `anchor_rehearsal.py --exe WINDOWS_ACTOR --deals --count 3` for
  a disposable CPU interruption test. Use `anchor_results.py ATTEMPT`
  on completed paired runs. Both use independent E900 base parents.
  E991 supplies the retained worker after verification.
- E1011 measures how BF16 targets affect the replay gradient on CPU.
  E1012 records four interim E991 staging pairs.
- E1013 measures CPU scheduling by phase on both assignments. Use
  `credit_scheduler.py FILE [FILE ...]` with the operator samples.
  E1014 tests a faster Rust staging cache with `credit_cache.py`
  and `credit_cache_replay.py`. Keep the active E991 binary fixed.
- E1015 runs `seat_transfer.py E983_ATTEMPT` in the CPU-only
  environment. The proposed change to shared layers did not
  replicate after controlling for the size of the policy step.
- E1016 removed 16 duplicate local checkpoints. The operator's
  `duplicate-weights-e1016.json` maps every old name to a retained
  byte-identical source. The earlier R2 cleanup remains sufficient.
- E1017 replays sparse actor batches with `actor_tail_build.py`
  and `actor_tail.py`. Keep the six-game cutoff. Fewer worker
  dispatches did not reliably reduce elapsed time.
- E1018 checks whether Runner deficits recur across fresh deals.
  At E991 update 120, Corp scored 293/576 and Runner 229/576
  against Hard. On the 74 previously weaker Runner matchups the
  combined score against Medium, Guarded and Past stayed at 569/888.
  Use credit_deficits.py with the midpoint and terminal report hashes.
- E1020 found no advantage to blending three snapshots after matching
  policy displacement. E1023 matched 271,728 E991 games through the
  fixed Linux Rust actor, including two repaired games.
- E1019, E1021–1022 and E1024 prepare a separate cache comparison.
  Run cache_update.py E849_ATTEMPT on CPU to check the Rust builders
  through sampled optimizer steps. GPU performance remains unmeasured.
- E1025 consolidates 131 historical translation sets into a private
  archive. From the operator game directory use historical_languages.py
  --list and --restore NAME before rerunning those old snapshots.
  E1026 transparently compresses older schedules in place.
- E1027 and E1031 prepare four Scratch continuations from E991. Compare
  Rust board caching and compact Bun verification independently on
  both GPUs. See cache_plan.py, cache_rehearsal.py, cache_results.py and
  circuit_panels.py --cache. Preserve every verification and PPO pass.
- E1028 replays 5,184 accepted games with the compact verifier. E1029
  tests faster CPU credit in isolation. E1030 measures overlap between
  training and development lists without reading scores.
- E1033 fixes approach continuity in the Rust actor after a nested
  sacrifice. Recheck the five paths with credit_approach.py.
- E1034 measured 86,229 accepted games/h per GPU over 414,720 games.
  Use peer_tail.py on completed attempts for E1038's comparison
  of concurrent and solo execution. The solo samples are short.
- E1035 and E1036 retained the terminal R2 backups and removed older
  E991 generations and unscored E907 and E983 worker weights.
- E1037 finished the E991 development panels. Against Hard, Corp won
  323/576 and Runner 237/576. Pass --rate-gains to credit_deficits.py
  with the two E1037 pins to compare the learning rates. E1039 verified
  identical results after retiring the 12 scoring copies. The analysis
  restores weights from the retained archives temporarily.
- E1041 uses lean_verifier.py on Linux to compare four independent
  audit projections. Numeric slot lookup alone saved 4.1% in a CPU
  replay. It still needs replication and an end-to-end measurement.
- E1042 counts title-set novelty with context_registration.py. Preview
  the matched Runner field with
  `bun bench/neural/offline/runner_context.ts --start 2152 --count 40 --check`.
  This tests schedules only. Keep the field separate from E1027.
- E1043 verified both E1010 archives with anchor_results.py. Applying
  historical policy KL gave 141/288 Corp and 107/288 Runner against
  Hard versus 141 and 118 for the control. Keep ordinary PPO.
- E1044 retired old parity dumps, compiled artifacts and raw tapes for
  E689, E690 and E699. Consult study.md for retained results. Raw
  replay needs the retired inputs regenerated.
- E1045 stages E1027 from all four E991 endpoints. The worker
  reconstructed the signed 204.6 MB package from a 4.18 MB delta.
  See [cloud recovery](CLOUD.md) for which dependencies to keep.
- E1046 checked the first 864 accepted games and both R2 publications.
  Use `cache_results.py ATTEMPT --progress` for verified prefixes.
  The first few saves include startup. Score performance over the
  prespecified matched blocks. Keep the active backup windows.
- E1047 tests whether rotating one nonbreaker Runner playset improves
  transfer at fixed marginal card exposure. Use context_plan.py --check
  --deals to reproduce both schedules, context_rehearsal.py for local
  recovery and context_results.py ATTEMPT for the paired comparisons.
  Both learners on a device use one E991 parent and the same random
  seeds. The changed decks can produce different choices immediately.
  Keep both development grids separate from confirmation.
- E1048 checks the E1027 forced encounter in both 432-game replays
  and all 44 short replacement paths. Run `cache_encounter.py ATTEMPT
  --exe ACTOR --sha256 PIN --bun BUN` from the operator game directory.
  The full actor and reference checks run locally. Keep the active
  campaign on its original binary until the comparison is complete.
- E1049 compares a host index with the existing TypeScript verifier.
  Use `host_index.py E991_ATTEMPT 103 173 --games 32` to repeat the
  second sample. Keep the existing verifier given the small effect.
- E1050 tested an extra Runner action readout conditioned on the
  Corp registration. Across four Scratch learners, its held-out
  gradient score trailed matched substitutions on both deck splits.
  Keep the current policy with both registered lists. See
  `list_gradient.py` and `list_report.py` for the local CPU study.
- E1051 tests lossless per-seat board compression in a private actor.
  Run `delta_actor.py`, `delta_build.py` and `delta_bench.py` as in
  study.md. The pipe carried 76.5% fewer bytes. Replay with a simulated
  inference delay took 1.9% less time over 3,456 training games.
- E1052 compares kind-level and flat exploration at matched KL.
  `kind_capture.py` and `kind_calibration.py` replay frozen Runner menus.
  Extra kind coverage was small and fewer distinct Play designs were
  sampled in expectation. Keep the existing learner.
- E1053 retired 3.30 GB of closed local artifacts. Keep the E97
  toolchain, E541 AB inputs and historical reports. Regenerate the
  E547 activations before repeating follow-up analyses.
- E1054 defers encounter row updates to the correct rules boundaries.
  Use `cache_encounter.py --suppression` with the E1027 attempt, actor,
  digest and Bun runtime. E1055 reports the paired training clocks
  and CPU layout for the next placement comparison.
- E1056 repeats the paired rate test at the E991 Scratch parents.
  Use `placement_plan.py --check --deals`, `placement_rehearsal.py`
  and `placement_results.py ATTEMPT`. Both rates run under both CPU
  layouts. Compare only complete intervals during which both GPUs
  share one layout. Keep every game in the full training clocks.
- E1057 measures E1027 progress against Hard and independent rivals.
  Run `cache_strength.py --mid SHA256 --attempt E1027_ATTEMPT` with
  CPU Python and the pinned Bun runtime. Add `--end SHA256` after
  endpoint scoring. Count each common control once on each grid.
- E1058 retires four historical overlays and a duplicate checkpoint.
  Use the private recovery map in `retired-overlays-e1058.json` to
  find retained copies, including the four E975 Horizon weight paths.
- E1059 compresses historical text artifacts in place. Paths, times
  and digests are unchanged. E1060 tests E1056's timing filter on
  recorded runs without CPU assignment changes. Report sensitivity
  per device separately from the strict simultaneous estimate.
- E1061 and E1065 test a signed-word BF16 lookup at the actor's
  numeric inputs. Use `numeric_lookup.py` for the CPU check. Reserve
  `--cuda` for an isolated GPU window. Use `numeric_demand.py E1027_ATTEMPT`
  on the CPU operator to weight the 17 graph buckets from eight real
  updates. Add `--timing FILE` to consume the CUDA benchmark JSON.
- E1062 and E1063 examine Runner learning by opposing identity. Use
  `exposure_weights.py E983_ATTEMPT` and `exposure_transfer.py E983_ATTEMPT`
  with CPU Python. The balanced loss showed no consistent benefit
  across the four self-play splits. Keep ordinary sampling.
- E1064 checks both registered lists, visible prints, the ordered
  options and typed history across engine versions. From research game/
  run `bun --no-env-file --no-install bench/neural/offline/catalog_preflight.ts --candidate ../../netrunner/game --survey`.
  Use `--legacy` for a diagnostic comparison with the old pool.
  E1066 checks current menus in an isolated Rust command. See the
  [probe instructions](../rust/README.md#current-menu-replay).
- E1067 retired 739 old build outputs and replay dumps. Regenerate
  affected E334, E343, E350 and E392 traces from the retained inputs
  before repeating those comparisons.
- E1068 removed the duplicate E834, E844, E849, E851 and E859 final
  archives from R2. Restore those jobs from the operator copies.
  E1069 allows the E1027 rolling window to shrink only after a
  verified handoff to E1047. Keep both new terminal pairs.
- E1070 adds four-way activity accounting to `gate_activity.py
  E1027_ATTEMPT --capacity --frontier`. Read `by_configuration` per
  device. E1071 checked offline kernel compilation for both GPU
  generations. GPU equivalence and timings remain unmeasured.
- E1072 reports 88,476 accepted games/h per GPU over E1027. Keep
  the ordinary builder. Compact verification needs replication.
  E1073 records E1047's deployment and both verified E1027 terminal
  archives. The earlier E1027 rolling snapshots have been retired.
- E1074 reconstructs 1.29 million E1027 calls. Hitting 100k games/h
  with the tail fixed needs about 21–23% less time before the last
  32 games. E1076 skips empty Rust shards after refills with no clear
  wall-time gain. Keep locked actors and their fingerprints intact.
- E1075 compares incoming AdamW momentum on independent registrations.
  Keep normal optimizer state pending evidence of a playing gain.
- E1077 joins four consecutive Scratch courses on the same scoring
  engine. Fitted transfer gains were +5.33 and +3.45 points. Hard
  gains remain uncertain. E1079 closes E1027 at 316/576 and 227/576
  versus Hard. E1080 and E1081 retire duplicate scoring and R2
  copies. Use the local archives to recheck historical scores.
- E1078 and E1082 compare seat-local and within-batch board reuse.
  E1083 matches six complete CPU frames. To replay the GPU test
  use `actor_graph.py export` and `bench` as described in E1084.
  The 74.69% projected slot reduction is limited to eligible boards.
- E1086 checks twelve successive optimizer steps with
  `trajectory_transfer.py E983_ATTEMPT`. Preserve the inherited
  AdamW state. The Runner gains rarely survived the cost to Corp.
- E1087–E1089 price board reuse on a 4090. Run `actor_route.py
  E1027_ATTEMPT --tape` for the Rust host cost. Five sampled GPU
  frames were exact. One had BF16 drift despite identical top choices.
  Keep the ordinary actor until sampling and full training are checked.
  E1094 adds `actor_drift.py IN.npz CHECKPOINT --frame 200` to count
  differing shared draws with the pinned E1089 inputs.
- E1090 and E1091 measure Runner identity exposure and qualify
  `--same-identity` in the offline list generator. E1093 closes E1047
  at 86,316 games/h per GPU. The exchanged lists improved Corp transfer
  by 3.94 points versus stock. Runner won 109/288 versus Hard compared
  to 120/288 for stock. Keep the ordinary course.
- E1092 and E1095–E1097 cover local compression, historical traces
  and the E1047 handoff. Retain both endpoint archives and the E849
  CPU fixtures. The earlier E358, E410, E834 and E844 CPU replays
  need their retired binaries, traces or weights regenerated.
- E1098 verifies recovery support before scheduling. See the
  [operator instructions](CLOUD.md) for interrupted publications.
- E1100 continues the four E1027 Scratch optimizers on fresh ordinary
  registrations. Use `sweep_results.py ATTEMPT` for the standard and
  compact verifier comparison, `gate_activity.py ATTEMPT --capacity
  --frontier` for phase timing and `circuit_panels.py --sweep` with
  `pooled_growth.py --sweep` for paired development results.
- E1101 retires 2.15 GB of local E834, E844, E849, E851 and E859
  training archives. Keep the reports, scorer and current checkpoints.
  Exact restoration of those historical runs requires regeneration.
  E1102 introduced score-only analysis for E859. After the E900
  retirement use the E1129 option below for the four-course trend.
- E1103 protects both current placement archives until the E1100
  deployment is verified. E1106 retires duplicate remote E1010 and
  E1047 copies. Restore those pilots from their local archives.
- E1104 compares 19 stages with `actor_stages.py IN.npz CHECKPOINT`.
  E1105 uses `actor_route.py E1027_ATTEMPT --paired` to compare CPU
  routing on the same 432 games. The 20.2% saving applies to routing
  alone. The running course keeps its existing actor.
- E1107 unifies the matched pilot readers. E1056 sustained 85,273
  accepted games/h per 4090, or 57,490 with GPU evaluation included.
  Keep unrestricted CPU placement. The two learning rates still need
  a longer transfer comparison, especially as Runner. E1100 is that
  comparison. The E1056 terminal generation remains local and on R2.
- E1108 tested the compact actor on GPU. Even unchanged greedy moves
  can mask different sampled actions. The first difference was in the
  incoming message projection. Test `actor_receive.py IN.npz CHECKPOINT`
  on GPU before adopting its single padded projection. Training still
  uses the original dense actor.
- E1109 removed 175 old Windows simulator binaries (1.16 GB). Rebuild
  those historical diagnostics from the corresponding source revisions.
- E1110 measured 83.8k accepted games/hour on each 4090 through the
  fifth publication. E1112 and E1114 cover full dispatch routing and
  per-seat recurrent replay. E1117 schedules the CUDA comparison at
  handoff. Keep the dense actor and ordinary staging until there is
  evidence for a switch. E1113 lost time without artificial waits.
- E1115 uses the E1111 offline probe to test a fixed reduction in
  Runner actor weight as prior voluntary choices accumulate. Run
  `age_plan.py --check` and `age_rehearsal.py` on the operator. Use
  `age_results.py ATTEMPT` after both terminal archives close. Judge
  by transfer wins at update 40 on two grids. Report Hard separately.
- E1116 and E1118 retired the E665 raw score arrays, the E117 smoke
  baseline and redundant transfer, two E115 copies, two Avg A averages
  and the final operator archives for E907, E1010 and E1047. Keep
  their results. Those three old pilot restores are no longer available.
- E1119 compares equal and AdamW-weighted Scratch averages on two
  development grids. Keep the original learners. From the operator,
  `rms_results.py` regenerates the mixture hashes from the parents
  and checks the scorecard even after the four copies are retired.
- E1120 measures the wall-time gap to 100k verified games/h per GPU.
  Use `actor_ceiling.py E1100_ATTEMPT` and add
  `--gpu .neural/dispatch-e1112/gpu.json` after E1117. Estimates
  depend on how much time overlaps. E1121 uses `simulator_cost.py`
  to time two isolated Rust variants. Keep the current binary.
- E1122's `median_transfer.py E983_ATTEMPT` tested a three-forecast
  median on Runner credit. Neither offline comparison supports a
  GPU trial. E1115 still tests weighting by past choices separately.
- E1123 replays trained choices against the current independent
  engine with `menu_scratch.py`. Use `--generate` for a fresh CPU
  capture, omit for validation and add `--frozen` to measure old
  menu compatibility. The diagnostic never supplies training rows.
- E1124 streams both compressed Heads B/C tapes for the optional
  `test_turn_memory.py --archive` regression. Keep the gzip copies
  and the frozen Scratch parent.
- E1125 follows delayed derez triggers through forfeiture in the
  current Rust menu. The frozen referee keeps its original behavior.
- E1126 prices a fourth CUDA graph on actual two-pass PPO shapes
  with `ppo_frontier.py E1100_ATTEMPT`. Keep three. E1128 tests
  fixed-address source tables on CPU with `test_ppo_slots.py`.
  CUDA parity, throughput and peak memory remain open.
- E1127 runs `direction_trial.py JOB DIRECTORY` and scores paired
  self-play with `direction_results.py DIRECTORY A_SHA B_SHA`.
  Persistent action preferences failed the cross-turn screen.
- E1129 retires both E900 terminal training archives (590 MB).
  Use `course_trend.py E1027_END_SHA --scores-only` for the
  four-course analysis. Use `repair_replay.py --fixtures
  .neural/repair-e1129 --exe EXE --sha256 PIN --bun BUN` for
  the three retained regressions. E900 can no longer be restored.
- E1130 checks the Sweep midpoint. At 6e-6 Runner gained 16/288
  wins against Hard but lost 5/864 across Medium, Guarded and Past.
  Keep the 240-update endpoint and hold confirmation closed.
- E1131 uses `reuse_trial.py` and `ppo_reuse.py` to compare fresh
  and reused captures across consecutive Sweep updates. The CPU
  rehearsal matched after every pass. E1117 must finish on both
  GPUs before the optional GPU replay. Keep training unchanged.
- E1132 ends a stale approach-server window when the Runner
  returns outside ice under the current rules.
- E1133 found a 2.35-point gap in Runner losses between balanced
  difficult and easy pairs. Prediction gains were inconsistent.
  E1134 locks the temporal test in [the study](study.md#e1134-lock-a-separate-temporal-check-on-the-observed-ranking-signal).
  Use the recorded digest only after both training archives close.
- E1135 extends the E1025 restore map to 45 more old translation
  sets, saving 927 MB. Keep both extra indexes with the archive.
- E1136 fixes the two current-ice observations after a redirect.
  Both histories of the first Sweep dispute now replay exactly.
  Live training keeps using the independent verifier and recovery.
- E1137, E1142 and E1144 cover run-end hosted ice, timing during
  nested swap reactions and turn-end clicks. The existing simulator
  stays pinned for both Sweep and Age.
- E1138 compares the same four Sweep midpoint policies at .6 and .3.
  Runner improved against Hard, but missed the transfer criterion.
  Keep .6. Use `cooling_results.py` for the primary comparison and
  `--interaction` for the exploratory E1145 rate split.
- E1139 waits out a potentially live GPU probe if SSH disconnects
  during the handoff. E1140 and E1141 group legal action queries
  during PPO. Use `band_cost.py --replay`, `band_gradients.py` and
  `band_epoch.py --sealed`. CPU agreement still needs CUDA timing.
- E1143 checks the next 103,200 distinct ordinary pairs and the two
  repeated supplemental positions with `test_sustain_registration.py
  --audit` on the operator.
- E1146 retired 453 MB of Tempo outputs, early reproducibility weights
  and redundant Past copies. Keep the results and the E1115 package.
- E1147 closed all 414,720 Sweep games at 89,016 accepted games
  per GPU-hour. The later matchup ranking test passed in both
  formats. The updated Linux actor passed all six full replays.
- E1148 prepares the next four-lane continuation. Its learning
  states come exclusively from the four Sweep endpoints. Age
  supplies the lease. Verify with `sustain_plan.py --check`.
  Use `circuit_panels.py --sustain` for its new development grids.
- E1149 measured exact action replay on both GPUs with warm
  inference time down 33% and 39%. Time the whole training loop
  before adopting the routing change. Graph reuse also matched
  the original PPO states in two updates per GPU.
- E1150 extends `retire_tapes.py` to verified Credit E991, Cache
  E1027 and Sweep E1100 campaigns. Keep local evidence and R2
  terminals. Remove only byte-matched closed worker tapes under
  the active successor claim. Keep all measured checkpoints.
- E1151 reports 313/576 Corp and 238/576 Runner against Hard
  across the four endpoints. Runner declined against the other
  three opponents combined. Keep confirmation sealed.
- E1152 removed another 2.81 GB of duplicate per-device runtimes
  from four closed studies. Keep shared packages and all four
  Sweep endpoints for Sustain. Across the six recent cleanup
  steps, verified removals totaled 6.08 GB on Vast and 2.45 GB
  locally. See the study for historical replay limits.
- E1153 adds a separate routed inference adapter for a future
  end-to-end test. The current cloud learner keeps its dense actor.
- E1154 matched hard and easy pairings at equal deck exposure.
  The frozen weights move 4.22% of the game mass in the next
  40 rounds. E1156 checks the direction on ordinary self-play.
- E1155 rechecks the Sweep change on fresh development openings.
  Use `redraw.py` with the E1148 opening digest in the study.
- E1157 found no consistent advantage from weighting difficult
  matchups over shuffled weights. Keep the training recipe unchanged.
- E1158 prepares six seeded primary rollouts per device to test
  routed inference at a future idle handoff after Sustain. The
  operator package passed both CPU import checks.
- E1159 completed the fresh-deal check. The original Runner decline
  against the three transfer rivals did not repeat. On the same four
  policies the change went from −3.07 to +0.52 points. The paired
  results on both sets remain inconclusive.
- E1161 rejected the E1115 Runner weighting on two matched grids.
  Ordinary training gained 27 wins over the weighted arm in 864
  Runner games across Medium, Guarded and Past. E1162 verified
  that difficulty estimates transfer to later games. Keep them
  for analysis. Neither rule enters E1148 training.
- E1163 reproduced Sweep E1151 from archived checkpoints and
  removed the 12 scoring copies. Use the E1163 restore steps
  before running E1151 or E1155 directly. E1164 verified the
  two Age terminals and retired 148 worker intermediates for
  Sustain. The four learners continue from Sweep.
- E1165 pairs the ordinary actor target with a one-choice delay
  for the Runner on the two lower-rate Sweep parents. Use
  `lag_plan.py --check --deals`, `lag_rehearsal.py` and
  `lag_results.py ATTEMPT`. The queued comparison waits for
  Sustain to close and keeps Hard separate from transfer.
- E1166 retires superseded Sweep and Age R2 generations. Use
  `closed_generations.preview` before `apply` and pin each
  device's last generation separately. Sweep A ended at 21,
  Sweep B at 20. Both Age archives ended at 6.
- E1167 uses `cooling_trial.py --sustain` and
  `cooling_results.py --sustain` to verify a new four-policy
  comparison. The lower-rate Runner gain did not replicate.
  Keep 0.6 for evaluation.
- E1168 found no reproducible confidence effect in 511,901
  Runner choices. `draw_slope.py` keeps the paired registration
  split separate from the confirmation games.
- E1169 checks a fused board and action projection copy on CPU
  in `routed_kv.py`. CUDA execution and timing remain open.
- E1170 and E1171 extend a private Scratch policy to the current
  2,653-design TypeScript pool. From the operator game directory
  with CUDA hidden, use `catalog_transfer.py MAIN_GAME --bun BUN`
  for three sample games or append `--pair PAIR.json` to supply
  a seed and both registrations. Use `--update-check` to rehearse
  two PPO passes in memory. See study.md for the input format
  and fingerprints. Keep the expanded indices out of Rust.
- E1172 retired the E770 staging directory. Regenerate the
  overlay from the E721 archive and E763 source fingerprint.
- E1173 checks 511,901 voluntary Runner decisions. Within-turn
  averaging worsened forecasts. Keep the ordinary estimates.
- E1174 registers a two-GPU comparison of routed and dense
  inference within four independent Scratch learners. Use
  `route_plan.py --check --deals` and `route_rehearsal.py`.
  Require `route_admission.py` to pass on both E1158 GPU results
  before scheduling. CPU recovery passed. See study.md for the
  design, timing limits and parent comparison.
- E1175 checks nine historical breaker cases across live, headless
  and restored play. Run `bun --no-env-file --no-install
  bench/neural/offline/combined_menu.ts MAIN_GAME`.
- E1176 compressed 4,262 old reports and E1177 retired the
  superseded mixed E114 input package. Retained model locations
  and inventory hashes are in study.md.
- E1178 limits the routed pilot to the largest two buckets and
  verifies the 26% actor cap. Use the revised E1174 package only
  after both E1158 checks pass under the existing lease.
- E1179 tests whether gains on Hard carry over to another learner
  on independent openings. Use `sustain_transfer.py --archived`
  or `--mid SHA256` with the E1148 midpoint receipt.
- E1180–82 map expanded registry differences, exercise 22 more
  breaker interfaces and verify closed-loop learning for the 12
  legal additions. See the [isolated Rust build](../rust/README.md#expanded-catalogue-probe)
  and run `catalog_replay.py` then `catalog_rollout.py` on CPU.
- E1183 retires 11 old staging mirrors. E1184 records Sustain's
  midpoint, paired results by rival and E1179's transfer test.
- E1185 reuses existing effects and public previews for 14 additional
  ice prints, plus five identities and one agenda. Use `--vanilla`
  with both catalogue harnesses. Synthetic cases remain replay-only.
- E1186–88 test whether a Corp trained against one frozen Scratch
  Runner exposes weaknesses in other Runners. Use `response_plan.py`
  and `response_package.py` on CPU. `response_controls.py` reuses
  the six locked parent cells. See study.md for the training and
  scoring contract. Full responses still require a scheduled GPU run.
- E1189 binds the four frozen-Runner response learners to the retained
  dual queue. Use `response_deploy.py --check` for the sealed inputs,
  `response_follow.py` for the selected handoff, and
  `response_field.py --archives` for the recovered E1187 screen.
- E1190 adds a legal Reboot matchup with all 15 earlier synthetic
  Reboot prints. Pass `--reboot` to the isolated catalogue harnesses.
  The [Rust guide](../rust/README.md#expanded-catalogue-probe)
  describes the pinned supplemental tables.
- E1191 packs 66 retired local schedule files into 16 verified streams
  and records the index and recovery procedure in the study.
- E1192 measured 89,528 verified games/h per GPU across 414,720
  Sustain games. Use `gate_activity.py ATTEMPT --capacity --frontier`
  to compare the verifier and self-play windows with the saved clocks.
- E1193 to E1195 cleared closed Sustain generations, stored nine
  older inputs as verified differences and retired eight local
  archives. The study gives exact restore instructions and hashes.
- E1196 closes both retired Sustain B0 replay failures in the local
  Rust build. E1197 retires 6.48 GB of closed worker inputs.
- E1198 completes the four Sustain curves and measures the old setup
  credit on ordinary games. Only four of 1,152 paired games changed
  action, with no winner flips. The full-turn study uses broader roots.
- E1199 compares a sampled move, greedy root, next decision, one
  full turn and two full turns on real Runner openings. The offline
  ranker sees synthetic worlds only. Read `turn_paired.py` for scoring.
- E1200 pairs E1189 specialists with an equal-budget mixed control.
  Keep the original E1187 readout for specialization. Use `mixed_grid.py`
  before interpreting the broader value of specialist training.
- E1201 continues all four E1148 optimizers without planning or
  reward changes. Use `grow_follow.py` and `circuit_panels.py --grow`
  for the guarded continuation and fresh paired measurement.
- E1202 repeats the horizon test on 864 fresh games. The two-turn
  estimate is +0.46 points [−1.50, +2.43]. Keep the scaling baseline.
  Use `turn_paired.py A B repeat --votes` for the agreement breakdown.
- E1203 closes the 69,120-game E1165 delayed-credit comparison.
  Runner transfer ends −0.23 points [−3.53, +3.07] after a positive
  midpoint. The ordinary training rule remains the baseline.
- E1204 crossed sampled worlds and policy draws at 817 ordinary Runner
  decisions. Four two-turn forecasts won 473/864 vs 477 unaided.
  E1205 queues the matched 50/50 sparring control after the unchanged
  Grow course on the supervised pair. See [the study](study.md#e1204-what-changes-the-two-turn-forecast).
- E1206 repeats real futures without changing the sampled move pair.
  E1207 measures Grow's starting parents vs Hard at 316/576 Corp and
  231/576 Runner. These are development baselines before any new
  training [on the Grow schedule](study.md#e1207-establish-the-unchanged-scaling-baseline-on-fresh-openings).
- E1208–1211 compared the same Runner choices over three new
  continuations each. Looking two turns ahead gained 112 wins and
  lost 113 against evaluating at the next choice. Use
  `turn_precision.py .neural --contrasts` to reproduce the comparison
  and `turn_scale_follow.py GROW_ATTEMPT` to track unaided choices
  over the unchanged self-play run. Exclude the interrupted E1174
  campaign from timing conclusions.
- E1212 tests adaptive planning through one Runner turn, with the
  first choice shared across planning arms and fresh seat evidence
  for each later decision. See `turn_replan_score.py .neural shared`.
- E1213 verified all 69,120 games after three Route restarts. No
  timing comparison survived. On the operator, `sparring_panels.py
  --follow` evaluates completed E1189 and E1205 learner archives
  against identical registrations and a reserved third Runner.
- E1214–1215 compared 864 ordinary Runner games over 144 paired
  registrations. Replanning won 473 against 472 with only the
  first plan. The random later-click control won 481. No convincing
  gain justified the added inference. `turn_robust.py .neural`
  verifies the four arms and estimates deck-family sensitivity.
- E1216–1218 recovered all 4,902 Runner continuations and measured
  credit reaching later turns. Comparing both moves reduced noise
  in the selected direction. Waiting until the next turn did not
  improve on ordinary paired credit. Run `turn_credit_study.py`,
  `turn_credit_direction.py` and `turn_credit_budget.py` on the
  E1216 data. The [study](study.md#e1216-does-the-next-runner-turn-improve-credit-for-this-click)
  records the decision to keep the longer self-play baseline.
- E1219 chooses a first click and one of two contingent continuations
  jointly over two turns. E1220 separates variation in sampled cards
  from variation in opposing play. Use `turn_script.py` to complete
  the crossing and `turn_script_score.py` to compare with choosing
  only the first click and with randomizing the later policy.
- E1219's joint choice gained 1.79 points over planning just the
  opening, mostly through the continuation. The family interval
  included zero. E1222 repeats the comparison on fresh development
  deals with `turn_replication.py`. E1221 verified all 69,120
  specialist games. The specialist screen failed, and the matched
  E1205 mixed controls remain scheduled after Grow.
- E1222 replicated the gain on fresh shuffles. Across both panels,
  joint planning won 997/1,728 vs 964 first-only. On Hard it won
  246/576. E1223 attributes most of the gain to selecting follow-ups.
  Run `turn_joint_pool.py .neural` for the paired, family and
  scoring-depth comparisons before changing the self-play baseline.
- E1224 fixes the sampled Runner opening, compares two to eight
  simulated paths and tests stopping the selected policy after its
  first different action. Use `turn_follow.py .neural GRID ROLE`
  for grids a and b and roles wide, cross, full and cut suffixed
  with 0 and 1. Use single-threaded CPU Torch with CUDA hidden.
- E1224 did not replicate the follow-up-only gain (−0.29 points
  across 864 fresh games). E1225 found that the cheapest rule
  depended on which scenario was sampled. Use `turn_follow_score.py`
  and `turn_scenarios.py` on the operator's .neural directory.
  Grow continues without planner supervision.
- E1226 compares earlier and later checkpoints of the same four
  Scratch Runners. Split the first move of each turn from all other
  decisions, then compare alternating whole rounds. See
  `turn_switch.py` and `turn_switch_score.py` for the paired study.
  Across 10,368 games the first contrast was −1.39 points and
  the second +0.90. Neither establishes a reliable improvement.
- E1227 and E1228 exercise the expanded vocabulary outside the frozen
  worker. `offline/catalog_coverage.ts MAIN_GAME --pairs` builds 102
  legal games with 2,637 prints. `catalog_batch.py MAIN_GAME` checks
  play, replay and a CPU training fork. All 102 games completed. Both
  passes covered 44,789 voluntary choices and all 2,024 newly legal
  print embeddings changed. `offline/catalog_faces.ts MAIN_GAME`
  checks the remaining 16 IDs on hidden and public input fixtures.
- E1229 records the unchanged Grow midpoint. Against Hard, Corp
  gained 2.60 points and Runner gained 2.43. Both intervals include
  zero. Both changes against the other opponents were under a point.
- E1230 found a +0.03 point effect between the original two
  proposals. E1231 uses the entire legal menu and crosses the
  opening change with one and two rounds of later-policy play.
  The estimated two-round interaction was +0.04 points across
  864 games, with a 95% interval of −0.75 to +0.83.
- E1232 learns a two-turn preference on archived Scratch play.
  Its first decision has the unmodified actor distribution. Later
  choices depend on the actual earlier sequence in that window.
  Use `plan_features.py`, `plan_fit.py` and `plan_sensitivity.py`
  to replay and fit the training data. `plan_field.py` evaluates
  real games. `plan_field_score.py` checks the paired results.
- The E1232 learned two-turn policy gave −0.81 points over the
  original on 1,728 matched games per arm. E1233 checks whether
  separate self-play samples agree on what to reinforce. Only
  the single-action update carried to the other pairs, driven by
  sharper policy preferences. See `plan_signal.py` for the test.
- E1234 closed Grow at 414,720 verified games and reclaimed 1.83 GB
  of authenticated worker duplicates before staging Mixed on the same
  lease. Preserve the shared delta base and both terminal receipts.
- E1235 follows the four Scratch learners through seven courses.
  Run `scaling_extension.py` on the CPU operator for the verified
  results, preserving both assessments of each shared checkpoint.
- E1236 fits separate action values from ordinary self-play. The
  two-turn head changed opening preferences without a clear gain.
  `opening_value.py .neural` reads the four original E1232 arrays.
- E1237 closes the E1209 observer comparison. The two original moves
  now cover 87.97% of probability. Changes in their relative odds
  do not explain the longer-run strength trend.
- E1238 fits value differences from paired self-play branches.
  All 3,440 games passed the rules audit. On the 576 check games
  the two-turn model gained 15 wins and lost 16 against the favorite.
- E1239 schedules the next four unchanged Scratch continuations
  after Mixed. Use `reach_plan.py`, `reach_follow.py` and the
  `--reach` development panel option. Compare through 240 updates.
- E1240 scored predictions learned from ordinary self-play on those
  same futures. Two turns changed 187 choices and broke even.
- E1241 tests within-round and longer Runner memory on two fresh
  development grids. Use `turn_recall.py` and `turn_recall_score.py`.
- E1242 closes the four mixed sparring fits at 69,120 audited
  games. Both E1239 workers started and backed up their first
  snapshots on the same lease. The mixed strength grid is separate.
- E1243–44 saved, restored and compared two successive CPU training
  updates across 102 legal matchups with the expanded
  2,653-print schema. See `expanded_course.py` and `expanded_duel.py`.
  One capped deal required a declared resample. The 24-game
  per-seat check against the parent is a recovery test.
- E1245–50 checked value targets, Grow on fresh deals and matched
  specialist sparring. Keep ordinary PPO and the uninterrupted
  Scratch continuation. `turn_stakes.py` and `turn_stakes_score.py`
  compare earlier first clicks to later decisions near the public
  score goal. `stakes_growth.py` tests learning on those same
  visible histories once both studies finish.
- E1251 and E1253–54 tested an opt-in exploration floor after repeated
  observations. It recovered the capped expanded game on its original
  draws, did not trigger on 1,720 ordinary games and triggered in two
  of 102 additional expanded games. The full referee accepted them.
- E1252 found no benefit from an extra two-click probability product
  on held registrations. E1255 measured the recurrent paths cut by
  16-step training. E1256 found mixed effects from deeper search near
  the points goal. Comparing two actual moves on the same final draw
  greatly overstated how often ranking them saved a game.
- E1257 closed E1241 with 4,608 Runner games. Carrying GRU state
  instead of clearing it on every observation gained 17.71 points
  against Hard. The gain beyond the current round remains uncertain.
  An isolated 64-step training comparison had no clear advantage.
  E1258 separates memory across main choices from memory inside one
  action, preserving the original policy and controls.
- E1259 compares two ways to train Runner memory over 69,120 games.
  Both start each pair from the same Grow optimizer and carry up to
  64 Runner positions. Compare cuts at public round changes with
  fixed 16-row cuts. The primary test is unaided Runner transfer at
  update 40. See `stitch_plan.py`, `stitch_rehearsal.py`,
  `stitch_follow.py` and `stitch_results.py`. Keep Short as the
  matched control and Reach as the separate scaling baseline.
- E1260 verified the four Reach midpoints. Runner gained 3.47 points
  against Hard, concentrated in one grid, and was flat against the
  three transfer opponents. Corp declined slightly. All intervals
  crossed zero. Use `pooled_growth.py --reach --through 120 --midpoint
  SHA256` to repeat the matched comparison with shared controls.
- E1261 closed the E1258 memory comparison. Keeping recurrent state
  across Runner main actions gained 30 wins over 1,152 paired starts,
  23 against Medium. The paired interval crossed zero. On Hard the
  two conditions tied among all 287 pairs with two terminal results.
  Much of the memory benefit survived resets at every main menu.
- E1262 uses the existing E1238 alternative moves to ask whether
  the opening representation can predict changes to actions later
  this round and in the next. Keep the terminal playing comparison
  separate from the forecasting result.
- E1262 found a small same-round prediction gain. The next-round
  selector gained and lost 17 wins each. E1264 repeats the same
  positions with independent later moves. E1266 checks move order
  against shuffles of the same actions with `plan_repeat_report.py`.
- E1263 retired 1.84 GB of superseded Lag and Grow R2 generations
  and verified the four terminal recovery points.
- E1265 uses `scaling_halves.py` to compare the first and last
  414,720 games per learner after the final Reach panels arrive.
- E1267 compares learning from more openings with repeating the
  same openings under the same aggregate simulation budget.
- E1268 reserves 240 more rounds for the unchanged baseline.
  `test_ascent_registration.py --audit` checks all prior pairings
  and all four workloads. It never launches a worker.
- E1269 verified 6,880 new games. Changing the first click affected
  both rounds. The frozen features improved forecasts of the moves
  and their order only during the current round. The next-round
  selector gained five wins in 1,152 outcomes. Neither repeated
  sampling nor tripling the samples per fit beat keeping the
  original favorite reliably. Continue the paired learning trial.
- E1270 retains the ordinary four-policy scaling baseline. The next
  course uses E1268 lists. Only Reach supplies its initial states.
  Stitch supplies the intervening lease handoff. See `ascent_plan.py`,
  `ascent_rehearsal.py`, `ascent_follow.py` and `ascent_results.py`.
- E1271 closed all 414,720 Reach games with zero disputes at about
  85,200 verified games per GPU-hour through backup. Stitch started
  the paired Runner trial. Ascent is queued independently from the
  four Reach endpoints. Strength is measured separately.
- E1272 adds a training-only order target. After matching opening
  kinds and later counts, the chosen move added .52% of baseline
  error reduction beyond the menu on held training registrations.
  The detached probe preserved PPO exactly in the CPU check.
- E1273 compares two 414,720-game spans per learner in
  `scaling_halves.py`. Across eight runs the Runner trend against
  Hard gained 7.17 points, but the last run tied its start. The
  endpoint was 56.77% Corp and 42.53% Runner on development deals.
  Keep the ordinary baseline and test planning separately.
- E1274 found a small −.46 point difference between later and
  earlier first-click gains at fixed continuations after Reach.
  E1275 reserves 17,200 fresh physical pairings after Ascent
  for a matched planning experiment. See `sequence_registration.py`
  and `test_sequence_registration.py --audit`.
- E1276 tests whether learning the order of later Runner clicks
  improves wins. `sequence_plan.py` pairs a detached probe with
  shared training on two Reach parents. Both CPU restarts matched.
  Only a failed E1259 replication screen admits this comparison.
  Removing obsolete deal schedules recovered 3.58 GB on the worker.
- E1277 finished the E1259 comparison. Stopping gradients at round
  boundaries gave Runner +.46 points [−3.11, +4.03] in transfer
  and −5.56 [−11.93, +.82] vs Hard. Keep the unchanged learner.
  Round boundaries produced more gradient segments overall, so a
  continuous multi-turn learning comparison remains open.
- E1278 isolates continuous 64-step Runner gradients from 16-step
  cuts. Both CPU restarts passed. An actual trial requires a verified
  negative E1276 screen. Keep the unchanged scaling run independent.
- E1279 traced 27,348 opening advantages on four fresh self-play
  histories. Later rounds contributed 3.27% by signed projection.
  Only 7% of measured two-round spans fit in 16 rows and 56% in 64.
  E1280's redistribution of credit away from nonmain forecasts
  worsened paired prediction on earlier games. Keep ordinary credit.
- E1281 reclaimed 2.16 GB on the retained worker after verifying
  independent copies of 52 measured checkpoints and authenticating
  32 reproducible schedules. Keep the original recovery archives.
- E1282 tests planning the first voluntary main choice of every Runner
  turn with at least two clicks left. Compare the next choice, next
  Runner turn and two turns ahead with the original draw, greedy play
  and a coin on the same two moves. Verify the common live histories
  and compare forecasts on a second simulated future.
- E1283 reanalyzed 2,592 earlier games with three paired futures each.
  A one-turn search gained .76 points over the original draw but
  only .10 [−.36, +.56] over switching as often on similar decisions.
  Keep the unaided player and the unchanged scaling comparison.
- E1284 caught small differences between duplicate forecasts in the
  E1282 pilot. Replaying only the 28 affected groups with identical
  inputs evaluated once restored exact agreement. No winner changed.
  Turn won 53/96 and Next 54/96. Keep the fixed 864 games per arm.
- E1285 completed E1282 on 864 games per method. Turn won 505,
  next-choice search 491 and the unaided policy 502. Two turns
  gained 13 wins against Hard and lost 44 against Medium and
  Guarded combined. Keep the unchanged learning baseline. The
  full numerical review changed no winners.
- E1286 verified the unchanged Ascent midpoint at 57.81% Corp
  and 44.97% Runner vs Hard. The matched Runner gain was +3.47
  points [−1.40, +8.35]. Keep all four learners through the endpoint.
- E1287 played both openings with and without a later replan.
  Replanning gained 16 wins over 1,728 paired games, 14 against
  Medium. The relative advantage of the alternative changed by
  −.93 points [−3.13, +1.39]. Keep testing learning and scaling.
- E1288 added `unroll_wait.py`. It creates no attempt before a
  verified negative Sequence result. A positive screen preserves
  the next training slot for replication.
- E1289 tested adding a peer's overlooked move to the Runner's
  two usual proposals. Playing that move gained 16 wins in 864
  games. Letting the peer continue left a gain of four and a
  loss of seven against Hard. Keep the ordinary learning recipe.
- E1290 verified 103,200 new ordinary matchups for Summit. Its
  two verifier modes matched 112 complete reference games. This
  schedule needs the final Ascent evidence before training.
- E1291 compared expanded games by legal action key across two
  engine versions. E1292 let the restored network play all 102
  matchups again on `62306a7b1`. One extra option moved Pass from
  slot 1 to 2. The policy still passed. All 102 winners matched.
- E1293 verified 414,720 Ascent games at 85,146 per GPU-hour.
  Summit preserves the four optimizer histories. Its watcher waits
  for negative Sequence and Unroll results and yields to replication
  if either passes.
- E1294 follows the same learners through 933,120 extra games each.
  All four improved on the fitted trend against the three other
  opponents in both seats. The Ascent endpoint against Hard is
  58.0% as Corp and 42.4% as Runner. The 70% target remains open.
- E1295 found repeatable differences in visible resources after
  one and two more turns. Adjusting for the first observed change
  left little evidence that frozen features could predict them.
  E1296's two-turn diagnostic tied the favorite at 539/1,152 wins.
  These offline observations cannot guide live choices.
- E1297 retired 3.00 GB of superseded R2 backups, keeping all six
  terminal recovery points. Removing 18 duplicate scoring weights
  freed 563 MB locally. Both score sets reproduced from archives.
- E1298 checked every legal move distribution at 1,675 Runner
  openings. Four extra courses moved 27.55% of probability across
  the schedule. The isolated opening gain was uncertain. E1299
  found that better forecasts of the game could still rank the
  two moves poorly.
- E1300–E1302 trained a four-option Runner on a frozen Scratch
  parent and tested retaining its plan into the next round.
  All 208 CPU games passed independent verification. After three
  updates the learned manager barely changed the marginal opening
  probabilities. The pilot cannot establish a strength gain.
- E1303 finished 69,120 independently verified games. Learning
  the order of later clicks beat the detached control by 39 Runner
  wins across 864 non-Hard games. It trailed the parent by one win
  and scored 122/288 against Hard. Keep ordinary PPO as the default.
- E1304 repeats the comparison from the same Reach parents on fresh
  training seeds, deals and development shuffles. Evaluate the two
  new grids on their own with `cadence_results.py CADENCE_ATTEMPT`
  before comparing to E1303. Confirmation remains sealed.
- E1305–08 trained a two-turn manager, a reset control and an
  ordinary shared readout. The two-turn model won 190/430, drawing
  again from the same manager won 191, and the ordinary readout
  won 200. These were CPU experiments against one frozen Corp.
  E1306 separately schedules the reserved 64 vs 16 comparison after
  the Cadence replication, with no change in its training inputs.
- E1309 and E1311 average the manager update over all four possible
  codes after verification. Grouping the terms eliminated the
  cold-start drift. It reached 209/430, an uncertain +2.09 points
  over the ordinary readout. Keep the full self-play baseline.
- E1310 trained and restored the expanded policy on 45 ordinary
  constructed matchups with the newer TS rules. For an independent
  restore and full Match replay see `catalog_ordinary.py --help`.
- E1312 replicated the click-order study on fresh seeds and deals. Runner transfer changed from +4.51 to −1.74 points. Keep ordinary self-play. Use `order_replication.py` for paired and family sensitivity checks.
- E1313 reconstructed the likelihoods of 1,290 frozen games under three two-turn plan policies. The gain from preserving one code remains uncertain. See `option_density.py` for the paired and joint-block checks.
- E1314 keeps the unchanged Ascent continuation behind the fresh Cadence and Unroll decisions. `after_unroll.py` recognizes only the assigned successor. A positive Unroll screen reserves the next slot for replication.
- E1315 restored the worker disk reserve with verified private copies and unscored intermediates. `unroll_reclaim.py` is confined to the inspected, unstarted claim. See the study for the preflight receipts and archived-tape fallback.
- E1316 separates training, evaluation and handoff time on both click-order studies. The fresh run averaged 62% and 58% GPU activity while training and about 15% in evaluation. Use `curve_activity.py` with the verified report.
- E1317 and E1319 cross two frozen Runner fits with two development shuffles. Grouped won 747/1,152 against Medium and Guarded, Plain 746. All 864 repeated parent traces matched. Use `option_transfer_results.py` for paired and crossed-family intervals.
- E1318 checks trigger ordering on the expanded TS catalogue. One of 102 games required a new decision at zero credits. Use `catalog_revision.py` for the old tape and fresh play and `trigger_ready.py` for optional bypass triggers.
- E1320 used 864 fresh pairs to isolate the link between turns while preserving plans within each turn. Keeping the code changed the second-turn action law by under 0.5% TV on average. Keep ordinary self-play and test longer recurrent learning separately.
- E1321 removed 1.34 GB of superseded click-order backups on R2. `closed_generations.py` verified and preserved both devices' final generation for each experiment.
- E1322 let an adjacent turn share a Runner gradient segment 56% of the time, up from 7%. Runner transfer fell 0.81 points across both grids. Keep the 16-row baseline and use `unroll_families.py` to check family sensitivity.
- E1323–E1324 coupled later policy choices by visible context and move features. The first draw reduced winner disagreements by 2.67 points across 1,720 pairs. None of the three action heads beat the original favorite. Use `fork_race_results.py` for matched estimates.
- E1325 adds five turn-start income assets to the separate Rust catalogue probe (671 prints). Use `income_replay.py EXE` for 14 ordered trigger fixtures, 14 neural games and a modified-registry rejection test. Active training remains on the frozen 613-print simulator.
- E1326 replicated the terminal noise reduction with a second independent policy draw. At four paired futures, looking ahead two rounds changed wins by −.21 points [−.76, +.33] versus one. Use `fork_depth.py` to separate the observed choices from projections at larger budgets.
- E1327 used cross-fitted estimates of later choices to adjust earlier Runner labels. Two-round label noise did not improve and terminal mean square rose 5.03%. Keep this control out of PPO. Reproduce with `draw_adjustment.py`.
- E1328 verifies noncommuting turn-start effects on four more prints in the optional Rust probe (675 total). Run `income_replay.py EXE --conditional` to check an expiring asset, unrezzed protecting ice and fresh neural games.
- E1329–31 compare outcome distributions, visible menu links and
  joint resource prediction for Runner openings. Shared training
  improved the detached resource probe but still missed the zero
  baseline at the second opening. No reliable gain in paired wins.
  Keep the unchanged scaling comparison. See the E1329–31 reproduction
  commands in [the study](study.md#reproducing-e132931).
- E1332 trained on the differences between two realized futures.
  Across five seeds this improved resource forecasts over fitting
  the two arms separately. Every fit still lost ground to the
  policy favorite on these deals. See `paired_resources.py`.
- E1333 tests whether following a chosen plan into the second
  Runner turn helps across full games. Use `plan_execution.py` to
  play six paired policies and `plan_execution_read.py` to verify
  the whole development schedule. This is separate from Summit.
- E1334 adds two opt-in Reboot assets. Use `income_replay.py EXE --draw` to verify that a draw can change the next pending effect before the mandatory draw. The native probe accepts 677 prints.
- E1335–36 found little benefit from a linear action correction for long credit. On archived two-round decisions a proportional challenger projected to about half the squared gradient magnitude at equal continuation count. Direct sampling and strength remain separate tests.
- E1337 fixes a direct test on four post-Reach parents. Count the extra network rows for following the second plan through the next two rounds.
- E1337–40 directly measured a .595 two-round squared gradient ratio across four learners, rehearsed a paired PPO backward pass, and verified early stopping observations against TypeScript. Use `fork_rehearsal.py` and `fork_stop.py` on the CPU operator. No change to the scaling recipe.
- E1341–44 end extra branches at a verified two-round cutoff and test
  actor credit through two complete CPU passes and grouped gradients.
  Traverse reserves fresh deals for the unchanged learning comparison.
- E1345 Summit midpoint scored 55.7% Corp and 45.7% Runner vs Hard.
  All paired learning-change intervals include zero on these 288 openings.
- E1346 prepares the unchanged four-optimizer Traverse comparison and
  verified disk reclamation. Both require the full Summit handoff.
- E1347–49 measure the full gradient effect of a single fork and check
  compact history capture. Dense two-round targets change direction on
  32% of openings in 1,720 ordinary training games.
- E1350 checks two-round targets on all seven packed minibatches. Test
  the quarter blend once per Runner turn against unchanged self-play.
- E1351 pairs two independent teacher-free parents with equal-cost
  controls. Test 25% two-round credit at Runner openings with
  `outlook_plan.py`, `outlook_follow.py` and `outlook_results.py`.
- E1352 uses `summit_case.py` to verify the server protecting encountered
  ice in a forced encounter and both continuations of the disputed game.
- E1353 verifies both final Unroll recoveries and removes 671 MB of
  superseded R2 backups. The Summit recovery chain remains protected.
- E1354 uses `scaling_tenth.py` to compare fitted gains over each
  518,400-game half of the unchanged self-play run.
- E1355 verifies 414,720 Summit games at 84,882 per GPU-hour, including
  independent audits, and locks the two base optimizers for Outlook.
- E1356 finished 5,184 Runner games. Following the plan for another
  turn gained 0.87 points on Medium and Guarded [−3.65, +5.21].
  Two-turn search used 7.1 times the ordinary model rows.
- E1357 checks proposals on the other sampled world. The apparent
  two-turn advantage of +0.89 simulated points fell to −0.17 there.
- E1358 checks ten courses per learner. The fitted gains against
  Medium, Guarded and Past were +4.72 points as Corp and +6.33 as
  Runner. Endpoint wins vs Hard were 54.86% and 46.01%.
- E1359 verifies 3.13 GB reclaimed on the worker. Use
  `after_outlook.py` for the unchanged continuation after a verified
  negative planning result. Positive results go to replication.
- E1360 found five extra Runner wins in 864 outcomes after two-round
  feedback. Only Past improved. The grids disagreed, so continue
  unchanged self-play from all four Summit parents.
- E1361 collects paired openings during packed self-play. Verify
  repaired games with fresh histories even if the choices match.
  Both first Traverse backups passed independent checks.
- E1362 checks one full paired GPU update. Relative to the same
  two-round target with a single action, the second continuation
  changed the update by 14.58% of the ordinary step norm.
- E1363 cuts replay time from 22.22 to 5.42 seconds for the
  same 424 alternative lines. The Traverse reshuffle moved Runner
  by 4.86 points against Hard with the same four checkpoints.
- E1364 recovers individual alternative continuations in TypeScript,
  with independent replay of each replacement. Full-batch recovery
  reproduced the original training target bytes in a CPU fixture.
- E1365 reproduces both GPU updates from independent collections.
  The single-action control needs no alternative simulation. The
  matched two-round experiment can reuse the unchanged Traverse run.
- E1366 ran the two-round learner in both treatment orders from four original optimizers and reproduced all four interrupted runs.
- E1367 queued the matched two-round comparison behind unchanged self-play, with identical registration streams and separate recovery identities.
- E1368 verified all 1,728 original opening games and bound the comparison to their accepted action traces and outcomes.
- E1369 checks both planning waves against the original development panels and runs only new candidates, with the CPU evaluator waiting for the midpoint.
- E1370 measured the four starting policies on the new deals and fixed the paired comparison by learner, seat, family, games and GPU time.
- E1371 found that action distance preserved 77% of the readout noise reduction at 52% of the extra simulated rows. Playing strength remains open.
- E1372 replayed only eligible pre-click inputs, reproduced all 843 archived selections in FP32 and verified selective two-round PPO with repairs on CPU.
- E1373 found no reliable transfer gain for a single two-round action projection update on other registrations. The full-network test remains scheduled.
- E1374 estimates that a three-point Runner gain has a 64% chance of clearing the paired interval against the other three rivals. Repeat endpoints on fresh development deals.
- E1375 schedules a second development shuffle for all four parents and twelve endpoints, with isolated controls and no change to the training jobs.
- E1376 joins both shuffles within each physical list pair, keeping fresh-deal changes and the original strength test separate.
- E1377 ordinary midpoints won 42.2% as Runner and 57.8% as Corp against Hard, with no clear gain on this interval. Both fresh development grids have started.
- E1378 collects simultaneous Runner pass triggers in rig order. `traverse_case.py` matched all 2,832 steps of the accepted replacement and the diagnostic continuation. The live comparison keeps its original binaries.
- E1379 scores two-round forecast reversals on separate continuations. Across 1,720 scheduled openings the later favorite gained −.04 points [−.35, +.26]. Scaling did not establish a gain on those choices with the earlier policy following through.
- E1380 reproduced the starting strength on fresh shuffles. Across both sets the same four parents won 57.55% as Corp and 40.97% as Runner against Hard. Keep the same-seat control on each shuffle.
- E1381 handles excess remotes after identity restoration and borrowed HQ trash subroutines. Add `--retries` to the E1378 check to verify both early stops, alternate branches and the accepted games.
- E1382 compares Scratch checkpoints 1,036,800 games apart. `turn_blocks.py` varies control of the opening and follow-through in two-round blocks. The separate same-weight pilot matched every trajectory.
- E1383 adds `turn_blocks_score.py --progress` to reconstruct every decision assignment. The full score requires all 17,280 games and eight matching publications.
- E1384 checks the Linux release on all ten Traverse failure and repair paths before wider replay.
- E1385 checks the replacement actor on all accepted Traverse actions, with per-update proofs for resuming.
- E1386 preserves the last published planning policies within ordinary training time on each GPU, before observing wins.
- E1387 compares unassisted play on independent openings using the verified time-limited checkpoints from E1386.
- E1388 reclaims 1.86 GB in R2 after confirming both real handoffs and the four final recovery archives.
- E1389 finishes 414,720 ordinary games at 85.3k and 87.0k games/h and restores the original planning reserve on the same worker.
- E1390 restores the outer encounter after swapping out a forced inner target and checks both jack-out answers.
- E1391 verified 20 independent archives and retired 3.91 GB of
  redundant worker files during the first planning wave.
- E1392 checked all four recoveries and their diagnostic branches
  with the Linux repair and began a fresh full-course replay.
- E1393–94 split the Runner's million-game gain across first main
  choices, later main choices and responses in eight paired arms.
- E1395 ordinary Scratch reached 329/576 Corp and 241/576 Runner
  against Hard. The first planning wave matched all four starts.
- E1396 retired eight old deployment packages on the worker while
  preserving every usable staging base and recovery point.
- E1397 retired Traverse generations 19 and 20 in R2. Both final
  archives and the active planning jobs with the same names survived.
- E1398 counts losses rescued and wins given away by each of three
  fixed policy substitutions on the existing E1393 games.
- E1399 measured +8.51 Runner points over a million games on Medium
  and Guarded. Switching policies within or across turns had no clear cost.
- E1400 checked 49,248 planning games. The only replacement and
  both continuations from the old stop matched the E1390 actor.
- E1401 halves local time for the extra two-round lines on one
  frozen batch by overlapping independent replay. All transcripts
  and training targets matched. Both live recipes stay fixed.
- E1402 compared two and four rounds of credit on 576 held games.
  E1403 tested coordination across 1,728 scheduled positions.
  Neither showed a clear payoff from looking further ahead this way.
- E1404 recovered all 61 paired updates on the same machine.
  The replacement matched 160,080 earlier choices. Preserve
  strength comparisons and exclude the interrupted device clock.
- E1405 traced the memory failure to one 251-option menu.
  Isolating wide menus reduced local peak memory but changed
  BF16 probabilities, so it remains an offline experiment.
- E1406 restarts the paired learner at the second memory
  failure with more rollout headroom inside the same combined
  allocation. Keep every legal move and the dense computation.
- E1407 replicated ordinary scaling on fresh shuffles. Across
  both draws Scratch won 58.42% as Corp and 43.84% as Runner
  against Hard. Every gain interval included zero.
- E1408 matched all clean targets and the saved PPO state after
  exercising overlapped replay and three kinds of recovery.
- E1409 tested four short versus two longer continuations.
  The estimated change was −.32 points [−.95, +.33].
- E1410 identified recurring 251-choice menus. E1412 preserved
  exact outputs by releasing idle graphs on two wide frames.
- E1411 handles missing GPU clocks by matching each contrast on
  eligible devices. Its separate ordinary baseline reached
  56.77% Corp and 45.66% Runner against Hard.
- E1413 matched the Linux candidate to all 414,720 accepted
  ordinary games. The separate planning replay is in progress.
- E1414 traced the paired wave’s first audit dispute to the E1378
  pass-order issue. The existing Linux repair passed both the
  actual replacement and a separate replay with the original intent.
- E1415 trained the expanded 2,653-print Scratch policy on 45
  fresh games with 43 alternate two-round targets. Restore and
  replay with `catalog_plan.py`. Keep the cloud comparisons separate.
- E1416–17 found no reliable gain from a learned preference for
  action order, including twelve features from the action readout.
- E1418 restored and exercised the expanded policy on both seats
  in 72 Standard, historical and Reboot development games.
- E1419 found +7.99 points of Runner growth on Medium and Guarded.
  Multiple parts of the turn contributed. E1420 tests whether
  stronger preferences along that learned direction help.
- E1421 matched 170,640 additional ordinary games under planning
  to the repaired Linux actor. Both development waves remain open.
- E1422 and E1426 expanded the isolated native catalogue to 697
  prints and checked both full paths of a twelve-game paired update.
  Use `capacity_replay.py EXE` and `capacity_lines.py EXE` in the
  [expanded catalogue environment](../rust/README.md#expanded-catalogue-probe).
- E1423–25 learned four two-turn Runner goals from visible changes.
  Whole turns steered more than opening clicks. A contextual goal
  selector showed no clear win gain. See `goal_delta.py`,
  `goal_window.py` and `goal_manager.py` for the CPU diagnostics.
- E1427–31 carried paired training credit into the preceding
  Runner turn. The recurrent update passed both PPO passes.
  Gains over ordinary three-round targets did not hold across
  registration splits. See `setup_trial.py`, `setup_window.py`
  and `setup_free.py`. The live opening comparison is unchanged.
- E1432–34 found no gain from amplifying preferences learned
  over ten courses. In two matched panels scaling gained 8.25
  Runner points on Medium and Guarded and 3.82 on Hard, with
  uncertainty across deck families on Hard. Use `summit_repeat.py`
  for matched learning and `fork_overhead.py 0 240` for the cost
  of the extra line in the first wave.
- E1435–41 test a balanced future two-GPU schedule and Runner
  forecasts over whole turns. `balanced_fork.py` checks the schedule
  offline. Run `successor_credit.py --windows`, `successor_gap.py`,
  `successor_clicks.py` and `successor_plan.py` with and without
  `--at-price` on the Sustain archives. Neither the later forecast
  nor optimizing the next policy showed a reliable gain. Keep
  ordinary scaling and the live paired training comparison separate.
- E1442 queues Advance on the same lease after both planning waves.
  It resumes all four ordinary Traverse histories with the repaired
  E1390 simulator and fresh rounds 4272–4511. Use `advance_plan.py
  --check` for inputs, `advance_results.py` for accepted games and
  `circuit_panels.py --advance` for separate development games.
- E1443–E1446 check whether weaknesses persist across shuffles and
  different lists within a deck family. Use `variant_repeat.py` with
  the Advance start pin in E1446 and `--strength-only` for the pooled
  comparison. All three columns use identical weights. They give
  1,008/1,728 Corp and 761/1,728 Runner wins against Hard.
- E1447 uses `fork_actor_finish.py --follow` under operator Ubuntu
  to extend existing Rust replay receipts at both planning endpoints.
  The additional replay covers accepted ordinary games. Count extra
  planning continuations separately.
- E1448–E1449 test direct access to both registered lists throughout
  matched games. Run `list_play_report.py --progress` for coverage.
  Score only after both lanes finish. These are input interventions
  on a frozen player. Keep the normal open-list development results
  and the independent planning comparison separate.
- E1450 checks a forced encounter after swapping the outer Konjin.
  Use the same visible ice on the board and the prompt. Replay both
  answers to Karunā and the complete accepted game independently.
- E1451 verifies all 414,720 games of the first two-round wave.
  Use the full device clock where available. Wait for the reversed
  assignment before comparing unaided strength by learner.
- E1452–E1453 tested adaptive depth and screening four contingent Runner
  plans over two turns. Neither improved consistently on simple fixed
  search at similar simulated work. See `adaptive_depth.py` and `plan_screen.py`.
- E1454 restored 18 paired updates, matched the 48,000 recorded
  choices before interruption and verified the next R2 backup.
  `fork_frontier.py --wave-one` checks the restart. The Linux
  replay matched all 414,720 accepted games of wave zero.
- E1455 releases verified worker copies of the closed first wave's
  round files and workloads. Keep the inputs, all scored weights,
  both local archives and their R2 recovery records.
- E1456–E1457 checked both paired learners on each device across
  updates and restarts. `fork_saved.py` verified 420 alternatives
  from matching positions and rejected four different openings.
  The saved-position path is offline only.
- E1458–E1460 evaluated forecasts of later Runner choices on five
  continuations per opening. Within-turn forecasts carried useful
  information, but none of the new labels reliably improved wins.
  See `turn_policy_fit.py`, `turn_policy_scale.py` and
  `turn_policy_joint.py` for the matched CPU studies.
- E1461–E1462 use `catalog_hard.py drift` to check all 102
  expanded tapes on d0f8d3714 and `play` to pair the E1415
  policy with that release's Hard in both seats. All tapes
  matched. The learner won 6/24 per seat on a separate small
  development field. Keep the frozen league unchanged.
- E1463 compares four matched learners across three more courses
  on the 613-print catalogue using `catalog_scaling.py` and
  `catalog_scaling_score.py`. All 480 games verified. Growth on
  Historical and Reboot combined was uncertain. Compare direct
  training on the extra prints while retaining ordinary scaling.
- E1464 carries the source of a copied inward ice install through
  replacement. Use `offline/borrowed_inward.ts` with E1461's
  staged game for the TypeScript cases. Training binaries stay pinned.
- E1465 starts a separate CPU course from Traverse A0 on
  all 2,637 deck-legal prints. See `catalog_breadth.py --check`
  for the eight rotations. It keeps the E1463 development decks
  out of training and preserves the two cloud planning assignments.
- E1466 reserves ordinary rounds 4512 and 4513 for a matched
  816-game control on the original card pool. Use
  `catalog_classic.py --check`. Start new ordinary registrations
  at 4514 or later. The first shared lessons replayed identically.
- E1467 compares both eight-round adaptations with their frozen
  parent on four fresh development shuffles against Hard, Medium
  and Guarded. Start `catalog_rivals.py --parent` and one
  `catalog_rivals_score.py --follow`. Use the latter with `--read`
  to verify a finished comparison without playing again.
- E1468 retired 1.06 GB of duplicate deployment files in the
  completed first planning wave with `fork_retire.py --inputs`.
  Its shared archive and measured policies remain available.
- E1469 verified 1,056 games before adaptation. Against Medium and
  Guarded on Historical and Reboot lists, the original Traverse A0
  Runner won 39/128 and same-seat Hard won 91/128. Read the
  [matched baseline](study.md#e1469-where-does-the-original-player-struggle-on-the-expanded-field)
  separately from the long-run league scores.
- E1470 replayed 408 games on timing 11 and 12. All recorded
  moves and winners survived, with 28 offered key changes and
  one game with changed policy observations. Keep the original
  referee frozen within each training comparison.
- E1471 recovered the interrupted expanded training batch from
  the last sealed optimizer. One deal needed a new policy stream
  on the original shuffle. All 102 games passed independent replay.
- E1472 completed the [23,040-game decklist test](study.md#e1472-which-registered-lists-help-the-frozen-player-win).
  Runner gained an estimated 6.57 points from its own list on the
  non-Hard field, positive for all four learners. Masking at
  inference also changes the distribution of inputs.
- E1473 isolated a long rearrangement loop on one training
  deal. A coarser visit counter let the frozen policy finish.
  The counter is diagnostic only.
- E1474 tests direct access to Runner's own card titles during
  the first turn, the second turn and both. The mulligan and
  rival registration stay intact. The two-turn training comparison
  remains independent of this frozen-policy experiment.
- E1475–E1476 recovered later main choices from both simulated
  lines of the same opening. The [gradient test](study.md#e1476-how-much-does-pairing-change-the-follow-up-gradient)
  separates a lower second moment from evidence of stronger play.
- E1477 compares the existing opening term with two actor updates
  covering follow-up decisions. These disposable PPO passes
  check learning mechanics. The live jobs retain the opening rule.
- E1478 extends the gradient check to four later Traverse policies
  on 96 matched training registrations with fresh shuffles.
  No development win or held-out result enters the estimator.
- E1479 compares the three training methods at 51,840 games per
  learner. A second line added 13 Runner wins on the transfer
  field and lost seven against Hard versus one line. The intervals
  include zero. Keep ordinary scaling and both endpoint shuffles.
- E1480 checks 384 ordinary games across four policies. Ranking
  openings by probability balance retains 75.3% of the reduction in
  the follow-up gradient's second moment using 184/371 extra lines.
  Equal-count uniform selection retains 49.6%. No strength claim.
- E1481 measured five matched two-pass GPU updates. Balancing
  opening probabilities cut the independently checked extra phase
  from 5.90 s to 3.29 s. Changing batch shape also changed play.
- E1482 estimates two-turn transfer from equal-count allocations
  on separate historical registrations. Neither selection rule
  establishes an advantage. Keep the unaided strength panels.
- E1483 holds full-batch forecasts fixed. Both priority rules
  still tracked the full update better than one random draw.
  Batch layout itself materially changed the update.
- E1484 freezes Traverse A0 and changes only the representation of
  unfamiliar prints. Use `catalog_inputs.py` and `catalog_inputs_score.py`
  for the matched words, stats and random-ID tests on the E1467 deals.
- E1485 adds a paired Direct Access test to `capacity_replay.py`.
  The optional native probe checks live identity text for memory,
  including temporarily exceeding the limit during a run.
- E1486 separates E1484's new game count from the controls already
  loaded on the first pass. Resume authenticated panels without replay.
- E1487 isolates the additional Runner turn using E1479's real
  single and ordinary midpoint policies. See `fork_horizon.py`
  and `fork_horizon_score.py` for the matched terminal comparison.
- E1488 replays the first planning wave's recorded training gates
  in `fork_schedule.py`. Mixing both costs on each GPU did not
  improve the projected time to complete the experiment.
- E1489 uses `fork_horizon_check.py` to run or resume either
  E1487 grid. Check both residual probability supports after
  normalization, including a menu with two rounded unit maxima.
- E1490 measures which registered cards actually reached play
  decisions. Run `catalog_exposure.py --run`, then `--read`
  to verify the full-course counts without another simulation.
- E1491 closes E1484 on 2,784 games. Correct words and
  shuffled words scored 39 and 42 Runner transfer wins in
  128 expanded games. Keep existing ID initialization.
- E1492 `turn_menu_future.py` predicts how a move changes
  the first menu next round. Runner improved 0.52 points
  over value alone but finished 0.08 below shuffled targets.
- E1493 adds 14 direct damage and click-break ice prints
  to the isolated Rust probe. `packet_replay.py EXE` checks
  28 paired fixtures and 28 ordinary games against TS.
- E1494 completes the E1474 test on 9,216 games. Hiding
  Runner's own titles during the first two turns changed play
  on nearly every transfer deal, with no reliable net gain.
- E1495 verifies both 816-game CPU courses. All 2,024
  additional registrable IDs changed in every expanded batch.
  The original-pool arm made 17,338 more voluntary decisions.
- E1496 `plan_reliability.py .neural` fits the weight on a
  second turn using separate hidden worlds. The ranking
  reversed between the earlier and later panels.
- E1497 verifies 829,440 planning games and 403,077
  additional lines. Both paired jobs resumed. Use equal-game
  strength for those policies and exclude their clocks.
- E1498 confirms that 2,438 of 2,450 nonidentity prints
  were offered and 2,138 selected during ordinary main decisions.
  All nine unoffered Runner prints reached the hand.
- E1499 tests whether forecasting separate intervals from a
  single click to four rounds helps choose an opening. The
  direct estimate held up against both timed and shuffled returns.
- E1500 closes the expanded-pool comparison. Each seat
  gained six transfer wins on Reboot. The aggregate effects
  remain uncertain, and Corp lost seven on Standard.
- E1501 retired 2,564,163,919 duplicate bytes in the closed
  second planning deployment. The two-GPU Advance course
  continued with 11.14 GB free at readback.
- E1502 identifies a shared multi-click prerequisite for all
  nine missing Runner offers. On 552 openings with four or more
  clicks, the events stayed unavailable. No move is scripted.
- E1503 tests whether exploration across Runner clicks opens
  initially unavailable plays. A frozen learner keeps the
  same first-click probabilities on three fresh shuffles.
- E1504 scores all four learners after 103,680 games per method.
  Both planning variants gained 21 Runner wins against Hard and
  neither improved the three-opponent total. Keep ordinary scaling.
- E1505 reserves 103,200 unused ordinary deck pairings after
  the catalogue pilot. Both synthetic interruptions reproduced
  and the next launch stays disabled pending Advance evidence.
- E1506 rechecks every move in 204 self-play games. Almost
  all additional repetition flags come from three games.
  No changes to the actor, controls or learning.
- E1507 preserves all observed Runner opportunities through the step limit and reports only completed pairs for the win sensitivity check.
- E1508 runs the visible repetition check on the frozen CPU player. The first 102 games took 11,243 fewer engine steps, mostly in one game.
- E1509 checks both planning arms on the second development shuffle. The extra simulated line gained 16/3,456 Runner transfer wins over Single and lost one versus ordinary.
- E1510 resolves Envelopment through Mycoweb. The Linux candidate matched all 432 accepted games of the affected planning update.
- E1511 finds a clear increase in within-turn alignment but no gain in late event offers across 306 paired self-play deals. Keep the ordinary sampler.
- E1512 changed one late Runner decision in 64 of 306 games, gaining one win overall [+0.33 points, paired 95% interval −1.96 to +2.61].
- E1513 compares Single to ordinary within the ordinary training clock. The Runner gained 27/1,728 transfer wins but lost one against Hard. Both Paired devices restarted.
- E1514 shares the trash install continuation across access, run end and non-run batches. All six recovered planning updates matched TypeScript on the Linux candidate.
- E1515 tested 1,728 openings. An extra round of follow-through changed the opening effect by +0.04 points against Medium and Guarded [−0.77, +0.84].
- E1516 isolates opening selection from follow-through. Picking the better continuation after fixing the opening captured 31 of 33 extra wins on archived deals. See `plan_margins.py`.
- E1517 tests 16 contingent Runner programs over four main choices using four sampled worlds. `click_sequence.py` seals the one- and two-round forecasts before real continuations. `click_sequence_score.py` compares to the same opening without follow-through.
- E1518 plans through the intervening Corp turn. `two_round_choice.py` retains one plan per opening and searches eight next-turn continuations. `two_round_score.py` holds the complete first turn fixed when measuring follow-through.
- E1519 lets `pooled_growth.py` verify the shared starting checkpoints for Advance and Voyage. An explicit recovery directory still covers every age.
- E1520 checks whether a combination of later choices succeeds when each change looks unhelpful alone. `plan_complements.py 1` uses E1517. Stage 2 decomposes the effect of revising the opening turn in E1518.
- E1521 checks 35 ordinary evaluations per learner. Advance midpoint reached 61.11% Corp and 45.49% Runner against Hard. `scaling_path.py` separates training from shuffles at identical weights and shows the uncertainty in the recent trend.
- E1522 released only the two expired shared Summit and Unroll worker packages (351,323,866 bytes) during Advance. `advance_expired.py` verifies the original local and R2 recoveries and the four protected staging bases.
- E1523 removed 2,355,215,762 bytes of superseded R2 generations in the two closed planning deployments. `fork_generations.py` preserves all four terminal recoveries and excludes the ordinary deployment with matching job names.
- E1524 finished 864 one-turn starts. Later plan choices gained 50 wins and lost 52 against Medium and Guarded. A forecast gain of 5.17 points on selection scenarios became −0.34 on the other scenarios. Keep this planner out of training.
- E1525 compares all 16 programs across sampled scenarios. On transfer the estimated shared component of follow-up scores fell from 7.24% at one round to 0.89% at two rounds. `plan_scenarios.py` reads forecasts only.
- E1526 evaluated plans across an intervening Corp turn. With
  identical first turns, sticking to the second turn gained 41 wins
  and lost 47 on 576 transfer starts. Hard was even at 21 each.
  Keep ordinary play as the comparator for adaptive planning.
- E1527 completed 414,720 Advance games at 84,872 accepted
  games/h per GPU. Voyage continues the same four Scratch
  optimizers from verified archives on the same worker.
- E1528 compared the Runner's new value after the Corp reply
  with four forecasts before deciding whether to continue.
  Both learners reproduced all archived traces. The rule won
  three fewer transfer games than ordinary second-turn play.
- E1529 found that only 102 of 406 transfer switches
  matched both proposed actions in any of four scenarios.
  Conditioning on those matches gained three wins on transfer
  and lost three against Hard. Keep the ordinary comparator.
- E1530 closes the twelve-course comparison. Advance ended
  at 338/576 Corp and 253/576 Runner against Hard. Recent
  growth remains uncertain despite positive longer-run trends.
- E1531 tests whether a Runner can plan a specific action
  for a later click. It compares following that proposal
  with releasing and switching by rank on the same menus.
- E1532 checks the paired actions and outcomes of every
  scheduled E1531 game before estimating the effect of a plan.
- E1533 rehearses credit across two Runner turns using
  ordinary self-play. The learner needs no search at play time.
- E1534 matches all four ordinary Voyage training streams
  with two-turn Runner credit and verifies uneven restarts.
- E1535 queues the two-turn comparison behind Voyage and
  verifies the starting policies, openings and shared controls.
- E984 retired 13 early runtime benchmark weights and the four E588
  capture arrays. Their timing logs, fitted reports and later findings
  remain. Rerunning the historical E752 and late-game gradient probes
  needs the original E588 captures regenerated and hash checked.
- E985 supplies fresh full-pool pairings after all proposed E978 rounds.
  Run `bun bench/neural/offline/diverse_rotation.ts --start 1832 --count 240`
  for an indexed table. Add `--check` for counts and hashes only.
  A 4,800-round dry run verified 2,064,000 distinct ordinary pairs.
- E986 removed 11 obsolete upload bundles after verifying all members
  and remaining checkpoint copies. Keep the manifests and study notes.
- E987 originally tested the transition starting at 1632 with
  `fresh_registration.table(start, rounds)`. It verified the boundary
  between the 200 remaining E978 rounds and the new E985 lists using
  four independent chance streams. Advance by the number of unique
  rounds allocated to each study.
- E988 kept the final local and R2 archives for E834, E844, E849,
  E851 and E859. Only the two earlier R2 recovery points per closed
  job were removed. Active jobs retain their rolling windows.

Use the recorded runs in [the study](study.md) before scheduling new
work. Separate **different games** from **advancing the same learners**.
E770, E786, E803, E815, E844 and E849 contain 409,118 distinct
accepted histories in 414,720 games. Several early experiments
forked the same weights. Count games toward a policy's age only
along its own ancestry.

- E844 completed 69,120 games at 70,345 games/h per GPU including
  both PPO passes, independent verification and saves. Including
  development panels gives 49,964/h. Against Hard it won 242/576 as
  Corp and 210/576 as Runner. Keep confirmation sealed.
- E848 penalized drift from a rolling policy reference. It gained
  30 Corp and 22 Runner wins over E769 on 864 transfer games per
  seat. Most of the Runner gain came against Past. No promotion.
  Read the existing results with `natural_panels.py --reference-kl`.
- E849 completed 69,120 games at 71,708 games/h per GPU with two
  passes and independent verification. Against Hard it won 273/576
  as Corp and 207/576 as Runner. Neither seat improved conclusively.
  Use `frontier_results.py ATTEMPT --growth` for the paired results.
- E850 replayed all 69,120 E844 games with the newer Linux actor.
  All accepted trajectories matched, including the two that required
  referee repairs on the older release. Preserve ongoing TS checks.
- E851 continued all four E849 optimizers for 240 updates each.
  The two learning rates each have two independent learners.
  Compare changes from each parent's own development score at 120
  and 240 updates. Use `circuit_activity.py ATTEMPT --published` to
  inspect verified progress without loading checkpoints.
- E856 prepares compact inputs after both seats finish a game and
  discards all speculative work on a referee replay. The local
  timing comparison covers only recording, credit and staging.
  Keep E851 on its original worker for the transport comparison.
- E858 used historical gradients to check the Standard and Open
  mix. Neither equal weighting nor either format alone gave a clear
  advantage. Retain the full card pool and current mix.
- E859 is the prepared continuation for the four E851 endpoints.
  It uses new pairings, the typed choice and history readers, and
  the E869 actor. Require both verified terminal archives before
  sealing the launch. Reuse `.neural/replay-e869/verified` with
  `actor_promotion.py`, that same binary and `--workers 4` to replay
  new updates only. See E869 in the study for the full command.
- E861 cut simulator traffic by 81% but lost time with delayed
  replies on the larger pipe. Keep ordinary observations.
- E862 and E863 ruled out the tested shortcuts for replaying a
  policy reference on opening histories. Keep two ordinary PPO passes.
- E864 found shared opening errors across origins. E865's deck
  correction made forecasts worse for both seats on held lists.
  Reuse the saved forecasts for any follow-up.
- For ongoing E851 or E859 training, use
  `paired_transcripts.py --published ATTEMPT` to count distinct
  accepted histories across all four learners. At generation ten
  all 158,976 E851 histories were distinct within that run.
- E867 found substantial CPU time in rollout and staging. The isolated
  E868 verifier and E870 request reader both saved CPU time. Leave them
  out of the E859 packing comparison. Neither has a measured gain in
  training games per hour yet.

- E871 packed 44 simulator tapes. E1160 retired their compressed
  payloads after verification. Keep the digests and findings.
  Regenerate the old recordings for raw replay.

- E872 checks whether the four policies move in the same direction.
  The higher-rate group changed favorites more often in each seat.
  Use `shared_movement.py ATTEMPT --through 240` at completion to
  measure reversals since the midpoint using the existing caches.

- E873 is the E851 midpoint, after 51,840 games per learner.
  Runner improved by 53/1,728 against Medium, Guarded and Past
  combined. Against Hard the four learners went from 265 to 263
  wins as Corp and 189 to 198 as Runner in 576 games per seat.
  Keep both rates for the endpoint. Use `pooled_growth.py --through 120`
  to read paired results without additional simulation.

- E874, E875 and E877 found predictable changes to installed cards.
  Hindsight distinguished the selected move but weakened the Corp
  credit estimate. Retain ordinary GAE. Read the saved training data
  with `future_board.py --read` and `outcome_capture.py --check`.

- E876 measured about .63 CPU seconds per accepted game in E844
  and E849. At that cost two GPUs would require about 35 logical
  CPU cores at the target rate. Use `actor_host_capacity.py ATTEMPT`
  on completed unbroken runs to compare quota and elapsed time.
- E878 built only the compact board used by the independent TS
  referee. This cut replay time by 8.74% on 864 games compared with
  E868. The live workers still use their frozen verification paths.
- E879 packed 429 more early game traces. E1160 checked the entire
  group and removed the compressed payloads. The active turn-memory
  fixtures are separate.
- E880 kept structured messages while skipping English action labels.
  E882 combined this with the two earlier optimizations under Linux.
  All 864 archived E851 verdicts matched at 22.82% higher verifier
  throughput. Test under full training load after E859.
- E881 showed that moves predict later legal options even beyond the
  next decision. Restricting policy updates to those features did
  not improve both seats. Keep the ordinary update.
- E851 finished 414,720 games at 72,505 accepted games per GPU-hour.
  E869 matched the complete accepted pair, including all six repairs.
  `pooled_growth.py --through 240` reports 300/576 Corp and 199/576
  Runner wins against Hard. These are development results only.
  E859 continues the same lineages on the next 103,200 matchups.
- E889 reuses previously authenticated terminal reports only in the
  same operator process, with fresh checks of all compressed bytes.
  E890 stages a private faster referee for a successor. Use
  `test_verified_referee.py E859_ROOT` before any new package.
  E859 itself still uses its frozen verifier.

### Earlier controls

E821 closes E803. Keep ordinary credit. The .0003 menu cost added
7 Corp and 5 Runner wins in 288 Hard games per seat on development
deals. Both paired intervals include zero. Runner lost 27 of 864
transfer wins. Pinned score readback changed speed in opposite
directions on the two GPUs. E835 closes E815. The diagonal
interaction tied ordinary PPO against Hard in each seat and
did not improve both seats on transfer. Keep release at 32.
Across eight short continuations from the same E475 starting pair,
seven lost Runner wins against Hard. Retire that comparison for
minor variants. E834 delayed conversion to compact training by
32,768 full-model games per origin. At 40 updates Corp gained 19
wins and Runner lost 16 out of 576 against Hard relative to E449.
Neither seat showed a clear transfer gain. Retire that delay.
Read the verified comparison with `late_growth.py ATTEMPT`.

Use the saved evidence before spending GPU time on a repeat.
From `game/` these commands only need the completed local archives.

```sh
python -IB bench/neural/group_intervals.py COST_ATTEMPT/cost.verified.json
python -IB bench/neural/paired_transcripts.py MECHANICS_ATTEMPT BALANCE_ATTEMPT COST_ATTEMPT
python -IB bench/neural/panel_overlap_budget.py MECHANICS_ATTEMPT BALANCE_ATTEMPT
```

Each placeholder is an attempt directory from E770, E786 or E803.
The three trials contain 203,201 distinct histories in 207,360
accepted games. No complete history recurred across streams.
Within each pair, the first update deliberately matches.

E819, E822 and E823 verify the compact decoder through one full
two-pass save on an archived opening. That opening adds zero new
training games. E825 then trained two Scratch learners on one
local 4090 for 20,736 audited games at 119,707 games/h overall.
Compact inputs saved 37.5% of upload bytes and increased games/h
by 8.8% over padded inputs in the timed blocks. Read the completed
clock with `python -IB bench/neural/offset_pair.py`. Do not pass
`--train` for readback. E843 found 142 Corp and 86 Runner wins out
of 288 against Hard. Training deals and seeds changed, so this
comparison cannot establish equal strength at the higher rate. The E803 reference is 68,636 games/h per GPU through saves
and 48,264 including evaluation. See [the study](study.md) for
the separate decision, transfer and wall-time results.

E829–831 prepare compact uploads for the existing cloud actor
graphs. The local replay matched all 864 saved E828 transcripts
and PPO inputs. Two temporary worker overlays passed CPU checks.
E840 and E841 verify the Linux streaming library and compare all
776 minibatches of two archived rotations on CPU. E844 connects the
streamed receipt checks to the worker and operator. It crosses
the two primary upload methods on four independent training streams.
Read the protocol and recovery checks in [the study](study.md).
Read E844 with
`python -IB bench/neural/stream_curve_results.py ATTEMPT --growth`.
This verifies the full training clock and reports sibling-clustered
development gains by opponent, seat and deck family. A restarted
training job contributes strength evidence only.

E827–828 establish that each seat can resume a historical Scratch
position with its own memory and learn from the continuation.
E839 mixes 8,682 historical starts into 20,736 games. E842 instead
uses ordinary openings and independent Corp and Runner networks.
E839 gained 3 Corp wins and 4 Runner wins against Hard over
ordinary training in 288 games per seat. Gains on the other three
rivals were 17 and 28 wins out of 864, with a Runner loss against
Guarded. E842 lost 5 and 10 wins against Hard. Most of the gains
on the other opponents came against Past. Keep ordinary shared
training as the reference.
Both experiments use E712 Scratch parents, E769 deals and E802's
archived development comparisons. Reuse the two ordinary learners,
the parent evaluations and every fixed control. Do not add the
two seat counts to estimate physical games.

Run the following readbacks from `game/` with CPU Torch and CUDA
hidden after both origins of the relevant experiment have finished.
Training reports verify saved audits and count matching transcripts
and action prefixes against E769. Panel reports require both
completed grids. Without flags none of these commands launches
training or plays matches.

```sh
python -IB bench/neural/natural_results.py
python -IB bench/neural/natural_panels.py
python -IB bench/neural/natural_panels.py --offsets
python -IB bench/neural/specialist_results.py
python -IB bench/neural/specialist_panels.py
```

E777 closes the E763 comparison. Shared encoder calculations made
the two PPO passes 2.52× faster per choice. At 40 updates Runner
gained 22 transfer wins and Corp lost 15 against Hard. Both paired
intervals include zero. Retain ordinary PPO as the strength reference.
Use `group_intervals.py ATTEMPT/shared.verified.json` for the paired
results. E770 holds the shared implementation fixed and varies
mechanics supervision. Its corresponding input is
`ATTEMPT/mechanics.verified.json`.

The E686 comparison is closed. Read `panel_screen.py e686` on CPU
to compare the five completed forks with ordinary training and
with the original parents on the same deals. E749 found different
winners on the two grids. No method improved both seats on both
Hard and transfer consistently. Keep ordinary two-pass PPO.

The next five interventions share E726's two parents, ordinary
checkpoints, panels and fixed controls. E751 closes E726's Runner-only
credit trial. E758 closes E734. Uniform exploration gained 26 of 864
transfer wins per seat over ordinary, but changed Hard wins by −3
as Corp and +2 as Runner. Rare-card exploration did worse on the
primary Runner comparison. Retain ordinary training.
E737 compares a history critic using the acting seat's information
with one using both histories for training only. E748 measures
observation storage inside those same two jobs. E764 closed this
screen. Read `panel_screen.py e726` for the original selection set.

E771 closed E756's two mechanics horizons. Neither improved Runner
transfer versus ordinary. E774 repeated the uniform exploration result
using the two other parents. Both seats improved transfer versus
ordinary on both grids, but the gains over the parents were small and
neither seat gained against Hard. E780 closed E772. Mixing in a
10% outcome residual added 15 Runner wins against Hard but lost
four on transfer against the same ordinary E726 reference.
Read `terminal_trial.py --report` and `--panels` without further
play. Keep these tests separate from the selection screen.
E778 measures the cost and numerical drift of batching forced
successors. E779 and E781 examine one update of lag on archived
games. None of these changes the training or evaluation defaults.

E767 supersedes the E757 subtotal. Eight matched runs produced
155,987 distinct transcripts in 165,888 accepted games. See
`selfplay_overlap.py --shared-updates` to distinguish required opening
checks, exact repeats and shared prefixes. Count this set once.

E762 closes E712. The final concurrent 4090 clocks reached 62,838 and
63,421 games/hour, including shutdown. The four policies ended at
47.92% Corp and 32.12% Runner against Hard. Runner gained against
Guarded alone. Read `growth-e762.json` for paired changes and
`capacity-e759.json` for the saved timing breakdown before scheduling
new work. All 829,440 combined E542 and E712 transcripts were distinct.

## Before scheduling another experiment

For paired local Scratch continuations, run
`python -IB bench/neural/continuation_index.py` from game/ to see
recorded starts, including interruptions. The launcher checks again
under its GPU lock and stops before spawning if either learner has
the same recorded inputs in a different output folder. Use the
appropriate study reader to verify that run or recover its saved
prefix. The index covers local `PROJECT/graph` and `PROJECT/ARM/graph`
layouts. It does not check cloud jobs, infer equivalent algorithms
from source code or verify weights. E773 records how to read the
interrupted and resumed E769 segments together.

Search the [study log](study.md) for the experiment number, its result
and the parent checkpoint. Count only newly accepted games toward training.
The fresh Scratch runs use teacher-free parents, open registered lists,
seat-visible state, full timing and an independent TypeScript audit before
PPO. Keep Imitation checkpoints and the frozen evaluation rival separate.

| Question | Existing evidence | Decision or next readout |
| --- | --- | --- |
| Are we replaying the same training games? | E649 checked all 414,720 accepted E542 games. Every transcript was distinct. E625 found that 17,227 of 19,320 second-half Standard pairings recur with fresh deals. Open introduces 32,050 new pairs. | E716 counted 265,622 distinct final transcripts and 120,912 distinct deals across 279,072 processed local games. Use `selfplay_overlap.py --live` with the folders in attribution order. Resumed learners contribute only their executed suffix. |
| Can changes to displayed choices affect training? | E495, E515, E523, E526 and E540 check seat history and inputs under changed projections. E584 covers selective breaks. E615 removed two lazy display reads and verified 21,154 choices. E664 keeps pick hints, disabled choices and run prohibition text out of the full-policy and search evidence. The adapter reads the seat transcript and retains the original legal actions. New source fingerprints require fresh control caches. | Use the typed state and history. Test any new input with enumerable throwing display getters and permuted menus. Physical copy ties still need care. |
| Are we covering new opponents and lists? | E712 schedules 102,998 unseen list pairings in 103,680 slots relative to the preceding 480 rounds. Each stream uses independent shuffles. | Run `range_plan.py --check --deals` for the manifests and `range_results.py ATTEMPT` for verified results. Count two evaluation grids across four streams. |
| Does changing the credit horizon help? | E713 compares delayed actor credit and shifting second-pass history boundaries. Both gained against Hard and lost Corp transfer. | Keep ordinary PPO. E751 measured E726 on A1/B0. Runner-only delayed credit gained 15/864 Runner transfer wins and 2/288 against Hard. Both intervals include zero. Reuse the ordinary comparison in E734 and E737. |
| Does extra weight on successful choices help? | E735 compared positive-advantage self-imitation with uniform copying and ordinary PPO. E749 found no convincing improvement over the parents. | Retire both copying variants. Read `continued_panels.py selectivity` for the direct comparison. |
| Which changes helped learning? | E506, E535, E544 and E551 found no consistent two-seat gain. In E570 a colder sampler improved Runner transfer by 5.09 points but lost six games against Hard. | Keep temperature .6 for comparisons. E572 and E574 did not justify GPU forks. E581 found no reliable advantage for ranking moves by the raw critic gap. |
| What did we learn from the frozen policies? | E588 predicted replies better than the menu alone, with no reliable improvement in win forecasts. E590 halved the latent tokens. One parent supplied 20 of 21 extra Runner transfer wins, and Corp lost four. | Retain eight tokens. Keep reply prediction separate from the policy until a learning test warrants a change. |
| Did longer self-play help both seats? | E645 measured all 414,720 new E542 games. Corp won 271/576 and Runner 214/576 against Hard across four children. Transfer moved +1.56 and −.41 points. None of these gains was conclusive. | Keep the endpoints. Read `span_growth.py ATTEMPT` for seed and deck sensitivity. E556 tests phase weighting, E565 the Runner baseline and E599 the recurrent boundaries on the second PPO pass. |
| Should we increase the entropy bonus? | E671 closed E549 after 69,120 games. Changing .003 to .009 cost 32 Corp wins against Hard and 51 Runner wins on transfer. | Retire .009. E672 tries zero. E670 tests paired gradients separately. Both use the same E667 control. Read `group_intervals.py ATTEMPT/group.verified.json` for paired intervals. |
| Should each seat have a different policy projection? | E638 reused both dense controls. E644 lost 11 Corp and 10 Runner wins against Hard and 6 and 17 across the other rivals. | Keep the shared projection. Use `seat_projection.py E633_DIR E638_DIR --panels` for readback only. See [separate move scoring](architecture.md#separate-move-scoring-by-seat). |
| Did longer training help against other Scratch policies? | E651 finished E623 on 192 paired openings. All four Runner seeds improved against the other parent (+6.51 points pooled) and two improved against Hard (+1.56 pooled). Both intervals include zero. | Keep the E645 transfer panels separate. Read `span_cross_report.py E623_DIR --end E651_DIR` without playing the parent or any controls again. |
| Which designs actually enter play? | E652 counted distinct games per card. All 613 designs were registered. Of 563 non-identities, 562 had a voluntary play or install offer and 512 entered play through any recorded route. | Run `offline/realized_coverage.ts` on E638. Check `offline/realized_coverage_field.ts` for exposure on the 48 development lists, especially rarely selected Runner cards. |
| How fast is verified training? | E645 measured 61,408 and 61,836 games per GPU-hour including startup and exit. The pooled rate including evaluation was 57,586. E642 measured over 22 seconds per two-pass PPO update. | Target 100,000 per GPU-hour with both passes. That allows 15.55 seconds per update. E658 measured 59,964 to 67,035 games per GPU-hour in E546's alternating periods. E549 tests concurrent panels. |
| Did the four E546 learners improve? | E658 verified 69,120 new games. Against Hard, Corp stayed at 43.4% and Runner gained 3.30 points to 36.6%. One of four seeds supplied 15 of 19 additional Runner wins. | Use `switch_results.py ATTEMPT --growth` for paired intervals with one control per opening. All four policies used both implementations. |
| Which throughput tests already ran? | E536, E539, E553, E557 and E559 tested routing, fused board lookups, CUDA MPS, shared casts and projected card caching. | E704 found no end-to-end speedup with a shared CUDA context. E736 and E747 saved time on isolated work. Check E737 and E748 before applying either change more widely. |
| Which actor changes saved GPU time? | E617 saved 32% of estimated arithmetic but E620 saved only 1% of elapsed time and changed 547 sampled moves. E622 captured the seat memory update with the original shapes and matched every local output on both tapes, saving 4.6% of pooled time. | Drop the split. Test the seat graph under load because upload bytes grew 51%. E701 rejected both E593 measurements at the parity check. E704 found no end-to-end gain from a shared CUDA context. |
| Do more accurate beliefs improve play? | E614 improved agenda forecasts. E619 gained one win in 768 games compared with equal weighting. In E621 learned weighting changed 2,356 hidden pairs but just 17 of 8,519 moves. | Keep search optional. Match how often search overrides the policy before comparing different search rules. |
| How much PPO work is padding? | E595 found about 30% of dense forward math went to padding. E597 reduced live work but moved the policy more than a full update. E598 measured 57.7% and 55.7% mean GPU activity during concurrent jobs. | Retain the full attention projections. Measure accepted throughput and transfer before adopting any speedup. |
| Can we reuse unchanged inputs across steps? | E633 raised local audited training from 48,507 to 64,061 games/hour. On 864 E634 transfer games per seat, shared encoding gained 16 Corp wins and lost 24 Runner wins. | Keep it optional. E631 measures cloud PPO. Require a longer paired test on new deals before a change of default. Track Medium and Past separately for Runner. |
| Can we hide the shorter PPO phase behind collection? | E636, E653 and E654 used the same 2,592 E633 games. Starting the next independent collector with 32 games left improved local throughput from 77,279 to 89,985 games/hour including startup and exit. All checkpoints matched. | Use `encoder_overlap.py E633_DIR NEW --tail-release --run` on one 4090. Compare strength and sustained rates on fresh work. Count each accepted game only once. |
| Does matching evaluation temperature improve self-play? | E655 reused the dense baseline and all controls. Training at .6 lost eight Runner wins against Hard and seven on transfer. All intervals crossed zero. E656 found the number of Runner designs selected fell from 188 to 158. | Keep training at 1. Use `aligned_temperature.py E633_DIR E638_DIR E655_DIR --panels` for readback. |
| Does shared encoding hold up on longer schedules? | E660 read both E657 schedules. Shared encoding reached 96,184 vs 63,736 games per hour. Of 20,736 accepted games, 19,399 had distinct transcripts. | E668 found 116 vs 123 Corp wins and 99 vs 98 Runner wins against Hard in 288 games per seat. Signs differed by parent. Use `encoder_stretch.py E657_DIR --panels`. Keep confirmation sealed. |
| Can three learners fit on one local 4090? | E674 saved 1,270 MiB per worker after four updates by reusing two capture streams. E679 measured 99,343 and 98,804 audited games/hour including startup, recovery, verification and saves. The pooled rate was 99,073. | Use `triple_training.py` for the measured E676 comparison and `triple_panels.py` for its CPU grids. Keep projected and measured clocks separate. |
| Can the Windows actor shorten inference? | E661 and E663 matched all 24 checkpoints. Ordered inference saved 27% in that phase. With concurrent CPU evaluation, the wall rate fell to 86,264 games/hour. | Use `local_delivery.py --check` and `delivery_training.py E657_DIR NEW --run`. Keep verification. E667 uses `actor_exchange.py NEW --stage` then `--run` to alternate both actors across 10,320 new ordinary matchups. |
| Does the PPO objective transfer? | E662 found positive raw gain on the sibling games but negative gain after the KL penalty in all 16 lane and seat comparisons. | Use `actor_transfer.py .neural/update-e510`. Keep the current rate until there is evidence of stronger play. |
| Why look at Corp's ordinary actions? | E630 traced 72–78% of disagreement to main actions. E632 isolated the large final value change. E635 found no clear improvement on outcome projections from suppressing it. | Keep all timing windows and terminal credit. Read E556 before changing phase weights. Reuse E632 and E635 compact tables for new contrasts. |
| How fast are longer audited runs? | E703 measured 94,089 games/hour on one 4090 across 62,208 new games. Activity fell while a peer finished verification and prepared inputs. | Use `duplex_activity.py GRAPH` on the recorded local clock. E748 measures save-to-save throughput on E737. Its time slots already differed by about 4% in E726 with no change to storage. |
| Is reduced critic sharing ready? | E706 measured all three reductions against the same control. Reducing both seats gained transfer wins but lost Corp games against Hard. | Keep full sharing and E682's existing comparison panels. E708 also found little support for scaling actor gradients on confident binary menus. |
| Do the selected E542 policies transfer? | E710 gained 25 Corp wins and lost six Runner wins against Hard on the two E657 grids. Runner gained 38 on transfer. | Use `continued_panels.py start` for the existing parent readout. The ordinary, two-step, extended and after panels compare successive forks to their direct controls. |

For new simulator recovery cases, see E580, E607–609, E611, E618 and E707 in the [study log](study.md). Resume the local observer with the same verified listener and oracle. If either changes, open a new log and check the published prefix with the new build.

### Shared input encoder for audited training

Use `native.py --shared-encoder` to share identical board and menu inputs
inside a 16-step seat history. Each step still sees its own cards and
complete menu. The optimizer recomputes the projections with the latest
weights. CUDA captures full batches that fit the measured capacities.
Larger and partial batches run at full size without capture. CPU uses
the same tables without CUDA graphs.

Build the E631 library using [CLOUD.md](CLOUD.md) and set
`TRACE7_ENCODER_LIBRARY` to its absolute path. The loader checks the
binary digest. Use an ordinary 192-wide, three-block teacher-free
compact 9 policy, an independent audit, `--current-links --forced-passes
--resident --queued-ppo --catalogue-padding --length 16 --batch 1024
--epochs 2` and the default losses. Keep the flag on resume. The option
changes BF16 arithmetic and can change later games. Use fresh output
directories and compare the first rollout before interpreting later play.
See E633 for the matched local test and what its timings include.

## First run

Use the game's Node dependencies and a Python environment with NumPy and PyTorch. The initial run used Node 26.2, NumPy 2.3.5 and PyTorch 2.9.1 with CUDA 13.0. Check the selected interpreter before a long run. The trainer selects CUDA if available. Pass `--device cpu` for small tests.

```sh
python -c "import torch; print(torch.__version__, torch.cuda.is_available())"
python -B -m unittest discover -s bench/neural -p "test_*.py"
node --experimental-strip-types --test --import ./tests/auditGameplay.ts "tests/ai/neural*.test.ts"
python -B bench/neural/collect.py .neural/pilot --games 179
python -B bench/neural/train.py fit .neural/pilot --output .neural/pilot.pt
python -B bench/neural/train.py eval --checkpoint .neural/pilot.pt --games 8 --sample
```

Each collection and checkpoint requires a new output path. Keep these large local artifacts under the ignored `.neural/` directory. Each completed epoch or PPO iteration atomically replaces its own output checkpoint. Supply an earlier `--checkpoint` and a fresh `--output` to continue with its weights and optimizer state. Changing `--lr` sets the new learning rate. Use new deal prefixes or `--start` offsets when continuing self-play. Resuming starts a new sequence of batches.

## Deck coverage

- `--pool all` is the training default. It rotates Open NSG matchups plus the exact starter and boosted pairs. The current 179-game rotation covers all 613 printed designs, including all 50 identities. It includes banned designs. The 56 extra Heist scenario pieces in the rules registry are outside the deckbuilding pool.
- `--pool varied` runs three different 271-game passes. Each pass covers all 613 designs. Across 813 games each of the 611 constructed designs appears in at least three distinct valid lists. Later passes change the opponents.
- `--pool open` covers the 611 constructed designs. `--pool standard` uses the active Standard legality index. `--pool starter` uses only the fixed pairs. The deck generator replaces a playset or identity in a validated preset when a design is missing. It builds legal singletons separately. These are practice decks with no claim of competitive strength. A missing legal substitution fails loudly.
- `--pool swiss` is reserved for evaluation. It keeps 111 Worlds registrations out of generated training decks by comparing normalized identities and quantities. The field runs as Standard while legal, falling back to Open as a whole after a ban. There are 58 matchups per round and 3,074 across the full rotation. Architect has seen previous experiments on this field. Related deck families can occur in training.
- Supply `--decks path.json` to any command that simulates games for a specific matchup. The file is a two-element array in Corp, Runner order. Each item is a [game deck](../../catalog.ts) with `name`, `side`, `identity`, `format` and a `cards` object mapping design IDs to quantities, as in [the library](../../data/decks.json). The engine validates both lists and checks fixed-list pairing. Keep custom evaluation decks out of custom training runs.
- The collector records the union of listed designs, offered play/install actions and chosen play/install actions in `collection.json`. Many abilities and alternative routes into play never use that action kind. Presence alone establishes neither effect coverage nor skill.
- `--manual` stops at all timing windows. The default follows Smart timing. `--selective` adds up to 64 legal subroutine selections per break quote, spread across subset sizes. The engine validates and executes the corresponding plan. Standard key actions and follow-up prompts remain available. Other bundled payments use the ordinary prompts.

## Learning

The TypeScript simulator writes compact little-endian shards. Each match has two contiguous trajectories with seat-relative outcomes. For the validation split, every twentieth deal stays together, with whole deals kept in training if needed for card coverage. Tiny datasets can have no validation games. Test on unfamiliar lists separately.

The encoder reads the player's projection, the other list's starting counts, and that player's memory before selecting an action. It uses instance handles to link cards to actions and to remember earlier observations. Keys, raw handles, private engine state, seeds and list names stay out of the model. A separate collector labels opposing hand presence, facedown agendas and ice with printed end-the-run text after extracting observations. In PPO, `--beliefs` sends those targets to the trainer only after a game ends. No such labels enter the policy. Brier scores measure probability errors on labeled rows and separately on hidden roots. Repeated views of one card are correlated.

The network learns a shared card embedding from design IDs, printed stats and a bag of rules tokens. Attention reads unordered lists, the board, the current action menu, costs, ordered ice and other public relations. A GRU maintains separate history for each seat. The policy scores every legal option and masks only batch padding. No fixed menu limit excludes long name-a-card choices. Full observations encode public modes and the local order of otherwise indistinguishable choices. The compact profiles retain their historical feature codes. Both paths use structured information visible to the acting seat. The critic estimates win minus loss. A separate prediction head learns the collector's hidden labels. A vocabulary, observation schema or printed feature mismatch rejects the checkpoint. Ban list membership is excluded from the model.

The opt-in `manual-compact-11-pass` profile assigns ordinals after resolving the visible source and target of each choice. The remembered action uses that same ordinal. Use `native.py --linked-choices --forced-passes` with an independent TypeScript audit. This is a separate experiment from compact 10's exact run history. The older checkpoint schemas remain unchanged. See E450 in the [research log](study.md) for the replay and its limits.

Use the seat's ordered events and event cursor for history. A silent transfer or shuffle can change what the player knows without adding a log line. Treat a missing event range, rewind or seat change as a break in continuity. Resolve a transfer's explicit `revealEvent` in that seat's stream. If the event expired, leave the card unknown even if another reveal sits next to the transfer. `history.test.ts` checks the hand features, unknown slots and sampled worlds. Keep display text, action keys and translated prompts out of policy inputs.

For runs before E356 in the [research log](study.md), evaluate a full v2 player with its original engine and encoder. The explicit `--transfer` path can initialize a compact learner from those weights. Only the verified manual compact 6 and 9 profiles with forced passes accept the corresponding older encoder fingerprint directly. Rebuild scripted controls and measure a fresh baseline after changing the engine's decision counter. Historical `prompt` and `caption` probe names identify feature columns and do not imply a dependency on displayed text.

During imitation, the GRU starts fresh for each shuffled block of 16 consecutive seat observations by default. During play it persists for the whole game. PPO starts each block from the recorded pre-action memory. Forced choices update memory and train the critic but have no policy loss. Imitation accuracy credits ties for the highest score. It is a teacher agreement measure. Game results are the strength test.

Two experimental settings for `fit` and `ppo` change the policy at a training boundary. Subsequent inference and training use the new checkpoint configuration automatically. Existing checkpoints retain their original behavior.

- `--server-context` supplies the pooled server token as a missing target for advances, scores and rez choices. It follows the source piece's visible server link in version 2. Explicit targets take precedence.
- `--kind-balance 1` subtracts the log of the number of options of each kind from its logits. At equal scores, each kind then has equal total probability. Values between zero and one apply a partial correction. This still weights cards with multiple destinations more heavily within a kind. Pass zero to remove a previous correction. The learner applies the same transformation to its behavior probabilities and PPO updates.

`diagnose.py --carry-history` measures validation positions with the same persistent memory as in the arena. A second, independent history withholds the opponent's registration from the start of the match. Without the flag, both histories reset every 16 observations for comparison with the original imitation setup.

New collections and random starts default to encoder version 2. It adds the seat's previous choice, ice subroutines, known marks, hosting, traversal, funding and break details. Learned messages connect pieces to hosts and servers before scoring moves. An auxiliary head learns to predict visible changes up to that seat's next observation, including intervening opposing moves. It predicts changes in credits, clicks, points, cards, hand size, tags, memory, bad publicity and server count. It skips terminal observations. The chosen index selects an output after policy computation. It never enters the decision. Old checkpoints and corpora select their own schema. Use `--version 1` for a new run with the archived adapter.

## Self-play and comparison

```sh
python -B bench/neural/train.py ppo --checkpoint .neural/pilot.pt --output .neural/next.pt --games 179 --iterations 1 --deals first
python -B bench/neural/train.py ppo --checkpoint .neural/next.pt --past .neural/pilot.pt --opponent league --output .neural/league.pt --games 64 --iterations 5 --deals league
python -B bench/neural/train.py eval --checkpoint .neural/next.pt --sample --opponent medium --baseline medium --deals compare --results .neural/next.jsonl
```

Omit the PPO checkpoint for random initialization. Add `--teacher-free` to enforce verified pure ancestry, including frozen opponents. Archives without provenance cannot satisfy this assertion. The league now chooses self and a required frozen checkpoint with equal probability. It excludes scripted opponents. For explicit experiments the opponent can also be Easy, Medium, Hard, the earlier Guarded bot or a frozen neural pilot. Only the current learner's decisions in completed games supply PPO trajectories. The simulator stops at `--max-steps` and reports incomplete games. There is no reward for stalling or for using specific cards.

The default return is the final result for the same seat. For [generalized advantage estimation](https://arxiv.org/abs/1506.02438) set `--gae` and `--value-lambda` separately. They mix in the next voluntary decision's value without discounting the outcome by the number of prompts. PPO logs the approximate behavior KL and clip fraction. `--target-kl` skips remaining epochs on a batch after excessive divergence. `--kl-penalty` adds a cost for drift. Use `--reset-optimizer` to discard imitation optimizer state at the switch to self-play.

Use `--workers 6 --parallel 192 --profile` for six simulator processes and up to 192 live games in total. A single GPU learner combines requests. Sampling streams depend on the experiment seed, deal prefix and index, and acting side. Floating point results can vary even on repeated CUDA runs. A rollout digest includes all completed learner observations, menus, selections, labels and outcomes. Profiled timings separate exposed pipe wait, packing, inference, sampling, PPO and checkpointing. Reader threads can overlap engine and GPU work. The read timer measures only the remaining wait and routing work. Search leaf evaluations are outside the inference timer.

### Local performance options

Node is the portable default. Set `--runtime bun` or give the path to a native Bun executable for collection, training, panels or the paired study. To try the pinned Windows build in a disposable directory under `game/`, use PowerShell with a CUDA-capable Python environment.

```powershell
npm install --prefix .neural/runtime --no-save --ignore-scripts --no-audit --no-fund --package-lock=false @oven/bun-windows-x64@1.4.4
$bun = '.neural/runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe'
python -B bench/neural/runtime_bench.py --bun $bun --games 64 --warmup 16 --parallel 8 --repeat 2 --binary --headless
python -B bench/neural/rollout_bench.py --runtime $bun --checkpoint .neural/scale-a/scratch-012288.pt --past .neural/scale-a/scratch-010240.pt
python -B bench/neural/rollout_bench.py --sweep --runtime $bun --deals sweep-32k-a --checkpoint .neural/scale-b/scratch-032768.pt --past .neural/scale-b/scratch-030720.pt
python -B bench/neural/train.py ppo --teacher-free --beliefs --ordinary-beliefs --pool varied --selective --games 256 --iterations 4 --workers 5 --parallel 160 --runtime $bun --binary --headless --persistent --bucket --bf16 --profile --batch 1024 --width 192 --depth 3 --lr .0001 --output .neural/fast.pt
```

- `--headless` skips unavailable-action explanations and stat-change tracking in offline matches. Legal choices, seat projection and game rules stay active. `--binary` transfers the same packed rows directly, with end labels withheld until completion. Hybrid search uses JSON. The CPU benchmark checks schema bytes plus hashes of observations, legal menus, chosen moves and results across repeats and runtimes. Repeat without each flag to compare.
- `--cuda-graphs` on `ppo` or `scale.py` reuses [captured CUDA operations](https://pytorch.org/blog/accelerating-pytorch-with-cuda-graphs/) during rollouts. It leaves gradient updates and evaluation unchanged. Each pilot captures sizes 16, 64, 128, 192, 256, 384, 512, 768 and 1,024 as needed. Larger batches, boards exceeding 192 tokens and menus exceeding 64 options use ordinary inference with all legal actions. A failed allocation during capture disables that size and retries dynamically. The resulting batch shapes can change floating-point rounding. Use a new study directory for comparisons.
- `rollout_bench.py` needs CUDA, BF16 and two version 2 checkpoints. It reuses one simulator pool for six runs, including the first capture. It compares identical padded batches with and without graph replay, then alternates dynamic and replay runs in reversed order. It checks the results and every learner observation, move, log probability, value and recurrent input for identical shapes. Results across different shapes can differ. These timings cover game generation, excluding optimization.
- `--sweep` starts a fresh process per worker and slot count. It replays 1,024 mixed league games once cold and twice warm per setting. It requires identical trajectory hashes and graph usage within each setting and identical schedules and weights across settings. The main speed metric counts learner decisions with multiple legal options. The arena logs also include both pilots and forced prompts.
- Replace `--sweep` with `--ready .neural/dispatch.jsonl --games 256 --workers 6 --parallel 192` to measure immediate and delayed batching. Each run records which simulator processes supplied each batch, then verifies that replaying this order reproduces the trajectories exactly. The OS determines live arrival order. This benchmark leaves the training and evaluation defaults unchanged.
- For PPO add `--ready-ms 0` to `train.py ppo` or `scale.py` to batch replies without waiting for slower workers. This requires at least two concurrent games and workers, with one group. The learner updates only after draining every game. The trainer writes `NAME.dispatch.jsonl` next to `NAME.pt` after each update. Scale pins its hash in each block's metrics and checks both parent generations when branching. For replay, reuse the source revision, input checkpoints, settings and hardware. Select a new output and replace `--ready-ms 0` with `--replay-dispatch PATH` on the `train.py ppo` command. Use `--deterministic` in both runs. The trainer rejects changes in PPO settings, input checkpoints, simulator configuration, deals, worker coverage or trajectory fingerprints before learning. It compares the resulting checkpoint bytes, including optimizer state, before publishing each update. Earlier rollout-only logs lack these checks. Evaluation and control generation always retain fixed worker groups.
- `--binary --registration-prefix` in `train.py ppo` or `scale.py` sends both registered lists once per training game with the full v2 TypeScript simulator. The model sees the same counts and row indices on every step. See the [transport comparison](study.md#sending-registered-deck-lists-once-per-game) for measurements.
- `--persistent` keeps simulator processes alive across PPO updates. Each rollout fully drains before the optimizer runs. Opponents, games, recurrent memory and policy RNG state are initialized anew for each rollout. `--groups 2` alternates two fixed sets of workers to overlap inference with simulation. Fixed grouping prevents OS arrival order from determining batches. The default of one worked better on short games.
- `--bucket` groups similarly sized history blocks inside shuffled windows and shuffles the resulting minibatches. It changes optimization order. `--bf16` enables CUDA bfloat16 autocast for both rollout and PPO. This changes the policy numerics. Monitor behavior KL, clipping, game lengths and transfer alongside throughput.
- `panel.py` keeps the Python process and simulator workers alive across all four evaluations. By default it stores fixed references under `controls/` next to the panel directory. Use `--control-cache .neural/controls` to share a location across experiments. `scale.py` shares one store across both learners and all checkpoints. Direct `train.py eval` accepts the same option for built-in development and confirmation suites.
- On first use, each opponent's baseline games run separately from the challenger. Repeat panels reuse **all** matching controls, including Hard playing both seats against the frozen network. A 48-deal panel always plays all 384 challenger games. It reuses up to 336 controls. Keys include the executable digest, code, deck generator, pool, ordered deal and seat assignments, seed, sampling, timing and batching. Deploying the same Bun binary into a different launch directory preserves its cache key when invoked as `bun`. A runtime change during a panel still invalidates the evaluation. Frozen controls also bind the opponent checkpoint digest, numeric settings, hardware and inference libraries. A different candidate or challenger temperature can use the same references. The cache verifies coverage, integrity and the live deck assignments. Confirmation always starts with a fresh random deal prefix and an independent cache namespace.
- The rule digest includes TypeScript under `heist/`, `puzzles/` and `story/`. The catalogue and match engine import card, setup and public history code there. A change in those trees invalidates both kinds of controls. Reproduce an older matched comparison from its original frozen tree.
- `--deterministic` asks PyTorch to require deterministic kernels for repeated runs on the same software and hardware. Keep batch sizes, worker partitions and groups fixed. This can be slower. `eval --sample --temperature .6` sharpens the challenger's choices while the frozen opponent always samples at 1. Compare development panels with `python -B bench/neural/curve.py .neural/second --against .neural/first`. Vary just the checkpoint or challenger temperature.
- `--ordinary-beliefs` leaves exercises out of the hidden-card loss. An optional `--progress .45 --progress-start 8192 --fade 9728` adds temporary actor credit for changes to the public point margin in ordinary games. It decays linearly by cumulative scheduled training games, evaluated at the start of each rollout. The win critic always uses the original outcome objective. The default weight is zero.

See the [second experiment and evaluation protocol](study.md) for the curriculum, hybrid pilot, development field and reserved confirmation tests.

Evaluation replaces one baseline pilot at a time on the same deals against the same opponent. By default both are Hard. Use `--sample` for stochastic play or omit it to examine greedy behavior. Use the same pool, parallelism, seed, deal prefix and start offset to repeat a comparison. The paired intervals use the sample deviation of per-deal win differences and are approximate. Small samples and related lists limit their interpretation.

The current panel logs include a control key and checksum for each opponent. The scorecard verifies the exported control outcomes against that checksum, including the seat assignments and deal indices. Legacy development logs remain available for analysis. A final verdict requires the newer isolated, verifiable controls. Keep the original JSONL and plan with each report.

## First experiment on an RTX 4090

These historical commands used trainer revision `3cadce02` and the engine at `8f060aa7`. For exact replication use that trainer, which sampled from a shared PyTorch random stream. The teacher-free branch starts without a checkpoint. Both branches see the same list rotation and opening shuffles during the first PPO iteration. The observation adapter shares Architect's seat-visible card tracking. It never asks Architect to select, grade or reward a move in pure self-play.

```sh
python -B bench/neural/collect.py .neural/teacher --games 9308 --workers 8 --seed foundation-1
python -B bench/neural/train.py fit .neural/teacher --batch 1024 --output .neural/foundation.pt
python -B bench/neural/train.py ppo --checkpoint .neural/foundation.pt --games 179 --deals improve-1 --parallel 96 --output .neural/selfplay.pt
python -B bench/neural/train.py ppo --opponent self --games 179 --deals improve-1 --parallel 96 --output .neural/scratch.pt
python -B bench/neural/train.py ppo --checkpoint .neural/scratch.pt --opponent self --games 64 --iterations 10 --lr 0.0001 --start 179 --deals improve-1 --output .neural/scratch-819.pt
python -B bench/neural/train.py eval --checkpoint .neural/selfplay.pt --games 58 --sample --opponent medium --baseline medium --deals swiss-probe
```

Evaluate the other checkpoints by replacing the checkpoint path in the last command. With `--baseline hard`, the same comparison also runs Hard against Medium on each opening.

Eight workers collected 2,423,644 prompts in 372 seconds, using about 10.6 GB on disk. Hard selected 535 of 563 non-identity cards through ordinary play or install actions. The training split contained all 613 designs and 2,072,848 decisions with multiple options. The validation split contained 465 complete deals. After one epoch the 5,152,773-parameter model gave the teacher's choice a highest score on 79.8% of 109,620 validation decisions with multiple options. Fitting took 216 seconds, peaking at 3,408 MiB allocated by PyTorch.

The first round of self-play generated 46,368 decisions with multiple options for the imitation branch and 25,025 for the random branch. Both finished all 179 deals. This matches the number of PPO games. The imitation branch had additional supervised experience and inherited optimizer state. Neither the number of choices nor total compute is matched.

Each pilot below played the same 58 Swiss openings against Medium in each seat with the prefix `swiss-probe`. The neural pilots sampled moves. Every game finished within the decision cap.

| Pilot | Corp wins | Runner wins |
| --- | ---: | ---: |
| Medium | 40 | 18 |
| Hard with both lists | 44 | 44 |
| Hard imitation only | 26 | 11 |
| Hard imitation then 179 self-play games | 13 | 11 |
| Random initialization then 179 self-play games | 4 | 2 |
| Random initialization then 819 self-play games | 5 | 2 |

The strongest neural result here came from imitation alone. Its Corp won 19 games by flatline and seven by points. The first PPO update lost ground on this sample, particularly on flatlines. The separate 819-game run used 121,086 decisions with multiple options and no teacher. One seed and this short training budget give little evidence about eventual strength. Keep the branches separate and use fresh deals for confirmation.

For a control, 580 Swiss deals with the same prefix gave Medium 344 Corp wins and 236 Runner wins against itself. Replacing one seat with Hard gave 415 Corp wins and 385 Runner wins against Medium. Withholding just the opponent list from Hard by passing `undefined` to `choose` reduced that to 393 and 312 wins. These are comparisons against a particular simulator opponent, with no human rating implied.

## PPO trajectory staging

`train.py ppo` and `scale.py` accept `--resident` to keep one frozen rollout's variable-length board, action and target tables on the learner device until its PPO updates finish. A new batch gathers only the selected recurrent blocks. Hidden labels occupy a separate table and enter only the training loss. The default still packs each minibatch on the host.

Run a paired benchmark from one lane with the same checkpoint and lagged opponent. For each batch size the benchmark resets weights, optimizer moments and minibatch order before every trial. It runs both methods once cold and twice warm. Timing includes preparation and both PPO epochs. It rejects mismatched metrics, parameters or optimizer hashes at the same batch size. Different batch sizes change the training algorithm. Compare their playing strength separately.

```powershell
python -B bench/neural/ppo_bench.py --checkpoint .neural/scale-b/scratch-032768.pt --past .neural/scale-b/scratch-030720.pt --runtime bun --games 256 --workers 8 --parallel 256 --batches 1024 2048
```

## Timing diagnostic

`timing.py` compares fixed policies on the four System Gateway pairings through the TS referee alone. It measures the impact of moving a policy trained with the standard timing settings to the manual simulator. Run it in a fresh directory with `--scratch` and `--imitation` pointing to full v2 checkpoints. `--deals 32` gives eight repetitions of each registration pair per opponent per seat. Each stage replays all candidate games against Medium, Guarded and Hard. The counts under `changes` give paired gains then losses against the preceding stage. The five stages are ordinary timing with expanded breaker plans, manual timing with those plans, manual timing with the engine menu, reduced player tensors and then locally resolved forced Continue prompts. The extra timing windows affect both players. This diagnostic uses a narrow deck pool and cannot establish general strength.

## Continuation comparisons

Use `scale.py --scratch-gae VALUE --imitation-gae VALUE` for a matched actor trace experiment. Both default to .8. The critic stays at .95. `--new-rival` permits a new evaluation opponent at a continuation boundary and binds both the parent and replacement identities. Keep that rival, all source, controls and training settings other than the selected treatment fixed across both arms. See [the study](study.md) for commands and measured results.

For development panels a challenger that explicitly exhausts 3,000 simulation steps receives no win. The denominator includes that game. Inspect `capped_nonwins` in the report for the affected indices and seats. The panel stops above 0.5% capped challenger games. Any missing winner without a recorded cap, any incomplete control or any unfinished confirmation game invalidates the panel.

## Manual PPO on mixed registrations

From `game/`, build the [Rust simulator](../rust/README.md) in release mode. Use compatible full v2 checkpoints and a separate frozen v2 opponent. Substitute local paths for the uppercase names.

```sh
python bench/neural/profile_trial.py .neural/profiles --native-transfer --runtime BUN --deals profiles-dev --games 144 --scratch SCRATCH --imitation IMITATION --past PAST
python bench/neural/native_trial.py .neural/native-a --runtime BUN --exe EXE --seed native-a --deals native-a-development --scratch SCRATCH --imitation IMITATION --past PAST
```

The first command measures the immediate change from full to compact 5 with forced Continue bypass on the **same manual** windows. The second changes the weights within compact 5. Its two lanes start with exact copies of the full model parameters, independent optimizers and no auxiliary prediction losses. Every round has 161 Standard and 271 varied pairs, covering all 613 playable designs in the current catalog. Both sides use that lane's current policy throughout each round. The Rust process gets the schedule while the network gets only seat-specific observations, both registered lists and the legal menu. Every voluntary timing action stays available. The simulator applies sole Continue actions without invoking the policy or updating its memory.

The default runs eight rounds per lane. Scratch uses a learning rate of 0.000003 and Imitation uses 0.000006. Use two PPO epochs per round, sequence length 16, batch size 1,024, entropy coefficient 0.003, KL penalty 0.2, BF16 and CUDA graphs. Keep the verified trajectory batch resident between epochs. Streaming TypeScript replay checks every game before each update. A disputed trajectory is replaced in its entirety and independently replayed. Any unresolved disagreement stops the update. Wall rates in `performance.json` include program startup, rollouts, reference checks, retries, training and saving, excluding the separate development panels.

Each lane faces Medium, Guarded, a frozen neural opponent and Hard from both seats before and after training on 144 matched development deals. All four panels share one set of isolated controls. Inspect `comparisons.json` for paired changes in wins and intervals. Use a new directory per invocation and a fixed source snapshot, as editing a dependency during evaluation invalidates that panel. For a preflight, add `--validate` to prepare and check both starting policies and the schedule without training. For a small CPU integration check add `--smoke --device cpu --iterations 2 --workers 2 --games 2 --parallel 2`. A smoke run only keeps the first and last pair in each training round.

The schedule can also be piped to a local workload file with `node --experimental-strip-types bench/rust/policy_probe.ts --seed native-a --rounds 8 --shards 1 --shard 0` using byte-preserving redirection. Use `--round 0` for a single registration round. Omit both round options to reproduce legacy seed assignments.

### Testing public Runner history

Add `--run-history` to `profile_trial.py` for a matched comparison of compact 5 and 6 with automatic sole Continue, identical full v2 parameters, unchanged opponents and manual timing. Add the same flag to `native_trial.py` to train with the new inputs. These flags also work in `native.py`, `timing.py`, `input_probe.py` and `distill.py`. For the single-policy commands specify `--forced-passes` separately where supported. The checkpoint's exact profile must match when resuming.

Compact 6 adds Runner-visible successes, per-server run history and age of observed installations. See [the native encoder](../rust/README.md#run-history-in-compact-6) for field definitions. This changes neither the legal menu nor the Corp encoding. At frozen weights, an unchanged Corp result on identical deals is a useful negative control. Once shared parameters have been trained again, both seats can change.

### Profiling the compact learner

For native self-play without auxiliary labels, PPO skips the unused belief prediction and label table. Inference still produces its usual outputs. With `native.py --resident --pack-readout`, the last action feed-forward layers and policy head process just the legal rows. This preserves every action including singleton menus, all recurrent steps and effect targets. Attention still sees its original batch shape. The opt-in packed layout changes floating point reduction order.

Use `python -B bench/neural/pack_bench.py .neural/native-b/scratch --iteration 2 --device cuda --repeat 2` from the game directory with the research Python, then repeat for Imitation. This collects one audited compact 5 batch and compares the old path, skipping unused beliefs and packing legal moves. The benchmark restores parameters, AdamW state, shuffle seed and rollout before each comparison. Timing includes staging and both epochs. It checks deterministic repeats within each arm and exact equality for skipping unused computations, and reports the largest parameter, optimizer and policy/value probe changes for packing. Use `--games 2 --device cpu --repeat 1` for a short integration test. No trained checkpoint is saved.

### Transferring Corp prompts

Use `profile_trial.py --corp-text` to compare compact 6 and 7 on fixed deals. Both omit automatic Continue from memory. Compact 7 includes the Runner history fields and adds four families of Corp prompts and action descriptions. The compact encoder derives these from information visible to the Corp. Check the unchanged Runner against identical opponents before retraining. The same flag selects the new profile in `native_trial.py`, `native.py`, `timing.py`, `distill.py` and `input_probe.py`. The model still takes both registered decks. A complete two-round CPU smoke run can use the native trial command above with `--corp-text --smoke --device cpu --iterations 2 --workers 2 --games 2 --parallel 2`.

Use `--access-links` for the independent compact 8 experiment. It starts from compact 6, retains the access row and links basic Runner access actions to a matching face already visible on the board. It cannot be combined with `--corp-text`. In the frozen comparison only the challenger changes inputs. The reference pilots, lists, manual timing and deal schedule stay fixed. Omit the Imitation training checkpoint. Past is a separate frozen evaluation rival.

```sh
python -B bench/neural/profile_trial.py .neural/access-a136 --access-links --scratch .neural/long-f/scratch-245760.pt --past .neural/long-d/imitation-049152.pt --runtime bun --deals access-a136-dev --games 48 --workers 6 --parallel 96
python -B bench/neural/native_trial.py .neural/links-smoke-136 --access-links --adapt scratch --scratch .neural/long-f/scratch-245760.pt --past .neural/long-d/imitation-049152.pt --exe EXE --runtime bun --persistent-audit --packed-rollout --defer-hashes --seed access-smoke-136 --deals access-smoke-136-dev --workers 2 --threads 2 --iterations 2 --smoke --games 2 --parallel 4 --device cpu
```

`native.py` and `input_probe.py` accept the same profile flag. On recorded decisions, compare the actual compact 8 encoder to compact 6 in separate runs, using the `compact` group of the recurrent diagnostic in E134. The `access_links` restoration group in E135 is a broader counterfactual that copies reference addresses. It cannot substitute for running the encoder.

To isolate explicit history in the compact 8-pass pilot, run a development
panel twice with the same frozen weights. The example uses the evaluation
copy from the access experiment above. Set CUDA_VISIBLE_DEVICES to -1
and both OMP_NUM_THREADS and MKL_NUM_THREADS to 2 for the E155 CPU pilot.

```sh
python -B bench/neural/panel.py .neural/pass-facts-e155/skip --checkpoint .neural/access-a136/scratch-v8-pass.pt --past .neural/long-d/imitation-049152.pt --games 48 --workers 8 --parallel 96 --runtime bun --control-cache .neural/pass-facts-e155/controls --deals pass-facts-a155-dev --temperature 0.6 --sample --manual --binary --profile --headless --deterministic --compact
python -B bench/neural/panel.py .neural/pass-facts-e155/explicit --checkpoint .neural/access-a136/scratch-v8-pass.pt --past .neural/long-d/imitation-049152.pt --games 48 --workers 8 --parallel 96 --runtime bun --control-cache .neural/pass-facts-e155/controls --deals pass-facts-a155-dev --temperature 0.6 --sample --manual --binary --profile --headless --deterministic --compact --pass-facts
python -B bench/neural/curve.py .neural/pass-facts-e155/explicit --against .neural/pass-facts-e155/skip
```

Both arms omit the neural call on a sole Continue. With `--pass-facts`,
the TypeScript challenger still computes that seat's compact observation,
updates its public run record and retains the selected action for its
next decision. The GRU sees no extra steps. Past still uses every prompt
with full v2. The switch only reaches isolated challenger games. All
four control groups remain reusable across the two arms. The flag is
limited to cached development evaluation. Do not assume this study
establishes a speedup for native training.

To isolate the server named by a single public run quote, use the
same CPU settings as above. With compact 8 or 8-pass the optional
`--runner-destinations` panel flag restores missing server addresses
and coordinates on the current Runner play or ability. Keep the
chosen row in its original form for subsequent action history.
The model still selects the move. Existing targets take precedence.
Use revision `908542b9` for the original E183 and E184 studies.
The subsequent E187 diagnostic also accepts a single quoted
server on a dynamic resource action.
The flag is restricted to cached manual development evaluation
without pass facts, run audits or search. Leave the compact training
profile and the opponent untouched.

```sh
python -B bench/neural/panel.py .neural/destinations-e183/base --checkpoint .neural/access-a136/scratch-v8-pass.pt --past .neural/long-d/imitation-049152.pt --games 144 --workers 8 --parallel 96 --runtime bun --control-cache .neural/destinations-e183/controls --deals destinations-a183-dev --temperature 0.6 --sample --manual --binary --profile --headless --deterministic --compact
python -B bench/neural/panel.py .neural/destinations-e183/runner --checkpoint .neural/access-a136/scratch-v8-pass.pt --past .neural/long-d/imitation-049152.pt --games 144 --workers 8 --parallel 96 --runtime bun --control-cache .neural/destinations-e183/controls --deals destinations-a183-dev --temperature 0.6 --sample --manual --binary --profile --headless --deterministic --compact --runner-destinations
python -B bench/neural/curve.py .neural/destinations-e183/runner --against .neural/destinations-e183/base --families
```

For a fresh frozen-policy coverage run, follow [E141](study.md#e141--first-pass-coverage-with-the-frozen-access-profile). `native_coverage.py` accepts `--scratch-only` in place of the second checkpoint and checks the full registration pool per rotation. Specify a full path to the runtime binary. The script measures first-pass Rust stops and disputes separately from final audited completions and refuses optimizer updates.

After a rule correction, check accepted replacement games with [recoveries.ts](../rust/README.md#replaying-recovered-games). Always keep the original training record and its binary. A later match on the corrected engine does not retroactively change the measured training rate or how often the original run needed a retry.

### Replay all accepted manual games

Use `python -B bench/neural/native_replay.py --exe EXE .neural/native-b/scratch .neural/native-b/imitation` with the research Python. This uses the compact training protocol and saved final move indices without a GPU. For every game compare the digest of projected rows and actions, winner, step count and skipped passes against the original TypeScript audit. The report distinguishes an explicit native refusal, changed evidence and a regression outside the original replacement set. The process fails on missing evidence or any game that cannot be reproduced exactly. It does not change the training run. Rerun the expanded check with `recoveries.ts` for independent rule and menu validation.

### Separating Runner history features

Run `python -B bench/neural/history_split.py run .neural/history-split-a --scratch SCRATCH --imitation IMITATION --past PAST --runtime BUN --device cpu --workers 3 --parallel 72` from `game/` on a stable source tree. Use `history_split.py summary .neural/history-split-a` with optional `--json` after all nine panels have finished. Each uses the same 144 fresh development openings against Medium, Guarded, Past and Hard. The separate Hard Runner reference is played once and reused across all eight candidate panels. All four arms use frozen weights, manual timing and automatic sole Continue.

* Compact 5 omits both added features. Compact 6 retains both.
* One intermediate arm retains only observed installation age. The other retains only per-turn and per-server run history. Both remove fields before inference. No rule, menu, deal or action label changes.
* Inspect gains across the first three opponents, then Hard separately. Summaries include wins, points losses, flatlines and caps, plus public run diagnostics. The unit for paired intervals is an opening, with opponents grouped. Treat caps as nonwins and resolve any caps before drawing conclusions. The exploratory split by two damage threats in the registered Corp deck never conditions a move.

### Distilling a later checkpoint

To adapt to manual timing and the compact inputs, start from a full v2 checkpoint in each lineage and use only its own initial compact self-play. For the first mixed round of native-b, run the first command per lane. Set LANE to `scratch` and `imitation` in turn. Use a stable copy of the source code. Select CPU for the evaluation by setting `CUDA_VISIBLE_DEVICES=-1` before starting Python.

```sh
python -B bench/neural/distill.py .neural/native-b/LANE .neural/distill-b/LANE --checkpoint .neural/long-e/LANE-131072.pt --audited-initial --forced-passes --captions --games 432 --validation 72 --spread-validation --epochs 2 --deals 0 --runtime bun
python -B bench/neural/distill_trial.py .neural/distill-b .neural/distill-eval --scratch .neural/long-e/scratch-131072.pt --imitation .neural/long-e/imitation-131072.pt --past .neural/long-d/imitation-049152.pt --deals distill-b-development --games 144 --workers 3 --parallel 72 --runtime bun
```

The optional admission check binds the native trial manifest, logged first round, workload, source checkpoint, exact compact parameters and all accepted choices. It independently replays the whole round in TypeScript before loading paired observations, even for a shorter fit. The original trial records are trusted. Replacing the entire archive including those records is outside the check. Later rounds already reflect another update and cannot enter. Fit each branch separately with its own frozen policy. The full policy sees automatic passes, the compact student skips only a sole Continue. One deal in each block of six is reserved for validation with both seats kept together. No teacher from the other branch or results against external opponents enter training.

In the evaluation, each lane plays full, compact with unmodified parameters and compact after fitting. All three face the same four policies, with both seats and all matched controls. Compare student to direct transfer for the effect of fitting. Compare student to full for the cost of adopting the compact representation and skipping sole passes. Both differences include changes to recurrent state during play.

### Measuring competition between seats

```sh
python -B bench/neural/seat_grad.py .neural/native-b/scratch .neural/native-b/imitation --games 96 --split-seed 17 --runtime bun
```

This reconstructs behavior probabilities, values and memory in CPU FP32 at the frozen initial parameters on accepted actions. The original rollout used BF16 and did not save those activations. The measured gradients are for the shared layers before clipping or optimizer updates. Each of two disjoint halves contains whole games. Compare cross-seat cosines between halves with the two within-seat cosines. Gradients from opposite seats on the same game share an outcome with opposite sign. A negative cosine on that pairing alone is weak evidence for training separate players. The loss and denominator conventions follow compact PPO without belief targets.

### Testing row indexing in PPO

Run `python -B bench/neural/index_bench.py .neural/native-b/scratch --iteration 2 --device cuda --repeat 2`. Optionally add `--profile-batches 8` to profile separate replays. The default arms compare row indexing on host and server links, action pointers, or both with the existing expanded indices. They disable unused beliefs and keep a dense action readout. Check training metrics, parameter and optimizer hashes and FP32 probe differences alongside warm wall times. Use `--require-exact` for strict equality after running all arms. Normal training and inference retain their existing implementation.

For a breakdown of the padded learner, use
[the two-pass PPO clock](study.md#e217--where-the-padded-learner-spends-time).
The clock measures elapsed time on the training stream. On a separate
replay, `--profile-batches` ranks self time attributed to CPU operators
(`cpu` and `device`) separately from raw device events (`cuda_events`).
Do not add the two device estimates. Check `timeline.status` before using
its CUDA busy fraction. A missing trace is no evidence of idle hardware.

### Checking rollout packing during training

For a matched comparison of live sampled rollouts, start the two policies from the same full checkpoints used for a native trial.

```sh
python -B bench/neural/native_trial.py .neural/native-c --exe EXE --runtime BUN --seed native-c --deals native-c-development --scratch SCRATCH --imitation IMITATION --past PAST --packed-rollout --compare-dense 2
```

`--packed-rollout` enables compact 5–7 manual self-play with one pinned int16 transfer and one history table per invocation. CPU smoke tests use ordinary host memory. Each TypeScript recovery starts both seats again with fresh local storage and the original deal seeds. The player still receives only visible fields. Sampling, the probability readback and the PPO optimizer are unchanged. This is independent of the experimental `--pack-readout` learner option.

`--compare-dense N` repeats the first N updates separately using the original staging implementation. Scratch runs the dense comparison first, Imitation second. The run requires matching schedules, decisions, terminal audit evidence, behavior inputs and saved checkpoints including optimizer state. The normal learner continues through all scheduled iterations. No training data crosses between learners or repeated arms. The per-iteration log measures rollout through audit, credit and hashing, staging, synchronized epochs and saving. Use `performance.json` to include worker startup in the packed training wall time. The dense comparison and evaluation are timed separately.

To test CPU overlap independently, replace `--compare-dense 2` with `--defer-hashes --compare-packed 2`. The control still uses the packed path. The experimental driver retains the immutable wire rows for one frame and hashes them after launching inference. It also makes the private training copies then. `overlap_work_s` is CPU time measured with a wall clock inside the inference interval. It does not count as additional time or guaranteed savings. The driver drains any remaining hashes before appending a single action. Every primary and recovery game must pass the same TypeScript audit.

To isolate the readback, run `--packed-rollout --defer-hashes --pinned-readback --compare-blocking 2`. Both arms retain checksums, audit, seat-local generators, optimizer steps and referee recoveries. The treatment starts the device copy before computing these checksums and collecting the already scheduled random draws. It waits for a CUDA event before inspecting a score. Each trajectory keeps a private copy because the next frame reuses the pinned buffer. `readback_wait_s` measures only the wait after the CPU work. Include the final host copy and all training stages in wall comparisons. CPU runs check data flow only.

### Frozen queue benchmark

From `game/`, run each mode on the two native-b directories with the research Python. Queue depth is the number of games available for refill. Slots are the maximum simultaneous games in each simulator. If slots exceed queue depth the effective cap is the queue depth. Equivalent configurations run once. All games in the requested prefix are used for every setting. For example, with 864 games, depth 432 uses two complete consecutive queues.

```sh
python -B bench/neural/native_queue.py .neural/native-b/scratch --exe EXE --modes forecast
python -B bench/neural/native_queue.py .neural/native-b/scratch --exe EXE --runtime bun --device cuda --games 864 --depths 432 864 --slots 384 --threads 6 --cohorts 1 2 --modes sim ceiling dense packed --repeat 1 --frames 48
python -B bench/neural/native_queue.py .neural/native-b/imitation --exe EXE --runtime bun --device cuda --depths 1728 --slots 512 --threads 6 --cohorts 2 --modes packed --timeline .neural/integrated.json
```

* `forecast` computes the batch-size histogram solely from accepted action counts. Defaults are depths 432, 864, 1,728 and 3,456 with 384, 512 and 1,024 requested slots. This predicts call counts, never elapsed time.
* `sim` runs the Rust stream, pipe, decoding, hashing and archived replies without inference. `ceiling` uses a separate pass to sample whole frames across the dispatch width distribution. Compare sample and population mean rows for representativeness. The measured `rows_s` uses the actual sample. The estimate `estimated_rows_s` uses the population mean rows and the timed sample's frame rate. It measures staged inference with zero incoming memory, including the GRU and graph buffer copies. Warm CUDA events exclude observation packing, host transfers, sampling and simulation. CPU mode is an FP32 integration check.
* `dense` uses the original full-width input transfer and separate histories. `packed` sends one int16 frame from a reusable pinned buffer and maintains a table of recurrent states on the device. Both use the frozen initial checkpoint throughout. Scores return to the host at each step. In a two-cohort comparison each simulator gets half the Rust threads and the same slot limit. Alternate queues in a fixed order so one simulator can advance during the other forward pass. This changes the number of games in flight. It preserves the individual batches and requires exact prediction hashes at the same queue depth and width.
* Use `--modes packed pipeline --cohorts 1 2` on 864 games with depth 432 to test staged readback and overlap. Start a different independent cohort before waiting on the prior copy. Keep at most two frames outstanding on one stream. Close each simulator's previous turn before reading its next request. Each cohort owns a separate staging buffer and history table. `submit_s` includes graph launches and readback submission. `wait_copy_s` includes the residual wait and producing the retained host arrays. Neither measures total GPU busy time. The single-cohort arm exercises asynchronous copies without the additional simulation overlap.
* Separately compare `--modes packed lean` on CUDA. This skips the unused auxiliary head and precomputes the card embeddings for the frozen inference policy. All shapes share a stable device address. Invalidate the table at the start of every rollout. Updates to the source tensors must refresh existing graphs. Never replace their storage, device or precision. This switch only affects frozen benchmarks. Both experiments require identical values and legal logits within the same shape schedule.
* Each timed integrated pass includes launching and draining the simulator, visible-row validation, inference and sending the recorded choices. The graph cache is shared. `first_trial` (also called `cold` in older logs) means the first repetition of that configuration. Check `captured_before` and `captured` for new graph captures. Report every pass and use repeated warm comparisons in both orders. Compare canonical logits and values by original game and decision after timing. Changed batch shapes can change the scores. Every action, legal menu input, winner, pass count and step count must match the stored TypeScript evidence regardless of the predictions. The benchmark never trains on replay, samples new moves, measures strength or merges optimizer updates.
* `rows_s` includes eligible singletons. `decisions_s` counts only menus with alternatives. Optional psutil measurements give a lower bound on process CPU core usage, excluding final shutdown. `--timeline` requests a separate profiled replay for one configuration and a new Chrome trace path. Keep traces under the ignored output directory. Run `python -B bench/neural/timeline.py .neural/integrated.json` to summarize the active profiler windows. Overlapping streams contribute once to busy time. Idle gaps are specific to the recorded workload. Missing device events are flagged and cannot establish GPU idleness. Do not extrapolate a new GPU's end-to-end throughput from the staged rate alone.

### Can one move change the result?

Use the research Python and archived full v2 policies from a single lineage. Repeat the following pair of commands with Imitation weights and a new output path.

```sh
python -B bench/neural/twin_collect.py .neural/twin-a-scratch.npz --runtime BUN --checkpoint .neural/long-e/scratch-131072.pt --past .neural/long-e/scratch-129024.pt .neural/long-e/scratch-114688.pt --deals twin-a-training --pairs 1024 --parallel 128 --workers 2 --device cpu
python -B bench/neural/twin_rank.py .neural/twin-a-scratch.npz
```

The collector uses the varied training pool in the TypeScript engine. It checks both seat histories and all sampled moves through the first legal main decision on a prespecified turn. Both games consume the same policy draw. The second game receives an independent alternative drawn from an equal mixture of the original distribution and a uniform choice of legal action kind followed by a uniform legal move of that kind. This preserves both seats' random streams. It does not guarantee that the same random event occurs after the fork. Each pair supplies at most one example. Never import these interventions as ordinary PPO games.

The ranker gets only the final action features available to the acting seat and the policy score difference. It predicts the difference in final wins between the two variants. Each test pair excludes the corresponding Corp and Runner identity combination and the opposing checkpoint from fitting. Individual identities and the frozen candidate may recur. The primary change is relative to choosing the higher policy logit between the two moves. `fit_vs_sampled` and `policy_vs_sampled` also report results against the first draw that the unchanged policy would have made. Only a switch that changes the winner contributes a gain or loss. All three paired rates use every scheduled pair as the denominator. The experiment retains every scheduled pair, including unchanged choices, ties and missed decisions. A positive result calls for fresh full-game evaluation before any policy change.

### Allocation by training time

From `game/`, use the same local research interpreter and immutable trainer source. The CLI below prints the plan. Remove `--preview` to launch once on a free GPU with the original inputs and no existing output directories.

```sh
python -B bench/neural/allocation.py .neural --runtime BUN --trainer .neural/long-f-source/bench/neural/scale.py --preview
python -B bench/neural/lr_study.py .neural/imitation-rate-a-2 .neural/imitation-rate-a-6 .neural/imitation-rate-a-12 .neural/imitation-rate-b-2 .neural/imitation-rate-b-6 .neural/imitation-rate-b-12 --json
```

* Continue Scratch from Long-e at 131,072 with `--ready-ms 0` and recorded dispatch. Restore its own lagged opponents and optimizer. Open a new development panel every 16,384 games. After 65,536 additional games, estimate the cost of the next 16,384 from observed seconds per game. Add that interval if it is expected to bring the ratio closer to four Scratch training seconds per Imitation second. Cap this window at 131,072 extra Scratch games. `long-f/allocation.json` records actual seconds and share. One-lane curves show just the scheduled learner. The plan can still include future milestones beyond the time cutoff.
* Use two independent deal prefixes for Imitation. Within each, run three 4,096-game forks from Long-e's identical model and optimizer. The scale labels 2, 6 and 12 are multipliers of the original schedule. Relative to Long-e they give the current rate, three times it and six times it. Keep synchronous workers for these comparisons. Preserve each first rollout, every training assignment and the same untrained reference panel. The lagged training opponents are Imitation at 129,024 and 131,072. The separate frozen 49,152 opponent stays in evaluation.
* Use the trainer's elapsed seconds per block, including rollouts, PPO and saves. Exclude launch overhead outside the trainer's timer and all evaluation time. The target share covers this training allocation alone. The two repeats change the deal streams while retaining the original random initialization and optimizer history. Check the rate against the saved optimizer, report KL and clipping by block, and compare per-seat gains on Medium, Guarded and Past with Hard separate. Use the screen only to decide whether to investigate longer training at a higher rate. Keep the Imitation checkpoints for evaluation regardless of the result.

### Changing training deck contexts

Run `node --experimental-strip-types bench/neural/registration_audit.ts --rounds 6` to measure distinct lists, overlap with presets and the number of combinations for each design. Add `--details` for per-design counts. This examines the varied rotation, including designs outside Standard.

For a finished compact 6 native trial, use `python -B bench/neural/native_exchange.py BASELINE NEW_DIRECTORY --lane scratch --driver ORIGINAL_SOURCE/bench/neural --name exchange-a`. Use a fresh directory and `--prepare-only` to check the schedule without training. Keep the trainer, Rust executable, both open lists, checkpoint ancestry and development control pool tied to that trial. The intervention changes only the open training lists by exchanging whole playsets of the same size and role. The generator checks legality and holds back exact Swiss lists and reserved evaluation families. The Python reader separately checks the per-round and per-deck counts, metadata and protected lists. The original trainer must verify every trajectory before updating. Compare the paired wins per seat. Wall times have different process startup boundaries.

### Failed native prefixes

A failed provisional rollout can leave `NNNN.failed.json` with unverified action indices only. To inspect one deal from it or a disputed transcript, run `node --experimental-strip-types bench/rust/policy_probe.ts --workload NNNN.json --choices NNNN.failed.json --deal INDEX --prefix-steps COUNT`. The count includes forced timing passes. A shortened record supports diagnostics only. The ordinary replay and training gates still require the complete terminal transcription.

### Matching the GPU profile to the queue

Use a single queue configuration with `native_queue.py --timeline TRACE.json --timeline-spread`. Select `--modes packed` for blocking readback or `--modes packed pipeline --cohorts 2` for the pipelined comparison. Each trace has eight consecutive submissions. The first begins at frame 6, the middle is halfway to the drain sample, and the last ends just before the first wave falls below one sixteenth of peak occupancy. A run with no such crossing uses its last eight frames. Widths and zero-based frame indices accompany each result. The staged traces use the same rows with zeroed history, separate warmup, CUDA-event timing and a single final synchronization. Timing samples exclude trace export.

Analyze either file with `python -B bench/neural/timeline.py TRACE.json`. Idle means no recorded work on the measured GPU in this process. Associate gaps with the concurrent host phase, leaving unmatched time explicit. Receive includes decoding and validation, hash includes dispatch bookkeeping, pack includes history gather and upload, submit includes model execution and wait includes score readback. A pipelined frame can retire an earlier submission. Copy rates count complete transfer bytes per active second in the named direction. Neither saturation nor achieved kernel memory bandwidth follows from these rates alone. Keep separate wall-time trials for throughput.

### PPO shape and staging checks

* Use `python -B bench/neural/ppo_shapes.py .neural/native-b/scratch --exe EXE` with a binary that matches **all** accepted transcripts. Repeat for Imitation. This CPU replay checks the actual shuffle and minibatch allocations. It estimates reuse and excess padding for fixed graph shapes without running CUDA.
* Use `python -B bench/neural/host_bench.py .neural/native-c2/scratch --iteration 0 --games 32 --exe EXE --repeat 4` to compare CPU packing on a verified subset. It uses placeholder recurrent states and action probabilities for measuring memory layout only. For actual updates `pack_bench.py` now derives the compact 5, 6 or 7 profile from the archived run and refuses inconsistent flags.
* Only a trainer requesting failure capture writes unverified indices. Offline verification leaves the source directory unchanged even on an invalid archived move.

### PPO update comparisons on the same data

Use the research Python from `game/` with a compatible release executable and the local Bun path. Repeat each command with the other lane. These commands collect and audit a fresh subset before cloning the initial weights and optimizer. They never write trained weights.

```sh
python -B bench/neural/ppo_graph.py .neural/native-c2/scratch --games 128 --device cuda --slots 3 --exe EXE --runtime BUN --repeat 1
python -B bench/neural/index_bench.py .neural/native-c2/scratch --games 128 --device cuda --arms embedding select --epochs 1 --profile-batches 8 --exe EXE --runtime BUN --repeat 1
```

* The first command replays identical PPO batches with their original shapes, with board and menu padding rounded to multiples of 16 and 8, and with graph replay at those same rounded shapes. All arms handle the remaining shapes and partial batches with the original update. The comparison times setup separately from the replay loop, which includes gathering, refreshing static inputs, clipping, nonfinite checks and AdamW. Graph replay must reproduce every padded minibatch metric, the final weight and optimizer digest and a fixed FP32 probe. Padding alone may change these. The catalogue is fitted to this batch for timing. Use `ppo_shapes.py` for prospective coverage.
* The second command isolates retrieval of design vectors for board rows and actions with `embedding` and `index_select`. The existing `members`, `lookup` and `both` variants target links between rows. All retain gradients through hidden-design index zero. The default training path is unchanged.
* For a CPU check run the graph command with `--device cpu --games 12 --epochs 2 --slots 2`. It compares the two eager paths. Run `test_ppo_graph.py` via unittest discovery on CUDA to exercise two captured shapes, an ordinary tail and reused shapes after the optimizer changes the weights.

### Legal move packing during PPO

To reproduce [E121](study.md#e121--legal-move-packing), run each recorded
iteration with its own verified starting weights and AdamW state.

```sh
python -B bench/neural/index_bench.py .neural/native-c2/scratch --iteration 0 --exe EXE --runtime BUN --device cuda --epochs 2 --repeat 2 --audit-workers 12 --arms padding readout-padding moves-padding
```

Repeat with `--iteration 1`. The benchmark always includes dense. Compare
against `padding` to isolate skipping invalid slots in the final action
readout (`readout-padding`) and in both move encoding and readout
(`moves-padding`). Use `readout` and `moves` to disable catalogue padding.
The learner takes the real menu lengths from the host, retains forced
actions and repeated sequence tails, and restores the original positions
before attention. The two counts cover all batches across all epochs.
`omitted_readout_rows` counts invalid slots, never discarded legal moves.
Check the warm setup and update times separately. Different matrix sizes
can change reduction order. Record numerical drift even if the rounded
training metrics match.

### PPO catalogue padding

Add `--catalogue-padding` to `native.py` with positive `--epochs` to
spread padded board and menu lookups across 128 detached copies of
catalogue row zero. Only a zero zone or action kind marks padding.
A hidden card in a live slot still trains row zero. Batch shapes stay
unchanged. Rollouts, recovery and updates that compute belief outputs
keep dense lookup. Dense is the default. Choose at most one of
`--catalogue-padding` and `--catalogue-embedding` and keep the same
setting on resume.

To reproduce [Index B](study.md#e112--ppo-catalogue-padding), repeat
for Imitation with the same executable and runtime. The timer covers
staging and two epochs on one audited rollout per lane.

```sh
python -B bench/neural/index_bench.py .neural/native-c2/scratch --exe EXE --runtime BUN --device cuda --games 128 --epochs 2 --repeat 2 --audit-workers 8 --arms padding shared shared-padding embedding shared-embedding
```

### Frozen opponent scoring test

Use `python -B bench/neural/score_pace.py .neural/score-pace-a-scratch.json --lane scratch --deals score-pace-a --pairs 432 --parallel 64 --workers 2 --runtime BUN` and repeat with the Imitation lane and a separate output. The CPU test uses full observations and selective timing. It checks the frozen checkpoint hashes and ancestry under `.neural/long-e`. Each pair shares a deal and per-seat random streams. Inputs and recurrent memories must agree until the first differing Corp action. The two branches then continue independently. Use `--temperature 1` for an identical-policy control.

The simulator records the points ledger only for terminal analysis. Scores can decrease on forfeits and stay at final values for early finishes. Each scheduled opening counts once, including identical games. Incomplete games invalidate the run. Intervals describe paired variation across openings only. The diagnostic writes no weights.

### Measuring compact observation packing

Build a local, disposable library from the game directory and run on a complete, audited workload. On Linux use `libframe_pack.so` for the library filename.

```sh
rustc --edition 2024 --crate-type cdylib -O -C codegen-units=1 --out-dir .neural bench/rust/frame_pack.rs
export FRAME_PACK_LIBRARY=.neural/frame_pack.dll
python -B -m unittest discover -s bench/neural -p test_frame_pack.py
python -B bench/neural/frame_pack.py .neural/native-c2/scratch/0000.json --exe EXE --library "$FRAME_PACK_LIBRARY" --repeats 21
```

Only load a trusted build. This CPU benchmark samples frames by batch size from verified fixed-action replays, checks every staged byte, history address and tensor against `Forward._pack`, then alternates the timing order. Rust consumes the original binary body with an explicit mapping from local to original game numbers. The staging buffer contains per-seat history addresses and padded visible features. All views expire on the next call. The learner still uses its original packer.

### Matching compact students with and without run history

Use the same accepted first native-c2 round and the same full ancestor to fit each student in a lane. Give each job a new directory. The following commands run on CPU.

```sh
for lane in scratch imitation
do
  python -B bench/neural/distill.py .neural/native-c2/$lane .neural/distill-history-v6/$lane --checkpoint .neural/long-e/$lane-131072.pt --audited-initial --forced-passes --run-history --games 432 --validation 72 --spread-validation --epochs 2 --deals 0 --runtime BUN
  python -B bench/neural/distill.py .neural/native-c2/$lane .neural/distill-history-v5/$lane --checkpoint .neural/long-e/$lane-131072.pt --audited-initial --forced-passes --captions --games 432 --validation 72 --spread-validation --epochs 2 --deals 0 --runtime BUN
done
python -B bench/neural/distill_trial.py .neural/distill-history-v6 .neural/distill-history-eval --without-history .neural/distill-history-v5 --scratch .neural/long-e/scratch-131072.pt --imitation .neural/long-e/imitation-131072.pt --past .neural/long-d/imitation-049152.pt --deals distill-history-development --games 144 --workers 3 --parallel 72 --runtime BUN
```

The comparison requires matching schedule, experiment, parent game count, source observation profile, training simulator fingerprint, PyTorch version, split and fit parameters. Within each lane both variants must also use exactly the same action archive, including its recovered games. The fit checks the simulator again before saving. Freeze the source directory and runtime throughout. The evaluator holds ten panels on one development suite with one set of controls. It compares direct copies, students and full ancestors separately.

### Training against a sharper frozen Corp

Use `--past-corp-temperature 0.6` in `train.py ppo` or `scale.py` to sharpen a frozen Corp opponent during training. The default is 1. The option requires sampled play against a separate opponent and excludes the other opponent styles. It leaves the frozen Runner, learner action probabilities, validation and all controls unchanged.

For the paired Scratch comparison, run `scale.py` twice with the same source, control directory, seed and development deals. Use `--lane scratch --from-run .neural/long-e --at 131072 --total 135168 --games 1024 --deals pace-a`. Include the nondefault temperature only in the second invocation and use `--initial-panels` from the first. Compare the two output directories with `fork_curve.py`. With two 2,048-game blocks both arms can face exactly the same frozen weights at 129,024 and 131,072. The comparison checks both opponent hashes and the recorded per-rollout settings. Actual sampled moves can differ immediately.

### Integrated Rust packing and hardware counters

After building the local frame library above, compare the two packers on the same deals. Replace EXE with the audited simulator and BUN with the local runtime. Repeat each command with the other lane.

```sh
python -B bench/neural/native_queue.py .neural/native-b/scratch --exe EXE --runtime BUN --device cuda --games 864 --depths 432 --slots 384 --threads 6 --cohorts 2 --modes packed rust --frame-library "$FRAME_PACK_LIBRARY" --repeat 2
python -B bench/neural/native_queue.py .neural/native-b/scratch --exe EXE --runtime BUN --device cuda --games 432 --depths 432 --slots 384 --threads 6 --modes packed --repeat 0 --nvtx --timeline-spread
python -B bench/neural/index_bench.py .neural/native-c2/scratch --exe EXE --runtime BUN --device cuda --games 128 --epochs 1 --nvtx-update dense
```

The Rust arm keeps each validated wire frame until send and writes the padded int16 matrix into a reusable host buffer. It uses blocking score readback. Compare the packer digest, per-deal input hashes, dispatch, score agreement, warm elapsed time and peak memory. Neither packer changes live training in this comparison.

Prefix the second or third command with `ncu --replay-mode app-range --nvtx --nvtx-include trace7-play-0/ --clock-control none --cache-control none --metrics gpu__time_duration.sum,sm__throughput.avg.pct_of_peak_sustained_elapsed,dram__throughput.avg.pct_of_peak_sustained_elapsed` on a machine with performance counter access. Change the filter to the desired range. Profile in a separate process outside the timed trials.

- `trace7-play-0/` through `trace7-play-2/` enclose eight synchronous rollout calls each at the same initial, middle and draining positions used for timeline export. The full replay must match the original score and dispatch hashes.
- `trace7-staged-0/` through `trace7-staged-2/` use the matching inputs already on the GPU with incoming memory zeroed. Each range synchronizes once at the end.
- `trace7-update/` encloses the fourth PPO minibatch including gather, backward, clipping and AdamW. The two passes start from identical weights, moments and block order. The marked pass must reproduce all epoch metrics and the final model and optimizer digest.

Do not combine the external profiler with PyTorch tracing. Counter samples cover the selected work only. Measure wall time separately over a complete unprofiled trial.

### Terminal outcome in the critic

For the matched Scratch forks start from the 131,072-game anchor. Use identical source, optimizer, seed, registered pairs, frozen opponents and development controls. Pass `--terminal-mix 0` on the control and `--terminal-mix .15` plus `--initial-panels CONTROL` on the treatment. With the [Archive-a common arguments](study.md#how-old-should-the-training-opponent-be), change the endpoint to 135168, deal name to terminal-a and control directory to .neural/terminal-a-controls. Add `--lane scratch`. Omit the archive lag. Compare using `python -B bench/neural/fork_curve.py CONTROL TREATMENT`.

Only complete ordinary-game critic targets change. Blend the result once after computing the original lambda returns and actor advantages. Exercises keep their original targets. Do not combine with point shaping. The zero arm collects the same diagnostics while leaving the targets untouched. Omitting the flag preserves previous runs. Each credited sequence retains its own deciding seat. The report checks identical first-rollout hashes, actor advantages and initial forecast diagnostics. The `scripted` rows combine Medium and Guarded on each deal. Also examine the frozen network and Hard independently.

### Numerical drift after a faster training update

```sh
python -B bench/neural/catalogue_probe.py .neural/native-c2/scratch --device cuda --exe EXE --runtime BUN --audit-workers 8 --games 128 --holdout 32 --epochs 1 --repeat 2
```

Repeat on Imitation. Compare dense indexing with embedding lookup on the computed catalogue using the same rollout, initial weights, optimizer and ordered PPO batches. Each method must reproduce its own updates exactly. Score the resulting models and the anchor on a second audited set of fixed histories with a fresh seed and no identical registration in the fit set or repeated within the probe. Each network advances its own recurrent state. The comparison uses FP32 at unit temperature, with KL from reference to candidate, top-action changes inside and outside a one-point probability margin, and value drift by seat. This tests sensitivity on the same positions. Use live development matches to evaluate playing strength.

For the multi-update comparison run the following from a fixed source tree. Use the ordinary release simulator. Replace `EXE`, `PARENT` and `PAST` with the release, a full teacher-free checkpoint and the reserved full development opponent. Repeat in a separate directory with `--catalogue imitation --imitation PARENT` and its own full parent. Keep the same schedules and shared control cache.

```sh
python -B bench/neural/native_trial.py .neural/catalogue-c-scratch --catalogue scratch --scratch PARENT --past PAST --exe EXE --runtime bun --persistent-audit --packed-rollout --defer-hashes --run-history --seed catalogue-c --deals catalogue-c-dev --control-cache .neural/catalogue-c-controls --workers 12 --threads 6 --iterations 4 --slots 384 --games 144 --parallel 144
```

`--catalogue` compares dense and embedding updates. Adding `--persistent-audit` also runs a mirror of each using persistent TypeScript processes. The mirror must agree on every rollout, audit and model plus optimizer checkpoint. The learning methods must agree through the first rollout and can diverge after updating. Only distinct final policies play the development panel. Read `study.json` for wall time, update time and paired comparisons. A CPU wiring check can use `--device cpu --smoke --iterations 2 --workers 2 --threads 2 --games 2 --parallel 2` with a separate seed, deal prefix, directory and cache.

For standalone training `native.py --catalogue-embedding` changes catalogue indexing during PPO epochs only. Inference stays dense. Keep that flag fixed on resume because it affects gradient accumulation. Existing runs default to dense. A persistent referee can be restarted from a sealed boundary without changing the update rule.

### Two live simulators per update

```sh
python -B bench/neural/native_trial.py .neural/duet-a --scratch SCRATCH --imitation IMITATION --past PAST --exe EXE --runtime BUN --packed-rollout --run-history --defer-hashes --pinned-readback --split-cohorts --pipeline --compare-alternating 2 --seed duet-a --deals duet-a-development --threads 6 --workers 12 --slots 384 --iterations 2
```

Use even global totals for games, slots and Rust threads. Each process handles half of the same preselected round with the original registration, deal seed, global ordinal and policy RNG per seat. The replay protocol carries only the deal seeds. All choices come from live sampling. Each cohort has a separate pinned input and output buffer and recurrent table. On the shared stream, submit a new frame from the other cohort before resolving the previous one. Empty cohorts still release outstanding answers.

`--compare-alternating` runs the identical split schedule with blocking collection of pinned results. At each update the trial requires matching choices, audit evidence, policy inputs, retained values, histories, likelihoods, credit and checkpoint bytes including the optimizer. The same independent TypeScript workers validate both arms. Any recovery replays the original deal with fresh states in a single TypeScript batch before updating weights. Both arms keep the same game budget, frequency and starting policy. Changing from one simulator to two changes batch membership, so comparisons to the old single simulator need their own measurement.

For a CPU correctness check add `--smoke --device cpu --workers 2 --threads 2 --games 2 --parallel 2` and use a fresh directory. Two games per update are too few for a speed or strength conclusion.

### Direct action attention and the mechanics loss

```sh
python -B bench/neural/native_trial.py .neural/heads-a --study scratch --scratch SCRATCH --imitation IMITATION --past PAST --exe EXE --runtime BUN --packed-rollout --run-history --defer-hashes --seed heads-a --deals heads-a-development --threads 6 --workers 12 --slots 384 --iterations 8
```

Select one parent with `--study scratch` or `--study imitation`. The driver hashes both parent paths but transfers and trains only the selected lineage. Run three independent PPO fits from the same transferred checkpoint and new AdamW state. Match training deals and openings throughout, including the initial rollout, its referee audit and training inputs. Subsequent decisions may differ. Each fit gets its own full panel of candidate games and shares the same fixed references. Compare paired results against the ordinary fit in `study.json`. Hard remains separate. Use fresh seeds for a second trial before scaling a favorable result.

* The control predicts 14 changes between consecutive observations of one seat with weight 0.2.
* `--mechanics-weight 0` leaves the predictions available for diagnostics but removes their gradient. This also excludes AdamW updates to that head. Earlier learning from this objective remains in the starting policy.
* `--action-attention-lr 0.0003` keeps the control objective and adds two 32-wide attention heads. Each legal move can read registration rows through the first head and the seat-visible hand, identities and board through the second. Both use the same existing piece features, including their local messages. Compact 6 omits some card status flags, so a projected attachment does not imply its ability is usable. Neither head receives hidden labels. A zero output projection keeps the initial logits unchanged. Only this new module gets the higher rate. The same global gradient clipping still applies.

Use `seat_grad.py` on a normal compact-5-pass or compact-6-pass native trial for CPU gradient diagnostics. The per-seat actor cosines against the other half's combined mechanics gradient exclude any game overlap. They describe local agreement before clipping and Adam. Only actual games measure transfer.

### Queueing PPO work

```sh
python -B bench/neural/ppo_graph.py .neural/native-c2/scratch --submission --device cuda --runtime BUN --exe EXE --games 128 --audit-workers 8 --epochs 2 --repeat 3
```

This benchmark reconstructs a single independently audited rollout, stages it once, then makes disposable model and optimizer copies. `original` transfers block IDs each minibatch. `preloaded` transfers their ordered sequence and the 14 change indices at setup. `queued` also delays reading the clipping norms until the end. Every step still clips at one and steps AdamW in the original order. The benchmark rejects any nonfinite norm and never saves the copies. Training retains its per-step check.

Compare total times including index setup. Rotate the order of the three modes across the warm repeats. Real recurrent lengths, partial tails, board and menu widths all remain fixed. Reject changes to any per-batch metric, parameter, optimizer state or the FP32 output probe. The timing excludes the shared rollout and trajectory staging. This measurement alone cannot establish an end-to-end training speedup.

### Reusing the TypeScript referees

Add `--persistent-audit` to `native.py --audit-workers N --stream-audit` to reuse the same processes across updates within one invocation. Keep worker count and runtime fixed. Each process starts the next round with a freshly validated workload and reports its SHA-256. It must seal the same round with the exact number of submitted games before PPO. Both seats start each deal with fresh history. Recovery still runs in fresh strict processes. Without the flag the trainer launches a fresh group every round.

To measure verification alone, run `python -B bench/neural/audit_speed.py --runtime bun --workers 6 ROUND1.json ROUND2.json ...` on archived workload files with adjacent `.choices.json` and `.audit.json` records. Each round runs both ways in alternating order. The first pair includes both launches. Any difference from the accepted evidence ends the comparison.

### Replaying retired and disputed games together

Add `--joint-recovery` to `native.py` with `--audit-workers N --stream-audit --repair-mismatches`. The default immediately replaces explicit stops and later replaces any completed games that failed independent verification. The experimental mode waits for every submitted replay to finish, joins both groups in global deal order and plays both seats again from the beginning with the same frozen model. Accepted games keep their original seat trajectories. A fresh strict TypeScript replay must verify every replacement before any credit or optimizer step. A missing submission, a changed schedule, a second disagreement or any change to an unrelated game aborts the batch.

In a mixed failure, `.combined.json` records the actual recovery workload. The `.retry.json` and `.referee.json` manifests identify the two subsets for the replay tools. Both evidence snapshots retain the original partial traces of retired deals. Use `.choices.json` and `.audit.json` together for the accepted data. Changing batch shape can change sampled actions or floating-point outputs. Keep the recovery mode fixed across an experiment.

### Observing advanced remotes

Use `--run-audit` on `panel.py` or `ensemble_trial.py` for an ordinary development comparison without search. It records Runner-visible receipts for the controls as well as the challengers. Audited and ordinary controls have distinct cache keys. Only the postgame results contain the ledger. Run `python -B bench/neural/remote_pressure.py PANEL` for each panel, including each individual policy folder within an ensemble trial.

At the first Runner main menu with clicks left each turn, record every legal basic run on a remote with ice and advancement on a root card. Keep skipped opportunities and turns with no eligible targets. Count a turn once if any such site was targeted, accessed or stolen from. `declared_and_accessed` needs a declaration and an access at the same site. They may have happened on separate runs. An event or redirect can give an access without a declaration. Count following Corp scores only on observed, completed turns. A score at the same site need not involve the same card. Advancement alone never identifies an agenda.

The report pairs each challenger Runner with the Hard Runner against the same Corp, including Hard separately. For every scheduled game count stolen points and turns with each event, including zeros. Average opponents within each deal before estimating uncertainty. These unweighted estimates describe the scheduled deals. Inspect caps, opportunity counts and changing game lengths. Policies determine which situations arise. These comparisons cannot establish the effect of a particular run.

### Scoring pressure from a frozen Runner

```sh
python -B bench/neural/score_pace.py .neural/runner-pressure-a.json --lane scratch --source .neural/long-f --at 245760 --frozen runner --deals runner-pressure-a --pairs 432 --temperature .6 --workers 2 --parallel 64 --runtime BUN
```

Keep Corp at its training temperature of 1. Compare a Runner from the preceding 2,048-game block at 1 and .6. This reverses the original frozen Corp diagnostic. Inspect Runner points through turn eight over all pairs, then points wins, early wins and flatlines. Check each transcript hash, first frozen observation and shared prefix at the first difference. Test `--temperature 1` on a short run with its own output before interpreting effects. Neither evaluation opponents nor their results enter this comparison.

### Does the adapted compact policy retain full strength?

```sh
python -B bench/neural/native_trial.py .neural/adapt-a --scratch .neural/long-f/scratch-245760.pt --adapt scratch --past .neural/long-d/imitation-049152.pt --runtime BUN --exe .neural/progress-e92a.exe --run-history --packed-rollout --defer-hashes --seed adapt-a --deals adapt-a-dev --threads 6 --workers 12 --iterations 8 --games 144 --parallel 144 --slots 384 --device cuda
```

Use `--adapt imitation --imitation FULL` to run the other lineage separately. Supply only the parent for the chosen lane. The frozen evaluation rival stays outside training. Each scheduled round must cover all 613 printed designs. The direct copy gets exactly the parent's weights and a new optimizer. Train both seats against themselves and require the TypeScript audit before each update. Use `--validate` and a fresh directory for a preflight, or add `--smoke --device cpu --iterations 2 --games 2 --parallel 2 --workers 2 --threads 2` to the base options for a small integration check.

The full v2 parent, direct compact copy and adapted compact checkpoint each play the same manual development panel. Compact policies omit automatic sole Continue from memory. No policy uses selective break plans in this comparison. The three paired effects in `adaptation.json` separate conversion, learning and overall change. For the last effect, check whether the lower 95% bound on transfer exceeds −5 percentage points independently in both seats. The screen is exploratory. A missing or degenerate interval is inconclusive. A pass only merits more study, and Hard results remain separate. The original `comparisons.json` still measures direct to adapted only.

### Testing the critic's influence on shared features

`full_grad.py CHECKPOINT OUT --games 48 --runtime BUN --deals full-grad-a`
takes a verified full v2 checkpoint with a shared belief head, plays fresh
self-play on CPU and measures each loss gradient without taking an optimizer
step. Keep both seats of a deal together in the disjoint-half diagnostic.
The [measurement and paired preflight](study.md#how-much-does-the-critic-steer-the-shared-network)
use the actual masked PPO denominator and include the auxiliary losses.

For a matched learning experiment, use the same deterministic `scale.py`
fork twice, omitting `--critic-share` for the control and adding
`--critic-share .25 --initial-panels CONTROL` for the second directory.
Use the same anchor, optimizer history, training assignments, rival, runtime
and isolated control cache. Run `fork_curve.py CONTROL TREATMENT` to verify
the initial rollout hash and compare development curves. A share of zero
disconnects the critic from shared features while its head continues learning.
The normal share of one leaves old schedules unchanged. This training option
has no inference setting.

For independent repeats keep the original full v2 recipe and use a new
`--deals` namespace and `--training-seed` per pair. The latter selects
training randomness, including the initial weights for a new lineage.
A fork retains the parent's weights and optimizer. The original default
of 17 preserves existing manifests. The evaluation seed stays at 17.
Use 144 fresh paired development deals per seed, opponents and seats.

| Scratch pair | Training seed | Games per arm | Start | Shared critic gradient |
| --- | ---: | ---: | ---: | --- |
| critic-a | 17 | 8,192 | 245,760 | 1 or 0.25 |
| critic-b | 29 | 8,192 | 245,760 | 1 or 0.25 |
| critic-c | 43 | 8,192 | 245,760 | 1 or 0.25 |

Run `python -B bench/neural/critic_replicates.py --scratch-only ATTEMPT_A ATTEMPT_BC`
on the two local result directories. Add `--json` for the full records.
The report checks completion receipts, input identity, training assignments,
the first rollout and paired evaluations. Read each interval conditional
on its training seed and inspect the range across seeds. The default
mode expects both lineages for historical studies.

Measure simultaneous B/C training on the dual worker with
`python -B bench/neural/critic_throughput.py ATTEMPT_BC --log dual4.log --load`.
Only use the controller log that identifies the attempt. A published
partial backup does not qualify as a completed job. The report checks
the archive digest, saved weights, ordered assignments, launch commands
and both PPO passes. It counts each voluntary learner choice once.
Training wall time spans each launch through the next launch on the
worker clock. The last panel ends at the worker report's modification
time. Inspect the union of training windows and elapsed time through
evaluation separately. These TypeScript league rates include curriculum
games and differ from the two-seat, audited compact Rust workload.

For `--load`, keep `load.jsonl` from this attempt beside the archives.
Use the controller's sorted device UUIDs for lane order. Compare samples
only while both trainers are scheduled, with a one-poll guard inside
each job's training interval. Exclude failed or inactive samples, keep
gaps out of CPU deltas and report actual coverage. GPU busy measures
time running kernels. It gives no direct estimate of FLOP utilization.
Only whole blocks inside another trainer's launch window contribute
to the concurrent rate estimates. Blocks from the two lanes can span
different periods, so avoid adding their rates.

### Measuring repeated board processing

Use a verified compact 6-pass replay directory to measure repeated
work. `board_reuse.py` checks the accepted actions and referee hashes,
counts identical unlinked rows inside each seat's 16-step block and
recreates the batch padding for both PPO epochs. The tool takes no
model weights. The benchmark then measures training on a new audited
rollout. It discards all updates.

```sh
python -B bench/neural/board_reuse.py .neural/e114-clock-s/control --rounds 8 --exe EXE
python -B bench/neural/index_bench.py .neural/native-c2/scratch --exe EXE --runtime BUN --games 128 --epochs 2 --device cuda --repeat 2 --arms padding shared board board-padding
```

`board` shares piece and attention key/value projections only within
a seat block. Every word of the projected input row has to match.
Keep both ends of any link distinct. Restore the original slot order
for action and prior-move pointers, and restore every copy before
attention. Cache indices alone. Recompute the transforms after every
optimizer step. `board-padding` combines this layout with catalogue
padding. Both require unshared registration staging, dense action
readout and no belief supervision. Neither changes the default learner.
Inspect the timing split, repeated state digests, maximum weight, moment
and fixed-probe differences. A changed gradient reduction order requires
a separate learning comparison before adoption.

The default builder uses NumPy. To time the equivalent Rust builder,
compile it locally with a trusted Rust toolchain.

```sh
rustc --edition 2024 --crate-type cdylib -O -C codegen-units=1 --out-dir .neural bench/rust/board_pack.rs
```

Add `--board-library .neural/board_pack.dll` on Windows or
`--board-library .neural/libboard_pack.so` on Linux. This sets
`TRACE7_BOARD_LIBRARY` for this benchmark process. The adapter loads
executable code, so use only a trusted build. A missing or invalid
explicit library stops the run. Without a path the Python implementation
remains in use. Both paths compare complete rows within one block,
preserve first-occurrence order and rewrite links only in the packed copy.

### Bounding link updates in PPO

```sh
python -B bench/neural/index_bench.py .neural/native-c2/scratch --exe EXE --runtime bun --iteration 0 --device cuda --epochs 2 --repeat 2 --arms padding links links-padding
```

Replay the same archived benchmark on iteration 1. The dense reference
is included automatically. Compare `links` with dense and `links-padding`
with catalogue padding. Each arm replays two passes through the original
on-policy data. Record staging and optimizer time separately. Inspect
the complete state, probe and training metrics across repetitions and
arms. Add `--require-exact` to fail the command on any change.

Before upload, find the first and last slot in each recurrent block
that can send a host or server message. Take the union of those ranges
within the minibatch for each type of message. Restrict the two scatter
operations to those slots, keeping their input order and all addresses.
An empty channel keeps a single zero message so it still receives a
zero gradient. All projections stay dense. The reported element counts
measure the scatter inputs only. This option is confined to offline
v2 replays without belief supervision or shared or packed layouts.

### Runner diagnostics

To inspect the Runner's first move at a known break cost, run the
[matched price experiments](study.md#how-does-the-runner-respond-to-the-break-price).
`price_probe.py` uses constructed starts. `price_policy.py` checks the saved
actions and estimates the probability of taking a credit. For ordinary
development games, `event_probe.py` pairs the original sampled action with
one legal run event for the same central server. `price_field.py` uses only
the unmodified games to count similar attacks. All four tools are offline
diagnostics and write no training trajectories.

### Cost per million accepted games

The goal is **100,000 accepted games per hour per GPU**. At 432 games
per round the complete training budget is 15.552 seconds, including
rollout, independent verification, recovery, credit, staging, both
optimizer epochs and saves. Report startup, development evaluation
and transfer overhead separately and include them in a second job
rate. During simultaneous runs measure each GPU and the combined
accepted count over common wall time. Compare voluntary decisions
per second as well as games per hour. See the
[Scratch experiment plan](architecture.md) for the strength checks.

The [seat staging test](study.md#e175--time-the-handoff-from-credited-trajectories-to-ppo)
isolates constructing the cache after credit assignment. The
[pooled attention test](study.md#e177--apply-the-value-projection-after-pooling)
changes only the two board reads inside a disposable optimizer
replay. Its arithmetic order differs from the training default.
Neither test measures accepted games per hour.

Start with [the measured training budget and reuse experiment](study.md#how-much-training-fits-in-a-day).
For completed `native_trial.py` runs use
`python -B bench/neural/selfplay_cost.py RUN [RUN ...]`. The command checks
the actual audit ledgers, rounds, checkpoint presence and sample counts
against the training logs. Each accepted game counts once, including games
recovered by the TypeScript referee. An epoch reuses decisions. It does
not generate more games. Use comparable hardware, model inputs, timing
rules, deal distributions and opponents when comparing runs.

`native_trial.py --reuse scratch` and `--reuse imitation` compare one and
two optimizer epochs. Use a multiple of four rounds. The two arms must
reproduce the same first rollout, including actual recovery decisions.
The extra panel uses the two-epoch checkpoint after three quarters of the
rounds. Compare `budget.early.iterations_s` with `budget.single.iterations_s`
to check the time match. The report also compares both endpoints to the
same initialization. `--control-cache DIR` shares isolated controls across
comparable panels and lanes. Play all candidate games.

### Concurrent development evaluation

Use [`panel.py --overlap-past`](study.md#e224--overlap-independent-development-opponents)
with `--deterministic` on development deals to test playing Past
while Guarded and Medium run. Allow for two simulator pools and
two inference processes per GPU. Keep the same slots, workers, seeds
and control reference as a serial run. Verify identical game files
and compare wall time with both caches warm. This option excludes
search, ensembles and confirmation panels.

### Queuing audited PPO minibatches

Use `native.py --queued-ppo` with `--resident`, positive `--audit-workers`
and `--epochs`, and the ordinary readout. Both `--stream-audit` and
`--persistent-audit` remain available. The default worker is unchanged.
The flag becomes part of the resume recipe and must match the checkpoint.

The learner preloads the shuffled block indices once per epoch. It keeps
each original batch, gradient clip and AdamW step in order. It checks the
gradient norms in groups of at most 128, including the last partial group.
An invalid norm, epoch metric, parameter or optimizer tensor aborts the
worker before the next rollout or any checkpoint publication. Discard
that process and restart from a previously verified checkpoint.

The [Submit A measurements](study.md#e106--action-attention-and-ppo-submission)
time isolated updates on a fixed batch. To measure whole jobs, start
four fresh processes in baseline, queued, queued, baseline order. Run
this from `game/` with the Linux release in `EXE`.

```sh
bun bench/rust/policy_probe.ts --seed submit-b --rounds 1 --shards 1 --shard 0 > .neural/submit-b.json
python -B bench/neural/submission_bench.py .neural/submit-b.json .neural/submit-b-scratch --lane scratch --checkpoint .neural/long-f/scratch-245760.pt --transfer --exe "$EXE" --device cuda
python -B bench/neural/submission_bench.py .neural/submit-b.json .neural/submit-b-imitation --lane imitation --checkpoint .neural/long-e/imitation-131072.pt --transfer --exe "$EXE" --device cuda
```

Each invocation starts from its own full parent and uses compact 6
observations, two epochs, 384 slots, six simulator threads and twelve
audit workers. Keep GPU access exclusive across the two commands. For
an already compact parent omit `--transfer`. The timing replicas share
all openings. Count each deal once when describing the sample.
`comparison.json` requires identical trajectory hashes, actions,
referee decisions, epoch metrics, saved parameters, optimizer state and
continuation data apart from the treatment flag. Its ratios divide total
baseline time by queued time for PPO, whole training iterations and
process wall time. Comparisons between files happen outside these times.

Use `--catalogue-padding` with a new directory to compare dense and
padded catalogue lookup in the same order, holding submission fixed.
For a concurrent host test run the same Scratch workload once on each
GPU. Match parent, deals and both epochs. Keep the two timing reports
separate and count the shared deals once for any learning claim.

For new native Scratch training with the E150 recipe, include
`--catalogue-padding` in the `native.py` command. Pin it for every resume.
The dense CLI default still reproduces previous experiments. The
[four-update check](study.md#e150--four-consecutive-audited-updates-with-catalogue-padding)
matched model and optimizer tensor bytes on both 4090s. Repeat the
paired check when changing the observation profile or architecture.

### Preparing credit during verification

Add `--overlap-credit` to `native.py --stream-audit` to compute
returns, advantages and trajectory hashes while the TypeScript workers
finish. The option is off by default. It changes scheduling only, so
an audited checkpoint remains portable between modes. An original
retirement skips early credit. Any repair invalidates the entire
calculation, including both seats and all digests. Failed provisional
credit can be retried on the final data. No tensor staging, training or
publication starts before the independent check succeeds.

For a paired benchmark, run this from `game/` on the first device.
Use the same input file, seed and flags in a fresh directory on the
second device with `--credit-order overlap-first`. In this comparison
`--catalogue-padding` applies to both runs. Omit it for two dense runs.

```sh
bun bench/rust/policy_probe.ts --seed padding-d --rounds 4 --shards 1 --shard 0 > .neural/credit-workload.json
python -B bench/neural/submission_bench.py .neural/credit-workload.json .neural/credit-a-scratch --lane scratch --checkpoint .neural/long-f/scratch-245760.pt --transfer --exe "$EXE" --device cuda --seed 53 --catalogue-padding --credit-order serial-first
```

Check the full process wall time and iteration rate. The worker
requires byte-identical checkpoints at **every** boundary in addition
to matching decisions, audits, credit and PPO metrics. Read
`early_credit_s` as a component of `credit_s`. It includes discarded
attempts. The exposed audit wait and rollout time exclude that work.
`reused_rounds` counts how many rounds used the early result. A smaller
audit wait alone does not establish an improvement.

For the dual Credit A comparison, read the verified terminal archives
on the operator. Substitute the attempt directory from the controller
log. Each slot runs both modes in a different order on the same four
batches. Each mode keeps catalogue padding and two PPO passes.

```sh
python -B bench/neural/dual_pair_report.py .neural/cloud-credit-e129/attempt-... --controller .neural/cloud-credit-e129/after14.log --json
```

The reader checks the frozen plan and launch, verifies both archive
digests and compares every update across the four executions. It
compares complete checkpoint bytes, including optimizer state, without
loading worker models. Only the verified choices count. The residual
audit wait is included in rollout. Compare rollout plus credit,
the warm rate over rounds 1 to 3 and the entire process. At this
scale a shift between timers can look like a speedup even if the
same amount of work reaches the optimizer per hour.

### Rechecking completed cloud trials

Use the operator's local queue plan, a completed result archive and
the SHA-256 printed after the verified upload. Choose a fresh output
directory under `.neural`. For example, for the three-arm Heads trial
run the following from `game/` with the research Python.

```sh
python -B bench/neural/trial_replay.py .neural/cloud-q/jobs.json heads-a "$ARCHIVE" .neural/heads-check --sha256 "$DIGEST" --runtime bun --audit-workers 6
python -B bench/neural/native_replay.py .neural/heads-check/control .neural/heads-check/no-mechanics .neural/heads-check/attention --exe "$EXE"
```

The first command regenerates each full-pool schedule with the local
TypeScript registry. It reads only numbered schedules, accepted choices
and audits for the requested primary arms. No checkpoint, code, path
or executable supplied by the worker is loaded as a program. A changed
schedule, invalid index, duplicate transcript or different referee
answer invalidates the import. The new directory appears only after
all rounds pass. Timing mirrors stay out of the sample.

The second command compares a local simulator with this reusable
reference set. Check both the exit status and the total game count.
For failures, send the corresponding `policy_probe.ts --workload FILE
--choices CHOICES --deal INDEX` trace to `EXE verify -`. The trace
expands forced passes. The compact replay still has to match after
the fix. The archived games show agreement on accepted choices.
Measure recovery frequency on fresh first attempts with
`native_coverage.py`.

### Scratch learning rate

Use `native_trial.py --rate scratch` with a teacher-free full parent,
the separate frozen Past rival and the same manual timing profile in
both arms. The control uses 0.000003 and the higher rate uses 0.00001.
Each starts a fresh AdamW optimizer on the same transferred weights.
The first scheduled rollout must agree through the accepted choices.
Later actions can differ as the policies learn.

The four development panels cover the full parent, its direct compact
transfer and both trained policies. The report includes all six paired
comparisons, the actual optimizer rates and second-epoch statistics
for voluntary decisions. Compare transfer to Medium, Guarded and Past
by seat. Keep Hard separate and check each opponent before scaling.
The sampled behavior KL measures the shift during the second pass.
It does not measure the final divergence on all legal actions.

For the cloud queue, list the training directory first in the job's
outputs. The controller selects `queue_rate.py` for the pinned trial.
On restart, it checks the source and parent hashes and resumes from
the last verified round of each arm. The panels run again. Compare
timing segments before drawing conclusions about speed.

### Credit across nearly forced decisions

Clock A asks whether dense timing prompts prevent an earlier decision
from receiving enough credit for its eventual outcome. Use the same
deals, starting weights and optimizer settings for ordinary PPO and
`--uncertainty-gae`. Both arms use the same per-seat value targets.
No input or reward identifies a card, tactic or opponent.

For each legal menu, let `p` be the frozen policy's actual sampling
distribution. Assign `t = min(1, 2 * (1 - sum(p²)))`. Two independent
samples disagree with probability `1 - sum(p²)`. A balanced binary
decision therefore counts as one step, a forced decision as zero.
For the actor, multiply the residual carried back through the decision
by `0.8 ** t`. A 99/1 choice retains about 99.1% of that residual.
The decision itself still receives its own ordinary policy loss.
The critic keeps its usual λ of 0.95.

```sh
python -B bench/neural/native_trial.py .neural/clock-a-scratch \
  --uncertainty-gae scratch --scratch .neural/long-f/scratch-245760.pt \
  --past .neural/long-d/imitation-049152.pt --runtime bun --exe EXE \
  --run-history --packed-rollout --defer-hashes --persistent-audit \
  --seed clock-a --deals clock-a-dev --control-cache .neural/clock-a-controls \
  --iterations 8 --slots 384 --workers 12 --threads 6 --games 144 --parallel 144
```

For the independent imitation comparison, change the output to
`.neural/clock-a-imitation` and the two lane arguments to
`--uncertainty-gae imitation --imitation .neural/long-e/imitation-131072.pt`.
Use a separate output folder and `--validate` to check inputs only.
The first rollout must reproduce the control trajectory and behavior
hash with ordinary credit. The treatment separately records actual
advantage hashes, RMS values and sign changes on voluntary decisions.
Inspect both seats for unstable updates or excess clipping before
comparing paired wins and wall time. Keep confirmation separate.

For the pinned Linux queue, list the training directory first in each
job's outputs. The operator selects `queue_uncertainty.py`, which checks
both script hashes and resumes at audited round boundaries. Preserve
source bytes when copying the frozen scripts. On recovery each arm
reruns its development panel using the same control cache.

### Compare current action references on a frozen policy

Use `panel.py --compact --manual` with a compact 8 or 8-pass checkpoint
on development deals. Repeat with `--current-links` in a separate output
directory and share the control cache. Keep the original worktree,
runtime, thread settings, sampling parameters, open lists and seeds fixed.

```sh
python -B bench/neural/panel.py .neural/current-e191/linked --checkpoint .neural/access-a136/scratch-v8-pass.pt --past .neural/long-d/imitation-049152.pt --control-cache .neural/current-e191/controls --games 144 --deals destinations-a183-dev --workers 8 --parallel 96 --runtime bun --temperature 0.6 --sample --manual --binary --profile --headless --deterministic --compact --current-links
```

Use the same command without the last flag and with output `base` for
the reference. The treatment changes both challenger seats. For the
current choice it uses the visible prompt marker, detached face if
needed, and exact copy and destination links from the seat projection.
The selected action enters the next observation in its original compact
form. Keep the frozen rival and all scripted controls unchanged. Use
`curve.compare_panels(linked, base)` to pair outcomes by opening.
This measures sensitivity to input changes at fixed weights. Learning
from the new representation needs its own matched training experiment.

### Train and verify compact 9

Use `native_trial.py --current-links` to train with the current
references and compact 8 history. In `native.py` this implies
`--access-links` and requires independent TypeScript audit workers for
native updates. Start a new trial when changing the observation
profile. A resume must match the profile in its checkpoint. In a
compact `panel.py` run the checkpoint selects compact 9 automatically.
Reserve the explicit panel switch for the compact 8 comparison above.

From `game/`, with the native frame and board packers built, Bun on
PATH and the indicated local weights, run a two-update CPU check.
The frozen Imitation checkpoint participates only in evaluation.

```sh
python -B bench/neural/native_trial.py .neural/training-e195a --adapt scratch --scratch .neural/long-f/scratch-245760.pt --past .neural/long-d/imitation-049152.pt --exe .neural/profile-e195b.exe --runtime bun --seed current-195-training --deals current-195-dev --iterations 2 --control-cache .neural/controls-e195 --packed-rollout --defer-hashes --current-links --persistent-audit --catalogue-padding --overlap-credit --workers 2 --threads 2 --device cpu --smoke --games 2 --parallel 8
```

For a fixed-action comparison, supply complete verified round files
with the corresponding choices and audit files. Point `--exe` at
a Rust release built with compact 9. The tool verifies the source
round first and uses temporary workloads for both formats.

```sh
TRACE7_POLICY_THREADS=6 python -B bench/neural/current_replay.py .neural/ts-129-heads-b/control/0000.json .neural/ts-129-heads-c/control/0007.json --workers 8 --runtime bun --exe .neural/profile-e195c.exe
```

See [E195](study.md#e195--train-with-projected-current-references)
for the exact build hashes, resume check and coverage.
