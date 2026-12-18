"""Swap only the pre-decision GRU state between two frozen, seat-local replays.

Both encoders follow the same logged legal decisions. A swap lasts one prompt
and cannot write back to either history. Earlier explicit facts and the last
action are part of the *current row*. No swap is a deployable player.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from distill import divergences
from input_probe import parts, replay
from model import batch_rows, load, schema
from panel import digest
from restore import frames
from train import reference_hash


def trajectory(net, rows, before):
    """Capture the previous hidden state, never the output for the current row."""
    sequence = []
    handle = net.history.register_forward_hook(lambda _, args, out: sequence.append(out[0]))
    try:
        batch = batch_rows(rows, net.device, net.spec)
        logits, value, _, end = net(*batch, hidden=before, compute_belief=False)
    finally:
        handle.remove()
    if (len(sequence) != 1 or sequence[0].shape != (1, len(rows), net.width)
            or not torch.equal(sequence[0][:, -1], end)):
        raise ValueError('Expected one causal GRU sequence for this seat')
    prior = torch.cat((before, sequence[0][0, :-1]))
    return logits, value, end, prior


def exchange(net, rows, own, other, expected, values):
    # One independent step per example. Check that using our own prior
    # reproduces the uninterrupted run with exactly this batching.
    batch = batch_rows(rows, net.device, net.spec)
    own_logits, own_values, _, _ = net(*batch, hidden=own, compute_belief=False)
    torch.testing.assert_close(own_logits, expected, atol=5e-5, rtol=1e-5)
    torch.testing.assert_close(own_values, values, atol=5e-5, rtol=1e-5)
    flips = own_logits.argmax(1) != expected.argmax(1)
    score, value, _, _ = net(*batch, hidden=other, compute_belief=False)
    return score, value, flips


def strata(views):
    """Count consecutive sole Continues for this seat immediately before a row."""
    passes = 0
    for frame in views:
        yield min(2, passes)
        if frame.full[1] == 1 and parts(frame.full)[2][0, 1] == 12:
            passes += 1
        else:
            passes = 0


@torch.inference_mode()
def compare(net, pairs, bypass, size=96):
    if net.training or size < 1:
        raise ValueError('Expected frozen replay with positive chunk size')
    views = list(frames(pairs, bypass))
    prior_passes = list(strata(views))
    full = small = torch.zeros(1, net.width, device=net.device)
    totals = defaultdict(Counter)
    for start in range(0, len(views), size):
        block = views[start:start + size]
        ref, value, full, hf = trajectory(net, [x.full for x in block], full)
        keep = [i for i, x in enumerate(block) if not x.skip]
        if not keep:
            continue
        rows = [block[i].small for i in keep]
        score, pred, small, hs = trajectory(net, rows, small)
        if not any(row[1] > 1 for row in rows):
            continue
        ref, value, hf = ref[keep], value[keep], hf[keep]
        h_only, hv, control_f = exchange(net, [block[i].full for i in keep], hf, hs, ref, value)
        row_only, rv, control_s = exchange(net, rows, hs, hf, score, pred)
        for name, logits, v in (('both', score, pred), ('memory', h_only, hv), ('row', row_only, rv)):
            kl, voluntary = divergences(logits, ref, .6)
            mse = (v - value).square()
            if not torch.isfinite(kl).all() or not torch.isfinite(mse).all():
                raise ValueError('Nonfinite replay')
            changed = logits.argmax(1) != ref.argmax(1)
            for pos in voluntary.nonzero().flatten().tolist():
                bin_id = prior_passes[start + keep[pos]]
                if name == 'both':
                    totals[bin_id].update(decisions=1, control_full=int(control_f[pos]),
                                          control_small=int(control_s[pos]))
                totals[bin_id].update({name + '_changed': int(changed[pos]),
                                       name + '_kl': float(kl[pos]), name + '_mse': float(mse[pos])})
    if sum(v['decisions'] for v in totals.values()) != sum(int(x.full[1] > 1) for x in views):
        raise ValueError('Missing voluntary decision')
    return dict(totals)


def fingerprint(trace, checkpoint, *, iteration=0):
    return dict(checkpoint=digest(checkpoint), inputs={n: digest(trace / n)
                for n in (f'{iteration:04d}.json', f'{iteration:04d}.choices.json')}, source=reference_hash(),
                scripts={n: digest(Path(__file__).parent / n) for n in
                         ('memory_drift.py', 'restore.py', 'input_probe.py', 'input_probe.ts',
                          'distill.py', 'model.py', 'encode2.ts', '../rust/tensor.ts')})


def run(args):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    files = fingerprint(args.trace, args.checkpoint)
    net, _ = load(args.checkpoint, schema(2, args.runtime), 'cpu')
    net.eval().requires_grad_(False)
    results = []
    for (deal, side), pairs in sorted(replay(args).items()):
        if side != pairs[0][0][4]:
            raise ValueError('Wrong seat')
        data = compare(net, pairs, args.forced_passes)
        results.append(dict(deal=deal, side=('corp', 'runner')[side], by_prior_passes=data))
    if files != fingerprint(args.trace, args.checkpoint):
        raise ValueError('Replay inputs changed')
    print(json.dumps(dict(**files, games=args.games, temperature=.6, runtime=args.runtime,
                          profile='manual-compact-8', bypass=args.forced_passes,
                          torch=str(torch.__version__), sums=results), allow_nan=False), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trace', type=Path)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--runtime', default='bun')
    p.add_argument('--games', type=int, default=12)
    p.add_argument('--forced-passes', action='store_true', help='Omit sole Continue on compact only')
    p.set_defaults(access_links=True)
    run(p.parse_args())
