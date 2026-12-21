"""E1205. Score the two mixed Corp controls alongside the original responses.

From operator game/ with CUDA hidden run mixed_field.py ATTEMPT RESPONSE_GRID_SHA256.
Use the exact grid digest issued by response_field.py. Only the mixed cells
are played. The original response grid and the four training archives are
read-only. Temporary weights never enter either persistent grid.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
from input_delta import _input, _members, _copy
import mixed_deploy as plan
import mixed_grid as grid
import mixed_restore
import response_controls as controls
import response_grid as single
from response_plan import ACTIVE, ROUNDS, canonical, digest, parents, require


ROOT = Path('.neural/mixed-field-e1205')


def baseline(pin):
    """Reject a changed parent or evaluator before admitting any new players."""
    single._read(controls.ROOT/'controls.json', grid.CONTROLS)
    original = grid._load(controls.ROOT, pin, single.CELLS)
    single._check_specs(original)
    for name, (spec, cells) in original.items():
        require(canonical(controls.inputs(name)) == canonical(grid._shared(spec)), 'Changed response evaluator')
        for pair, record in cells.items():
            single._cell(spec, pair, record)
    return original


def runners(archive, weights):
    """Recover only the four frozen Runner identities, including both R3s."""
    pins = {plan.STUDY+key+'.pt': row['checkpoint'] for key, row in parents().items()}
    with _input(regular(archive)) as (stream, _, _):
        for _, item in _members(stream):
            if item.name not in pins:
                _copy(stream, item.size)
                continue
            pin = pins.pop(item.name)
            require(0 < item.size <= 64 << 20, 'Wrong Runner size')
            with (weights/(pin+'.pt')).open('xb') as out:
                require(_copy(stream, item.size, out) == pin, 'Wrong Runner checkpoint')
    require(not pins, 'Missing Runner weights')


def recover(attempt, original, weights):
    receipt = json.loads(regular(attempt/'mixed.verified.json').read_bytes())
    require(attempt.parent.absolute() == plan.TARGET.absolute() and receipt['plan'] == plan.LAUNCH
            and receipt['controls'] == grid.CONTROLS and set(receipt['learners']) == set(mixed_restore.PAIRS)
            and receipt['games'] == len(mixed_restore.PAIRS)*ROUNDS*grid.mix.GAMES,
            'Wrong completed mixed deployment')
    inputs = plan.TARGET/'inputs.tar.gz'
    rows = {name: {} for name in ACTIVE}
    for job, (origin, replica) in mixed_restore.PAIRS.items():
        publication = receipt['learners'][job]
        archive = regular(attempt/(job+'.tar.gz'))
        require(publication['terminal'] is True and publication['count'] == ROUNDS and publication['name'] == job
                and digest(archive.read_bytes()) == publication['archive'], 'Wrong mixed publication')
        # Restore checks every update, including its assignment mask, audit,
        # optimizer age, and checkpoint chain. Only retain the verified tip.
        with TemporaryDirectory(dir=weights.parent) as tmp:
            folder = Path(tmp)/'history'
            result = mixed_restore.restore(archive, inputs, job, ROUNDS, 'complete', destination=folder)
            require(canonical(dict(result, archive=publication['archive'])) == canonical(publication),
                    'Mixed recovery disagrees with publication')
            pin = result['checkpoint']
            path = regular(folder/f'{ROUNDS-1:04d}.pt')
            require(single._pin(pin) and digest(path.read_bytes()) == pin and not (weights/(pin+'.pt')).exists(),
                    'Different or repeated mixed endpoint')
            path.rename(weights/(pin+'.pt'))
        rows[origin][replica] = result

    # GPU B ran replicate 1 first. Always put replicate 0 in the M0 row.
    specs = {name: grid.spec(original[name][0], [rows[name][i] for i in (0, 1)]) for name in ACTIVE}
    grid._check(original, {k: (s, dict.fromkeys(grid.CELLS)) for k, s in specs.items()})
    runners(inputs, weights)
    return specs


def from_archive(attempt, response_sha256):
    source = controls.reference()
    original = baseline(response_sha256)
    require(ROOT.resolve() == ROOT.absolute() and ROOT.resolve() != controls.ROOT.resolve(),
            'Expected independent mixed output')
    ROOT.mkdir(exist_ok=True)
    with TemporaryDirectory(dir=ROOT.resolve(strict=True)) as tmp:
        weights = Path(tmp)/'weights'
        weights.mkdir()
        specs = recover(attempt, original, weights)
        with ThreadPoolExecutor(2) as pool:
            jobs = []
            for name, spec in specs.items():
                root = ROOT/name
                require(root.resolve() == root.absolute(), 'Linked mixed output')
                root.mkdir(exist_ok=True)
                controls.fixed_file(root/f'inputs-{ROUNDS}.json', dict(spec=spec))
                jobs.append(pool.submit(controls.play, root, weights, source, ROUNDS, grid.CELLS))
            for job in jobs:
                job.result()
    manifest = {}
    for name, spec in specs.items():
        cells = {}
        for pair in grid.CELLS:
            key = '-vs-'.join(pair)
            raw = regular(ROOT/name/(key+'.json')).read_bytes()
            single._cell(spec, pair, json.loads(raw))
            cells[key] = digest(raw)
        manifest[name] = dict(spec=spec, cells=cells)
    controls.fixed_file(ROOT/'grid.json', manifest)
    return grid.report(controls.ROOT, response_sha256, ROOT, digest(canonical(manifest)))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('response_sha256')
    print(json.dumps(from_archive(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
