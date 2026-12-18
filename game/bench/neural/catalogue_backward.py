"""Offline CPU diagnostic for padding in native two-pass catalogue backward.

From game/: python -B bench/neural/catalogue_backward.py .neural/e114-clock-s/control/0000.json --exe .neural/progress-e112b.exe

Use a verified round-zero compact 6-pass transcript, seed 17, 16 steps
and 1,024 rows per learner batch. Count reads in their actual order,
including repeated short tails. Counts are not kernel time estimates.
The separate proof_step runs only on small disposable CPU learners.
"""
import argparse
from collections import Counter
from contextlib import ExitStack
from copy import deepcopy
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

if __name__ == '__main__':
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', TRACE7_POLICY_THREADS='1',
                      OMP_NUM_THREADS='1', MKL_NUM_THREADS='1')

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, batches, update


class _Live(torch.autograd.Function):
    @staticmethod
    def forward(ctx, table, index, keep, report, segment):
        ctx.save_for_backward(index, keep)
        ctx.size = table.shape
        ctx.report = report
        ctx.segment = segment
        return table[index]

    @staticmethod
    def backward(ctx, grad):
        index, keep = ctx.saved_tensors
        # CPU assertion for the proof only. Zero loss weights are not enough
        # if an invalid slot can influence another row through a pointer.
        if grad[~keep].count_nonzero():
            raise ValueError('Discarded catalogue row received a gradient')
        pick = keep.flatten().nonzero().flatten()
        ids = index.flatten().index_select(0, pick)
        live = grad.flatten(0, 1).index_select(0, pick)
        ctx.report.update(live_zero=int((ids == 0).sum()),
                          nonzero_grad_at_zero=int(live[ids == 0].any(1).sum()))
        dest = grad.new_zeros(ctx.size)
        if ctx.segment:
            # Preserve encounter order within each key. The zero-key sum
            # may still use a different reduction tree on another backend.
            named = ids != 0
            dest.index_put_((ids[named],), live[named], accumulate=True)
            hidden = live[~named]
            if len(hidden):
                lengths = ids.new_tensor([len(hidden)])
                dest[0] = torch.segment_reduce(hidden, 'sum', lengths=lengths)[0]
        else:
            dest.index_put_((ids,), live, accumulate=True)
        return dest, None, None, None, None


def proof_step(net, optimizer, cache, blocks, mode='compact'):
    """Verify actual gradients with no changes to the model or update code."""
    if (mode not in ('compact', 'segment', 'split') or net.device.type != 'cpu'
            or not net.training or not net.linked or optimizer is None
            or cache.labels is not None or cache.share_board or getattr(cache, 'shared_registration', 0)
            or net._pack_moves or net._index_mode != 'dense'):
        raise ValueError('Require ordinary CPU PPO without beliefs or packing')
    ids = [cache.index[id(s), i] for s, i in blocks]
    valid = cache.valid[ids].flatten()
    info = cache.info[cache.rows[ids].flatten()]
    sizes = (info[:, 1], info[:, 3])
    reads = []
    count = net.design.num_embeddings

    class Catalogue(torch.Tensor):
        # Only the computed card table carries this local subtype. Return
        # ordinary Tensors to the rest of the model and its unchanged loss.
        def __getitem__(self, key):
            if isinstance(key, slice):
                return super().__getitem__(key)
            if len(self) != count + 128 or len(reads) >= 2:
                raise ValueError('Unexpected catalogue layout')
            size = sizes[len(reads)]
            physical = torch.arange(key.size(1)) < size[:, None]
            if not torch.equal(physical, key < count):
                raise ValueError('Catalogue padding disagrees with physical counts')
            keep = physical & valid[:, None]
            reads.append(dict(allocated=key.numel(), physical=int(physical.sum()), live=int(keep.sum())))
            table = self.as_subclass(torch.Tensor)
            if mode == 'split':
                # No custom backward here. Disperse zero IDs among the same
                # detached dummy rows, then recover the real zero embedding
                # through a single broadcast. Its backward sums per feature.
                zero = key == 0
                dummy = torch.arange(len(key))[:, None] % 128 + count
                lookup = table[torch.where(zero, dummy, key)]
                reads[-1]['live_zero'] = int((zero & keep).sum())
                return torch.where(zero[..., None], table[0].expand_as(lookup), lookup)
            return _Live.apply(table, key, keep, reads[-1], mode == 'segment')

    def mark(module, inputs, output):
        return output.as_subclass(Catalogue)

    with patch.object(net, '_index_mode', 'padding'), net.text.register_forward_hook(mark):
        result = update(net, optimizer, blocks, cache.length, True, False, bonus=.003, kl_penalty=.2,
                        beliefs=False, resident=cache)
    if len(reads) != 2 or any('live_zero' not in row for row in reads):
        raise ValueError('Expected exactly one board and one move catalogue lookup')
    return result, reads


