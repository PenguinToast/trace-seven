"""E1063. Estimate cross-registration policy transfer of an identity-balanced gradient.

Run with CPU PyTorch from the operator game directory, -IB exposure_transfer.py
E983_ATTEMPT --device 0 (or 1). Uses audited training histories only. No
checkpoint is written. Each step starts from the same policy and AdamW state.
"""
import argparse
from copy import deepcopy
from functools import partial
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import seat_transfer as seat
from dual_report import require
import tempo_plan as plan


SAMPLE = list(range(0, 430, 3))
ITERATION = 16
ARMS = ('ordinary', 'identity', 'shuffle')


def active_counts(blocks):
    return np.array([sum(row[1] > 1 for row in seq.rows[start:start+16]) for seq, start in blocks])


def factors(batches, mapping):
    """Keep the total Runner choice mass fixed across the sampled fit blocks."""
    x = np.array([[mapping.get(id(seq), 1.) for seq, _ in blocks] for blocks in batches])
    counts = np.stack([active_counts(b) for b in batches])
    runner = np.array([[seq.rows[0][4] == 1 for seq, _ in b] for b in batches])
    require(all(id(seq) in mapping for b in batches for seq, _ in b if seq.rows[0][4] == 1)
            and (x[~runner] == 1).all() and (x >= .5).all() and (x <= 2).all(),
            'Missing or incorrect exposure weights')
    n = counts[runner].sum()
    require(n > 0, 'No voluntary Runner rows')
    x[runner] *= n / (x[runner] @ counts[runner])
    require(abs(x[runner] @ counts[runner]-n) < 1e-7, 'Changed Runner choice mass')
    return x, dict(runner=int(n), corp=int(counts[~runner].sum()),
                   ess_fraction=float(n / (x[runner]**2 @ counts[runner])),
                   low=float(x[runner].min()), high=float(x[runner].max()))


def weight_actor(weights):
    """Weight the whole policy loss via its logits. Preserve shared value and mechanics."""
    w = torch.as_tensor(weights, dtype=torch.float32).repeat_interleave(16)
    def attach(module, inputs, out):
        seat_col = inputs[0][:, 0]
        require(w.shape == seat_col.shape and (w[seat_col == 0] == 1).all(), 'Changed Corp weight')
        out[0].register_hook(lambda grad: grad * w[:, None])
    return attach


def updates(net, opt, state, learning, batches, mapping):
    x, info = factors(batches, mapping)
    params = tuple(net.parameters())
    before = seat.base.vector(params)
    deltas = []
    norms = []
    try:
        for b, w in zip(batches, x, strict=True):
            opt.load_state_dict(deepcopy(state))
            seat.measure(net, opt, b, learning, None if np.all(w == 1) else weight_actor(w))
            norm = torch.nn.utils.clip_grad_norm_(params, 1., error_if_nonfinite=True)
            norms.append(float(norm))
            opt.step()
            deltas.append(seat.base.vector(params)-before)
            seat.copy_into(params, before)
    finally:
        seat.copy_into(params, before)
    return torch.stack(deltas).mean(0), dict(info, clipped=sum(n > 1 for n in norms),
                                             mean_gradient=float(np.mean(norms)))


def targets(blocks):
    rows, choices, returns, deals = [], [], [], []
    for j, (seq, start) in enumerate(blocks):
        for k, row in enumerate(seq.rows[start:start+16]):
            if row[1] > 1:
                rows.append(16*j+k)
                choices.append(row[2])
                i = start+k
                returns.append([seq.advantages[i], seq.result-seq.behavior[i][1]])
                deals.append(id(seq))
    return (torch.tensor(rows, dtype=torch.long), torch.tensor(choices, dtype=torch.long),
            torch.tensor(returns, dtype=torch.float64).view(-1, 2), deals)


def score(old, new, played, residual):
    """Unclipped importance gain per row and exact legal KL in double precision."""
    require(old.shape == new.shape and len(played) == len(new) and
            torch.equal(old.isfinite(), new.isfinite()), 'Different legal support')
    delta = (new-old).masked_fill(~old.isfinite(), 0.)
    chosen = delta.gather(1, played[:, None])
    require(old.gather(1, played[:, None]).isfinite().all(), 'Illegal selected index')
    return torch.cat((chosen.expm1()*residual, -(old.exp()*delta).sum(1, keepdim=True)), 1)


