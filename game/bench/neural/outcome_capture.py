"""E877. Add structured future evidence to E588 without refitting or replaying its model.

Run once on CPU with the training Python from game/. Use --check after that.
Replay the original audited Rust input frames. Save only the voluntary seats'
pre-action resources and board aggregates. No logs, labels or policy changes.
"""
import argparse
from hashlib import file_digest
from io import BytesIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require, digest
from effect_paths import FEATURES
from future_board import physical
from menu_gradient import PINS, reply
from native_replay import replay

CACHE = Path('.neural/outcomes-e877.npz')
PIN = '57c90ced8cf384dd83dfa3819cdf72dc5cb2793636b48dde505898830dd50244'
ZONES = (13, 15, 16, 17)


def aggregate(state, board):
    counts = [0]*len(ZONES)
    marks = [0]*5
    for piece in physical(board):
        counts[ZONES.index(piece[0])] += 1
        for i, count in enumerate(piece[4:]):
            marks[i] += count
    return [int(state[i]) for i in FEATURES] + counts + marks


def observe(path, data):
    values = []
    include = set(data['game'].tolist())

    def collect(batch):
        for item in batch:
            game = item['i']
            if game not in include:
                continue
            row = np.frombuffer(item['row'], dtype='<i2')
            n, width, picked, reward, seat = map(int, row[:5])
            require((picked, reward) == (-1, 0) and item['side'] == reply.SIDES[seat]
                    and len(row) == 52+n*33+width*36 and np.all(row[-n:] == -1), 'Unexpected labels')
            if width == 1:
                continue
            i = len(values)
            require(i < len(data['game']) and (game, seat, width, row[7]) ==
                    tuple(data[k][i] for k in ('game', 'seat', 'count', 'phase')), 'Changed E588 order')
            values.append(aggregate(row[4:52], row[52:52+n*32].reshape(n, 32)))

    info = replay(path, reply.EXE, observe=collect)
    require(info['complete'] == 432 and not info['recovered'] and len(values) == len(data['game']),
            'Incomplete observation evidence')
    return np.array(values, dtype='<i4')


def capture():
    require(not CACHE.exists(), 'Use --check on the existing observations')
    with reply.EXE.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == reply.SIM, 'Changed E509 actor')
    arrays = {}
    for name, pin in PINS.items():
        files = reply.transfer.inputs(name, reply.ROOT)
        lanes, _ = reply.read(name, reply.DEST/(name+'.npz'), pin)
        with TemporaryDirectory() as tmp:
            for i, data in enumerate(lanes):
                path = Path(tmp)/f'{i}.json'
                for suffix in ('.json', '.choices.json', '.audit.json'):
                    path.with_suffix(suffix).write_bytes(files[f'lane{i}/0000'+suffix])
                arrays[f'{name}-{i}'] = observe(path, data)
                print(name, i, len(data['game']), flush=True)
        del files, lanes
    buffer = BytesIO()
    np.savez(buffer, inputs=json.dumps(PINS, sort_keys=True), **arrays)
    raw = buffer.getvalue()
    require(digest(raw) == PIN, 'Changed E877 source or observations')
    with CACHE.open('xb') as out:
        out.write(raw)
    print(PIN)


def read():
    raw = CACHE.read_bytes()
    require(digest(raw) == PIN, 'Changed E877 capture')
    with np.load(BytesIO(raw), allow_pickle=False) as tables:
        require(json.loads(tables['inputs'].item()) == PINS, 'Changed E588 sources')
        result = [[tables[f'{name}-{i}'] for i in (0, 1)] for name in PINS]
    require(all(a.ndim == 2 and a.dtype == np.dtype('<i4') and a.shape[1] == len(FEATURES)+9
                for lanes in result for a in lanes), 'Unexpected board layout')
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--check', action='store_true')
    if cli.parse_args().check:
        print(sum(len(a) for pair in read() for a in pair), 'observations')
    else:
        capture()
