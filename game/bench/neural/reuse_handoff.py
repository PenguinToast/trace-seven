"""Optional E1131 replay following E1117, on the claimed, idle Sweep worker.

Arm once for the specific registered Age handoff. A missed or failed
benchmark changes no training decision and never publishes a checkpoint.
"""
from hashlib import sha256
from inspect import getsource
import io
import json
from math import isfinite
import os
from pathlib import Path
import re
import shlex
import tarfile
import time
import zipfile

from dual_report import require
import dual_queue as d


ROOT = Path('.neural/reuse-e1131')
AGE = Path('.neural/cloud-age-e1115/attempt-285881b847ed40ecae8390f650c23caa')
SELECTION = 'd83f0aa443c79cfe66eec6323f5c56a8da32cc16cb55e98a8b1c9ef597e50932'
PACKAGE = '54193cabf3072330fd0694e0731aea34669943d0a7f50f57d97adadb9051d0b1'
JOBS = ('sweep-a', 'sweep-b')
PIN = '401439d1c88a35970ffa16ab8631b21ccb4d431fa5643c0f37980bdfcf667a85'
LIMIT = 3_000_000


def payload():
    """Only worker source, printed cards and the four original training tapes."""
    path = AGE.parent/'inputs.tar.gz'
    prefix = '.neural/bounded-ab-source/'
    items = {}
    with path.open('rb') as f:
        from hashlib import file_digest
        require(file_digest(f, 'sha256').hexdigest() == PACKAGE, 'Changed Age worker')
        f.seek(0)
        with tarfile.open(fileobj=f, mode='r|gz') as tar:
            for entry in tar:
                if not entry.name.startswith(prefix):
                    continue
                name = entry.name[len(prefix):]
                if name == 'data/cards.json' or re.fullmatch(r'bench/neural/\w+\.py', name):
                    require(entry.isfile() and name not in items, 'Invalid worker file')
                    items[name] = tar.extractfile(entry).read()
    require(len(items) == 160, 'Incomplete worker source')
    for script in ('ppo_slots.py', 'ppo_reuse.py', 'reuse_trial.py'):
        items['bench/neural/'+script] = Path(__file__).with_name(script).read_bytes().replace(b'\r\n', b'\n')
    for job in JOBS:
        names = [f'{i:04d}'+ext for i in range(2) for ext in
                 ('.ready.json', '.choices.json', '.audit.json', '.json')]
        for name in [*names, 'args.json']:
            items[job+'/'+name] = (ROOT/job/name).read_bytes()
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, 'w') as z:
        for key, data in sorted(items.items()):
            z.writestr(zipfile.ZipInfo(key), data, compress_type=zipfile.ZIP_DEFLATED)
    return stream.getvalue()


def worker():
    from concurrent.futures import ThreadPoolExecutor, wait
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
    data = sys.stdin.buffer.read(3_000_001)
    if hashlib.sha256(data).hexdigest() != pin:
        raise ValueError('Different reuse package')
    jobs = json.loads(config)
    query = ['nvidia-smi', '--query-gpu=uuid,memory.used,utilization.gpu', '--format=csv,noheader,nounits']
    rows = [s.split(',') for s in subprocess.check_output(query, timeout=6, text=True).splitlines()]
    if (len(rows) != 2 or sorted(x[0] for x in rows) != sorted(j[0] for j in jobs)
            or any(int(x[1]) >= 256 or int(x[2]) >= 5 for x in rows)):
        print(json.dumps(dict(skipped='busy')))
        return

    def measure(spec):
        uid, job, base, checkpoint = spec
        inputs = Path(base)/'.neural'
        paths = [inputs/'study'/job/checkpoint, inputs/'progress-e1054',
                 inputs/'libcompact_stream.so', inputs/'libframe_offsets.so']
        if any(p.resolve(strict=True) != p for p in paths):
            raise ValueError('Different worker files')
        with TemporaryDirectory(prefix='e1131-') as root, zipfile.ZipFile(io.BytesIO(data)) as z:
            for name in z.namelist():
                path = Path(root)/name
                if not path.resolve().is_relative_to(root):
                    raise ValueError('Invalid replay member')
                path.parent.mkdir(exist_ok=True, parents=True)
                with path.open('xb') as f:
                    f.write(z.read(name))
            args = [sys.executable, '-IB', 'bench/neural/reuse_trial.py', job, job,
                    *paths[:3], '--offsets', paths[3]]
            try:
                result = subprocess.run(args, cwd=root, env=dict(os.environ, CUDA_VISIBLE_DEVICES=uid),
                                        timeout=213, capture_output=True, text=True)
            except subprocess.TimeoutExpired:
                return dict(skipped='timeout')
            if result.returncode:
                return dict(failed=result.returncode, reason=result.stderr[-1400:])
            return json.loads(result.stdout)

    with ThreadPoolExecutor(max_workers=2) as pool:
        tasks = [pool.submit(measure, job) for job in jobs]
        while wait(tasks, timeout=15).not_done:
            print('running', flush=True)
        print(json.dumps({j[1]: f.result() for j, f in zip(jobs, tasks, strict=True)}, allow_nan=False))


