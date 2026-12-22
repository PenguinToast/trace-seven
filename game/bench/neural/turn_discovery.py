"""E1503. Does coherent exploration across Runner clicks uncover new options?

Run turn_discovery.py clean and turn_discovery.py hold in the E1490 CPU
environment. These are frozen-policy probes, never inputs to PPO.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter
from types import SimpleNamespace

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import catalog_retry as trial
from catalog_retry import game, _bind, _claim, regular, require, wide
from plan_features import main_menu
from repeat_visits import Visits

PIN = '72dc69bf53b8429087995afd31c3de1816c6174c1e0d319e0caefc32ebb7f1e5'
ROOT = Path('.neural/turn-discovery-e1503')
DRAWS = 3
ETA = .9
ARMS = ('clean', 'hold')


def bank():
    # Each column is one action kind. A uniform latent code gives each
    # column mean zero and distinct columns zero pairwise correlation.
    a = np.array([[1.]])
    while len(a) < 128:
        a = np.block([[a, a], [a, -a]])
    return np.concatenate([a, -a])*.5


CODES = bank()


def tilt(p, kinds, prior):
    """Marginalize the code at this decision given our previous moves.

    For every code its complement gives the opposite change on a fixed
    menu. Redrawing every click integrates to the ordinary policy. Holding
    the code allows earlier choices to affect later draws without changing
    first-click probabilities or the odds within an action kind.
    """
    require(p.ndim == 1 and len(p) > 1 and kinds.shape == p.shape and
            np.all((0 < kinds) & (kinds < CODES.shape[1])) and
            np.all(np.isfinite(p) & (p > 0)) and abs(p.sum()-1) < 1e-9, 'Invalid menu')
    z = CODES[:, kinds]
    factors = 1 + ETA*(z-(z @ p)[:, None])
    q = p if prior is None else p*(prior @ factors)
    require(abs(q.sum()-1) < 1e-9 and np.all((q > 0) == (p > 0)), 'Invalid mixture')
    return q, factors


class Turn:
    def __init__(self, turn):
        self.turn = turn
        self.posterior = None
        self.count = 0
        self.residual = np.zeros(CODES.shape[1])
        self.alignment = self.tv = self.kl = 0.
        self.chosen = set()

    def add(self, p, q, kinds, factors, action):
        mass = np.bincount(kinds, weights=p, minlength=len(self.residual))
        delta = -mass
        delta[kinds[action]] += 1
        self.alignment += float(self.residual @ delta)
        self.residual += delta
        support = q > 0
        self.kl += float(q[support] @ np.log(q[support]/p[support]))
        self.tv += float(abs(p-q).sum()*.5)
        self.count += 1
        self.chosen.add(int(kinds[action]))
        weight = factors[:, action].copy()
        if self.posterior is not None:
            weight *= self.posterior
        self.posterior = weight/weight.sum()

    def record(self):
        return dict(turn=self.turn, menus=self.count, kinds=sorted(self.chosen),
                    alignment=self.alignment, tv=self.tv, kl=self.kl)


class Probe:
    def __init__(self, arm, n):
        require(arm in ARMS, 'Unknown arm')
        self.hold = arm == 'hold'
        self.logs = [[] for _ in range(n)]

    def sample(self, frames, scores, keys, rng):
        adjusted = scores.copy()
        pending = []
        for j, seat in enumerate(keys):
            i, who = seat
            r = frames[seat]
            if who != 'runner' or r[1] <= 1 or not main_menu(r[4:52]):
                continue
            b, n, turn = int(r[0]), int(r[1]), int(r[6])
            kinds = r[52+32*b:-b].reshape(n, 36)[:, 1]
            turns = self.logs[i]
            if not turns or turns[-1].turn != turn:
                require(not turns or turns[-1].turn < turn, 'Backward turn clock')
                turns.append(Turn(turn))
            state = turns[-1]
            p = np.exp(scores[j, :n].astype(np.float64))
            p /= p.sum()
            prior = state.posterior if self.hold else None
            q, factors = tilt(p, kinds, prior)
            if prior is not None and not np.array_equal(q, p):
                adjusted[j, :n] += np.log(q/p).astype(scores.dtype)
            pending.append((j, state, p, q, kinds, factors))
        actions = game.batch._sample(adjusted, keys, rng)
        for j, state, p, q, kinds, factors in pending:
            state.add(p, q, kinds, factors, actions[j])
        return actions

    def dispatch(self, seats, rows, *args):
        frames = dict(zip(seats, rows, strict=True))

        def sample(scores, keys, generators):
            return self.sample(frames, scores, keys, generators)

        return _bind(game.batch.dispatch, _sample=sample)(seats, rows, *args)

    def play(self, bun, root, pairs, net, label):
        collect = torch.inference_mode()(_bind(game.batch.collect.__wrapped__, dispatch=self.dispatch))
        simulate = _bind(game.play, batch=SimpleNamespace(collect=collect), check_rules=wide.field.current)
        visits = Visits()
        ends, choices, histories = simulate(bun, root, pairs, [(net, net)]*len(pairs),
                                            label=label, visits=visits)
        # Do not use the collector's unadjusted training scores.
        del histories
        return dict(pairs=pairs, ends=ends, choices=choices,
                    logs=[[t.record() for t in turns] for turns in self.logs], visits=visits.summary())


def restore(bun, root):
    trial.evidence()
    arm = SimpleNamespace(**(vars(wide) | dict(folder=trial.folder, recover=trial.recover,
                                               software=trial.software)))
    net, meta = trial.score.study.restore(bun, root, arm, PIN)
    require(meta['games'] == 816, 'Wrong parent budget')
    return net


def schedule(bun, root, draw):
    require(draw in range(DRAWS), 'Unknown draw')
    # Reuse an authenticated training registration schedule with new chance
    # streams. Neither reserved development nor confirmation games enter.
    path = trial.folder(0)
    source = json.loads(regular(path/'games.json').read_bytes())
    seal = json.loads(regular(path/'verified.json').read_bytes())
    require(game.hash_json(source) == seal['receipt']['tape'] and len(source['pairs']) == 102,
            'Different training list pairs')
    label = f'turn-discovery-e1503-{draw}'
    pairs = [dict(pair, seed=f'{label}/{i}') for i, pair in enumerate(source['pairs'])]
    require(game.resolve(bun, root, pairs) == pairs, 'Registration mismatch')
    return label, pairs


def session(bun, arm, label, pairs):
    code = sha256(regular(HERE/'turn_discovery.py').read_bytes().replace(b'\r\n', b'\n')).hexdigest()
    return dict(software=trial.software(bun), policy=PIN, schedule=game.hash_json(pairs), sampler=code,
                revision=wide.field.NEW, eta=ETA, arm=arm, label=label)


def read(path, identity):
    doc = json.loads(regular(path).read_bytes())
    tape = doc['tape']
    require(doc['identity'] == identity and doc['digest'] == game.hash_json([identity, tape]) and
            len(tape['logs']) == len(tape['choices']) == len(tape['ends']) == len(tape['pairs']) == 102
            and game.hash_json(tape['pairs']) == identity['schedule'], 'Changed collection')
    return doc


def run(arm, check):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and ROOT.resolve() == ROOT.absolute(), 'Expected local CPU session')
    bun = shutil.which('bun')
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1503)
    torch.set_num_threads(2)
    field = wide.field
    target = ROOT/arm
    target.mkdir(parents=True, exist_ok=True)
    require(target.resolve() == target.absolute(), 'Linked output')
    with _claim(target), TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()/field.NEW
        require(field.stage(root, field.NEW) == field.EXPECTED[field.NEW], 'Different rules')
        net = restore(bun, root)
        for draw in range(DRAWS):
            label, pairs = schedule(bun, root, draw)
            key = session(bun, arm, label, pairs)
            path = target/f'{draw}.json'
            if check:
                if draw == 0:
                    Probe(arm, 2).play(bun, root, pairs[:2], net, label)
                continue
            if not path.exists():
                start = perf_counter()
                tape = Probe(arm, len(pairs)).play(bun, root, pairs, net, label)
                require(session(bun, arm, label, pairs) == key, 'Runtime changed')
                game.store(path, dict(identity=key, tape=tape, digest=game.hash_json([key, tape]),
                                      seconds=perf_counter()-start))
            proof = read(path, key)
            print('Verified', arm, draw, proof['digest'], round(proof['seconds'], 2), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('arm', choices=ARMS)
    cli.add_argument('--check', action='store_true')
    run(**vars(cli.parse_args()))
