"""E755. Extract short mechanics targets from E581's existing audited forks.

Run from game/ with CPU Torch, one thread and --capture once. Read the
frozen cache with --read. Never resimulate on a missing or stale cache.
"""
import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import branch_credit as credit
import fork_report as forks
from stream_fixture import require, checked


CACHE = Path('.neural/effects-e755.npz')
DEPTHS = (1, 2, 4, 8)
NAMES = ('encoded', 'one', 'two', 'four', 'eight')
FEATURES = (5, 6, 7, 9, 10, 12, 13, 14, 15, 17, 18, 20, 21, 23)
PIN = 'f0d0fbf402ca57b81732dc95f83d805843550fd9f45e2bdd1572313c24db8b35'


class PathTargets:
    """The first target is the next encoded row, even if it is forced."""
    def __init__(self, root):
        self.start = root['index']
        self.seat = forks.pilot.SIDES.index(root['seat'])
        self.first = None
        self.next = None
        self.steps = []

    def step(self, index, raw):
        if index < self.start or len(self.steps) >= max(DEPTHS):
            return
        x = np.frombuffer(raw, dtype='<i2', count=52)
        if index == self.start:
            require(x[4] == self.seat and x[1] == 2, 'Wrong intervention')
            self.first = x[4:][list(FEATURES)]
        elif x[4] == self.seat:
            state = x[4:][list(FEATURES)]
            if self.next is None:
                self.next = state
            if x[1] > 1:
                self.steps.append((index-self.start, state))

    def finish(self, end):
        require(self.first is not None and end > self.start, 'Incomplete fork')
        # For targets beyond the end, use the last available voluntary
        # state. Keep a separate reach mask for the complete-case analysis.
        states = [self.first if self.next is None else self.next]
        costs = []
        for h in DEPTHS:
            states.append(self.steps[min(h, len(self.steps))-1][1] if self.steps else states[0])
            costs.append(self.steps[h-1][0] if len(self.steps) >= h else end-self.start-1)
        return np.stack([self.first, *states]), np.array(costs), len(self.steps), self.next is not None


def capture():
    from model import CHANGES
    require(not CACHE.exists() and tuple(CHANGES) == FEATURES, 'Prior capture or changed mechanics targets')
    with forks.pilot.EXE.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == forks.pilot.SIM, 'Changed simulator')
    m = forks.manifest(credit.ROOT, credit.PIN)
    n = m['games']
    def read(name):
        return json.loads(checked(credit.ROOT/name, m['hashes'][name]))
    parts = []
    for lane in (0, 1):
        base, _, _ = forks.fixture.tape(forks.fixture.ARCHIVE, 'a'+str(lane))
        spec = json.loads(base.read_bytes())
        spec.update(games=n, parallel=min(n, spec['parallel']), pairs=spec['pairs'][:n])
        deals = f'deals-{lane}.json'
        require(read(deals) == spec, 'Changed paired registrations')
        original = json.loads(base.with_suffix('.choices.json').read_bytes())[:n]
        indices = None
        branches = []
        for draw, move in forks.BRANCHES:
            stem = f'{lane}-{draw}-{move}'
            data, audit = read(stem+'.json'), read(stem+'.audit.json')
            tracks = {i: PathTargets(r) for i, r in enumerate(data['roots']) if r is not None}
            if indices is None:
                indices = list(tracks)
            require(indices == list(tracks), 'Changed root set')
            def observe(i, index, raw):
                if i in tracks:
                    tracks[i].step(index, raw)
            forks.branch(credit.ROOT/deals, original, lane, draw, move, data, audit, observe_step=observe)
            values = [track.finish(len(data['choices'][i])) for i, track in tracks.items()]
            branches.append(dict(zip(('states', 'cost', 'reached', 'valid'), map(np.stack, zip(*values)))))
        parts.append({k: np.stack([d[k] for d in branches], axis=1) for k in branches[0]})
    out = {k: np.concatenate([p[k] for p in parts]) for k in parts[0]}
    require((out['states'][:, :, 0] == out['states'][:, :1, 0]).all(), 'Mismatched starting resources')
    with CACHE.open('xb') as f:
        np.savez_compressed(f, **out, source=credit.PIN, features=FEATURES)
    print(json.dumps(dict(sha256=sha256(CACHE.read_bytes()).hexdigest(), games=8*n,
                          roots=len(out['states']))))


