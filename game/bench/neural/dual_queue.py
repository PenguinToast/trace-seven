"""Supervise two independent queues on one leased host, one GPU per queue."""
import argparse
from concurrent.futures import ThreadPoolExecutor, wait
import hashlib
import json
from pathlib import Path
import re
import sys
import tempfile
import threading
import time
from uuid import uuid4

import cloud_lease as lease
import check_handoff
import cloud_queue as queue
from cloud_train import IMAGE, archives, credentials, digest, execute, receive, stage, start, workspace
from cloud_traffic import TransferBudget, check_archive_usage
import cloud_vast as v
import gpu_load
from queue_archive import QueueArchive


DISK = 48
MINUTES = 360
HERE = Path(__file__).resolve().parent


def partition(jobs, lanes):
    """Each job has one owner. Never split a cache or a producer from its consumers."""
    if (not isinstance(lanes, list) or len(lanes) != 2
            or any(not isinstance(lane, list) or not lane for lane in lanes)):
        raise ValueError('Expected two nonempty ordered job lists')
    if any(j['name'] in queue.SHARED for j in jobs) and lanes != [[name] for name in queue.SHARED]:
        raise ValueError('Expected the fixed E721 parent and treatment order')
    if any(j['name'] in queue.MECHANICS for j in jobs) and lanes != [[name] for name in queue.MECHANICS]:
        raise ValueError('Expected the fixed E770 parent and treatment order')
    if any(j['name'] in queue.BALANCE for j in jobs) and lanes != [[name] for name in queue.BALANCE]:
        raise ValueError('Expected the fixed E786 parent and treatment order')
    if any(j['name'] in queue.MENU_COST for j in jobs) and lanes != [[name] for name in queue.MENU_COST]:
        raise ValueError('Expected the fixed E803 parent and treatment order')
    if any(j['name'] in queue.LATE for j in jobs) and lanes != [[name] for name in queue.LATE]:
        raise ValueError('Expected the fixed E834 delayed origins')
    if any(j['name'] in queue.INTERACTION for j in jobs) and lanes != [[name] for name in queue.INTERACTION]:
        raise ValueError('Expected the fixed E815 parent and treatment order')
    if any(j['name'] in queue.STREAM for j in jobs) and lanes != [[name] for name in queue.STREAM]:
        raise ValueError('Expected the fixed E844 parent and upload order')
    if any(j['name'] in queue.FRONTIER for j in jobs) and lanes != [[name] for name in queue.FRONTIER]:
        raise ValueError('Expected the fixed E849 parent and descriptor order')
    if any(j['name'] in queue.SUSTAIN for j in jobs) and lanes != [[name] for name in queue.SUSTAIN]:
        raise ValueError('Expected the E1148 endpoint order')
    if any(j['name'] in queue.GROW for j in jobs) and lanes != [[name] for name in queue.GROW]:
        raise ValueError('Expected the E1201 endpoint order')
    if any(j['name'] in queue.CADENCE for j in jobs) and lanes != [[name] for name in queue.CADENCE]:
        raise ValueError('Expected one matched Cadence pair per device')
    if any(j['name'] in queue.OUTLOOK for j in jobs) and lanes != [[name] for name in queue.OUTLOOK]:
        raise ValueError('Expected one matched Outlook pair per device')
    if any(j['name'] in queue.UNROLL for j in jobs) and lanes != [[name] for name in queue.UNROLL]:
        raise ValueError('Expected one matched Unroll pair per device')
    if any(j['name'] in queue.SEQUENCE for j in jobs) and lanes != [[name] for name in queue.SEQUENCE]:
        raise ValueError('Expected one matched Sequence pair per device')
    if any(j['name'] in queue.STITCH for j in jobs) and lanes != [[name] for name in queue.STITCH]:
        raise ValueError('Expected one matched Stitch pair per device')
    if any(j['name'] in queue.TRAVERSE for j in jobs) and lanes != [[name] for name in queue.TRAVERSE]:
        raise ValueError('Expected the E1343 endpoint order')
    if any(j['name'] in queue.ADVANCE for j in jobs) and lanes != [[name] for name in queue.ADVANCE]:
        raise ValueError('Expected the E1442 endpoint order')
    if any(j['name'] in queue.VOYAGE for j in jobs) and lanes != [[name] for name in queue.VOYAGE]:
        raise ValueError('Expected the E1505 endpoint order')
    if any(j['name'] in queue.SUMMIT for j in jobs) and lanes != [[name] for name in queue.SUMMIT]:
        raise ValueError('Expected the E1293 endpoint order')
    if any(j['name'] in queue.ASCENT for j in jobs) and lanes != [[name] for name in queue.ASCENT]:
        raise ValueError('Expected the E1268 endpoint order')
    if any(j['name'] in queue.REACH for j in jobs) and lanes != [[name] for name in queue.REACH]:
        raise ValueError('Expected the E1239 endpoint order')
    if any(j['name'] in queue.SWEEP for j in jobs) and lanes != [[name] for name in queue.SWEEP]:
        raise ValueError('Expected the E1100 verifier order')
    if any(j['name'] in queue.CACHE_STAGE for j in jobs) and lanes != [[name] for name in queue.CACHE_STAGE]:
        raise ValueError('Expected the E1027 staging order')
    if any(j['name'] in queue.CREDIT_STAGE for j in jobs) and lanes != [[name] for name in queue.CREDIT_STAGE]:
        raise ValueError('Expected the E991 staging order')
    if any(j['name'] in queue.CONTEXT for j in jobs) and lanes != [[name] for name in queue.CONTEXT]:
        raise ValueError('Expected one matched context experiment per device')
    if any(j['name'] in queue.ANCHOR for j in jobs) and lanes != [[name] for name in queue.ANCHOR]:
        raise ValueError('Expected one matched replay experiment per device')
    if any(j['name'] in queue.TEMPO for j in jobs) and lanes != [[name] for name in queue.TEMPO]:
        raise ValueError('Expected the fixed E983 matched pair order')
    if any(j['name'] in queue.FORECAST for j in jobs) and lanes != [[name] for name in queue.FORECAST]:
        raise ValueError('Expected the fixed E907 matched pair order')
    if any(j['name'] in queue.STRIDE for j in jobs) and lanes != [[name] for name in queue.STRIDE]:
        raise ValueError('Expected the E900 continuation order')
    if any(j['name'] in queue.RELAY for j in jobs) and lanes != [[name] for name in queue.RELAY]:
        raise ValueError('Expected the E859 continuation order')
    if any(j['name'] in queue.CIRCUIT for j in jobs) and lanes != [[name] for name in queue.CIRCUIT]:
        raise ValueError('Expected the fixed E851 lineage and rate order')
    owner = {name: i for i, lane in enumerate(lanes) for name in lane}
    if (sum(map(len, lanes)) != len(owner) or len(owner) != len(jobs)
            or set(owner) != {j['name'] for j in jobs}):
        raise ValueError('Expected every job exactly once')
    outputs = {}
    for job in jobs:
        i = owner[job['name']]
        paths = list(job['outputs'])
        args = job['args']
        if '--control-cache' in args:
            paths.append(args[args.index('--control-cache') + 1])
        for path in paths:
            if not re.fullmatch(r'\.neural/[a-z][a-z0-9-]+', path) or outputs.setdefault(path, i) != i:
                raise ValueError('Shared output or control cache across GPUs')
    groups = [[], []]
    for idx, job in enumerate(jobs):
        i = owner[job['name']]
        if any('.neural/' in arg and not queue.safe(arg) for arg in job['args']):
            raise ValueError('Expected canonical workspace paths')
        if any(outputs.get('/'.join(arg.split('/')[:2]), i) != i for arg in job['args']):
            raise ValueError('Job needs another GPU lane output')
        groups[i].append((idx, job))
    if [[j['name'] for _, j in g] for g in groups] != lanes:
        raise ValueError('Lane must preserve the frozen plan order')
    return groups


