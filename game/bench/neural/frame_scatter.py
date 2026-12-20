"""E733. Capture input widening, padding and history gather with the ordered actor.

Offline only. Run from game/ with the local E661 environment. Use --check
to verify scalar layouts, --arm a / b for fixed tapes or --read LOG on CPU.
No policy updates. The GPU lock is shared with the existing training jobs.
"""
import argparse
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import perf_counter
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_speed as speed
from actor_exchange import device_lock
from dual_report import require
from inference import RolloutGraphs, bucket
from local_delivery import ordered
from model import STATE, state_width
from native_forward import _SEAT

ROOT = Path('.neural')
EXE = ROOT/'phase-e556/trace7-sim.exe'
E661 = {
    'a': ('abb502d0a856f26763d55f43f996ce85055b3567ed97957e3919f51a8f5d2c79',
          '2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014', 967),
    'b': ('209b1c805f52de29ab93eea3bbffdf39243a933f2f0956a051a1e6a7b273e05c',
          '270f3d180f0bf27e6dba90b1f92fe7966660c5dbb330508b40f7f335ecfcc2bb', 971),
}
# One thread per output scalar. Packet and history are private to one
# rollout. The three high words of the first int64 slot carry the shape.
# Only the host can set slot addresses. Dummy lanes never read history.
SCATTER = r"""
extern "C" __global__ void scatter_frame(const short* raw, const float* history,
    int* states, int* boards, int* actions, float* hidden, long long* index,
    int board_cap, int action_cap) {
    int i = blockIdx.y, k = blockIdx.x * blockDim.x + threadIdx.x;
    int n = raw[1], b = raw[2] * 32, a = raw[3] * 36;
    int base = 4*n + i*(48+b+a);
    bool live = i < n;
    int slot = live ? (int)raw[4*i] : 0;
    if (k == 0) index[i] = slot;
    if (k < 192) hidden[i*192+k] = live ? history[slot*192+k] : 0.0f;
    if (k < 48) states[48*i+k] = live ? raw[base+k] : 0;
    if (k < board_cap) boards[board_cap*i+k] = live && k < b ? raw[base+48+k] : 0;
    if (k < action_cap)
        actions[action_cap*i+k] = live && k < a ? raw[base+48+b+k] : (!live && k == 1);
}
"""


@lru_cache(maxsize=1)
def kernel(device):
    require(torch.__version__ == '2.9.1+cu130' and torch.cuda.get_device_capability(device) == (8, 9),
            'Expected the local E661 stack')
    with torch.cuda.device(device):
        return torch.cuda._compile_kernel(SCATTER, 'scatter_frame')


def address(batch, games):
    slots = [2*x['i'] + _SEAT[x['side']] for x in batch]
    require(slots and 0 < games <= 16384 and min(slots) >= 0 and max(slots) < 2*games
            and len(set(slots)) == len(slots), 'Invalid game seat')
    return slots


