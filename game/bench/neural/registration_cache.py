"""CPU FP32 experiment on a *frozen* compact 6-pass pilot, no training.

From game/:
python -B bench/neural/registration_cache.py .neural/cloud-a/scratch/initial.pt .neural/e114-clock-s/control/0000.json --exe .neural/progress-e112b.exe

Replay the archived decisions and check all digests. Time one real example
per compact graph shape, weighted by its frequency. Seat histories for
these isolated forwards are seeded nonzero probes, not saved rollout state.
Dynamic fallbacks, simulator, transfers and learning are outside the timer.
Rebuild after any weight change, including writes through .data.
"""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
from statistics import median
import sys
from time import perf_counter
from types import SimpleNamespace

if __name__ == '__main__':
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', TRACE7_POLICY_THREADS='1',
                      OMP_NUM_THREADS='1', MKL_NUM_THREADS='1')

import numpy as np
import torch
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from inference import bucket, buffers, populate
from model import Block, HISTORY_PROFILE, batch_rows, load


def validate(board, lanes, prefix, designs):
    """Only (design, zone, copies) vary. Padding occupies whole trailing lanes."""
    if (board.ndim != 3 or board.size(2) != 32 or board.dtype != torch.int32
            or not 0 < prefix < board.size(1) or not 0 < lanes <= len(board)
            or board[lanes:].any()):
        raise ValueError('Invalid board or padding')
    rows = board[:lanes, :prefix]
    links = board[:lanes, prefix:, 20:22]
    if (rows[:, :, 2:4].any() or rows[:, :, 5:].any()
            or any(((rows[:, :, j] < 1) | (rows[:, :, j] > limit)).any()
                   for j, limit in ((0, designs), (1, 2), (4, 3)))
            or ((links > 0) & (links <= prefix)).any()):
        raise ValueError('Expected an unlinked, canonical registration prefix')


