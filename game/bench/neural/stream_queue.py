"""Stream independent GPU lanes through immutable snapshots on one retained host.

A supervisor supplies the pinned SSH factory, lease checks, and deployment
function. There is deliberately no path to acquire a rental from this module.
"""
from concurrent.futures import ThreadPoolExecutor
import base64
from hashlib import sha256
import json
from pathlib import Path
import shlex
import sys
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
from async_snapshot import UploadQueue
import cloud_lease
import dual_queue as d
from queue_archive import QueueArchive


def jobs_for(root, pin, attempt, store):
    groups, key, _ = d.plan(root)
    if (pin != key or attempt.parent != root or not attempt.is_dir()
            or attempt.is_symlink() or store.run != root.name):
        raise ValueError('Unexpected plan or journal root')
    return [[async_cloud.Job(key, slot, index, spec, attempt, QueueArchive(store, spec['name'], key))
             for index, spec in group] for slot, group in enumerate(groups)]


def state(ssh, job):
    """No acknowledgement means unknown. A job can never launch twice."""
    base = 'reports/' + job.name
    answer = d.execute(ssh, f'cd {job.directory} && '
                       f'if test -f {base}.exit; then cat {base}.exit; '
                       f'elif test -f active{job.slot} && test -f {base}.log; then echo running; '
                       f'elif test -e {base}.log || test -d .once-{job.name}; then echo unknown; '
                       f'elif test -e active{job.slot}; then echo busy; else echo absent; fi')
    if answer not in ('running', 'absent', 'unknown', 'busy') and not answer.isdecimal():
        raise ValueError('Invalid job status')
    return answer


def launch(ssh, job, uid):
    wd = job.directory
    flag = wd + f'/active{job.slot}'
    harness = d.queue.harness_for(job.spec)
    argv = (['python', '-B', '-u'] + ([harness] if harness else []) + job.spec['args'])
    command = shlex.join(argv)
    # The directory claim survives a lost SSH acknowledgement. Unknown
    # outcomes are inspected on a new channel before any further action.
    base = 'reports/' + job.name
    prefix = (f'cd {wd} && ! test -e {flag} && ! test -e {base}.log && ! test -e {base}.exit && '
              f'mkdir .once-{job.name} && ' + d.environment(wd, uid))
    d.start(ssh, prefix, f"touch {flag} && trap 'unlink {flag}' EXIT && " + command, base)


# Only independent replay measurements that never produce weights.
PHASE_TRIAL = '.neural/recent-source/bench/neural/phase_bench.py'
INTERLEAVE_TRIAL = '.neural/actor-a-source/bench/neural/native_interleave.py'
MENU_OVERLAP_TRIAL = '.neural/actor-a-source/bench/neural/overlap_menu.py'
BOARD_TRIAL = '.neural/actor-a-source/bench/neural/board_trial.py'
BAG_TRIAL = '.neural/actor-a-source/bench/neural/bag_trial.py'
JOIN_TRIAL = '.neural/bounded-ab-source/bench/neural/queue_join.py'
JOIN_LAUNCH = '226e719044bd293124aaa195c5dedcdaf147b0d13a18772ee0bb47c2e1e7283b'
REPLAY_ERRORS = {
    BAG_TRIAL: b'RuntimeError: Changed actions, audits, PPO or complete checkpoint',
    BOARD_TRIAL: b'RuntimeError: Changed actions, audits, PPO or complete checkpoint',
    MENU_OVERLAP_TRIAL: b'RuntimeError: Changed actions, audits, PPO or complete checkpoint',
    INTERLEAVE_TRIAL: b'RuntimeError: Changed teacher-free actions, receipts, epochs or checkpoint',
    PHASE_TRIAL: b'RuntimeError: Trainer process failed',
    '.neural/time-a-source/bench/neural/edge_scatter.py':
        b'RuntimeError: Changed parameters, moments, metrics or FP32 probe',
    '.neural/time-a-source/bench/neural/partial_graph.py':
        b'RuntimeError: Graph changed PPO metrics, model, AdamW or FP32 probe',
    '.neural/time-a-source/bench/neural/slots_worker.py':
        b'RuntimeError: Changed behavior, histories or traffic',
}


