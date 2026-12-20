"""E875. Which physical changes survive independent continuation draws in E581?

From game/ with CPU Python and NumPy, --capture replays the pinned evidence
once. --read validates the resulting cache without replay. A cross-draw inner
product estimates a squared action contrast conditional on the same deal,
including its hidden cards. It does not measure policy strength or whether
the root observation contains enough information to predict the contrast.
Require both moves under both draws to reach each horizon. Intervals are
pointwise 4,000-draw bootstraps grouped by the pair of registered lists.
"""
import argparse
from collections import Counter
from hashlib import file_digest, sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import branch_credit as credit
import effect_paths as effects
import fork_report as forks
from stream_fixture import checked, require


CACHE = Path('.neural/future-board-e875/boards.json')
PIN = 'c169cd3a5cf4b46a1c4272d5bf04db7e2cd42d743d9e2fd0a13ca03f9146fce7'
HORIZONS = ('next', 1, 2, 4, 8, 16, 32)


def physical(board):
    """Only the rig, ice, roots and pieces hosted on those zones.

    Mask even remembered facedown prints. Pool remote labels so closing a
    remote cannot rename the rest. Root order is immaterial. Keep ice depth,
    rezzed and facedown flags, advancement, power and virus counters. Ignore
    credit counters, focus, current run, prior moves, text and remembered facts.
    """
    pieces = []
    live = set()
    for address, row in enumerate(board, 1):
        zone = int(row[1])
        if zone == 17:
            if int(row[20]) not in live:
                continue
        elif zone not in (13, 15, 16):
            continue
        live.add(address)
        card, _, site, pos, _, rez, down, adv, _, power, virus = map(int, row[:11])
        pieces.append((zone, 0 if down else card, min(site, 4), pos if zone == 15 else 0,
                       rez, down, adv, power, virus))
    return sorted(pieces)


class BoardPath:
    def __init__(self, root):
        self.start = root['index']
        self.seat = forks.pilot.SIDES.index(root['seat'])
        self.count = 0
        self.path = [None] * (1 + len(HORIZONS))

    def step(self, index, raw):
        if index < self.start or self.count == HORIZONS[-1]:
            return
        # Manual.receive validates shape, withheld picks and absent private
        # labels. The header determines eligibility only, never target values.
        n, menu, _, _, seat = forks.HEADER.unpack_from(raw)
        if seat != self.seat:
            return
        if index == self.start:
            slots = [0]
        else:
            slots = [] if self.path[1] is not None else [1]
            if menu > 1:
                self.count += 1
                if self.count in HORIZONS:
                    slots.append(1 + HORIZONS.index(self.count))
        if slots:
            x = np.frombuffer(raw, dtype='<i2', count=52 + n * 32)
            board = x[52:].reshape(n, 32)
            # A separate diagnostic, never incorporated into the board vector.
            state = x[4:52]
            frame = dict(pieces=physical(board), resources=state[list(effects.FEATURES)].tolist())
            for j in slots:
                self.path[j] = frame


def validate(paths, records):
    """Cross-check every available overlap against the independent E755 capture."""
    require(len(records) == len(paths) == 211 and forks.BRANCHES == [(0, 0), (0, 1), (1, 0), (1, 1)],
            'Unexpected E581 sample or ordering')
    with np.load(BytesIO(checked(effects.CACHE, effects.PIN)), allow_pickle=False) as data:
        require(data['source'].item() == credit.PIN and tuple(data['features']) == effects.FEATURES
                and HORIZONS[1:5] == effects.DEPTHS, 'Wrong E755 source or layout')
        states, valid, reached = data['states'], data['valid'], data['reached']
    for i, (branches, record) in enumerate(zip(paths, records, strict=True)):
        for k, (path, forecasts) in enumerate(zip(branches, record[4], strict=True)):
            require(len(path) == 1 + len(HORIZONS) and path[0] is not None and path[0] == branches[0][0]
                    and (path[1] is not None) == valid[i, k] and min(8, len(forecasts)) == reached[i, k],
                    'Changed root or next-row coverage')
            for j, frame in enumerate(path):
                if j > 1:
                    require((frame is not None) == (len(forecasts) >= HORIZONS[j-1]), 'Wrong horizon')
                if frame is not None and j < states.shape[2]:
                    require(frame['resources'] == states[i, k, j].tolist(), 'Mismatch against E755')


