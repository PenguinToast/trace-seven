"""Measure opportunity for stratification on two pinned openings without new self-play."""
import json
from pathlib import Path
import sys
from time import perf_counter

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from frame_records_bench import BASE, EXE, EXE_SHA, PINS
from page_bench import replay
from dual_report import digest, require
from stratified_draws import DrawBook, SIZE
from wire import words


def measure(arm):
    root = BASE/'control'
    schedule = (root/(arm+'.json')).read_bytes()
    require(digest(schedule) == PINS[arm] and digest(EXE.read_bytes()) == EXE_SHA, 'Changed E726 inputs')
    path = root/'graph'/(arm+'-graph')/'0000.json'
    spec = json.loads(path.read_bytes())
    require(all(spec[k] == v for k, v in dict(json.loads(schedule)['rounds'][0], parallel=384).items()),
            'Changed opening')
    rng = np.random.default_rng(811)
    book = DrawBook(811, spec['seed'])
    elapsed = 0.
    total = changed = 0
    check = {}

    def observe(frame):
        nonlocal elapsed, total, changed
        rows = [words(x['row']) for x in frame]
        seats = [(x['i'], x['side']) for x in frame]
        raw = rng.integers(SIZE, size=len(rows)).astype(np.float32)*(1./SIZE)
        start = perf_counter()
        mixed = book.mix(seats, rows, raw)
        elapsed += perf_counter()-start
        total += len(mixed)
        changed += int((mixed != raw).sum())
        for s, v in zip(seats, mixed, strict=True):
            check.setdefault(s, []).append(v)
    info = replay(path, EXE, observe=observe)
    require(info['complete'] == 432 and not info['recovered'], 'Expected complete E726 replay')
    receipt = book.seal()
    ids = list(reversed(range(432)))
    retry = book.retry(ids)
    for (i, side), expected in check.items():
        args = [(431-i, side)]*len(expected)
        got = retry(args, [None]*len(args), np.zeros(len(args), np.float32))
        require(np.array_equal(expected, got), 'Different subset uniforms')
    return dict(arm=arm, total=total, changed=changed, seconds=elapsed, **receipt)


if __name__ == '__main__':
    for name in 'ab':
        print(json.dumps(measure(name)), flush=True)
