"""E1529. Restore original live batch shape for a failed menu capture.

Run reply_batch.py GRID START only for a missing batch, then resume its
shard. Never replace an archived menu or switch. Require all eight old
trajectories and verify both sides of the switch in the same batch.
"""
from argparse import ArgumentParser
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reply_menu as menu
from reply_menu import first, study, replay, require, save
from reply_switch import validate


def run(grid, start, switch=False):
    require(start in range(0, 144, first.WIDTH) and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and torch.get_num_threads() == 1, 'Wrong batch or CPU setup')
    torch.manual_seed(1517)
    torch.use_deterministic_algorithms(True)
    header = menu.inputs()
    evidence, weights, bun = first.pins(grid)
    actor = menu.Actions(first.policy(weights.absolute(), evidence['runner'], 'manual-compact-9-pass'))
    seed = 'click-dev-e1517-'+grid
    path = menu.OUTPUT/f'{grid}-{start}.json'
    require(path.exists() == switch, 'Wrong original batch')
    rows = study.verify(study.OUTPUT, grid, start, first.OUTPUT, evidence, seed)
    jobs = first.schedule(grid, start)
    pre = json.loads((study.OUTPUT/f'{grid}-{start}.preview.json').read_bytes())
    batch = [dict(**job, code=m >> 4, suffix=m & 15, mask=m & 15 if arm != 'release'
                  else r['choices']['both'] & 15)
             for job, r in zip(jobs, rows, strict=True) for arm in study.ARMS for m in (r['choices'][arm],)]
    with first.worker(bun, first.SCRIPTS[1]) as live:
        actual, _ = menu.play(live, actor, dict(seed=seed, jobs=batch, worlds=0, limit=3000))
    real = []
    for i, row in enumerate(rows):
        group = dict(zip(study.ARMS, actual[8*i:8*i+8], strict=True))
        require(all(replay.agrees(row, arm, got) for arm, got in group.items()), 'Live batch drift')
        require(group['release']['value'] == group['both']['value'], 'Changed visible reply')
        validate(group['release']['pair'], group['both']['pair'])
        real.append(group['both' if switch else 'release'])
    indices = [i for i, r in enumerate(rows) if r['choices']['both'] & 15]
    batch = [dict(**jobs[i], code=rows[i]['choices']['release'] >> 4, starts=rows[i]['starts'],
                  mask=rows[i]['choices']['both'] & 15, suffix=(rows[i]['choices']['both'] & 15) if switch else 0)
             for i in indices]
    with first.worker(bun, first.SCRIPTS[1]) as sim:
        forecast, _ = menu.play(sim, actor, dict(seed=seed, jobs=batch, worlds=4, limit=3000))
    result = [None]*len(rows)
    for i, f in zip(indices, forecast, strict=True):
        code = rows[i]['choices']['both' if switch else 'release']
        base = 8*rows[i]['starts'].index(code >> 4)+study.EXTEND.index(code & 15)
        error = float(np.max(np.abs(np.asarray(f['values'])-pre['previews'][i]['two'][base])))
        require(f['root'] == real[i]['root'] and error <= 1e-5, 'Forecast mismatch')
        require((real[i]['pair'] is not None) == bool(rows[i]['both']['changes'][1]), 'Different switch')
        result[i] = dict(actual=real[i]['pair'], forecast=f['pairs'], error=error)
    require(header == menu.inputs() and first.pins(grid)[0] == evidence, 'Changed runtime')
    if switch:
        import reply_switch
        stamp, original = reply_switch.meta(header, grid, start)
        checks = dict(lines=len(indices), real=0, simulated=0, max_error=0.)
        for i in indices:
            checks['max_error'] = max(checks['max_error'], result[i]['error'])
            checks['real'] += validate(original[i]['actual'], result[i]['actual'])
            for a, b in zip(original[i]['forecast'], result[i]['forecast'], strict=True):
                checks['simulated'] += validate(a, b)
        save(reply_switch.OUTPUT/path.name, dict(meta=stamp, checks=checks, original_batch=True), exclusive=True)
    else:
        meta = dict(**header, grid=grid, start=start)
        save(path, dict(meta=meta, result=result, original_batch=True), exclusive=True)
    print(grid, start, 'verified original trajectories', len(actual))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('start', type=int)
    cli.add_argument('--switch', action='store_true')
    run(**vars(cli.parse_args()))
