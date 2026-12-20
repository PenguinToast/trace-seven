"""E581. Score paired continuations of frozen Scratch from a pinned pilot.

From game/ with CPU Torch and NumPy, run
python -IB bench/neural/fork_report.py .neural/paired-e581 --sha256 MANIFEST_SHA
Use the digest emitted by the collector. Only JSON, the original transcript
pins and a local, fixed-action Rust replay are needed. No checkpoint loading.
"""
import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
from struct import Struct
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import paired_forks as pilot
import stream_fixture as fixture
from dual_report import require
from native_audit import POLICY_LIMIT, _verify


DRAWS = 4000
SEED = 581
BRANCHES = [(d, m) for d in range(2) for m in range(2)]
ROOT_KEYS = ('index', 'seat', 'skip', 'ordinal', 'prefix')
HEADER = Struct('<5h')


def manifest(folder, pin):
    data = json.loads(fixture.checked(folder/'manifest.json', pin))
    names = {f'deals-{i}.json' for i in (0, 1)} | {
        f'{i}-{d}-{m}{s}' for i in (0, 1) for d, m in BRANCHES for s in ('.json', '.audit.json')}
    n = data['games']
    require(data.keys() == {'job', 'archive', 'simulator', 'games', 'hashes'}
            and data['job'] == pilot.JOB == 'ppo-428-a' and data['archive'] == pilot.transfer.JOBS[pilot.JOB]
            and pilot.transfer.PARENT == fixture.PARENT and data['simulator'] == pilot.SIM
            and type(n) is int and 8 <= n <= 432 and n % 8 == 0 and data['hashes'].keys() == names
            and {p.name for p in folder.glob('*.json')} == names | {'manifest.json'},
            'Wrong pilot, branch files or sample size')
    return data


def validate(row, choices, i):
    require(type(row) is dict and row.keys() == {'deal', 'winner', 'steps', 'passes', 'digest'}
            and type(row['deal']) is int and row['deal'] == i and row['winner'] in pilot.SIDES
            and type(row['steps']) is type(row['passes']) is int
            and 0 <= row['passes'] < row['steps'] <= POLICY_LIMIT
            and type(choices) is list and len(choices) == row['steps']-row['passes']
            and all(type(a) is int and 0 <= a < 32767 for a in choices), 'Missing or invalid terminal evidence')


class Track:
    """Rebuild the fork and count only subsequent voluntary observations for its seat."""
    def __init__(self, target, skip, original, choices, move):
        self.target, self.skip = target, skip
        self.original, self.choices, self.move = original, choices, move
        self.index = self.seen = self.future = 0
        self.root = None
        self.digest = sha256()

    def step(self, data):
        _, menu, _, _, seat = HEADER.unpack_from(data)
        i = self.index
        self.index += 1
        require(i < len(self.choices) and 0 <= self.choices[i] < menu, 'Incomplete or illegal move')
        voluntary = pilot.SIDES[seat] == self.target and menu > 1
        if self.root is not None:
            self.future += int(voluntary)
            return
        self.digest.update(len(data).to_bytes(4, 'little'))
        self.digest.update(data)
        self.seen += int(voluntary)
        if voluntary and self.seen > self.skip and menu == 2:
            require(self.choices[i] == self.move, 'Wrong binary intervention')
            self.root = dict(index=i, seat=self.target, skip=self.skip, ordinal=self.seen,
                             prefix=self.digest.hexdigest())
        else:
            require(i < len(self.original) and self.choices[i] == self.original[i], 'Changed action before fork')
            self.digest.update(self.choices[i].to_bytes(4, 'little'))

    def finish(self, root):
        require(self.index == len(self.choices), 'Unused branch actions')
        if self.root is None:
            require(root is None and self.choices == self.original, 'Spurious root or early end')
            return
        require(type(root) is dict and root.keys() == {*ROOT_KEYS, 'p', 'v', 'future'}
                and all(type(root[k]) is type(v) and root[k] == v for k, v in self.root.items()),
                'Wrong first eligible root, assignment or prefix')
        future = root['future']
        require(type(future) is list and len(future) == min(max(pilot.LAGS), self.future)
                and all(type(x) in (float, int) and -1 <= x <= 1 for x in (root['p'], root['v'], *future))
                and root['p'] >= 0, 'Wrong continuation forecasts or terminal padding')


def branch(path, original, lane, draw, move, data, audit, *, observe_step=None):
    from native import Manual
    from native_replay import drive
    n = len(original)
    require(data.keys() == {'lane', 'draw', 'move', 'roots', 'choices'}
            and all(type(data[k]) is int and data[k] == v
                    for k, v in (('lane', lane), ('draw', draw), ('move', move)))
            and all(type(a) is list and len(a) == n for a in (data['roots'], data['choices'], audit)),
            'Wrong branch or incomplete deal coverage')
    choices = data['choices']
    tracks = []
    for i, row in enumerate(audit):
        validate(row, choices[i], i)
        tracks.append(Track(*pilot.assignment(lane, i), original[i], choices[i], move))

    def observe(batch):
        for item in batch:
            track = tracks[item['i']]
            track.step(item['row'])
            if observe_step is not None:
                observe_step(item['i'], track.index-1, item['row'])

    sim = Manual(path, pilot.EXE, shadow=True)
    ends, _ = drive(sim, choices, observe=observe)
    require(set(ends) == set(range(n)) and sim.trace == choices, 'Incomplete terminal replay')
    for i, row in enumerate(audit):
        _verify(i, row, ends[i], sim.digests[i])
        tracks[i].finish(data['roots'][i])


