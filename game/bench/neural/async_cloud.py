"""Freeze a job on Vast, journal it, then transfer directly to private R2.

The GPU scheduler never handles an R2 URL. Each dispatch gets a separate
authenticated connection and can continue while another job uses the GPU.
"""
from dataclasses import dataclass
import json
import os
from pathlib import Path
import re
import shlex
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import Item, UploadQueue
from checkpoint_archive import MAX_BYTES
from cloud_train import digest, execute
import cloud_queue
import direct_r2
import worker_parts
from dual_queue import directory_for

MULTIPART_BYTES = 8 * 1024**2


def filename(job, step):
    if not re.fullmatch('[a-z0-9-]{1,100}', job) or type(step) is not int or not 0 < step < 10**12:
        raise ValueError('Invalid snapshot identity')
    return f'snapshot-{job}-{step:012d}.tar.gz'


@dataclass(frozen=True)
class Job:
    key: str
    slot: int
    index: int
    spec: dict
    folder: Path
    archive: object

    @property
    def name(self):
        return self.spec['name']

    @property
    def directory(self):
        return directory_for(self.key, str(self.slot))

    def check(self, item):
        if (self.name != item.job or item.plan != self.key or item.slot != self.slot
                or item.name != filename(self.name, item.step) or item.size > MAX_BYTES
                or (self.name in cloud_queue.ANCHOR + cloud_queue.CONTEXT + cloud_queue.PLACEMENT + cloud_queue.AGE + cloud_queue.STITCH + cloud_queue.SEQUENCE + cloud_queue.UNROLL + cloud_queue.OUTLOOK + cloud_queue.CADENCE + cloud_queue.LAG + cloud_queue.ROUTE + cloud_queue.CACHE_JOBS and item.size > freeze_bound(self))
                or (self.name.startswith(('response-', 'mixed-')) and item.size > freeze_bound(self))
                or self.archive.scope != dict(job=self.name, plan_sha256=self.key,
                                              version=1, run=self.folder.parent.name)
                or not isinstance(item.metadata, dict) or not re.fullmatch(
                    '[0-9a-f]{32}', item.metadata.get('md5', ''))
                or type(item.metadata.get('count')) is not int or item.metadata['count'] < 0
                or item.metadata.get('attempt') != self.folder.name):
            raise ValueError('Unexpected frozen snapshot or destination')


