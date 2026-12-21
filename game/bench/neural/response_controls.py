"""Play only E1187's unchanged parents on the two locked development grids.

Use the trusted operator CPU interpreter from game/. A warm invocation
verifies the same fixed cell inputs and never simulates a completed cell.
"""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels
from checkpoint_window import regular
import controls
import cross_field
import response_grid as grid
import response_plan as plan
from response_trial import STUDY
from response_plan import canonical, digest, require


ROOT = Path('.neural/response-field-e1187')
WEIGHTS = Path('.neural/sustain-field-e1148/weights')
REFERENCE = 'c86ef3b305af00926cc26d3e348f7c49ea462594dfbda569af3393f2c782971b'
ACTOR = '01b226aa3641c138a4151d899b6068cdb55ec05a56f056fbe98936ec43bd4e3f'


def reference():
    field = circuit_panels.study(sustain=True)
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and field.reference() == REFERENCE and cross_field.player_id() == ACTOR, 'Changed E1187 evaluator')
    return (field.source/circuit_panels.SOURCE).resolve(strict=True)


def inputs(origin):
    parents = plan.parents()
    other, = set(plan.ACTIVE)-{origin}
    order = [origin, *plan.ACTIVE[origin], other]
    pins = {key: parents[name]['checkpoint'] for key, name in zip(('parent', *grid.RUNNERS), order, strict=True)}
    require(len(set(pins.values())) == 4, 'Overlapping player weights')
    runtime = dict(bun=controls.runtime_identity('bun'), torch=str(torch.__version__), threads=1)
    require(runtime['bun']['sha256'] == grid.support.BUN and runtime['bun']['version'] == '1.4.4',
            'Changed Bun runtime')
    return dict(study=STUDY, pins=pins, actor=ACTOR, reference=REFERENCE, seed=plan.EVAL[origin],
                through=plan.ROUNDS, games=grid.SIZE, temperature=.6, deals=f'response-e1187-{origin}-dev',
                runtime=runtime)


def fixed_file(file, data):
    raw = canonical(data)
    if not file.exists():
        with file.open('xb') as f:
            f.write(raw)
    require(regular(file).read_bytes() == raw, 'Changed existing file '+file.name)


def play(root, weights, source, through, pairs):
    cmd = [sys.executable, '-IB', '-u', str(cross_field.PLAYER.resolve(strict=True)),
           str(root.resolve(strict=True)), str(weights.resolve(strict=True)), str(through), json.dumps(pairs)]
    subprocess.run(cmd, cwd=source, check=True)


def controls_for(origin, source):
    spec = inputs(origin)
    for pin in spec['pins'].values():
        require(digest(regular(WEIGHTS/(pin+'.pt')).read_bytes()) == pin, 'Different Scratch parent')
    root = ROOT/origin
    root.mkdir(parents=True, exist_ok=True)
    require(root.resolve() == root.absolute(), 'Linked results folder')
    fixed_file(root/'inputs-0.json', dict(spec=spec))
    pairs = [('parent', r) for r in grid.RUNNERS]
    play(root, WEIGHTS, source, 0, pairs)
    pins = {}
    for pair in pairs:
        name = '-vs-'.join(pair)
        raw = regular(root/(name+'.json')).read_bytes()
        grid._cell(spec, pair, json.loads(raw))
        pins[name] = digest(raw)
    return dict(spec=spec, cells=pins)


def run():
    source = reference()
    with ThreadPoolExecutor(2) as pool:
        jobs = {k:pool.submit(controls_for, k, source) for k in plan.ACTIVE}
        results = {k:v.result() for k, v in jobs.items()}
    fixed_file(ROOT/'controls.json', results)
    print('controls', digest(canonical(results)), flush=True)


if __name__ == '__main__':
    run()
