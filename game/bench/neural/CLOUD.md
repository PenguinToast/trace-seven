# Restartable GPU development

## Reusing inputs and retiring generations

E1047 uses the two 3e-6 Scratch endpoints from E991. Keep A lane 0
and B lane 1, including their optimizer state, and the E991 input
archive. Run context_plan.py E991_ATTEMPT --preview --deals before
sealing. Check the sealed package with context_plan.py --check --deals.
Run context_rehearsal.py --exe .neural/listener-e869/debug/trace7-sim.exe
on CPU to compare uninterrupted training with a five-save restart.
Run the operator scripts from the original game directory with the
research worktree on the module path.

The context group in peer_follow.py queues behind E1027 on the same
lease. Reproduce cache.verified.json before staging. Require 7 GB
of working space and a separate 2 GB upload allowance. Under pressure,
the new owner can retire only the 37 unscored E1010 weights per lane
under the existing window locks and full R2 checks. Inspect an
incomplete retirement before any retry. Retain updates 16, 20 and
40, the parent, the evidence and the final backups. Check free space
again before transfer. A new context snapshot is limited to 512 MiB
per job. Verify context.verified.json with context_results.py ATTEMPT.

For E1027, the prior job E1010 supplies the lease and E991 supplies
all four checkpoints. Keep the E991 shared input and the last
checkpoint of both lanes on both devices until the next package
has been verified. The operator's circuit_delta.py checks every
source against the sealed target. On a cache miss use the normal
input transfer. Never treat an unrelated job's optimizer as a
replacement. The staged package and full upload have the same hash.

Use closed_generations.preview(store, attempt, report_sha) for the
two reviewed transitions from E991 to E1010 and E1010 to E1027.
Inspect the exact inventory before a separate apply call using its
SHA-256. The tool requires a terminal report, completed publications
and the deployed successor on the same devices. It protects both
terminal payloads and their markers. Keep the rolling generations
for active work. An interrupted inventory requires reconciliation
before any further cleanup.

## Retention after a study closes

The recovery windows described below apply while the work or its
dependencies are live. E896 deliberately retired historical jobs
once the findings were recorded. Some old reproduction commands
therefore need fresh training data or rebuilt checkpoints.

* Keep the active lease, budget and transfer journals, claims, input
  packages, source manifests, local verified windows and R2 recovery
  generations. Include the four prior staging bases, any extra parents,
  active evaluation fields, reserved opponents and control cache.
  An R2 window alone may omit a lane's starting optimizer.
* Keep the findings, paired counts, limitations, study recipes and
  small provenance records. Once no current job or planned comparison
  depends on a completed experiment, its weights, trajectories and
  replay archives can be retired across all three stores.
* For R2, enumerate exact objects from the private inventory. Require
  the terminal marker and a matching local completion hash or a
  byte-verified final archive. Check the job, plan, steps, lengths
  and object identities before removal. Retire data first, check
  absence and then retire its markers. Leave partial and unmatched
  uploads for investigation. Recheck retained generations afterward.
* On the worker, match the current lease and pinned host, derive the
  job directories from their deployment hashes, and check successful
  exits on both devices. Check locks, open processes, mounts and file
  identities before deleting a reviewed set. Keep unrelated paths.
* On the operator, keep the retirement inventory and receipts outside
  Git. Check for links and concurrent edits before deleting listed
  files. Leave nested worktrees and the running controller in place.
  A retired archive cannot be restored from the surviving receipts.

Run from `game/`. The trusted local controller rents **one worker**
with one or two verified RTX 4090s or 5090s and deploys audited experiments.
Streaming campaigns upload frozen snapshots directly to private R2
storage. The operator reads back and verifies each recovery point.
The original bounded controller copies updates back through SSH.
A subsequent invocation can continue on a different worker.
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

On the Windows operator with the offline Rust 1.97.0 toolchain and
registry in `.neural/linux-e97/`, use a fresh study name from `game/`.

```text
python -IB bench/neural/linux_actor.py e550
python -IB bench/neural/linux_actor.py e550 --check
```

Both commands default to the worktree. Add `--commit FULL_SHA` to both
to use a specific Git revision. The build normalizes CRLF, uses a
temporary source and dependency tree, and strips private symbols so
ThinLTO's build-specific suffixes stay out of the artifact. Keep
`.neural/linux-e550/trace7-sim` and `sources.json` together. Supply
`--expected SHA256` to bind either command to an independent binary
digest. Older unstripped builds have different hashes. Use `--audit`
only for a separate instrumented build. Check actual trajectories
with `curve_replay.py` before changing the simulator for new studies.
Keep each running study on its original simulator.

For linked research code, run the script by its absolute path from
the primary operator's `game/`. Set `TRACE7_OPERATOR_GAME` to that
directory's absolute path. Both worktrees must have the same Git
common directory. Pass the full commit to both commands. The
toolchain, temporary files and binaries stay on the primary operator.
For example, in PowerShell with `$src` pointing at the linked
`game/bench/neural` directory and `$sha` the reviewed commit,

```powershell
$env:TRACE7_OPERATOR_GAME = (Get-Location).Path
python -IB "$src/linux_actor.py" e940 --commit $sha
python -IB "$src/linux_actor.py" e940 --commit $sha --check
```

On Ubuntu, run the linked `actor_promotion.py` from the operator's
`game/` against a published E900 attempt. Select the new binary and
its reviewed digest explicitly. Use a separate private directory for
each replay campaign.

```sh
python3 -IB "$src/actor_promotion.py" "$attempt" \
  --receipts .neural/replay-e940/verified \
  --exe .neural/linux-e940/trace7-sim --sha256 "$pin" --workers 1
```

A repeat authenticates the published archives again and skips exact
proofs already present. The two device snapshots may cover different
prefixes during training. Require both complete streams before using
this as terminal evidence. The check does not deploy the binary.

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
$env:PYTHONIOENCODING = 'utf-8'
python -B -c "import boto3, paramiko, psutil, requests; from botocore.config import Config; Config(request_checksum_calculation='when_required')"
if ($LASTEXITCODE) { throw 'Missing checkpoint or SSH dependencies' }
$run = '.neural/cloud-a'
$controller = @('-B','-u','bench/neural/cloud_train.py','--ssm-tools','F:\workspace\home_assistant\infrastructure\ssm',$run)
python -B bench/neural/cloud_bundle.py "$run/source.tar.gz"
python @controller prepare
python @controller offers
```

Set both environment variables and run the import check in the shell
that launches each background controller, including a waiter on an
existing lease. A controller that only verifies local plans can reach
handoff without importing the checkpoint libraries. In the Depth to
Credit handoff an older console had also written a non-UTF-8 preamble
before the first launch record. Use `controller_log.launches` when
checking those receipts. It skips the preamble and requires strict
UTF-8 for all launch and completion records.

Preparation freezes the local plans, uploads the two initial bundles and
tests a fresh restore and hashes before spending. Preserve the generated
archive across source changes. Rebuilding from a different checkout can
change its digest. The standalone `restore` command downloads the latest
committed data into a fresh attempt folder. It does not rent a machine.

### Windows operator fallback for a delayed Python startup

During E859, new Miniconda processes sometimes stalled before the
import checks. The running uploader and watchdog continued to work.
For the next command only, this desktop also has a uv-managed CPython
3.12 installation. In a fresh PowerShell process, start in the
original operator `game/` directory. Use the existing trusted packages
and the linked research scripts. Keep these paths local to the process.

```powershell
$env:TRACE7_OPERATOR_GAME = (Resolve-Path -LiteralPath '.').Path
$src = (Resolve-Path -LiteralPath '..\..\netrunner-neural\game\bench\neural').Path
$uv = "$env:APPDATA\uv\python\cpython-3.12.9-windows-x86_64-none\python.exe"
$env:PYTHONIOENCODING = 'utf-8'
$env:PYTHONPATH = "$env:LOCALAPPDATA\Trace7\tools\ssm\Lib\site-packages;$env:APPDATA\Python\Python312\site-packages;$env:USERPROFILE\miniconda3\Lib\site-packages"
& $uv -sSB -c "import boto3, paramiko, psutil, requests; from botocore.config import Config; Config(request_checksum_calculation='when_required',response_checksum_validation='when_required')"
if ($LASTEXITCODE) { throw 'Controller dependencies unavailable' }
foreach ($program in 'stream_follow','peer_follow','stride_plan','forecast_plan') {
  & $uv -sSB "$src\$program.py" --help
  if ($LASTEXITCODE) { throw "Cannot start $program" }
}
```

Use the same interpreter, flags and script directory for a subsequent
preflight. Keep the active claim, lease and watchdog. A slow import by
itself gives no evidence that the controller stopped. This path passed
the import and command checks and read both E859 generation 18 R2
markers. Both sizes and ETags matched and both local archives matched
the marker digests. This check did not launch a job or test a full
worker handoff.

## Run, recover and release

```powershell
python @controller run --max-hourly 0.25 --minutes 60
python @controller restore
python @controller prune
```

Only `run` rents. The single-GPU trainer reads back both latest bundles,
skips finished schedules and selects the cheapest eligible offer across
both GPU models. It requires 24 GB disk, at least eight effective CPU
threads, 24 GB host RAM,
direct SSH, CUDA 12.8 and sufficient advertised remaining duration.
For runs over an hour it also requires reported reliability of 98% or
higher. Allow up to 60 minutes for a [cold image load](https://docs.vast.ai/guides/instances/choosing/templates).
Every ten minutes the controller reports elapsed time and how long the
last build message has been unchanged. A single layer can take a long
time without a new message. Continuous offline status gets ten minutes.
Once running, direct SSH gets five minutes. Reconnects also get five
minutes. The lease deadline always takes precedence.

The first connection uses the direct public endpoint. After recording
the SSH host key, the controller can retry through the instance's
[Vast SSH proxy](https://docs.vast.ai/guides/instances/connect/ssh).
It compares the server fingerprint before authentication on every
reconnect. A different key aborts the connection. Only the assigned
Vast relay and port are eligible. Set `TRACE7_VAST_PROXY=1` on the
operator to prefer that path for an already pinned worker if direct
transfers stall. Both routes share one five-minute reconnect deadline.
When a new instance-only public key is propagating, the controller
retries authentication on the responsive route.

Opening an SSH channel gets 30 seconds. During SFTP setup the client
allows 90 seconds without incoming data. A remote command gets 120
seconds of silence, including its acknowledgement and exit status.
The transport also breaks a socket write after 90 seconds of continuous
backpressure. Incoming traffic can reset the silence timer. These
limits do not bound the duration of a progressing transfer, an idle
connection or a detached training job. Track bytes and verified
checkpoint age separately.

Set `TRACE7_SNAPSHOT_FAILOVER=1` on the operator before starting a
new controller to switch a slow, resumable snapshot to the other
pinned SSH route. After at least 90 seconds and 1 MiB in a measurement
window, a rate below 256 KiB/s with at least 32 MiB left allows one
switch per monitored job. A timeout or connection failure during
a measured read can use that switch too. The alternative must be
available. The client checks performance after completed reads. This
does not set a time limit on training or an entire transfer.

The operator checks the remaining transfer allowance before a
voluntary switch. Each retry still verifies the downloaded prefix
and charges the remaining bytes again before downloading. A concurrent
reservation can exhaust the allowance. The preference for the other
route applies only to the reconnect of this worker and SSH host key.
Existing controllers keep the code and environment they started with.

On a broken channel the dual controller can repeat read-only checks
of the detached job and renew the telemetry connection on the next
poll. A failed handoff probe on a seemingly active transport gets
one fresh pinned connection. The controller never repeats an
uncertain training launch on that basis.

The first dual worker took 1,944 seconds to reach running. Direct
SSH worked initially and then stopped returning a banner on new
connections. The relay reached both GPUs using the original fingerprint.
The controller resumed deployment on the same rental after checking
that neither lane had launched training. Preserve the original watchdog,
spending ledger and immutable experiment plan during such a handoff.

If the host times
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
completed queue grants a clean handoff to another queue using the same
number of GPUs.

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

For an observed project contract, a timeout, transient connection
failure, throttle or retryable server response during an inventory
read leaves the current deadline in force. The watchdog checks expiry
and explicit release while waiting to retry. Only a successful health
and terms check can extend the lease. An invalid identity, incomplete
inventory, failed TLS check or changed terms still triggers cleanup.
Once closing, the watchdog keeps reconciling the observed contract
until it confirms release, even if the provider outage lasts beyond
the initial submission grace period. This needs a running operator
and eventual provider connectivity. Billing can continue during an
outage.

* `lease.idle` means a healthy worker is ready for the next queue. The new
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
python -B -u bench/neural/cloud_queue.py --ssm-tools $ssm $nextQueue run --reuse-lease $receipt --wait-idle
python -B -u bench/neural/cloud_queue.py --ssm-tools $ssm $currentQueue run --reuse-lease $receipt --follow-job $job
python -B -u bench/neural/cloud_train.py --ssm-tools $ssm $owner release $receipt
```

