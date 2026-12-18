"""Measure shared gradients on fresh full-v2 self-play without updating the policy.

All games are ordinary self-play, both seats on the same checkpoint. The
diagnostic uses FP32 on CPU and the behavior probabilities actually sampled.
Repeated estimates in one game or one minibatch are not independent deals.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys
from types import SimpleNamespace

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from learning import Sequence, credit
from model import load, schema
from panel import digest
from seat_grad import gradients
from train import reference_hash


def cosine(x, y):
    scale = float(x.norm()) * float(y.norm())
    return float(x @ y) / scale if scale else None


def describe(components):
    """Relative strength and direction before clipping and Adam preconditioning."""
    main, other, value, mechanics, belief = components
    actor = main + other
    policy_aux = actor + mechanics + belief
    joint = policy_aux + value

    norm = float(actor.norm())
    return dict(actor=norm, value=float(value.norm()), mechanics=float(mechanics.norm()),
                belief=float(belief.norm()), combined=float(joint.norm()),
                ratio=float(value.norm())/norm if norm else None,
                actor_value=cosine(actor, value), actor_mechanics=cosine(actor, mechanics),
                actor_belief=cosine(actor, belief), actor_total=cosine(actor, joint),
                actor_quarter_critic=cosine(actor, policy_aux + .25*value))


def partition(results, traces, n):
    """Recover both private histories in deal order and verify every terminal."""
    if len(results) != n or len(traces) != 2*n:
        raise ValueError('Expected two complete histories for every deal')
    games = {i: [None, None] for i in range(n)}
    for tr in traces:
        side = int(tr[0][0][4])
        if tr.job not in games or side not in (0, 1) or games[tr.job][side] is not None:
            raise ValueError('Duplicate or misrouted trajectory')
        seq = Sequence([t[0] for t in tr], int(tr[-1][0][3]), [t[1:] for t in tr])
        winner = results[tr.job].get('winner')
        if (winner not in ('corp', 'runner') or
                seq.result != (1 if winner == ('corp', 'runner')[side] else -1)):
            raise ValueError('Mismatched winner')
        credit(seq, .8, .95)
        games[tr.job][side] = seq
    for i, pair in games.items():
        if sum(len(s.rows) for s in pair) != results[i]['steps']:
            raise ValueError('Missing observations')
    return games


def disjoint(g):
    # Each target half uses both seats but no games from the source half.
    actors = g[:, :, :2].sum(2)
    shared = g.sum(0)
    return {seat: [{name: cosine(a[half], shared[1-half, j])
                    for j, name in enumerate(('value', 'mechanics', 'belief'), 2)}
                   for half in (0, 1)]
            for seat, a in zip(('corp', 'runner'), actors, strict=True)}


def measure(path, count, deals, runtime, micro_blocks):
    spec = schema(2, runtime)
    net, state = load(path, spec, 'cpu')
    meta = state['metadata']
    block = json.loads(path.with_suffix('.json').read_bytes())
    lane = block['lane']
    if (lane not in ('scratch', 'imitation') or meta['teacher_free'] is not (lane == 'scratch')
            or meta['games'] != block['end'] or digest(path) != block['sha256'] or block['incomplete']
            or meta.get('belief_mode') != 'shared' or net.effects is None):
        raise ValueError('Expected an intact shared-belief full-model block')
    del state
    settings = SimpleNamespace(length=16, batch=1024, bucket=True, entropy=.003,
                               kl_penalty=.2, mechanics_weight=.2, seed=17)
    config = dict(pool='varied', seed=deals, parallel=count, version=2, workers=1, runtime=runtime,
                  supervise=True, binary=True, registrationPrefix=True, headless=True,
                  selective=True, deterministic=True, maxSteps=6000)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(count)]
    results, traces = play(config, jobs, {'net': net}, sample=True, record=True)
    games = partition(results, traces, count)
    transcript = hashlib.sha256()
    for pair in games.values():
        for seq in pair:
            for row in seq.rows:
                transcript.update(row)
    permutation = np.random.default_rng(settings.seed).permutation(count)
    halves = {int(i): j % 2 for j, i in enumerate(permutation)}
    by_batch = []
    g, counts, n = gradients(net, games, halves, settings, micro_blocks,
                             beliefs=True, observe=lambda batch: by_batch.append(describe(batch)))
    return dict(lane=lane, at=meta['games'], weights=block['sha256'], games=count,
                config=config, ppo=vars(settings), torch=str(torch.__version__), reference=reference_hash(),
                trajectory_sha256=transcript.hexdigest(), minibatches=n, per_batch=by_batch,
                corp=describe(g[0].sum(0)), runner=describe(g[1].sum(0)), joint=describe(g.sum((0, 1))),
                halves=[describe(part) for part in g.sum(0)], disjoint=disjoint(g), counts=counts.tolist())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkpoint', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--runtime', default='node')
    parser.add_argument('--games', type=positive, default=48)
    parser.add_argument('--deals', default='full-grad-a')
    parser.add_argument('--micro-blocks', type=positive, default=4)
    args = parser.parse_args()
    if (args.games < 2 or args.games % 2 or args.out.exists() or not args.deals.strip()
            or args.deals.strip().lower().startswith('confirm')):
        parser.error('Expected a fresh training output, even game count and training seed')
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.manual_seed(17)
    torch.use_deterministic_algorithms(True)
    report = measure(args.checkpoint, args.games, args.deals, args.runtime, args.micro_blocks)
    with args.out.open('x') as f:
        json.dump(report, f, allow_nan=False)
    print(report['lane'], report['at'], json.dumps(report['joint']))
