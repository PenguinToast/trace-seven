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


def from_archive(attempt, expected):
    """Read only the four completed publications. Discard extracted copies after scoring."""
    from response_deploy import LAUNCH, ORDER, TARGET
    from response_restore import history
    receipt = json.loads(regular(attempt/'response.verified.json').read_bytes())
    require(attempt.parent.absolute() == TARGET.absolute() and receipt['plan'] == LAUNCH
            and receipt['controls'] == expected and receipt['games'] == len(ORDER)*432*ROUNDS,
            'Wrong completed response deployment')
    with TemporaryDirectory(dir=ROOT.resolve(strict=True)) as tmp:
        for origin, rival in ORDER:
            pair = origin+'-'+rival
            name = 'response-'+pair
            archive = regular(attempt/(name+'.tar.gz'))
            learner = receipt['learners'][name]
            require(learner['terminal'] is True and digest(archive.read_bytes()) == learner['archive'],
                    'Wrong response publication')
            target = Path(tmp)/pair
            target.mkdir()
            history(archive, name, ROUNDS, target)
            require(digest((target/f'{ROUNDS-1:04d}.pt').read_bytes()) == learner['checkpoint'],
                    'Different response endpoint')
        return play(Path(tmp), expected)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('run', type=Path)
    cli.add_argument('controls_sha256')
    cli.add_argument('--archives', action='store_true', help='Use a verified E1189 publication directory')
    args = cli.parse_args()
    read = from_archive if args.archives else play
    print(json.dumps(read(args.run,args.controls_sha256), sort_keys=True, allow_nan=False))
