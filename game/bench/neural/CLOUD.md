# Restartable GPU development

Run from `game/`. The trusted local controller rents **one** verified
RTX 4090 or 5090, deploys an audited native PPO experiment,
copies each finished update back through SSH, and writes private R2 recovery
points. A subsequent invocation can continue on a different worker.
Each new rental has a time allocation and hourly ceiling. For ongoing
research, use [one ongoing worker](#one-ongoing-worker) to keep the
same contract across queues. Bounded runs still stop at their deadline.
The operator never tops up the account or starts a second rental.

## What lives where

* Keep a trusted copy of the source archive, Linux binaries, initial models,
  schedules and plans under `.neural/RUN/` on the operator. The directory
  name is also the run ID. Never reuse it for a different experiment.
* The trainer receives only an allowlisted source archive, the CPU
  validator, Bun and the simulator, plus the schedule, plan and starting
  checkpoint per unfinished lane. An ephemeral SSH key is attached to one
  contract. There is no agent forwarding. The first SSH host key is
  trusted on first use, with a fingerprint check on reconnect. Treat marketplace hosts as
  untrusted. Hashes verify transport and storage integrity, not host
  honesty. Don't run a downloaded trainer or unpickle checkpoints with
  unrestricted deserialization on a trusted machine.
* Use the Home Assistant operator's account-pinned SSM Store on the
  controller. Its relative SecureString keys are
  `access/trace7/neural/vast-api-key` and
  `access/trace7/neural/r2-checkpoints`. The latter contains endpoint,
  bucket, prefix, region, access_key_id and secret_access_key. The R2 token
  has object read/write on one private bucket. The prefix is an application
  convention. Keep provider credentials, SSH private material, AWS profiles
  and the controller out of the worker and Git.
* Use a separate Vast key with instance read/write and miscellaneous
  permissions for offer search. This grants authority over other instances
  too. The controller targets only its unique random label and recorded ID.
  See [Vast permissions](https://docs.vast.ai/api-reference/permissions)
  and [pricing](https://docs.vast.ai/guides/pricing).

## Prepare a run

Use the controller environment with Python 3.12, boto3 supporting
conditional PUT, requests and Paramiko 3.3 or later. On the Windows
operator, the SSM tools virtual environment supplies boto3, and the main
Python installation supplies Paramiko. Use the Bun version used by the
local referee. Build `trace7-sim` in release mode on Linux x86-64 with
the locked Cargo dependencies. An x86_64-unknown-linux-musl static build
also works. Leave listener instrumentation off.

Create a fresh `.neural/RUN/` with the Linux executables `bun` and
`trace7-sim`. Each of `scratch/` and `imitation/` needs its own
`initial.pt` and `workload.json`. Use compact 6 with forced passes and
the correct teacher-free flag. For Cloud A the two starts transfer the
weights from Long F Scratch (245,760) and Long E Imitation (131,072)
to the compact profile with new AdamW optimizers. Schedules use 432 deals
per round, eight Scratch rounds and two Imitation rounds, sharing the
first two sets of openings. Scratch uses 3e-6 and Imitation 6e-6.
Both use two PPO epochs and a streaming TypeScript referee. A changed
recipe needs a new run. No held-out confirmation deals belong here.

```powershell
$env:PYTHONPATH = "$env:LOCALAPPDATA\Trace7\tools\ssm\Lib\site-packages"
$run = '.neural/cloud-a'
$controller = @('-B','-u','bench/neural/cloud_train.py','--ssm-tools','F:\workspace\home_assistant\infrastructure\ssm',$run)
python -B bench/neural/cloud_bundle.py "$run/source.tar.gz"
python @controller prepare
python @controller offers
```

Preparation freezes the local plans, uploads the two initial bundles and
tests a fresh restore and hashes before spending. Preserve the generated
archive across source changes. Rebuilding from a different checkout can
change its digest. The standalone `restore` command downloads the latest
committed data into a fresh attempt folder. It does not rent a machine.

## Run, recover and release

```powershell
python @controller run --max-hourly 0.25 --minutes 60
python @controller restore
python @controller prune
```

Only `run` rents. It reads back both latest bundles, skips finished
schedules, searches both GPU models and chooses the lowest hourly price
with 24 GB disk, at least eight effective CPU threads, 24 GB host RAM,
direct SSH, CUDA 12.8 and sufficient advertised remaining duration.
For runs over an hour it also requires reported reliability of 98% or
higher. Allow up to 60 minutes for a [cold image load](https://docs.vast.ai/guides/instances/choosing/templates).
Every ten minutes the controller reports elapsed time and how long the
last build message has been unchanged. A single layer can take a long
time without a new message. Continuous offline status gets ten minutes.
Once running, direct SSH gets five minutes. Reconnects also get five
minutes. The lease deadline always takes precedence. If the host times
out during the initial setup, the controller records the machine ID in
`lease.stalled` and skips that machine for 24 hours across experiments.
Lease expiry and reconnect failures do not start this cooldown.
For interruptible offers the controller bids one tick over the advertised
minimum by default. Set `--cushion 0.01` for a wider margin or
`--market on-demand` for longer uninterrupted comparisons. Transfer is
metered separately. The controller rejects rates over its hourly limit or $0.02/GB
in either direction. The limit on active time includes setup. A provider
or network outage can delay release. Keep the operator awake and online
for backup and expiry. Both the main controller and its separate watchdog
run on this PC. If both are lost, use the exact contract ID from the
attempt's `lease.json` to **destroy** the rental in Vast. Stopping it
leaves storage billed. Verify that the instance disappears.

On completion of a bounded run, explicit cancellation or loss of the worker, the controller
requests destruction and checks for absence. After an operator interruption inspect
`lease.closed` and `watchdog.log`. To retry cleanup use
`python @controller release <path-to-lease.json>`. Once released, repeat
the same bounded `run` command to resume. Use one controller per run.
It never merges PPO rounds. Each new process uses a fresh output directory.

### One ongoing worker

For this research program, start the **first** queue with
`--market on-demand --minutes 360 --max-hourly 0.50 --until-done`.
Keep the original attempt's `lease.json` and its watchdog. Pass
`--reuse-lease` to subsequent queues under the same checkout. Each queue
keeps its own frozen inputs, remote directory and R2 archive. Only a
completed queue grants an unrestricted handoff to another research queue.

The watchdog keeps the worker rented **including idle time and repairs**
until explicit release, a failed health or contract check, or budget
expiry. The initial minutes cover startup too. After SSH connects and
the contract is verified, `lease.project` binds the authorization to that
receipt. When at most one hour remains, the watchdog rechecks the last
24 hours of project receipts, the rate and the transfer reserve. It tries
to reserve six more hours from the current time, then three hours, one
hour or 15 minutes if necessary. Without room to extend, it retains the
existing stop time. An expired lease cannot renew. This is a rolling
local estimate subject to the [budget limits](#budget-and-the-migrated-comparison-queue).

* `lease.idle` means a healthy GPU is ready for the next queue. The new
  controller consumes that handoff once and checks the pinned SSH host.
* `lease.repair` binds a confirmed failure to the same experiment and
  plan. Restore that queue with the original receipt after repairing it.
* `lease.interrupted` means the operator lost the command's status.
  Inspect the reports and use `--follow-job` with the first unfinished
  job. It checks the uploaded inputs and the detached report before
  monitoring the existing process. It refuses to start a second copy.

For example, with `$receipt` set to the original receipt and `$owner`
to its experiment directory, use the applicable command for each state.
Run the release command only when the project is finished or cancelled.

```powershell
$ssm = 'F:\workspace\home_assistant\infrastructure\ssm'
python -B -u bench/neural/cloud_queue.py --ssm-tools $ssm $nextQueue run --reuse-lease $receipt
python -B -u bench/neural/cloud_queue.py --ssm-tools $ssm $currentQueue run --reuse-lease $receipt --follow-job $job
python -B -u bench/neural/cloud_train.py --ssm-tools $ssm $owner release $receipt
```

After each transfer interruption, the controller reconnects to the
pinned host. Within a snapshot it checks the SHA-256 of the downloaded
prefix before requesting the remaining bytes. It verifies the complete
digest and archive membership before publishing. A terminal result
supersedes a partial snapshot. The new archive starts at byte zero.
Check free disk space before staging another large queue. Prior
workspaces remain on the rented disk for recovery.

### Repair on the same on-demand instance

A detached job publishes its exit status by atomic rename. If SSH drops,
the operator reconnects to the pinned host and monitors that command.
No launch is repeated on an ambiguous response. Throttled inventory and
key requests back off. Transfers can continue from a matching SHA-256
prefix, with a full digest check before unpacking.

After a confirmed nonzero exit the controller checks the exact contract,
rate and GPU. A healthy on-demand worker stays rented for repair under
its existing watchdog and spending limits. The command reports the failure and
writes a single-use `lease.repair` beside the original receipt. The same
receipt blocks any second rental. Keep the watchdog running during repairs.
The worker continues to incur charges until released or the deadline.

The watchdog holds an OS lock on `lease.watch` for its lifetime.
Retention and resume check that lock because the startup marker can
survive a process crash. If supervision has stopped, run the `watch`
command with the same root and original receipt in a separate process
before resuming. This preserves the authorized time allocation. A confirmed job
exit survives retries to fetch its diagnostics. A connection failure
without an exit status still requires checking the detached command.

After correcting the simulator, resume the same experiment with its
original receipt. Use the applicable command below. Supply the same
`--native-first` setting as the original queue. Omit new time and price
limits. The controller rejects another plan, another host or a closing
lease. It preserves the failed directory separately on the worker,
then stages clean files and restores completed updates from R2. It
does not automatically run the same failing build in a loop. A frozen
queue cannot change its input manifest in place.

```powershell
python @controller run --reuse-lease $receipt
python @queue run --native-first .neural/cloud-a --reuse-lease $receipt
```

The queue example uses the arguments defined below. To abandon repair
early, use `cloud_train.py` with the root that owns the receipt and
the `release` command. Verify `lease.closed` before a new rental.

If the frozen Reuse pair failed **before either lane saved an update**,
first replay the failed prefixes against the pinned oracle. Verify the
new Linux build on archived games. Then the following repair pins the
same replacement for both lineages and both arms.

```powershell
python @queue run --native-first .neural/cloud-a --reuse-lease $receipt --repair-reuse-simulator .neural/linux-e107d/trace7-sim
```

The operator checks both original R2 histories and rejects downstream
consumers. Keep `reuse-repair.json` with the queue and retain the binary
at its recorded location. Later runs and restores load that record and
check the digest. The derived manifest, worker upload and two repaired
archive keys include the simulator change. The lease, earlier jobs and
unrelated benchmarks keep their original identities. A rejected Rust
move in this pair requests whole-game recovery through the audited
TypeScript path. Other jobs keep their pinned settings.

## Recovery boundary

`native.py --resumable` publishes a checkpoint by atomic rename after
every audited PPO update. An independent CPU load on the worker verifies
the schedule cursor, ancestry, audit, finite weights, optimizer shapes and
RNG state. The controller downloads only the expected numbered model and
compares its digest before publishing. It keeps the full training log at
the end of the lane. With repair enabled the controller requests
`TRACE7_REPLAY_REJECTIONS=1` from the shadow driver. Rust rejections of
menu choices trigger a whole-game TypeScript replay with both seats
discarded and the same audit gate. The per-attempt `uploaded.sha256`
records the actual simulator build. Keep the original executable and
record the revision and round whenever replacing a portable binary.
The controller saves diagnostic choices and audit reports alongside
verified updates locally. Failed prefixes are for investigation only.
To check a downloaded round against the local TypeScript engine and
an independently built Rust simulator, pass its numbered JSON file
alongside the original experiment directory. This verifies the trusted
deals before replaying the choices and comparing the per-deal evidence.
It never loads the downloaded weights.

```powershell
python -B bench/neural/native_replay.py --cloud .neural/cloud-a --runtime bun --audit-workers 4 --exe $sim $roundFiles
```

If a worker disappears, unfinished or uncommitted
work since the last R2 marker must be replayed. CUDA and floating point
differences can change subsequent trajectories on a different host.

For manual recovery outside the controller, use the same workload,
original total iterations and original flags. Replace
`--checkpoint initial.pt` with
`--resume 0000.pt --resume-sha256 DIGEST` for a restart at iteration 1.
Use the trusted digest from the verified archive. Keep `--transfer` off.
A final checkpoint is usable for evaluation or a new training plan.
It cannot restart an exhausted schedule.

Each `checkpoints/RUN/LANE/v1/` archive commits a small manifest only
after the model, workload and plan have passed readback. Updated models
use content hashes so a torn upload never blocks a different valid retry.
Retention verifies survivors and retiring data before deleting exact keys
from older committed updates. It keeps the initial checkpoint and at least
three newest updates per lane even after long idle periods. Retirement
receipts make interrupted cleanup retryable. Uncommitted objects without
a manifest are left alone. Storage pruning does not delete local originals
or prior attempt folders.

## Budget and the migrated comparison queue

The operator reserves at most $20 over a rolling 24 hours for these
training contracts. This check counts only project receipts. It adds
the full new lease at its price ceiling, prior elapsed rentals within
the window, and a conservative $1.25 transfer allowance per rental.
The allowance covers 62.5 GB at the highest accepted transfer rate.
This is a local admission check. It cannot enforce a provider spending
cap if the PC goes offline, the host generates unexpected traffic or
the provider fails to release a rental. Other Vast projects and
account funding settings are left alone.

Cloud Q is the pinned Linux transfer of the waiting Windows comparisons.
Use a local `jobs.json` plan and `inputs.tar.gz` generated together by
`cloud_queue.build(root, jobs, extra, bun)`. Each job specifies a unique
name, arguments starting with its frozen Python script, exact input paths
and owned output directories. Use POSIX paths under `.neural/`. Put
derived inputs such as Linux executables and portable args.json copies
in `root/overlay/` with the same paths. The builder records the frozen
input hashes. Scripts for assembling a particular machine's historical
data, inputs, logs and generated binaries stay outside Git.

```powershell
$queue = @('-B','-u','bench/neural/cloud_queue.py','--ssm-tools','F:\workspace\home_assistant\infrastructure\ssm','.neural/cloud-q')
python @queue restore --native-first .neural/cloud-a
python @queue run --native-first .neural/cloud-a --minutes 720 --max-hourly 0.50 --market on-demand
```

One worker runs unfinished Cloud A rounds first and then the queued
comparisons. There is no second live rental. The operator transfers a
compressed package of registered decks, frozen models, source and
the matching simulator builds. It archives result tarballs to
`checkpoints/cloud-q/jobs/v1/JOB/PLAN/` without extracting worker
files locally, and retains three verified snapshots per job. Use the
same plan, packer and recovery harness on retry. The controller restores
prior results needed by paired comparisons and skips finished jobs.

The scale driver resumes at a verified league block. Adapt A and Reuse A
use `queue_native.py` to record audited iterations, RNG streams, optimizer
state, logs and completed panels alongside two exact pinned driver
versions. Only committed boundaries go into intermediate snapshots,
checked roughly every four minutes while work continues. The other short
benchmarks, including Duet A and Heads A, retry a whole job after a loss.
Compare elapsed times only within uninterrupted runs on the same hardware.
Nsight counters from a local Windows installation are outside this queue.

### Submit B timing

Package [the paired submission benchmark](README.md#queuing-audited-ppo-minibatches)
as two independent short jobs. Include the identical single-round
`workload.json` below the source directory, the full parent for that
lane, the simulator and the regular native trial sources. Each job's
only output directory holds four replicas and their logs. The controller
archives the completed job. Repeat the entire lane after an interruption
to preserve the order comparison. These replicas are disposable timing
trials and never replace either lane's training checkpoint.

### Catalogue C recovery

The queue selects `queue_catalogue.py` for `native_trial.py --catalogue`.
List the training directory first in the job outputs. The launcher pins
the trial and native worker by content hash. Adding this helper to the
payload changes only plans that use it. Keep both files and the frozen
inputs unchanged through a retry.

Each arm commits a marker after the referee, optimizer and checkpoint
finish. A partial snapshot includes the committed iterations, transcripts,
repair manifests, logs and random generator states. On a retry, the
launcher validates those files, the original arguments, model ancestry,
device model and library versions. It rebuilds the starting policy from
the frozen parent and checks the resulting bytes. Fresh and persistent
referees must still yield identical updates within each lookup method.

The two development evaluations rerun against one set of controls.
Partial snapshots omit the candidate panels and private control cache.
The completed first lane's snapshot supplies its controls to the second
lane. Exclude arms with `timing_segments > 1` from uninterrupted timing
comparisons. Losing the host can still lose rounds since the last verified
upload. A recovery test on CPU retained five of eight rounds and produced
the same eight checkpoint hashes and verified trajectories as the original.
