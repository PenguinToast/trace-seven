"""Optional single CUDA parity trial under the E1115 claim, before staging.

No credentials on the worker. Use only the authenticated E1100 parent
weights in place. A diagnostic mismatch never selects an actor for PPO.
"""
from hashlib import sha256
from inspect import getsource
import io
import json
import os
from pathlib import Path
import shlex
import tarfile
import time
import zipfile

from dual_report import require
import dual_queue as d

PIN = 'bb4fc1f4ac2bd547ad72f62fc3e8f1e33213fe630ba632ab269e152cc4bf8e76'
DIRECTORY = Path('.neural/dispatch-e1112')
SCHEDULE = {'sweep-a': (1621, '94be6c2d696ca31fa3f14c337e40273195045ee3550b73d69ad7fd6f65cc9dc7'),
            'sweep-b': (1288, '7b2d42e96de364113fdc4b15a17160efcdf650f6b1aa40de4060f983df3fbb0c')}


def bundle():
    source = Path(__file__).resolve().parent
    archive = Path('.neural/cloud-sweep-e1100/inputs.tar.gz')
    require(d.digest(archive) == '3bf810bf80a4b5150c7a0dd5bef5536258d93f4868e179409dc7243eb7afb013',
            'Changed E1100 package')
    items = {'router.so': Path('.neural/route-e1112/libactor_route.so').read_bytes()}
    for job in SCHEDULE:
        for key in ('deals', 'choices', 'audit'):
            path = f'{job}-{key}.json'
            items[path] = (DIRECTORY/path).read_bytes()
    for name in ('actor_recurrent', 'actor_dispatch', 'actor_route', 'actor_graph', 'actor_receive',
                 'actor_drift', 'curve_replay', 'dual_report'):
        path = name+'.py'
        items['bench/neural/'+path] = (source/path).read_bytes().replace(b'\r\n', b'\n')
    wanted = {'bench/neural/'+name+'.py' for name in ('arena', 'collect', 'inference', 'model', 'compact_packet')}
    wanted.add('data/cards.json')
    prefix = '.neural/bounded-ab-source/'
    with tarfile.open(archive, 'r|gz') as tar:
        for member in tar:
            path = member.name.removeprefix(prefix)
            if member.name.startswith(prefix) and path in wanted:
                require(path not in items and member.isfile(), 'Changed learner member')
                items[path] = tar.extractfile(member).read()
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, 'w') as z:
        for name, data in sorted(items.items()):
            z.writestr(zipfile.ZipInfo(name), data, compress_type=zipfile.ZIP_DEFLATED)
    payload = stream.getvalue()
    require(len(payload) == 640739 and sha256(payload).hexdigest() == PIN, 'Different actor replay bundle')
    return payload


def worker():
    """Run one replay per visible GPU with a separate temporary working directory."""
    from concurrent.futures import ThreadPoolExecutor
    import hashlib
    import io
    import json
    import os
    from pathlib import Path
    import subprocess
    import sys
    from tempfile import TemporaryDirectory
    import zipfile

    pin, config = sys.argv[1:]
    data = sys.stdin.buffer.read(1_000_001)
    if hashlib.sha256(data).hexdigest() != pin:
        raise ValueError('Unexpected replay package')
    jobs = json.loads(config)
    usage = subprocess.check_output(['nvidia-smi', '--query-gpu=uuid,memory.used,utilization.gpu',
                                     '--format=csv,noheader,nounits'], text=True, timeout=5)
    devices = [row.split(',') for row in usage.splitlines()]
    if (len(devices) != 2 or sorted(r[0] for r in devices) != [j[0] for j in jobs]
            or any(int(mem) >= 256 or int(busy) >= 5 for _, mem, busy in devices)):
        print(json.dumps(dict(skipped='device still busy')))
        return

    def replay(job):
        uid, name, source = job
        base = Path(source)
        exe = base/'.neural/progress-e1054'
        weight = base/'.neural/study'/name/'parent.pt'
        if any(p.resolve(strict=True) != p for p in (exe, weight)):
            raise ValueError('Different replay inputs')
        with TemporaryDirectory(prefix='e1114-') as root, zipfile.ZipFile(io.BytesIO(data)) as z:
            for key in z.namelist():
                path = Path(root)/key
                if not path.resolve().is_relative_to(root):
                    raise ValueError('Unsafe member')
                path.parent.mkdir(parents=True, exist_ok=True)
                with path.open('xb') as f:
                    f.write(z.read(key))
            args = [sys.executable, '-IB', 'bench/neural/actor_recurrent.py', '.', name, exe, weight, 'router.so']
            env = dict(os.environ, CUDA_VISIBLE_DEVICES=uid)
            try:
                result = subprocess.run(args, env=env, cwd=root, timeout=86, capture_output=True, text=True)
            except subprocess.TimeoutExpired:
                return dict(skipped='timeout')
            if result.returncode:
                return dict(failed=result.returncode, reason=result.stderr[-1000:])
            return json.loads(result.stdout)

    with ThreadPoolExecutor(max_workers=2) as pool:
        print(json.dumps({j[1]: result for j, result in zip(jobs, pool.map(replay, jobs), strict=True)},
                         allow_nan=False))


