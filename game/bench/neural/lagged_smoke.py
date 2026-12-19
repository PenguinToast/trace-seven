"""CPU rehearsal of frozen opponents, both-seat audit and an iteration restart.

From game/ supply a completed E379 CPU pilot and a new directory under
.neural. Use the same local Bun, Rust simulator and embedded Python as E379.
The original pilot is never modified.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import lagged_trial
from lagged_credit import rotation

SOURCE = Path('.neural/bounded-ab-source')
SCRIPTS = SOURCE/'bench/neural'
ROOT = Path('.neural/lagged')
WORKER = """import sys,time
from pathlib import Path
sys.path.insert(0,str(Path.cwd()))
import queue_catalogue
script=Path(sys.argv[1])
sys.path.insert(0,str(script.parent))
queue_catalogue.worker(script,sys.argv[2:],time.monotonic())
"""


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read(path):
    return json.loads(path.read_bytes())


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def run(directory, argv, log):
    with (directory/ROOT/log).open('xb') as f:
        status = subprocess.run([sys.executable, '-B', '-u', '-c', WORKER, str(SCRIPTS/'native.py'), *argv],
                                cwd=directory, stdout=f, stderr=subprocess.STDOUT, timeout=420)
    if status.returncode:
        raise RuntimeError((directory/ROOT/log).read_text(errors='replace')[-1200:])


def prepare(pilot, directory):
    base = pilot/'.neural/panel-a'
    identity = read(base/'overlap/0000.ready.json')['identity']
    argv = identity['args']
    require(identity['worker'] == lagged_trial.WORKER and argv[argv.index('--device')+1] == 'cpu'
            and argv[argv.index('--iterations')+1] == '2' and argv[argv.index('--seed')+1] == '491'
            and digest(base/'scratch.pt') == identity['initial']
            and digest(base/'workload.json') == identity['workload'], 'Expected E379 A CPU fixture')
    directory.mkdir()
    shutil.copytree(pilot/SOURCE, directory/SOURCE)
    for name in ('queue_native.py', 'queue_catalogue.py'):
        shutil.copyfile(pilot/name, directory/name)
    folder = directory/SCRIPTS
    modules = {}
    for name in ('lagged_actors.py', 'lagged_credit.py', 'lagged_trial.py'):
        data = (HERE/name).read_bytes().replace(b'\r\n', b'\n')
        (folder/name).write_bytes(data)
        modules[name] = sha256(data).hexdigest()
    worker = folder/'native.py'
    worker.write_bytes(lagged_trial.inject(worker.read_bytes()))
    root = directory/ROOT
    root.mkdir()
    shutil.copyfile(base/'scratch.pt', root/'scratch.pt')
    (root/'experiment.json').write_text(json.dumps(dict(worker=digest(worker), inputs=modules)))
    schedule = read(base/'workload.json')
    for i, r in enumerate(schedule['rounds']):
        require(len(r['pairs']) == 2, 'Wrong smoke rotation')
        r.update(seed=f'lagged-pilot/0/{i}', games=8, parallel=8, pairs=r['pairs']*4)
    (root/'workload.json').write_text(json.dumps(schedule))
    argv.remove('--overlap-credit')
    argv[0] = str(ROOT/'workload.json')
    argv[argv.index('--checkpoint')+1] = str(ROOT/'scratch.pt')
    argv[argv.index('--parallel')+1] = '8'
    return argv


def evidence(root, label, i):
    p = root/label/f'{i:04d}'
    receipt = read(p.with_suffix('.ready.json'))
    audit, update, first, second, _ = receipt['log']
    info = update['rotation']
    full = read(p.with_suffix('.audit.json'))
    require(update['teacher_free'] is True and audit['verified'] == 8 and full['streamed']
            and [x['deal'] for x in full['checked']] == list(range(8)), 'Incomplete audit')
    roles = rotation(8, 491, i)
    rival = root/'control/0000.pt' if i and label == 'control' else root/'scratch.pt'
    seats = list(info['seats'].values())
    require(info['roles_sha256'] == sha256(json.dumps(roles, separators=(',', ':')).encode()).hexdigest()
            and info['rival_sha256'] == digest(rival)
            and info['rival_version'] == (i if label == 'control' else 0)
            and all(s['seats'] == 7 for s in seats) and len(seats) == 2
            and update['decisions'] == sum(s['decisions'] for s in seats)
            and info['all_decisions'] == sum(s['decisions']+s['excluded'] for s in seats),
            'Incorrect rival or seat assignments')
    for item in first, second:
        require(item['ppo']['steps'] == sum(s['rows'] for s in seats)
                and item['ppo']['choices'] == update['decisions'], 'Wrong learner exposure')
    for ext in ('.pt', '.json', '.choices.json', '.audit.json'):
        require(digest(p.with_suffix(ext)) == receipt['files'][ext], 'Changed training evidence')
    return dict(audit=full['checked'], choices=read(p.with_suffix('.choices.json')),
                learning=[first, second], rng=[receipt[k] for k in ('cpu', 'cuda', 'shuffle')],
                behavior=update['behavior_sha256'], rollout=update['rollout_sha256'],
                rotation=info, decisions=update['decisions'], checkpoint=receipt['files']['.pt'])


def same(a, b):
    if isinstance(a, torch.Tensor):
        return torch.equal(a, b)
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, (list, tuple)):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b, strict=True))
    return a == b


def smoke(pilot, output):
    output.mkdir()
    directory, restored = output/'continuous', output/'restored'
    argv = prepare(pilot, directory)
    root = directory/ROOT
    arms = {}
    for label, lag in [('control', 0), ('older', 8)]:
        cmd = [argv[0], str(ROOT/label), *argv[2:], '--rival-lag', str(lag)]
        run(directory, cmd, label+'.log')
        arms[label] = [evidence(root, label, i) for i in range(2)]
        if not lag:
            # Copy only a single committed boundary and start a fresh process.
            shutil.copytree(directory, restored, ignore=shutil.ignore_patterns('0001.*', '*.log'))
            run(restored, cmd, 'restart.log')
            require(evidence(restored/ROOT, label, 1) == arms[label][1], 'Changed resumed learner')
    a, b = arms.values()
    for field in ('audit', 'choices', 'learning', 'rng', 'behavior', 'rollout'):
        require(a[0][field] == b[0][field], 'Changed matched first update')
    left, right = (torch.load(root/k/'0000.pt', map_location='cpu', weights_only=True) for k in arms)
    require(all(same(left[k], right[k]) for k in ('model', 'optimizer')), 'Unmatched learner')
    return dict(decisions={k: [r['decisions'] for r in v] for k, v in arms.items()},
                restart=a[1]['checkpoint'], changed_deals=[
                    i for i, (x, y) in enumerate(zip(a[1]['choices'], b[1]['choices'], strict=True)) if x != y])


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('pilot', type=Path)
    cli.add_argument('output', type=Path)
    args = cli.parse_args()
    print(json.dumps(smoke(args.pilot.resolve(strict=True), args.output.resolve())))
