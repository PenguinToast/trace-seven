"""E1240. Test E1236's ordinary self-play forecasts on E1238's real alternatives.

Run opening_transfer.py .neural after recreating the pinned E1232 features
and E1238 paired games. The policies, proposals and data split are fixed.
"""
import argparse
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import opening_pairs_score as pairs
import opening_value as ordinary
from checkpoint_window import require
from plan_features import partition

REFERENCE = '85b9d562bee81433391dd9ba84562b358ace7e5cc427568748856f516399e5d1'


def queries(folder, pins, *, include_fit=False):
    """Only the menus available *before* executing either proposed move."""
    entries, moves, features, logits = [], [], [], []
    for slot, pin in enumerate(pins):
        f = folder/f'opening-pairs-e1238-{slot}-{pairs.N}'
        proof = json.loads(pairs.checked(f/'proof.json', pin))

        def load(name):
            return pairs.checked(f/name, proof['files'][name])

        z = np.load(BytesIO(load('features.npy')), allow_pickle=False)
        offset = 0
        for i, root in enumerate(json.loads(load('roots.json'))):
            if root is None:
                continue
            n = len(root['scores'])
            if include_fit or i % 3 == 0:
                entries.append((slot, i))
                moves.append(root['actions'])
                logits.append(root['scores'])
                features.append(z[offset:offset+n])
            offset += n
        require(offset == len(z), 'Misaligned readouts')
    sizes = np.array(list(map(len, logits)))
    active = torch.arange(int(sizes.max())) < torch.from_numpy(sizes[:, None])
    _, mass = partition(np.concatenate(logits), sizes, np.zeros(len(moves)))
    x = torch.zeros(*active.shape, 192)
    x[active] = torch.from_numpy(np.concatenate(features)).float()
    p = torch.zeros(active.shape)
    p[active] = torch.from_numpy(mass)
    return entries, torch.tensor(moves), x, p


def predict(folder, pins):
    data, _, targets, logged, _ = ordinary.dataset(folder)
    train = torch.from_numpy(np.flatnonzero(data['match'] % 3 != 0))
    n = data['n']
    require(len(train) == 68420 and ((logged >= 0) & (logged < n)).all(), 'Changed E1236 training set')
    active = torch.arange(int(n.max())) < torch.from_numpy(n[:, None])
    z = torch.zeros(*active.shape, 192)
    z[active] = torch.from_numpy(data['z']).float()
    p = torch.zeros(active.shape)
    p[active] = torch.from_numpy(data['p'])
    entries, moves, features, probabilities = queries(folder, pins)
    preds = {}
    for k, y in targets.items():
        head = ordinary.fit(z, p, torch.from_numpy(logged).long(), torch.from_numpy(y).float(), train)
        with torch.no_grad():
            score = head(features, probabilities).gather(1, moves)
            require(torch.isfinite(score).all(), 'Nonfinite score')
            preds[k] = (score[:, 0]-score[:, 1]).numpy()
    return entries, preds


def evaluate(rows, entries, preds):
    check = [r for r in rows if r[0] % 3 == 0]
    require([(r[1], r[0]) for r in check if r[3]] == entries, 'Changed query order')
    wins = np.array([r[2] for r in check])
    active = np.array([r[3] for r in check])
    idx, groups = np.unique([r[0] for r in check], return_inverse=True)
    require(len(idx) == 144 and (np.bincount(groups) == 4).all(), 'Incomplete groups')
    draws = np.random.default_rng(1238).multinomial(len(idx), np.full(len(idx), 1/len(idx)), size=10000)

    def stats(delta):
        values = np.bincount(groups, weights=delta)
        sims = 100*(draws@values)/len(delta)
        return dict(net=int(delta.sum()), pp=float(100*delta.mean()),
                    paired95_pp=np.quantile(sims, [.025, .975]).tolist())

    heads, change, switches = {}, {}, {}
    for name, scores in preds.items():
        q = np.zeros(len(active))
        require(scores.shape == (int(active.sum()),), 'Missing predictions')
        q[active] = scores
        select, delta = pairs.decision_effect(wins, q, active)
        change[name], switches[name] = delta, select
        heads[name] = dict(changed=int(select.sum()), gains=int((delta > 0).sum()),
                           losses=int((delta < 0).sum()), wins=int(wins[:, 0].sum()+delta.sum()),
                           **stats(delta))
    return dict(held=len(active), eligible=len(entries), favorite=int(wins[:, 0].sum()), heads=heads,
                disagree=int(np.count_nonzero(switches['two'] != switches['gae'])),
                two_minus_gae=stats(change['two']-change['gae']),
                two_minus_one=stats(change['two']-change['one']))


def report(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    ref = json.loads(pairs.checked(folder/'opening-pairs-e1238.json', REFERENCE))
    entries, preds = predict(folder, ref['pins'])
    rows = [row for slot, pin in enumerate(ref['pins']) for row in pairs.sample(folder, slot, pin)]
    result = evaluate(rows, entries, preds)
    require(all(result[k] == ref[k] for k in ('held', 'eligible', 'favorite')), 'Changed evaluation')
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
