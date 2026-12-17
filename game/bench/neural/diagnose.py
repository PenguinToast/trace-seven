"""Measure reliance on the rival registration and hidden-card calibration on validation deals."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import random
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import batches, dataset
from model import batch_rows, checkpoint_version, load, schema


def withhold(state, board):
    # Use padding for the opposing registration in every frame of the
    # recurrent block. Preserve pointers, own list, identities and all
    # learned locations. This deliberately changes the input distribution.
    opponent = board[:, :, 1] == 2 - state[:, :1]
    return board.masked_fill(opponent.unsqueeze(2), 0)


def calibration(probabilities, truths):
    p, y = np.concatenate(probabilities), np.concatenate(truths)
    bins = np.minimum((10 * p).astype(int), 9)
    count, pred, actual = (np.bincount(bins, weights=a, minlength=10) for a in (None, p, y))
    return dict(rows=len(y), mean=float(p.mean()), prevalence=float(y.mean()),
                brier=float(np.mean((p-y)**2)), constant=float(y.var()),
                calibration_error=float(abs(pred-actual).sum()/len(y)),
                deciles=[dict(n=int(n), predicted=float(f/n), observed=float(a/n)) if n else None
                         for n, f, a in zip(count, pred, actual)])


@torch.inference_mode()
def diagnose(net, validation):
    net.eval()
    totals, probabilities, truths = defaultdict(list), defaultdict(list), defaultdict(list)
    for blocks in batches(validation, 16, 512, random.Random(0)):
        rows, valid = [], []
        for sequence, start in blocks:
            part = sequence.rows[start:start+16]
            rows.extend(part + [part[-1]] * (16-len(part)))
            valid.extend([True]*len(part) + [False]*(16-len(part)))
        state, board, actions = batch_rows(rows, net.device, net.spec)
        hidden = torch.zeros(len(blocks), net.width, device=net.device)
        logits, value, belief, _ = net(state, board, actions, hidden)
        masked, other_value, _, _ = net(state, withhold(state, board), actions, hidden)
        p, q = logits.log_softmax(1), masked.log_softmax(1)
        chosen = torch.as_tensor([int(row[2]) for row in rows], device=net.device)[:, None]
        choice = (actions[:, :, 1].count_nonzero(1) > 1) & torch.tensor(valid, device=net.device)
        metrics = torch.stack([(p.exp()-q.exp()).abs().sum(1)*.5, (p.argmax(1) != q.argmax(1)).float(),
                               (value-other_value).abs(), -p.gather(1, chosen)[:, 0], -q.gather(1, chosen)[:, 0]], 1)
        for side, name in enumerate(('corp', 'runner')):
            totals[name].append(metrics[choice & (state[:, 0] == side)].cpu().numpy())
        prob, zone = belief.sigmoid().cpu().numpy(), board[:, :, 1].cpu().numpy()
        labels = np.full(prob.shape, -1, dtype=np.float32)
        for dest, row, real in zip(labels, rows, valid):
            if real:
                dest[:row[0]] = row[-row[0]:]
        for z, name in [(1, 'hq'), (2, 'grip'), (15, 'end_run_text'), (16, 'agenda')]:
            keep = (zone == z) & (labels >= 0)
            if keep.any():
                probabilities[name].append(prob[keep])
                truths[name].append(labels[keep])
    keys = ('total_variation', 'changed_top', 'value_change', 'open_nll', 'masked_nll')
    result = dict(validation_seats=len(validation), policy={}, belief={})
    for side, chunks in totals.items():
        data = np.concatenate(chunks)
        if len(data):
            result['policy'][side] = dict(choices=len(data), **dict(zip(keys, data.mean(0, dtype=np.float64))))
    for name, values in probabilities.items():
        result['belief'][name] = calibration(values, truths[name])
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('data', type=Path, nargs='+')
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--device', default='cuda' if torch.cuda.is_available() else 'cpu')
    args = parser.parse_args()
    torch.set_num_threads(2)
    spec = schema(checkpoint_version(args.checkpoint))
    net, _ = load(args.checkpoint, spec, torch.device(args.device))
    held = []
    for folder in args.data:
        held.extend(dataset(folder, spec)[1])
    if not held:
        raise ValueError('No validation games')
    metrics = diagnose(net, held)
    with args.output.open('x', encoding='utf8') as f:
        json.dump(metrics, f, allow_nan=False, indent=2)
    for group in metrics['belief'].values():
        del group['deciles']
    print(json.dumps(metrics, allow_nan=False))