# Only the inspected, output-free E593 measurement. These SHA-256 values
# include the full nested exception, trial name and GPU-specific directory.
READOUT_LAUNCH = '17d6d231c74700561d323eb26e6418ddf31b2e3ea4d32b76a741aa2059b43868'
READOUT_TRIAL = '.neural/streams-source/bench/neural/queue_readout.py'
READOUT_REJECTIONS = {
    'readout-593-a': 'd010a9960e6cb132707cb8d3b4f334138e53138d88b6e450f53bb0b061c3e5ad',
    'readout-593-b': '237aa5c42dcaecb8b07113a83300beaa586eef623d911faf62799c956188de49',
}


def _readout_job(job):
    slot = job.slot
    return (job.key == READOUT_LAUNCH and type(slot) is int and slot in (0, 1)
            and type(job.index) is int and job.index == slot
            and job.spec == dict(name='readout-593-' + 'ab'[slot],
                                 args=[READOUT_TRIAL, '--slot', str(slot)], outputs=[]))


def _join_job(job):
    slot = job.slot
    return (job.key == JOIN_LAUNCH and type(slot) is int and slot in (0, 1)
            and type(job.index) is int and job.index == slot
            and job.spec == dict(name='join-491-' + 'ab'[slot],
                                 args=[JOIN_TRIAL, '--slot', str(slot)], outputs=[]))


def check_join_failure(slot, raw):
    """Recognize only E491's failed CUDA module load before either timed arm."""
    if type(slot) is not int or slot not in (0, 1):
        raise RuntimeError('Unexpected join trial slot')
    command = ['/opt/conda/bin/python', '-IB', JOIN_TRIAL, '--slot', str(slot), '--preflight']
    outer = f"subprocess.CalledProcessError: Command '{command}' returned non-zero exit status 1.".encode()
    inner = b'RuntimeError: CUDA error: invalid device context'
    source = b"    return _cuda_load_module(binary.asm['cubin'], [meta.name])[meta.name]"
    cause = b'    raise RuntimeError(f"CUDA error: {error_message}")'
    trace = b'Traceback (most recent call last):'
    lines = raw.splitlines()
    if (trace not in lines or lines[-1] != outer
            or any(line.lstrip().startswith(b'{') for line in lines)
            or [line for line in lines[lines.index(trace):] if line and not line.startswith(b' ')]
               != [trace, inner, trace, outer]
            or [line for line in lines if b'Error:' in line] != [inner, outer]):
        raise RuntimeError('Unrecognized join preflight failure')
    before = lines[lines.index(trace):lines.index(inner)]
    if source not in before or cause not in before[before.index(source)+1:]:
        raise RuntimeError('Unrecognized join preflight source')


def collect_rejection(ssh, job, budget):
    """Preserve a negative result, separate from every success or recovery receipt."""
    if job.spec['outputs'] != [] or job.archive._records():
        raise RuntimeError('Cannot discard job outputs or earlier uploads')
    trial = job.spec['args'][0]
    if trial == JOIN_TRIAL and not _join_job(job):
        raise RuntimeError('Unexpected join trial specification')
    if trial == READOUT_TRIAL and not _readout_job(job):
        raise RuntimeError('Unexpected readout trial specification')
    expected = None if trial in (JOIN_TRIAL, READOUT_TRIAL) else REPLAY_ERRORS[trial]
    base = 'reports/' + job.name
    budget.reserve(100_000)
    data = d.execute(ssh, f'cd {job.directory} && test ! -e active{job.slot} && '
                     f'test -d .once-{job.name} && test ! -L {base}.exit && '
                     f'test "$(cat {base}.exit)" = 1 && test ! -L {base}.log && test -f {base}.log && '
                     f'test "$(stat -c%s {base}.log)" -le 65536 && sha256sum {base}.log && '
                     f'base64 -w0 {base}.log')
    header, payload = data.splitlines()
    raw = base64.b64decode(payload, validate=True)
    digest = sha256(raw).hexdigest()
    if not raw or len(raw) > 65536 or header.split() != [digest, base + '.log']:
        raise RuntimeError('Unrecognized or corrupted benchmark failure')
    if trial == JOIN_TRIAL:
        check_join_failure(job.slot, raw)
    elif trial == READOUT_TRIAL:
        if digest != READOUT_REJECTIONS[job.name]:
            raise RuntimeError('Unrecognized readout rejection')
    elif raw.splitlines()[-1] != expected:
        raise RuntimeError('Unrecognized or corrupted benchmark failure')
    if trial == PHASE_TRIAL:
        # A nested trainer can fail for many reasons. Only an allocator
        # limit in this no-output timing trial is a recognized negative.
        errors = [line for line in raw.splitlines() if b'Error: ' in line]
        if (len(errors) != 2 or not errors[0].startswith(b'torch.OutOfMemoryError: CUDA out of memory.')
                or b'GiB allowed;' not in errors[0] or errors[-1] != expected):
            raise RuntimeError('Unrecognized nested trainer failure')
    path = job.folder / (job.name + '.failed.log')
    if not path.exists():
        with path.open('xb') as out:
            out.write(raw)
    if path.is_symlink() or d.digest(path) != digest:
        raise RuntimeError('Changed rejection evidence')
    return digest