class RegistrationCache:
    """Benchmark-only specialization of Policy.forward, checked against that method."""
    def __init__(self, net, prefix, join='cat'):
        if (net.training or net.device.type != 'cpu' or not net.linked
                or net.spec.get('profile') != HISTORY_PROFILE + '-pass'
                or set(net.config) - {'width', 'depth', 'mechanics'}
                or net.receive.bias is not None or tuple(net._board_reads) != (0, 2)
                or len(net.blocks) != 3 or net.queries.dtype != torch.float32
                or type(prefix) is not int or prefix <= 0):
            raise ValueError('Expected a frozen ordinary three-block compact 6-pass CPU policy')
        self.net, self.prefix = net, prefix
        if join not in ('cat', 'out'):
            raise ValueError('Unknown K/V join')
        self.join = join
        self.scratch = None
        self.count = net.design.num_embeddings - 1
        self.refresh()

    def _versions(self):
        return tuple((id(t), t._version) for t in (*self.net.parameters(), self.net.prints))

    def _project(self, rows):
        fields = torch.cat([rows[:, :, 2:20], rows[:, :, 22:]], -1)
        return self.net.input_norm(self.cards[rows[:, :, 0]] + self.net.zone(rows[:, :, 1])
                                   + self.net.piece(fields.float().asinh()))

    def refresh(self):
        if (self.net.training or not torch.is_inference_mode_enabled()
                or torch.is_autocast_enabled('cpu')):
            raise ValueError('Require frozen FP32 inference')
        net = self.net
        self.versions = None
        self.cards = net.design.weight + net.text(net.prints) * 8.
        # Row zero is the projection of an all-zero graph padding row.
        k = torch.arange(6 * self.count, dtype=torch.int32)
        # Avoid a different tiny-matrix GEMM path for reduced test catalogues.
        rows = torch.zeros(1, max(16, 1 + len(k)), 32, dtype=torch.int32)
        rows[0, 1:1 + len(k), 0] = 1 + k // 6
        rows[0, 1:1 + len(k), 1] = 1 + k // 3 % 2
        rows[0, 1:1 + len(k), 4] = 1 + k % 3
        self.pieces = net.local_norm(self._project(rows))[0]
        self.kv = {i: net.blocks[i].kv(self.pieces) for i in net._board_reads}
        self.versions = self._versions()

    def __call__(self, state, board, actions, hidden, *, lanes):
        net, r = self.net, self.prefix
        if (net.training or not torch.is_inference_mode_enabled() or torch.is_autocast_enabled('cpu')
                or self.versions != self._versions()):
            raise ValueError('Stale cache or unsupported precision/training')
        validate(board, lanes, r, self.count)
        reg, live = board[:, :r], board[:, r:]
        index = (reg[:, :, 0] - 1) * 6 + (reg[:, :, 1] - 1) * 3 + reg[:, :, 4]
        index[lanes:] = 0
        tail = net._members(self._project(live), live, prefix=r)
        pieces = torch.cat((self.pieces[index], tail), dim=1)

        # Keep all pointer addresses and the prior's reduction shape unchanged.
        address = F.pad(pieces, (0, 0, 1, 0))
        def lookup(slot):
            return address.gather(1, slot.long().unsqueeze(-1).expand(-1, -1, net.width))

        legal = actions[:, :, 1] != 0
        moves = self.cards[actions[:, :, 0]] + net.kind(actions[:, :, 1]) + net.option(actions[:, :, 4:].float().asinh())
        moves = moves + net.source(lookup(actions[:, :, 2])) + net.target(lookup(actions[:, :, 3]))
        z = net.queries + net.state(state.float().asinh())[:, None]
        prior = board[:, :, 1] == 22
        chosen = (prior * board[:, :, 3]).sum(1)
        last = prior[:, None].float() @ pieces
        timing = net.phase(state[:, 3]) + net.phase(state[:, 4] + 32) + net.phase(state[:, 24] + 64)
        z = z + .4 * timing[:, None] + net.prior(last + net.kind(chosen)[:, None])
        source = torch.cat((tail, net.input_norm(moves)), 1)
        valid = torch.cat((board[:, :, 1] != 0, legal), 1)
        if self.join == 'out':
            shape = (*valid.shape, net.width * 2)
            if self.scratch is None or self.scratch.shape != shape:
                self.scratch = source.new_empty(shape)
        for i, block in enumerate(net.blocks):
            if i not in self.kv:
                z = block(z)
                continue
            # Use the real Block math without patching the live module.
            def joined(x, linear=block.kv, table=self.kv[i]):
                if self.join == 'out':
                    # A single scratch table per active shape. The first
                    # read consumes it completely before the second write.
                    self.scratch[:, :r].copy_(table[index])
                    weights = linear.weight.t().expand(len(x), -1, -1)
                    torch.baddbmm(linear.bias, x, weights, out=self.scratch[:, r:])
                    return self.scratch
                return torch.cat((table[index], linear(x)), dim=1)
            read = SimpleNamespace(norm=block.norm, kv=joined, query=block.query, out=block.out, ff=block.ff)
            z = Block.forward(read, z, source, valid)
        current = z.mean(1)
        past, final = net.history(current[:, None], hidden.unsqueeze(0))
        context = net.context(torch.cat((current, past[:, 0]), 1))
        scores = net.policy(net.readout(moves + context[:, None], z))
        side = state[:, :1].long()
        logits = scores.gather(2, side[:, None].expand(-1, scores.size(1), -1)).squeeze(2)
        value = net.value(context).gather(1, side).squeeze(1)
        return logits.masked_fill(~legal, -torch.inf), value, None, final[0]