def command(devices):
    import sweep_plan
    require(len(set(devices)) == len(devices) == 2, 'Need two distinct devices')
    jobs = [(uid, name, d.directory_for(sweep_plan.LAUNCH, str(i)), ('parent.pt', 'lane1.pt')[i])
            for i, (uid, name) in enumerate(zip(devices, JOBS, strict=True))]
    script = getsource(worker)+'\nworker()'
    return d.environment('/tmp')+shlex.join(['timeout', '-k', '4', '235', 'python3', '-IB', '-c',
                                             script, PIN, json.dumps(jobs)])


def summary(data):
    if data == {'skipped': 'busy'}:
        return data
    require(set(data) == set(JOBS), 'Incomplete device pair')
    out = {}
    for name in JOBS:
        record = data[name]
        if 'failed' in record or 'skipped' in record:
            out[name] = dict(status='incomplete')
            continue
        require(record['job'] == name and record['mode'] == 'cuda' and len(record['rows']) == 2
                and record['peak_bytes'] > 0, 'Invalid GPU report')
        timings = []
        for i, row in enumerate(record['rows']):
            mark = json.loads((ROOT/name/f'{i:04d}.ready.json').read_bytes())
            log = mark['log']
            proof = log[-4]
            shared = log[-1]['shared']
            require(row['games'] == 432 and row['decisions'] == proof['decisions']
                    and row['rollout'] == proof['rollout_sha256'] and row['behavior'] == proof['behavior_sha256']
                    and record['torch'] == mark['identity']['torch']
                    and record['parent'] == log[-1]['warm_rate']['parent']['checkpoint'],
                    'Unverified trajectory')
            fresh, kept = row['fresh'], row['kept']
            keys = [[144, 48, 160, 16], [192, 64, 320, 16], [208, 96, 320, 24]]
            require(fresh['states'] == kept['states'] and len(set(fresh['states'])) == 2
                    and all(re.fullmatch('[0-9a-f]{64}', h) for h in fresh['states'])
                    and fresh['new'] == keys and fresh['reused'] == []
                    and kept['new'] == ([] if i else keys) and kept['reused'] == (keys if i else [])
                    and fresh['tables'] == kept['tables'] and fresh['tables'][2:5] == shared['live'],
                    'Different training states or captures')
            for arm in (fresh, kept):
                require(arm['metrics'] == [log[-3]['ppo'], log[-2]['ppo']] and arm['used'] == keys
                        and arm['calls'] == shared['eligible'] and arm['dynamic'] == shared['dynamic']
                        and arm['shuffle'] == mark['shuffle'] and not arm['overflow']
                        and isfinite(arm['learner_s']) and arm['learner_s'] > 0, 'Missing PPO evidence')
            timings.append([round(x['learner_s'], 4) for x in (fresh, kept)])
        out[name] = dict(status='matched', seconds_fresh_kept=timings, peak_bytes=record['peak_bytes'])
    return out


def registration():
    require(d.digest(AGE/'selection.json') == SELECTION, 'Changed Age handoff')
    data = payload()
    require(len(data) < LIMIT and sha256(data).hexdigest() == PIN, 'Changed replay bundle')
    return data, dict(selection=SELECTION, sha256=PIN, size=len(data))


def once(ssh, devices, budget, guard):
    """Optional second idle check after the original actor measurement, before staging."""
    armed = ROOT/'registered.json'
    started, target = ROOT/'started.json', ROOT/'gpu.json'
    if not armed.is_file() or any(os.path.lexists(p) for p in (started, target, AGE/'staging.json')):
        return
    data, plan = registration()
    require(json.loads(armed.read_bytes()) == plan, 'Wrong registered benchmark')
    receipt = budget.path.with_suffix('').with_suffix('.json')
    lease = json.loads(receipt.read_bytes())
    token = json.loads(receipt.with_suffix('.stream').read_bytes())
    guard()
    require(d.digest(receipt) == json.loads((AGE/'selection.json').read_bytes())['lease']
            and Path(token['claimed']) == (AGE/'claimed.json').resolve(strict=True)
            and d.v.watching(receipt) and d.v.project_deadline(receipt, lease) > time.time()+600,
            'Need the original supervised claim and lease headroom')
    cmd = command(devices)
    budget.reserve(len(data)+262144)
    guard()
    with started.open('x') as f:
        json.dump(plan, f)
    until = None
    try:
        with d.v.command_deadline(ssh), ssh.get_transport().open_session(timeout=10) as ch:
            ch.set_combine_stderr(True)
            ch.settimeout(80)
            ch.exec_command(cmd)
            # No CUDA work can start before the complete payload arrives.
            until = time.monotonic()+250
            ch.sendall(data)
            ch.shutdown_write()
            out = ch.makefile('rb').read(131073)
            require(len(out) <= 131072 and ch.recv_exit_status() == 0, 'Incomplete GPU transport')
    except Exception:
        # If the link fails with an uncertain launch, do not stage on top
        # of a live process. GNU timeout kills the group by 239 s.
        while until is not None and time.monotonic() < until:
            guard()
            time.sleep(max(0, min(5, until-time.monotonic())))
        raise
    result = json.loads(out.splitlines()[-1])
    with target.open('x') as f:
        json.dump(dict(plan=plan, results=result), f, sort_keys=True, allow_nan=False)
    print('E1131 GPU replay', summary(result), flush=True)
    guard()
