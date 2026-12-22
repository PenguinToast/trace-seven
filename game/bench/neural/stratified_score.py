"""E1337. Verify all four direct proportional trials, then measure work and gradients.

Run stratified_score.py .neural SHA0 SHA1 SHA2 SHA3 with one BLAS thread.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_control as control
from fork_race_results import values
import opening_delay
import stratified_fork as study
from span_window import _bind

audit, base = study.audit, study.base
N = audit.N
FILES = {
    'fork_race.py': '85778b473f57e950c5319c509f232254ce0b1e97776cc37a7348afafddc3b9fa',
    'opening_pairs.py': audit.COLLECTOR,
    'stratified_fork.py': '059cdf5489802ec434aca3c812c8c19a645399c6a06fc822b22a6c290b6850b8',
}
ARCHIVES = (
    'defaf56b7bfcd129af20442e332cba3bab8fbe2369eb4ad6196c7c9ba2139595',
    'f60017a99c2f7139ab5c7366d35e70e2397f27b612f69b238ec138311512bce7',
)


def verify(folder, slot, pin):
    path = study.directory(folder, slot, False)
    record = json.loads(audit.checked(path/'proof.json', pin))
    raw = audit.checked(folder/f'opening-credit-e1279-{slot}.npz', opening_delay.PINS[slot])
    with np.load(BytesIO(raw), allow_pickle=False) as z:
        identity = json.loads(z['identity'].item())
    # The final Ascent publications cover the original four round-zero
    # markers. Only the enclosing archive changed as more games finished.
    identity.update(archive=ARCHIVES[slot//2], reference=identity.pop('scorer'),
                    code=FILES, games=N, study=study.LABEL, model=audit.MODEL, parents=study.course.PARENTS)
    files = record.pop('files')
    require(record == identity and set(files) == audit.FILES and record['slot'] == slot
            and record['registration'] == study.PAIRS, 'Wrong learner, pilot, archive or collector')

    def fetch(name):
        return audit.checked(path/name, files[name])

    work = json.loads(fetch('work.json'))
    name = record['name']
    require(work['games'] == work['parallel'] == N and work['seed'] == f'{name}-{slot%2}/0/0'
            and sha256(json.dumps(work['pairs'], sort_keys=True).encode()).hexdigest() == study.PAIRS
            and len({json.dumps([(d['identity'], d['cards']) for d in pair], sort_keys=True)
                     for pair in work['pairs']}) == N, 'Changed registration or deal schedule')
    roots = json.loads(fetch('roots.json'))
    z = np.load(BytesIO(fetch('features.npy')), allow_pickle=False)
    require(len(roots) == N and z.ndim == 2 and z.shape[1] == 192 and z.dtype == np.float16 and
            np.isfinite(z).all(), 'Invalid roots or action readouts')
    arms = [json.loads(fetch(f'arm-{i}.json')) for i in range(2)]
    for i, arm in enumerate(arms):
        audit.verify_arm(arm, json.loads(fetch(f'audit-{i}.json')))
    return roots, z.astype(float), arms


def costs(root, lengths, favorite):
    """Rows through each bootstrap, and expected extra rows beyond one ordinary game."""
    t = root['tick']
    require(type(t) is int and t >= 0 and 0 < favorite < 1 and len(lengths) == 2 and
            len(root['future']) == 2, 'Invalid fork')
    counts = []
    for steps, future, ticks in zip(lengths, root['future'], root.get('ticks', [[], []]), strict=True):
        require(t < steps and len(future) == len(ticks) <= 2 and ticks == sorted(ticks)
                and all(type(k) is int and t < k < steps for k in ticks), 'Invalid horizon clock')
        counts.append([k-t for k in ticks]+[steps-t-1]*(3-len(ticks)))
    a, b = np.asarray(counts)
    ordinary = favorite*a+(1-favorite)*b
    extra = (1-favorite)*a+favorite*b
    return ordinary[-1]+t+1, ordinary, extra


def sample(folder, slot, pin):
    roots, z, arms = verify(folder, slot, pin)
    observed = _bind(audit.observed, LABEL=study.LABEL, proposal=study.proposal,
                     target=_bind(base.target, LABEL=study.LABEL))
    pairs = [observed(root, i, slot, arms) for i, root in enumerate(roots)]
    labels = values(roots, np.asarray([w for w, _ in pairs]))
    energy = np.zeros((N, 2, 3, 3))
    work = np.zeros((N, 7))
    offset = 0
    for i, root in enumerate(roots):
        lengths = [len(a['trace'][i]) for a in arms]
        if not root:
            work[i, 0] = lengths[0]
            continue
        moves = root['actions']
        p, _, v = control.proposal(np.asarray(root['scores']), moves)
        full, live, extra = costs(root, lengths, p[moves[0]])
        work[i] = np.r_[full, live, extra]
        require(-1 <= root['value'] <= 1 and np.array_equal(labels[i, 0]-labels[i, 1], pairs[i][1]),
                'Wrong opening forecast or horizon')
        y = labels[i]-(root['value']+1)/2
        for j, x in enumerate((np.eye(len(p)), z[offset:offset+len(p)])):
            require(len(x) == len(p), 'Truncated legal menu')
            # B was sampled directly from v. There is no proposal correction.
            energy[i, j] = control.energy(p, moves, v, v, x, y)
        offset += len(p)
    require(offset == len(z), 'Unused features')
    return energy, work, sum(map(bool, roots)), sum(r['steps'] for a in arms for r in a['ends'])


def report(folder, pins):
    require(len(set(pins)) == len(pins) == 4, 'Four distinct publications required')
    rows, work, counts, steps = zip(*(sample(folder, i, pin) for i, pin in enumerate(pins)), strict=True)
    data = np.concatenate(rows)
    full, *suffix = np.sum(work, axis=(0, 1))
    live, extra = np.asarray(suffix).reshape(2, 3)
    require(np.all(live > 0) and np.all(extra > 0) and full > live[-1], 'Invalid work totals')
    index = np.tile(np.arange(N), 4)
    return dict(active=counts, steps=steps, full=float(full), live=live.tolist(), extra=extra.tolist(),
                extra_per_game=(extra/full).tolist(), suffix_multiplier=(1+extra/live).tolist(),
                **{name: {h: control.summarize(index, data[:, j, k]) for k, h in enumerate(audit.NAMES)}
                   for j, name in enumerate(('logits', 'readout'))})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('pins', nargs=4)
    args = cli.parse_args()
    print(json.dumps(report(args.folder, args.pins), allow_nan=False, sort_keys=True))
