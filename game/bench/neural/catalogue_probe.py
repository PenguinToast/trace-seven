"""Audit computed-card embedding vs dense indexing on one audited PPO rollout.

The fit games are the same round-zero prefix as index_bench. A second fresh
anchor rollout supplies complete, fixed seat histories for numerical drift,
not games played by the updated policies. No checkpoint is written.
"""
import argparse
from collections import defaultdict
from copy import deepcopy
import hashlib
import json
import os
from pathlib import Path
from statistics import median
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from learning import epoch
from model import batch_rows
from pack_bench import archived_round, capture, emit
from ppo_bench import state_digest
from resident import Resident


def holdout(schedule, fit, count):
    """Choose later registrations before play. Ignore deck names and ordering."""
    pairs = schedule['pairs']
    if ('ordinals' in schedule or len(pairs) != schedule['games'] or not schedule['seed']
            or min(fit, count) < 1 or fit + count > len(pairs)):
        raise ValueError('Need a full schedule and disjoint positive fit and holdout sizes')

    def deck(d):
        return d['identity'], tuple(sorted(d['cards'].items()))

    used = {deck(d) for pair in pairs[:fit] for d in pair}
    ids = []
    for i in range(fit, len(pairs)):
        keys = {deck(d) for d in pairs[i]}
        if not used.intersection(keys):
            ids.append(i)
            used.update(keys)
            if len(ids) == count:
                break
    if len(ids) != count:
        raise ValueError('Insufficient disjoint registrations for holdout')
    # Both chance and per-seat sampling key on seed and subset-local index.
    return ids, dict(schedule, pairs=[pairs[i] for i in ids], games=count,
                     parallel=min(count, schedule['parallel']), seed=schedule['seed'] + '/catalogue-probe')


class LoggedResident(Resident):
    """Record the exact ordered partition into blocks used by learning.epoch."""
    def gather(self, blocks, length, beliefs):
        self.order.append([self.index[id(s), start] for s, start in blocks])
        return super().gather(blocks, length, beliefs)


def train(data, mode, initial):
    anchor, optimizer, sequences, args = data
    net, opt = deepcopy((anchor, optimizer))
    net.history.flatten_parameters()
    net.configure_indexing(mode)
    if state_digest(net, opt) != initial:
        raise RuntimeError('Changed initial weights or AdamW state')
    rng = np.random.default_rng(args.seed)

    def now():
        if net.device.type == 'cuda':
            torch.cuda.synchronize(net.device)
        return perf_counter()

    start = now()
    cache = LoggedResident(sequences, net.spec, args.length, net.device, beliefs=False)
    cache.order = []
    staged = now()
    metrics = [epoch(net, opt, sequences, args, rng, rl=True, resident=cache) for _ in range(args.epochs)]
    end = now()
    order = hashlib.sha256(json.dumps(cache.order).encode()).hexdigest()
    report = dict(arm=mode, seconds=end-start, prep_s=staged-start, updates=len(cache.order),
                  batches_sha256=order, state_sha256=state_digest(net, opt), metrics=metrics)
    return net, report


def paired(data, repeat):
    initial = state_digest(*data[:2])
    models = dict(anchor=data[0])
    keys, timing = {}, defaultdict(list)
    for i in range(repeat + 1):
        for mode in (('embedding', 'dense') if i % 2 else ('dense', 'embedding')):
            net, report = train(data, mode, initial)
            if report['batches_sha256'] != keys.setdefault('batches', report['batches_sha256']):
                raise RuntimeError('Different PPO minibatches')
            key = report['state_sha256'], report['metrics']
            if key != keys.setdefault(mode, key):
                raise RuntimeError(f'Inconsistent repeated {mode} update')
            emit(cold=i == 0, **report)
            if i:
                timing[mode].append(report['seconds'])
            if i == repeat:
                models[mode] = net
            del net
    if state_digest(*data[:2]) != initial:
        raise RuntimeError('Fit mutated the anchor')
    warm = {k: median(v) for k, v in timing.items()}
    emit(warm_seconds=warm, speedup=warm['dense']/warm['embedding'],
         exact_within_mode=True, exact_between_modes=keys['dense'] == keys['embedding'])
    return models