def plan(root):
    jobs, original, payload = queue.plan_inputs(root)
    lanes = root / 'lanes.json'
    groups = partition(jobs, json.loads(lanes.read_bytes()))
    sampler = HERE / 'gpu_load.py'
    key = hashlib.sha256(('dual-v1:' + original + digest(lanes) + digest(sampler)).encode()).hexdigest()
    return groups, key, [*payload, lanes, sampler]


def verify_finished(root, store):
    """Read back every terminal result against the pinned previous queue before migration."""
    jobs, key, _ = queue.plan_inputs(root)
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        for job in jobs:
            target = Path(tmp) / (job['name'] + '.tar.gz')
            record = QueueArchive(store, job['name'], key).restore(target)
            if not record or not record['complete'] or digest(target) != record['sha256']:
                raise RuntimeError('Previous queue missing a verified terminal archive')
            marks = queue.contents(target, job)
            if marks != check_handoff.validate(target, job):
                raise RuntimeError('Previous archive lacks committed rounds')
            print('restored', job['name'], marks, record['sha256'], flush=True)
            target.unlink()


def preflight(vast, root, ceiling):
    best, rate = v.select_offer(vast, root.parent, DISK, MINUTES, ceiling, market='on-demand', gpus=2)
    reserved = v.day_reservation(root.parent, time.time(), MINUTES, rate, gpus=2)
    print('dual preflight', best['gpu_name'], 'effective CPUs', best['cpu_cores_effective'],
          'disk-inclusive hourly', rate, '24h compute and disk', 24 * rate,
          'with network and storage reserves', 24 * rate + 2 * v.TRAFFIC_RESERVE + v.R2_RESERVE,
          'rolling admission', reserved, flush=True)


