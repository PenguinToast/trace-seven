"""E1528. Recover only the Runner-visible value at the second turn.

Run reply_value.py a 0 for each grid a/b and shard 0/1. Replay release
only. Any disagreement with the previously scored trajectory requires
replaying the original batch in exactly its original order.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import two_round_choice as study
from two_round_choice import first, require, save
from span_window import _bind
from turn_horizon import evaluate

OUTPUT = first.ROOT/'reply-value-e1528'
FIRST = 'abbdd0465a9df550bb2f34eea5286315c4a65f09974e228a6673f7777dc3dd18'
SECOND = '69f2078a49f0da1e42be084579fed809cdf7969b36312ec3121672543bc2fa9e'


def pin(folder):
    files = sorted(folder.glob('*.json'))
    h = sha256()
    for path in files:
        h.update(path.name.encode()+b'\0'+sha256(path.read_bytes()).digest())
    return len(files), h.hexdigest()


def inputs():
    require(pin(first.OUTPUT) == (288, FIRST) and pin(study.OUTPUT) == (288, SECOND),
            'Wrong development panel')
    return dict(first=FIRST, second=SECOND, code=sha256(
        Path(__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest())


class Readout(first.Shared):
    def __call__(self, *args, **kwargs):
        out = super().__call__(*args, **kwargs)
        self.last = out[1]
        return out


def landmark(f, anchor):
    return (f['branch'] == 'actual' and f['side'] == 'runner'
            and f['main'] and f['turn'] == anchor+1)


class Replay(study.TwoRounds):
    def __init__(self, actor, config):
        super().__init__(actor, config)
        self.values = {}

    def predict(self, frames):
        # The value and action logits use the same pre-move input.
        # No move has been sent to the engine yet.
        moves = super().predict(frames)
        for j, f in enumerate(frames):
            i = f['i']
            if i not in self.values and landmark(f, self.config['jobs'][i]['turn']):
                self.values[i] = float(self.actor.last[j])
        return moves

    def result(self):
        rows = []
        for i, job in enumerate(self.config['jobs']):
            root = self.roots.get(i)
            a = root['moves'][job['code'] >> 3] if root else -1
            end = self.outcomes[i, a]
            rows.append(dict(root=root, trace=self.history[i].hexdigest(),
                             winner=end['winner'], steps=end['steps'], value=self.values.get(i)))
        return rows


play = _bind(evaluate, Rollout=Replay)


def agrees(row, arm, got):
    return (row['root_info'] == got['root'] and
            all(row[arm][k] == got[k] for k in ('trace', 'winner', 'steps')))


def collect(proc, actor, grid, start, seed, rows):
    def replay(arms):
        jobs = [dict(**job, code=m >> 4, suffix=m & 15)
                for job, r in zip(first.schedule(grid, start), rows, strict=True)
                for m in (r['choices'][a] for a in arms)]
        results, _ = play(proc, actor, dict(seed=seed, jobs=jobs, worlds=0, limit=3000))
        return results
    single = replay(('release',))
    drift = sum(not agrees(r, 'release', got) for r, got in zip(rows, single, strict=True))
    if drift:
        all_arms = replay(study.ARMS)
        single = []
        for i, r in enumerate(rows):
            group = all_arms[i*8:i*8+8]
            group = dict(zip(study.ARMS, group, strict=True))
            require(all(agrees(r, a, obs) for a, obs in group.items()), 'Original batch drift')
            require(group['release']['value'] == group['both']['value'], 'Changed landmark')
            single.append(group['release'])
    return dict(drift=drift, values=[r['value'] for r in single])


def check(rows, result):
    require(type(result['drift']) is int and 0 <= result['drift'] <= len(rows), 'Bad drift count')
    for r, v in zip(rows, result['values'], strict=True):
        require(v is None or (type(v) is float and -1 <= v <= 1 and not r['issue']), 'Invalid value')
        if v is None:
            require(r['release']['trace'] == r['both']['trace'] and not r['release']['mains'][1],
                    'Missing live landmark')


def run(grid, shard, pilot=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and torch.get_num_threads() == 1, 'CPU only')
    torch.manual_seed(1517)
    torch.use_deterministic_algorithms(True)
    header = inputs()
    evidence, weights, bun = first.pins(grid)
    actor = Readout(first.policy(weights.absolute(), evidence['runner'], 'manual-compact-9-pass'))
    seed = 'click-dev-e1517-'+grid
    OUTPUT.mkdir(exist_ok=True)
    with first.worker(bun, first.SCRIPTS[1]) as proc:
        for start in range(shard*first.WIDTH, 2*first.WIDTH if pilot else 144, 2*first.WIDTH):
            path = OUTPUT/f'{grid}-{start}.json'
            rows = study.verify(study.OUTPUT, grid, start, first.OUTPUT, evidence, seed)
            meta = dict(**header, grid=grid, start=start)
            if not path.exists():
                result = collect(proc, actor, grid, start, seed, rows)
                check(rows, result)
                save(path, dict(meta=meta, result=result), exclusive=True)
            data = json.loads(path.read_bytes())
            require(data['meta'] == meta, 'Wrong replay')
            check(rows, data['result'])
            print(grid, start, 'drift', data['result']['drift'], flush=True)
    require(header == inputs() and first.pins(grid)[0] == evidence, 'Runtime changed')


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('shard', choices=(0, 1), type=int)
    cli.add_argument('--pilot', action='store_true')
    run(**vars(cli.parse_args()))