class Layout:
    def __init__(self, key, history):
        n, b, a = key
        require(STATE == 48 and history.ndim == 2 and history.size(1) == 192
                and history.dtype == torch.float32 and history.is_cuda and history.is_contiguous()
                and 1 <= n <= 384 and (b, a) in ((160, 32), (192, 64)), 'Unsupported compact layout')
        self.history, self.key = history, key
        def buf(*size, dtype=torch.int32):
            return torch.empty(*size, dtype=dtype, device=history.device)
        self.packet = buf(n*(4+48+32*b+36*a), dtype=torch.int16)
        self.static = (buf(n, 48), buf(n, b, 32), buf(n, a, 36), buf(n, 192, dtype=torch.float32))
        self.index = buf(n, dtype=torch.int64)
        self.launch = kernel(history.device)

    def upload(self, host, n, b, a):
        # _pack has just stored the validated int64 indices. The next call
        # overwrites the prefix, after the caller's blocking readback.
        require(bucket(n, b, a, compact=True) == self.key and b >= 1 and a >= 1
                and host.numel() == n*(4+48+b*32+a*36) and host.dtype == torch.int16
                and host.is_contiguous() and host.is_pinned(), 'Invalid packed frame')
        host.numpy()[1:4] = n, b, a
        self.packet[:host.numel()].copy_(host, non_blocking=True)

    def scatter(self):
        n, b, a = self.key
        self.launch(grid=((32*b+255)//256, n, 1), block=(256, 1, 1),
                    args=[self.packet, self.history, *self.static, self.index, 32*b, 36*a])


class Captured(RolloutGraphs):
    def __init__(self, net, layout):
        super().__init__(net, True, compact=True)
        self.layout = layout
        self.graph = None

    def _forward(self, inputs, *, capture=False):
        # Neither warmup nor capture writes recurrent state. Only the live
        # replay below advances the corresponding game and seat.
        self.layout.scatter()
        return super()._forward(inputs, capture=capture)

    def launch(self, actor, n, a):
        if self.graph is None:
            with patch.object(actor.model, '_members', actor.members):
                _, self.graph, self.output = self._capture(self.layout.static)
        self.graph.replay()
        logits, values, _, after = self.output
        self.layout.history.index_copy_(0, self.layout.index[:n], after[:n])
        return logits[:n, :a], values[:n], self.layout.static[-1][:n]


class ScatterActor(speed.OrderedForward):
    """Use the stock ordered path for large frames and every fallback."""
    layout_type = Layout

    def __init__(self, net, games, limit):
        super().__init__(net, games)
        require(net.spec['dimensions'] == dict(state=48, board=32, actions=36)
                and state_width(net) == 192 and limit in (16, 32, 64, 384), 'Unsupported actor')
        self.limit, self.tails = limit, {}

    def _upload(self, host, n, b, a):
        if n > self.limit:
            return super()._upload(host, n, b, a)
        return host, b, a

    @torch.inference_mode()
    def step(self, batch, *, bf16):
        n = len(batch)
        if n > self.limit:
            return super().step(batch, bf16=bf16)
        start = perf_counter()
        require(bf16 and not self.model.training and torch.are_deterministic_algorithms_enabled()
                and not torch.is_deterministic_algorithms_warn_only_enabled(), 'Unexpected inference')
        host, b, a = self._pack(batch, address(batch, self.games))
        key = bucket(n, b, a, compact=True)
        check_start = perf_counter()
        peak, _ = speed.inspect(host, n, b, a)
        self.stats['guard_s'] += perf_counter()-check_start
        if key is None or peak >= speed.links.WIDE:
            # Return to the original guard and dynamic handling, unmodified.
            with patch.object(self, '_upload', super()._upload):
                return super().step(batch, bf16=bf16)
        self.shape, self.ordered = (n, b, a), True
        if key not in self.tails:
            self.tails[key] = Captured(self.model, self.layout_type(key, self._history))
        entry = self.tails[key]
        entry.layout.upload(host, n, b, a)
        self.upload_bytes += host.numel()*2
        self.stats['ordered'] += n
        self.stats['tail_calls'] += 1
        self.stats['tail_rows'] += n
        ready = perf_counter()
        self.pack_s += ready-start
        return (*entry.launch(self, n, a), ready)


def layouts(key):
    cap, max_b, max_a = key
    small = next(n for n in range(1, cap+1) if bucket(n, max_b-3, 1, compact=True) == key)
    return ((cap, max_b, max_a), (small, max_b-3, 1), (cap, max_b, max_a-1))


@torch.inference_mode()
def check():
    gen = torch.Generator().manual_seed(733)
    history = torch.randn(864, 192, generator=gen).cuda()
    expected_history = history.cpu()
    checked = 0
    for key in ((1, 160, 32), (4, 160, 32), (8, 160, 32), (16, 160, 32), (16, 192, 64), (64, 160, 32),
                (384, 160, 32), (384, 192, 64)):
        layout = Layout(key, history)
        cap, max_b, max_a = key
        for n, b, a in layouts(key):
            raw = torch.randint(-32768, 32768, (n*(4+48+b*32+a*36),), dtype=torch.int16,
                                pin_memory=True, generator=gen)
            ids = torch.randperm(864, generator=gen)[:n]
            raw[:4*n].view(torch.int64).copy_(ids)
            layout.upload(raw, n, b, a)
            layout.scatter()
            states, board, moves, hidden = [t.cpu() for t in layout.static]
            reference = raw[4*n:].view(n, -1).int()
            require(torch.equal(states[:n], reference[:, :48])
                    and torch.equal(board[:n, :b].flatten(1), reference[:, 48:48+b*32])
                    and torch.equal(moves[:n, :a].flatten(1), reference[:, 48+b*32:])
                    and torch.equal(hidden[:n], expected_history[ids]) and torch.equal(layout.index.cpu()[:n], ids)
                    and not board[n:].any() and not board[:, b:].any() and not moves[:, a:].any()
                    and not hidden[n:].any() and (moves[n:, 0, 1] == 1).all()
                    and moves[n:].count_nonzero() == cap-n, 'Frame scatter mismatch')
            checked += sum(t.numel() for t in layout.static)
    return checked


def timed(actor, frames, seed, schedule):
    # E661 timing includes the blocking copy. Consecutive start stamps
    # apportion that same wall clock, including the following readback.
    starts = []
    original = actor.step

    def step(batch, **kwargs):
        starts.append(perf_counter())
        return original(batch, **kwargs)

    with patch.object(actor, 'step', step):
        result = speed.trial(actor, frames, seed, schedule, 'links')
    sizes = np.array(list(map(len, frames)))
    elapsed = np.diff(np.r_[starts, starts[0]+result['wall_s']])
    require(len(elapsed) == len(sizes) and (elapsed > 0).all(), 'Incomplete frame times')
    result['bands'] = {str(hi): dict(calls=int(mask.sum()), rows=int(sizes[mask].sum()),
                                    seconds=float(elapsed[mask].sum()))
                       for lo, hi in ((0, 4), (4, 16), (16, 64), (64, 384))
                       if (mask := (sizes > lo) & (sizes <= hi)).any()}
    return result


def inputs(arm):
    behavior, pin, seed = E661[arm]
    path = ROOT/'stretch-e657/graph'/(arm+'-graph')/'0000.json'
    weights = ROOT/'choice-e570'/(arm+'.pt')
    schedule = json.loads(path.read_bytes())
    require(sha256(weights.read_bytes()).hexdigest() == pin
            and sha256(EXE.read_bytes()).hexdigest() == '88b381ff711e6a88dfacf3a11562988a3fa7cb8c2ad02ddfa6ec6b8bca6a7191'
            and schedule['seed'] == 'fresh-657-'+arm+'/0/0' and schedule['games'] == 432
            and schedule['parallel'] == 384, 'Wrong E661 tape')
    return path, weights, behavior, seed, schedule


def benchmark(arm, limit, repeat):
    path, weights, behavior, seed, schedule = inputs(arm)
    spec = torch.load(weights, map_location='cpu', weights_only=True)['schema']
    net, state = speed.load(weights, spec, 'cuda')
    net.eval()
    require(spec.get('profile') == 'manual-compact-9-pass' and state['metadata'].get('teacher_free') is True
            and net.width == 192 and net.relation is None, 'Expected E661 model')
    frames, proof = speed.capture(path, EXE, net, 432, 0)
    answers = speed.archived(path, frames)
    actors = dict(reference=speed.OrderedForward(net, 432), captured=ScatterActor(net, 432, limit))
    results, evidence = [], None
    for i in range(1+repeat):
        # Warm AB then BA on one tape, BA then AB on the other.
        for name in (reversed(actors) if bool(i % 2) != (arm == 'a') else actors):
            row = timed(actors[name], frames, seed, schedule['seed'])
            evidence = evidence or row['evidence']
            require(row['evidence'] == evidence and evidence['answers'] == answers and evidence['behavior'] == behavior
                    and evidence['dynamic'] == 0 and row['ordered'] == proof['layout']['observations'],
                    'Changed E661 trajectory or actor coverage')
            if name == 'captured':
                require(row['tail_calls'] == sum(len(batch) <= limit for batch in frames), 'Missing optimized frames')
            results.append(dict(implementation=name, iteration=i, **row))
            print(json.dumps(dict(arm=arm, **results[-1]), allow_nan=False), flush=True)
    return results


def summarize(rows):
    """Accept only a complete, alternating cold pair and balanced warm pairs."""
    methods = ('reference', 'captured')
    require(rows and len(rows) >= 6 and len(rows) % 4 == 2, 'Missing balanced warm pairs')
    arm = rows[0]['arm']
    sizes = lambda r: {k: (v['calls'], v['rows']) for k, v in r['bands'].items()}
    shapes = sizes(rows[0])
    evidence = rows[0]['evidence']
    require(evidence['behavior'] == E661[arm][0] and evidence['dynamic'] == 0, 'Different actor output')
    for j, r in enumerate(rows):
        i = j//2
        first = bool(i % 2) == (arm == 'a')
        require(r['arm'] == arm and r['evidence'] == evidence and sizes(r) == shapes
                and r['ordered'] == sum(n for _, n in shapes.values()), 'Different replay coverage')
        require(r['iteration'] == i and r['implementation'] == methods[j % 2 if first else 1-j % 2],
                'Incorrect crossover order')
        require(all(v['seconds'] > 0 for v in r['bands'].values())
                and abs(sum(v['seconds'] for v in r['bands'].values())-r['wall_s']) < 1e-6,
                'Missing frame time')
    warm = [[r for r in rows[2:] if r['implementation'] == k] for k in methods]

    def compare(value):
        ref, captured = [sum(map(value, m))/len(m) for m in warm]
        return dict(reference=ref, captured=captured, saved=1-captured/ref)

    return dict(warm=compare(lambda r: r['wall_s']), repeats=len(warm[0]), evidence=evidence,
                cold={r['implementation']: r['wall_s'] for r in rows[:2]},
                bands={k: dict(calls=c, rows=n, **compare(lambda r: r['bands'][k]['seconds']))
                       for k, (c, n) in shapes.items()})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--arm', choices=['a', 'b', 'both'])
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--read', type=Path)
    parser.add_argument('--limit', type=int, default=384, choices=(16, 32, 64, 384))
    parser.add_argument('--repeat', type=int, default=2)
    args = parser.parse_args()
    if args.read:
        rows = [json.loads(s) for s in args.read.read_text(encoding='utf-8-sig').splitlines() if s.startswith('{')]
        require(rows and rows[0]['checked'] > 0 and len(rows) > 1, 'Missing scalar or actor checks')
        groups = {k: summarize([r for r in rows[1:] if r['arm'] == k]) for k in sorted({r['arm'] for r in rows[1:]})}
        print(json.dumps(dict(rows[0], arms=groups), allow_nan=False))
        sys.exit()
    require(args.repeat >= 2 and args.repeat % 2 == 0, 'Use balanced warm pairs')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    with device_lock(), ordered():
        print(json.dumps(dict(checked=check(), limit=args.limit)), flush=True)
        if args.arm:
            for label in ('ab' if args.arm == 'both' else args.arm):
                benchmark(label, args.limit, args.repeat)
                torch.cuda.empty_cache()