def migrate(vast, receipt, root, folder, previous, store, ceiling):
    if (receipt.parent.parent != previous or previous.parent != root.parent or root == previous
            or json.loads(receipt.read_bytes()).get('gpus', 1) != 1):
        raise ValueError('Migration requires the prior single worker and its original queue')
    queue.wait_for_idle(receipt, root)
    verify_finished(previous, store)
    preflight(vast, root, ceiling)
    # claim() rechecks terms, lifetime, hardware identity and ownership. Only
    # the winner of the atomic idle-ticket rename may release the old worker.
    if not receipt.with_suffix('.idle').is_file():
        raise RuntimeError('Missing clean handoff')
    record, _, _, _ = lease.claim(vast, root, receipt, dict(migration=root.name), folder)
    v.release(vast, receipt)
    if not receipt.with_suffix('.closed').is_file() or v.owned(vast, record):
        raise RuntimeError('Cannot confirm the previous worker is gone')
    print('verified previous release', record['id'], flush=True)


def restore(groups, key, store, folder):
    pending, stored = [[], []], {}
    for slot, group in enumerate(groups):
        for i, job in group:
            name = job['name']
            archive = QueueArchive(store, name, key)
            output = folder / (name + '.tar.gz')
            previous = archive.restore(output)
            if previous:
                queue.contents(output, job, terminal=previous['complete'])
                stored[name] = output
                if previous['complete']:
                    if pending[slot]:
                        raise RuntimeError('Noncontiguous completed jobs')
                    print(name, 'completed', previous['step'], 0, previous['sha256'], time.time(), flush=True)
                    continue
                if pending[slot]:
                    raise RuntimeError('More than one partial job per GPU')
            pending[slot].append((i, job, archive, previous))
    return pending, stored


def devices(ssh, expected):
    listing = execute(ssh, 'nvidia-smi --query-gpu=uuid,name --format=csv,noheader')
    ids = []
    for line in listing.splitlines():
        uid, name = map(str.strip, line.split(','))
        if not re.fullmatch('GPU-[0-9a-fA-F-]{36}', uid) or name.removeprefix('NVIDIA GeForce ') != expected:
            raise RuntimeError('Unexpected GPU identity')
        ids.append(uid)
    if len(ids) != 2 or len(set(ids)) != 2:
        raise RuntimeError('Expected two distinct GPUs')
    return sorted(ids)


def directory_for(key, name):
    return '/tmp/trace7-' + hashlib.sha256((key + '/' + name).encode()).hexdigest()[:24]


def environment(directory, uid=None):
    mask = f'CUDA_VISIBLE_DEVICES={uid} ' if uid else ''
    return (f'cd {directory} && export {mask}PATH="$PWD:/opt/conda/bin:$PATH" '
            'CUBLAS_WORKSPACE_CONFIG=:4096:8 OMP_NUM_THREADS=2 MKL_NUM_THREADS=2 '
            'PYTHONNOUSERSITE=1 && ')


