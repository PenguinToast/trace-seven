"""E1158. Stage a single paired actor trial at an authenticated idle handoff.

No SSH connection, budget or worker is acquired here. The supervisor must
own the handoff and provide its lease guard and quoted traffic budget.
Only the private shared Sustain input archive is used on the host.
"""
from hashlib import sha256
from inspect import getsource
import io
import json
import os
from pathlib import Path
import shlex
import zipfile

from actor_handoff import measure
from checkpoint_window import regular
import dual_queue as d
from dual_report import require
import sustain_plan

SHARED = '97992327e8da14397c609fc7e009a9285c6cbb2d5e4c21fe795be0f57fb483c8'
DIR = Path('.neural/routed-e1158')
SOURCES = ('routed_trial', 'routed_upload', 'actor_route', 'actor_graph',
           'actor_receive', 'actor_drift', 'dual_report')
SCHEDULE = {'sustain-a': ('sweep-a-deals.json', 'cf92e7b6fe21be561bca242932a567c9eb8e577590525ee7e77568efce01fdb5'),
            'sustain-b': ('sweep-b-deals.json', '504370301a87b84887b47ec0c5a7530960347046f3405807c5740e8bf0b99468')}
PIN = 'db25527288fa1d5ee1fefc466c27a770f60ddac4dfa20066e82f23128178ecc6'


def assemble():
    require(d.digest(regular(sustain_plan.TARGET/'inputs.tar.gz')) == SHARED, 'Changed Sustain input')
    source = Path(__file__).resolve().parent
    parts = {n+'.py': regular(source/(n+'.py')).read_bytes().replace(b'\r\n', b'\n') for n in SOURCES}
    parts['libactor_route.so'] = regular(Path('.neural/route-e1112/libactor_route.so')).read_bytes()
    require(sha256(parts['libactor_route.so']).hexdigest() ==
            '4a693f4581cfe3b5902aeb84fd3510b3a797d9add22910a38bdc661decde4845', 'Unknown router')
    for name, pin in SCHEDULE.values():
        data = regular(Path('.neural/dispatch-e1112')/name).read_bytes()
        require(sha256(data).hexdigest() == pin, 'Changed E1112 schedule')
        parts[name] = data
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, 'w') as archive:
        for path, data in sorted(parts.items()):
            archive.writestr(zipfile.ZipInfo(path), data, compress_type=zipfile.ZIP_DEFLATED)
    return stream.getvalue()


def bundle():
    payload = assemble()
    require(0 < len(payload) <= 1_000_000 and sha256(payload).hexdigest() == PIN, 'Unregistered payload')
    return payload


