"""E1467. Compare two matched adaptations on fresh development openings.

Use catalog_rivals.py --parent to play the baseline and all fixed controls.
Use --endpoints WIDE_PIN ORDINARY_PIN when both final generations exist.
--read with the two pins only reads an already completed field.
"""
from argparse import ArgumentParser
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
from types import SimpleNamespace

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from async_snapshot import _claim
import catalog_classic as classic
from catalog_classic import wide, _bind, game, field, duel, regular, require

ROOT = Path('.neural/catalog-rivals-e1467')
RIVALS = ('hard', 'medium', 'guarded')
DRAWS = 4
GUARD = '87523d213820f32097e965b4bfedf6cd6d2f13e2046cfa0beab149c8159a5b21'
ARCHIVE = (675, '8148851cc575f19ea6396daf8858d9dc042481d0915da561b95c3eebd5106835')
current = _bind(field.current, EXPECTED={field.NEW: ARCHIVE})


def stage(root):
    require(field.stage(root, field.NEW) == field.EXPECTED[field.NEW], 'Wrong release')
    raw = subprocess.check_output(['git', 'show', field.NEW+':game/bench/guarded.ts'])
    require(sha256(raw).hexdigest() == GUARD, 'Changed Guarded pilot')
    (root/'bench').mkdir()
    (root/'bench/guarded.ts').write_bytes(raw)
    current(root)


def restore(bun, source, training, pin):
    """Recover the whole descendant chain using its actual training runtime."""
    torch.set_num_threads(2)
    template = wide.template()
    models = template.load(game.command(bun, source))
    rounds, _, excluded = training.prepare(bun, source, models)
    boundary, step = training.recover(rounds, excluded, training.software(bun), models, template, pin)
    require(boundary == wide.COUNT and models[2]._expanded_next == (boundary, step, pin)
            and excluded == wide.prior.RESERVED, 'Incomplete or incompatible course')
    rows = []
    for i, pairs in enumerate(rounds):
        record = json.loads(regular(training.folder(i)/'verified.json').read_bytes())['receipt']
        require(record['games'] == len(pairs) == 102 and record['passes'] == 2 and
                len(record['epochs']) == 3 and record['epochs'][0]['steps'] == record['steps']-record['skipped']
                and record['teacher_free'] and record['parent'] == wide.ORIGIN, 'Wrong course exposure')
        rows.append(record)
    return models[2].eval(), dict(
        games=sum(r['games'] for r in rows), decisions=sum(r['epochs'][0]['choices'] for r in rows),
        rows=sum(r['epochs'][0]['steps'] for r in rows), adam=step-wide.START,
        rollout_audit_s=sum(r['rollout_and_audit_s'] for r in rows),
        ppo_s=sum(r['train_s'] for r in rows))


def jobs():
    # Hard vs Hard is a single game for both seats. The other controls
    # switch the seat occupied by Hard, so they need distinct games.
    for rival in RIVALS:
        for seat in duel.SIDES:
            if rival != 'hard' or seat == 'corp':
                yield rival, seat, True
            yield rival, seat, False


def actor(label, rival, seat):
    require(rival in RIVALS and seat in duel.SIDES, 'Unexpected matchup')

    def command(bun, root, name):
        if name == 'catalog_hard':
            return [*game.command(bun, root, 'catalog_rivals'), rival, seat]
        require(name == 'expanded_round', 'Unknown audit')
        return game.command(bun, root, name)

    api = SimpleNamespace(store=game.store, command=command)
    collect = torch.inference_mode()(_bind(field.collect.__wrapped__, LABEL=label))
    return _bind(field.simulate, game=api, collect=collect, current=current)


def identity(bun, pairs, label):
    files = ('catalog_rivals.py', 'offline/catalog_rivals.ts')
    hashes = {f: sha256(regular(HERE/f).read_bytes().replace(b'\r\n', b'\n')).hexdigest() for f in files}
    base = _bind(field.identity, LABEL=label)(bun, pairs)
    return dict(base, opponent='fixed-field', rules=ARCHIVE[1], guarded=GUARD,
                comparison=game.hash_json(hashes))