def stage_delta(connect, ssh, directory, archive, expected, bases, budget):
    """Reuse only complete inputs from earlier pinned plans on this same lease.

    Leave interrupted full uploads to the existing prefix-resume path. A cache
    miss does not alter either plan, device assignment or job launch.
    """
    from input_delta import prepare
    if execute(ssh, f'test ! -e {directory}/inputs.tar.gz || echo resume'):
        return ssh, None
    import circuit_delta
    if archive.parent.name in circuit_delta.ENDPOINT_RUNS:
        ssh, checks = circuit_delta.stage_delta(connect, ssh, directory, archive, expected, bases, budget)
        if checks is not None:
            return ssh, checks
        # A channel can close after atomic publication but before acknowledgment.
        if execute(ssh, f'test ! -e {directory}/inputs.tar.gz || echo resume'):
            return ssh, None
    local, remote = [], []
    for root, key in bases:
        if plan(root)[1] != key:
            raise ValueError('Earlier queue changed while staging')
        # Early dual deployments staged each slot independently. A shared
        # archive can also be absent after a recovery. Only use a complete,
        # byte-identical input, never a training output or a partial prefix.
        archive_path = root / 'inputs.tar.gz'
        expected_base = digest(archive_path)
        for slot in ('inputs', '0', '1'):
            folder = directory_for(key, slot)
            source = folder + '/inputs.tar.gz'
            cmd = (f'test ! -L {folder} && test -f {source} && test ! -L {source} && '
                   f"echo '{expected_base}  {source}' | sha256sum -c --quiet - 2>/dev/null && echo cached || true")
            if execute(ssh, cmd) == 'cached':
                local.append(archive_path)
                remote.append(source)
                break
    if not local:
        return ssh, None
    worker = HERE / 'input_delta.py'
    with tempfile.TemporaryDirectory() as tmp:
        bundle = Path(tmp) / 'members.delta'
        info = prepare(archive, local, bundle)
        if info['sha256'] != expected or digest(bundle) != info['bundle_sha256']:
            raise ValueError('Changed input delta or target')
        if info['bundle_size'] + worker.stat().st_size >= archive.stat().st_size:
            return ssh, None
        worker_hash = digest(worker)
        ssh, checks = stage(connect, ssh, directory,
                            [(worker, worker.name), (bundle, bundle.name)], budget=budget)
        if checks != [worker_hash + '  input_delta.py', info['bundle_sha256'] + '  members.delta']:
            raise ValueError('Input delta changed during transfer')
        # Only local digests and generated absolute paths are interpolated.
        # The helper never opens an archive member as a filesystem path.
        cmd = (f"cd {directory} && echo '{checks[0]}' | sha256sum -c --quiet - && "
               f"echo '{checks[1]}' | sha256sum -c --quiet - && "
               "python -I -B input_delta.py members.delta inputs.tar.gz " + ' '.join(remote))
        try:
            execute(ssh, cmd)
        except RuntimeError:
            # Missing source, incompatible compressor or mismatched bytes.
            # Normal staging checks the complete prefix independently.
            print('Input reconstruction unavailable, checking full upload', flush=True)
            return ssh, None
        print('staged input delta', info['bundle_size'], 'full', archive.stat().st_size, flush=True)
        return ssh, [expected + '  inputs.tar.gz']


