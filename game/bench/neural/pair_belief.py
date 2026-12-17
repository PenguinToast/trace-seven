"""Fit public world scores for two-world search using frozen self-play.

Optimize marginal card and agenda calibration. Report the extra variance
of a realized pair separately. No policy inference or search wins here.
"""
import argparse
from collections import defaultdict
from dataclasses import replace
import hashlib
import json
import os
from pathlib import Path
import random
import sys

if __name__ == '__main__':
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    for key in ('OMP_NUM_THREADS', 'OPENBLAS_NUM_THREADS', 'MKL_NUM_THREADS'):
        os.environ[key] = '1'

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calibrate_search import AGENDA_ZONES, Means, paired, scores, validate
from generative import AGENDA, Generative, batch, history_keys, load_data, slices


def pairs(logits):
    """P(first=i, second=j) for Gumbel top two, stable even near p=1."""
    n = logits.size(-1)
    if n < 2:
        raise ValueError('Need at least two proposals')
    diagonal = torch.eye(n, dtype=torch.bool, device=logits.device)
    second = logits.unsqueeze(-2).masked_fill(diagonal, -torch.inf).softmax(-1)
    return logits.softmax(-1).unsqueeze(-1) * second


def marginal(joint):
    return (joint.sum(-2) + joint.sum(-1)) * .5


def targets(row):
    """Yield per-location quadratic forms for d=(-1, selection probabilities)."""
    for zone, indices in slices(row):
        v = row.assignments[:, indices]
        if len(indices) == 1:
            card = (v == v.T).astype(float)
        else:
            # Compare random copies of two multisets. The target of an
            # individual draw has squared norm one, including in HQ.
            card = (v[:, None, :, None] == v[None, :, None, :]).mean((2, 3))
            card[0, 0] = 1.
        yield zone, indices[0], 'card', card
        if zone in AGENDA_ZONES:
            a = AGENDA[v].any(1).astype(float)
            yield zone, indices[0], 'agenda', np.outer(a, a)


def kernels(rows):
    """Average each metric over locations per deal, then over eligible deals."""
    count = defaultdict(lambda: np.zeros(2, dtype=int))
    matrices = np.zeros((len(rows), 2, len(rows[0].assignments), len(rows[0].assignments)))
    for i, row in enumerate(rows):
        for _, _, metric, matrix in targets(row):
            j = int(metric == 'agenda')
            count[row.game][j] += 1
            matrices[i, j] += matrix
    games = np.count_nonzero(list(count.values()), axis=0)
    weights = len(rows) / np.maximum(1, games * np.stack([count[r.game] for r in rows]))
    return torch.from_numpy((matrices * weights[:, :, None, None]).sum(1)).float()


def objective(logits, target):
    p = marginal(pairs(logits))
    d = torch.cat([-torch.ones_like(p[:, :1]), p], 1)
    return ((d[:, :, None] * d[:, None, :]) * target).sum((1, 2)).mean()


def fit(rows, control):
    if control['training']['proposals'] <= 2:
        raise ValueError('Drawing all proposals leaves no score gradient')
    settings = {k: control[k] for k in ('seed', 'lr', 'batch', 'epochs')}
    rng = random.Random(settings['seed'])
    torch.manual_seed(settings['seed'])
    net = Generative(control['width'])
    opt = torch.optim.AdamW(net.parameters(), lr=settings['lr'])
    labels = kernels(rows)
    public = [replace(r, assignments=r.assignments[1:]) for r in rows]
    order = list(range(len(rows)))
    for epoch in range(settings['epochs']):
        rng.shuffle(order)
        total = 0.
        for start in range(0, len(rows), settings['batch']):
            indices = order[start:start + settings['batch']]
            opt.zero_grad(set_to_none=True)
            logits, _ = net(*batch([public[i] for i in indices], 'cpu'))
            loss = objective(logits, labels[indices])
            loss.backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
            opt.step()
            total += loss.item() * len(indices)
        print(f'epoch {epoch+1}  train card + agenda {total/len(rows):.6f}', flush=True)
    return net.export(control['training'], validation=control['validation'],
                      objective='marginal_card_agenda', draws=2, **settings)


def risks(joint, kernel):
    """Score both the marginal distribution and the expected two-sample estimate."""
    p = .5 * (joint.sum(-1) + joint.sum(-2))
    fixed = kernel[0, 0] - 2 * (p @ kernel[1:, 0])
    gram = kernel[1:, 1:]
    mean = fixed + ((p @ gram) * p).sum(-1)
    # E[|| (x_i + x_j)/2 ||²] includes one self and one cross term.
    sampled = fixed + .5 * (p @ gram.diagonal() + (joint * gram).sum((-1, -2)))
    return mean, sampled


def evaluate(control, candidate, rows):
    metrics = defaultdict(Means)
    old, new = [np.stack([logits for _, logits in scores(model, rows)])
                for model in (control, candidate)]
    draws = pairs(torch.from_numpy(np.stack([np.zeros_like(old), old, new], 1))).numpy()
    for row, joint in zip(rows, draws, strict=True):
        context = ('all', 'decision/' + row.decision, *history_keys(row))
        for zone, index, metric, matrix in targets(row):
            value, sampled = risks(joint, matrix)
            metrics['all', 'sampled_' + metric].add(row.game, sampled)
            for key in (*context, zone):
                metrics[key, metric].add(row.game, value)
            if zone in ('ice', 'remote', 'central_root'):
                age = 'new' if row.slots[index, 5] == 0 else 'older'
                metrics[age + '_' + zone, metric].add(row.game, value)
    report = defaultdict(dict)
    for (key, name), metric in sorted(metrics.items()):
        report[key][name] = paired(metric, 'fitted')
    return dict(report)


def study(lane, models, worlds, output):
    source = (models / f'{lane}.json').read_bytes()
    control = json.loads(source)
    train, training = load_data(worlds / f'{lane}-train.jsonl')
    heldout, validation = load_data(worlds / f'{lane}-validation.jsonl')
    validate(control, validation, lane)
    if control['training'] != training:
        raise ValueError('Baseline and candidate must share the exact training data')
    print(lane, len(train), len(heldout), flush=True)
    model = fit(train, control)
    report = evaluate(Generative.restore(control), Generative.restore(model), heldout)
    result = dict(lane=lane, baseline_sha256=hashlib.sha256(source).hexdigest(),
                  training=training, validation=validation, results=report)
    for name, data in [(lane, model), (lane + '-report', result)]:
        with (output / f'{name}.json').open('x', encoding='utf8') as f:
            json.dump(data, f, allow_nan=False, separators=(',', ':'))
    print(lane, json.dumps(report['all']), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--models', type=Path, required=True)
    parser.add_argument('--worlds', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    torch.set_num_threads(1)
    for lane in ('scratch', 'imitation'):
        study(lane, args.models, args.worlds, args.output)
