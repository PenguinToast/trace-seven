"""E862. Can part of E848's frozen reference replay be skipped?

From game/ with CUDA hidden and one BLAS thread run
python -IB bench/neural/rolling_probe.py

With --heads also replay frozen output layers on cached behavior features.
On E744's fixed opening histories, reconstruct E848 snapshots before and
after PPO at two reference ages. Measure noise in the KL gradient on the
final policy weight row of each seat. No fitting, outcomes or new games.
Unbiasedness applies to fixed policies. Adaptive PPO steps can be correlated.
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
from dual_report import digest, require
import e769_inputs
import model
import opening_inputs
import plasticity
from reference_kl import COEFFICIENT, PERIOD, fingerprint


ROOT = Path('.neural/reference-e848r')
REPORT = 'd8b2f5fe70368af475fb67e7e6cf9acce57d6c493aa27932e80b9f4fada902ce'
GAMES, DRAWS, SEED = 128, 4096, 862
AGES, COUNTS = (3, 7), (32, 64)
MAX_RMS, MIN_COSINE = .25, .90
SEATS = ('corp', 'runner')


def checkpoint(arm, i, receipts, spec=None, reference=None):
    raw = (ROOT/'graph'/(arm+'-graph')/f'{i:04d}.pt').read_bytes()
    require(digest(raw) == receipts[arm]['checkpoints'][i], 'Changed E848 checkpoint')
    if spec is None:
        spec = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')['schema']
    net, state = model.load(BytesIO(raw), spec, 'cpu')
    meta = state['metadata']
    resume = meta['resume']
    require(meta['teacher_free'] is True and meta['reference_kl'] is True
            and meta['games'] == 432*(i+1) and resume['next_iteration'] == i+1
            and resume['config']['seed'] == dict(a=1201, b=1213)[arm]
            and resume['initial_sha256'] == e769_inputs.HASHES[arm]
            and resume['workload_sha256'] == e769_inputs.PINS[arm]
            and state['config'] == plasticity.CONFIG and state['schema'] == spec
            and spec['profile'] == 'manual-compact-9-pass', 'Wrong E848 lineage')
    saved = resume['reference_state']
    if (i+1) % PERIOD:
        require(saved['start'] == 16 and saved['period'] == PERIOD and saved['coefficient'] == COEFFICIENT
                and saved['sha256'] == reference == fingerprint(saved['weights']), 'Wrong rolling reference')
    else:
        require(saved is None, 'Stale reference')
    return net.eval().requires_grad_(False)


def derivative(logp, fixed, features, active):
    """Per-menu derivative of KL with respect to the acting seat's final weight.

    Use zero in padded slots of fixed. The unnormalized fixed table may
    also encode log b + I/q (log r - log b), where I selects a whole game.
    """
    prob = logp.exp()
    delta = logp.masked_fill(logp.isneginf(), 0.) - fixed
    centered = delta - (prob*delta).sum(1, keepdim=True)
    weights = prob * centered * active[:, None]
    return torch.bmm(weights[:, None], features).squeeze(1)


@torch.inference_mode()
def proxies(reference, behavior, b, saved, expected):
    """Cheap fixed controls estimated at behavior time, including both seats.

    All three use only inputs already computed on the behavior forward.
    The largest also recomputes the GRU on the live latent states. This
    diagnostic uses opening sequences, so each seat starts with zero memory.
    """
    (moves, latent), (readout,), (context,) = saved
    steps = opening_inputs.STEPS
    n = len(b.seat)
    require(latent.size(0) == moves.size(0) == n and n % steps == 0, 'Unexpected history shape')

    def predictions(net):
        def menu(x):
            scores = net.policy(x).gather(2, b.seat[:, None, None].expand(-1, x.size(1), 1))
            legal = scores.squeeze(2).double().masked_fill(~b.legal, -torch.inf)
            return legal.log_softmax(1).masked_fill(~b.legal, 0.)

        current = latent.mean(1)
        memory = net.history(current.reshape(-1, steps, net.width))[0].reshape(n, net.width)
        new = net.context(torch.cat([current, memory], 1))
        adjusted = moves + (new-context)[:, None]
        return (menu(readout), menu(net.readout(moves, latent)), menu(net.readout(adjusted, latent)))

    # With the same weights, all proxies must reconstruct the true policy.
    for prior in predictions(behavior):
        torch.testing.assert_close(prior, expected, rtol=1e-5, atol=2e-6)
    return predictions(reference)


@torch.inference_mode()
def gradients(reference, behavior, updated, batches, *, heads=False):
    """Keep 16 successive observations per seat, including forced rows."""
    result = []
    for b in batches:
        def evaluate(net):
            features = []
            with net.policy[-1].register_forward_pre_hook(lambda _, args: features.append(args[0])):
                hidden = torch.zeros(len(b.seat)//opening_inputs.STEPS, net.width)
                logits = net(*b.inputs, hidden=hidden, compute_belief=False)[0]
            require(torch.equal(torch.isfinite(logits), b.legal) and len(features) == 1, 'Changed legal menu')
            return logits.double().log_softmax(1), features[0].double()

        ref = evaluate(reference)[0].masked_fill(~b.legal, 0.)
        if heads:
            captures = {}
            def remember(_, args):
                captures['input'] = args
            def record(_, args):
                captures['readout'] = args
            def context(_, args, value):
                captures['context'] = (value,)
            with (behavior.readout.register_forward_pre_hook(remember),
                  behavior.policy.register_forward_pre_hook(record),
                  behavior.context.register_forward_hook(context)):
                before = evaluate(behavior)
        else:
            before = evaluate(behavior)
        old = before[0].masked_fill(~b.legal, 0.)
        tables = (ref, old)
        if heads:
            saved = [captures[key] for key in ('input', 'readout', 'context')]
            tables += proxies(reference, behavior, b, saved, old)
        rows = []
        for logp, x in (before, evaluate(updated)):
            parts = torch.stack([derivative(logp, fixed, x, b.active) for fixed in tables])
            rows.append(parts.reshape(len(tables), -1, 2, opening_inputs.STEPS, behavior.width).sum(3))
        result.append(torch.stack(rows))
    return torch.cat(result, dim=2).numpy()  # snapshot, penalty, game, seat, feature


def measure(full, control, selected):
    """Exact relative RMS for fixed-size sampling, cosine on the supplied draws."""
    games = len(full)
    count = selected[0].sum()
    require(full.shape == control.shape and selected.shape[1] == games and selected.dtype == np.bool_
            and 0 < count <= games and np.all(selected.sum(1) == count), 'Invalid game subsets')
    exact = full.sum(0)
    norm = np.linalg.norm(exact)
    residual = full - control
    # Variance of the estimated total under simple random sampling without replacement.
    mse = games * (games-count)/count * residual.var(0, ddof=1).sum()
    estimates = control.sum(0) + (games/count) * (selected @ residual)
    lengths = np.linalg.norm(estimates, axis=1)
    require(norm > 0 and (lengths > 0).all(), 'Undefined direction')
    cosine = (estimates @ exact) / (lengths * norm)
    rms, p05 = float(np.sqrt(mse)/norm), float(np.quantile(cosine, .05))
    return dict(relative_rms=rms, cosine_p05=p05, median_cosine=float(np.median(cosine)),
                passed=rms <= MAX_RMS and p05 >= MIN_COSINE)


def run(*, heads=False):
    report = (ROOT/'trained.json').read_bytes()
    require(digest(report) == REPORT and PERIOD == 8 and COEFFICIENT == .03, 'Changed E848 inputs')
    receipts = json.loads(report)['learners']
    # Share draws across arms, seats, ages and estimators. The smaller set is nested.
    rank = np.random.default_rng(SEED).random((DRAWS, GAMES)).argsort(1)
    masks = {n: rank < n for n in COUNTS}
    extra = ('output', 'attention', 'memory') if heads else ()
    rows = []
    spec = None
    for arm in 'ab':
        ref = checkpoint(arm, 15, receipts, spec)
        pin = fingerprint(ref.state_dict())
        if spec is None:
            spec = ref.spec
            batches = plasticity.batches(spec)
            counts = {seat: sum(int((b.active & (b.seat == side)).sum()) for b in batches)
                      for side, seat in enumerate(SEATS)}
            require(sum(counts.values()) == 3517, 'Changed E744 choices')
        for age in AGES:
            before, after = [checkpoint(arm, 15+age+k, receipts, spec, pin) for k in (0, 1)]
            values = gradients(ref, before, after, batches, heads=heads)
            require(values.shape == (2, 2+len(extra), GAMES, 2, 192) and np.isfinite(values).all()
                    and not values[0, 1].any(), 'Wrong gradients or nonzero initial control')
            for t, policy in enumerate(('before', 'after')):
                for s, seat in enumerate(SEATS):
                    full, control, *proxies_by_game = values[t, :, :, s]
                    for n, mask in masks.items():
                        rows.append(dict(arm=arm, age=age, policy=policy, seat=seat, sample=n,
                                         controlled=measure(full, control, mask),
                                         ordinary=measure(full, np.zeros_like(control), mask),
                                         **{k: measure(full, v, mask)
                                            for k, v in zip(extra, proxies_by_game, strict=True)}))
    eligible = [n for n in COUNTS if all(x['controlled']['passed'] for x in rows if x['sample'] == n)]
    out = dict(reference=REPORT, openings=plasticity.OPENINGS, games=GAMES, voluntary=counts,
                seed=SEED, draws=DRAWS, max_relative_rms=MAX_RMS, min_cosine_p05=MIN_COSINE,
                recommended_fraction=eligible[0]/GAMES if eligible else None, results=rows)
    if heads:
        out['eligible_proxies'] = {k: [n/GAMES for n in COUNTS
                                   if all(x[k]['passed'] for x in rows if x['sample'] == n)] for k in extra}
    return out


if __name__ == '__main__':
    require(os.getenv('CUDA_VISIBLE_DEVICES') in ('', '-1'), 'Hide CUDA for this CPU screen')
    torch.set_num_threads(1)
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--heads', action='store_true')
    print(json.dumps(run(**vars(cli.parse_args())), allow_nan=False))