# A dropped channel may leave an in-progress pack. Serialize packers per
# workspace, and reuse the exact sealed bytes if the acknowledgement was lost.
# Only this process touches queue_pack.py's scratch snapshot in this workspace.
_FREEZE_TEMPLATE = """
import fcntl, hashlib, json, os, runpy, shutil, subprocess, sys
idx,job,step,name,final,count,packer,manifest,limit=sys.argv[1:]
bound=int(limit)
if job in %s and bound!=768<<20:
    raise ValueError('Invalid cache limit')
if job in ('anchor-a','anchor-b','context-a','context-b','placement-a','placement-b','age-a','age-b','stitch-a','stitch-b','sequence-a','sequence-b','unroll-a','unroll-b','outlook-a','outlook-b','cadence-a','cadence-b','lag-a','lag-b','route-a','route-b') and bound!=512<<20:
    raise ValueError('Invalid staging limit')
if (bound==256<<20)!=job.startswith(('response-', 'mixed-')):
    raise ValueError('Invalid response limit')
if bound not in (256<<20,512<<20,768<<20,4<<30) or (bound==768<<20 and job not in %s):
    raise ValueError('Invalid staging limit')
if (hashlib.sha256(Path('queue_pack.py').read_bytes()).hexdigest()!=packer
    or hashlib.sha256(Path('jobs.json').read_bytes()).hexdigest()!=manifest
    or json.loads(Path('jobs.json').read_bytes())['jobs'][int(idx)]['name']!=job):
    raise ValueError('Unrecognized deployment')
target=Path(name)
marker=Path(name+'.json')
pending=Path(name+'.pending')
def sync_directory():
    fd=os.open('.',os.O_RDONLY)
    try: os.fsync(fd)
    finally: os.close(fd)
def info(p):
    h,m=hashlib.sha256(),hashlib.md5()
    with p.open('rb') as f:
        while b:=f.read(1048576):
            h.update(b)
            m.update(b)
    return dict(sha256=h.hexdigest(),md5=m.hexdigest(),size=p.stat().st_size)
with Path('.freeze.lock').open('a') as lock:
    fcntl.flock(lock,fcntl.LOCK_EX)
    if marker.is_symlink() or target.is_symlink() or pending.is_symlink():
        raise ValueError('Unsafe freeze path')
    if marker.exists() or target.exists():
        # Interrupted between the two renames: the pending receipt must
        # describe these exact bytes. Never repack an existing generation.
        receipt=marker if marker.exists() else pending
        if not target.is_file() or not receipt.is_file():
            raise ValueError('Unacknowledged freeze')
        record=json.loads(receipt.read_bytes())
        if (record['terminal'] is not (final=='complete') or type(record['count']) is not int
                or record!=dict(info(target),count=record['count'],terminal=record['terminal'])):
            raise ValueError('Invalid previously frozen generation')
        if receipt==pending:
            os.replace(pending,marker)
            sync_directory()
    else:
        if final=='complete' and Path('reports/'+job+'.exit').read_bytes().strip()!=b'0':
            raise ValueError('Incomplete job')
        # Reserve 1 GiB after both possible concurrent sparse packs.
        if shutil.disk_usage('.').free < (1<<30)+min(2*bound,4<<30):
            raise OSError('Insufficient staging room')
        if bound < (4<<30):
            import resource
            soft,hard=resource.getrlimit(resource.RLIMIT_FSIZE)
            if soft==resource.RLIM_INFINITY or soft>bound:
                resource.setrlimit(resource.RLIMIT_FSIZE,(bound,hard))
        spec=json.loads(Path('jobs.json').read_bytes())['jobs'][int(idx)]
        if job.startswith('response-'):
            result=response_snapshot(spec,final=='complete',int(count))
        elif job.startswith('mixed-'):
            result=mixed_snapshot(spec,final=='complete',int(count))
        elif spec['outputs'] and spec['args'][0].endswith('/native_trial.py'):
            result=native_snapshot(spec,final=='complete',int(count),runpy.run_path('queue_pack.py'))
        else:
            result=json.loads(subprocess.check_output(
                [sys.executable,'-B','queue_pack.py',idx,final,count]))
        if 'sha256' not in result:
            if final=='complete':raise ValueError('Missing terminal archive')
            print('{}')
            sys.exit(0)
        stage=Path('snapshot.tar.gz')
        record=info(stage)
        if result['sha256']!=record['sha256'] or record['size']>bound:
            raise ValueError('Invalid archive')
        record.update(count=result['count'],terminal=final=='complete')
        with stage.open('rb') as f:
            os.fsync(f.fileno())
        with pending.open('w') as f:
            json.dump(record,f)
            f.flush()
            os.fsync(f.fileno())
        sync_directory()
        if target.exists() or target.is_symlink():
            raise ValueError('Unacknowledged freeze')
        os.replace(stage,target)
        sync_directory()
        os.replace(pending,marker)
        sync_directory()
    print(json.dumps(record))
"""


def _freeze_script(required):
    # Format only the operator's fixed names. Keep the original inline
    # command byte-identical for already deployed courses.
    allowed = cloud_queue.CIRCUIT + cloud_queue.RELAY + cloud_queue.STRIDE + cloud_queue.CREDIT_STAGE + required
    return _FREEZE_TEMPLATE % (repr(required).replace(' ', ''), repr(allowed).replace(' ', ''))