def worker():
    import concurrent.futures
    import hashlib
    import io
    import json
    import os
    from pathlib import Path
    import shutil
    import subprocess
    import sys
    from tempfile import TemporaryDirectory
    import zipfile

    pin, archive, config = sys.argv[1:]
    data = sys.stdin.buffer.read(1_000_001)
    if hashlib.sha256(data).hexdigest() != pin:
        raise ValueError('Changed transfer')
    jobs = json.loads(config)
    listing = subprocess.check_output(['nvidia-smi', '--query-gpu=uuid,memory.used,utilization.gpu',
                                       '--format=csv,noheader,nounits'], text=True, timeout=5)
    rows = [row.split(',') for row in listing.splitlines()]
    if (len(rows) != 2 or sorted(uid for uid, _, _ in rows) != [j[0] for j in jobs]
            or any(int(mem) >= 256 or int(busy) >= 5 for _, mem, busy in rows)):
        print(json.dumps(dict(skipped='device unavailable')))
        return
    if shutil.disk_usage('/tmp').free < 3_000_000_000:
        print(json.dumps(dict(skipped='low space')))
        return
    source = Path(archive)
    if not source.is_file() or source.resolve(strict=True) != source:
        raise ValueError('No protected archive')

    def play(job):
        uid, name, deals = job
        env = {k: v for k, v in os.environ.items() if not k.startswith('TRACE7_')}
        env.update(CUDA_VISIBLE_DEVICES=uid, CUBLAS_WORKSPACE_CONFIG=':4096:8',
                   OMP_NUM_THREADS='1', MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1')
        with TemporaryDirectory(prefix='routed-', dir='/tmp') as tmp, zipfile.ZipFile(io.BytesIO(data)) as package:
            for key in package.namelist():
                if Path(key).name != key or key in ('.', '..'):
                    raise ValueError('Bad path')
                with (Path(tmp)/key).open('xb') as out:
                    out.write(package.read(key))
            env['TMPDIR'] = tmp
            args = ['timeout', '-k', '4', '175', sys.executable, '-IB', 'routed_trial.py', name, archive,
                    deals, 'libactor_route.so']
            result = subprocess.run(args, env=env, cwd=tmp, capture_output=True, text=True)
            if result.returncode:
                return dict(failed=result.returncode, reason=result.stderr[-1000:])
            record = json.loads(result.stdout)
            if not isinstance(record, dict) or result.stdout != json.dumps(record, allow_nan=False)+'\n':
                raise ValueError('Malformed actor result')
            return record

    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
        tasks = [pool.submit(play, job) for job in jobs]
        # The SSH progress socket closes after 120 seconds without inbound
        # traffic. Keep it alive even if just one device is still running.
        tick = 0
        while concurrent.futures.wait(tasks, timeout=15).not_done:
            tick += 1
            print('E1158 running', tick, flush=True)
        print(json.dumps({job[1]: task.result() for job, task in zip(jobs, tasks, strict=True)},
                         allow_nan=False))


def command(devices):
    require(len(devices) == len(set(devices)) == 2 and list(devices) == sorted(devices), 'Wrong device order')
    archive = d.directory_for(sustain_plan.LAUNCH, 'inputs')+'/inputs.tar.gz'
    jobs = [(uid, name, path) for uid, (name, (path, _)) in zip(devices, SCHEDULE.items(), strict=True)]
    script = getsource(worker)+'\nworker()'
    return d.environment('/tmp')+shlex.join(['timeout', '-k', '5', '200', 'python3', '-IB', '-c', script,
                                             PIN, archive, json.dumps(jobs)])


def response(out):
    """Accept only the worker's numbered heartbeats and one complete JSON line."""
    require(type(out) is bytes and 0 < len(out) <= 131072, 'Invalid handoff response')
    lines = out.split(b'\n')
    # The command runs for at most 200 s. Skips occur before the first wait.
    require(2 <= len(lines) <= 2 + 200//15 and lines[-1] == b''
            and all(line == f'E1158 running {i}'.encode() for i, line in enumerate(lines[:-2], 1)),
            'Unexpected handoff progress')
    record = json.loads(lines[-2])
    require(type(record) is dict and json.dumps(record, allow_nan=False).encode() == lines[-2],
            'Malformed handoff response')
    if 'skipped' in record:
        require(len(lines) == 2 and set(record) == {'skipped'}
                and record['skipped'] in ('device unavailable', 'low space'), 'Invalid skip')
    else:
        require(tuple(record) == tuple(SCHEDULE) and all(type(r) is dict for r in record.values()),
                'Missing routed trial')
        for name, lane in record.items():
            if 'failed' in lane:
                require(set(lane) == {'failed', 'reason'} and type(lane['failed']) is int
                        and lane['failed'] != 0 and type(lane['reason']) is str
                        and len(lane['reason']) <= 1000, 'Malformed trial failure')
            else:
                require(lane.keys() == {'job', 'parent', 'deals', 'seed', 'simulator', 'router', 'package',
                                        'torch', 'numpy', 'mode', 'device', 'rows', 'identity', 'times',
                                        'saved_fraction', 'fully_warm'}
                        and lane['job'] == name and lane['mode'] == 'primary-only', 'Malformed trial result')
    return record


def summary(data):
    """A cold timed pair is evidence of parity only. Keep failures out of timing totals."""
    import re
    import routed_trial as driver

    if data in ({'skipped': 'device unavailable'}, {'skipped': 'low space'}):
        return data
    require(set(data) == set(SCHEDULE), 'Missing routed trial')
    result = {}
    for name, record in data.items():
        if 'failed' in record:
            require(type(record['failed']) is int and record['failed'] != 0, 'Invalid trial failure')
            result[name] = dict(qualified=False)
            continue
        seed, deals, parent = driver.JOBS[name]
        require(record['job'] == name and record['mode'] == 'primary-only'
                and record['package'] == SHARED == driver.PACKAGE and record['parent'] == parent
                and record['simulator'] == driver.ACTOR and record['router'] == driver.ROUTER
                and record['seed'] == seed and record['deals'] == deals == SCHEDULE[name][1],
                'Wrong actor handoff')
        rows = record['rows']
        stats = driver.qualify(name, rows)
        identity = stats['identity']
        require(all(record[k] == v for k, v in stats.items())
                and all(re.fullmatch('[0-9a-f]{64}', identity[k])
                        for k in ('choices', 'observations', 'outcomes', 'rollout', 'behavior'))
                and 0 < identity['decisions'] <= identity['rows']
                and all(0 <= r['resident_bytes'] <= r['peak_bytes']
                        and r['peak_bytes'] - r['resident_bytes'] == r['incremental_bytes'] for r in rows),
                'Incomplete actor evidence')
        result[name] = dict(qualified=True, warm=stats['fully_warm'], decisions=identity['decisions'],
                            peak_bytes=max(r['peak_bytes'] for r in rows),
                            time_saved=stats['saved_fraction'] if stats['fully_warm'] else None)
    return result


def eligible(folder, receipt, lease):
    """Reserve 3900 s for training in addition to the bounded diagnostic."""
    import time
    import lag_plan

    return (folder.parent == lag_plan.TARGET.absolute()
            and not any(os.path.lexists(p) for p in (DIR, folder/'staging.json', folder/'deployed.json'))
            and d.v.watching(receipt) and time.time()+4150 < d.v.project_deadline(receipt, lease))


def once(ssh, devices, budget, guard):
    """Only a supervisor holding the verified post-Sustain handoff may call this."""
    guard()
    if os.path.lexists(DIR):
        return
    payload = bundle()
    cmd = command(devices)
    guard()
    budget.reserve(len(payload)+196608)
    guard()
    DIR.mkdir()
    with (DIR/'started.json').open('x') as f:
        json.dump(dict(payload=PIN, source=SHARED), f)
    out = measure(ssh, cmd, payload, guard, settle=220, timeout=225, limit=131072)
    guard()
    data = response(out)
    with (DIR/'observed.json').open('x') as f:
        json.dump(dict(payload=PIN, source=SHARED, results=data), f, allow_nan=False, sort_keys=True)
    stats = summary(data)
    with (DIR/'summary.json').open('x') as f:
        json.dump(stats, f, allow_nan=False, sort_keys=True)
    print('Routed capture comparison', stats, flush=True)
