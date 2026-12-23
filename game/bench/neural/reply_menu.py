"""E1529. Does a planned switch still refer to the same two actions?

Recreate the first proposed change on the next Runner turn. Match the
public action features at that menu, before executing either option.
Use turn_follow for a single chosen opening and four worlds. A second,
separate process follows the real release branch. No training or search
outcomes enter the decision record.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reply_value as replay
from reply_value import first, study, require, save, _bind, evaluate

OUTPUT = first.ROOT/'reply-menu-e1529'


def signature(action):
    # Print, kind, server number, subroutine, ability and mode fields.
    # Ignore hand order, absolute row addresses, costs and menu indices.
    return [int(action[k]) for k in (0, 1, 4, 12, 13, 14, 15, 16, 22, 23)]


def proposal(scores, legal, chosen):
    require(0 <= chosen < len(legal) and len(legal) > 1, 'Not a switch')
    ranked = scores[:len(legal)].clone()
    ranked[chosen] = -torch.inf
    other = int(ranked.argmax())
    require(other != chosen and torch.isfinite(ranked[other]), 'No alternative')
    return [signature(legal[m]) for m in (chosen, other)]


class Actions(replay.Readout):
    def __call__(self, state, board, actions, **kwargs):
        out = super().__call__(state, board, actions, **kwargs)
        self.menu = actions
        self.scores = (out[0]/.6).log_softmax(-1)
        return out


class Probe(replay.Replay):
    def __init__(self, actor, config):
        super().__init__(actor, config)
        self.pairs = {}

    @torch.inference_mode()
    def predict(self, frames):
        if frames[0]['branch'] == 'live':
            # turn_follow takes a single root in either mode.
            self.preview = False
            try:
                return super().predict(frames)
            finally:
                self.preview = self.config['worlds'] == 4

        pending = []
        for j, f in enumerate(frames):
            i, w = f['i'], f['world']
            job = self.config['jobs'][i]
            if job['mask'] and (i, w) not in self.pairs and first.voluntary(f) and f['turn'] == job['turn']+1:
                key = (i, f['branch'], f['candidate'], w, 'runner')
                if first.alternate(job['mask'], f, job['turn']+1, self.visits[key, 1]):
                    pending.append((j, (i, w)))
        # The release arm always has suffix zero. Until this first bit
        # the real and proposed lines have the same observations and draws.
        moves = super().predict(frames)
        for j, key in pending:
            self.pairs[key] = proposal(self.actor.scores[j], self.actor.menu[j, :frames[j]['count']], moves[j])
        return moves

    def result(self):
        if not self.preview:
            return [dict(**item, pair=self.pairs.get((i, -1)))
                    for i, item in enumerate(super().result())]
        out = []
        for i, job in enumerate(self.config['jobs']):
            root = self.roots[i]
            a = root['moves'][job['code'] >> 3]
            values, pairs = [], []
            for w in range(4):
                p = self.paths[i, a, w]
                end = p['end']
                require(end['kind'] in ('terminal', 'horizon'), 'Missing forecast')
                values.append(p['two'] if 'two' in p else (1. if end['winner']=='runner' else -1.))
                pairs.append(self.pairs.get((i, w)))
            out.append(dict(root=root, values=values, pairs=pairs))
        return out


play = _bind(evaluate, Rollout=Probe)


def collect(sim, live, actor, grid, start, seed, rows, previews):
    scheduled = first.schedule(grid, start)
    batch, indices = [], []
    for i, (job, row) in enumerate(zip(scheduled, rows, strict=True)):
        mask = row['choices']['both'] & 15
        if mask and not row['issue']:
            batch.append(dict(**job, code=row['choices']['release'] >> 4, starts=row['starts'], mask=mask, suffix=0))
            indices.append(i)
    result = [None]*len(rows)
    if batch:
        config = dict(seed=seed, jobs=batch, limit=3000)
        forecast, _ = play(sim, actor, dict(**config, worlds=4))
        actual, _ = play(live, actor, dict(**config, worlds=0))
        for i, f, a in zip(indices, forecast, actual, strict=True):
            row = rows[i]
            require(replay.agrees(row, 'release', a) and f['root'] == a['root'], 'Changed prefix or live trace')
            base = 8*row['starts'].index(row['choices']['release'] >> 4)
            error = float(np.max(np.abs(np.asarray(f['values'])-previews[i]['two'][base])))
            require(error <= 1e-5, 'Drift in ordinary second-turn forecast')
            require((a['pair'] is not None) == bool(row['both']['changes'][1]), 'Wrong switch ordinal')
            result[i] = dict(actual=a['pair'], forecast=f['pairs'], error=error)
    return result


def inputs():
    return dict(**replay.inputs(), menu=sha256(Path(__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest())


def run(grid, shard, pilot=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and torch.get_num_threads() == 1, 'CPU only')
    torch.manual_seed(1517)
    torch.use_deterministic_algorithms(True)
    header = inputs()
    evidence, weights, bun = first.pins(grid)
    actor = Actions(first.policy(weights.absolute(), evidence['runner'], 'manual-compact-9-pass'))
    seed = 'click-dev-e1517-'+grid
    OUTPUT.mkdir(exist_ok=True)
    with first.worker(bun, first.SCRIPTS[1]) as sim, first.worker(bun, first.SCRIPTS[1]) as live:
        for start in range(shard*first.WIDTH, 2*first.WIDTH if pilot else 144, 2*first.WIDTH):
            path = OUTPUT/f'{grid}-{start}.json'
            meta = dict(**header, grid=grid, start=start)
            if not path.exists():
                rows = study.verify(study.OUTPUT, grid, start, first.OUTPUT, evidence, seed)
                pre = json.loads((study.OUTPUT/f'{grid}-{start}.preview.json').read_bytes())
                data = collect(sim, live, actor, grid, start, seed, rows, pre['previews'])
                save(path, dict(meta=meta, result=data), exclusive=True)
            require(json.loads(path.read_bytes())['meta'] == meta, 'Changed reply menu')
            print(grid, start, flush=True)
    require(header == inputs() and first.pins(grid)[0] == evidence, 'Runtime changed')


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('shard', choices=(0, 1), type=int)
    cli.add_argument('--pilot', action='store_true')
    run(**vars(cli.parse_args()))
