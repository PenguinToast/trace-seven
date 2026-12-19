"""E438. Fixed-input inference on authenticated compact-9 action tapes.

From game/ with CUDA hidden for the CPU test:
python -B bench/neural/actor_speed.py .neural/replays-e421/curve-a-0-0.json \
  --exe .neural/probe-e419-root/trace7-e420.exe --seed 541 \
  --checkpoint .neural/pilot-e398-1/.neural/curve-a/scratch.pt --frames 24

The full round is replayed against archived TS evidence. Time the first K
consecutive actor frames (0 for all), always starting with empty history.
CPU emulates compact graph sizes. Only the actor is timed, including packing
and synchronous score/history readback. The sampled answers are compared
across modes but never replace the archived actions driving the simulator.
--match-answers also requires agreement with the archived draws. This needs
the same parent, exact numeric policy seed and compatible inference precision.
--messages-only instead isolates delivery over all graph-eligible frames
with synthetic FP32 payloads and the original addresses. No training, no
changes to the worker. Use one disposable process per run.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import sys
from time import perf_counter
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_compact import HEADER, _CPU
from arena import _sample
from benchmark_prefill import prefill
from inference import RolloutGraphs, bucket
import link_reduce as links
from model import STATE, load
from native import manual_profile
from native_forward import Forward
from native_replay import replay


def inspect(host, n, b, a):
    """Check the host staging area before upload. No device-to-host guard.

    A null link sends zero to itself. Include that row in the group size.
    Extra graph padding can only introduce singleton self-writes.
    """
    width = STATE + b*32 + a*36
    if (min(n, b, a) < 1 or host.device.type != 'cpu' or host.dtype != torch.int16
            or host.shape != (n*(width+4),) or not host.is_contiguous()):
        raise ValueError('Invalid packed input')
    board = host.numpy()[4*n:].reshape(n, width)[:, STATE:STATE+b*32].reshape(n, b, 32)
    peaks, sends = [], 0
    for col in (20, 21):
        ids = board[:, :, col]
        row, slot = ids.nonzero()
        sends += len(row)
        targets = ids[row, slot].astype(np.int64) - 1
        if (np.any(targets < 0) or np.any(targets >= b) or
                not board[row, targets, 1].all() or not board[row, slot, 1].all()):
            raise ValueError('Invalid local actor link')
        if len(row):
            addr = row*b + targets
            counts = np.bincount(addr)
            peaks.append(int((counts[addr] + (ids[row, targets] == 0)).max()))
        else:
            peaks.append(1)
    return max(peaks), sends


def _cpu(x, dest):
    """Independent sparse CPU reference, in source order per channel."""
    out = torch.zeros_like(x, dtype=torch.float32).flatten(0, 1)
    for col in dest.unbind(2):
        rows, slots = col.nonzero(as_tuple=True)
        target = rows * x.size(1) + col[rows, slots] - 1
        out.index_add_(0, target, x[rows, slots].float())
        out = out.to(x.dtype).float()
    return out.view_as(x).to(x.dtype)


def _graphs(net):
    return RolloutGraphs(net, True, compact=True) if net.device.type == 'cuda' else _CPU(net)


class OrderedForward(Forward):
    """Cache ordinary and specialized captures separately. Never change a graph's shape."""
    def __init__(self, net, games):
        super().__init__(net, self.dispatch, games, optimized=True)
        self.stock, self.fast = _graphs(net), _graphs(net)
        self.ordered = False
        self.deliveries = 0
        self.stats = Counter()

    def _upload(self, host, n, b, a):
        start = perf_counter()
        peak, _ = inspect(host, n, b, a)
        self.stats['guard_s'] += perf_counter()-start
        self.ordered = peak < links.WIDE and bucket(n, b, a, compact=True) is not None
        self.stats['ordered' if self.ordered else 'ordinary'] += n
        return super()._upload(host, n, b, a)

    def members(self, pieces, board, offsets=None, prefix=0, link_bounds=None):
        if (offsets is not None or prefix or link_bounds is not None
                or board.size(1) > 256 or self.model.training or not torch.is_inference_mode_enabled()):
            raise ValueError('Expected ordinary eval-only actor graph')
        x = self.model.send(pieces)
        if x.size(-1) != 48 or x.dtype not in (torch.float32, torch.bfloat16):
            raise ValueError('Unsupported actor messages')
        dest = board[:, :, 20:22]
        self.deliveries += 1
        inbox = links._cuda(x, dest.contiguous(), False) if x.is_cuda else _cpu(x, dest)
        return self.model.local_norm(pieces + self.model.receive(inbox))

    def dispatch(self, state, board, actions, hidden):
        if (self.model.training or not torch.is_inference_mode_enabled()
                or not torch.are_deterministic_algorithms_enabled()
                or torch.is_deterministic_algorithms_warn_only_enabled()
                or board.dtype != torch.int32):
            raise ValueError('Expected strict deterministic inference')
        if not self.ordered:
            return self.stock(state, board, actions, hidden)
        # Already captured graphs replay their own operations without Python.
        if state.is_cuda and bucket(len(state), board.size(1), actions.size(1), compact=True) in self.fast.entries:
            return self.fast(state, board, actions, hidden)
        with patch.object(self.model, '_members', self.members):
            return self.fast(state, board, actions, hidden)