@torch.inference_mode()
def histories(models, sequences, length, batch):
    """Carry each model's own GRU across blocks, never the behavior memory."""
    anchor = models['anchor']
    width = max(1, batch // length)
    for net in models.values():
        net.configure_indexing('dense')
        net.eval()
    for first in range(0, len(sequences), width):
        # Expiring trajectories always leave from the back. Only the last
        # block of a retiring seat can have padding, which is never scored.
        group = sorted(sequences[first:first+width], key=lambda s: -len(s.rows))
        hidden = {k: torch.zeros(len(group), m.width, device=m.device) for k, m in models.items()}
        for start in range(0, len(group[0].rows), length):
            parts = [s.rows[start:start+length] for s in group if len(s.rows) > start]
            rows = [row for part in parts for row in part + [part[-1]] * (length-len(part))]
            inputs = batch_rows(rows, anchor.device, anchor.spec)
            valid = torch.arange(length)[None, :] < torch.tensor([len(p) for p in parts])[:, None]
            counts = torch.tensor([int(row[1]) for row in rows])[valid.flatten()]
            legal = torch.arange(inputs[2].size(1))[None, :] < counts[:, None]
            predictions = {}
            for name, net in models.items():
                logits, v, _, hidden[name] = net(*inputs, hidden[name][:len(parts)], compute_belief=False)
                logits = logits.cpu()[valid.flatten()].double()
                value = v.cpu()[valid.flatten()].double()
                if (not torch.equal(logits.isfinite(), legal) or not logits[~legal].isneginf().all()
                        or not value.isfinite().all() or not (counts > 0).all()):
                    raise RuntimeError('Invalid prediction or legal mask')
                predictions[name] = logits[counts > 1].log_softmax(1), value
            yield predictions


def differences(reference, other):
    """KL(reference || other) on voluntary menus at temperature 1."""
    x, u = reference
    y, v = other
    result = dict(value_abs=(u - v).abs())
    if len(x):
        p, q = x.exp(), y.exp()
        top = p.topk(2, dim=1).values
        kl = (p * (x - y).masked_fill(x.isneginf(), 0.)).sum(1)
        result.update(kl=kl.clamp_min(0.), tv=(p-q).abs().sum(1)/2,
                      probability_abs=(p-q).abs().amax(1), margin=top[:, 0]-top[:, 1],
                      flip=x.argmax(1) != y.argmax(1))
    return result


def summarize(parts):
    r = {k: torch.cat(v) for k, v in parts.items()}
    if 'kl' not in r:
        raise ValueError('No voluntary menus')
    near, flip = r['margin'] <= .01, r['flip']
    value = r['value_abs']
    return dict(rows=len(value), choices=len(flip), mean_kl=r['kl'].mean().item(),
                p99_kl=r['kl'].quantile(.99).item(), mean_tv=r['tv'].mean().item(),
                max_abs_probability=r['probability_abs'].max().item(),
                reference_ties=int((r['margin'] == 0).sum()), reference_within_1pp=int(near.sum()),
                argmax_changes=int(flip.sum()), changes_outside_1pp=int((flip & ~near).sum()),
                value_rmse=value.square().mean().sqrt().item(), max_abs_value=value.max().item())


def compare(models, sequences, length, batch):
    if not sequences or len(sequences) % 2:
        raise ValueError('Expected complete pairs of seat histories')
    results = {}
    for seat, name in enumerate(('corp', 'runner')):
        seats = sequences[seat::2]
        if any(not s.rows or any(row[4] != seat for row in s.rows) for s in seats):
            raise ValueError('Missing or mixed seat history')
        stats = defaultdict(lambda: defaultdict(list))
        for predictions in histories(models, seats, length, batch):
            for a, b in [('anchor', 'dense'), ('anchor', 'embedding'), ('dense', 'embedding')]:
                for k, val in differences(predictions[a], predictions[b]).items():
                    stats[a + '_to_' + b][k].append(val)
        results[name] = dict(games=len(seats), multi_turn=sum(
            1 for s in seats if s.rows[0][6] != s.rows[-1][6]),
            **{k: summarize(v) for k, v in stats.items()})
    return results


def audit(opts):
    _, schedule = archived_round(opts.run, 0)
    ids, test = holdout(schedule, opts.games, opts.holdout)
    emit(fit_seed=schedule['seed'], fit_games=opts.games, probe_seed=test['seed'],
         probe_registration_indices=ids)
    fit = capture(opts)
    models = paired(fit, opts.repeat)
    # The reference run is read-only. Reuse the complete normal capture,
    # including the TS referee and any required game replacements, twice.
    with TemporaryDirectory() as folder:
        run = Path(folder)
        (run / 'args.json').write_bytes((opts.run / 'args.json').read_bytes())
        (run / '0000.json').write_text(json.dumps(test), encoding='utf8')
        held = capture(argparse.Namespace(**dict(vars(opts), run=run, games=opts.holdout)))
    if held[0].spec != fit[0].spec or state_digest(*held[:2]) != state_digest(*fit[:2]):
        raise RuntimeError('Different holdout anchor')
    torch.set_float32_matmul_precision('highest')
    emit(temperature=1, history='own', holdout=compare(models, held[2], fit[3].length, fit[3].batch))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('run', type=Path)
    p.add_argument('--games', type=positive, default=128)
    p.add_argument('--holdout', type=positive, default=32)
    p.add_argument('--repeat', type=positive, default=1)
    p.add_argument('--epochs', type=positive, default=1)
    p.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    p.add_argument('--exe', type=Path)
    p.add_argument('--runtime')
    p.add_argument('--audit-workers', type=positive)
    p.set_defaults(iteration=0)
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    audit(p.parse_args())
