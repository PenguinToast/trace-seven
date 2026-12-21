"""E1204. Complete the crossed simulated-world × policy-draw design of E1202."""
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
from turn_field import load
from turn_horizon import Rollout, FIELD, TURNS
from turn_paired import checked

ORIGINAL = 'd55e095c9def6418e47b93834a4253813aacbfc65435ba49c5b81ae65fb58750'


def locked(directory, grid):
    raw = (directory/'turn-comparison-e1199-repeat.json').read_bytes()
    require(sha256(raw).hexdigest() == ORIGINAL, 'Wrong E1202 comparison')
    rows, evidence, files = checked(directory/f'turn-repeat-e1199-{grid}', grid, 144, 'repeat')
    require(files == json.loads(raw)['files'][grid], 'Changed E1202 data')
    return rows, evidence


class Cross(Rollout):
    def __init__(self, actor, config, swap):
        super().__init__(actor, config)
        self.swap = swap

    def source(self, frame):
        require(frame['branch'] in ('live', 'sample'), 'Actual continuation in synthetic worker')
        n = len(self.streams)
        key = super().source(frame)
        i, branch, _, world, side = key
        if self.swap and len(self.streams) > n and branch == 'sample':
            job = self.config['jobs'][i]
            require(world in (0, 1), 'Expected two worlds')
            # Keep both actions on common draws, with separate counters per
            # seat and per path. Neither recurrent state nor worlds are swapped.
            seed = [self.config['seed'], job['index'], job['corp'], job['turn'], branch, 1-world, side]
            self.streams[key] = Random(json.dumps(seed))
        return key

    def result(self):
        require(set(self.outcomes) == {(i, -1) for i in range(len(self.config['jobs']))
                                       if i not in self.roots}, 'Unexpected real outcomes')
        return [dict(**job, root=self.roots.get(i), live=self.outcomes.get((i, -1)),
                     paths=[p for (j, _, _), p in self.paths.items() if i == j])
                for i, job in enumerate(self.config['jobs'])]


def verify(rows, prior, *, diagonal=False):
    for row, ref in zip(rows, prior, strict=True):
        require(all(row[k] == ref[k] for k in ('index', 'turn', 'corp', 'root'))
                and row['live'] == ref['actual'].get('-1'), 'Different root or live game')
        paths = row['paths']
        keys = {(p['end']['candidate'], p['end']['world']) for p in paths}
        moves = row['root']['moves'] if row['root'] else []
        require(len(paths) == len(keys) and keys == {(a, w) for a in moves for w in (0, 1)},
                'Incomplete or duplicate samples')
        if diagonal:
            require(paths == ref['paths'], 'Diagonal did not reproduce E1202')


def evaluate(proc, actor, config, swap):
    rollout = Cross(actor, config, swap)
    message = config
    while True:
        proc.stdin.write(json.dumps(message, allow_nan=False)+'\n')
        proc.stdin.flush()
        line = proc.stdout.readline()
        require(line, 'Factor worker failed')
        packet = json.loads(line)
        for event in packet['results']:
            rollout.finish(event)
        require(packet['done'] == (not packet['batch']), 'Malformed final packet')
        if packet['done']:
            return rollout.result(), rollout.rows
        message = rollout.respond(packet['batch'])


def run(grid, folder):
    prior, ev = locked(folder.parent, grid)
    runtime = shutil.which('bun')
    require(runtime, 'Bun required')
    torch.manual_seed(1199)
    torch.use_deterministic_algorithms(True)
    actor, _, pins = load(grid)

    def evidence():
        files = {f: sha256((HERE/f).read_bytes()).hexdigest() for f in
                 (*ev['code'], 'turn_paired.py', 'turn_factor.py', 'offline/turn_factor.ts')}
        require(pins == ev['pins'] and reference_hash() == ev['reference'] and str(torch.__version__) == ev['torch']
                and subprocess.check_output([runtime, '--version'], text=True).strip() == ev['runtime']
                and all(files[k] == v for k, v in ev['code'].items() if k != 'offline/turn_rollout.ts'),
                'Different policy, runtime or simulator')
        return dict(original=ORIGINAL, seed=ev['seed'], code=files, pins=pins)

    start = perf_counter()
    before = evidence()
    counts, hashes = Counter(), {}
    folder.mkdir(exist_ok=False)
    cmd = [runtime, '--no-install', '--no-env-file', 'bench/neural/offline/turn_factor.ts']
    with subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as proc:
        try:
            for offset in range(0, 144, 16):
                jobs = [dict(index=i, turn=TURNS[(i + int(grid == 'b')) % 2], corp=corp)
                        for i in range(offset, offset+16) for corp in FIELD]
                config = dict(seed=ev['seed'], jobs=jobs, worlds=2, limit=3000)
                ref = prior[3*offset:3*offset+len(jobs)]
                if not offset:
                    control, _ = evaluate(proc, actor, config, False)
                    verify(control, ref, diagonal=True)
                    print('Matched diagonal', len(control), flush=True)
                rows, count = evaluate(proc, actor, config, True)
                verify(rows, ref)
                counts.update(count)
                raw = json.dumps(rows, allow_nan=False).encode()
                name = f'{offset}.json'
                with (folder/name).open('xb') as out:
                    out.write(raw)
                hashes[name] = sha256(raw).hexdigest()
                print(offset+16, dict(counts), round(perf_counter()-start, 2), flush=True)
            proc.stdin.close()
            require(proc.wait(timeout=15) == 0, 'Worker exit')
        finally:
            if proc.poll() is None:
                proc.kill()
    require(evidence() == before, 'Changed during measurement')
    with (folder/'result.json').open('x') as out:
        json.dump(dict(evidence=before, rows=counts, files=hashes, elapsed=perf_counter()-start),
                  out, sort_keys=True, allow_nan=False)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('folder', type=Path)
    run(**vars(cli.parse_args()))
