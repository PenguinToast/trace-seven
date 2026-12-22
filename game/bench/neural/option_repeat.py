"""E1319. Separate the effects of changing training streams and shuffling the panel.

Run option_repeat.py original b SHARD and option_repeat.py repeat GRID SHARD
--training JSON. The first fit on grid A already exists as E1317.
"""
from argparse import ArgumentParser
from functools import partial
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import option_transfer as study
import option_transfer_results as results
from span_window import _bind


ARMS = ('hold', 'plain', 'grouped')
SEEDS = {'a': study.SEED, 'b': 'transfer-e1319-b'}


def models(root, pins):
    require(isinstance(pins, dict) and set(pins) == set(ARMS)
            and len(set(pins.values())) == len(ARMS)
            and all(re.fullmatch('[a-f0-9]{64}', pin) for pin in pins.values())
            and not set(pins.values()).intersection([study.GROUPED, *study.field.PINS.values()]),
            'Expected three independent training records')
    field = study.field
    spec, pairs, _ = field.schedule(root)
    net = list(field.pilot.policies(root, field.SLOT))[-1]
    require(list(field.pilot.observers(root, field.SLOT))[-1][1] == study.PARENT
            and net.spec == dict(study.model.schema(2, 'bun'), profile='manual-compact-9-pass'),
            'Changed ancestor or registered vocabulary')
    require(len(study.turn_robust.families()) == 144, 'Incomplete grid')
    # Apply the same independent weight and training provenance checks to
    # the new stream. Keep names and tape paths isolated from the first fit.
    read = _bind(field.heads, PINS=pins, EXTRA={k:'e1319' for k in ARMS},
                 work=partial(field.work, repeat=True))
    return net, read(root, study.PARENT, spec, pairs)


def assignment(fit, grid, training):
    require(fit in ('original', 'repeat') and grid in SEEDS, 'Invalid grid')
    require((fit == 'original') == (training is None), 'Incorrect training records')
    seed = SEEDS[grid]
    if fit == 'original' and grid == 'a':
        return study.manifest, study.frozen, study.directory

    def manifest():
        spec = dict(study.manifest(), seed=seed, fit=fit)
        spec['code']['option_repeat.py'] = sha256(Path(__file__).read_bytes()).hexdigest()
        if training is not None:
            spec['heads'] = training
        return spec

    def directory(root, shard):
        return root/f'option-repeat-e1319-{fit}-{grid}-{shard}'
    return manifest, study.frozen if fit == 'original' else partial(models, pins=training), directory


def run(fit, grid, shard, training=None):
    require((fit, grid) != ('original', 'a'), 'Use the existing E1317 grid')
    manifest, frozen, directory = assignment(fit, grid, training)
    play = _bind(study.run, manifest=manifest, frozen=frozen, directory=directory, SEED=SEEDS[grid])
    play(shard)


def report(pins, training):
    root = study.field.cpu()
    keys = study.turn_robust.families()
    grids, totals = [], {}
    require(set(pins) == {f'{fit}-{grid}' for fit in ('original','repeat') for grid in SEEDS}
            and len({v for p in pins.values() for v in p}) == 4*study.SHARDS, 'Incomplete or duplicate design')
    output = {}
    for fit in ('original', 'repeat'):
        rows = []
        for grid in SEEDS:
            manifest, frozen, where = assignment(fit, grid, training if fit == 'repeat' else None)
            if grid == 'a':
                frozen(root)
            name = fit+'-'+grid
            games, totals[name] = results.read(root, pins[name], spec=manifest(), directory=where,
                                               seed=SEEDS[grid])
            rows.append(games)
        output[fit] = results.compare(keys, rows)
        grids.extend(rows)
    output['pooled'] = results.compare(keys, grids)
    return dict(training=training, pins=pins, counts=totals, panels=output)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('fit', choices=('original', 'repeat'))
    cli.add_argument('grid', choices=SEEDS)
    cli.add_argument('shard', type=int, choices=range(study.SHARDS))
    cli.add_argument('--training', type=json.loads)
    run(**vars(cli.parse_args()))
