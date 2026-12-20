"""E744. Pin fresh seat histories from a different pair of Scratch lineages.

Replay only the published choices against the independent TypeScript hashes.
Keep the first 16 observations of each seat, including forced responses.
There are no result words, target labels or sampled actions in this cache.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from stream_fixture import require

ROOT = Path('.neural/runner-e726/control/graph/a-graph')
TAPE = ROOT/'0000.json'
PINS = {'.json': '28503415100beb41425743e4fb7387207377381fcadc3ec88a242fb50559edb9',
        '.choices.json': '7e59982f2d3e00498a96a99b988f38fd9909f46eac0599d49e6d45dc02c8c7b7',
        '.audit.json': '4ff2d4720db6cecf04cfc3e5755e3b3895cd33b9e6401f3f1559ec64f38c2838'}
ARCHIVE = Path('.neural/openings-e744.npz')
STEPS = 16


def workload():
    for suffix, digest in PINS.items():
        require(sha256(TAPE.with_suffix(suffix).read_bytes()).hexdigest() == digest, 'Changed E726 history')
    return json.loads(TAPE.read_bytes())['pairs']


def split(pairs, lengths):
    # Decide inclusion by complete seat histories and unique printed lists.
    # The seed is unrelated to either optimizer or random target.
    seen, games = set(), []
    for i in np.random.default_rng(744).permutation(430):
        key = tuple((d['identity'], tuple(sorted(d['cards'].items()))) for d in pairs[i])
        if key not in seen and min(lengths[i]) >= STEPS:
            seen.add(key)
            games.append(int(i))
    require(len(games) >= 128, 'Insufficient different matchups')
    return games[:128]


def visible(raw, seat):
    row = np.frombuffer(raw, '<i2')
    pieces, moves = map(int, row[:2])
    end = 4 + 48 + pieces*32 + moves*36
    require(pieces > 0 and moves > 0 and len(row) >= end and tuple(row[2:5]) == (-1, 0, seat),
            'Malformed compact 9 training row')
    return row[:end].copy()


def fingerprint(ids, sizes, rows):
    return sha256(ids.tobytes()+sizes.tobytes()+rows.tobytes()).hexdigest()


def capture():
    from native_replay import replay
    from runner_trial import EXE, EXE_SHA
    pairs = workload()
    require(sha256(EXE.read_bytes()).hexdigest() == EXE_SHA and not ARCHIVE.exists(), 'Wrong actor or existing capture')
    seats = [[[], []] for _ in pairs]

    def collect(batch):
        for b in batch:
            s = ('corp', 'runner').index(b['side'])
            dst = seats[b['i']][s]
            if len(dst) < STEPS:
                dst.append(visible(b['row'], s))

    proof = replay(TAPE, EXE, observe=collect)
    require(proof['complete'] == len(pairs) == 432 and proof['recovered'] == 0 and pairs == workload(),
            'Incomplete E726 replay')
    ids = np.asarray(split(pairs, [[len(v) for v in g] for g in seats]), dtype='<i4')
    selected = [r for i in ids for seat in seats[i] for r in seat]
    sizes = np.array([len(r) for r in selected], dtype='<i4')
    rows = np.concatenate(selected)
    with ARCHIVE.open('xb') as file:
        np.savez_compressed(file, ids=ids, sizes=sizes, rows=rows)
    print(json.dumps(dict(proof=proof, sha256=fingerprint(ids, sizes, rows), selected=len(selected),
                          voluntary=sum(int(r[1] > 1) for r in selected))))


if __name__ == '__main__':
    capture()