class Census(Forward):
    """Replay the identical packing and guard, without evaluating a network."""
    def __init__(self, net, games, messages=False):
        super().__init__(net, None, games, optimized=True)
        self.counts = Counter()
        self.generator = torch.Generator().manual_seed(438) if messages else None

    def _upload(self, host, n, b, a):
        start = perf_counter()
        peak, sends = inspect(host, n, b, a)
        self.counts['guard_s'] += perf_counter()-start
        key = bucket(n, b, a, compact=True)
        ordered = peak < links.WIDE and key is not None
        slots = key[0]*key[1] if key else n*b
        self.counts.update(frames=1, observations=n, slots=slots, sends=sends,
                           dynamic=n if key is None else 0, wide=n if peak >= links.WIDE else 0,
                           ordered=n if ordered else 0, ordered_slots=slots if ordered else 0)
        self.counts['peak'] = max(self.counts['peak'], peak)
        if ordered and self.generator is not None:
            self.compare(host, n, b, key)

    @torch.inference_mode()
    def compare(self, host, n, b, key):
        # Keep the original board strides and the graph's dummy lanes.
        board = torch.zeros(key[0], key[1], 32, dtype=torch.int32)
        board[:n, :b] = host[4*n:].view(n, -1)[:, STATE:STATE+32*b].reshape(n, b, 32)
        dest = board[:, :, 20:22]
        x = torch.randn(key[0], key[1], 48, generator=self.generator)
        paths = [('stock_s', links.ordinary), ('sparse_s', _cpu)]
        outputs = []
        for name, fn in paths if self.counts['frames'] % 2 else reversed(paths):
            start = perf_counter()
            outputs.append(fn(x, dest))
            self.counts[name] += perf_counter()-start
        links._same(*outputs, 'actor inbox')
        self.counts['checked_values'] += x.numel()


def capture(path, exe, net, games, limit, messages=False):
    census = Census(net, games, messages)
    frames = []

    def observe(batch):
        census._pack(batch, [2*x['i'] + int(x['side'] == 'runner') for x in batch])
        if not messages and (not limit or len(frames) < limit):
            frames.append(batch)

    audit = replay(path, exe, observe=observe)
    if (audit['complete'] != games or audit['rows'] != census.counts['observations']
            or audit['recovered'] or not census.counts['ordered']
            or (not messages and limit and len(frames) != limit)
            or (messages and census.counts['checked_values'] != 48*census.counts['ordered_slots'])):
        raise ValueError('Expected complete unrepaired, TS-verified actor replay')
    return frames, dict(audit=audit, layout=census.counts)


def archived(path, frames):
    """Hash the corresponding answer prefix in actual dispatch order."""
    choices = [iter(seq) for seq in json.loads(path.with_suffix('.choices.json').read_bytes())]
    digest = sha256()
    for batch in frames:
        digest.update(np.array([next(choices[item['i']]) for item in batch], dtype='<u4'))
    return digest.hexdigest()