def command(devices):
    import sweep_plan
    jobs = [(uid, name, d.directory_for(sweep_plan.LAUNCH, str(i)))
            for i, (uid, name) in enumerate(zip(devices, SCHEDULE, strict=True))]
    script = getsource(worker)+'\nworker()'
    return d.environment('/tmp')+shlex.join(['timeout', '-k', '3', '98', 'python3', '-IB', '-c', script,
                                             PIN, json.dumps(jobs)])


def summary(data):
    if data == {'skipped': 'device still busy'}:
        return data
    require(set(data) == set(SCHEDULE), 'Incomplete actor replay')
    result = {}
    for name, (count, digest) in SCHEDULE.items():
        record = data[name]
        if 'failed' in record or 'skipped' in record:
            result[name] = 'incomplete'
            continue
        require(record['frames'] == count and record['proof']['sha256'] == digest
                and record['proof']['games'] == 432, 'Wrong history')
        paired = record['warm_pairs'].values()
        sums = {k: sum(r[k] for r in paired) for k in ('warm', 'dense_ms', 'candidate_ms')}
        require(0 < sums['warm'] < count and min(sums.values()) > 0, 'Missing warm replay')
        result[name] = dict(**sums, exact=record['exact'], changed=record['sampling']['changed'])
    return result


def measure(ssh, cmd, payload, guard, *, settle, timeout, limit):
    """A lost SSH channel is not evidence that the bounded GPU work stopped."""
    until = None
    try:
        with d.v.command_deadline(ssh), ssh.get_transport().open_session(timeout=10) as ch:
            ch.set_combine_stderr(True)
            ch.settimeout(timeout)
            ch.exec_command(cmd)
            # Both workers require an exact payload hash before starting CUDA.
            until = time.monotonic()+settle
            ch.sendall(payload)
            ch.shutdown_write()
            out = ch.makefile('rb').read(limit+1)
            require(len(out) <= limit and ch.recv_exit_status() == 0, 'Incomplete replay transport')
            return out
    except Exception:
        # Settle through GNU timeout's hard kill plus transport margin. The
        # lease and exclusive claim are still checked throughout this wait.
        while until is not None and time.monotonic() < until:
            guard()
            time.sleep(max(0, min(5, until-time.monotonic())))
        raise


def once(ssh, devices, budget, guard):
    target = DIRECTORY/'gpu.json'
    if os.path.lexists(target) or os.path.lexists(DIRECTORY/'started.json'):
        return
    payload = bundle()
    cmd = command(devices)
    guard()
    budget.reserve(len(payload)+131072)
    guard()
    with (DIRECTORY/'started.json').open('x') as f:
        json.dump(dict(package=PIN), f)
    out = measure(ssh, cmd, payload, guard, settle=110, timeout=110, limit=65536)
    data = json.loads(out)
    stats = summary(data)
    with target.open('x') as f:
        json.dump(dict(package=PIN, results=data, summary=stats), f, sort_keys=True, allow_nan=False)
    print('E1114 CUDA replay', stats, flush=True)
    # Independent, opt-in E1131 measurement in the same idle window.
    # Keep the original receipt and worker package immutable.
    if set(stats) == set(SCHEDULE) and all(isinstance(r, dict) for r in stats.values()):
        if Path('.neural/reuse-e1131/registered.json').is_file():
            try:
                import reuse_handoff
                reuse_handoff.once(ssh, devices, budget, guard)
            except Exception as error:
                print('E1131 replay unavailable', type(error).__name__, flush=True)
