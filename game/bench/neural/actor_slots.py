"""E272. Skip padded pointwise projections on a frozen inference graph.

Use E265's verified replay, stock upload and behavioral readback. One small
capacity per graph size, measured across *all* lanes. Never shorten a menu.
Keep the original query/key axes, masks, positions, history and fallback.
Only CUDA uses actual graphs. CPU emulates their padding in FP32.
"""
import argparse
from collections import Counter
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_compact import HEADER, _CPU, capture, stock, trial
from inference import RolloutGraphs, bucket
from model import load
from native_forward import Forward


READOUT, SOURCE = 8, 104
MODES = ('readout', 'kv', 'both')


def route(batch, mode):
    """Bound true support by the wire counts and dummy graph actions.

    This uses no future frames, labels or device readback. Keep the stock
    graph for a large total and stock dynamic execution outside graph caps.
    """
    if mode not in MODES:
        raise ValueError('Unknown projection mode')
    boards, menus = zip(*(HEADER.unpack_from(x['row'])[:2] for x in batch))
    b, a = max(boards), max(menus)
    n = len(batch)
    key = bucket(n, b, a, compact=True)
    if key is None:
        return None, False
    lanes = key[0]
    legal = sum(menus) + lanes - n
    # Avoid tiny GEMMs on the thin tail. CPU reduction order can change
    # there even with deterministic execution enabled.
    fits = (lanes >= 16 and (mode == 'kv' or legal <= lanes * READOUT)
            and (mode == 'readout' or legal + sum(boards) <= lanes * SOURCE))
    return key, fits


def volume(batches, mode):
    out = Counter()
    for batch in batches:
        key, fits = route(batch, mode)
        boards, menus = zip(*(HEADER.unpack_from(x['row'])[:2] for x in batch))
        n, b, a = key or (len(batch), max(boards), max(menus))
        out.update(rows=len(batch), projected_rows=len(batch) * fits,
                   live_actions=sum(menus), live_sources=sum(menus) + sum(boards),
                   stock_readout=n*a, stock_kv=n*(b+a),
                   readout=n*READOUT if fits and mode != 'kv' else n*a,
                   kv=n*SOURCE if fits and mode != 'readout' else n*(b+a),
                   stock_graphs=int(key is not None and not fits), dynamic=int(key is None))
    return dict(out)


def slots(mask, width):
    # Fixed output shape even when the number of live rows varies during
    # graph replay. Distinct surplus indices point only at masked padding.
    return torch.topk(mask.flatten().float(), len(mask)*width, sorted=False).indices


def compact(hooks, layers, valid, width):
    index = slots(valid, width)

    def gather(module, args):
        return args[0].flatten(0, 1).index_select(0, index)

    def restore(module, args, rows):
        dense = rows.new_zeros((valid.numel(), rows.size(-1)))
        return dense.index_copy_(0, index, rows).view(*valid.shape, -1)

    for layer in layers:
        hooks.enter_context(layer.register_forward_pre_hook(gather))
        hooks.enter_context(layer.register_forward_hook(restore))


class Projections:
    """Temporary hooks on the board-reading key/value layers and final FF.

    Restore the original padded shapes *before* attention. No truncation,
    no reuse across seats, and no reduction with a different sum order.
    """
    def __init__(self, net, mode):
        self.net, self.mode, self.device = net, mode, net.device

    @property
    def _catalog(self):
        return self.net._catalog

    @_catalog.setter
    def _catalog(self, value):
        self.net._catalog = value

    def __call__(self, state, board, actions, hidden):
        if self.net.training or not torch.is_inference_mode_enabled():
            raise ValueError('Projection packing requires a frozen actor')
        legal = actions[:, :, 1] != 0
        with ExitStack() as hooks:
            if self.mode != 'kv':
                # Keep the very narrow policy head dense. Packing its
                # two-column output changes FP32 reduction order on CPU.
                compact(hooks, [self.net.readout.ff], legal, READOUT)
            if self.mode != 'readout':
                valid = torch.cat((board[:, :, 1] != 0, legal), 1)
                compact(hooks, [self.net.blocks[i].kv for i in self.net._board_reads], valid, SOURCE)
            return self.net(state, board, actions, hidden)