def score(states, reached, available, weights):
    """Repeated difference across independent draws estimates persistent effect."""
    n = len(states)
    require(states.shape == (n, 4, 6, len(FEATURES)) and reached.shape == available.shape == (n, 4)
            and weights.shape[1] == n and (states[:, :, 0] == states[:, :1, 0]).all(),
            'Changed branch order or width')
    delta = np.arcsinh(states[:, :, 1:].astype(float)-states[:, :, :1])
    # The same policy randomness is used for both moves inside each pair.
    gaps = delta[:, 1::2]-delta[:, ::2]
    signal = (gaps[:, 0]*gaps[:, 1]).sum(-1)
    energy = (gaps**2).sum(-1).mean(1)
    survives = (energy > 0)
    common = (reached >= 4).all(axis=1)
    complete = np.column_stack([available.all(1), *[(reached >= h).all(1) for h in DEPTHS]])
    out = {}
    for j, label in enumerate(NAMES):
        ok = complete[:, j]
        comparison = common if j <= 3 else ok
        require(ok.any() and comparison.any(), 'No complete positions')
        # Difference against the current next-row target on identical roots.
        x = (signal[:, j]-signal[:, 0])*comparison
        denom = weights @ comparison.astype(float)
        require((denom > 0).all(), 'Empty complete-case resample')
        diff = (weights @ x)/denom
        keep = comparison & ~survives[:, 0]
        out[label] = dict(reached=int(ok.sum()), changed=int((survives[:, j] & ok).sum()),
                          retained=int(comparison.sum()), new=int((keep & survives[:, j]).sum()),
                          signal=float(signal[comparison, j].mean()), energy=float(energy[comparison, j].mean()),
                          new_signal=float(signal[keep, j].sum()/comparison.sum()),
                          gain=float(x.sum()/comparison.sum()), paired95=np.quantile(diff, [.025, .975]).tolist(),
                          last_seen_gain=float((signal[:, j]-signal[:, 0])[complete[:, 0]].mean()))
    return out


def report():
    from io import BytesIO
    rows = list(credit.records())
    with np.load(BytesIO(checked(CACHE, PIN)), allow_pickle=False) as data:
        require(data['source'].item() == credit.PIN and tuple(data['features']) == FEATURES
                and len(rows) == len(data['states']), 'Changed branch sample')
        result = {}
        for seat in forks.pilot.SIDES:
            idx = [i for i, r in enumerate(rows) if r[1] == seat]
            p = np.array([rows[i][2] for i in idx])[:, None]
            costs = data['cost'][idx].reshape(len(idx), 2, 2, 4).mean(axis=1)
            both = p*costs[:, 0] + (1-p)*costs[:, 1]
            favorite = np.where(p > .5, (1-p)*costs[:, 1], p*costs[:, 0])
            keys = {}
            groups = [keys.setdefault(rows[i][0], len(keys)) for i in idx]
            n = len(keys)
            weights = np.random.default_rng(755).multinomial(n, np.full(n, 1/n), size=4000)[:, groups]
            result[seat] = dict(roots=len(idx), pairs=n,
                                extra_both=both.mean(0).tolist(), extra_favorite=favorite.mean(0).tolist(),
                                effects=score(data['states'][idx], data['reached'][idx], data['valid'][idx], weights))
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    task = parser.add_mutually_exclusive_group(required=True)
    task.add_argument('--capture', action='store_true')
    task.add_argument('--read', action='store_true')
    if parser.parse_args().capture:
        capture()
    else:
        print(json.dumps(report(), allow_nan=False))
