"""E1249. Compare earlier first clicks with decisions near the public points goal.

Run turn_stakes.py GRID ARM FOLDER once in each of the four cells, CPU only.
Same registered pairs, shuffles and Runner draws until the first intervention.
Outcomes are recorded only for development analysis.
"""
from argparse import ArgumentParser
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from time import perf_counter

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular, require
from controls import reference_hash, runtime_identity
from turn_horizon import ARMS, FIELD, TURNS, evaluate, select
from turn_recall import load
from turn_recall_score import REPORT, RUNNERS, REFEREE
from turn_repeat import play, verify

ARMS_BY_TIME = ('early', 'close')
BATCH = 16
REPEATS = 2


def config(grid, arm, offset):
    require(grid in ('a','b') and arm in ARMS_BY_TIME and offset in range(0,144,BATCH), 'Bad cell')
    jobs = [dict(index=i, corp=corp, turn=TURNS[(i+int(grid == 'b'))%2],
                 **({'close':True} if arm == 'close' else {}))
            for i in range(offset, offset+BATCH) for corp in FIELD]
    return dict(seed='turn-stakes-e1249-'+grid, worlds=2, limit=3000, jobs=jobs)


def validate(record, grid, arm, offset):
    jobs = config(grid, arm, offset)['jobs']
    rows = record['rows']
    require(len(rows) == len(jobs) and len(record['repeats']) == REPEATS, 'Partial panel')
    for i,(row, job) in enumerate(zip(rows, jobs, strict=True)):
        root = row['root']
        require(all(row[k] == v for k,v in job.items()) and bool(row.get('close')) == (arm == 'close'),
                'Wrong opening')
        if root:
            if arm == 'close':
                require(root['turn'] > row['turn'] and len(root['needed']) == 2
                        and min(root['needed']) <= 3, 'Wrong late menu')
            else:
                require(root['turn'] == row['turn'] and 'needed' not in root, 'Wrong early menu')
        paths = {(p['end']['candidate'],p['end']['world']):p for p in row['paths']}
        require(len(paths) == len(row['paths']) == (4 if root else 0), 'Wrong path count')
        choices, scores = select(root, paths, 2) if root else (dict.fromkeys(ARMS,-1), None)
        require(choices == row['choices'] and scores == row['scores'] and
                set(row['actual']) == {str(a) for a in (root['moves'] if root else [-1])}
                and all(row[h] == row['actual'][str(a)] for h,a in choices.items()), 'Changed ranking')
    verify(rows, rows, 0)
    for j,replay in enumerate(record['repeats'],1):
        verify(replay, rows, j)


def encode(data):
    return json.dumps(data, allow_nan=False, sort_keys=True).encode()


@contextmanager
def engine(bun, name):
    args = [bun, '--no-install', '--no-env-file', HERE/'offline'/name]
    with subprocess.Popen(args, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as proc:
        try:
            yield proc
            proc.stdin.close()
            require(proc.wait(timeout=20) == 0, 'Invalid worker exit')
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()


def save(path, data):
    raw = encode(data)
    with path.open('xb') as f:
        f.write(raw)
    require(regular(path).read_bytes() == raw, 'Publication mismatch')
    return sha256(raw).hexdigest()


def run(grid, arm, folder, pilot=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.manual_seed(1249)
    torch.use_deterministic_algorithms(True)
    actor, _, pins = load(grid)
    bun = shutil.which('bun')
    require(bun and pins['report'] == REPORT and pins['runner'] == RUNNERS[grid]
            and reference_hash() == REFEREE, 'Unexpected Grow pilot or engine')

    def evidence():
        code = {f:sha256(regular(HERE/f).read_bytes()).hexdigest() for f in
                ('turn_stakes.py','turn_horizon.py','turn_repeat.py','turn_paired.py','turn_recall.py',
                 'offline/turn_branch.ts','offline/turn_rollout.ts','offline/turn_repeat.ts')}
        return dict(grid=grid, arm=arm, pilot=pilot, pins=pins, reference=reference_hash(), code=code,
                    runtime=runtime_identity(bun), torch=str(torch.__version__))

    before = evidence()
    folder.mkdir()
    started, files = perf_counter(), {}
    with engine(bun,'turn_rollout.ts') as base, engine(bun,'turn_repeat.ts') as repeat:
        for offset in range(0, BATCH if pilot else 144, BATCH):
            batch = config(grid, arm, offset)
            rows, counts = evaluate(base, actor, batch)
            refs = json.loads(encode(rows))
            if not offset:
                original,_ = play(repeat, actor, dict(batch, replica=0))
                verify(original, refs, 0)
                print('Control verified', len(refs), flush=True)
            copies = []
            for j in range(1, REPEATS+1):
                future,n = play(repeat, actor, dict(batch, replica=j))
                verify(future, refs, j)
                copies.append(future)
                counts.update(n)
            record = dict(rows=refs, repeats=copies, counts=counts)
            validate(record, grid, arm, offset)
            name = str(offset)+'.json'
            files[name] = save(folder/name, record)
            print('Checked', offset+BATCH, round(perf_counter()-started, 1), flush=True)
    require(before == evidence(), 'Changed system')
    print('Verified', save(folder/'result.json', dict(evidence=before, files=files)), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a','b'))
    cli.add_argument('arm', choices=ARMS_BY_TIME)
    cli.add_argument('folder', type=Path)
    cli.add_argument('--pilot', action='store_true')
    run(**vars(cli.parse_args()))
