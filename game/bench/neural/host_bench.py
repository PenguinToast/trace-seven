"""Time the learner row digest and CPU staging on verified archived decisions.

Example from game/: python -B bench/neural/host_bench.py .neural/native-c2/scratch
--games 32 --exe .neural/progress-e59.exe --repeat 3

The menus, chosen actions, seats and outcomes come from the archived rollout.
Behavior floats and recurrent vectors are synthetic. No learning, inference,
device transfers, credit calculation or referee work enters these timings.
"""
import argparse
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
from learning import Sequence, credit
from model import STATE
from native import Manual, POLICY_LIMIT, SEATS
from native_audit import _verify
from pack_bench import archived_round, emit
from resident import Resident


def replay(opts):
    """Fail on any retired or changed row instead of timing a selected subset."""
    args, schedule = archived_round(opts.run, opts.iteration, opts.games)
    path = opts.run / f'{opts.iteration:04d}.json'
    expected = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())[:opts.games]
    checkpoint = Path(args.checkpoint)
    if hashlib.sha256(checkpoint.read_bytes()).hexdigest() != args.checkpoint_sha256:
        raise ValueError('Source checkpoint changed')
    frozen = torch.load(checkpoint, weights_only=True, map_location='meta', mmap=True)
    spec, width = frozen['schema'], frozen['config']['width']
    if spec['profile'] != args.profile or len(choices) != opts.games:
        raise ValueError('Incompatible checkpoint or missing choices')
    jobs = [dict(index=i, corp='net', runner='net') for i in range(opts.games)]
    config = dict(version=2, parallel=schedule['parallel'], maxSteps=POLICY_LIMIT, seed=schedule['seed'])
    results = [None] * opts.games
    rows = {(j, side): [] for j in range(opts.games) for side in SEATS}
    with TemporaryDirectory() as folder:
        workload = Path(folder) / 'schedule.json'
        workload.write_text(json.dumps(schedule), encoding='utf8')
        sim = Manual(workload, opts.exe or Path(args.exe), shadow=True)
        with sim([], config, jobs, None) as driver:
            while driver.remaining[0]:
                frame = driver.receive(0)
                for result in frame['results']:
                    i = result['i']
                    _verify(i, expected[i], result, driver.hashes[i].hexdigest())
                    results[i] = result
                answers = []
                for item in frame['batch']:
                    i = item['i']
                    choice = choices[i][len(driver.trace[i])]
                    row = np.frombuffer(item['row'], dtype='<i2').copy()
                    row[2] = choice
                    rows[i, item['side']].append(row)
                    answers.append(choice)
                if answers:
                    driver.send(0, answers)
    if choices != sim.trace:
        raise ValueError('Archived choices not fully consumed')
    sequences = []
    for (i, side), seat in rows.items():
        result = 1 if results[i]['winner'] == side else -1
        seat[-1][3] = result
        behavior = [(-.25, .125, np.full(width, j, dtype=np.float32)) for j in range(len(seat))]
        seq = Sequence(seat, result, behavior)
        credit(seq, .8, .95)
        sequences.append(seq)
    return sequences, spec, args.length, json.dumps(results, sort_keys=True).encode()


