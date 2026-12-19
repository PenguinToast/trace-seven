"""E324 CPU-only recording and staging replay. No policy, optimizer or device transfer.

Use page_bench.py ROUND.json --exe EXE --repeat 2. Recheck the archived
actions and wire digests once, then time both storage layouts on those
same frames. Simulated pre-action quantities are shared by both arms.
"""
import argparse
import gc
import hashlib
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter
from types import SimpleNamespace

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _record
from learning import batches
from native import COMPACT, _prepare_credit
from native_forward import Forward
from native_replay import replay
from resident import Resident
from wire import words

SPEC = dict(version=2, dimensions=dict(board=32, actions=36))
LENGTH = 16


class Pages:
    """One bounded CPU arena, wide enough for one round with alignment gaps.

    The native driver has already validated widths, unused labels and seats.
    The menu starts on an lcm(32, 36) boundary. Consequently the board
    immediately preceding it starts on a 32-word boundary too. Two flat
    views of one allocation suffice for the unmodified Resident gather.
    """
    def __init__(self, capacity):
        self.data = np.zeros(capacity, dtype='<i2')
        self.buf = memoryview(self.data).cast('B')
        self.next = 36  # index zero in either view is padding
        self.offsets = {}

    def append(self, data):
        b, a, picked, reward, side = COMPACT.unpack_from(data)
        n = 52 + 33*b + 36*a
        if (len(data) != 2*n or min(b, a) < 1 or picked != -1 or reward or side not in (0, 1)
                or not data.endswith(b'\xff\xff' * b)):
            raise ValueError('Invalid native observation')
        start = self.next + (-(self.next + 52 + 32*b)) % 288
        stop = start + n
        if stop > len(self.data):
            raise BufferError('Increase CPU page capacity')
        self.buf[2*start:2*stop] = data
        row = self.data[start:stop]
        self.offsets[id(row)] = start
        self.next = stop
        return row