def _raw_step(net, call):
    gradients = {}
    def capture(name):
        def save(grad):
            gradients[name] = grad.clone()
        return save
    with ExitStack() as stack:
        for name, p in net.named_parameters():
            stack.enter_context(p.register_hook(capture(name)))
        return call(), gradients


def _delta(first, second):
    if first.keys() != second.keys():
        raise ValueError('Different state or gradient keys')
    return max((float((x.detach() - second[k].detach()).abs().max()) for k, x in first.items()), default=0.)


def _screen(reference, candidate, expected, actual, gradients, observed):
    net, opt = reference
    other, alt = candidate
    left, right = dict(net.named_parameters()), dict(other.named_parameters())
    errors = dict(metrics=float((expected - actual).abs().max()), gradient=_delta(gradients, observed),
                  zero_embedding=float((gradients['design.weight'][0] - observed['design.weight'][0]).abs().max()),
                  parameter=_delta(left, right),
                  optimizer=max(_delta(opt.state[p], alt.state[right[name]]) for name, p in left.items()))
    return dict(max_abs=errors, exact=not any(errors.values()))


def counts(sequences, *, length=16, batch=1024, seed=17):
    """Per lookup, count reduction entries and the longest equal-index run."""
    totals = {k: Counter() for k in ('board', 'actions')}
    rng = np.random.default_rng(seed)
    for _ in range(2):
        for group in batches(sequences, length, batch, rng, bucket=True):
            parts = [s.rows[start:start+length] for s, start in group]
            for channel, stats in enumerate(totals.values()):
                rows = [row[2 + channel] for part in parts for row in part]
                sizes = np.array([len(row) for row in rows])
                width = int(sizes.max())
                repeated = [part + [part[-1]] * (length - len(part)) for part in parts]
                full = [row[2 + channel] for part in repeated for row in part]
                actual = np.array([len(row) for row in full])
                # This is exactly the 128 dummy mapping in model.Policy.
                dummy = np.bincount(np.arange(len(full)) % 128, weights=width - actual)
                original = np.bincount(np.concatenate(full))
                kept = np.bincount(np.concatenate(rows))
                stats.update(batches=1, allocated=width * len(full), physical=int(actual.sum()),
                             live=int(sizes.sum()), live_zero=int(kept[0]),
                             longest_padded=int(max(original.max(), dummy.max())),
                             longest_live=int(kept.max()), dummy_largest=int(dummy.max() > original.max()))
    return totals


