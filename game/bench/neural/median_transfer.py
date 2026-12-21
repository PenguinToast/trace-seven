"""E1122. Use a three-forecast median only inside Runner policy bootstraps.

Run median_transfer.py E983_ATTEMPT with CUDA hidden and two CPU threads.
Exclude registrations observed by the previous E1015 and E1063 transfer
screens. This is a directional test on reconstructed self-play, not a win rate.
"""
import argparse
from copy import copy
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import trajectory_transfer as trajectory
from dual_report import require

exposure = trajectory.exposure
seat = trajectory.seat
ARMS = ('ordinary', 'median', 'scale')
ROLES = ('corp', 'runner')


def registration(deck):
    return deck['side'], deck['identity'], tuple(sorted(deck['cards'].items()))


def sample(doc):
    pairs = [[registration(doc['decks'][k]) for k in pair]
             for pair in doc['registrations'][16][:430]]
    used = {d for pair in pairs[:128]+pairs[::3] for d in pair}
    return [i for i, pair in enumerate(pairs) if not used.intersection(pair)]


def correction(v):
    """Difference in the .8 return when isolated interior extrema are suppressed.

    A_i changes by .2*delta[i+1] + .8*correction[i+1]. The baseline at i
    and the terminal result are unchanged. No terminal padding or synthetic
    forecast is used to compute delta.
    """
    v = np.asarray(v, dtype=np.float64)
    require(v.ndim == 1 and np.isfinite(v).all(), 'Invalid forecast')
    delta = np.zeros_like(v)
    if len(v) >= 3:
        delta[1:-1] = np.clip(v[1:-1], np.minimum(v[:-2], v[2:]),
                              np.maximum(v[:-2], v[2:]))-v[1:-1]
    effect = np.zeros_like(v)
    for i in range(len(v)-2, -1, -1):
        effect[i] = .2*delta[i+1]+.8*effect[i+1]
    return effect


def arms(batches):
    """Keep the original sequence identities for Corp and holdout evaluation."""
    trial, matched = {}, {}
    old, new = [], []
    seen = set()
    for batch in batches:
        for seq, start in batch:
            key = id(seq)
            require((key, start) not in seen, 'Repeated fit block')
            seen.add((key, start))
            if seq.rows[0][4] != 1:
                continue
            if key not in trial:
                require(all(row[4] == 1 for row in seq.rows) and len(seq.rows) == len(seq.behavior),
                        'Bad Runner sequence')
                active = np.array([r[1] > 1 for r in seq.rows])
                v = [b[1] for b, ok in zip(seq.behavior, active, strict=True) if ok]
                changed = copy(seq)
                changed.advantages = seq.advantages.copy()
                changed.advantages[active] += correction(v)
                trial[key] = changed
                matched[key] = copy(seq)
            indices = [i for i, row in enumerate(seq.rows[start:start+16], start) if row[1] > 1]
            old.extend(seq.advantages[indices])
            new.extend(trial[key].advantages[indices])
    old, new = np.array(old, np.float64), np.array(new, np.float64)
    require(len(old) and np.linalg.norm(old) > 0, 'No Runner credit')
    ratio = float(np.linalg.norm(new)/np.linalg.norm(old))
    require(.5 < ratio < 2., 'Extreme scale control')
    for seq in matched.values():
        active = np.array([r[1] > 1 for r in seq.rows])
        seq.advantages = seq.advantages.copy()
        seq.advantages[active] *= ratio

    def replace(lookup):
        return [[(lookup.get(id(s), s), i) for s, i in b] for b in batches]

    return (dict(ordinary=batches, median=replace(trial), scale=replace(matched)),
            dict(rows=len(old), scale=ratio, flips=int((old*new < 0).sum()),
                 rms=float(np.mean((old-new)**2)**.5)))


def held_scores(net, learning, held, deltas):
    keys = [key for b in held for key in exposure.targets(b)[3]]
    origin = exposure.evaluate(net, learning, held, torch.zeros_like(deltas['ordinary']))
    ordinary = exposure.evaluate(net, learning, held, deltas['ordinary'], origin)
    target = float(ordinary[:, 2].mean())
    require(len(ordinary) == len(keys) and target > 0, 'Missing reference rows')
    matched = {'ordinary': ordinary[:, :2]}
    report = {}
    for arm in ARMS[1:]:
        def evaluate(scale):
            return exposure.evaluate(net, learning, held, deltas[arm]*scale, origin)
        raw, adjusted, scale = trajectory.step.match(evaluate, target)
        matched[arm] = adjusted[:, :2]
        report[arm] = dict(scale=scale, raw_kl=float(raw[:, 2].mean()/target),
                           kl=float(adjusted[:, 2].mean()/target),
                           raw=(1e6*(raw-ordinary).mean(0)[:2]).tolist(),
                           matched=(1e6*(adjusted-ordinary).mean(0)[:2]).tolist())
    changes = np.concatenate([matched['median']-matched[k] for k in ('ordinary', 'scale')], axis=1)
    require(np.isfinite(changes).all(), 'Invalid gain')
    return keys, 1e6*changes, report