def samples(path, exe, net, prefix):
    from native_replay import replay
    spec = json.loads(path.read_bytes())
    if (spec.get('mode') != 'policy' or any(spec.get(k) is not True for k in
            ('live_ice', 'subroutines', 'captions', 'run_history', 'forced_passes'))
            or spec.get('corp_text') or spec.get('access_links')):
        raise ValueError('Require compact 6-pass transcripts')
    examples, counts = {}, Counter()
    rng = torch.Generator().manual_seed(17)
    rows = voluntary = 0

    def observe(batch):
        nonlocal rows, voluntary
        inputs = batch_rows([np.frombuffer(x['row'], dtype='<i2') for x in batch], 'cpu', net.spec)
        _, board, options = inputs
        shape = bucket(len(batch), board.size(1), options.size(1), compact=True)
        counts[shape] += 1
        if shape is None:
            return
        validate(board, len(batch), prefix, net.design.num_embeddings - 1)
        rows += len(batch)
        voluntary += int((options[:, :, 1].count_nonzero(1) > 1).sum())
        if shape not in examples:
            history = torch.randn(len(batch), net.width, generator=rng)
            static = buffers((*inputs, history), shape)
            populate(static, (*inputs, history))
            examples[shape] = len(batch), static

    proof = replay(path, exe, observe=observe)
    if proof['games'] != proof['complete'] or not examples:
        raise ValueError('Require complete archived replay')
    return examples, counts, dict(proof=proof, covered=rows, voluntary=voluntary, fallback=counts[None])


def differences(expected, actual):
    result = {}
    for label, i in (('logits', 0), ('value', 1), ('history', 3)):
        x, y = expected[i], actual[i]
        masked = x.isneginf() if i == 0 else torch.zeros_like(x, dtype=torch.bool)
        if (not torch.equal(masked, y.isneginf()) or not x[~masked].isfinite().all()
                or not y[~masked].isfinite().all() or masked.all()):
            raise ValueError('Nonfinite outputs or changed legal mask')
        result[label] = float((x[~masked] - y[~masked]).abs().max())
    return result


def timed(call):
    start = perf_counter()
    call()
    return perf_counter() - start


@torch.inference_mode()
def benchmark(net, examples, counts, prefix, repeat, join):
    cache = RegistrationCache(net, prefix, join)
    refresh = median(timed(cache.refresh) for _ in range(5))
    costs = dict(dense=0., cached=refresh)
    shapes = []
    for shape, (lanes, inputs) in examples.items():
        calls = dict(dense=lambda: net(*inputs, compute_belief=False),
                     cached=lambda: cache(*inputs, lanes=lanes))
        error = differences(calls['dense'](), calls['cached']())
        times = {name: [] for name in calls}
        for i in range(repeat):
            for name in (calls if i % 2 == 0 else reversed(calls)):
                times[name].append(timed(calls[name]))
        per = {name: median(values) for name, values in times.items()}
        for name, seconds in per.items():
            costs[name] += counts[shape] * seconds
        shapes.append(dict(shape=shape, lanes=lanes, frames=counts[shape], seconds=per, max_abs=error))
    diff = {k: max(r['max_abs'][k] for r in shapes) for k in shapes[0]['max_abs']}
    return dict(shapes=shapes, refresh_s=refresh, estimated_seconds=costs, speedup=costs['dense']/costs['cached'],
                join=join, scratch_bytes=max(n*(b+a)*net.width*8 for n,b,a in examples) if join == 'out' else 0,
                extra_bytes=sum(x.nbytes for x in (cache.pieces, *cache.kv.values())),
                max_abs=diff, exact=not any(diff.values()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkpoint', type=Path, help='Trusted local compact 6-pass policy')
    parser.add_argument('transcript', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--prefix', type=int, default=24)
    parser.add_argument('--join', choices=('cat', 'out'), default='cat',
                        help='Concatenate K/V or write into one reusable table per timed shape')
    parser.add_argument('--repeat', type=int, default=4)
    args = parser.parse_args()
    if args.repeat < 2 or args.repeat % 2 or args.prefix <= 0:
        parser.error('Specify a positive prefix and even positive repeat count')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    spec = torch.load(args.checkpoint, map_location='cpu', weights_only=True, mmap=True)['schema']
    net, _ = load(args.checkpoint, spec, 'cpu')
    net.eval()
    examples, counts, report = samples(args.transcript, args.exe, net, args.prefix)
    report.update(benchmark(net, examples, counts, args.prefix, args.repeat, args.join))
    report.update(checkpoint=hashlib.sha256(args.checkpoint.read_bytes()).hexdigest(),
                  prefix=args.prefix, repeat=args.repeat, threads=torch.get_num_threads())
    print(json.dumps(report, allow_nan=False))
    if not report['exact']:
        raise SystemExit('Cache changed FP32 predictions')


if __name__ == '__main__':
    main()
