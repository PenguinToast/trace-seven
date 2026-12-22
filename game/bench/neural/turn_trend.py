"""E1420. Is the direction learned over ten courses still useful at play time?

From operator game/ with CUDA hidden, one CPU thread and Bun 1.4.4.
Run turn_trend.py ORIGIN SHARD. Use --pilot for separate equality checks.
Always use the newer recurrent player. Only voluntary main decisions can
tilt toward or away from moves whose relative support grew during training.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
from pathlib import Path
import sys

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from arena import _draws, _sample
from checkpoint_window import require, regular
from model import batch_rows
from span_window import _bind
import turn_blocks as blocks
import turn_parts as parts
import turn_switch as prior
from wire import words


ORIGINS, SHARDS, FIELD = blocks.ORIGINS, blocks.SHARDS, blocks.FIELD
WIDTH, offsets = blocks.WIDTH, blocks.offsets
OUTPUT = Path('.neural/turn-trend-e1420')
ARMS = ('base', 'further', 'back', 'first', 'later')
# Indices into the proposals from the shared draw. Columns are opening,
# later main, nonmain and forced. The last two always use the base.
ROUTE = dict(base=(0,0,0,0), further=(1,1,0,0), back=(2,2,0,0),
             first=(1,0,0,0), later=(0,1,0,0))
config = _bind(blocks.config, ARMS=ARMS)


def identity(origin, pilot=False):
    spec = parts.identity(origin, pilot)
    spec['seed'] = ('trend-pilot-e1420-' if pilot else 'trend-dev-e1420-')+origin[0]
    spec['code']['turn_trend.py'] = sha256(regular(Path(__file__)).read_bytes().replace(b'\r\n', b'\n')).hexdigest()
    return spec


def contrast(early, late):
    """Bound likelihood changes without a floor for illegal or rare options."""
    valid = np.isfinite(late)
    require(early.shape == late.shape and late.ndim == 2 and valid.any(1).all()
            and np.array_equal(np.isfinite(early), valid)
            and np.isneginf(early[~valid]).all() and np.isneginf(late[~valid]).all(),
            'Different legal actions')
    diff = np.subtract(late, early, where=valid, out=np.zeros_like(late))
    direction = np.tanh(.5*diff)
    p = np.exp(late)
    total = p.sum(1, keepdims=True)
    require(np.max(np.abs(total-1)) < 1e-5, 'Expected log probabilities')
    tilt = .45*(direction-(direction*p).sum(1, keepdims=True)/total)
    return late+np.log1p(tilt), late+np.log1p(-tilt), .5*(p*np.abs(tilt)).sum(1)/total[:, 0]


class Game(prior.Game):
    def __init__(self, job, zero, seed):
        super().__init__(job, zero)
        self.phases = bytearray()
        self.changes = bytearray()

    def act(self, frame, moves, tv):
        name = self.phase(frame)
        require(len(moves) == 3 and all(0 <= m < frame['count'] for m in moves), 'Bad proposals')
        index = parts.PHASES.index(name)
        mode = ROUTE[self.job['arm']][index]
        chosen = moves[mode]
        self.phases.append(48+index)
        self.changes.append(48+int(moves[1] != moves[0])+2*int(moves[2] != moves[0]))
        self.tally[name] += 1
        self.tally[name+'_tv'] += tv
        self.tally[name+'_different'] += int(moves[1] != moves[0])
        self.tally['changed'] += int(chosen != moves[0])
        self.tally['late_rows'] += 1
        self.trace.update(frame['row'].encode())
        self.trace.update(chosen.to_bytes(4, 'little'))
        return chosen

    def result(self):
        return dict(super().result(), phases=self.phases.decode(), changes=self.changes.decode())


class Trend(prior.Switch):
    __init__ = _bind(blocks.Blocks.__init__, Game=Game)

    @torch.inference_mode()
    def respond(self, batch):
        ids = [f['i'] for f in batch]
        require(len(set(ids)) == len(ids) and min(ids) >= 0 and max(ids) < len(self.games), 'Wrong batch')
        compact = [words(f['row']) for f in batch]
        counts = [f['count'] for f in batch]
        require(counts == [r[1] for r in compact], 'Changed menu size')
        x = batch_rows(compact, self.actors[0].device, self.actors[0].spec)
        uniforms = _draws(ids, self.rng)
        scores = []
        for k, actor in enumerate(self.actors):
            h = torch.stack([self.games[i].memory[k] for i in ids])
            logits, _, _, hidden = actor(*x, hidden=h, compute_belief=False)
            scores.append((logits/.6).log_softmax(-1).numpy())
            for j, i in enumerate(ids):
                self.games[i].memory[k] = hidden[j].clone()
        early, late = scores
        require(np.array_equal(np.isfinite(late), np.arange(late.shape[1]) < np.asarray(counts)[:, None]),
                'Invalid reference mask')
        plus, minus, tv = contrast(early, late)
        proposals = [_sample(logp, ids, self.rng, uniforms) for logp in (late, plus, minus)]
        common, answers = {}, []
        for j, i in enumerate(ids):
            g, f = self.games[i], batch[j]
            moves = tuple(p[j] for p in proposals)
            key = i//len(ARMS), g.trace.digest()
            observed = (f['row'], f['steps'], f['turn'], f['main'], moves)
            require(common.setdefault(key, observed) == observed, 'Changed common prefix')
            answers.append(g.act(f, moves, float(tv[j])))
        self.rows['runner'] += len(batch)
        return answers


play = _bind(prior.evaluate, Rollout=Trend)
check_common = _bind(prior.validate, ARMS=ARMS)


def validate(rows, cfg):
    n = check_common(rows, cfg)
    for j, row in enumerate(rows):
        phases, flags = row['phases'], row['changes']
        tally = Counter(row['tally'])
        require(set(phases+flags) <= set('0123') and len(phases) == len(flags) == tally['late_rows'],
                'Incomplete proposals')
        mode = row['arm']
        different, changes = Counter(), 0
        for phase, code in zip(phases, flags, strict=True):
            if int(code) & 1:
                different[phase] += 1
            active = (phase == '0' and mode in ('first','further','back')
                      or phase == '1' and mode in ('later','further','back'))
            if active and int(code) & (2 if mode == 'back' else 1):
                changes += 1
        require(changes == tally['changed'] and all(phases.count(str(k)) == tally[name]
                and different[str(k)] == tally[name+'_different'] for k, name in enumerate(parts.PHASES)),
                'Inconsistent intervention')
        if not changes:
            require(row['trace'] == rows[j-j%len(ARMS)]['trace'], 'Divergence without a changed choice')
    return n


checked = _bind(blocks.checked, config=config, validate=validate)
run = _bind(blocks.run, identity=identity, config=config, play=play, checked=checked,
            validate=validate, OUTPUT=OUTPUT)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('origin', choices=ORIGINS)
    cli.add_argument('shard', type=int, choices=range(SHARDS))
    cli.add_argument('--pilot', action='store_true')
    run(**vars(cli.parse_args()))