def capture():
    require(not CACHE.exists(), 'Refusing to repeat a capture')
    records = list(credit.records())
    with forks.pilot.EXE.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == forks.pilot.SIM, 'Changed simulator')
    manifest = forks.manifest(credit.ROOT, credit.PIN)
    n = manifest['games']

    def read(name):
        return json.loads(checked(credit.ROOT/name, manifest['hashes'][name]))

    paths = []
    steps = 0
    for lane in (0, 1):
        base, _, _ = forks.fixture.tape(forks.fixture.ARCHIVE, 'a'+str(lane))
        spec = json.loads(base.read_bytes())
        spec.update(games=n, parallel=min(n, spec['parallel']), pairs=spec['pairs'][:n])
        deals = f'deals-{lane}.json'
        require(read(deals) == spec, 'Changed paired registrations')
        original = json.loads(base.with_suffix('.choices.json').read_bytes())[:n]
        branches = []
        for draw, move in forks.BRANCHES:
            stem = f'{lane}-{draw}-{move}'
            data, audit = read(stem+'.json'), read(stem+'.audit.json')
            tracks = {i: BoardPath(root) for i, root in enumerate(data['roots']) if root is not None}
            require(not branches or branches[0].keys() == tracks.keys(), 'Changed interventions')

            def observe(i, index, raw):
                if i in tracks:
                    tracks[i].step(index, raw)

            forks.branch(credit.ROOT/deals, original, lane, draw, move, data, audit, observe_step=observe)
            steps += sum(row['steps'] for row in audit)
            branches.append(tracks)
        paths.extend([[branch[i].path for branch in branches] for i in branches[0]])
    validate(paths, records)
    raw = json.dumps(dict(source=credit.PIN, horizons=HORIZONS, paths=paths), separators=(',', ':')).encode()
    require(sha256(raw).hexdigest() == PIN, 'Changed board capture')
    CACHE.parent.mkdir(exist_ok=True)
    with CACHE.open('xb') as f:
        f.write(raw)
    print(json.dumps(dict(sha256=sha256(raw).hexdigest(), games=n*8, roots=len(paths), steps=steps)))


def contrast(frames, width):
    """Each draw compares move 1 with move 0 using common policy randomness."""
    gaps = []
    for a, b in (frames[:2], frames[2:]):
        gap = Counter(tuple(piece[:width]) for piece in b['pieces'])
        # Counter subtraction with '-' would discard the negative entries.
        gap.subtract(tuple(piece[:width]) for piece in a['pieces'])
        gaps.append(gap)
    dot = sum(v * gaps[1][key] for key, v in gaps[0].items())
    energy = sum(v*v for gap in gaps for v in gap.values()) / 2
    return dot, energy


def score(paths, weights, probability, width):
    n = len(paths)
    stats = np.zeros((n, len(HORIZONS), 2))
    complete = np.zeros((n, len(HORIZONS)), bool)
    same = np.zeros_like(complete)
    for i, branches in enumerate(paths):
        for j, frames in enumerate(list(zip(*branches, strict=True))[1:]):
            if None in frames:
                continue  # No padding with terminal or previous boards.
            complete[i, j] = True
            stats[i, j] = contrast(frames, width)
            same[i, j] = all(a['resources'] == b['resources'] for a, b in (frames[:2], frames[2:]))
    signal, energy = stats.transpose(2, 0, 1)
    supported = np.minimum(probability, 1-probability) >= .1
    result = {}
    for j, h in enumerate(HORIZONS):
        keep = complete[:, j]
        size = int(keep.sum())
        require(size and complete[keep, 0].all(), 'No complete roots or missing first board')
        denom = weights @ keep.astype(float)
        require((denom > 0).all(), 'Empty complete-case resample')

        def summary(values):
            x = values * keep
            return dict(mean=float(x.sum()/size),
                        paired95=np.quantile((weights @ x)/denom, [.025, .975]).tolist())

        def subset(mask):
            # Contribution per complete root, including zero outside this
            # subset. These descriptive strata depend on continuation draws.
            return dict(count=int((mask & keep).sum()), positive=int((mask & (signal[:, j] > 0)).sum()),
                        contribution=summary(mask * signal[:, j]))

        total = float(energy[keep, j].sum())
        # Under the frozen stochastic policy, the reduction in expected
        # squared board error from access to the root action is p(1-p)
        # times the squared contrast for an oracle that also knows the deal.
        oracle = probability*(1-probability)*signal[:, j]
        result[h] = dict(reached=size, changed=int((energy[:, j] > 0).sum()),
                         positive=int((signal[:, j] > 0).sum()), negative=int((signal[:, j] < 0).sum()),
                         signal=summary(signal[:, j]), energy=total/size,
                         share=float(signal[:, j].sum()/total) if total else None,
                         gain_over_next=summary(signal[:, j]-signal[:, 0]),
                         oracle=summary(oracle),
                         oracle_without_three_largest=float(np.sort(oracle[keep])[:-3].mean()),
                         both_at_least_ten_percent=subset(supported),
                         same_resources=subset(same[:, j]), same_next=subset(energy[:, 0] == 0))
    return result


def report():
    data = json.loads(checked(CACHE, PIN))
    require(data['source'] == credit.PIN and tuple(data['horizons']) == HORIZONS, 'Changed source')
    rows = list(credit.records())
    validate(data['paths'], rows)
    results = {}
    for seat in forks.pilot.SIDES:
        idx = [i for i, row in enumerate(rows) if row[1] == seat]
        paths = [data['paths'][i] for i in idx]
        keys = {}
        groups = [keys.setdefault(rows[i][0], len(keys)) for i in idx]
        n = len(keys)
        weights = np.random.default_rng(875).multinomial(n, np.full(n, 1/n), size=4000)[:, groups]
        probability = np.asarray([rows[i][2] for i in idx])
        results[seat] = dict(roots=len(idx), registrations=n,
                             physical=score(paths, weights, probability, 9),
                             zone_counts=score(paths, weights, probability, 1))
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    task = parser.add_mutually_exclusive_group(required=True)
    task.add_argument('--capture', action='store_true')
    task.add_argument('--read', action='store_true')
    if parser.parse_args().capture:
        capture()
    else:
        print(json.dumps(report(), allow_nan=False))