def check_game(checkpoint, seats, audit, choices):
    """Teacher-force one archived game through independent CPU FP32 weights.

    Recompute log probabilities and recurrent states for this exactness test.
    These are not the behavior floats of the original rollout.
    """
    from learning import credit
    from model import batch_rows, load
    from resident import Resident
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    spec = torch.load(checkpoint, weights_only=True, map_location='cpu', mmap=True)['schema']
    if spec.get('profile') != 'manual-compact-6-pass' or len(seats) != len(choices):
        raise ValueError('Expected compact 6-pass checkpoint and complete choices')
    net, _ = load(checkpoint, spec, 'cpu')
    net.eval()
    sequences = []
    for player in ('corp', 'runner'):
        rows = []
        for (side, row), choice in zip(seats, choices, strict=True):
            if side == player:
                row[2] = choice
                rows.append(row)
        before, values = torch.zeros(1, net.width), []
        def save(module, inputs, output):
            values.append(output[0][0, :-1])
        with torch.no_grad(), net.history.register_forward_hook(save):
            logits, value, *_ = net(*batch_rows(rows, 'cpu', spec), before, compute_belief=False)
            picked = logits.log_softmax(1)[torch.arange(len(rows)), [int(r[2]) for r in rows]]
            memory = torch.cat([before, *values]).numpy()
        seq = Sequence(rows, 1 if player == audit['winner'] else -1,
                       list(zip(picked.tolist(), value.tolist(), memory, strict=True)))
        credit(seq, .95, 1.)
        sequences.append(seq)
    cache = Resident(sequences, spec, 16, 'cpu', beliefs=False)
    net.train()
    opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=True)
    models = {mode: deepcopy((net, opt)) for mode in ('compact', 'segment', 'split')}
    net.configure_indexing('padding')
    rng = np.random.default_rng(17)
    totals = [Counter(), Counter()]
    screens = {k: [] for k in models}
    for _ in range(2):
        for group in batches(sequences, 16, 1024, rng, bucket=True):
            expected, raw = _raw_step(net, lambda: update(net, opt, group, 16, True, False, bonus=.003,
                                                         kl_penalty=.2, beliefs=False, resident=cache))
            for mode, (candidate, other) in models.items():
                (actual, reads), observed = _raw_step(
                    candidate, lambda: proof_step(candidate, other, cache, group, mode))
                report = _screen((net, opt), (candidate, other), expected, actual, raw, observed)
                screens[mode].append(report)
                if mode == 'compact':
                    for dst, src in zip(totals, reads, strict=True):
                        dst.update(src)
                    torch.testing.assert_close((actual, candidate.state_dict(), other.state_dict(), observed),
                                               (expected, net.state_dict(), opt.state_dict(), raw), rtol=0, atol=0)
                    for p, q in zip(net.parameters(), candidate.parameters(), strict=True):
                        torch.testing.assert_close(p.grad, q.grad, rtol=0, atol=0)
    return dict(deal=0, rows=len(choices), recomputed_fp32=True, fresh_adamw=True,
                exact_updates=len(screens['compact']), board=totals[0], actions=totals[1], screens=screens)


def measure(path, exe, checkpoint=None):
    from native_replay import replay
    spec = json.loads(path.read_bytes())
    if (path.stem != '0000' or spec.get('mode') != 'policy'
            or not all(spec.get(k) is True for k in ('live_ice', 'subroutines', 'captions',
                                                      'run_history', 'forced_passes'))
            or spec.get('corp_text') or spec.get('access_links')):
        raise ValueError('Expected round-zero compact 6-pass transcript')
    seats, first = {}, []

    def observe(batch):
        for item in batch:
            row = np.frombuffer(item['row'], dtype='<i2')
            if checkpoint is not None and item['i'] == 0:
                first.append((item['side'], row.copy()))
            n, a = map(int, row[:2])
            mid = 52 + 32*n
            if n <= 0 or a <= 0 or len(row) != mid + 36*a + n:
                raise ValueError('Invalid compact row')
            board = row[52:mid].reshape(n, 32)
            moves = row[mid:-n].reshape(a, 36)
            for data, links in ((board, board[:, 20:22]), (moves, moves[:, 2:4])):
                if (data[:, 1] <= 0).any() or (links < 0).any() or (links > n).any():
                    raise ValueError('Invalid kind or pointer')
            seq = seats.setdefault((item['i'], item['side']), Sequence([], 0))
            seq.rows.append((n, a, board[:, 0].copy(), moves[:, 0].copy()))

    proof = replay(path, exe, observe=observe)
    if (proof['complete'] != proof['games'] or proof['unsupported'] or proof['mismatched']
            or set(seats) != {(i, side) for i in range(proof['games']) for side in ('corp', 'runner')}
            or sum(len(s.rows) for s in seats.values()) != proof['rows']):
        raise ValueError('Incomplete verified replay')
    totals = counts([seats[k] for k in sorted(seats)])
    for row in totals.values():
        row['excluded_fraction'] = 1 - row['live'] / row['allocated']
        row['fp32_live_buffer_bytes'] = row['live'] * 192 * 4
    result = dict(replay=proof, two_pass=totals)
    if checkpoint is not None:
        audit = json.loads(path.with_suffix('.audit.json').read_bytes())['checked'][0]
        choices = json.loads(path.with_suffix('.choices.json').read_bytes())[0]
        result['proof'] = check_game(checkpoint, first, audit, choices)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('transcript', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--proof', type=Path, help='Local compact-6-pass checkpoint for a tiny FP32 proof')
    args = parser.parse_args()
    print(json.dumps(measure(args.transcript, args.exe, args.proof), allow_nan=False))