_FREEZE = _freeze_script(tuple(name for name in cloud_queue.CACHE_JOBS if name not in cloud_queue.VOYAGE))
_VOYAGE_FREEZE = _freeze_script(cloud_queue.CACHE_JOBS)
_PACK = Path(__file__).with_name('native_snapshot.py').read_text(encoding='utf8') + _FREEZE


def freeze_bound(job):
    """Limit the two concurrent long training archives to the reserved workspace."""
    if job.name.startswith(('response-', 'mixed-')):
        if job.name.startswith('mixed-'):
            import mixed_deploy as plan
        else:
            import response_deploy as plan
        if (job.key == plan.LAUNCH and re.fullmatch('[a-f0-9]{64}', job.key)
                and type(job.index) is int and 0 <= job.index < len(plan.jobs())
                and plan.jobs()[job.index] == job.spec and job.slot == job.index % 2):
            return 256 << 20
        raise ValueError('Expected a pinned frozen-Runner assignment')
    if job.name in cloud_queue.CREDIT_JOBS:
        if job.name in cloud_queue.TRAVERSE:
            import traverse_plan as plan
            if cloud_queue.harness_for(job.spec) == 'queue_fork.py':
                import fork_plan
                plan = fork_plan.course(fork_plan.queue_fork.EXES.index(job.spec['args'][-1]))
            names = cloud_queue.TRAVERSE
        elif job.name in cloud_queue.ADVANCE:
            import advance_plan as plan
            names = cloud_queue.ADVANCE
        elif job.name in cloud_queue.VOYAGE:
            # Line replays Voyage's streams. The executable selects the
            # contract, then the run, launch and exact job must all agree.
            if cloud_queue.harness_for(job.spec) == 'queue_line.py':
                import line_plan as plan
            else:
                import voyage_plan as plan
            names = cloud_queue.VOYAGE
            if (type(job.slot) is not int or type(job.index) is not int
                    or job.slot != names.index(job.name) or job.index != job.slot
                    or job.folder.parent.name != plan.TARGET.name):
                raise ValueError('Unexpected Voyage snapshot assignment')
        elif job.name in cloud_queue.SUMMIT:
            import summit_plan as plan
            names = cloud_queue.SUMMIT
        elif job.name in cloud_queue.ASCENT:
            import ascent_plan as plan
            names = cloud_queue.ASCENT
        elif job.name in cloud_queue.REACH:
            import reach_plan as plan
            names = cloud_queue.REACH
        elif job.name in cloud_queue.GROW:
            import grow_plan as plan
            names = cloud_queue.GROW
        elif job.name in cloud_queue.SUSTAIN:
            import sustain_plan as plan
            names = cloud_queue.SUSTAIN
        elif job.name in cloud_queue.SWEEP:
            import sweep_plan as plan
            names = cloud_queue.SWEEP
        elif job.name in cloud_queue.CACHE_STAGE:
            import cache_plan as plan
            names = cloud_queue.CACHE_STAGE
        else:
            import credit_live_plan as plan
            names = cloud_queue.CREDIT_STAGE
        if (all(re.fullmatch('[a-f0-9]{64}', key or '') for key in (plan.PLAN, plan.LAUNCH))
                and job.key == plan.LAUNCH and cloud_queue.span_job(job.spec)
                and job.spec == plan.jobs()[names.index(job.name)]):
            return 768 << 20
        raise ValueError('Expected the sealed staging comparison')
    if job.name in cloud_queue.ANCHOR + cloud_queue.CONTEXT + cloud_queue.PLACEMENT + cloud_queue.AGE + cloud_queue.STITCH + cloud_queue.SEQUENCE + cloud_queue.UNROLL + cloud_queue.OUTLOOK + cloud_queue.CADENCE + cloud_queue.LAG + cloud_queue.ROUTE:
        if job.name in cloud_queue.ROUTE:
            import route_plan as plan
            names = cloud_queue.ROUTE
        elif job.name in cloud_queue.LAG:
            import lag_plan as plan
            names = cloud_queue.LAG
        elif job.name in cloud_queue.CADENCE:
            import cadence_plan as plan
            names = cloud_queue.CADENCE
        elif job.name in cloud_queue.OUTLOOK:
            import outlook_plan as plan
            names = cloud_queue.OUTLOOK
        elif job.name in cloud_queue.UNROLL:
            import unroll_plan as plan
            names = cloud_queue.UNROLL
        elif job.name in cloud_queue.SEQUENCE:
            import sequence_plan as plan
            names = cloud_queue.SEQUENCE
        elif job.name in cloud_queue.STITCH:
            import stitch_plan as plan
            names = cloud_queue.STITCH
        elif job.name in cloud_queue.AGE:
            import age_plan as plan
            names = cloud_queue.AGE
        elif job.name in cloud_queue.PLACEMENT:
            import placement_plan as plan
            names = cloud_queue.PLACEMENT
        elif job.name in cloud_queue.CONTEXT:
            import context_plan as plan
            names = cloud_queue.CONTEXT
        else:
            import anchor_plan as plan
            names = cloud_queue.ANCHOR
        if (all(re.fullmatch('[a-f0-9]{64}', key or '') for key in (plan.PLAN, plan.LAUNCH))
                and job.key == plan.LAUNCH and cloud_queue.window_job(job.spec)
                and job.spec == plan.jobs()[names.index(job.name)]):
            return 512 << 20
        raise ValueError('Expected a sealed paired pilot snapshot job')
    if job.name in cloud_queue.TEMPO:
        import tempo_plan
        if (all(re.fullmatch('[a-f0-9]{64}', key or '') for key in (tempo_plan.PLAN, tempo_plan.LAUNCH))
                and job.key == tempo_plan.LAUNCH and cloud_queue.window_job(job.spec)
                and job.spec == tempo_plan.jobs()[cloud_queue.TEMPO.index(job.name)]):
            return 512 << 20
        raise ValueError('Expected a sealed tempo snapshot job')
    if job.name in cloud_queue.FORECAST:
        import forecast_plan
        if (all(re.fullmatch('[a-f0-9]{64}', key or '') for key in (forecast_plan.PLAN, forecast_plan.LAUNCH))
                and job.key == forecast_plan.LAUNCH and cloud_queue.window_job(job.spec)
                and job.spec == forecast_plan.jobs()[cloud_queue.FORECAST.index(job.name)]):
            return 512 << 20
        raise ValueError('Expected a sealed forecast snapshot job')
    if job.name in cloud_queue.STRIDE and job.name == job.spec['name'] and cloud_queue.span_job(job.spec):
        import stride_plan
        if stride_plan.LAUNCH and job.key == stride_plan.LAUNCH:
            return 768 << 20
    if job.name in cloud_queue.RELAY and job.name == job.spec['name'] and cloud_queue.span_job(job.spec):
        import relay_plan
        if relay_plan.LAUNCH and job.key == relay_plan.LAUNCH:
            return 768 << 20
    if job.name in cloud_queue.CIRCUIT and cloud_queue.span_job(job.spec):
        import circuit_plan
        if job.key == circuit_plan.LAUNCH:
            return 768 << 20
    sparse = {
        '26f759e8dfd4c03122db0617179903257d858c31a190940a4eb4497fd8823a0b': ('stream-a', 'stream-b'),
        '2e34fcf271ea9e14cef124e782a4cbaf9b1b8de2d5a30a01874689fb78356480': ('frontier-a', 'frontier-b'),
    }
    if job.key in sparse and job.name in sparse[job.key] and cloud_queue.window_job(job.spec):
        return 512 << 20
    return MAX_BYTES