Use `cloud_queue.py --wait-idle` to stage a successor while the current
single-GPU queue finishes. It requires `run --reuse-lease` with the original
project receipt. Omit new spending limits, `--native-first`, `--follow-job`
and repair options. The controller polls every ten seconds for `lease.idle`,
rechecks the plan digest and claims the ticket once. It exits on a repair
or interruption, a changed receipt, loss of supervision or lease expiry.
It cannot rent a replacement or upgrade a one-GPU contract. To move to
two GPUs, finish the current queue, release the single worker and verify
`lease.closed` and provider absence before renting again.

After each transfer interruption, the controller reconnects to the
pinned host. Within a snapshot it checks the SHA-256 of the downloaded
prefix before requesting the remaining bytes. It verifies the complete
digest and archive membership before publishing. A terminal result
supersedes a partial snapshot. The new archive starts at byte zero.
Check free disk space before staging another large queue. Prior
workspaces remain on the rented disk for recovery.

### Sending only new weights

For queues with large cumulative snapshots, set
`$env:TRACE7_SNAPSHOT_DELTA='1'` on the operator before launching the
controller. On the first transfer, a paired `submission_bench.py`
run with `--credit-order` can reuse identical checkpoint bytes that
already appeared earlier in that archive. The worker still creates and
compares both independent sets of updates before packing. Different
weights remain separate. Other jobs need a local checkpoint source.
Later transfers can reuse complete `.pt` files by SHA-256 and length
from the last local snapshot, or a previously verified reference under
`RUN/checkpoint-cache/JOB.tar.gz` in the same job's directory layout.
The optional cache must contain `reports/JOB.log`. It is a source of
bytes only. Only R2 receipts establish progress or allow skipping a job.

The operator sends the helper and content hashes via SSH after the
original worker packer has finished. This leaves pinned plans, games
and the training environment unchanged. The helper verifies the source
archive digest and sends every tar header and all non-weight data.
After checking the transfer digest, the operator reconstructs the full
tar, checks each referenced weight, the entire raw tar digest and the
job's expected contents. The gzip wrapper and its digest can differ from
the worker's. R2 receives the complete independently restorable archive
and still gets a full readback. If publication fails, retry against the
same prior generation. No checkpoint can depend on a deleted generation.

Allow space on the operator for the raw tar, the transfer and the
reconstructed archive alongside the previous snapshot. Extra hashing
and recompression can cost more than a full transfer on a fast link.
Leave the option unset for an ordinary full download.

After a delta arrives, two threads in one operator process account
for temporary space on the destination volume. Each estimates the
expanded tar plus the gzip output, allowing 1% plus 4 KiB for gzip
overhead up to the output cap. Leave another 64 MiB for small
operator records. If only one reconstruction fits, the second waits
for it to finish. This coordinates local builds within a process.
It cannot reserve filesystem blocks against other applications or
protect full downloads and prior wire transfers.

If there is too little room even without the peer, or the disk fills
during a rebuild, the operator logs local space pressure. It retries
from the same downloaded file after 30, 60 and 120 seconds. Persistent
failure keeps the last published generation and uses the interrupted
handoff. Check the local volume and remove expendable build caches
before following an interrupted job. Never delete a recovery archive
in order to rebuild its replacement.

Between local builds, preview the expendable Cargo debug caches in
`game/.neural` from `game/` with
`python -B bench/neural/prune_builds.py`. Repeat with `--apply` to
clear them. The default keeps profiles written in the last hour.
The tool checks Cargo markers and simulator fingerprints, skips
`cloud-*` directories and release profiles, and retains top-level
executables. It skips an entire profile on unexpected cache contents
or recent writes. The next debug build will recompile its dependencies.
Use the before and after volume readings to measure space recovered.
Hard links can make the sum of file sizes larger than the amount freed.

A local test on the two-round CPU Credit comparison sent 55,094,150
bytes for a 110,177,056-byte first snapshot. Two matching checkpoints
were referenced. The full raw tar SHA-256 matched after independent
reconstruction with an empty cache. Packing took 2.38 seconds and
restoration took 3.47 seconds on the Windows operator. These timings
exclude network and R2 operations. The change applies to newly started
controllers. The original dual Credit A run used full transfers.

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

If a previously pinned project worker is unreachable after its SSH
retries, including the final GPU probe, the operator checks the
provider contract, deadline, watchdog and rolling budget again.
A valid interrupted handoff writes only `lease.interrupted`. The
command still fails. Inspect the original attempt and detached
processes under the same plan and host key before continuing. If
the connection failed before any job started, there may be no
detached job to follow. Reconcile that state before issuing a
new launch. An interrupted handoff grants no renewal, fresh rental
or automatic retry. Already running operators keep their loaded
code until the next controller invocation.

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

The single-GPU worker launched under the original **$20** rolling-day
check keeps its original watchdog. The updated controller admits new
work under **$30 total per rolling 24 hours** across the project. Earlier
rentals still count. Moving to two GPUs does not reset the clock.

* Count elapsed rental time in the preceding 24 hours from project
  receipts, including setup, idle time and repairs. Add the entire
  prospective term, including on renewal. Use each contract's hourly
  limit once. On demand, `dph_total` already covers both GPUs and allocated
  disk. For single-GPU bids include the bid cushion and disk.
* Reserve $1.25 per GPU for every prior contract in the window and
  again for the prospective term. At $0.02/GB this allows 62.5 GB per
  GPU, including image traffic. Reserve another $1 total per day for
  R2 storage and requests.
* The dual controller requires one verified on-demand offer for two
  RTX 4090s or two RTX 5090s with at least 32 effective CPU cores,
  48 GB of host RAM and 48 GB of allocated disk. The hourly ceiling
  applies to that whole offer.

The dual transfer guard reserves up to 100 GB of staged SSH, direct R2 and
worker-to-worker file traffic combined per lease per rolling 24 hours. Both lanes
share `lease.traffic.json` across handoffs. Charge each planned transfer
in advance, including retries, with no refund on failure. The separate
R2 survey counts all listed objects in the dedicated bucket, including
orphan payloads. It refuses a total at or above 1 TB or an incomplete
listing. These are decimal units.

These local checks cannot enforce a provider spending cap. The ledger
excludes image pulls, protocol overhead and unrelated traffic. Storage
can grow between surveys. Operator outages and delayed release can
extend billing. Other Vast projects and account funding stay unchanged.

### Temporary dual-worker handoff

The ordinary limit remains $30. The authorized migration of a slow dual
host permits a temporary **$40 total** across both workers, including
overlap, storage and traffic. This requires explicit
`overlap=old_receipt` in both `cloud_vast.select_offer` and
`cloud_vast.launch`. Check the candidate with
`day_reservation(..., gpus=2, overlap=old_receipt)` **before** launch.
The calculation includes the earlier 24 hours plus both remaining
terms. A single new term is limited to $10 in compute and disk.
Recheck live prices with each submission. Neither the first watchdog
nor unrelated Vast projects change.

Only a healthy supervised predecessor with a matching ID, machine and
label can overlap. Require a different verified machine and country,
at least 200 Mbps advertised both ways, both GPUs on demand, and the
ordinary RAM, CPU, storage and traffic filters. No third project rental.
The operator serializes reservation, checks live inventory again after
starting the second watchdog, and can pin a specific eligible offer.
Test throughput using a bounded signed payload on the actual storage
path, check both GPU UUIDs and inspect the container CPU quota.