def contrast(wins, forecasts):
    """One row per deal. Axes are deal, continuation draw and binary action."""
    require(wins.ndim == 3 and wins.shape[1:] == (2, 2) and forecasts.shape == wins.shape
            and np.isin(wins, (0., 1.)).all() and (np.abs(forecasts) <= 1).all(), 'Bad paired forecasts')
    delta = wins[:, :, 1]-wins[:, :, 0]
    prediction = (forecasts[:, :, 1]-forecasts[:, :, 0])/2
    mse = ((prediction-delta[:, ::-1])**2).mean(1)
    return mse, mse-(delta**2).mean(1)


def score(rows, rng):
    """Resample paired deals, holding both draws and both moves together."""
    n = len(rows)
    require(n > 1, 'Not enough eligible deals')
    draws = rng.multinomial(n, np.full(n, 1/n), size=DRAWS)

    def summary(values):
        return dict(mean=float(values.mean()), paired95=np.quantile((draws @ values)/n, [.025, .975]).tolist())

    wins = np.asarray([r['wins'] for r in rows], dtype=float).reshape(n, 2, 2)
    delta = wins[:, :, 1]-wins[:, :, 0]
    shared = (delta**2).mean(1)
    independent = (wins[:, :, 1] != wins[:, ::-1, 0]).mean(1)
    # Exploratory ranking check. An exact tie picks uniformly and thus
    # has zero expected margin between the selected and rejected moves.
    favorite = np.sign(np.asarray([r['p'] for r in rows])-.5)
    lags = {}
    for lag in pilot.LAGS:
        forecasts = 2*wins-1
        padded = np.ones_like(wins, dtype=bool)
        for i, row in enumerate(rows):
            for (d, m), values in zip(BRANCHES, row['future'], strict=True):
                if len(values) >= lag:
                    forecasts[i, d, m] = values[lag-1]
                    padded[i, d, m] = False
        mse, change = contrast(wins, forecasts)
        direction = np.sign(forecasts[:, :, 1]-forecasts[:, :, 0])
        margin = (direction*delta[:, ::-1]).mean(1)
        lags[str(lag)] = dict(padded=int(padded.sum()), padding_rate=float(padded.mean()),
                              any_padding=int(padded.any(axis=(1, 2)).sum()), mse=summary(mse),
                              ranked_margin=summary(margin),
                              mse_minus_zero=summary(change))
    return dict(deals=n, branches=4*n, by_lane=[sum(r['lane'] == i for r in rows) for i in (0, 1)],
                by_skip={str(k): sum(r['skip'] == k for r in rows) for k in (4, 16, 32, 64)},
                policy_margin=summary(favorite*delta.mean(1)),
                terminal_product=summary(delta[:, 0]*delta[:, 1]), zero_mse=summary(shared),
                shared_flip=summary(shared), independent_flip=summary(independent),
                shared_minus_independent=summary(shared-independent),
                same_action_across_draws_flip=summary((wins[:, 0, :] != wins[:, 1, :]).mean(1)), lags=lags)


def report(folder, pin):
    manifest_data = manifest(folder, pin)
    n, hashes = manifest_data['games'], manifest_data['hashes']

    def read(name):
        return fixture.checked(folder/name, hashes[name])

    with pilot.EXE.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == pilot.SIM, 'Wrong local simulator')
    rows = {s: [] for s in pilot.SIDES}
    max_drift = dict(p=0., v=0.)
    steps = 0
    for lane in (0, 1):
        path, _, _ = fixture.tape(fixture.ARCHIVE, 'a'+str(lane))
        spec = json.loads(path.read_bytes())
        spec.update(games=n, parallel=min(n, spec['parallel']), pairs=spec['pairs'][:n])
        deals = folder/f'deals-{lane}.json'
        require(read(deals.name) == json.dumps(spec).encode(), 'Wrong original deals')
        tape = json.loads(path.with_suffix('.choices.json').read_bytes())[:n]
        branches = []
        for draw, move in BRANCHES:
            key = f'{lane}-{draw}-{move}'
            data, audit = (json.loads(read(key+suffix)) for suffix in ('.json', '.audit.json'))
            branch(deals, tape, lane, draw, move, data, audit)
            steps += sum(r['steps'] for r in audit)
            branches.append((data['roots'], audit))
        for i in range(n):
            roots = [a[i] for a, _ in branches]
            if all(r is None for r in roots):
                continue
            require(all(r is not None and all(r[k] == roots[0][k] for k in ROOT_KEYS) for r in roots),
                    'Branches selected different roots')
            for k in max_drift:
                values = [r[k] for r in roots]
                max_drift[k] = max(max_drift[k], max(values)-min(values))
            seat = roots[0]['seat']
            rows[seat].append(dict(lane=lane, skip=roots[0]['skip'], p=roots[0]['p'],
                                   future=[r['future'] for r in roots],
                                   wins=[audit[i]['winner'] == seat for _, audit in branches]))
    rng = np.random.default_rng(SEED)
    return dict(manifest=pin, simulator=pilot.SIM, archived_parent=fixture.PARENT,
                verified_branches=8*n, verified_steps=steps, maximum_root_drift=max_drift, draws=DRAWS, seed=SEED,
                note='For each target seat, score move 1 minus move 0 on the opposite continuation draw. '
                     'MSE minus zero below zero favors the forecast. At terminal use exact signed outcome. '
                     'Shared flip compares actions within a draw. Independent flip crosses draws. '
                     'Margins are preferred minus alternative win fractions, with ties worth zero. '
                     'Intervals resample eligible deals, conditional on this frozen policy and these assignments. '
                     'The sampled hidden worlds and fixed continuations do not establish a policy improvement.',
                seats={s: dict(targeted=n, skipped=n-len(sample), **score(sample, rng))
                       for s, sample in rows.items()})


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    p.add_argument('--sha256', required=True)
    args = p.parse_args()
    print(json.dumps(report(args.folder, args.sha256), allow_nan=False))