def freeze(ssh, job, step, count, terminal):
    name = filename(job.name, step)
    args = [str(job.index), job.name, str(step), name, 'complete' if terminal else 'partial',
            str(count), digest(Path(__file__).with_name('queue_pack.py')), digest(job.folder.parent / 'jobs.json')]
    script = _VOYAGE_FREEZE if job.name in cloud_queue.VOYAGE else _FREEZE
    pack = cloud_queue.window_loader(job.spec) + script if cloud_queue.window_job(job.spec) else _PACK
    if job.name.startswith('response-'):
        pack = Path(__file__).with_name('response_snapshot.py').read_text(encoding='utf8') + _FREEZE
    elif job.name.startswith('mixed-'):
        pack = Path(__file__).with_name('mixed_snapshot.py').read_text(encoding='utf8') + _FREEZE
    args.append(str(freeze_bound(job)))
    raw = execute(ssh, 'cd ' + job.directory + ' && ' + shlex.join(['python', '-IBc', pack, *args]))
    result = json.loads(raw)
    if result == {} and not terminal:
        return None
    if result['terminal'] is not terminal or result['count'] < count + int(not terminal):
        raise ValueError('Missing or regressed snapshot')
    item = Item(job.key, job.name, step, job.slot, name, result['size'], result['sha256'], terminal,
                dict(md5=result['md5'], count=result['count'], attempt=job.folder.name))
    job.check(item)
    return item


