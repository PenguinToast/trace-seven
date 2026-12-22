"""E1463. Does ordinary scaling transfer to the expanded card pool?

Use catalog_scaling.py from operator game/ with the E1462 CPU settings.
Use --read for a strictly cache-only readback. One independent shuffle
per learner and matchup. All five games in a block use the same deal.
"""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from async_snapshot import _claim
import catalog_hard as field
from catalog_hard import _bind, duel, game, regular, require
import catalog_transfer as transfer
from circuit_panels import study


COURSES = {
    'reach': '87e24e0b8799dfb0a37c1ebe71feea0f4d9cd4bc5738fa5d4d74a454a5b59726',
    'ascent': '7feda89611540d9831717784d5dd78ca5ec25f358c3ba586e5830ed920ce98e1',
    'summit': 'c73b12009e1c2b9e72ff9adf814543846a81459d30d7238c921daaa3b650cff8',
    'traverse': '1b876a25cc64ab6e8879dd0d235148fdacdf46dd08cde61ad33b93f6b8c19852',
}
ORIGINS = ('a0', 'a1', 'b0', 'b1')
AGES = ('reach', 'traverse')
ROOT = Path('.neural/catalog-scaling-e1463')


def ancestry():
    weights = {k: {} for k in ORIGINS}
    prior = {}
    for course, pin in COURSES.items():
        directory = study(**{course: True}).root
        raw = regular(directory/'through-240.json').read_bytes()
        require(sha256(raw).hexdigest() == pin, 'Changed training line')
        panels = json.loads(raw)['panels']
        for lane in ORIGINS:
            rows = panels[f'{course}-{lane[0]}']
            start, end = (rows[f'lane{lane[1]}-{i}']['sha'] for i in (0, 240))
            require((lane not in prior or prior[lane] == start) and end != start, 'Broken lineage')
            prior[lane] = end
            if course in AGES:
                weights[lane][course] = directory/'weights', end
    require(len({pin for ages in weights.values() for _,pin in ages.values()}) == 8, 'Duplicate learner')
    return weights


def evaluate(lane, weights, bun, latest, original, pool, read):
    label = 'catalog-scaling-e1463-'+lane
    pairs = [dict(p, seed=f'{label}/{i}') for i, p in enumerate(original)]
    require(game.resolve(bun, latest, pairs) == pairs, 'Registration drift')
    identity = _bind(field.identity, LABEL=label)
    play = _bind(field.simulate, collect=_bind(field.collect.__wrapped__, LABEL=label))
    directory = ROOT/lane
    require(directory.absolute() == directory.resolve(), 'Linked panel folder')
    if not read:
        directory.mkdir(exist_ok=True)
    require(directory.is_dir(), 'Missing trial')
    nets = {}
    for age, (folder, pin) in weights.items():
        load = _bind(transfer.load, PANEL=folder, PARENT=pin)
        _, _, net, _ = load(game.command(bun, latest))
        require(torch.count_nonzero(net.design.weight[transfer.ORIGINAL+1:]).item() == 0,
                'Already trained on expanded cards')
        nets[age] = net

    def key():
        code = sha256(regular(Path(__file__)).read_bytes().replace(b'\r\n', b'\n')).hexdigest()
        return dict(identity(bun, pairs), adapter=code)

    session = key()

    def panel(job):
        age, arm = job
        pin = weights[age][1] if age else None
        path = directory/(f'{pin}-{arm}.json' if age else 'mirror.json')

        @torch.inference_mode()
        def simulate():
            require(not read, 'Missing completed panel')
            actor = deepcopy(nets[age]) if age else None
            result = play(bun, latest, pairs, actor, arm)
            require(session == key(), 'Changed field')
            return result

        return duel.collect(path, arm, session, pin, simulate)

    jobs = [(None, duel.MIRROR), *((age, side) for age in AGES for side in duel.SIDES)]
    panels = dict(zip(jobs, pool.map(panel, jobs), strict=True))
    field.current(latest)
    require(session == key(), 'Changed inputs')
    mirror = panels[None, duel.MIRROR]
    outcomes = {age: {**{s: panels[age, s] for s in duel.SIDES}, duel.MIRROR: mirror} for age in AGES}
    steps = sum(r['steps'] for rows in panels.values() for r in rows)
    print('Verified', lane, steps, game.hash_json(outcomes), file=sys.stderr, flush=True)
    return outcomes, steps


def run(read):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1463)
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Unexpected runtime')
    weights = ancestry()
    require(ROOT.absolute() == ROOT.resolve(), 'Linked trial directory')
    if not read:
        ROOT.mkdir(exist_ok=True)
    require(ROOT.is_dir(), 'Missing results')
    with TemporaryDirectory() as tmp, _claim(ROOT), ThreadPoolExecutor(max_workers=5) as pool:
        latest = Path(tmp).resolve()/field.NEW
        require(field.stage(latest, field.NEW) == field.EXPECTED[field.NEW], 'Changed release')
        original = game.resolve(bun, latest, duel.requests())
        duel.verify_pairs(original, [])
        results, steps = {}, 0
        for lane in ORIGINS:
            results[lane], n = evaluate(lane, weights[lane], bun, latest, original, pool, read)
            steps += n
        require(weights == ancestry(), 'Changed learner lineage')
        return results, steps


if __name__ == '__main__':
    require(sys.argv[1:] in ([], ['--read']), 'Expected no arguments or --read')
    rows, steps = run(bool(sys.argv[1:]))
    print(json.dumps(dict(outcomes=game.hash_json(rows), steps=steps, games=480), sort_keys=True))