Fence the old scheduler and leave only its existing jobs and backups
there. Use fresh attempts for unstarted groups on the new host. Preserve
job order within each GPU lane, frozen inputs, plan hashes and control
namespaces. Never treat a staged deployment on a different host as a
receipt. A host-to-host recovery copy needs a separate traffic charge
on each end. Verify every destination SHA-256 before using it.

When the original stop would cut off recovery,
`handoff_budget.extend(vast, old_receipt, new_receipt, until)` quotes one
bounded extension. Use Unix seconds. The operator can commit the quote
after validation with `commit=True` while outside the renewal window.
Only the earlier project deadline changes, by at most three hours, and
it must stay before the replacement deadline. Release the old host as
soon as its jobs, terminal readbacks and handoff checks finish. Recheck
provider absence and retain its closed receipt for future accounting.

If old traffic allowances would force the replacement offline before
the first ordinary renewal, `handoff_budget.reallocate(vast, old_receipt,
new_receipt, until)` quotes a one-time move of unused rental time. Only
use it for this supervised handoff after confirming the predecessor is
closed and the provider shows only the replacement for this project.
The additional term is bounded by the predecessor's unused hourly
cost, the original approved reservation, and two hours. All traffic
charges and closed receipts stay in the ledger. Require the ordinary
$30 renewal quote to fit 15 minutes before the proposed stop. Recheck
and apply with `commit=True` outside the watchdog renewal window.
The independent watchdog continues to enforce the actual renewal
limit. Quotes include reserves and are not provider invoices.

For Rate C or Links A/B only, `endpoint_rescue.py pack JOB` in the
finished job directory produces a separate compact fallback. Transfer
its digest over the pinned channel, then check the downloaded file with
`python -B bench/neural/endpoint_rescue.py verify JOB FILE SHA256`.
It retains all ready records, action tapes, logs, control data, initial
transfers and final weights. It omits 30 intermediate checkpoints and
cannot authorize a complete queue receipt. Keep full recovery running.
For provisional Links panels save the authenticated worker report alongside
the archive as `JOB.json`. Run `python -B bench/neural/links_progress.py FOLDER`
from `game/`. The optional `--job links-a` or `--job links-b` reads one seed.
Check the final results with `link_replicates.py` on complete archives.

Use `retire_handoff.retire` on the trusted operator for a drained two-plan
handoff. Supply the old and new receipts and exact IDs, pinned original
host and campaign, and both (root, plan signature) pairs. Hold the old
transfer journals exclusively. The `stopped` callback must check that the
prior writers have exited and the old campaign stays fenced. The `verify`
callback must check all four complete scoped receipts, download and hash
their R2 payloads, compare local copies, and check both experiment reports.
Both callbacks must return true. The default is a preview. With
`commit=True`, recheck the plans, worker exits, GPU idleness and both
live leases before releasing only the original ID. Verify its absence and
the replacement's health. Keep the closed receipt for rolling accounting.

### Moving the project to a dual worker

Prepare a new frozen queue and a `lanes.json` containing two arrays of
job names in plan order. Each job belongs to one GPU. Keep each producer,
its dependent jobs and their isolated control cache on the same GPU.
Use separate deal namespaces for independent replications. Members of
one experimental pair must share controls and openings. Both devices
receive the same verified input archive and use distinct workspaces.
The lane map and telemetry source also enter the recovery key.

When both lanes have pending work, the operator transfers the common
`inputs.tar.gz` once into an isolated directory on the worker. It checks
the archive against the hash in the pinned job plan. Each trainer makes
its own regular copy and verifies it with that lane's manifest before
extraction. Recovery files still travel separately. The common file
remains available for a same-lease retry. A single pending lane still
uploads directly, and following a detached job never stages inputs.
The sampler begins after the common upload, so use operator timestamps
when measuring deployment overhead.

From `game/` on the trusted operator, set the SSM module path and the
original receipt path. These examples assume the configured operator
Python environment. The hourly ceiling is for the entire contract.

```powershell
$dual = @('bench/neural/dual_queue.py', '.neural/cloud-scratch-e115', '--ssm-tools', $ssmTools)
python -B -u @dual --migrate-from $singleReceipt --max-hourly 0.95
```

The controller waits for the prior supervised queue's clean idle ticket.
The migration validator currently covers the Submit B, Clock A and Rate A
archives. It restores terminal R2 records, checks the bytes, expected
arm and round sets, model hashes and continuation records, and requires
a suitable live offer within budget. It then claims the ticket and
releases only the original single worker. Local closure and provider
absence must both be confirmed before a new purchase. Offer availability
can change between those requests. A new attempt after a confirmed
release uses `--new --max-hourly 0.95`. An unresolved lease blocks purchase.

After launch, one supervisor maps physical GPU UUIDs to isolated
trainers and automatically starts the sampler below. Sampling files
are stored in the local attempt directory. A failed lane stops queuing
work on that device. Let the other lane finish. The controller retains
a healthy, supervised worker across the next queue and repairs. Use
`--reuse-lease $dualReceipt` to consume a clean idle or repair ticket.
For an uncertain exit, first inspect each unfinished lane. Only when the
first pending job on each already has its detached report, use
`--reuse-lease $dualReceipt --follow`. This checks the deployed plan
and follows the existing reports. It cannot start duplicate jobs on
an ambiguous exit. Use `--restore` alone to verify R2 results without
acquiring or claiming any worker.

To queue several experiments behind the active one, start a single
waiter with `--reuse-lease $dualReceipt --wait-idle` and append
`--then .neural/cloud-heads-e117` after the first queue's arguments.
Repeat `--then` in execution order. The operator pins every plan before
waiting. Each queue must finish both lanes and return the original worker
with a clean idle ticket. Changed inputs, a repair or an uncertain
interruption stop the sequence. This mode cannot acquire a new rental.

The earlier single-worker driver also supports `--wait-idle` with
`--reuse-lease` for a new queue on the same project host. It never
consumes an interrupted or repair ticket in this mode.

For a second dual plan, pass the new queue directory and
`--reuse-lease $dualReceipt --wait-idle` to `dual_queue.py`. The
waiting controller checks the plan again after the clean handoff.
It cannot purchase another machine. Use `--follow` only for a
separately inspected interrupted job.

For E115 compare both devices after the two benchmark receipts arrive.
Run `python -B bench/neural/dual_report.py ATTEMPT --controller LOG`
where LOG is the supervisor's standard output for that attempt.
The reader checks archive digests, workload, actions, referee results,
policy behavior and repeated updates before comparing time. It compares
the serialized dense and padded checkpoint hashes separately across
both devices. A followed job belongs to its original launch. The GPU
overlap summary covers all samples received so far for the specified
attempt, so read the original telemetry for a followed job.
The four repetitions per device use the same 432 openings.

### Reusing input files on the same worker

For a new `dual_queue.py` sequence with `--reuse-lease`, `--wait-idle`
and `--then`, add `--input-delta` to reconstruct later input archives
from the preceding four queues. To reuse an earlier controller's inputs
even for the first job, pass `--input-base EARLIER_QUEUE` once per
source, oldest first. With an explicit base, `--then` is optional.
Up to four distinct earlier queues can supply inputs. The controller
pins their plans without scheduling their jobs or transferring previous
results. Each later queue can use the four most recent predecessors.
Only newly launched controllers use these options. Existing comparisons
and plan hashes stay fixed.

The operator checks the earlier plan hashes and the worker's compressed
inputs. If the shared copy is missing or invalid, it checks the two GPU
directories for an intact copy of the same archive. It sends a member
index and the missing bytes, including each distinct literal once.
Member references use a base archive hash, position, size and content
digest. Nothing is extracted by name or loaded as a checkpoint.
The worker needs temporary space for unique expanded data and the new
compressed archive. The wire data and helper pass the normal transfer
budget and checksum checks. Input reconstruction publishes only a
byte-exact match, without overwriting an existing destination. The
operator then runs the full original archive verification before
deploying either lane.

An interrupted full upload retains its separate prefix-resume path.
Absent caches, an unprofitable bundle or a failed worker reconstruction
(including incompatible zlib output) use the normal full transfer.
Changes to a pinned local plan still stop deployment. This optimization
does not change the independent R2 checkpoint snapshots or require
storage credentials on the worker.

In order, a local rehearsal used the frozen Scratch, Board, Moves,
Heads, Context, Latents and Padding inputs. All seven compressed hashes
matched. With Scratch already present, using up to four earlier inputs
reduced the next six payloads from 844,869,865 to 44,987,565 bytes
(94.7% fewer bytes before helper and protocol overhead). Preparing
those six took 30.82 seconds and local reconstruction took 47.07
seconds. These are offline measurements. A separate Windows to Ubuntu
check with only Board and Moves cached rebuilt the 124,918,610-byte
Heads archive from a 57,690,141-byte delta. Which bases are available
matters for both the savings and the cost of rebuilding.

During the Moves GPU replay, a separate one-time preflight used the
existing Scratch, Board and Moves copies on the worker to stage
Heads, Context, Latents and Padding. The first check found no shared
Scratch input and stopped at the prepaid limit before sending a file.
Both slot copies matched. Using one verified copy, the worker rebuilt
all four compressed archives with the expected SHA-256 values.
This sent 656,369 bytes including the four helper uploads for
661,776,534 bytes of input. The 8 MB prepayment stayed charged in
the transfer ledger. Ordinary staging still rechecks the complete
input and charges its own full reservation when reusing a prefix.
Protocol overhead, jobs, checkpoints and R2 traffic are separate.
The earlier staging controller did not support `--input-base`.
For future runs use the single controller options above.

### Multi-update catalogue comparison

For the extension of E119, generate the workload once with the same
frozen TypeScript schedule as the original benchmark. Preserve card
order when copying registrations. Run the two commands concurrently
on separate devices in isolated worker directories. Use Scratch
at 245,760 games as the full v2 parent. The GPU controller masks
one distinct device per job.