def _remember(path, value):
    with tempfile.NamedTemporaryFile('w', dir=path.parent, delete=False) as temp:
        json.dump(value, temp)
        temp.flush()
        os.fsync(temp.fileno())
    os.replace(temp.name, path)


def _accept(job, item, *, pins=None):
    def validate(path):
        if job.name.startswith(('response-', 'mixed-')):
            if job.name.startswith('mixed-'):
                from mixed_follow import validate_upload
            else:
                from response_follow import validate_upload
            return validate_upload(job, item, path)
        pin = cloud_queue.check_snapshot(path, job.spec, item.terminal, item.metadata['count'])
        if pins is not None:
            pins.append(pin)

    return job.archive.accept_external(item.step, job.folder / (item.job + '.tar.gz'), item.terminal,
                                       item.size, item.digest, validate)


def reconcile(journal, jobs):
    """Finish pending publications from R2 alone after losing the worker.

    Use the original outbox directory and trusted Schedule.jobs mapping. Only
    pending items undergo a full GET, archive validation and marker publication.
    Return the complete receipt map on success. Missing or invalid objects raise
    UploadFailed and remain pending, without blocking other jobs' recovery.
    No worker connection, upload grant, payload PUT or remote cleanup.
    """
    journal = Path(journal)
    if journal.is_symlink() or not (journal / 'uploads.json').is_file():
        raise ValueError('Expected an existing upload journal')

    def recover(item):
        job = jobs[item.plan, item.job]
        job.check(item)
        return _accept(job, item)

    with UploadQueue(journal, recover, workers=1, retries=0,
                     max_jobs=8, max_bytes=6_000_000_000) as queue:
        return queue.drain()