class PackedHost(Resident):
    """Benchmark-only host constructor. Reuse Resident.gather without changes."""

    def __init__(self, sequences, spec, length, digest):
        if not sequences or length < 1 or len({id(s) for s in sequences}) != len(sequences):
            raise ValueError('Expected distinct trajectories and positive block length')
        self.device, self.length = torch.device('cpu'), length
        self.sequences, self.index = sequences, {}
        self.labels = self._counts = None
        width_b, width_a = (spec['dimensions'][k] for k in ('board', 'actions'))
        size = sum(len(s.rows) for s in sequences)
        if not size:
            raise ValueError('Empty rollout')
        header = 4 + STATE
        prefix = np.concatenate([r[:header] for s in sequences for r in s.rows]).reshape(size, header)
        if prefix.dtype != np.int16:
            raise ValueError('Expected int16 rows')
        info = np.empty((size, 6), dtype=np.int64)
        first, nb, offset, na, answer, after = info.T
        nb[:], na[:], answer[:] = prefix[:, :3].T
        if min(nb.min(), na.min()) < 1:
            raise ValueError('Invalid board or menu size')
        if np.any((answer < 0) | (answer >= na)):
            raise ValueError('Invalid action index')
        sizes = np.fromiter((len(r) for s in sequences for r in s.rows), np.int64, size)
        if not np.array_equal(sizes, header + nb*(width_b+1) + na*width_a):
            raise ValueError('Incompatible PPO row')
        first[0] = offset[0] = 1
        first[1:] = nb[:-1].cumsum() + 1
        offset[1:] = na[:-1].cumsum() + 1
        after[:] = np.arange(1, size + 1)
        board = np.empty((first[-1]+nb[-1], width_b), dtype=np.int16)
        actions = np.empty((offset[-1]+na[-1], width_a), dtype=np.int16)
        states = np.empty((size + 1, STATE), dtype=np.int16)
        states[:-1] = prefix[:, 4:]
        board[0] = actions[0] = states[-1] = 0
        targets = np.empty((size, 4), dtype=np.float32)
        hidden, starts, lengths = [], [], []
        pos = 0
        for seq in sequences:
            n = len(seq.rows)
            if (not n or seq.behavior is None or len(seq.behavior) != n
                    or seq.returns is None or seq.advantages is None):
                raise ValueError('Require credited seat trajectories')
            region = slice(pos, pos+n)
            for row in seq.rows:
                digest.update(row)
            # Write once to the final tables. Bound temporary views to this
            # seat and exclude the per-piece label tail, even on short menus.
            last = pos+n-1
            after[last] = size
            splits = (header + nb[region]*width_b).tolist()
            pieces = board[first[pos]:first[last]+nb[last]].reshape(-1)
            moves = actions[offset[pos]:offset[last]+na[last]].reshape(-1)
            np.concatenate([r[header:m] for r, m in zip(seq.rows, splits)], out=pieces)
            np.concatenate([r[m:-b] for r, m, b in zip(seq.rows, splits, nb[region].tolist())], out=moves)
            targets[region, 0], targets[region, 1] = seq.returns, 1.
            targets[region, 2], targets[region, 3] = [v[0] for v in seq.behavior], seq.advantages
            for j in range(0, n, length):
                self.index[id(seq), j] = len(starts)
                starts.append(pos+j)
                lengths.append(min(n-j, length))
                hidden.append(seq.behavior[j][2])
            pos += n
        self.decisions = int(np.count_nonzero(na > 1))
        self.shapes = list(zip(np.maximum.reduceat(nb, starts).tolist(),
                               np.maximum.reduceat(na, starts).tolist(), [False]*len(starts), lengths))
        local, used = np.arange(length), np.asarray(lengths)[:, None]
        indices = np.asarray(starts)[:, None] + np.minimum(local, used-1)
        self.board, self.actions, self.states = map(torch.from_numpy, (board, actions, states))
        self.info, self.targets, self.rows = map(torch.from_numpy, (info, targets, indices))
        self.hidden = torch.from_numpy(np.stack(hidden))
        self.valid = torch.from_numpy(local < used)
        self.bpos, self.apos = torch.arange(int(nb.max())), torch.arange(int(na.max()))


def trial(data, packed):
    sequences, spec, length, seed = data
    start = perf_counter()
    digest = hashlib.sha256(seed)
    if packed:
        cache = PackedHost(sequences, spec, length, digest)
        decisions = cache.decisions
    else:
        decisions = 0
        for seq in sequences:
            for row in seq.rows:
                digest.update(row)
                decisions += int(row[1] > 1)
        cache = Resident(sequences, spec, length, 'cpu', beliefs=False)
    elapsed = perf_counter() - start
    # All cache bytes and block metadata are compared outside the timing.
    check = hashlib.sha256(repr((cache.index, cache.shapes)).encode())
    for name, value in sorted(vars(cache).items()):
        if torch.is_tensor(value):
            check.update(repr((name, value.dtype, value.shape, value.stride())).encode())
            check.update(value.numpy())
    return elapsed, (digest.hexdigest(), decisions, check.digest())


def benchmark(opts):
    torch.set_num_threads(1)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    data = replay(opts)
    emit(profile=data[1]['profile'], games=opts.games, iteration=opts.iteration,
         steps=sum(len(s.rows) for s in data[0]), synthetic_behavior=True)
    timings = {'reference': [], 'seat': []}
    expected = None
    for i in range(opts.repeat+1):
        for name in (timings if i % 2 == 0 else reversed(timings)):
            elapsed, actual = trial(data, name == 'seat')
            if expected is None:
                expected = actual
            if actual != expected:
                raise RuntimeError('Changed rollout digest, decision count or staged data')
            emit(arm=name, cold=i == 0, seconds=elapsed)
            if i:
                timings[name].append(elapsed)
    warm = {k: median(v) for k, v in timings.items()}
    emit(warm_seconds=warm, speedup=warm['reference']/warm['seat'],
         rollout_sha256=expected[0], decisions=expected[1], exact=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, default=0)
    parser.add_argument('--games', type=positive, default=16)
    parser.add_argument('--exe', type=Path)
    parser.add_argument('--repeat', type=positive, default=4)
    opts = parser.parse_args()
    if opts.iteration < 0:
        parser.error('Invalid iteration')
    benchmark(opts)