def stage_inputs(connect, ssh, root, key, reuse, budget, bases=()):
    """Upload just the pinned archive once. The seed never runs a job or unpacks it."""
    archive, jobs = root / 'inputs.tar.gz', root / 'jobs.json'
    if any(p.is_symlink() or not p.is_file() for p in (archive, jobs)):
        raise ValueError('Expected regular queue inputs')
    data = jobs.read_bytes()
    if plan(root)[1] != key or jobs.read_bytes() != data:
        raise ValueError('Changed dual plan before staging')
    directory = directory_for(key, 'inputs')
    seed = queue.InputSeed(directory, json.loads(data)['inputs'], hashlib.sha256(data).hexdigest())
    execute(ssh, f'! test -L {directory}')
    if reuse:
        # Check a pre-staged seed in place. Rotating the workspace first would
        # retain a second complete archive for every successful cache hit.
        cached = execute(ssh, f"test -d {directory} && cd {directory} && test -f inputs.tar.gz && ! test -L inputs.tar.gz && "
                         f"echo '{seed.sha256}  inputs.tar.gz' | sha256sum -c --quiet - 2>/dev/null "
                         "&& echo verified || true")
        if cached == 'verified':
            return ssh, seed
    workspace(ssh, directory, ['reports'], [archive.name] if reuse else [])
    checks = None
    if reuse and bases:
        ssh, checks = stage_delta(connect, ssh, directory, archive, seed.sha256, bases, budget)
    if checks is None:
        ssh, checks = stage(connect, ssh, directory, [(archive, archive.name)], budget=budget)
    if checks != [f'{seed.sha256}  inputs.tar.gz']:
        raise ValueError('Queue input changed during staging')
    execute(ssh, f"cd {directory} && test -f inputs.tar.gz && ! test -L inputs.tar.gz && "
                 f"echo '{checks[0]}' | sha256sum -c --quiet -")
    return ssh, seed


def sample_start(connect, ssh, directory, ids, budget, flags):
    workspace(ssh, directory, ['reports'], [])
    ssh, checks = stage(connect, ssh, directory, [(HERE / 'gpu_load.py', 'gpu_load.py')], budget=budget)
    prefix = environment(directory)
    execute(ssh, prefix + f"echo '{checks[0]}' | sha256sum -c --quiet -")
    start(ssh, prefix, 'python -B -u gpu_load.py sample load.jsonl --devices ' + ','.join(ids)
          + ' --interval 2 --max-seconds 43200 --ready ready --stop stop --busy-flags ' + ' '.join(flags),
          'reports/sample')
    for _ in range(15):
        if execute(ssh, prefix + 'if test -f ready; then echo ready; fi') == 'ready':
            return ssh
        time.sleep(2)
    raise RuntimeError('Could not sample both GPUs')


def sample_read(ssh, directory, folder, budget, *, finish=False):
    prefix = environment(directory)
    if finish:
        execute(ssh, prefix + 'touch stop')
        for _ in range(20):
            if execute(ssh, prefix + 'if test -f reports/sample.exit; then cat reports/sample.exit; fi') == '0':
                break
            time.sleep(1)
    # Copy a fixed snapshot. Never read an actively growing file through SFTP.
    execute(ssh, prefix + 'cp load.jsonl view.jsonl')
    with ssh.open_sftp() as sftp, tempfile.TemporaryDirectory(dir=folder) as tmp:
        sftp.get_channel().settimeout(45)
        sftp.chdir(directory)
        path = Path(tmp) / 'view.jsonl'
        receive(sftp, 'view.jsonl', path, 64 * 1024**2, budget=budget)
        stats = gpu_load.summary(path)
        path.replace(folder / 'load.jsonl')
    (folder / 'load-summary.json').write_text(json.dumps(stats, indent=2, allow_nan=False))
    print('dual samples', stats['samples'], 'common', stats['overlap']['samples'],
          'errors', stats['errors'], flush=True)

