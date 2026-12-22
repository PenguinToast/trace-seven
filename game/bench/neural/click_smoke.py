"""E1272. Exercise the order objective on the CPU with the E902 fixture.

Use click_smoke.py from operator game/ with CUDA hidden. The weights
are the lower-rate Reach A endpoint. Use synthetic behavior only for
this wiring check. Do not save any resulting optimizer or policy.
"""
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import click_overlay as order
import click_stage
from sequence_overlay import render
import future_smoke as smoke


PARENT = '5ad54e8d0ade79ee0ffd532ff5140bacdc3c18b88c151031ca66c5496223ba25'


def exercise():
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    raw = regular(Path('.neural/reach-field-e1239/weights')/(PARENT+'.pt')).read_bytes()
    require(sha256(raw).hexdigest() == PARENT, 'Wrong endpoint')
    initial = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')
    require(initial['metadata']['teacher_free'] is True and initial['optimizer']
            and initial['config'] == dict(width=192, depth=3, mechanics=True), 'Wrong history')
    render('native.py', (smoke.SOURCE/'native.py').read_bytes())
    layout, results, audit = smoke.batch()
    receipt = click_stage.stage(layout.cache, results)
    require(receipt['stats']['nonzero'] > 0, 'No order signal')
    print('Staged', json.dumps(receipt, sort_keys=True), flush=True)
    control = smoke.run(layout, None, initial)
    with patch.object(smoke, 'Forecast', order.OrderForecast):
        probe, shared = [smoke.run(layout, mode, initial, render=render)
                         for mode in ('probe', 'shared')]
    for key in ('model', 'optimizer'):
        require(control[key] == probe[key] and shared[key] != control[key], 'Unexpected PPO influence')
    for a, b, c in zip(control['passes'], probe['passes'], shared['passes'], strict=True):
        require(a == {k: v for k, v in b.items() if k != 'forecast'}
                and b['forecast']['eligible'] == c['forecast']['eligible'] > 0
                and b['forecast']['zero_error'] == c['forecast']['zero_error'] > 0
                and b['forecast']['steps'] == c['forecast']['steps'], 'Unmatched order training')
    return dict(parent=PARENT, rows=audit['rows'], receipt=receipt, control=control, probe=probe, shared=shared)


if __name__ == '__main__':
    print(json.dumps(exercise(), sort_keys=True, allow_nan=False))