```sh
bun bench/rust/policy_probe.ts --seed padding-d --rounds 4 --shards 1 --shard 0 > workload.json
python -B bench/neural/submission_bench.py workload.json .neural/padding-d-scratch --lane scratch --checkpoint .neural/long-f/scratch-245760.pt --transfer --exe EXE --runtime bun --device cuda --threads 6 --workers 12 --parallel 384 --catalogue-padding --pair dense-first --seed 53
python -B bench/neural/submission_bench.py workload.json .neural/padding-e-scratch --lane scratch --checkpoint .neural/long-f/scratch-245760.pt --transfer --exe EXE --runtime bun --device cuda --threads 6 --workers 12 --parallel 384 --catalogue-padding --pair padding-first --seed 53
```

One process per arm advances four rounds with two PPO passes each.
Do not restart the parent or shuffle generator between rounds.
The defaults without `--pair` remain four processes in ABBA order
and seed 17. For the new trial the two slots reverse the order so
each mode has one first launch. Keep 1,728 unique deals separate from
the four executions. Each round covers all 613 prints across the lists.

The worker checks accepted trajectories, repairs, audit decisions,
both epoch metrics and exact optimizer, model and continuation state
at every update. Only the treatment metadata may differ. Both reports
include per-round checkpoint digests. The worker saves a complete job
to the operator after both arms pass. An interruption can require a
full replay of this short timing job. It does not advance a promoted
policy or supersede any recovery checkpoint.

A four-game CPU smoke run in two successive rounds used the padded
arm first. All 2,447 steps and 1,293 voluntary choices agreed, with
zero recoveries. This verifies the reverse comparison order on short
real trajectories. GPU repeatability and speed need separate evidence.

On the operator run
`python -B bench/neural/dual_pair_report.py ATTEMPT --controller LOG --json`
using that attempt's controller transcript. The reader checks the
archived schedule in registration order, the local receipt digests,
each epoch and all rounds' tensor storage bytes. It never unpickles
remote weights. Typed parameter mappings and scalar continuation state
are checked on the worker. Compare first iteration, remaining iterations
pooled by elapsed time, and full process time separately. Inspect
telemetry for overlap before interpreting a concurrent rate.

### Dual-GPU telemetry

For a standalone measurement, run `gpu_load.py` in the same Linux container as both jobs. Supply the
physical `nvidia-smi` indices or full GPU UUIDs in job order. Each trainer
can see its own assigned GPU as CUDA device 0. Use fresh file paths.

```sh
python -u bench/neural/gpu_load.py sample telemetry.jsonl --devices 0,1 \
  --interval 2 --max-seconds 43200 --ready ready.flag --stop stop.flag \
  --busy-flags active0 active1
```

Start the sampler separately. Wait for `ready.flag` after the first valid
paired read. Create each active file when its job starts and remove it
when the job exits, including failures. Create `stop.flag` after both
finish. The 12-hour sampling limit is independent of lease expiry.
Run `python bench/neural/gpu_load.py summary telemetry.jsonl` offline.

Use `overlap` for samples with both files present before and after one
shared query. Compare against `all` to see startup and tail effects.
Report sample counts, errors, mean and p95 GPU utilization, GPU memory
and power, and the fraction of paired readings with both GPUs at least
80% or 90% busy. Container CPU cores used, throttling and RAM cover
both jobs together. CPU deltas use adjacent valid samples and exclude
gaps over two polling intervals. Missing counters appear as null.
Utilization samples cannot establish learning throughput. Count accepted
games and voluntary choices from both audited logs over the same elapsed
wall time, including recovery, PPO and saves.

