"""E415. Measure the CPU work E374 could move before the duplex learner gate.

From game/ run host_stage_probe.py ROUND.json --exe EXE --repeat 2. Each
measurement replays one full accepted round in a fresh CPU-only process.
The gate is already open. There is no GPU upload, PPO update or simulated
wait. Both arms use the same synthetic behavior as E324 and real GAE.
"""
import argparse
import gc
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
from time import perf_counter


def peak_rss():
    if os.name == 'nt':
        import psutil
        return psutil.Process().memory_info().peak_wset
    import resource
    return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss * (1 if sys.platform == 'darwin' else 1024)


class OpenGate:
    """Use the E374 CPU guard. Measure live bytes just before the handoff."""
    step, cuda = 2, None

    def event(self, name):
        import psutil
        if name != 'learning' or self.step != 2:
            raise ValueError('Unexpected learner handoff')
        self.arrival = perf_counter()
        self.rss = psutil.Process().memory_info().rss
        self.step = 3
        self.departure = perf_counter()


def credit(path, exe):
    import numpy as np
    from arena import _record
    from native import COMPACT, _prepare_credit
    from native_replay import replay
    from wire import words

    # Stream one batch at a time. Do not retain a second copy of the wire.
    pending = {}
    moves = [iter(seq) for seq in json.loads(path.with_suffix('.choices.json').read_bytes())]
    rng = np.random.default_rng(8)

    def record(frame):
        seats = [(x['i'], x['side']) for x in frame]
        width = max(COMPACT.unpack_from(x['row'])[1] for x in frame)
        output = rng.uniform(-1., 0., (len(frame), width+193)).astype(np.float32)
        _record(pending, seats, [words(x['row']).copy() for x in frame],
                [next(moves[i]) for i, _ in seats], output, width, False)

    proof = replay(path, exe, observe=record)
    del proof['seconds']
    if (proof['complete'] != 432 or proof['games'] != 432 or len(pending) != 864
            or any(next(it, None) is not None for it in moves)):
        raise ValueError(f'Incomplete 432-game replay: {proof}')
    checked = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes']) for r in checked]
    for (i, side), trajectory in pending.items():
        trajectory[-1][0][3] = 1 if results[i]['winner'] == side else -1
    seqs, _, digest, behavior, decisions, _ = _prepare_credit(
        results, [pending[key] for key in sorted(pending)], len(results), False, None)
    proof.update(rollout=digest.hexdigest(), behavior=behavior.hexdigest(), decisions=decisions)
    return seqs, proof


def signature(cache, seed):
    """Check the entire dense layout and every batch in two shuffled passes."""
    import numpy as np
    import torch
    from host_stage import FIELDS
    from learning import batches

    def add(h, value):
        if value.device.type != 'cpu':
            raise ValueError('CPU tensors only')
        h.update(str((value.shape, value.stride(), value.dtype)).encode())
        h.update(value.contiguous().numpy())

    if {k for k, v in vars(cache).items() if torch.is_tensor(v)} != set(FIELDS):
        raise ValueError('Unexpected resident layout')
    layout = sha256(str(cache.shapes).encode())
    size = 0
    for key in FIELDS:
        value = getattr(cache, key)
        size += value.numel()*value.element_size()
        add(layout, value)
    passes = []
    rng = np.random.default_rng(seed)
    for _ in range(2):
        h = sha256()
        count = real = padded = 0
        for blocks in batches(cache.sequences, cache.length, 1024, rng, bucket=True):
            inputs, *targets, labels = cache.gather(blocks, cache.length, False)
            if labels is not None:
                raise ValueError('Unexpected supervision')
            for value in (*inputs, *targets):
                add(h, value)
            count += 1
            real += int(targets[1][:, 1].sum().item())
            padded += inputs[0].size(0)
        if real != len(cache.info):
            raise ValueError('Incomplete credited pass')
        passes.append(dict(batches=count, rows=real, padded=padded, sha256=h.hexdigest()))
    return dict(tensor_bytes=size, layout=layout.hexdigest(), passes=passes)


def trial(args):
    import psutil
    import torch
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import host_stage
    from resident import Resident

    torch.set_num_threads(1)
    seqs, proof = credit(args.round, args.exe)
    gate = OpenGate()
    params = (seqs, dict(version=2, dimensions=dict(board=32, actions=36)), 16, 'cpu')
    gc.collect()
    proc = psutil.Process()
    before = proc.memory_info().rss
    start = perf_counter()
    if args.child == 'stock':
        gate.event('learning')
        cache = Resident(*params, beliefs=False)
    else:
        cache = host_stage.prepare(Resident, gate, *params, beliefs=False)
    after = perf_counter() - gate.departure
    pre = gate.arrival - start
    timing = dict(mode=args.child, before_gate_s=pre, after_gate_s=after, stage_s=pre+after,
                  baseline_rss=before, gate_rss=gate.rss, staged_rss=proc.memory_info().rss,
                  peak_through_stage=peak_rss())
    proof.update(signature(cache, 53))
    timing['peak_through_gathers'] = peak_rss()
    return dict(proof=proof, timing=timing)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('round', type=Path)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--repeat', type=int, default=2)
    p.add_argument('--child', choices=('stock', 'host'), help=argparse.SUPPRESS)
    args = p.parse_args()
    if args.repeat < 1:
        p.error('Expected positive repeat count')
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='1', MKL_NUM_THREADS='1', TRACE7_POLICY_THREADS='1')
    if args.child:
        print(json.dumps(trial(args), allow_nan=False))
        return
    expected, runs = None, []
    for i in range(args.repeat):
        for mode in (('host', 'stock') if i % 2 else ('stock', 'host')):
            command = [sys.executable, '-IB', __file__, args.round, '--exe', args.exe, '--child', mode]
            row = json.loads(subprocess.check_output(command, creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0)))
            if expected is None:
                expected = row['proof']
                print(json.dumps(expected), flush=True)
            if expected != row['proof'] or row['timing']['mode'] != mode:
                raise ValueError('Replay, credit, layout or gathered tensors changed')
            runs.append(row['timing'])
            print(json.dumps(row['timing']), flush=True)
    print(json.dumps(dict(medians={mode: {k: median(r[k] for r in runs if r['mode'] == mode)
                                         for k in runs[0] if k != 'mode'} for mode in ('stock', 'host')})))


if __name__ == '__main__':
    main()