class Router:
    def __init__(self, net, mode):
        def graph(model):
            if net.device.type == 'cuda':
                return RolloutGraphs(model, True, compact=True)
            return _CPU(model)

        self.normal = graph(net)
        self.packed = graph(Projections(net, mode))
        self.mode = mode
        self.selected = False
        self.fallback = 0

    def __call__(self, state, board, actions, hidden):
        graph = self.packed if self.selected else self.normal
        before = graph.fallback
        output = graph(state, board, actions, hidden)
        if getattr(graph, 'oom', None):
            raise RuntimeError('Graph OOM invalidates projection timing')
        self.fallback += graph.fallback - before
        return output


class Projected(Forward):
    def __init__(self, net, games, mode):
        super().__init__(net, Router(net, mode), games, optimized=True)

    def _pack(self, batch, slots):
        _, self.graphs.selected = route(batch, self.graphs.mode)
        return super()._pack(batch, slots)


def sample_shapes(frames):
    """Shape smoke only. Skipped frames do not advance recurrent histories."""
    seen = set()
    for batch in frames:
        key = tuple(route(batch, m) for m in MODES)
        if key not in seen:
            seen.add(key)
            yield batch


def run(args):
    torch.set_num_threads(args.threads)
    torch.use_deterministic_algorithms(True)
    spec = torch.load(args.checkpoint, map_location='cpu', weights_only=True, mmap=True)['schema']
    schedule = json.loads(args.file.read_bytes())
    if (any(schedule.get(k) is not True for k in
            ('forced_passes', 'live_ice', 'subroutines', 'captions', 'run_history')) or
            any(schedule.get(k, False) is not False for k in ('corp_text', 'access_links', 'current_links')) or
            spec.get('profile') != 'manual-compact-6-pass' or spec['version'] != 2 or
            spec['dimensions'] != dict(state=48, board=32, actions=36)):
        raise ValueError('Require matched v6-pass recording and checkpoint')
    games = schedule['games'] if args.games is None else args.games
    frames, _, _ = capture(args.file, args.exe, games)
    if args.shapes:
        frames = list(sample_shapes(frames))
    print(json.dumps(dict(checkpoint=hashlib.sha256(args.checkpoint.read_bytes()).hexdigest(),
                          device=args.device, shapes_only=args.shapes, frames=len(frames),
                          volumes={mode: volume(frames, mode) for mode in args.arms})), flush=True)
    if args.count_only:
        return
    net, _ = load(args.checkpoint, spec, args.device)
    net.eval()
    actors = [('stock', stock(net, games))]
    actors.extend((m, Projected(net, games, m)) for m in args.arms)
    expected = None
    for i in range(args.repeat + 1):
        for mode, actor in reversed(actors) if (i + args.reverse) % 2 else actors:
            record = trial(actor, frames)
            record['mode'] = mode
            sig = tuple(record[k] for k in ('digest', 'upload_bytes', 'readback_bytes', 'fallback'))
            if expected is not None and expected != sig:
                raise ValueError(f'Behavior, history, transfer or fallback changed for {mode}')
            expected = sig
            print(json.dumps(dict(iteration=i, **record)), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('file', type=Path)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    p.add_argument('--threads', type=int, default=1)
    p.add_argument('--games', type=int, help='Keep first K games, changing batch shapes')
    p.add_argument('--shapes', action='store_true', help='First batch per routing shape only')
    p.add_argument('--count-only', action='store_true', help='Measure volumes without neural inference')
    p.add_argument('--arms', nargs='+', choices=MODES, default=['both'])
    p.add_argument('--repeat', type=int, default=2)
    p.add_argument('--reverse', action='store_true')
    args = p.parse_args()
    if args.repeat < 0 or args.threads <= 0 or len(set(args.arms)) != len(args.arms):
        p.error('Require nonnegative repeats, positive thread count, distinct arms')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    os.environ.setdefault('TRACE7_POLICY_THREADS', '1')
    run(args)
