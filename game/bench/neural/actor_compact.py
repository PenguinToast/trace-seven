"""E265: one packed upload into a frozen actor. No training or simulator changes.

Replay the recorded moves, verifying every game before timing either arm.
--layout-only checks the actual int tensors, including every graph padding lane.
--games takes the first K complete games after verification (new batch shapes).
CPU emulates compact graph sizes in FP32. CUDA uses BF16, captures the unpack
and history gather in the graph and keeps history writes outside warmup.
Wall time includes one synchronous behavior readback per dispatch. Cache
setup, verification, hashing, sampling, and PPO are excluded. Logical traffic
includes one prefix upload per round, even on a warm repeat.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
from struct import Struct
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from inference import RolloutGraphs, bucket, buffers, populate
from model import load
from native_forward import Forward
from native_replay import replay


HEADER = Struct('<5h')
DESCRIPTOR = Struct('<6i8x')
ZERO = bytes(64)
GAP = bytes(32)


def seat(item):
    return 2 * item['i'] + {'corp': 0, 'runner': 1}[item['side']]


def registration(data):
    """Only the leading public list rows, without counters, links or labels."""
    count = HEADER.unpack_from(data)[0]
    rows = np.frombuffer(data, '<i2', count=count * 32, offset=104).reshape(count, 32)
    end = next((i for i, zone in enumerate(rows[:, 1]) if zone not in (1, 2)), count)
    part = rows[:end]
    if (not end or (part[:, 0] <= 0).any() or (part[:, 4] <= 0).any()
            or part[:, 2:4].any() or part[:, 5:].any()):
        raise ValueError('Expected canonical public registrations')
    return data[104:104 + end * 64]


class Packets:
    """Frozen per-seat lists and one reusable upload area, in 32-word tiles.

    Get registrations from each seat's first observed frame. Recheck its exact
    bytes before every reuse. No opposing seat history or targets enter a row.
    """
    def __init__(self, device, games, lists, capacities):
        self.device, self.games = device, games
        self.starts = {}
        self.base = 1  # tile zero is permanent padding
        for slot, data in lists.items():
            if not 0 <= slot < 2 * games or not data or len(data) % 64:
                raise ValueError('Invalid seat prefix')
            self.starts[slot] = self.base, data
            self.base += len(data) // 64
        # Two descriptors per tile, two state tiles, then exact live board
        # and menu. The last partial tile in each row is explicitly cleared.
        capacity = max(((n + 1)//2 + n * (2 + b + (a * 36 + 31)//32)
                        for n, b, a in capacities), default=1)
        self.pool = torch.empty((self.base + capacity, 32), dtype=torch.int16, device=device)
        raw = bytearray(ZERO + b''.join(lists.values()))
        self.pool[:self.base].copy_(torch.frombuffer(raw, dtype=torch.int16).view(-1, 32))
        self.setup_bytes = len(raw)
        self.host = torch.empty((capacity, 32), dtype=torch.int16, pin_memory=device.type == 'cuda')
        self.data = memoryview(self.host.numpy()).cast('B')
        self.upload_bytes = 0
        self.axes = {key: tuple(torch.arange(x, dtype=torch.int32, device=device)
                                for x in (2, key[1], (36*key[2]+31)//32)) for key in capacities}

    def stage(self, batch, size):
        """One transfer, no CPU padding of the graph-sized tensor."""
        lanes, boards, moves = size
        if not 0 < len(batch) <= lanes or size not in self.axes:
            raise ValueError('Incorrect packet capacity')
        cursor = (lanes + 1) // 2
        dst = self.data
        dst[:cursor*64] = bytes(cursor*64)
        used = set()
        for i, item in enumerate(batch):
            slot = seat(item)
            row = item['row']
            b, a, chosen, reward, side = HEADER.unpack_from(row)
            if (not 0 < b <= boards or not 0 < a <= moves or side != slot % 2
                    or chosen != -1 or reward or len(row) != 2*(52 + 33*b + 36*a)
                    or slot in used or slot not in self.starts):
                raise ValueError('Invalid packet seat or row')
            used.add(slot)
            base, prefix = self.starts[slot]
            k = len(prefix) // 64
            if b < k or not row.startswith(prefix, 104):
                raise ValueError('Changed seat registration')
            DESCRIPTOR.pack_into(dst, i*32, slot, base, k, self.base + cursor, b, a)
            at = cursor*64
            cursor += 2 + b - k + (a*36 + 31)//32
            src = memoryview(row)
            dst[at:at+96] = src[8:104]
            dst[at+96:at+128] = GAP
            end = cursor*64
            dst[end-64:end] = ZERO
            tail = 64*(b-k) + a*72
            dst[at+128:at+128+tail] = src[104+k*64:104+k*64+tail]
        self.pool[self.base:self.base+cursor].copy_(self.host[:cursor], non_blocking=True)
        self.upload_bytes += cursor*64

    def unpack(self, size, history):
        """Graph-capturable. All selected rows depend solely on this upload."""
        n, b, a = size
        meta = self.pool[self.base:self.base+(n+1)//2].view(torch.int32).view(-1, 8)[:n]
        slots, registration, length, start, count, moves = meta[:, :6].T.unsqueeze(-1)
        state_axis, board_axis, menu_axis = self.axes[size]
        tail = start + 2 - length
        ids = torch.cat((
            (start + state_axis).masked_fill(start == 0, 0),
            torch.where(board_axis < length, registration + board_axis,
                        tail + board_axis).masked_fill(board_axis >= count, 0),
            (tail + count + menu_axis).masked_fill(menu_axis * 32 >= moves * 36, 0),
        ), 1)
        live = self.pool.index_select(0, ids.flatten()).view(n, -1)
        end = 64 + b * 32
        state = live[:, :48].int()
        board = live[:, 64:end].int().view(n, b, 32)
        actions = live[:, end:end+a*36].int().view(n, a, 36)
        actions[:, 0, 1].masked_fill_(moves[:, 0] == 0, 1)
        # Read blank history for dummy lanes. Never scatter their outputs.
        index = slots.flatten().long()
        hidden = history.index_select(0, index).masked_fill(start == 0, 0)
        return (state, board, actions, hidden), index


class _CPU:
    def __init__(self, model):
        self.net = model
        self.entries = {}
        self.fallback = 0

    def __call__(self, state, board, actions, hidden):
        n, m = actions.shape[:2]
        key = bucket(n, board.size(1), m, compact=True)
        inputs = state, board, actions, hidden
        if key is None:
            self.fallback += 1
            return self.net(*inputs)
        self.entries[key] = True
        padded = buffers(inputs, key)
        populate(padded, inputs)
        logits, value, _, after = self.net(*padded)
        return logits[:n, :m], value[:n], None, after[:n].clone()


class _Captured(RolloutGraphs):
    def __init__(self, net, packets, history):
        super().__init__(net, True, compact=True)
        self.packets, self.history = packets, history

    def _forward(self, key, *, capture=False):
        return evaluate(self.net, self.packets, key, self.history)


def evaluate(net, packets, key, history):
    inputs, index = packets.unpack(key, history)
    logits, values, _, after = net(*inputs)
    return logits, values, inputs[-1], after, index


class Compact(Forward):
    def __init__(self, net, games, lists, capacities):
        super().__init__(net, None, games, optimized=True)
        self.packets = Packets(net.device, games, lists, capacities)
        self.replays = self.fallback = 0
        if net.device.type == 'cuda':
            self.captured = _Captured(net, self.packets, self._history)

    @torch.inference_mode()
    def step(self, batch, *, bf16):
        start = perf_counter()
        n = len(batch)
        b, a = map(max, zip(*(HEADER.unpack_from(x['row'])[:2] for x in batch)))
        key = bucket(n, b, a, compact=True)
        if key is None:
            self.fallback += 1
            return super().step(batch, bf16=bf16)
        self.packets.stage(batch, key)
        self.shape = n, b, a
        ready = perf_counter()
        self.pack_s += ready - start
        if self.model.device.type == 'cuda':
            graphs = self.captured
            if key not in graphs.entries:
                graphs.entries[key] = graphs._capture(key)
            _, graph, output = graphs.entries[key]
            graph.replay()
        else:
            output = evaluate(self.model, self.packets, key, self._history)
        logits, values, hidden, after, slots = output
        # Only the actual replay mutates history. The arena must consume the
        # result synchronously before the next reuse of these buffers.
        self._history.index_copy_(0, slots[:n], after[:n])
        self.replays += 1
        return logits[:n, :a], values[:n], hidden[:n], ready


def capture(file, exe, games):
    frames, lists, capacities = [], {}, set()

    def observe(batch):
        selected = [x for x in batch if x['i'] < games]
        if not selected:
            return
        for x in selected:
            key = seat(x)
            if key not in lists:
                lists[key] = registration(x['row'])
        b, a = map(max, zip(*(HEADER.unpack_from(x['row'])[:2] for x in selected)))
        size = bucket(len(selected), b, a, compact=True)
        if size:
            capacities.add(size)
        frames.append(selected)

    proof = replay(file, exe, observe=observe)
    if proof['complete'] != proof['games'] or not capacities or not 0 < games <= proof['games']:
        raise ValueError('Require complete archived replay and a nonempty compact batch')
    print(json.dumps(dict(replay=proof, selected_games=games, frames=len(frames),
                          selected_rows=sum(map(len, frames)), seats=len(lists),
                          registrations=sum(map(len, lists.values()))//64)), flush=True)
    return frames, lists, capacities


@torch.inference_mode()
def layout(net, frames, games, lists, capacities):
    """Check full restored graph buffers on CPU, including partial-lane zeros."""
    if net.device.type != 'cpu':
        raise ValueError('Layout check is CPU only')
    original = Forward(net, None, games, optimized=True)
    packets = Packets(net.device, games, lists, capacities)
    history = original._history
    history[:, 0] = torch.arange(len(history)) + 1
    covered = dynamic = fallback = 0
    packing = staging = unpacking = populating = 0.
    for batch in frames:
        slots = [seat(x) for x in batch]
        before = perf_counter()
        raw, ix = original._pack(batch, slots)
        packed = perf_counter()
        key = bucket(len(batch), raw[1].shape[1], raw[2].shape[1], compact=True)
        if key is None:
            dynamic += len(batch)
            fallback += len(batch)*(4 + sum(x[0].numel() for x in raw))*2
            continue
        packing += packed - before
        before = perf_counter()
        inputs = (*raw, history.index_select(0, ix))
        expected = buffers(inputs, key)
        populate(expected, inputs)
        populating += perf_counter() - before
        before = perf_counter()
        packets.stage(batch, key)
        mid = perf_counter()
        restored, slots = packets.unpack(key, history)
        unpacking += perf_counter() - mid
        staging += mid - before
        if (not torch.equal(ix, slots[:len(ix)]) or
                any(not torch.equal(x, y) for x, y in zip(restored, expected, strict=True))):
            raise ValueError('Packet changed a graph input')
        covered += len(batch)
    return dict(checked=covered, unchanged_dynamic=dynamic, stock_bytes=original.upload_bytes,
                compact_bytes=packets.setup_bytes+packets.upload_bytes+fallback,
                setup_bytes=packets.setup_bytes, stock_pack_s=packing, stock_populate_s=populating,
                packet_pack_s=staging, packet_unpack_s=unpacking)


@torch.inference_mode()
def trial(actor, batches):
    cuda = actor.model.device.type == 'cuda'
    actor._history.zero_()
    actor.pack_s = actor.upload_bytes = 0
    if cuda:
        torch.cuda.synchronize()
    saved = []
    start = perf_counter()
    for batch in batches:
        logits, value, hidden, _ = actor.step(batch, bf16=cuda)
        # Same per-frame readback as sampled PPO, including every pre-action
        # state for the behavior hash, even mid-block and on forced moves.
        out = torch.cat((logits.float().log_softmax(-1), value[:, None], hidden), dim=1)
        saved.append(out.cpu().numpy())
    elapsed = perf_counter() - start
    digest = hashlib.sha256()
    for batch, data in zip(batches, saved, strict=True):
        lengths = np.fromiter((HEADER.unpack_from(x['row'])[1] for x in batch), dtype=np.int32)
        menu = int(lengths.max())
        legal = np.arange(menu) < lengths[:, None]
        if (not np.isfinite(data[:, menu:]).all() or not np.isfinite(data[:, :menu][legal]).all()
                or not np.isneginf(data[:, :menu][~legal]).all()):
            raise ValueError('Invalid behavior record or legal mask')
        digest.update(np.asarray(data.shape, dtype='<i8'))
        digest.update(data)
    digest.update(actor._history.cpu().numpy())
    compact = isinstance(actor, Compact)
    upload = actor.upload_bytes
    if compact:
        upload += actor.packets.upload_bytes + actor.packets.setup_bytes
        actor.packets.upload_bytes = 0
        fallbacks = actor.fallback
        actor.fallback = 0
    else:
        fallbacks = actor.graphs.fallback
        actor.graphs.fallback = 0
        if getattr(actor.graphs, 'oom', None):
            raise ValueError('Stock graph ran out of memory')
    return dict(mode='compact' if compact else 'stock', digest=digest.hexdigest(),
                upload_bytes=upload, readback_bytes=sum(d.nbytes for d in saved),
                fallback=fallbacks, wall_s=elapsed, pack_s=actor.pack_s,
                rows_s=sum(map(len, saved))/elapsed)


def stock(net, games):
    graphs = RolloutGraphs(net, True, compact=True) if net.device.type == 'cuda' else _CPU(net)
    return Forward(net, graphs, games, optimized=True)


def run(args):
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    spec = torch.load(args.checkpoint, map_location='cpu', weights_only=True, mmap=True)['schema']
    schedule = json.loads(args.file.read_bytes())
    profile = 'manual-compact-6-pass'
    if (any(schedule.get(k) is not True for k in
            ('forced_passes', 'live_ice', 'subroutines', 'captions', 'run_history')) or
            any(schedule.get(k, False) is not False for k in ('corp_text', 'access_links', 'current_links')) or
            spec.get('profile') != profile or spec['version'] != 2 or
            spec['dimensions'] != dict(state=48, board=32, actions=36)):
        raise ValueError('Wrong checkpoint profile or dimensions')
    net, state = load(args.checkpoint, spec, args.device)
    net.eval()
    print(json.dumps(dict(checkpoint=hashlib.sha256(args.checkpoint.read_bytes()).hexdigest(),
                          teacher_free=state['metadata'].get('teacher_free'), profile=profile,
                          device=args.device, cuda_graphs=args.device == 'cuda')), flush=True)
    games = schedule['games'] if args.games is None else args.games
    frames, lists, capacities = capture(args.file, args.exe, games)
    if args.layout_only:
        print(json.dumps(layout(net, frames, games, lists, capacities)), flush=True)
        return
    before = perf_counter()
    actors = [stock(net, games), Compact(net, games, lists, capacities)]
    if args.device == 'cuda':
        torch.cuda.synchronize()
    print(json.dumps(dict(allocation_s=perf_counter()-before, setup_bytes=actors[1].packets.setup_bytes)))
    if args.reverse:
        actors.reverse()
    expected = None
    for index in range(1 + args.repeat):
        for actor in actors if index % 2 == 0 else reversed(actors):
            result = trial(actor, frames)
            signature = (result['digest'], result['readback_bytes'], result['fallback'])
            if expected is None:
                expected = signature
            elif signature != expected:
                raise ValueError('Changed output, pre-action history, final history or fallback')
            print(json.dumps(dict(iteration=index, **result)), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('file', type=Path)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--games', type=int)
    p.add_argument('--repeat', type=int, default=2, help='Additional warm comparisons after the cold pair')
    p.add_argument('--reverse', action='store_true', help='Start with compact instead of stock')
    p.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    p.add_argument('--layout-only', action='store_true')
    options = p.parse_args()
    if options.repeat < 0 or options.layout_only and options.device != 'cpu':
        p.error('Expected nonnegative repeat count and CPU for --layout-only')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    os.environ.setdefault('TRACE7_POLICY_THREADS', '1')
    run(options)