@torch.inference_mode()
def trial(actor, frames, seed, schedule, mode):
    net = actor.model
    if (net.training or not net.linked or mode not in ('stock', 'links', 'no-prefill')
            or (mode == 'links') != isinstance(actor, OrderedForward)):
        raise ValueError('Wrong actor for this trial')
    cuda = net.device.type == 'cuda'
    graphs = (actor.stock, actor.fast) if mode == 'links' else (actor.graphs,)
    for graph in graphs:
        graph.fallback = 0
    if mode == 'links':
        actor.stats.clear()
    net._catalog = None
    actor._history.zero_()
    actor.upload_bytes = actor.pack_s = 0
    if cuda:
        torch.cuda.synchronize()
    outputs = []
    with prefill(False if mode == 'no-prefill' else None):
        start = perf_counter()
        for batch in frames:
            logits, value, hidden, _ = actor.step(batch, bf16=cuda)
            outputs.append(torch.cat((logits.float().log_softmax(-1), value[:, None], hidden), 1).cpu().numpy())
        wall = perf_counter()-start
    if any(getattr(g, 'oom', None) for g in graphs):
        raise ValueError('Unexpected actor graph OOM')
    if mode == 'links' and (not actor.deliveries or not actor.stats['ordered']
                           or actor.stats['ordered'] + actor.stats['ordinary'] != sum(map(len, frames))):
        raise ValueError('Missing delivery or incomplete actor coverage')
    behavior, answers = sha256(), sha256()
    generators = {}
    for batch, output in zip(frames, outputs, strict=True):
        lengths = np.array([HEADER.unpack_from(item['row'])[1] for item in batch])
        width = lengths.max()
        legal = np.arange(width) < lengths[:, None]
        scores = output[:, :width]
        if (not np.isfinite(output[:, width:]).all() or not np.isfinite(scores[legal]).all()
                or not np.isneginf(scores[~legal]).all()):
            raise ValueError('Invalid actor output')
        seats = [(item['i'], item['side']) for item in batch]
        for key in seats:
            if key not in generators:
                generators[key] = random.Random(json.dumps([seed, schedule, *key]))
        moves = np.array(_sample(scores, seats, generators), dtype='<u4')
        if (moves >= lengths).any():
            raise ValueError('Invalid actor sample')
        answers.update(moves)
        behavior.update(np.asarray(output.shape, dtype='<i8'))
        behavior.update(output)
    behavior.update(actor._history.cpu().numpy())
    evidence = dict(behavior=behavior.hexdigest(), answers=answers.hexdigest(),
                    upload=actor.upload_bytes, dynamic=sum(g.fallback for g in graphs))
    return dict(mode=mode, wall_s=wall, pack_s=actor.pack_s, evidence=evidence,
                **(actor.stats if mode == 'links' else {}))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('file', type=Path)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--checkpoint', type=Path, required=True, help='Trusted local compact-9 Scratch transfer')
    p.add_argument('--seed', type=int, required=True)
    p.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    p.add_argument('--frames', type=int, default=24, help='0 for complete timing after verification')
    p.add_argument('--repeat', type=int, default=2)
    p.add_argument('--messages-only', action='store_true', help='CPU only, one complete pass over the tape')
    p.add_argument('--match-answers', action='store_true', help='Require archived sample parity too')
    p.add_argument('--reverse', action='store_true', help='Reverse the initial order of timing arms')
    p.add_argument('--arms', nargs='+', choices=('links', 'no-prefill'), default=['links', 'no-prefill'])
    args = p.parse_args()
    if (args.frames < 0 or args.repeat < 1 or len(set(args.arms)) != len(args.arms)
            or (args.messages_only and (args.device != 'cpu' or args.match_answers))):
        p.error('Invalid repetition, frame limit or duplicate arm')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    schedule = json.loads(args.file.read_bytes())
    spec = torch.load(args.checkpoint, map_location='cpu', weights_only=True)['schema']
    # Use the original compact-9 flags even with the pinned E428 reader.
    profile = manual_profile(schedule['forced_passes'], **{k: schedule.get(k, False) for k in (
        'live_ice', 'subroutines', 'captions', 'run_history', 'corp_text', 'access_links', 'current_links')})
    net, state = load(args.checkpoint, spec, args.device)
    if (schedule.get('structured_runs', False) is not False or spec.get('profile') != profile
            or profile != 'manual-compact-9-pass' or net.width != 192
            or state['metadata'].get('teacher_free') is not True or net.relation is not None):
        raise ValueError('Expected compact-9 Scratch transfer')
    net.eval()
    games = schedule['games']
    frames, proof = capture(args.file, args.exe, net, games, args.frames, args.messages_only)
    if not args.messages_only:
        proof['archived_answers'] = archived(args.file, frames)
    print(json.dumps(dict(**proof, checkpoint=sha256(args.checkpoint.read_bytes()).hexdigest(),
                          device=args.device, frames=len(frames), observations=sum(map(len, frames)),
                          messages_only=args.messages_only)), flush=True)
    if args.messages_only:
        return
    actors = {mode: OrderedForward(net, games) if mode == 'links' else Forward(net, _graphs(net), games, optimized=True)
              for mode in ['stock', *args.arms]}
    expected = None
    for i in range(1+args.repeat):
        for mode in reversed(actors) if bool(i % 2) != args.reverse else actors:
            result = trial(actors[mode], frames, args.seed, schedule['seed'], mode)
            if expected is None:
                expected = result['evidence']
            if expected != result['evidence']:
                raise ValueError(f'Actor signature or ordered coverage mismatch in {mode} iteration {i}')
            if args.match_answers and expected['answers'] != proof['archived_answers']:
                raise ValueError('Different draws from the recorded policy')
            print(json.dumps(dict(iteration=i, **result)), flush=True)


if __name__ == '__main__':
    main()