def groups(doc, sample_ids):
    """Cluster all occurrences of either list, keeping A and B together."""
    labels = list(range(len(sample_ids)))
    first = {}
    for i, index in enumerate(sample_ids):
        for deck in doc['registrations'][16][index]:
            key = registration(doc['decks'][deck])
            other = first.setdefault(key, i)
            if labels[other] != labels[i]:
                labels = [labels[other] if x == labels[i] else x for x in labels]
    return labels


def pooled(entries):
    """Fixed-direction paired sensitivity, resampling common list groups only."""
    data = np.asarray(list(entries.values()))
    require(len(data) > 1 and data.shape[1] == 5 and np.all(data[:, 0] > 0), 'Missing lists')
    n = len(data)
    rng = np.random.default_rng(1122)
    draws = rng.multinomial(n, np.full(n, 1/n), size=4000) @ data
    total = data.sum(0)
    return dict(rows=int(total[0]), groups=n, score=(total[1:]/total[0]).tolist(),
                interval=np.percentile(draws[:, 1:]/draws[:, :1], [2.5, 97.5], axis=0).tolist())


def experiment(attempt):
    with tarfile.open(exposure.plan.TARGET/'inputs.tar.gz') as archive:
        raw = archive.extractfile(exposure.plan.TABLE).read()
    require(sha256(raw).hexdigest() == exposure.plan.registration.TABLE, 'Changed E983 schedules')
    doc = json.loads(raw)
    indices = sample(doc)
    require(len(indices) == 161, 'Unexpected sample')
    labels = groups(doc, indices)
    results = {role: {} for role in ROLES}
    completed = set()

    def probe(job, net, state, archived, seqs, learning, penalty, seed, steps, passes, *, doc, halves):
        require(len(seqs) == 2*len(indices) and min(map(len, halves)) >= 79
                and not {labels[i] for i in halves[0]}.intersection(labels[i] for i in halves[1])
                and len(state['state']) == 100 and torch.get_num_threads() == 2,
                'Wrong optimizer, split or CPU cap')
        rng = np.random.default_rng(seed+1122)
        for fold, fit in enumerate(halves):
            train = [seqs[2*i+s] for i in fit for s in range(2)]
            batches = list(learning.batches(train, 16, 1024, rng, bucket=True))[:12]
            require(len(batches) == 12 and all(len(b) == 64 for b in batches), 'Short fit')
            choices, info = arms(batches)
            deltas, details = {}, {}
            for arm in ARMS:
                d, stats = trajectory.trajectory(net, state, learning, choices[arm], 1.)
                deltas[arm] = d
                details[arm] = dict(stats, cosine=seat.base.cosine(deltas['ordinary'], d))
            print(json.dumps(dict(job=job, fold=fold, fit=len(fit), info=info, steps=details),
                             allow_nan=False), flush=True)
            scores = {}
            for actor, role in enumerate(ROLES):
                pool = [seqs[2*i+actor] for i in halves[1-fold]]
                mapping = {id(seqs[2*i+actor]): labels[i] for i in halves[1-fold]}
                require(all(seq.rows[0][4] == actor for seq in pool), 'Seat mismatch')
                held = list(learning.batches(pool, 16, 1024, rng, bucket=True))[:10]
                require(held and all(0 < len(b) <= 64 for b in held), 'Missing holdout')
                keys, values, report = held_scores(net, learning, held, deltas)
                for key, value in zip(keys, values, strict=True):
                    results[role].setdefault(mapping[key], np.zeros(5))[:] += [1., *value]
                scores[role] = values.mean(0)
                print(json.dumps(dict(job=job, fold=fold, role=role, rows=len(keys),
                                      games=len(set(keys)), batches=len(held), arms=report, contrasts=scores[role].tolist()),
                                 allow_nan=False), flush=True)
            print(json.dumps(dict(job=job, fold=fold,
                                  net=(scores['runner']+np.minimum(scores['corp'], 0.)).tolist()),
                             allow_nan=False), flush=True)
            completed.add((job, fold))

    torch.set_num_threads(2)
    with (patch.object(torch, 'set_num_threads', wraps=lambda count: None),
          patch.object(exposure, 'probe', probe), patch.object(exposure, 'SAMPLE', indices)):
        exposure.run(attempt.absolute())
    require(completed == {(job, fold) for job in ('tempo-a', 'tempo-b') for fold in (0, 1)},
            'Incomplete study')
    print(json.dumps({role: pooled(table) for role, table in results.items()}, allow_nan=False))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    torch.set_num_interop_threads(1)
    experiment(cli.parse_args().attempt)
