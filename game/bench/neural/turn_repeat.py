"""E1206. Repeat paired real futures conditional on the locked E1202 deals.

The policy only sees its own prefix and later legal observations. Both
candidates consume the same new draws. Replica zero is a parity check.
Original and new outcomes are compared only after each batch is over.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
from time import perf_counter

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from controls import reference_hash
from dual_report import require
from span_window import _bind
from turn_factor import locked, ORIGINAL
from turn_field import load
from turn_horizon import Rollout, FIELD, TURNS, evaluate
from turn_paired import observed


class Repeat(Rollout):
    def source(self, frame):
        require(frame['branch'] in ('live', 'actual'), 'Synthetic row in real continuation')
        n = len(self.streams)
        key = super().source(frame)
        i, branch, _, w, seat = key
        r = self.config['replica']
        if r and len(self.streams) > n and branch == 'actual':
            job = self.config['jobs'][i]
            require(w == -1 and seat == 'runner', 'Unexpected private state')
            seed = [self.config['seed'], job['index'], job['corp'], job['turn'], branch, w, seat, 'e1206', r]
            self.streams[key] = Random(json.dumps(seed))
        return key

    def result(self):
        require(not self.paths, 'Unexpected simulated outcome')
        return [dict(**job, root=self.roots.get(i),
                     actual={str(a): v for (j, a), v in self.outcomes.items() if i == j})
                for i, job in enumerate(self.config['jobs'])]


# Use the identical packet processing and batching as the original study.
play = _bind(evaluate, Rollout=Repeat)


def verify(rows, refs, replica):
    require(type(replica) is int and 0 <= replica <= 3, 'Unexpected repeat')
    for i, (row, ref) in enumerate(zip(rows, refs, strict=True)):
        require(all(row[k] == ref[k] for k in ('index', 'corp', 'turn', 'root')), 'Changed root')
        actual = row['actual']
        require(set(actual) == set(ref['actual']) and all(
            observed(t) and str(t['candidate']) == k and t['i'] == i and t['world'] == -1
            and t['branch'] == ('actual' if row['root'] else 'live') for k, t in actual.items()),
            'Missing continuation')
        if replica == 0 or not row['root']:
            require(actual == ref['actual'], 'Control replay mismatch')


def run(grid, folder):
    refs, ev = locked(folder.parent, grid)
    runtime = shutil.which('bun')
    require(runtime, 'Bun required')
    torch.manual_seed(1199)
    torch.use_deterministic_algorithms(True)
    actor, _, pins = load(grid)

    def evidence():
        files = {f: sha256((HERE/f).read_bytes()).hexdigest() for f in
                 (*ev['code'], 'turn_paired.py', 'turn_factor.py', 'turn_repeat.py', 'offline/turn_repeat.ts')}
        require(pins == ev['pins'] and reference_hash() == ev['reference'] and str(torch.__version__) == ev['torch']
                and subprocess.check_output([runtime, '--version'], text=True).strip() == ev['runtime']
                and all(files[k] == v for k, v in ev['code'].items() if k != 'offline/turn_rollout.ts'),
                'Changed policy, simulator or runtime')
        return dict(original=ORIGINAL, seed=ev['seed'], code=files, pins=pins)

    start = perf_counter()
    before = evidence()
    folder.mkdir(exist_ok=False)
    cmd = [runtime, '--no-install', '--no-env-file', 'bench/neural/offline/turn_repeat.ts']
    with subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as proc:
        try:
            for replica in (1, 2, 3):
                counts, files = Counter(), {}
                for offset in range(0, 144, 16):
                    jobs = [dict(index=i, turn=TURNS[(i + int(grid == 'b')) % 2], corp=corp)
                            for i in range(offset, offset+16) for corp in FIELD]
                    config = dict(seed=ev['seed'], jobs=jobs, worlds=2, limit=3000, replica=replica)
                    ref = refs[3*offset:3*offset+len(jobs)]
                    if replica == 1 and offset == 0:
                        control, _ = play(proc, actor, dict(config, replica=0))
                        verify(control, ref, 0)
                        print('Matched original outcomes', len(control), flush=True)
                    rows, count = play(proc, actor, config)
                    verify(rows, ref, replica)
                    counts.update(count)
                    raw = json.dumps(rows, allow_nan=False).encode()
                    name = f'{replica}-{offset}.json'
                    with (folder/name).open('xb') as out:
                        out.write(raw)
                    files[name] = sha256(raw).hexdigest()
                    print(replica, offset+16, dict(counts), round(perf_counter()-start, 2), flush=True)
                require(evidence() == before, 'Changed during repeat')
                with (folder/f'result-{replica}.json').open('x') as out:
                    json.dump(dict(evidence=before, rows=counts, replica=replica, files=files,
                                   elapsed=perf_counter()-start), out, allow_nan=False, sort_keys=True)
            proc.stdin.close()
            require(proc.wait(timeout=15) == 0, 'Worker exit')
        finally:
            if proc.poll() is None:
                proc.kill()


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('folder', type=Path)
    run(**vars(cli.parse_args()))
