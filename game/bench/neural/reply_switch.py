"""Check both sides of E1529's first proposed substitution.

The release replay records two public signatures, including a hypothetical
alternative. Independently replay the plan that actually selects that move.
Require the full archived real trace, same forecast values to 1e-5, and
the observed first substitution on each path before scoring.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import time

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reply_menu as menu
from reply_menu import first, study, replay, require, save

OUTPUT = first.ROOT/'reply-switch-e1529'


def validate(proposed, executed):
    # With the plan active, Probe records the move taken first. The
    # hypothetical alternative to that move is immaterial here.
    if proposed is None:
        require(executed is None, 'Changed reachability')
        return 0
    require(executed is not None and proposed[1] == executed[0], 'Changed first switch')
    return 1


def audit(sim, live, actor, grid, start, seed, rows, previews, original):
    jobs, indices = [], []
    for i, (job, row, item) in enumerate(zip(first.schedule(grid, start), rows, original, strict=True)):
        mask = row['choices']['both'] & 15
        require((item is not None) == (bool(mask) and not row['issue']), 'Missing proposal')
        if item:
            jobs.append(dict(**job, code=row['choices']['both'] >> 4,
                             starts=row['starts'], mask=mask, suffix=mask))
            indices.append(i)
    checks = dict(lines=len(indices), real=0, simulated=0, max_error=0.)
    if jobs:
        config = dict(seed=seed, jobs=jobs, limit=3000)
        forecast, _ = menu.play(sim, actor, dict(**config, worlds=4))
        actual, _ = menu.play(live, actor, dict(**config, worlds=0))
        for i, f, a in zip(indices, forecast, actual, strict=True):
            row, item = rows[i], original[i]
            require(replay.agrees(row, 'both', a) and f['root'] == a['root'], 'Changed plan trace')
            code = row['choices']['both']
            j = 8*row['starts'].index(code >> 4) + study.EXTEND.index(code & 15)
            error = float(np.max(np.abs(np.asarray(f['values'])-previews[i]['two'][j])))
            require(error <= 1e-5, 'Changed planned forecasts')
            checks['max_error'] = max(checks['max_error'], error)
            checks['real'] += validate(item['actual'], a['pair'])
            for candidate, action in zip(item['forecast'], f['pairs'], strict=True):
                checks['simulated'] += validate(candidate, action)
    return checks


def meta(header, grid, start):
    path = menu.OUTPUT/f'{grid}-{start}.json'
    raw = path.read_bytes()
    data = json.loads(raw)
    require(data['meta'] == dict(**header, grid=grid, start=start), 'Wrong menu source')
    return dict(source=sha256(raw).hexdigest(), code=sha256(
        Path(__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest()), data['result']


def run(grid, shard, pilot=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and torch.get_num_threads() == 1, 'CPU only')
    torch.manual_seed(1517)
    torch.use_deterministic_algorithms(True)
    header = menu.inputs()
    evidence, weights, bun = first.pins(grid)
    actor = menu.Actions(first.policy(weights.absolute(), evidence['runner'], 'manual-compact-9-pass'))
    seed = 'click-dev-e1517-'+grid
    OUTPUT.mkdir(exist_ok=True)
    deadline = time.monotonic()+2700
    with first.worker(bun, first.SCRIPTS[1]) as sim, first.worker(bun, first.SCRIPTS[1]) as live:
        for start in range(shard*first.WIDTH, 2*first.WIDTH if pilot else 144, 2*first.WIDTH):
            path = OUTPUT/f'{grid}-{start}.json'
            while not (menu.OUTPUT/path.name).exists():
                require(time.monotonic() < deadline, 'Menu batch overdue')
                time.sleep(5)
            stamp, original = meta(header, grid, start)
            if not path.exists():
                rows = study.verify(study.OUTPUT, grid, start, first.OUTPUT, evidence, seed)
                pre = json.loads((study.OUTPUT/f'{grid}-{start}.preview.json').read_bytes())
                checks = audit(sim, live, actor, grid, start, seed, rows, pre['previews'], original)
                save(path, dict(meta=stamp, checks=checks), exclusive=True)
            require(json.loads(path.read_bytes())['meta'] == stamp, 'Changed audit log')
            print(grid, start, flush=True)
    require(header == menu.inputs() and first.pins(grid)[0] == evidence, 'Runtime changed')


def report():
    header = menu.inputs()
    records = []
    for grid in 'ab':
        for start in range(0, 144, first.WIDTH):
            stamp, _ = meta(header, grid, start)
            data = json.loads((OUTPUT/f'{grid}-{start}.json').read_bytes())
            require(data['meta'] == stamp, 'Audit does not match menu')
            records.append(data['checks'])
    return dict(digest=replay.pin(OUTPUT), max_error=max(r['max_error'] for r in records),
                **{k: sum(r[k] for r in records) for k in ('lines', 'real', 'simulated')})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b', 'report'))
    cli.add_argument('shard', choices=(0, 1), type=int, nargs='?')
    cli.add_argument('--pilot', action='store_true')
    args = cli.parse_args()
    if args.grid == 'report':
        print(json.dumps(report(), sort_keys=True, allow_nan=False))
    else:
        run(**vars(args))