def parallel(connection, receipt, root, folder, groups, key, payload, pending, stored, reuse, follow,
             bases=()):
    """One supervisor and two independent SSH transports. Reconnect serially."""
    lock = threading.Lock()
    def connect(*, reconnect=False):
        with lock:
            return connection(reconnect=reconnect)

    # A detached job continues to write its original marker across a reconnect.
    flags = [directory_for(key, str(i)) + f'/active{i}' for i in range(2)]
    try:
        ssh = connect()
        record = json.loads(receipt.read_bytes())
        ids = devices(ssh, record['gpu'])
        budget = TransferBudget(receipt)
        telemetry = directory_for(key, folder.name)
        seed = None
        if all(pending) and not follow:
            ssh, seed = stage_inputs(connect, ssh, root, key, reuse, budget, bases=bases)
        ssh = sample_start(connect, ssh, telemetry, ids, budget, flags)
    except Exception as err:
        if follow:
            raise
        raise lease.JobFailed('Worker setup failed before starting any training') from err
    jobs = sorted([p for group in groups for p in group])
    jobs = [j for _, j in jobs]
    ready = threading.Barrier(2, timeout=900) if all(pending) and not follow else None
    launched = threading.Event()

    def worker(slot):
        directory = directory_for(key, str(slot))
        prefix = environment(directory, ids[slot])
        # Keep each lane's control cache, report paths and in-flight
        # snapshot independent. The two copies use identical input bytes.
        client = connect()
        queue_part = pending[slot]
        if follow:
            # This inspection is read-only. Never retry the subsequent
            # launch if SSH loses its acknowledgement.
            for retry in range(3):
                try:
                    queue.check_detached(client, prefix, directory, payload, queue_part)
                    break
                except Exception as err:
                    if retry == 2 or not lease.transport_error(err):
                        raise
                    client = connect(reconnect=True)
        else:
            client = queue.deploy(connect, client, prefix, directory, folder, jobs, queue_part,
                                  payload, stored, reuse, {}, budget=budget,
                                  manifest=f'uploaded-{slot}.sha256', seed=seed)
        execute(client, prefix + "python -c 'import torch; assert torch.cuda.device_count()==1; "
                "torch.zeros(1,device=\"cuda:0\"); torch.cuda.synchronize()'")
        if ready:
            ready.wait()
        for n, (index, job, archive, previous) in enumerate(queue_part):
            # The other slot can pass the launch barrier at the same instant.
            sys.stdout.write(f"device {slot} {job['name']} {time.time()}\n")
            sys.stdout.flush()
            launched.set()
            client = queue.snapshot_job(connect, client, prefix, directory, folder, index, job,
                                        archive, previous, attached=follow and n == 0, budget=budget,
                                        busy_flag=flags[slot])

    failures = []
    with ThreadPoolExecutor(max_workers=2) as pool:
        running = {pool.submit(worker, i) for i in range(2) if pending[i]}
        while running:
            done, running = wait(running, timeout=120, return_when='FIRST_COMPLETED')
            for task in done:
                if task.exception():
                    failures.append(task.exception())
                    print('lane failure', type(task.exception()).__name__, flush=True)
                    if ready:
                        ready.abort()
            try:
                if ssh is None or not ssh.get_transport() or not ssh.get_transport().is_active():
                    ssh = connect(reconnect=True)
                sample_read(ssh, telemetry, folder, budget, finish=not running)
            except Exception as err:
                # A failed telemetry read cannot invalidate live training.
                print('telemetry unavailable', type(err).__name__, flush=True)
                if lease.transport_error(err):
                    ssh = None
    print('SSH files reserved', budget.reserve(0), flush=True)
    if failures:
        if not follow and not launched.is_set():
            raise lease.JobFailed('Deployment failed before starting either job') from failures[0]
        # An uncertain status overrides a confirmed failure on the other GPU.
        raise next((e for e in failures if not isinstance(e, lease.JobFailed)), failures[0])


def sequence(roots, tools, receipt, *, input_delta=False, input_bases=()):
    """One waiter per lease. Advance only after both lanes have handed back a healthy worker."""
    all_roots = [*input_bases, *roots]
    if (not roots or len(set(all_roots)) != len(all_roots) or len(input_bases) > 4
            or (input_bases and not input_delta)
            or any(root.parent != HERE.parents[1] / '.neural' for root in all_roots)):
        raise ValueError('Expected distinct local queues and at most four earlier input bases')
    original = receipt.read_bytes()
    prior = [(root, plan(root)[1]) for root in input_bases]
    pinned = [(root, plan(root)[1]) for root in roots]
    for i, (root, key) in enumerate(pinned):
        if receipt.read_bytes() != original or (i and not receipt.with_suffix('.idle').is_file()):
            raise RuntimeError('Missing clean handoff on the original dual worker')
        previous = (prior + pinned[:i])[-4:] if input_delta else []
        run(root, tools, ceiling=0., reuse=receipt, wait_idle=True, expected=key, bases=previous)


