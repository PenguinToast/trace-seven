"""E1127. Audit temporally coherent exploration on real Scratch trajectories.

From operator game/, CUDA hidden, run direction_trial.py JOB DIRECTORY.
Each CPU actor uses the original audited training protocol with fresh deal
seeds. No gradient updates, teacher labels or development opponents.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import sys
from tempfile import TemporaryDirectory
from time import monotonic
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_dispatch as source
import arena
from dual_report import require
import menu_scratch
import model
import native
import native_audit
from simulator_cost import ORIGINAL

ARMS = ('clean', 'redraw', 'persistent')
AXES = 8
ETA = .45
GAMES = 96
WINDOW = 40


def directions():
    # A fixed orthogonal frame, independent of every model and deal.
    v = np.random.default_rng(1127).standard_normal((192, AXES))
    q, r = np.linalg.qr(v, mode='reduced')
    q *= np.sign(r.diagonal())
    return torch.tensor(q, dtype=torch.float32)


def codes(job, i):
    # The first code and the categorical draws are shared between arms.
    # Choices, list contents, auxiliary labels and other games never enter.
    return random.Random(f'E1127/{job}/{i}')


def tilt(logp, h, signed, strength=ETA):
    """Tilt legal probabilities in an exactly zero-mean pair of directions.

    Center under clean p, then divide by the legal range. For either sign
    |delta| <= strength, and the two normalized distributions average to p.
    Constant legal scores stay unchanged. Padded actions remain impossible.
    """
    require(0 <= strength < 1, 'Unsafe exploration strength')
    live = logp.isfinite()
    z = (h * signed[:, None]).sum(-1)
    lo = z.masked_fill(~live, torch.inf).amin(1, keepdim=True)
    hi = z.masked_fill(~live, -torch.inf).amax(1, keepdim=True)
    unit = ((z-lo)/(hi-lo).clamp_min(1e-4)).masked_fill(~live, 0.)
    p = logp.softmax(-1)
    delta = strength*(unit-(p*unit).sum(-1, keepdim=True))
    return logp + torch.log1p(delta)


def key(deck):
    return deck['side'], deck['identity'], tuple(sorted(deck['cards'].items()))


def schedule(job):
    course = menu_scratch.course(job)
    rng = random.Random(1127)
    chosen, used = [], set()
    for fmt in ('standard', 'open'):
        eligible = [i for i, (a, b) in enumerate(course['pairs']) if a['format'] == b['format'] == fmt]
        rng.shuffle(eligible)
        subset = []
        for i in eligible:
            keys = {key(d) for d in course['pairs'][i]}
            if used.isdisjoint(keys):
                subset.append(i)
                used.update(keys)
                if len(subset) == GAMES//2:
                    break
        chosen.extend(subset)
    require(len(chosen) == GAMES and len(used) == 2*GAMES, 'Require list-disjoint ordinary deals')
    spec = dict(course, games=GAMES, parallel=GAMES, pairs=[course['pairs'][i] for i in chosen],
                seed='direction-1127/'+job)
    return spec, chosen


class Measure:
    """Observer for policy features and public action kinds before sampling."""

    def __init__(self, job, arm, n):
        self.arm = arm
        self.bank = directions()
        self.generators = [codes(job, i) for i in range(n)]
        self.first = [self.draw(i) for i in range(n)]
        self.calls = [0]*n
        self.main = [[] for _ in range(n)]
        self.plays = [set() for _ in range(n)]
        self.kl = [0.]*n
        self.variation = [0.]*n
        self.log = [[] for _ in range(n)]
        self.fields = self.features = None

    def draw(self, i):
        return self.generators[i].randrange(2*AXES)

    def code(self, i):
        if self.arm == 'redraw' and self.calls[i]:
            return self.draw(i)
        return self.first[i]

    def capture(self, module, args):
        # Neither hook mutates the actor, memory or value prediction.
        require(self.fields is None, 'Unconsumed state')
        self.fields = args[0], args[2]

    def activation(self, module, args):
        require(self.features is None, 'Unconsumed action features')
        self.features = args[0]

    def sample(self, logp, seats, generators, draws=None):
        state, actions = self.fields
        features = self.features
        self.features = self.fields = None
        l = torch.from_numpy(logp)
        require(features.shape == (*l.shape, 192) and torch.equal(l.isfinite(), actions[:, :, 1] != 0)
                and state[:, 0].tolist() == [int(side == 'runner') for _, side in seats],
                'Wrong neural row order or padding')
        selected = [j for j, (_, side) in enumerate(seats) if side == 'runner' and actions[j, 1:, 1].any()]
        if not selected:
            return self.base(logp, seats, generators, draws)
        ids = [seats[j][0] for j in selected]
        tags = [self.code(i) for i in ids]
        axis = torch.tensor(tags)
        signed = self.bank.T[axis//2] * (1-2*(axis % 2))[:, None]
        base = l[selected]
        variant = base if self.arm == 'clean' else tilt(base, features[selected], signed)
        scores = logp.copy()
        scores[selected] = variant.numpy()
        moves = self.base(scores, seats, generators, draws)
        p, q = base.double().softmax(1), variant.double().softmax(1)
        diff = (variant-base).masked_fill(~base.isfinite(), 0.).double()
        kl = (q*diff).sum(1)
        tv = .5*(p-q).abs().sum(1)
        require(torch.isfinite(kl).all() and (kl > -1e-5).all(), 'Invalid policy movement')
        for k, (j, i) in enumerate(zip(selected, ids, strict=True)):
            move = moves[j]
            if self.calls[i] == 0:
                self.log[i] = [tags[k], move]
            self.calls[i] += 1
            self.kl[i] += float(kl[k])
            self.variation[i] += float(tv[k])
            # Active Runner main action outside a run, as in E1052.
            s = state[j].tolist()
            if s[1] != 1 or s[3] != 2 or s[24] != 0:
                continue
            a = actions[j].numpy()
            kind, card = map(int, (a[move, 1], a[move, 0]))
            if kind == 4:
                self.plays[i].add(card)
            if len(self.main[i]) < WINDOW:
                masses = np.bincount(a[:, 1], weights=p[k].numpy())
                residual = {int(t): float(-masses[t]) for t in np.flatnonzero(masses)}
                residual[kind] += 1.
                self.main[i].append((int(s[2]), kind, residual, 1-float(masses@masses)))
        return moves

    def play(self, actor, config, jobs, simulator):
        self.base = arena._sample
        with actor.register_forward_pre_hook(self.capture), actor.policy[-1].register_forward_pre_hook(self.activation), \
                patch.object(arena, '_sample', self.sample), torch.inference_mode():
            results, _ = arena.play(config, jobs, {'net': actor}, True, simulator=simulator)
        require(self.fields is self.features is None, 'Unmatched forward')
        return results


def sequence(series):
    """Cross-turn autocovariance, excluding within-turn products.

    The sum against strictly earlier turns is a martingale transform
    under the clean or independent mixture. Do not divide by the realized
    length of each game or condition inclusion on reaching 40 actions.
    """
    history, current = {}, {}
    turn = -1
    alignment = variance = 0.
    kinds = set()
    for serial, choice, residual, risk in series:
        require(serial >= turn and abs(sum(residual.values())) < 1e-6, 'Invalid main history')
        if turn != serial:
            for k, v in current.items():
                history[k] = history.get(k, 0.)+v
            current, turn = {}, serial
        alignment += sum(history.get(k, 0.)*v for k, v in residual.items())
        variance += risk
        kinds.add(choice)
        for k, v in residual.items():
            current[k] = current.get(k, 0.)+v
    return dict(main=len(series), kinds=len(kinds), align=alignment, variance=variance)


def run(job, out, smoke=0):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and torch.get_num_threads() == 1 and not os.environ.get('TRACE7_WIRE_LISTS'), 'Expected one CPU thread')
    spec, indexes = schedule(job)
    if smoke:
        require(0 < smoke <= 8, 'Small wiring check only')
        spec.update(games=smoke, parallel=smoke, pairs=spec['pairs'][:smoke])
        indexes = indexes[:smoke]
    n = len(indexes)
    policy = menu_scratch.FIELD/(source.WEIGHTS[job]+'.pt')
    require(menu_scratch.fingerprint(ORIGINAL) == source.WINDOWS
            and menu_scratch.fingerprint(policy) == source.WEIGHTS[job], 'Wrong E1112 parent or actor')
    state = torch.load(policy, map_location='cpu', weights_only=True)
    require(state['metadata']['teacher_free'] and state['config'] == dict(width=192, depth=3, mechanics=True),
            'Wrong teacher-free architecture')
    actor, _ = model.load(policy, state['schema'], 'cpu')
    actor.eval()
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(source.SCHEDULE[job][0])
    config = dict(seed=spec['seed'], parallel=n, maxSteps=native.POLICY_LIMIT,
                  version=2, supervise=False, temperature=1.)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(n)]
    arms = {}
    raw = json.dumps(spec, separators=(',', ':')).encode()
    evidence = dict(job=job, policy=source.WEIGHTS[job], actor=source.WINDOWS, indices=indexes,
                    deals=sha256(raw).hexdigest(), axes=sha256(directions().numpy().tobytes()).hexdigest(),
                    strength=ETA, window=WINDOW, torch=torch.__version__, arms=arms)
    if not smoke:
        out.mkdir(exist_ok=True)
        target = out/(job+'.json')
        require(not os.path.lexists(target), 'Existing study')
    with TemporaryDirectory() as folder:
        path = Path(folder)/'work.json'
        path.write_bytes(raw)
        for arm in (ARMS if job == 'sweep-a' else ARMS[::-1]):
            sim = native.Manual(path, ORIGINAL.resolve(), shadow=True)
            monitor = Measure(job, arm, n)
            begin = monotonic()
            results = monitor.play(actor, config, jobs, sim)
            end = monotonic()
            checked = native_audit.audit_games(path, 'bun', 1, results, sim.trace, sim.digests)
            require(len(checked) == n and path.read_bytes() == raw, 'Partial audit')
            data = [dict(**sequence(monitor.main[i]), first=monitor.log[i], voluntary=monitor.calls[i],
                         kl=monitor.kl[i], tv=monitor.variation[i], titles=len(monitor.plays[i]), **row)
                    for i, row in enumerate(checked)]
            arms[arm] = dict(rows=data, play_s=end-begin, audit_s=monotonic()-end)
            print(job, arm, n, sum(x['main'] for x in data), sum(x['steps'] for x in data),
                  round(end-begin, 1), round(arms[arm]['audit_s'], 1), flush=True)
    require(all(a['first'] == b['first'] for a, b in
                zip(arms['redraw']['rows'], arms['persistent']['rows'], strict=True)), 'Unmatched first choice')
    if not smoke:
        encoded = (json.dumps(evidence, allow_nan=False, sort_keys=True)+'\n').encode()
        with target.open('xb') as f:
            f.write(encoded)
        print(job, sha256(encoded).hexdigest())
    return evidence


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('job', choices=source.SCHEDULE)
    cli.add_argument('out', type=Path)
    cli.add_argument('--smoke', type=int, default=0)
    run(**vars(cli.parse_args()))