class PageResident(Resident):
    """After credit, index only surviving rows in sorted trajectory order."""
    def __init__(self, pages, sequences, length=LENGTH):
        self.device, self.length = torch.device('cpu'), length
        self.sequences = sequences
        self.labels = self._counts = None
        self.bound_links = self.share_board = False
        self.index = {}
        counts = np.array([len(s.rows) for s in sequences], dtype=np.int64)
        if not len(counts) or min(counts) < 1 or length < 1:
            raise ValueError('Expected complete trajectories')
        size = int(counts.sum())
        starts = np.fromiter((pages.offsets[id(row)] for s in sequences for row in s.rows),
                             dtype=np.int64, count=size)
        data = pages.data
        b, a, answer = (data[starts+i].astype(np.int64) for i in range(3))
        if (answer < 0).any() or (answer >= a).any():
            raise ValueError('Missing or invalid sampled action')
        first = starts + 52
        menu = first + 32*b
        after = np.arange(1, size+1)
        after[counts.cumsum()-1] = size
        self.info = torch.from_numpy(np.column_stack((first//32, b, menu//36, a, answer, after)))
        states = np.zeros((size+1, 48), dtype=np.int16)
        states[:-1] = data[starts[:, None]+np.arange(4, 52)]
        self.states = torch.from_numpy(states)
        # One upload would need to precede both reshapes on a device.
        flat = torch.from_numpy(data[:pages.next])
        self.board = flat[:len(flat)//32*32].view(-1, 32)
        self.actions = flat[:len(flat)//36*36].view(-1, 36)
        hidden = []
        targets = np.empty((size, 4), dtype=np.float32)
        pos = 0
        for seq in sequences:
            n = len(seq.rows)
            if (seq.value_weights is not None or seq.returns is None or seq.advantages is None
                    or seq.behavior is None or len(seq.behavior) != n):
                raise ValueError('Expected unweighted, credited PPO sequences')
            for i in range(0, n, length):
                self.index[id(seq), i] = len(self.index)
                hidden.append(seq.behavior[i][2])
            targets[pos:pos+n, 0] = seq.returns
            targets[pos:pos+n, 1] = 1
            targets[pos:pos+n, 2] = [item[0] for item in seq.behavior]
            targets[pos:pos+n, 3] = seq.advantages
            pos += n
        self.hidden = torch.from_numpy(np.stack(hidden))
        self.targets = torch.from_numpy(targets)
        ends = counts.cumsum()
        blocks = (counts+length-1)//length
        # Each previous seat's final block consumed only its real rows.
        padding = blocks*length-counts
        offsets = np.arange(len(hidden))*length - np.repeat(padding.cumsum()-padding, blocks)
        lengths = np.minimum(length, np.repeat(ends, blocks)-offsets)
        cols = np.arange(length)
        ids = offsets[:, None]+np.minimum(cols, lengths[:, None]-1)
        self.rows = torch.from_numpy(ids)
        self.valid = torch.from_numpy(cols < lengths[:, None])
        self.shapes = list(zip(b[ids].max(1).tolist(), a[ids].max(1).tolist(),
                               [False]*len(hidden), lengths.tolist(), strict=True))
        self.bpos, self.apos = torch.arange(int(b.max())), torch.arange(int(a.max()))


def fingerprint(cache):
    """Verify storage through addresses, then original shuffled block gathers."""
    h = hashlib.sha256()

    def add(tensor):
        h.update(str((tensor.shape, tensor.stride(), tensor.dtype)).encode())
        h.update(tensor.contiguous().numpy())

    for tensor in (cache.states, cache.info[:, [1, 3, 4, 5]], cache.hidden, cache.targets,
                   cache.rows, cache.valid, cache.bpos, cache.apos):
        add(tensor)
    h.update(str(cache.shapes).encode())
    board, actions = cache.board.numpy(), cache.actions.numpy()
    for first, b, menu, a, _, _ in cache.info.tolist():
        h.update(board[first:first+b])
        h.update(actions[menu:menu+a])
    rng = np.random.default_rng(53)
    for _ in range(2):
        groups = list(batches(cache.sequences, cache.length, 1024, rng, bucket=True))
        for i in sorted({0, len(groups)//2, len(groups)-1}):
            inputs, *rest = cache.gather(groups[i], cache.length, False)
            for tensor in (*inputs, *rest[:-1]):
                add(tensor)
    return h.hexdigest()


def capture(path, exe):
    frames = []
    proof = replay(path, exe, observe=frames.append)
    if proof['complete'] != proof['games']:
        raise ValueError(f'Incomplete archived replay: {proof}')
    moves = [iter(seq) for seq in json.loads(path.with_suffix('.choices.json').read_bytes())]
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in json.loads(path.with_suffix('.audit.json').read_bytes())['checked']]
    rng = np.random.default_rng(8)
    for j, frame in enumerate(frames):
        width = max(COMPACT.unpack_from(x['row'])[1] for x in frame)
        actions = [next(moves[x['i']]) for x in frame]
        output = rng.uniform(-1., 0., (len(frame), width+193)).astype(np.float32)
        frames[j] = frame, actions, output, width
    return frames, results, proof


def trial(frames, results, capacity=None):
    """Include unchanged CPU actor packing and widening, exclude fingerprint time."""
    gc.collect()
    forward = Forward(SimpleNamespace(spec=SPEC, width=192, device=torch.device('cpu')),
                      None, len(results), optimized=True)
    pending = {}
    start = perf_counter()
    pages = Pages(capacity) if capacity is not None else None
    for frame, moves, output, width in frames:
        seats = [(x['i'], x['side']) for x in frame]
        forward._pack(frame, [2*i + (s == 'runner') for i, s in seats])
        rows = ([pages.append(x['row']) for x in frame] if pages is not None else
                [words(x['row']).copy() for x in frame])
        _record(pending, seats, rows, moves, output, width, False)
    for (i, side), trajectory in pending.items():
        trajectory[-1][0][3] = 1 if results[i]['winner'] == side else -1
    trajectories = [pending[key] for key in sorted(pending)]
    recorded = perf_counter()
    seqs, _, digest, behavior, decisions, _ = _prepare_credit(
        results, trajectories, len(results), False, None)
    credited = perf_counter()
    cache = (PageResident(pages, seqs) if pages is not None else
             Resident(seqs, SPEC, LENGTH, 'cpu', beliefs=False))
    staged = perf_counter()
    payload = (2*pages.next if pages is not None else
               2*(cache.board.numel()+cache.actions.numel()))
    return dict(mode='page' if pages else 'stock', pack_record_s=recorded-start,
                credit_s=credited-recorded, stage_s=staged-credited, total_s=staged-start,
                table_bytes=payload, wire_upload=forward.upload_bytes, decisions=decisions,
                rows=digest.hexdigest(), behavior=behavior.hexdigest(), layout=fingerprint(cache))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('round', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--repeat', type=int, default=2)
    parser.add_argument('--capacity-mib', type=int, default=2048)
    args = parser.parse_args()
    if args.repeat < 1 or args.capacity_mib < 1:
        parser.error('Expected positive repeats and capacity')
    torch.set_num_threads(1)
    frames, results, proof = capture(args.round, args.exe)
    print(json.dumps(proof), flush=True)
    runs, expected = [], None
    for n in range(args.repeat):
        page = args.capacity_mib*524288
        for cap in ((page, None) if n % 2 else (None, page)):
            r = trial(frames, results, cap)
            key = tuple(r[k] for k in ('wire_upload', 'decisions', 'rows', 'behavior', 'layout'))
            if expected is not None and key != expected:
                raise RuntimeError('Archived layouts or credit diverged')
            expected = key
            runs.append(r)
            print(json.dumps(r), flush=True)
    print(json.dumps({m: median(r['total_s'] for r in runs if r['mode'] == m)
                      for m in ('stock', 'page')}))


if __name__ == '__main__':
    main()