class Schedule:
    def __init__(self, plans, ids, journal, connection, guard, budget, prepare, finish, *, poll=10, period=240,
                 paired=False, upload_bytes=6_000_000_000):
        if type(upload_bytes) is not int or not 0 < upload_bytes <= 6_000_000_000:
            raise ValueError('Unexpected upload queue limit')
        self.upload_bytes = upload_bytes
        self.plans, self.ids = plans, ids
        self.journal, self.connection, self.guard = journal, connection, guard
        self.budget, self.prepare, self.finish = budget, prepare, finish
        self.poll, self.period = poll, period
        self.jobs = {(j.key, j.name): j for plan in plans for group in plan for j in group}
        if (not plans or len(ids) != 2 or ids[0] == ids[1] or any(len(plan) != 2 or not all(plan)
                or any(j.slot != slot or j.key != plan[0][0].key or j.folder != plan[0][0].folder
                       for slot, group in enumerate(plan) for j in group) for plan in plans)
                or len({p[0][0].key for p in plans}) != len(plans)
                or len(self.jobs) != sum(len(g) for p in plans for g in p)):
            raise ValueError('Expected distinct dual plans with isolated slots')
        self.lock = threading.Lock()
        self.stop = threading.Event()
        # Timing comparisons need the two lanes on the same workload.
        # Rendezvous on durable freezes only. Uploads continue independently.
        self.boundary = threading.Barrier(2) if paired else None
        self.rejected = {}
        self.probes = {plan[0][0].key for plan in plans
                       if all(len(lane) == 1 and lane[0].spec['outputs'] == []
                              and lane[0].spec['args'][0] in REPLAY_ERRORS for lane in plan)}
        # A standalone disposable timing pair also drains both lanes
        # and has no successor inside this schedule.
        if not paired and (len(plans) != 1 or
                           {lane[0].spec['args'][0] for lane in plans[0]} not in
                           ({PHASE_TRIAL}, {INTERLEAVE_TRIAL}, {MENU_OVERLAP_TRIAL}, {BOARD_TRIAL}, {BAG_TRIAL})):
            self.probes.clear()
        # E491 is not a general replay exception. Only its pinned, standalone
        # pair may retain a preflight failure instead of a terminal snapshot.
        if not paired and len(plans) == 1 and all(len(lane) == 1 and _join_job(lane[0]) for lane in plans[0]):
            self.probes.add(JOIN_LAUNCH)
        if not paired and len(plans) == 1 and all(len(lane) == 1 and _readout_job(lane[0]) for lane in plans[0]):
            self.probes.add(READOUT_LAUNCH)
        self.finished = {}
        self.setup = {}
        self.background = []

    def note(self, job, *fields):
        with self.lock:
            with (job.folder / 'campaign.log').open('a') as log:
                print(*fields, file=log)
            print(job.folder.parent.name, *fields, flush=True)

    def receipt(self, item, future):
        if future.exception() is not None:
            return
        self.log_receipt(item, future.result())

    def log_receipt(self, item, record):
        job = self.jobs[item.plan, item.job]
        fields = [job.name, 'completed' if item.terminal else 'backed up', item.step,
                  item.metadata['count'], item.digest]
        if (type(record.get('step')) is not int or type(record.get('complete')) is not bool
                or record != dict(step=item.step, complete=item.terminal, sha256=item.digest)):
            raise ValueError('Wrong upload receipt')
        log = job.folder / 'campaign.log'
        prefix = ' '.join(map(str, fields)) + ' '
        if not log.exists() or not any(s.startswith(prefix) for s in log.read_text().splitlines()):
            self.note(job, *fields, time.time())

    def submit(self, item):
        future = self.queue.submit(item)
        future.add_done_callback(lambda f: self.receipt(item, f))
        return future

    def run_job(self, job, allow_new):
        """Continue at an existing detached process, never after an ambiguous launch."""
        self.guard()
        history = [i for i in self.queue.items() if i.plan == job.key and i.job == job.name]
        failure = job.folder / (job.name + '.failed.log')
        rejected_before = failure.exists() or failure.is_symlink()
        if rejected_before and (history or (job.folder / (job.name + '.freezing')).exists()):
            raise RuntimeError('Conflicting snapshots and rejection evidence')
        uploading = None
        for item in history:
            job.check(item)
            uploading = self.submit(item)
        if history and history[-1].terminal:
            return
        step = history[-1].step + 1 if history else 1
        count = history[-1].metadata['count'] if history else 0
        # A detached job can advance for many updates while the operator
        # reconnects. Check for a new marker promptly even on reattachment.
        # freeze() ignores unchanged counts and the outbox gates still apply.
        check_at = time.monotonic() + 10
        can_save = (bool(d.queue.harness_for(job.spec)) or job.spec['args'][0].endswith('/scale.py')
                    or job.spec['args'][0] in ('.neural/response-source/bench/neural/queue_response.py',
                                               '.neural/mixed-source/bench/neural/queue_mixed.py'))
        announced = not allow_new or bool(history)
        if job.key == READOUT_LAUNCH and allow_new and not history:
            # Read back the original detached failures. Never run an already
            # exited measurement again even if its remote markers disappear.
            lines = (job.folder/'campaign.log').read_text().splitlines()
            if any(line.startswith('worker exit '+job.name+' ') for line in lines):
                if not _readout_job(job) or not any(line.startswith('worker exit '+job.name+' 1 ') for line in lines):
                    raise RuntimeError('Unexpected readout exit')
                announced = rejected_before = True
        failures = 0
        uncertain = 0
        pending = None
        intent = job.folder / (job.name + '.freezing')
        if intent.exists():
            announced = True
            started = json.loads(intent.read_bytes())
            if (type(started.get('step')) is not int or started['step'] < 1
                    or type(started.get('terminal')) is not bool):
                raise ValueError('Invalid interrupted freeze intent')
            if started['step'] == step:
                pending = started['terminal']
            elif started['step'] != step - 1:
                raise ValueError('Unexpected journal position for interrupted freeze')
            else:
                intent.unlink()
        while True:
            self.guard()
            try:
                with self.connection() as ssh:
                    while True:
                        self.guard()
                        # An exhausted upload fails the coordinator, while
                        # the detached trainers and durable outbox survive.
                        # Report it at the next poll even between saves.
                        self.queue.check()
                        # If a freeze lost its acknowledgement, first recover
                        # the exact same step and kind, even on subsequent exit.
                        if pending is None:
                            status = state(ssh, job)
                            if rejected_before and status != '1':
                                raise RuntimeError('Changed worker status after rejection')
                            if status == 'absent' and not announced:
                                self.queue.check()
                                if self.stop.is_set():
                                    raise RuntimeError('Prior lane stopped')
                                self.note(job, 'device', job.slot, job.name, time.time())
                                announced = True
                                launch(ssh, job, self.ids[job.slot])
                                self.note(job, 'starting', job.name, 'restored markers', 0, time.time())
                                time.sleep(2)
                                continue
                            if status in ('absent', 'unknown', 'busy'):
                                announced = announced or status != 'busy'
                                uncertain += 1
                                if uncertain > 3:
                                    raise RuntimeError('Uncertain detached job status')
                                time.sleep(self.poll)
                                continue
                            announced = True
                            if status == '0':
                                pending = True
                            elif (status == '1' and job.key in self.probes
                                  and not history and not intent.exists()):
                                digest = collect_rejection(ssh, job, self.budget)
                                with self.lock:
                                    self.rejected[job.key, job.name] = digest
                                self.note(job, 'rejected', job.name, digest, time.time())
                                return
                            elif status != 'running':
                                # The sibling may run much longer. Log the
                                # failure before the executor joins both lanes.
                                self.note(job, 'worker exit', job.name, status, time.time())
                                raise RuntimeError(f'{job.name} exited {status}')
                            elif (can_save and time.monotonic() >= check_at
                                  and (uploading is None or uploading.done())
                                  and self.queue.room_for_intermediate()):
                                self.queue.check()
                                pending = False
                            else:
                                failures = 0
                                time.sleep(self.poll)
                                continue
                        if not intent.exists():
                            async_cloud._remember(intent, dict(step=step, terminal=pending))
                        item = async_cloud.freeze(ssh, job, step, count, pending)
                        if item:
                            self.note(job, 'frozen', job.name, step, item.metadata['count'], item.size, time.time())
                            uploading = self.submit(item)
                            intent.unlink()
                            if item.terminal:
                                return
                            count = item.metadata['count']
                            step += 1
                        else:
                            intent.unlink()
                        check_at = time.monotonic() + (self.period if item else 45)
                        pending = None
                        failures = 0
            except Exception as exc:
                if not cloud_lease.transport_error(exc) or failures >= 4:
                    raise
                failures += 1
                self.note(job, 'retry status', job.name, type(exc).__name__)
                time.sleep(self.poll)

    def setup_for(self, i):
        with self.lock:
            if i not in self.setup:
                self.setup[i] = self.pool.submit(self.prepare, self.plans[i])
            return self.setup[i]

    def lane(self, slot):
        try:
            for i, plan in enumerate(self.plans):
                self.queue.check()
                self.guard()
                if self.stop.is_set():
                    return
                allow_new = self.setup_for(i).result()
                # One-plan lookahead for input upload. Workspaces are
                # independent and never consume the previous plan's outputs.
                if self.boundary is None and i + 1 < len(self.plans):
                    self.setup_for(i+1)
                for j in plan[slot]:
                    self.run_job(j, allow_new)
                with self.lock:
                    self.finished[i] = self.finished.get(i, 0) + 1
                    if self.finished[i] == 2:
                        self.background.append(self.pool.submit(self.finish, plan))
                if self.boundary is not None and i + 1 < len(self.plans):
                    try:
                        self.boundary.wait()
                    except threading.BrokenBarrierError:
                        if self.stop.is_set():
                            return
                        raise
        except Exception:
            self.stop.set()
            if self.boundary is not None:
                self.boundary.abort()
            raise

    def run(self):
        dispatch = async_cloud.Dispatcher(self.jobs, self.connection, self.budget, self.guard, self.note)
        with UploadQueue(self.journal, dispatch, max_jobs=8, max_bytes=self.upload_bytes,
                         retryable=cloud_lease.transport_error, retries=4, retry_delay=15) as self.queue:
            with ThreadPoolExecutor(3) as self.pool, ThreadPoolExecutor(2) as lanes:
                futures = [lanes.submit(self.lane, slot) for slot in range(2)]
                for f in futures:
                    f.result()
                for f in self.background:
                    f.result()
                records = self.queue.drain()
        # Future callbacks are notifications. Reconcile once synchronously
        # because a failed callback does not itself fail a Future.
        for item in self.queue.items():
            self.log_receipt(item, records[item.key])
        for job in self.jobs.values():
            rejected = self.rejected.get((job.key, job.name))
            if rejected is not None:
                path = job.folder / (job.name + '.failed.log')
                if (path.is_symlink() or d.digest(path) != rejected
                        or any(k[:2] == (job.key, job.name) for k in records)):
                    raise RuntimeError('Invalid rejected benchmark evidence')
                continue
            terminal, = [r for (key, name, _), r in records.items()
                         if key == job.key and name == job.name and r['complete']]
            if d.digest(job.folder / (job.name + '.tar.gz')) != terminal['sha256']:
                raise RuntimeError('Unverified terminal archive')
        return records