def run(root, tools, *, ceiling, migrate_from=None, reuse=None, follow=False, restore_only=False,
        wait_idle=False, expected=None, bases=()):
    if root.parent != HERE.parents[1] / '.neural':
        raise ValueError('Expected a local queue inside game/.neural')
    if (migrate_from and reuse or follow and not reuse or restore_only and (reuse or migrate_from)
            or wait_idle and (not reuse or follow)
            or not (reuse or restore_only) and not 0 < ceiling <= 1.):
        raise ValueError('Invalid dual launch or recovery settings')
    groups, key, payload = plan(root)
    if expected is not None and key != expected:
        raise ValueError('Queue changed since the sequence was prepared')
    print('dual plan', root.name, key, flush=True)
    if migrate_from:
        # Wait without acquiring a second contract or interrupting a job.
        queue.wait_for_idle(migrate_from, root)
    if wait_idle:
        if json.loads(reuse.read_bytes()).get('gpus', 1) != 2:
            raise ValueError('Expected a dual worker for the next queue')
        queue.wait_for_idle(reuse, root)
        if plan(root)[1] != key:
            raise ValueError('Queue changed while waiting for the dual worker')
    store_secret, = credentials(tools, ['r2-checkpoints'])
    store = archives(root.name, store_secret)['scratch']
    print('R2 bytes', check_archive_usage(store), flush=True)
    folder = root / ('attempt-' + uuid4().hex)
    folder.mkdir()
    print('attempt', folder, flush=True)
    pending, stored = restore(groups, key, store, folder)
    if restore_only or not any(pending):
        return
    vast = v.Vast(*credentials(tools, ['vast-api-key']))
    if plan(root)[1] != key:
        raise ValueError('Changed dual plan')
    if migrate_from:
        previous = migrate_from.parent.parent
        migrate(vast, migrate_from, root, folder, previous, archives(previous.name, store_secret)['scratch'], ceiling)
    cmd = [str(HERE / 'cloud_train.py'), '--ssm-tools', str(tools), str(root)]
    with lease.session(vast, folder, cmd, DISK, IMAGE, MINUTES, ceiling, 'on-demand',
                       dict(dual=key), gpus=2, until_done=True, reuse=reuse, follow=follow) as (connection, _):
        parallel(connection, reuse or folder / 'lease.json', root, folder, groups, key, payload,
                 pending, stored, bool(reuse), follow, bases=bases)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('root', type=Path)
    p.add_argument('--ssm-tools', type=Path, required=True)
    mode = p.add_mutually_exclusive_group(required=True)
    mode.add_argument('--migrate-from', type=Path, help='Wait for and replace a completed single GPU lease')
    mode.add_argument('--reuse-lease', type=Path, help='Resume on the existing dual worker')
    mode.add_argument('--new', action='store_true', help='Start only if no project rental exists')
    mode.add_argument('--restore', action='store_true', help='Read recovery points without acquiring a worker')
    p.add_argument('--follow', action='store_true', help='Inspect first, then follow interrupted detached jobs')
    p.add_argument('--wait-idle', action='store_true', help='Wait for a clean dual handoff on --reuse-lease')
    p.add_argument('--then', type=Path, action='append', help='Run another pinned dual queue on the same idle lease')
    p.add_argument('--input-delta', action='store_true',
                   help='Reuse verified input members from earlier queues on this worker')
    p.add_argument('--input-base', type=Path, action='append', default=[],
                   help='Earlier queue on this worker to use as a delta base only, oldest first')
    p.add_argument('--max-hourly', type=float, default=0.)
    a = p.parse_args()
    if a.input_delta and not (a.then or a.input_base):
        p.error('--input-delta needs an earlier --input-base or a sequence with --then')
    if a.input_base and not a.input_delta:
        p.error('--input-base requires --input-delta')
    if a.then or a.input_base:
        if not a.reuse_lease or not a.wait_idle or a.follow or a.max_hourly:
            p.error('Use --reuse-lease --wait-idle without --follow or a new hourly limit')
        sequence([r.resolve(strict=True) for r in [a.root, *(a.then or [])]],
                 a.ssm_tools.resolve(strict=True), a.reuse_lease.resolve(strict=True),
                 input_delta=a.input_delta, input_bases=[r.resolve(strict=True) for r in a.input_base])
        sys.exit(0)
    run(a.root.resolve(strict=True), a.ssm_tools.resolve(strict=True), ceiling=a.max_hourly,
        migrate_from=a.migrate_from.resolve(strict=True) if a.migrate_from else None,
        reuse=a.reuse_lease.resolve(strict=True) if a.reuse_lease else None, follow=a.follow,
        restore_only=a.restore, wait_idle=a.wait_idle)