def block(bun, root, original, draw, nets, pool, read):
    label = f'catalog-rivals-e1467-{draw}'
    pairs = [dict(p, seed=f'{label}/{i}') for i,p in enumerate(original)]
    require(game.resolve(bun, root, pairs) == pairs, 'Wrong deals')
    session = identity(bun, pairs, label)
    path = ROOT/f'draw-{draw}'
    require(path.resolve() == path.absolute(), 'Linked draw path')
    if not read:
        path.mkdir(exist_ok=True)

    def play(job):
        rival, seat, name = job
        control = name == 'control'
        pin, model = (None, None) if control else nets[name]
        arm = duel.MIRROR if control else seat
        key = dict(session, rival=rival, test_seat=seat)
        destination = path/f'{rival}-{seat}-{pin or "control"}.json'

        def simulate():
            require(not read and (control or model is not None), 'Missing cached panel')
            run = actor(label, rival, seat)
            ends = run(bun, root, pairs, deepcopy(model), arm)
            require(identity(bun, pairs, label) == session, 'Changed evaluator')
            return ends

        rows = duel.collect(destination, arm, key, pin, simulate)
        print('Verified', draw, rival, seat, name, game.hash_json(rows), file=sys.stderr, flush=True)
        return rows

    tasks = [(r, s, name) for r, s, control in jobs() for name in (('control',) if control else nets)]
    table = dict(zip(tasks, pool.map(play, tasks), strict=True))
    require(len(table) == 5+6*len(nets) and identity(bun, pairs, label) == session, 'Incomplete draw')
    current(root)
    return table


def run(pins=None, read=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'Use CPU')
    torch.manual_seed(1467)
    torch.use_deterministic_algorithms(True)
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Wrong runtime')
    require(ROOT.resolve() == ROOT.absolute(), 'Linked output')
    if not read:
        ROOT.mkdir(exist_ok=True)
    require(ROOT.is_dir(), 'No prior field')
    with _claim(ROOT), TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=3) as pool:
        source = Path(tmp).resolve()/'source'
        root = Path(tmp).resolve()/field.NEW
        stage(root)
        original = game.resolve(bun, root, duel.requests())
        duel.verify_pairs(original, [])
        require(game.hash_json(sorted(duel.lists(original))) == wide.prior.RESERVED, 'Changed test decks')
        costs = {}
        nets = {'parent': (wide.ORIGIN, None)}
        if pins:
            require(len(set([wide.ORIGIN, *pins])) == 3, 'Repeated endpoint')
            require(field.stage(source, field.NEW) == field.EXPECTED[field.NEW], 'Wrong training archive')
            for name, study, pin in zip(('wide','ordinary'), (wide, classic), pins, strict=True):
                net, costs[name] = restore(bun, source, study, pin)
                nets[name] = pin, net
            field.current(source)
        else:
            _, _, base, _ = wide.template().load(game.command(bun, root))
            nets['parent'] = wide.ORIGIN, base.eval()
        torch.set_num_threads(1)
        tables = [block(bun, root, original, draw, nets, pool, read) for draw in range(DRAWS)]
        return tables, costs


def summary(tables):
    return dict(games=sum(len(v) for t in tables for v in t.values()),
                steps=sum(e['steps'] for t in tables for v in t.values() for e in v),
                outcomes=game.hash_json([{','.join(k):v for k,v in t.items()} for t in tables]))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--parent', action='store_true')
    mode.add_argument('--endpoints', nargs=2)
    mode.add_argument('--read', nargs=2)
    args = cli.parse_args()
    tables, costs = run(args.endpoints or args.read, bool(args.read))
    print(json.dumps(dict(**summary(tables), training=costs), allow_nan=False, sort_keys=True))