@torch.no_grad()
def evaluate(net, learning, held, delta, ref=None):
    params = tuple(net.parameters())
    before = seat.base.vector(params)
    seat.copy_into(params, before+delta)
    rows = []
    metrics = []
    try:
        for j, batch in enumerate(held):
            ids, chosen, residual, _ = targets(batch)
            def capture(module, inputs, outputs):
                rows.append(outputs[0][ids].double().log_softmax(1))
            with net.register_forward_hook(capture):
                seat.measure(net, None, batch, learning, held=True)
            require(len(rows) == j+1, 'Expected a single forward pass per batch')
            if ref is not None:
                metrics.append(score(ref[j], rows[j], chosen, residual))
    finally:
        seat.copy_into(params, before)
    if ref is None:
        return rows
    return torch.cat(metrics).numpy()


def outline(values, ids):
    require(values.shape == (len(ids), 3) and np.isfinite(values).all(), 'Missing evaluation rows')
    keys, indices = np.unique(ids, return_inverse=True)
    counts = np.bincount(indices)
    game = np.stack([np.bincount(indices, weights=v) / counts for v in values.T], axis=1)
    return dict(rows=len(ids), games=len(keys), choice_mean=values.mean(0).tolist(),
                game_mean=game.mean(0).tolist())


def probe(job, net, state, archived, seqs, learning, penalty, seed, steps, passes, *, doc, halves):
    from exposure_weights import weights
    opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=False, foreach=False)
    rng = np.random.default_rng(seed+1063)
    maps = [np.ones(432), weights(doc, ITERATION), weights(doc, ITERATION, shuffle=1062)]
    require(len(seqs) == 2*len(SAMPLE) and min(map(len, halves)) >= 63, 'Unbalanced folds')
    for fold, indices in enumerate(halves):
        fit = [seqs[2*i+s] for i in indices for s in range(2)]
        batches = list(learning.batches(fit, 16, 1024, rng, bucket=True))[:12]
        require(len(batches) == 12 and all(len(b) == 64 for b in batches), 'Short fit')
        changes = {}
        report = {}
        for label, x in zip(ARMS, maps, strict=True):
            lookup = {id(seqs[2*i+1]): x[deal] for i, deal in enumerate(SAMPLE)}
            delta, data = updates(net, opt, state, learning, batches, lookup)
            changes[label] = delta
            report[label] = data
        print(json.dumps(dict(job=job, fold=fold, fit_games=len(indices), fit=report)), flush=True)
        for actor, role in enumerate(('corp', 'runner')):
            pool = [seqs[2*i+actor] for i in halves[1-fold]]
            require(all(seq.rows[0][4] == actor for seq in pool), 'Seat mismatch')
            held = list(learning.batches(pool, 16, 1024, rng, bucket=True))[:10]
            ids = [g for b in held for g in targets(b)[3]]
            origin = evaluate(net, learning, held, torch.zeros_like(delta))
            trials = {}
            for label, d in changes.items():
                raw = evaluate(net, learning, held, d, origin)
                kl = raw[:, 2].mean()
                require(kl > 0, 'No policy movement')
                if label == 'ordinary':
                    baseline = kl
                ratio = float(np.sqrt(baseline/kl))
                require(.25 < ratio < 4, 'Unstable step ratio')
                matched = raw if label == 'ordinary' else evaluate(net, learning, held, ratio*d, origin)
                trials[label] = dict(scale=ratio, raw=outline(raw, ids), matched=outline(matched, ids),
                                     kl_ratio=float(matched[:, 2].mean()/baseline))
            print(json.dumps(dict(job=job, fold=fold, role=role, arms=trials), allow_nan=False), flush=True)


def run(attempt, device=None):
    with tarfile.open(plan.TARGET/'inputs.tar.gz') as archive:
        data = archive.extractfile(plan.TABLE).read()
    require(sha256(data).hexdigest() == plan.registration.TABLE, 'Changed E983 schedule')
    doc = json.loads(data)
    pairs = [[doc['decks'][i], doc['decks'][j]] for i, j in doc['registrations'][ITERATION]]
    halves = seat.partition([pairs[k] for k in SAMPLE])
    require(len(pairs) == 432 and sorted(halves[0]+halves[1]) == list(range(len(SAMPLE))), 'Bad split')
    fresh = seat.base.fresh

    def sampled(files, job, lane, learning, games):
        require(games == len(SAMPLE) and json.loads(files[lane+'/0016.json'])['pairs'] == pairs,
                'Incorrect historical registration mapping')
        full = fresh(files, job, lane, learning, 430)
        return [full[2*i+s] for i in SAMPLE for s in (0, 1)]

    with patch.object(seat.base, 'fresh', sampled):
        seat.base.run(attempt, 1, device, games=len(SAMPLE),
                      probe=partial(probe, doc=doc, halves=halves))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--device', type=int, choices=(0, 1))
    args = cli.parse_args()
    run(args.attempt.absolute(), args.device)