### Migrated comparison queue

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
The two-arm [Heads B and C replications](architecture.md#replicating-direct-action-attention)
use `--heads scratch` with `queue_heads.py`. The recovery harness checks
the pinned Linux source bytes and records both AdamW groups in the
attention checkpoint. Partial backups contain completed training rounds.
On restore, all four development panels rerun with matched controls.
Keep both replicas in separate GPU workspaces with independent caches.

[Rate B and C](study.md#e173--replicate-the-native-scratch-learning-rate)
use `queue_rate.py` with two exact driver and worker pairings. Keep
the historical Rate A pair together. The new pair uses E160's worker
with overlap and padded catalogue gradients on both forks. Re-entry
checks the same pairing before each arm. Run the CPU preflight with
a fixed copy of the simulator since the trial rechecks its hash after
each development panel.

For Rate B/C, replace ATTEMPT with the directory name and use the
controller log that launched that particular attempt. The E173c
run below started under the Pointers handoff. During training,
check the [latest backed-up rounds](study.md#e225--verify-live-learning-rate-trials-from-completed-backups)
with the first command. The second requires both terminal archives
and measures paired gains.

```sh
python -B bench/neural/rate_progress.py .neural/cloud-rate-e173c/ATTEMPT --controller .neural/cloud-pointers-e164/after25.log
python -B bench/neural/heads_replicates.py .neural/cloud-rate-e173c/ATTEMPT --controller .neural/cloud-pointers-e164/after25.log --json
```

Check the paired first rollout, both learning rates, 16 round receipts
per arm, both PPO passes, credit reuse, and development controls
against the original games. The reader verifies opaque model hashes.
It relies on the worker for the internal optimizer and model checks.
The E117 Heads B/C command and output schema are unchanged.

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

### Compare collection and catalogue costs on the retained pair

E199 and E200 are independent disposable Scratch measurements. Each
uses two jobs on the same supervised dual worker after E186. Before
handing off, verify the prior controller's completion, pinned plans,
both terminal archives, original idle lease, watcher and current
project reservation. Keep the existing deadline and daily guard.
A failed timing comparison must never publish training weights.

For E199 use the E160 parent, ordered workload, build and simulator
with the new benchmark modules. Launch both orders on separate
devices, changing the output path for the second job.

```sh
python -B bench/neural/submission_bench.py workload.json .neural/actor-a-scratch --lane scratch --checkpoint .neural/long-f/scratch-245760.pt --transfer --exe EXE --runtime bun --device cuda --threads 6 --workers 12 --parallel 384 --catalogue-padding --actor-order stock-first --seed 53
```

Use `--actor-order actor-first` for slot 1. For E200 start from the
E186 source package with the new catalogue and index benchmark
modules, using iterations 0 and 1 on their respective slots.

```sh
python -B bench/neural/index_bench.py .neural/native-c2/scratch --exe EXE --iteration 0 --device cuda --runtime bun --repeat 2 --epochs 2 --audit-workers 12 --require-exact --arms padding padding-live padding-segment
```

Once the corresponding jobs finish, read their archived outputs on
the operator. Supply each real attempt directory and the controller
log which launched both sets of jobs.

```sh
python -B bench/neural/dual_pair_report.py ACTOR_ATTEMPT --controller CONTROLLER --load --json
python -B bench/neural/index_replicates.py CATALOGUE_ATTEMPT --controller CONTROLLER --json
```

The first report compares identical trajectories across four runs.
Read `devices[].arms[].actor.bands` for warm costs by batch size.
The second compares changes within each capture. Its timings exclude
collection and verification. See [E199 and E200](study.md#e199--time-collection-by-actual-dispatch-size)
for the CPU preflight and interpretation.

### Resume observation and actor comparisons

Run E208 and E209 on the retained dual worker, each with one
seed per device. Use the frozen package, including the matching
Linux simulator, Bun, registered lists and shared Scratch parent.
The `--link-order` and `--bounded-order` argument names select
`queue_links.py` and `queue_robust.py`, respectively. Do not use
a newer trainer to resume an earlier package. Bind each archive to
its own plan hash and worker. Each wrapper shares the committed
update format and resumes the unfinished arm, even when execution
order reverses on the second device.

Before the next handoff, verify the terminal archives for both jobs
against the corresponding launch and original plan. Retain the same
supervised worker and recheck contract, deadline, transfer allowance
and project reservation. Keep private storage credentials on the
operator. The comparison readers in [architecture.md](architecture.md#paired-tests-on-the-projected-observations)
operate on the operator's downloaded archives without loading model
objects or executing code from the remote worker.

### Older archives with a repeated Bun executable

The operator adds Bun as the first tar member. When importing an
existing manifest, the builder now removes `bun` from all additional
inputs before emitting the archive. The explicit Linux executable
is the only source. Keep strict path, order and duplicate checks
in the incremental reader.

For Pointers E164, Pooled E177 and Prefill E186 the already locked
archives contain a second copy of the same regular executable at
the end. Each member was checked against the pinned manifest, and
the two Bun copies have identical headers and SHA-256. Preserve
these plans. Use full staging without `--input-delta` or
`--input-base` for them and avoid using them as incremental bases.
This exception applies only to the verified historic bytes. Refuse
a changed member or an unexpected extra path.

The first Pointers handoff stopped in the local delta builder before
launching either worker process. Recheck the prior terminal archives,
the matching project repair ticket, original lease, plan and cost
guard. Resume that exact plan with `--reuse-lease` and full staging.
Wait for the clean idle handoff before starting the next queue. Input
staging is independent of verified checkpoint deltas. Keep incremental
checkpoint backups enabled. After a recovery, use the controller log
containing the actual terminal receipts for offline analysis.

When a full upload would delay a handoff, the trusted operator may
prepare unopened plans in a separate staging directory on the same
leased machine. Reserve bytes for each attempt before sending. Check
that the destination is absent and no attempt has started. Reconstruct
from verified inputs, compare both the length and the complete SHA-256
against the immutable plan, then publish without overwriting anything.
E213 reproduced the duplicate final Bun member for Pooled and Prefill
only, outside the incremental decoder. Keep the controller on its
regular full staging path. It verifies the existing remote prefix and
can send the full archive if the cache is absent. Never write into an
active attempt or reuse a partial result as a verified base.

### Stream independent dual plans while backing up

Use `stream_queue.Schedule` for **independent** work on an already supervised
dual rental. It never requests, extends or closes a rental. Keep the ordinary
`dual_queue` path for jobs that depend on a previous result or must start
together. A training win rate and a per-GPU learning time remain separate
from the time spent evaluating, packing, transferring and draining the queue.

The trusted operator owns the signed-in storage client, lease, pinned SSH
connection factory, two device UUIDs, immutable plans and traffic ledger.
Use one exclusive campaign lock plus one outbox under the ignored run
directory. A supervisor migrating from an active backup must first verify
that **both** trainers exited successfully and neither GPU is occupied.
Pin the earlier operator's exact claim, lease, host and a SHA-256 covering
the campaign and attempt mapping with
`cloud_lease.hold_stream(receipt, campaign_sha, host, claimed)`.
Check the resulting token with `check_stream` on every lease guard.
A matching hold survives a restart and blocks ordinary reuse even when
the old backup writes its idle ticket. It cannot delay the watchdog.
Keep the daily project and transfer limits in force across operators.
Allocate a bounded share of the existing ledger before overlapping
operators. Never give each operator a separate full daily budget.

Build each pair with `jobs_for(root, plan_hash, attempt, store)`. Supply
the same attempts and outbox on restart. Prepare and verify the pinned
payloads, devices and sampling on the retained host. The preparation
callback returns false for an existing live group that may only be
followed. Only permit new launches for confirmed clean deployments or
resumes with checked on-host manifests. The schedule stages one group
ahead. It recognizes a running job or a recorded exit after reconnecting.
A launch claim with no conclusive outcome requires inspection. Each lane
moves on after its terminal bytes are sealed on the worker and the
operator has durably queued them. The finish callback gathers joint
telemetry after both lanes have finished.

Watch `campaign.log` for `worker exit JOB STATUS UNIX_TIME` on the
first poll that detects an unexpected exit. The other GPU may still
be working. Check the failed worker and its last verified checkpoint
before resuming. Reattach one observer to the same attempt and
journal after repair. The first checkpoint check is due after ten
seconds, even with existing receipts. An unchanged count is skipped.

```python
plans = [jobs_for(root, pin, attempt, store) for root, pin, attempt, store in locked]
schedule = Schedule(plans, devices, outbox, connection, guard, budget, prepare, finish,
                    poll=12, period=300)
records = schedule.run()  # checks every terminal receipt and local archive
```

- The worker snapshots only committed rounds. A pending rename can be
  finished after checking the original size, checksums and job. Queue
  limits are eight pending archives and 6 GB in total. Optional intermediate
  freezes are deferred once half of either allowance is in use. A job
  has at most one pending intermediate. Terminal uploads always follow
  earlier generations for that job. An item being frozen can occupy
  additional space on either GPU's workspace until journal admission.
- The operator issues ten-minute [R2 signed requests](https://developers.cloudflare.com/r2/api/s3/presigned-urls/)
  through pinned SSH stdin. Only upload destinations under the owning
  plan and job are eligible. Small objects use one conditional PUT.
  From 8 MiB, normally send four 8 MiB ranges at a time with exact length
  and Content-MD5. The final part can be shorter. The recovery helper can
  explicitly vary concurrency from one to twelve on an impaired route. Never send bucket
  credentials or allow the worker to publish recovery records.
- For native trials the asynchronous freeze command runs the pinned
  packer's member selection and writes weights first, ordered by
  modification time and path, then logs and other evidence. Fix the gzip
  header timestamp. This makes new checkpoints tend to append to the
  compressed prefix. File timestamps never establish data identity.
- Before issuing worker grants for a subsequent generation, the operator
  compares cumulative SHA-256 hashes at complete 8 MiB boundaries. It
  verifies the whole local predecessor against its same-job receipt and
  checks its R2 size and ETag. Only the contiguous matching prefix can
  use [R2 UploadPartCopy](https://developers.cloudflare.com/r2/api/s3/api/).
  The operator requests the exact same offsets, confirms each part
  checksum and reconciles the listing. It sends no source credentials
  to the worker. A missing local predecessor or nonmatching prefix
  uses ordinary uploads. A changed remote object or bad part stops
  publication. Every completed object is a standalone gzip archive.
  Count `copied` separately from worker `ranges`. Only bytes crossing
  the worker connection need a worker traffic reservation.
- The multipart journal binds one upload ID to the target and ordered
  range checksums. On retry list the parts and skip only exact matches.
  A worker locks the source file before receiving any range grants.
  After a lost acknowledgement, recheck the lease and acquire that lock
  again to rehash the file. The operator reconciles R2's part numbers,
  sizes and digests before sending more data. Missing parts return to
  the bounded retry queue.
  The operator alone [completes with If-None-Match](https://developers.cloudflare.com/r2/api/s3/api/).
  A lost create acknowledgement before journaling can leave an empty
  upload for the bucket's incomplete-upload cleanup. A previous detached
  PUT is followed until definite failure or success, even past its
  original request expiry. A timeout alone cannot authorize duplication.
- On success the operator downloads **from R2**, verifies the full archive
  SHA-256, declared members and ready count, publishes and reads back the
  scoped receipt, then installs the local copy. The original outputs stay
  put. Only the exact verified transfer copy is retired on the worker.
  Keep three verified generations per job. The journal stores no URLs.
  Recovery verification does not replace independent simulator auditing
  or the protocol-specific evidence check before reporting results.
- Drain before handing back a healthy lease. Call `unhold_stream` with the
  matching token and `drained=True` only after the schedule and prior
  operator have finished. If the host is lost, use
  `async_cloud.reconcile(outbox, schedule.jobs)` on the trusted operator
  with the original pinned jobs and store. It can finish publication of
  committed objects without worker access. Missing or corrupt objects
  remain pending. Keep prior receipts and inspect the failed item before
  resuming. Never delete a journal, manufacture a job exit or infer a
  completed backup from a HEAD response.

## Follow an existing project queue with a fresh pair

`stream_follow.py` waits on one supervised on-demand dual worker.
Use an attempt directory named `attempt-` plus 32 lowercase hex digits
under the plan root in `.neural/`. Supply the original receipt, the
approved numeric instance ID, the pinned dual signature and the local
SSM tools path. Run from `game/` with the operator's interpreter.

```sh
python -B bench/neural/stream_follow.py ATTEMPT --receipt LEASE --instance ID --plan SHA --ssm-tools TOOLS
```

Without `--run` this verifies the local pins and supervision. Append
`--run` to wait for a clean handoff. Each GPU needs one nonempty lane.
Keep a producer, its consumers and any shared controls in the same
lane. For example, E253 runs a control, its matched treatment and
then the comparison on each device. The original jobs.json indices
remain fixed even if the two lanes interleave. Stage and verify the
whole lane in one GPU workspace. Jobs run in order on their device
and each freezes its own outputs before the next one starts. Backup
receipts may arrive in another order. Wait for any missing earlier
receipt before interpreting a report that requires a contiguous
prefix. First use checks there are no prior job receipts. The
controller has no rental, renewal or release path. The original
watchdog and rolling traffic ledger remain in force. A new lease or
a changed plan requires separate review.

For another pair behind a waiting controller, pass
`--after PREVIOUS_ATTEMPT` on both validation and execution. Point
to that controller's attempt directory after its `selection.json`
appears. Keep that selection and its pinned inputs in place. The
successor ignores any earlier idle tickets until its predecessor has
claimed the lease. The final claim checks the owner's path and digest
under the lease lock, even if the idle ticket bytes repeat. Use the
same arguments on restart. Only one successor should name each attempt.
On an ordered handoff, the successor can reuse files from up to four
earlier verified input bundles. An already staged exact archive skips the
transfer and its duplicate reservation. Partial uploads still go
through prefix verification.

### Keep uploads running across independent comparisons

For matched GPU pairs with independent inputs, append one
`--then ATTEMPT SHA` per additional plan, in execution order.
Pass the same list on restart. From `game/` with a supervised
worker, validate the plans first.

```sh
python -B bench/neural/stream_follow.py FIRST --plan SHA1 --receipt LEASE --instance ID --ssm-tools TOOLS --after PRIOR --then SECOND SHA2 --then THIRD SHA3
```

Add `--run` to lock every attempt and check each saved selection.
All attempts must be unused on first admission. They may already
have their original selection files, each pointing to the preceding
one. Keep one live operator. The first attempt owns the claim and
`outbox/` for the sequence. Each attempt has a matching `sequence.json`,
its own `campaign.log`, GPU telemetry, archives and separate R2 keys.
Point a later independent controller's `--after` to **FIRST**, the
owner. It waits through the final drain. The operator checks this
before pinning and again while waiting in case a sequence forms
later. A non-owner cannot publish a claim. If a waiting attempt has
already pinned the wrong member, retain its journal, check it never
claimed the lease and create a fresh attempt after the named head.
Leave the original sequence and its adjacent staging links intact.
If the machine is lost,
reconcile the first outbox with the mapping of jobs for every plan.

For the E549 independent waiter only, `peer_follow.py group` can
reload a corrected operator before the E546 handoff. Reuse the
original arguments with `--resume-wait` and omit `--run` for read-only
validation. Check that the old operator is still waiting on its
predecessor, then stop that waiter alone. Repeat with `--run` after
the old lock is released. Keep the same selection file and empty
upload lock. The operator rechecks the selection against the predecessor,
lease and sealed plan, then checks file identity under the exclusive
lock. A claimed or staged attempt requires ordinary recovery. E556
uses `peer_follow.py phase` and requires both verified E549 terminals.
E565 uses `peer_follow.py baseline` after both E556 terminals. Check
`baseline_plan.py --check` before staging. Read the original attempt
with `baseline_results.py ATTEMPT` after completion. Keep both arm
digests for every update to verify the selected Runner advantage,
including across sparse checkpoint restores.

E578 is a fixed-work timing experiment after E565. Use a fresh
attempt under `.neural/cloud-streams-e578`. Verify with
`python -IB bench/neural/streams_plan.py --check`. The launch digest is
`7073ece0a8dfc6ce7e3f5fe964d45698ef642ca7fefe5607751a04571b992ca9`.

```sh
python -B bench/neural/peer_follow.py streams ATTEMPT --after E565_ATTEMPT --receipt LEASE --instance ID --ssm-tools TOOLS
```

Append `--run` only once, after the packaged CPU check. Keep the
same project watchdog and transfer ledger. Wait for both E565
terminal receipts, their matching archives and the baseline report.
Use the ordinary verified window retirement path before staging.
The worker emits only timing and replay evidence. Preserve the
original job logs on any failure. A valid result must reproduce
all archived behavior and updates on both devices. Read
`streams.verified.json` or run `streams_report.py ATTEMPT`.

E593 follows E578 on the same two GPUs. It compares the existing
ordered actor with an actor that packs legal choices after attention.
Use a new attempt under `.neural/cloud-readout-e593`. Check the
package and rehearse it with CPU Torch before queuing it.

```sh
python -IB bench/neural/readout_plan.py --check
python -B bench/neural/readout_plan.py --cpu-smoke .neural/phase-e556/trace7-sim.exe
python -B bench/neural/peer_follow.py readout ATTEMPT --after E578_ATTEMPT --receipt LEASE --instance ID --ssm-tools TOOLS
```

The launch digest is
`17d6d231c74700561d323eb26e6418ddf31b2e3ea4d32b76a741aa2059b43868`.
Append `--run` once to the last command. At handoff the operator
reconstructs the E578 report from both archives and the device log
and checks the published summary. E578 and E593 have no checkpoint
outputs to retire. E593 requires all four original action streams and
both actors' identical output hashes. Read `readout.verified.json` or
run `python -IB bench/neural/readout_report.py ATTEMPT`. Report only
fixed-work actor timing. Exclude these games from training totals.

E599 resumes training after E593 on the same lease. Use a fresh attempt
under `.neural/cloud-tiling-e599`. Verify the E599 Linux binary from
the [study log](study.md) and the sealed E549 input archive. Use the
training Python with the local CPU packing libraries for both rehearsals.

```sh
python -IB bench/neural/tiling_plan.py --check
python -B bench/neural/window_rehearsal.py .neural/FRESH_A --exe WINDOWS_ACTOR --tiling --slot 0 --counts 5
python -B bench/neural/window_rehearsal.py .neural/FRESH_B --exe WINDOWS_ACTOR --tiling --slot 1 --counts 6
python -B bench/neural/peer_follow.py tiling ATTEMPT --after E593_ATTEMPT --receipt LEASE --instance ID --ssm-tools TOOLS
```

Omit `--check` only to assemble the package the first time. Append
`--run` once to the last command after rehearsal. The operator waits
for the original claim, checks the E593 report against both terminal
archives and the monitor, and keeps the lease and traffic guards. The
worker retains the two ordered PPO passes and records both candidate
partitions in every update. Use `python -IB bench/neural/tiling_results.py
ATTEMPT` on the terminal pair. Check the opening trajectory, initial
layout digests and first PPO pass before comparing playing strength.

E606 follows E599 and uses the E578 package as its base. Use
`bench/rust/union_pack.rs` from `40c26a23` to reproduce the pinned
library. Build on Linux with Rust 1.97.1 in the existing
`.neural/union-e604/linux-a` directory. Its pinned digest is
`13faa0a64e442bc3dd7424a818c0a5cd6e4ddd9b4753aedd07196a0e858aa92b`.
Use the matching E604 Windows library for rehearsal. From `game/`
run the first command on Linux and the rest on the operator.

```sh
rustc --edition 2024 --crate-type cdylib -O -C codegen-units=1 -C strip=symbols --out-dir .neural/union-e604/linux-a bench/rust/union_pack.rs
python -IB bench/neural/union_plan.py --check
python -IB bench/neural/union_plan.py --cpu-smoke .neural/phase-e556/trace7-sim.exe .neural/union-e604/union_pack.dll
python -B bench/neural/peer_follow.py union ATTEMPT --after E599_ATTEMPT --receipt LEASE --instance ID --ssm-tools TOOLS
```

Omit `--check` only for initial assembly. Confirm the rehearsal
and preflight pass and there is no existing launch before adding
`--run` once to the last command. The controller waits for E599,
checks the predecessor and retains the existing lease limits.
After both devices finish, run
`python -IB bench/neural/union_report.py ATTEMPT`. The report
compares repeated two-pass updates using the original GPU tapes.
Include the layout time when comparing the three variants.
These replays produce no training checkpoints.

E631 follows E606. Keep the old binary for its original study.
Build the extended library from `game/` in separate output
directories. Use Rust 1.97.1 on Linux for the first command. Check
that the SHA-256 is
`7da3a1e44de3eb871e3d0b6355de22e240ca8d672a5db71c2ebfce64bb117a56`.
Run the remaining commands on Windows.

```sh
rustc --edition 2024 --crate-type cdylib -O -C codegen-units=1 -C strip=symbols --out-dir .neural/encoder-e627/linux-a bench/rust/union_pack.rs
rustc --edition 2024 --crate-type cdylib -O -C codegen-units=1 --out-dir .neural/encoder-e627 bench/rust/union_pack.rs
python -IB bench/neural/encoder_graph_plan.py --check
python -IB bench/neural/encoder_graph_plan.py --cpu-smoke .neural/phase-e556/trace7-sim.exe .neural/encoder-e627/union_pack.dll
python -B bench/neural/peer_follow.py encoder ATTEMPT --after E606_ATTEMPT --receipt LEASE --instance ID --ssm-tools TOOLS
```

Omit `--check` only for initial assembly. For a fresh launch, verify
the rehearsal and preflight, check for an existing waiter and add
`--run` once. The existing E631 selection already has a waiter.
Leave the lease and predecessor intact. After both reports are
published, run `python -IB bench/neural/encoder_report.py ATTEMPT`.
Compare ordered dense, padded eager and padded CUDA graph timings
including layout and capture. The report requires matching eager
and graph updates, shuffles and coverage on both archived tapes.
These measurements isolate PPO. Only subsequent live training can
establish accepted games per hour and transfer.

To investigate recovered games before an experiment finishes, read a
published archive locally. The listener is a separate diagnostic
build. This command never updates a learner or a recovery point.

```sh
python -IB bench/neural/curve_recoveries.py ATTEMPT --exe LISTENER --sha256 PIN --window-job JOB
```

Only a successful check returns a `cursor`. On a later backup of
the same job add `--after CURSOR` to check just the newly committed
updates. Use a separate cursor for each job. An odd marker count
includes the leading lane's newest update. If the job, initial
weights, listener, referee or earlier receipts change, investigate
and check from the beginning without `--after`. Publication in flight
can fail the archive digest check. Wait for the receipt and retry.
The result covers recovery cases. Always use the study's terminal
verifier for the full training and strength report.

For an active two-job campaign, follow the local publications in
one process. Direct the output to a fresh file under an ignored
directory, separate from the controller's attempt folder.

```sh
python -IB bench/neural/watch_recoveries.py ATTEMPT --exe LISTENER --sha256 PIN --minutes 90 > .neural/FRESH.jsonl
```

The watcher reads complete publication lines every 15 seconds. It
checks each job's latest published archive with the same verifier
and remembers the last passing cursor for that job in memory.
Unchanged receipts cost a log read. When both terminal archives pass
it prints `{"both_terminal": true}`. At the polling deadline it
finishes any review in progress and reports whether both were seen.
Omit `--minutes` to inspect available receipts once.

On a game mismatch the watcher finishes the other published job
in the same poll and exits with the names of all failed jobs. Check
the JSONL case rows and stderr. A successful sibling keeps its own
cursor. A failed prefix never advances. A changed publication, pin
or other invalid evidence still interrupts the review immediately.
To resume one job supply its last successful cursor to
`curve_recoveries.py --after`.
A new watcher starts from the beginning of the latest archive. It needs
no cloud credentials and cannot change training, backup or teardown.

To move a large input transfer off the critical path of a later
independent run, first check the three consecutive attempt directories.

```sh
python -B bench/neural/cache_ahead.py RECEIPT ACTIVE MIDDLE FUTURE --instance ID --ssm-tools SSM_TOOLS
```

Use the trusted operator with its usual pinned SSH and traffic ledger.
Add `--transfer` only during training on ACTIVE. Both successors must
still be waiting on the same lease. The command transfers only a delta
against authenticated input members on ACTIVE. It refuses existing
destinations, checks space for the cache and verifies the complete
FUTURE input hash. The ordinary staging path checks the hash again
before use. The command creates no training lane or job claim. An interruption
leaves normal deployment responsible for the next attempt. The optional
transfer has an 80 MiB allowance inside the rolling traffic limit.

Both lanes must finish and journal their terminal snapshots before
the next paired deployment starts. The uploader continues in the
background under the shared eight-item and 6 GB limits. This keeps
the two GPUs on the same experiment during measurement. Individual
jobs within each lane advance independently. A failed training lane
breaks the wait on the other side. Preserve the lease hold and all
attempts for reattachment. The final handoff requires every accepted
job's terminal receipt and a matching local archive. Use a separate
handoff after verification when a new plan needs a previous plan's
outputs.

Before staging a fresh deployment the controller requires 12 GB free
on the worker. If immutable snapshots are still uploading in this
campaign, it waits for actual space, checking the lease, uploader
and filesystem every five seconds. With nothing pending it rechecks
once and stops if the threshold is still unmet. Keep the active
claim, reclaim verified duplicates and reattach the same sequence.

The standalone E844 trial reserves 7 GB for the two training
workspaces and 4 GB for the background uploader, with the same
eight-item ceiling. Its admission check requires the full 11 GB
after verified cleanup. The paired learners write 160 optimizer
states of about 31.3 MB each, plus the two deployments, histories
and reports. Keep the original limits for other plans.

E849 reserves 7 GB for training and 3 GB for uploads. Use
`peer_follow.py frontier` after verified E844. The two specific E844
and E849 launches cap a new Linux sparse pack at 512 MiB and
require 2 GiB free for simultaneous packs and a 1 GiB reserve.
Dense jobs retain the previous bounds. Keep the original claim and
deployment on errors. Reconnect its `stream_follow.py` process with
the same arguments and quoted bandwidth, then verify both completed
archives before handing off. Only an unclaimed, unchanged waiter
can use `peer_follow.py --resume-wait`.

The E851 staging helper can reuse all four retained E849 endpoint
files if the worker still holds the matching base. It verifies exact
content by SHA-256 before accepting a reconstructed package. Preserve
the E849 base and measured endpoints through the next handoff.

For E859 keep both E851 lane endpoints on each GPU through staging.
The relay delta can use the same slot's retained update 239 files as
the four parents. Both the size and SHA-256 must match. The controller
first reconstructs the entire pinned package locally. The worker
checks its own files and the reconstructed archive, with the existing
full-transfer fallback on a miss. An endpoint file alone never
authorizes training.

An admitted sparse run must have a supported recovery validator.
`cloud_queue.window_harness` checks this during plan admission and
again when validating an archive. Exercise both checks for a new job.
After an exhausted publication failure, the coordinator reports the
error on its next poll. Detached trainers can continue. A payload of
the right size still needs full verification and a matching marker.

For E1056, preserve the existing lease, selection, claim, deployed
files, outbox and pending payloads. After the old controller exits,
validate `stream_follow.py PLACEMENT_ATTEMPT --after CONTEXT_ATTEMPT
--receipt LEASE --instance ID --plan LAUNCH --ssm-tools SSM_TOOLS
--quoted-bandwidth` with the original arguments. Add `--run` once
for the same attempt. The durable journal keeps the original step and
digest. Verify each local archive, R2 marker and payload identity,
and confirm further periodic saves. Do not restage, start another
learner or retire the prior window a second time.

Keep running an existing lease from the original operator data directory.
When changing Git worktrees, run the new branch's scripts by absolute
path from the original game directory for reattachment. Verify both
uploaded manifests and the exact launch identity before starting a
single replacement controller. The scoped Git attributes retain the
deployed bytes of all 35 E851 worker scripts, including three historical
CRLF files. For E859 and E900, when running the linked branch's scripts
from the primary checkout's game directory, set `TRACE7_OPERATOR_GAME`
to that absolute working directory in the operator process. The plan
checks Git membership, reads reviewed sources from the linked branch
and keeps the existing operator's direct data paths. Clear the setting
for ordinary single-checkout use. Never copy a live watchdog lock or
mint a second claim to move an experiment.

The relay preflight checks up to four available prior input packages,
including the older E834 worker, before claiming the retained machine.
Actual staging checks the chain again. Missing optional packages are
skipped. A present package with a different identity must be repaired.

For E900 keep the E859 package and all four update 239 endpoints
until the authenticated handoff is complete. The endpoint delta uses
those same-device weights only after checking their lengths and
hashes. The operator and worker each reconstruct the signed package.
The ordinary delta and full-package routes remain available.

Use the same linked operator setting as for E859. Run these commands
from the original game directory with the linked scripts, pinned Bun
on PATH and the training Python on CPU.

* `stride_registration.py --generate` checks the full registration history.
* `stride_rehearsal.py --fixture --count 5 --deals --exe .neural/listener-e869/debug/trace7-sim.exe`
  uses temporary fixtures and cannot publish a launch.
* Once E859 has finished, use `stride_plan.py ATTEMPT --preview --deals`
  with that exact E859 attempt. Independently review both terminal
  archives, the four inherited optimizer states, workload hashes,
  verifier sources and resulting plan and launch hashes. Pin the two
  reviewed values before building the live package. The checked-in
  unsealed plan rejects publication. A CPU fixture hash is invalid.
* The `stride` group in `peer_follow.py` requires the original lease,
  verified relay result, capacity and transfer checks. Keep the
  watchdog and existing budget. A delayed upload keeps its worker
  copy. Bound the two snapshots to 768 MiB each, with 2 GB for the
  outbox and 7 GB reserved for training. On handoff remove only
  verified duplicate inputs and closed tapes. Keep the shared staging
  archives. The earlier publisher already retired surplus weights.
* `circuit_panels.py --stride --stage` prepares a separate output
  directory once. Keep the E859 scorer and Past in place, along with
  the E851 source manifest for its integrity check. The Stride grids
  have different deal IDs and empty control caches. Use
  `circuit_panels.py STRIDE_ATTEMPT --stride --follow` to score the
  starts, midpoints and endpoints on CPU. On the E943 Windows operator,
  add `--cpu-mask 0xffff` to a new `--follow` or `--play` launch with
  `CUDA_VISIBLE_DEVICES=-1`. This selects that i7-12700KF's 16 performance
  threads. Verify the topology before reusing the mask elsewhere.
  The optional mask applies only to this scorer and its descendants.
  The command checks the available CPUs and logs the original and
  effective masks to stderr before starting any panels.
  Check prefix progress with
  `stride_results.py STRIDE_ATTEMPT --progress` and use a terminal
  report for the verifier throughput comparison.

Before retiring E900 itself, review the new private referee tree
and the next consumer's dependencies. The E859 retirement list is
specific to E859 and cannot be applied to that larger package.

For E907 use the linked operator directory as above. The candidate
uses the E859 frozen package, the E905 Linux actor and two authenticated
E900 endpoints. Retain all three until the new package is verified.
Keep the E849 test fixtures for `forecast_rehearsal.py --fixture --deals
--count 5 --exe .neural/listener-e869/debug/trace7-sim.exe`. Hide CUDA
and use the training Python with `-IB` for the rehearsal. The CPU
fixtures cannot provide a live plan or authorize cleanup.

* For provisional paired verifier timing only, run
  `relay_activity.py STRIDE_ATTEMPT --stride`. It needs a continuous
  clock and 64 published updates per GPU for the first contrast.
  Always use the coordinator clocks and both complete receipts for
  the terminal decision.
* On the trusted Windows operator with memory for two expanded
  archives, set `TRACE7_VERIFY_PAIR=1` for a script invocation of
  `peer_follow.py` or `gate_activity.py` to check a terminal E859
  or E900 pair concurrently. Use a real script file so Windows
  can spawn the second validator. Omit the variable to run serially.
  Both paths require the same signed inputs and complete receipts.
  Time the actor and learner separately with `gate_activity.py
  STRIDE_ATTEMPT --capacity --frontier` on a complete monitor.
* After E900 closes, check its two final archives against both
  completion receipts and recompute `stride.verified.json`. Review
  `forecast_plan.py STRIDE_ATTEMPT --preview --deals` against that
  report. Only then set the two launch pins and build again without
  `--preview`. Check the result with `forecast_plan.py --check --deals`.
* E933 pins the deployed E900 attempt and selection in `stream_space.py`.
  The local allowlist verified 1,173 private files per device, including
  507 referee members (314,020,854 bytes for the whole private list).
  The private input tar adds 204,153,603 bytes per device. Require the
  independent worker preview to match 1,174 files and 518,174,457 bytes
  on each slot. Keep the shared staging archive and four libraries.
  Any replacement attempt requires a fresh review. Only a verified
  terminal report bound into the next sealed plan and exclusive claim
  allows retirement. The full manifest uses LZMA when necessary to fit
  the existing 60,000-character transport limit.
* Use the retained worker via `peer_follow.py` with the forecast
  group. Keep the existing lease, watchdog, daily budget and transfer
  gates. Reserve 7 GB live and 2 GB for uploads, up to 512 MiB per
  scoped frozen snapshot. Recheck the signed plan on reattachment.
  Once the operator has published snapshots, run
  `forecast_progress.py FORECAST_ATTEMPT` for E953. Each job reports
  waiting until its first two markers arrive. Check for matched
  openings on both devices. Investigate any mismatch before using
  the experiment. This check reads local receipts and never changes
  a job. Repeat the complete review when training ends.
  Compare the paired opening, midpoint and final panels with
  `forecast_results.py FORECAST_ATTEMPT`. Only a complete result
  can produce `forecast.verified.json`.

When reattaching, `stream_follow.py` selects the terminal reporter
before the job starts. This keeps the reader and its shared validator
from different checkouts or revisions from mixing at shutdown.
If the worker has already returned idle with both completed uploads
and only the local report failed, verify the final R2 receipts and
local archive digests first. In a fresh trusted operator process,
obtain `publish = stream_follow.terminal_reporter(attempt)` with the
exact resolved attempt path. For the supported courses, `publish()`
runs the full terminal verification, creates the missing receipt
exclusively and reads it back. Any conflicting receipt fails the
check. This recovery leaves the worker and all training jobs alone.

For a new Relay, Stride or Forecast continuation, the optional
`peer_follow.py --prepare` route combines local package creation,
full deal readback and preflight in one operator process. Preview
and review the pins first, including any inventory needed for
retirement. The target directory must still be absent. Use the
trusted operator Python with the pinned Bun on PATH. Keep controller
logs outside the new package directory. Use the same predecessor,
receipt, worker and attempt arguments as an ordinary launch.

* `--prepare` alone creates a verified local package and runs the
  admission checks without claiming or deploying the worker.
* `--prepare --run` goes directly through the same admission checks
  and the normal claim path. Use this after reviewing all inputs
  when deployment is authorized. A separate dry run would create
  the package first. For an existing package omit `--prepare`.
* The operator refuses an unsealed plan, missing prior receipt,
  existing package, changed readback or recovery flags in this mode.
  Inspect any package left on a failed post-build check. The existing
  retry and reattachment commands are unchanged.

E889 reuses the most recently verified terminal pair in the same operator
process. Every caller still checks the sealed package, parents, worker
pins, campaign, both full compressed archive hashes and the physical
file restrictions. Starting a new operator or passing a custom controller
forces full validation. Keep the independent R2 and local retention
checks in place. A saved JSON report cannot populate this cache.

For E844 use `peer_follow.py stream` after the verified E834 attempt.
Run the preflight without `--run` first. The project watchdog, transfer
ledger, lease deadline and $30 total daily ceiling still apply. Under
the exclusive claim, check the terminal R2 receipts and the local
archives. Retire only the preceding worker's 148 unscored intermediate
states, 480 archived training tapes and duplicated deployment files.
Keep the parent, update 16, 20 and 40 weights, all markers, staging
bases and complete local and R2 archives. Reattachment checks the
completed retirement record. Inspect interrupted deletion receipts
before continuing. Never remove a multiply linked input to make
a preview pass.

In a paired sequence, a mismatch can end a disposable
E254, E255 or E276 replay as a negative result. Both lanes must contain
only a single recognized timing script with no declared outputs.
Require exit code 1, a cleared activity marker, the exact script's
comparison error at the end of its log and no prior recovery record
or pending freeze. Verify the remote SHA-256 and retain the log as
`JOB.failed.log` in the attempt. The controller records `rejected`
in `campaign.log`. Never issue a completion receipt for that job
or use the rejected run in a speed comparison. Both lanes must
reach the barrier before starting an independent plan. Check the
evidence again on reattachment. The E304/E309 timing driver can
also reject an explicit CUDA allocator-limit failure, including
when run as a standalone pair. Require the nested CUDA error with
a reported GiB allowance and the final trainer failure. An unrelated
training exception, a physical OOM without that allowance, a declared
output, or an unpaired pipeline cannot take this path. Other errors
still stop the sequence.

### Stage and verify retained inputs

Stage large inputs ahead of the handoff where possible. A measured
Windows SFTP upload moved 13.99 MB in about nine minutes even while
direct worker uploads to R2 were healthy. Reconstructing an exact
125.25 MB package from the deployed actor and catalogue archives took
20.3 s including 58,213 bytes of traffic and SHA-256 verification.
Use `dual_queue.stage_inputs` with pinned bases and reserve transfer
bytes through the single lease controller. Preserve full hashes,
the original schedule and the isolated inputs directory. Do not
interrupt a running trainer to replace its inputs.

Keep the rolling `.traffic.json` file with its lease. The controller,
upload threads and any separate staging process serialize reservations
using the same OS lock on `.traffic.lock`. Leave the lock file in
place across restarts and replacements of the ledger. Reserve before
transfer and release the lock before network I/O. Older controllers
already running still use their original process-local lock. Stage
only between their transfer windows until they have drained.

Use the same command and attempt to reattach after inspection. The
controller holds an exclusive local lock. It records the lease digest,
attempt and plan before waiting. Both GPU lanes wait for verified
deployment before launch. If interrupted during staging, it checks
both workspaces for launch evidence, preserves unused partial uploads
in separate directories and verifies any existing sampler is ready.
An ambiguous sampler start requires inspection. After deployment the
controller checks both device assignments and payload hashes before
following the original jobs. Snapshot journals live under
`ATTEMPT/outbox`. Never delete a launch marker or discard a journal.
After an operator reboot, restore the original watchdog first and
check its lock. Reattach with the same head and complete `--then`
list. Keep all local packages, terminal archives and deployed inputs
until the entire chain drains. Recovery checks earlier plans even
when their own jobs have finished.

### Optional parallel R2 readback

The default uses a single GET per archive. For experiments with
large individual reads, set `TRACE7_R2_PARALLEL_READ=1` on the
operator before starting the controller. This affects archives at
least 256 MiB. Four workers read successive 8 MiB ranges. Each GET
requires the same ETag and checks the returned span, total size
and actual bytes. Hash and stage all bytes in order. A changed or
missing object, malformed range, short read or wrong SHA-256 prevents
publication. No credential or extra download goes to the trainer.

On either path, an interrupted botocore response now enters the
controller's bounded transport retry. Discard the partial stage,
recheck the existing upload and verify the whole archive again before
publishing. A malformed response, wrong hash or invalid archive still
stops publication. Keep the original claim and outbox on exhaustion.

E383's 1.87 GB terminal archives took 27.30 and 24.72 seconds
individually with a single GET, versus 13.72 and 20.42 seconds with
ranges. Alternate which path runs first. For both objects together
the parallel path ran first and took 20.42 seconds, then the two
ordinary GETs took 15.50 seconds. These measurements include local
staging and fsync. They exclude tar inspection and publication.
They depend on network load and possible caching. Keep single GETs
for the ordinary paired workflow. Both paths read every byte and
verify the same complete object hash.

### Reclaim completed worker checkpoints

For a drained standalone dual experiment with one native job per
device, use `retire_rounds.retire(ssh, attempt, protocol, store)`
from the trusted operator. Use an absolute checkout-local attempt.
Verify the pinned SSH host, devices and original lease, and exclude
reuse or reattachment first. Require the campaign's two terminal
receipts and the drained journal. The preview hashes both local
archives, checks each weight against the saved-update marker and
confirms that the matching previously read-back R2 objects retain
their ETags and sizes. Inspect the counts and bytes.

To apply, repeat with `commit=preview['token']`. This repeats the
checks, including terminal status and inactivity on the worker.
Only matching intermediate numbered weight files in each slot can
be removed. Keep the worker midpoints, endpoints, E398 and E428 update 16,
inputs, receipts, all local archives and all R2 generations. Missing
copies after interruption require a new preview. Never resume the
retired workspace. Use an intact recovery archive if needed.

For a completed `--then` chain with a deployed single-plan successor
on the original worker, use `retire_sequence.retire`. Pass the prior
attempt, the full ordered list of (attempt, protocol, store, validated
report path), successor (attempt, launch hash), pinned devices and
the operator's lease and device check. Use absolute paths. This helper
expects reports with two named repeats. It locks all completed attempts
and their shared outbox and checks every receipt before previewing
either deployment. Inspect each plan's expected file count, missing
count and bytes. On the second call pass the complete mapping of
launch hashes to preview tokens as `commit`. Recheck the surviving
copies after any interruption, since removals are per deployment.

### Reclaim deployed benchmark inputs

Use `retire_inputs.retire(ssh, root, launch)` to preview redundant
deployment files after the entire campaign drains. Check the launch
pin and lease, every upload journal entry and both terminal archives
against their campaign receipts. For a chain, inspect the head's
journal and require the same ordered sequence throughout. The tool
verifies the local package and each prospective worker file before
allowing deletion. It recognizes native trials, submission benchmarks,
phase timing and the E388 ordered catalogue trial. Leave an entire
deployment alone on any shared link or unexpected file identity.

Keep `seed=False` for packages used by later input deltas. Only set
`seed=True` on retired bases. Inspect the counts and sizes and repeat
with identical settings and `commit=preview['token']`. This keeps
dispatch evidence, outputs, local inputs, logs and R2 recovery files.

For a series of separate, single-plan claims, pass the absolute
`(attempt, launch)` pairs oldest first to
`retire_sequence.linear_inputs(receipt, token, devices, chain)`.
Include the **currently deployed successor** last. Check its live
claim, SSH host, devices, lease, watchdog and transfer allowance
throughout. The helper binds adjacent selections by digest, excludes
the successor and returns a seed flag per predecessor. The four most
recent staging bases keep their shared input archives. The caller must
also preserve any base explicitly reused outside this chain.

For each eligible pair with a completed independent report, preview
`retire_sequence.closed_inputs(ssh, folder, launch, store, seed=seed,
guard=check)`. Use that project's Scratch store. Save and check the
preview, then repeat with `preview=preview` to apply exactly that
inventory. Both calls lock the original attempt and outbox and check
their terminal records against local and R2 evidence. The second call
requires a matching preview and a zero-byte readback. Keep the
completed receipts locally. For shared outboxes use the sequence
procedure above.

E541, E542, E546, E549, E556, E565 and E599 also have copies of the
training parents in each deployment. Only the original plan, ordered
jobs, GPU assignments and matching parent hashes authorize those input
paths. E541 has four additional frozen peers. The verified package and
the worker's output checkpoints remain intact. Timing plans E578, E593,
E606 and E631 require their original launches and job definitions.

### Reclaim archived replay files

Use `retire_tapes.retire(ssh, folder, launch, store, devices=devices,
guard=check, report=report)` only for a closed, separately claimed
two-device Scratch study with a supported sparse archive. Pass the
absolute attempt folder, pinned launch, Scratch archive store, original
device IDs and absolute path to its independent verified report. In
`check()`, confirm the active successor claim, chain, lease, budget,
watchdog, SSH host and both devices. Exclude reattachment of the closed
deployment. Never pass the active attempt as the cleanup target.

Both terminal archives must be present locally and match their verified
R2 records, including unchanged payload metadata. Keep the original
deployment and journal locks during validation. Save the returned preview
and check its scope. A 40-round pair has 480 replay files. The 240-round
E542 and E712 pairs each have 2,880. The original E449, E455, E465, E475
and E484 reports may live beside the attempt directory under their exact
study names. Check both archive hashes and all window commitments
against the original report. Reject ambiguous copies.
Repeat the call with `preview=preview`. Before the first removal,
every batch must still match. Each batch covers at most 24 updates per
learner and checks the worker's exit files, update receipts, identities
and content hashes. Read back zero remaining targets after each batch.
Record the result. Inspect an interrupted operation before any further
cleanup. A missing target prevents a fresh full preview.

Only numbered workloads, choices and audits in the two original lane
directories are eligible. Keep the schedules, ready markers, checkpoints,
outcomes, control caches, reports, local archives and R2 recovery points.
Read the archive for future replay. Never resume a retired workspace.

If a successor with an existing claim failed the 12 GB preflight,
check that no controller is running and no staging or deployment marker
exists. Verify the stream, predecessor report, exact plan, budget and
available bytes again. Reattach with `stream_follow.run` under the
original attempt lock and owner, retaining the quoted bandwidth policy.
Do not claim a second worker or rerun predecessor retirement. Perform
the same report publication as `peer_follow.launch` after the run,
including its verified result, activity and traffic when available.

### Return a retained worker to the queue

The operator drains uploads and checks local terminal bytes before
returning the original idle ticket with `unhold_stream(return_idle=True)`.
The ticket is published under the project claim lock after removing
the stream hold. An interrupted publication can repeat the verified
drain under the original owner fence. An idle ticket from a previous
controller is unavailable while its stream hold is present.

For E236 run `rate_extension.py` first. The historical launch signatures
include literal worker file bytes. The E236 bundle uses CRLF for
`queue_catalogue.py` and `queue_rate.py`, LF for `queue_pack.py`,
`queue_native.py`, `queue_rate_halves.py` and `gpu_load.py`. Check
the exact signature before reuse, including after a checkout that
rewrites line endings.
