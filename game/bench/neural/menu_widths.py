"""E1140. Recover complete, post-shuffle legal widths without evaluating the policy.

Only for the four E1131 fixed histories. Dummy targets and hidden vectors
exist solely to drive the original shape builder. Never call PPO on them.
"""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_graph as encoder
import learning
import native
import native_audit
import reuse_trial as trial
from stream_fixture import require
from streaming_resident import stage

ROOT = Path('.neural/reuse-e1131')
EXE = Path('.neural/actor-e1054.exe')
LIBRARY = Path('.neural/compact-e807/compact_stream.dll')
SPEC = dict(version=2, dimensions=dict(state=48, board=32, actions=36))


def reconstruct(path, record):
    marker, args, spec, choices, oracle = record
    jobs = [dict(index=i, corp='net', runner='net') for i in range(spec['games'])]
    sim = native.Manual(path, EXE.resolve(), shadow=True)
    config = dict(version=2, seed=spec['seed'], parallel=spec['parallel'], maxSteps=native.POLICY_LIMIT)
    seats = {(i, k): [] for i in range(len(jobs)) for k in native.SEATS}
    results = []
    with sim([], config, jobs, None) as driver:
        while driver.remaining[0]:
            frame = driver.receive(0)
            results.extend(frame['results'])
            answers = []
            for item in frame['batch']:
                i = item['i']
                action = choices[i][len(driver.trace[i])]
                row = np.frombuffer(item['row'], dtype='<i2').copy()
                row[2] = action
                seats[i, item['side']].append(row)
                answers.append(action)
            if answers:
                driver.send(0, answers)
    results.sort(key=lambda r: r['i'])
    native_audit._complete(len(jobs), results, sim.trace, sim.digests)
    require(sim.trace == choices, 'Changed choices')
    tape = sha256(json.dumps(results, sort_keys=True).encode())
    seqs = []
    for i, (game, checked) in enumerate(zip(results, oracle, strict=True)):
        native_audit._verify(i, checked, game, sim.digests[i])
        for side in native.SEATS:
            rows = seats[i, side]
            n = len(rows)
            reward = 1 if game['winner'] == side else -1
            rows[-1][3] = reward
            for row in rows:
                tape.update(row)
            seqs.append(learning.Sequence(rows, reward, [(0., 0., np.zeros(1, np.float32))]*n,
                                          np.zeros(n, np.float32), np.zeros(n, np.float32)))
    require(tape.hexdigest() == marker['log'][-4]['rollout_sha256'], 'Changed observation tape')
    return seqs


def chunks(seqs, marker, rng):
    layout = stage(seqs, SPEC, 'cpu', LIBRARY)
    c = layout.cache
    expected = marker['log'][-1]['shared']
    require(layout.counts == expected['live'] and len(c.index) == expected['blocks'], 'Changed tables')
    widths = c.info.numpy()[c.rows.numpy(), 3]
    valid = c.valid.numpy()
    require(np.all(widths > 0), 'Empty steps')
    for j in range(2):
        seen = Counter()
        moves = 0
        for blocks in learning.batches(seqs, 16, 1024, rng, bucket=True):
            ids = [c.index[id(s), start] for s, start in blocks]
            # Include real filler rows in the menu and mask out their loss only.
            sizes = widths[ids]
            moves += int(sizes[valid[ids]].sum())
            shape = (*map(int, layout.widths[ids].max(0)), max(c.shapes[i][1] for i in ids))
            key = encoder.capacity(len(ids), shape)
            if key and key[3] > len(c.apos):
                key = None
            used = key or shape
            require(sizes.max() <= used[3], 'Dense menu overflow')
            seen[(len(ids), *used)] += 1
            yield layout, ids, key, used, sizes.flatten()
        saved = expected['passes'][j]
        require(seen == Counter({tuple(s[:-1]): s[-1] for s in saved['shapes']})
                and seen.total() == saved['steps'], 'Changed shuffled shapes')
        require(moves == marker['log'][j-3]['ppo']['padding']['actions']['live'], 'Missing moves')
    require(rng.bit_generator.state == marker['shuffle'], 'Changed PPO order')


def collect(job):
    trial.checked(EXE, trial.ACTOR['cpu'])
    trial.checked(LIBRARY, trial.STAGE['cpu'])
    records = list(trial.inputs(ROOT/job, job))
    rng = np.random.default_rng(records[0][1]['seed'])
    captured, eager = [], []
    for i, record in enumerate(records):
        seqs = reconstruct(ROOT/job/f'{i:04d}.json', record)
        for layout, ids, key, shape, sizes in chunks(seqs, record[0], rng):
            row = (len(ids), shape, sizes)
            (captured if key else eager).append(row)
        del layout, seqs
    return captured, eager
