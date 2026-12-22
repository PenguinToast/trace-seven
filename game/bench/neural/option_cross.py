"""E1320. Keep a plan through a second Runner turn or draw again.

Run option_cross.py SHARD with CUDA hidden from operator game/. Both
policies keep a plan within a turn. They have identical opening draws,
use the same learned code distribution and change no weights.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
import math
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from option_carry import Carry
from option_repeat import models, study, results
from option_transfer import FIELD, SHARDS, WIDTH, field, offsets, ts
from span_window import _bind


TRAINING = {
    "hold": "d0235a666540419602e99b10b3f5720dbd61f121d96ea8b261a5e2ac6a523cf4",
    "plain": "5246ce45d6aeddf36c55a4a81829f49237965114364b5e9f42668b7f0710d067",
    "grouped": "3b8a1349ed89a1d5802edc4daca6d4227f34bb50d6cdd8c862d733280d87bf0d"
}
FITS = ('original', 'repeat')
ARMS = tuple(f'{fit}-{mode}' for fit in FITS for mode in ('hold', 'redraw'))
SEED = 'option-cross-e1320-c'


def jobs(start, seed=SEED):
    require(start in range(0, 144, WIDTH), 'Unexpected grid index')
    return dict(seed=seed, worlds=0, limit=ts.LIMIT, jobs=[
        dict(index=i, corp=foe, arm=arm, turn=3)
        for i in range(start, start+WIDTH) for foe in FIELD for arm in ARMS])


def manifest():
    spec = study.manifest()
    for f in ('option_repeat.py', 'option_cross.py', 'option_carry.py', 'option_play.py'):
        spec['code'][f] = sha256((ts.HERE/f).read_bytes()).hexdigest()
    return dict(spec, seed=SEED, arms=list(ARMS), heads=dict(original=study.GROUPED, repeat=TRAINING),
                sampling='double-cdf', intervention='redraw-once-from-opening')


def frozen(root):
    net, a = study.frozen(root)
    second, b = models(root, TRAINING)
    other = second.state_dict()
    require(net.spec == second.spec and net.state_dict().keys() == other.keys()
            and all(torch.equal(p, other[k]) for k,p in net.state_dict().items()), 'Different base policy')
    return net, dict(original=a['grouped'], repeat=b['grouped'])


def directory(root, shard):
    return root/f'option-cross-e1320-{shard}'


class Cross(study.Actor):
    def __init__(self, actors, config):
        super().__init__(actors, config)
        self.plans = [field.Redraw(f"{config['seed']}/{g.job['index']}/{g.job['corp']}/plan") for g in self.games]
        self.paths = [Carry() for _ in self.games]
        self.split = [None for _ in self.games]

    @torch.inference_mode()
    def respond(self, batch):
        ids = [f['i'] for f in batch]
        require(len(set(ids)) == len(ids) and min(ids) >= 0 and max(ids) < len(self.games), 'Unexpected slots')
        phases = [self.games[i].phase(f) for i,f in zip(ids, batch, strict=True)]
        base, after, state, moves = self.base([study.visible(f) for f in batch], ids)
        base_probs = (base/study.TEMPERATURE).log_softmax(1).numpy()
        main = [j for j,p in enumerate(phases) if p in ('first', 'later')]
        laws = {}
        for fit in FITS:
            selected = [j for j in main if self.games[ids[j]].job['arm'].startswith(fit+'-')]
            if not selected:
                continue
            head = self.heads[fit]
            prior = head.manager(state[selected]).log_softmax(1).numpy()
            scores = study.scores(base[selected], moves[selected], head)
            logs = (scores/study.TEMPERATURE).log_softmax(2).numpy()
            laws.update({j:(prior[k], logs[k]) for k,j in enumerate(selected)})
        require(len(laws) == len(main), 'Unknown executor')

        actions = []
        for j, (i, f) in enumerate(zip(ids, batch, strict=True)):
            game, n = self.games[i], f['count']
            if j in laws:
                prior, logs = laws[j]
                alternate, first, _, held = self.plans[i].decide(game.turn, prior)
                if held != alternate and self.split[i] is None:
                    # Stop at the first opportunity for the two executors
                    # to differ. Check observation, prior history and codes.
                    self.split[i] = [game.step, game.trace.hexdigest(), sha256(f['row'].encode()).hexdigest(),
                                     held, alternate]
                code = held if game.job['arm'].endswith('-hold') else alternate
                probs = logs[code]
            else:
                probs = base_probs[j]
            require(np.isneginf(probs[n:]).all(), 'Invalid action mask')
            action = field.pilot.sample(probs[:n], self.rng[i])
            if j in laws:
                self.paths[i].observe(game.turn, first, prior, logs[:, :n], action)
            game.tally[phases[j]] += 1
            game.memory[0] = after[j].clone()
            game.trace.update(f['row'].encode())
            game.trace.update(action.to_bytes(4, 'little'))
            actions.append(action)
        self.rows.update(runner=len(ids), evaluated=len(ids))
        return actions

    def result(self):
        return [dict(r, law=path.report(), split=split)
                for r,path,split in zip(super().result(), self.paths, self.split, strict=True)]


def validate(rows, config):
    count = 0
    for j, (r, job) in enumerate(zip(rows, config['jobs'], strict=True)):
        require({k:r[k] for k in job} == job and r['winner'] in ('runner','corp') and
                0 < r['steps'] <= ts.LIMIT and len(bytes.fromhex(r['trace'])) == 32, 'Invalid outcome')
        t = Counter(r['tally'])
        law = r['law']
        require(set(t) <= {'first','later','forced','other'} and all(type(n) is int and n >= 0 for n in t.values())
                and sum(t.values()) <= r['steps'] and law['windows'] + law['crossed'] == t['first']
                and 0 <= law['crossed'] <= law['windows'] and law['crossed'] <= law['next'] <= t['first']+t['later']
                and 0 <= law['tv'] <= law['next'] and 0 <= law['kl'] < math.inf and math.isfinite(law['ratio']),
                'Incomplete second-turn evidence')
        if j % 2:
            a = rows[j-1]
            require(a['split'] == r['split'], 'Different play before intervention')
            if r['split'] is None:
                require(a['trace'] == r['trace'], 'Different play without intervention')
            if a['trace'] == r['trace']:
                require(a['winner'] == r['winner'] and a['steps'] == r['steps'], 'Inconsistent terminal')
        count += sum(t.values())
    return count


play = _bind(ts.evaluate, Rollout=Cross)
_run = _bind(study.run, manifest=manifest, frozen=frozen, SEED=SEED, play=play,
             directory=directory, jobs=jobs, validate=validate, FIELD=FIELD, ARMS=ARMS)


def report(pins):
    from option_cross_results import compare
    root = field.cpu()
    frozen(root)
    read = _bind(results.read, run=sys.modules[__name__])
    rows, totals = read(root, pins, spec=manifest(), directory=directory, seed=SEED)
    return dict(pins=pins, counts=totals, steps=sum(r['steps'] for r in rows),
                panels=compare(study.turn_robust.families(), rows))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('shard', type=int, choices=range(SHARDS))
    cli.add_argument('--smoke', action='store_true')
    _run(**vars(cli.parse_args()))
