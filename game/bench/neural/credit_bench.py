"""CPU-only replay of ordinary native credit, including both evidence digests.

For each archived round independently, collect fresh Rust observations and
recheck the actions against the recorded TypeScript audit. No weights are
loaded. Frozen synthetic log probabilities, values and pre-action histories
stand in for the actor in every comparison.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import gc
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _record
from learning import Sequence, credit
from native import COMPACT, _prepare_credit
from native_replay import replay
from wire import words


def rollout_digest(results, trajectories):
    # Every result is in the prefix. Starting this at the first terminal
    # observation would require advance knowledge of the remaining games.
    digest = sha256(json.dumps(results, sort_keys=True).encode())
    update = digest.update
    for t in trajectories:
        for sample in t:
            update(sample[0])
    return digest


def prepare(trajectories, games):
    """Ordinary, unweighted PPO, retaining the original scalar GAE routine."""
    if len(trajectories) != games * 2:
        raise RuntimeError('Missing one or more seat trajectories')
    decisions = 0
    sequences = []
    for t in trajectories:
        if not t or any(len(sample) != 4 for sample in t):
            raise ValueError('Expected standard four-field rollout records')
        rows = [s[0] for s in t]
        seq = Sequence(rows, int(rows[-1][3]), [s[1:] for s in t])
        decisions += sum(int(row[1] > 1) for row in rows)
        credit(seq, .8, .95)
        sequences.append(seq)
    return sequences, decisions


def behavior_digest(sequences):
    h = sha256()
    for seq in sequences:
        logp, values, history = zip(*seq.behavior, strict=True)
        h.update(len(seq.rows).to_bytes(4, 'little'))
        for data in (logp, values, history, seq.returns, seq.advantages):
            h.update(np.asarray(data, dtype='<f4', order='C'))
    return h


def threaded(results, trajectories, games):
    """One background worker. Join on success or failure before any repairs."""
    with ThreadPoolExecutor(max_workers=1) as pool:
        work = pool.submit(rollout_digest, results, trajectories)
        seqs, decisions = prepare(trajectories, games)
        behavior = behavior_digest(seqs)
        return seqs, [], work.result(), behavior, decisions, {}


def capture(path, exe):
    choices = [iter(seq) for seq in json.loads(path.with_suffix('.choices.json').read_bytes())]
    audit = json.loads(path.with_suffix('.audit.json').read_bytes())
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in audit['checked']]
    pending = {}
    rng = np.random.default_rng(8)

    def observe(frame):
        seats = [(x['i'], x['side']) for x in frame]
        rows = [words(x['row']).copy() for x in frame]
        width = max(COMPACT.unpack_from(x['row'])[1] for x in frame)
        moves = [next(choices[i]) for i, _ in seats]
        out = rng.uniform(-1., 0., (len(frame), width+193)).astype(np.float32)
        _record(pending, seats, rows, moves, out, width, False)

    proof = replay(path, exe, observe=observe)
    if proof['complete'] != proof['games']:
        raise ValueError(f'Incomplete archived replay: {proof}')
    for (i, side), trajectory in pending.items():
        trajectory[-1][0][3] = 1 if results[i]['winner'] == side else -1
    return results, [pending[k] for k in sorted(pending)], proof


def trial(mode, results, trajectories):
    gc.collect()
    start = perf_counter()
    if mode == 'stock':
        value = _prepare_credit(results, trajectories, len(results), False, None)
    elif mode == 'threaded':
        value = threaded(results, trajectories, len(results))
    elif mode == 'breakdown':
        digest = rollout_digest(results, trajectories)
        hashed = perf_counter()
        seqs, decisions = prepare(trajectories, len(results))
        credited = perf_counter()
        value = seqs, [], digest, behavior_digest(seqs), decisions, {}
    else:
        raise ValueError('Unknown credit experiment')
    end = perf_counter()
    seqs, masks, digest, behavior, decisions, info = value
    if masks or info:
        raise ValueError('Expected standard credit only')
    report = dict(mode=mode, total_s=end-start, decisions=decisions,
                  rollout=digest.hexdigest(), behavior=behavior.hexdigest())
    if mode == 'breakdown':
        report.update(rollout_sha_s=hashed-start, sequence_gae_s=credited-hashed,
                      behavior_sha_pack_s=end-credited)
    return report


def benchmark(path, exe, repeat):
    results, trajectories, proof = capture(path, exe)
    proof['observation_bytes'] = sum(t[0].nbytes for traj in trajectories for t in traj)
    print(json.dumps(proof), flush=True)
    reference = None
    samples = {key: [] for key in ('stock', 'threaded')}
    for i in range(repeat):
        order = tuple(samples) if not i % 2 else tuple(reversed(samples))
        for mode in (*order, 'breakdown'):
            r = trial(mode, results, trajectories)
            key = r['decisions'], r['rollout'], r['behavior']
            if reference is not None and key != reference:
                raise RuntimeError('Changed trajectory or behavior evidence')
            reference = key
            if mode in samples:
                samples[mode].append(r['total_s'])
            print(json.dumps(r), flush=True)
    print(json.dumps(dict(median_s={m: median(t) for m, t in samples.items()})), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('round', type=Path, nargs='+')
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--repeat', type=int, default=2)
    args = parser.parse_args()
    if args.repeat < 1:
        parser.error('Expected positive repeats')
    for path in args.round:
        benchmark(path, args.exe, args.repeat)


if __name__ == '__main__':
    main()
