"""E624. Do 120 updates change siblings' move probabilities in the same direction?

Use the other Scratch family's initial training games as a fixed distribution
of positions. Do not infer the result of playing a different trajectory.
"""
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import load
from native_forward import Forward
import opening_tapes
import paired_capacity
from span_cross import MIDPOINTS, digest, require


def score(logits, estimates, counts, winners, temperature):
    """One vector of diagnostics per real menu. A direction is a probability change."""
    z = np.asarray(logits, dtype=np.float64)/temperature
    value = np.asarray(estimates, dtype=np.float64)
    require(z.shape[:2] == value.shape == (3, len(counts)) and np.isfinite(value).all()
            and np.all(np.abs(value) <= 1) and np.all((counts > 0) & (counts <= z.shape[2])),
            'Invalid actor readback')
    legal = np.arange(z.shape[2]) < counts[:, None]
    require(np.isfinite(z[:, legal]).all() and np.isneginf(z[:, ~legal]).all(), 'Invalid probability mask')
    logs = z - np.logaddexp.reduce(z, 2, keepdims=True)
    p = np.exp(logs)
    p0, p1, p2 = p
    d1, d2 = p1-p0, p2-p0
    mix = (p1+p2)*.5
    clean = np.where(legal, logs, 0.)
    kl = (p0 * (clean[0]-clean[1:])).sum(2).mean(0)
    brier = np.square(.5*(value+1.)-winners)
    single = np.stack([.5*np.abs(d1).sum(1), .5*np.abs(d2).sum(1)]).mean(0)
    both = .5*np.abs(mix-p0).sum(1)
    pair = .5*np.abs(p1-p2).sum(1)
    return np.column_stack((single, both, pair, kl, (d1*d2).sum(1), (d1*d1).sum(1),
                            (d2*d2).sum(1), brier[0], brier[1:].mean(0),
                            p1.argmax(1) != p2.argmax(1)))


def summarize(rows):
    n, single, both, pair, kl, product, left, right, old, mid, disagree = rows.sum(0)
    require(n > 0 and left*right > 0 and np.isfinite(rows).all(), 'Empty or invalid drift')
    rng = np.random.default_rng(624)
    samples = rows[rng.integers(len(rows), size=(4000, len(rows)))].sum(1)
    # Bootstrap complete games so all recurrent choices of a seat stay together.
    def ci(x):
        return np.quantile(x, [.025, .975]).tolist()
    return dict(games=len(rows), choices=int(n), individual_tv=single/n, mixture_tv=both/n, sibling_tv=pair/n,
                kl_game=kl/len(rows), favorite_disagreement=disagree/n, cosine=product/np.sqrt(left*right),
                cosine95=ci(samples[:, 5]/np.sqrt(samples[:, 6]*samples[:, 7])),
                parent_brier=old/n, midpoint_brier=mid/n, brier_delta=(mid-old)/n,
                brier_delta95=ci((samples[:, 9]-samples[:, 8])/samples[:, 0]))


@torch.inference_mode()
def measure(root, arm):
    rival = 'b' if arm == 'a' else 'a'
    path, ordinary = opening_tapes.load(rival, 1)
    keep = sorted(ordinary, key=lambda i: digest(f'e624/{i}'.encode()))[:144]
    require(len(set(keep)) == 144, 'Wrong opening sample')
    selected = set(keep)
    ref = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    parent = paired_capacity.policy(arm)
    players = [Forward(parent, None, 432, optimized=True)]
    for slot in range(2):
        label = arm+str(slot)
        raw = (root/(label+'.pt')).read_bytes()
        require(digest(raw) == MIDPOINTS[label], 'Changed midpoint')
        net, record = load(BytesIO(raw), parent.spec, 'cpu')
        require(record['metadata']['teacher_free'] is True and net.config == parent.config, 'Unexpected ancestry')
        players.append(Forward(net.eval().requires_grad_(False), None, 432, optimized=True))
    seen = np.zeros(432, dtype=np.int32)
    totals = np.zeros((2, 2, 432, 11))
    def observe(frame):
        batch = [x for x in frame if x['i'] in selected]
        if not batch:
            return
        ids = np.array([x['i'] for x in batch])
        head = np.array([np.frombuffer(x['row'], '<i2', count=5) for x in batch])
        require(len(np.unique(ids)) == len(batch) and (head[:, 2:4] == [-1, 0]).all()
                and head[:, 4].tolist() == [int(x['side']=='runner') for x in batch], 'Bad input row')
        seen[ids] += 1
        outputs = [actor.step(batch, bf16=False) for actor in players]
        logits, forecasts = [[y[j].numpy() for y in outputs] for j in (0, 1)]
        winner = np.array([int(ref[x['i']]['winner'] == x['side']) for x in batch])
        live = head[:, 1] > 1
        for j, temp in enumerate((1., .6)):
            stats = score(logits, forecasts, head[:, 1], winner, temp)
            totals[j, head[live, 4], ids[live], 0] += 1
            totals[j, head[live, 4], ids[live], 1:] += stats[live]

    proof = paired_capacity.run(rival, 1, observe)
    require(all(seen[i] == len(choices[i]) for i in keep), 'Incomplete seat memory')
    return dict(arm=arm, replay=rival, proof=proof, sample=keep, observations=int(seen.sum()),
                rows={key: {seat: summarize(totals[t, s, keep]) for s, seat in enumerate(('corp','runner'))}
                      for t, key in enumerate(('training','evaluation'))})


if __name__ == '__main__':
    root, arm = Path(sys.argv[1]), sys.argv[2]
    require(arm in ('a','b'), 'Unknown Scratch parent')
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    report = measure(root, arm)
    with (root/('drift-'+arm+'.json')).open('x') as stream:
        json.dump(report, stream, allow_nan=False)
    print(json.dumps(report['rows'], allow_nan=False))
