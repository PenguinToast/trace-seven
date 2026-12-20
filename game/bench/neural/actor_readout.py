"""Fixed-size policy readout for the ordered compact actor only.

Eager fallback keeps every legal action on unusually large menus. CUDA
capture uses a fixed-size index built from the current validity mask.
The policy, registration, hidden-state and referee layouts are unchanged.
"""
from collections import Counter
from pathlib import Path
import sys
from time import perf_counter
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_speed import OrderedForward
from actor_compact import HEADER, _CPU
from inference import RolloutGraphs, bucket


def capacity(key):
    """A cap across the entire frame. Individual menus can use any width."""
    n, _, a = key
    return n * (a if n <= 16 else min(a, 8))


def order(legal, limit):
    """Put all valid rows first and fill any spare slots with unique padding."""
    flat = legal.flatten()
    if legal.dtype != torch.bool or legal.ndim != 2 or not 0 < limit <= flat.numel():
        raise ValueError('Invalid fixed readout')
    # Positions within the live and pad partitions are both unique. This
    # avoids a variable-size nonzero and repeated writes to a dummy index.
    rank = flat.cumsum(0)
    torch._assert_async(rank[-1] <= limit, 'Overflow in the fixed layout')
    ids = torch.arange(len(flat), device=legal.device)
    destination = torch.where(flat, rank - 1, ids - rank + rank[-1])
    return torch.empty_like(ids).scatter_(0, destination, ids)[:limit]


def readout(net, state, board, actions, hidden):
    if net.training or not torch.is_inference_mode_enabled():
        raise ValueError('The fixed layout requires inference')
    n, a = actions.shape[:2]
    limit = capacity((n, board.size(1), a))
    layout = None if limit == n*a else (order(actions[:, :, 1] != 0, limit), None)
    return net(state, board, actions, hidden, readout_layout=layout)


class Graphs(RolloutGraphs):
    def _forward(self, inputs, *, capture=False):
        if not capture:
            return self.net(*inputs)
        return readout(self.net, *inputs)


class CompactReadout(OrderedForward):
    """Match an ordered actor's masks and graph shapes, including overflow."""

    def __init__(self, net, games):
        super().__init__(net, games)
        if net.spec.get('profile') != 'manual-compact-9-pass':
            raise ValueError('Expected a compact 9 actor')
        self.fast = Graphs(net, True, compact=True) if net.device.type == 'cuda' else _CPU(
            lambda *inputs: readout(net, *inputs))
        self.coverage = Counter()

    def step(self, batch, *, bf16):
        if self.model.device.type == 'cuda' and not bf16:
            raise ValueError('Captured and eager CUDA frames require BF16')
        return super().step(batch, bf16=bf16)

    def _pack(self, batch, slots):
        self.moves = sum(HEADER.unpack_from(x['row'])[1] for x in batch)
        return super()._pack(batch, slots)

    def dispatch(self, state, board, actions, hidden):
        # OrderedForward also checks the link writer bound, determinism
        # and dynamic fallbacks. Count one synthetic valid slot per pad lane.
        n, width = actions.shape[:2]
        shape = bucket(n, board.size(1), width, compact=True)
        if self.ordered and shape is not None:
            limit = capacity(shape)
            full = shape[0]*shape[2]
            self.coverage['total'] += full
            if self.moves + shape[0] - n > limit:
                self.coverage['overflow'] += 1
                self.coverage['computed'] += full
                # The eager adapter pads to the original dimensions on either
                # device. A fresh one per overflow keeps its entry log from
                # being mistaken for captured CUDA graphs on a later call.
                with patch.object(self, 'fast', _CPU(self.model)):
                    return super().dispatch(state, board, actions, hidden)
            before = self.fast.fallback
            out = super().dispatch(state, board, actions, hidden)
            if self.fast.fallback != before:
                # Failed capture executes the unpadded dense model. Its cache
                # may permanently bypass this key after a CUDA allocation error.
                self.coverage['eager'] += 1
                self.coverage['computed'] += n*width
            else:
                self.coverage['packed'] += int(limit < full)
                self.coverage['computed'] += limit
            return out
        return super().dispatch(state, board, actions, hidden)


def replay_pair(path, exe, checkpoint, stride):
    import numpy as np
    from hashlib import sha256
    from io import BytesIO
    import json
    from model import load
    from native_replay import replay
    from native import manual_profile, manual_features
    from merge_queries import errors, require
    from span_parents import PARENTS
    raw = checkpoint.read_bytes()
    pin = sha256(raw).hexdigest()
    require(pin in {p['checkpoint'] for p in PARENTS.values()}, 'Expected E475 standard policy')
    spec = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')['schema']
    net, _ = load(BytesIO(raw), spec, 'cpu')
    net.eval().requires_grad_(False)
    source = json.loads(path.read_bytes())
    require(source['games'] == len(source['pairs']) == 432 and source['parallel'] == 384
            and manual_profile(source['forced_passes'], **manual_features(source)) == spec['profile']
            and 1 <= stride <= 26, 'Expected compact 9 with enough histories to exercise packing')
    hashes = json.loads(path.with_suffix('.ready.json').read_bytes())['files']
    for suffix in ('.json', '.choices.json', '.audit.json'):
        require(sha256(path.with_suffix(suffix).read_bytes()).hexdigest() == hashes[suffix], 'Changed workload')
    actors = [OrderedForward(net, 432), CompactReadout(net, 432)]
    seconds = [0., 0.]
    measures = []
    hidden = 0.

    def observe(frame):
        nonlocal hidden
        batch = [x for x in frame if x['i'] < 430 and x['i'] % stride == 0]
        if not batch:
            return
        result = [None, None]
        for i in ((0, 1) if len(measures) % 2 else (1, 0)):
            start = perf_counter()
            logits, value, *_ = actors[i].step(batch, bf16=False)
            seconds[i] += perf_counter()-start
            result[i] = logits.numpy(), value.numpy()
        difference = float((actors[0]._history-actors[1]._history).abs().max())
        require(np.isfinite(difference), 'Nonfinite actor memory')
        hidden = max(hidden, difference)
        counts = [HEADER.unpack_from(x['row'])[1] for x in batch]
        measures.append(errors(*result, counts))

    proof = replay(path, exe, observe=observe)
    require(proof['complete'] == 432 and actors[1].coverage['packed'] > 0, 'Incomplete or unexercised replay')
    data = np.concatenate(measures)
    require(np.isfinite(data).all() and hidden <= 1e-4 and data[:, 1].max() <= 1e-4
            and data[:, 3].max() <= 1e-8, 'Exceeded the FP32 replay tolerance')
    return dict(proof=proof, checkpoint=pin, binary=sha256(exe.read_bytes()).hexdigest(),
                stride=stride, games=len(range(0, 430, stride)), rows=len(data), frames=len(measures),
                flips=int(data[:, 2].sum()), max_tv=float(data[:, 1].max()), max_hidden=hidden,
                max_value=float(data[:, 3].max()**.5), coverage=actors[1].coverage, cpu_s=seconds)


if __name__ == '__main__':
    import argparse
    import json
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('path', type=Path)
    p.add_argument('exe', type=Path)
    p.add_argument('checkpoint', type=Path)
    p.add_argument('--stride', type=int, default=8)
    args = p.parse_args()
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    with torch.inference_mode():
        print(json.dumps(replay_pair(**vars(args)), allow_nan=False))