class Dispatcher:
    """Persist only the identity of the detached upload, never its authorization."""

    def __init__(self, jobs, connection, budget, guard, note, *, parallel=4):
        if type(parallel) is not int or not 1 <= parallel <= 12:
            raise ValueError('Expected 1 to 12 parallel ranges per snapshot')
        self.parallel = parallel
        self.jobs, self.connection, self.budget = jobs, connection, budget
        self.guard, self.note = guard, note

    def transfer(self, job, item, key):
        archive = job.archive
        path = job.folder / (item.name + '.transfer')
        if direct_r2.stored(archive, key, item.size):
            return
        with self.connection() as ssh:
            prior = json.loads(path.read_bytes()) if path.is_file() else {}
            if prior:
                if prior['digest'] != item.digest:
                    raise ValueError('Mismatched pending transfer')
                # No elapsed-time threshold authorizes a second write. Even
                # a very slow stream can finish after the grant has expired.
                status = prior['status']
            elif item.size >= MULTIPART_BYTES:
                self.note(job, 'multipart upload', item.job, item.step, item.size, time.time())
                options = {}
                if item.step > 1:
                    options.update(previous=job.folder / (item.job + '.tar.gz'),
                                   copied=lambda ns: self.note(job, 'copied', item.job, item.step,
                                                               len(ns), 'ranges within R2', time.time()))
                worker_parts.transfer(
                    ssh, self.budget, self.guard, archive, key, job.directory + '/' + item.name,
                    job.folder / (item.name + '.multipart'), item.size, item.digest,
                    lambda parts: self.note(job, 'ranges', item.job, item.step, *parts, time.time()),
                    parallel=self.parallel, **options)
                return
            else:
                self.guard()
                status = direct_r2.send(ssh, self.budget, archive, key, job.directory, item.name,
                                        item.size, item.digest, item.metadata['md5'])
                _remember(path, dict(status=status, digest=item.digest, start=time.time()))
                self.note(job, 'direct upload', item.job, item.step, item.size, time.time())
            if not re.fullmatch(r'put-[0-9a-f]{32}\.status', status):
                raise ValueError('Unexpected upload progress path')
            last = now = time.monotonic()
            next_check, previous = now + 30, 0

            def progress():
                nonlocal last, next_check, previous
                self.guard()
                now = time.monotonic()
                if now < next_check:
                    return
                next_check = now + 60
                text = execute(ssh, f'cd {job.directory} && tail -c 128 -- {status}')
                if 'result=' in text:
                    if direct_r2.stored(archive, key, item.size):
                        return
                    if not re.fullmatch(r'[0-9 ]*result=[a-zA-Z0-9]+', text):
                        raise ValueError('Invalid status response')
                    path.unlink(missing_ok=True)
                    raise OSError('Worker PUT failed or missing')
                values = text.split()
                if values:
                    n = int(values[-1])
                    if not 0 < n <= item.size:
                        raise ValueError('Invalid transfer progress')
                    if n > previous:
                        previous, last = n, now
                if now - last > 900:
                    raise TimeoutError('No transfer progress, keep following original PUT')
            direct_r2.wait(archive, key, item.size, seconds=7200, check=progress)

    def __call__(self, item):
        self.guard()
        job = self.jobs[item.plan, item.job]
        job.check(item)
        archive = job.archive
        key = archive._payload(dict(step=item.step, sha256=item.digest))
        self.transfer(job, item, key)
        if cloud_queue.span_job(job.spec):
            import span_retire
            pins = []
            record = _accept(job, item, pins=pins)
            pin, = pins
            self.guard()
            with self.connection() as ssh:
                self.budget.reserve(65536)
                retired = json.loads(execute(ssh, span_retire.command(job, item, pin)))
            self.note(job, 'retired', item.step, retired['count'], retired['files'], retired['bytes'])
        else:
            record = _accept(job, item)
            if job.name.startswith(('response-', 'mixed-')):
                if job.name.startswith('mixed-'):
                    import mixed_retire as retirement
                else:
                    import response_retire as retirement
                self.guard()
                with self.connection() as ssh:
                    self.budget.reserve(65536)
                    retired = json.loads(execute(ssh, retirement.command(job, item, record)))
                self.note(job, 'retired', item.job, item.step, retired['count'], retired['files'], retired['bytes'])
        # The payload and its marker have passed full readback, and the
        # previous local generation was replaced atomically. A lost cleanup
        # acknowledgement cannot invalidate or republish the recovery point.
        try:
            with self.connection() as ssh:
                execute(ssh, f'cd {job.directory} && test ! -L {item.name} && '
                        f'echo "{item.digest}  {item.name}" | sha256sum -c --quiet - && unlink {item.name}')
        except Exception:
            self.note(job, 'leaving verified remote copy', item.job, item.step)
        return record
