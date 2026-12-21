"""E1188. Admit complete E1186 response learners to the matched E1187 screen.

Use operator game/ and CPU Python. Recover all four receipt chains in
RUN/{a0,b1}-{a1,b0}. Only the final weights are needed beside the logs.
The pinned controls are prerequisites. Never train on this evaluator.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
import response_controls as controls
from response_controls import ROOT
import response_grid as grid
from response_plan import ACTIVE, ROUNDS, canonical, digest, generate, require
from response_results import verify


def admit(inputs, schedule, run, origin, baseline, weights):
    spec = controls.inputs(origin)
    require(baseline['spec'] == spec and set(baseline['cells']) ==
            {'parent-vs-'+r for r in grid.RUNNERS}, 'Changed control study or missing controls')
    for r in grid.RUNNERS:
        name = 'parent-vs-'+r
        raw = regular(ROOT/origin/(name+'.json')).read_bytes()
        require(digest(raw) == baseline['cells'][name], 'Changed matched control')
        grid._cell(spec, ('parent',r), json.loads(raw))
    spec['training'] = {}
    for i, target in enumerate(ACTIVE[origin], 1):
        folder = run/(origin+'-'+target)
        result = verify(inputs, schedule, origin, target, folder)
        require(not result['smoke'] and result['counts']['games'] == ROUNDS*432
                and result['training']['runner'] == spec['pins'][f'r{i}'], 'Unexpected response exposure')
        pin = result['checkpoint']
        data = regular(folder/f'{ROUNDS-1:04d}.pt').read_bytes()
        require(digest(data) == pin, 'Changed final response')
        with (weights/(pin+'.pt')).open('xb') as out:
            out.write(data)
        spec['pins'][f'c{i}'] = pin
        spec['training'][f'c{i}'] = result['training']
        controls.fixed_file(ROOT/origin/f'learner-{i}.json', result)
    return spec


def play(run, expected):
    source = controls.reference()
    raw = regular(ROOT/'controls.json').read_bytes()
    require(digest(raw) == expected, 'Unexpected baseline evidence')
    baseline = json.loads(raw)
    require(set(baseline) == set(ACTIVE), 'Expected both parent origins')
    with TemporaryDirectory(dir=ROOT.resolve(strict=True)) as tmp:
        inputs = Path(tmp)/'inputs'
        weights = Path(tmp)/'weights'
        weights.mkdir()
        schedule = generate(inputs)
        for name in ('a0','a1','b0','b1'):
            file = inputs/(name+'.pt')
            file.rename(weights/(digest(file.read_bytes())+'.pt'))
        specs = {k:admit(inputs,schedule,run,k,baseline[k],weights) for k in ACTIVE}
        grid._check_specs({k:(s,dict.fromkeys(grid.CELLS)) for k,s in specs.items()})
        challengers = [(c,r) for c,r in grid.CELLS if c != 'parent']
        with ThreadPoolExecutor(2) as pool:
            jobs = []
            for name,spec in specs.items():
                controls.fixed_file(ROOT/name/f'inputs-{ROUNDS}.json', dict(spec=spec))
                jobs.append(pool.submit(controls.play,ROOT/name,weights,source,ROUNDS,challengers))
            for job in jobs:
                job.result()
    manifest = {}
    for name,spec in specs.items():
        cells = baseline[name]['cells'].copy()
        for c,r in challengers:
            key = c+'-vs-'+r
            cells[key] = digest(regular(ROOT/name/(key+'.json')).read_bytes())
        manifest[name] = dict(spec=spec, cells=cells)
    controls.fixed_file(ROOT/'grid.json',manifest)
    return grid.report(ROOT,digest(canonical(manifest)))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('run', type=Path)
    cli.add_argument('controls_sha256')
    args = cli.parse_args()
    print(json.dumps(play(args.run,args.controls_sha256), sort_keys=True, allow_nan=False))
