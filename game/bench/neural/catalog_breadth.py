"""E1465. Give ordinary Traverse A0 direct self-play on all deck-legal prints.

From operator game/ run catalog_breadth.py --check, then --train once.
Resume with --train --previous SHA256 after a verified generation.
Use --verify SHA256 to replay that generation without learning.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import importlib.util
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
import catalog_ordinary as prior
from catalog_scaling import ancestry, duel, field, game, regular, require, transfer
from catalog_hard import _bind
import expanded_checkpoint as original

ROOT = Path('.neural/catalog-breadth-e1465')
ORIGIN = 'cebfe54e4430853f36594e424a68d2573f6f8bfa583d2e7fee61c828a3e54e90'
COUNT = 8
START = 1_401_560


def template():
    """Isolate the E1243 serializer's parent binding from the original experiment."""
    directory, pin = ancestry()['a0']['traverse']
    require(pin == ORIGIN, 'Wrong ordinary starting point')
    spec = importlib.util.spec_from_file_location('breadth_checkpoint', original.__file__)
    local = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(local)
    require(local.PARENT == original.PARENT != pin, 'Shared checkpoint module')
    local.PANEL, local.PARENT = directory, pin
    return local


def label(r):
    return f'catalog-breadth-e1465-{r}'


def rotate(pairs, r):
    """Hold the two lessons fixed. Cycle the other opponents within format."""
    require(type(r) is int and 0 <= r < COUNT and len(pairs) == 102, 'Invalid rotation')
    by_format = {}
    for i, pair in enumerate(pairs):
        require(pair['corp']['format'] == pair['runner']['format'], 'Incompatible registration')
        if i >= 2:
            by_format.setdefault(pair['corp']['format'], []).append(i)
    require(sorted(map(len, by_format.values())) == [26, 74], 'Changed pool')
    result = []
    for i, pair in enumerate(pairs):
        ring = [i] if i < 2 else by_format[pair['corp']['format']]
        j = ring[(ring.index(i)+2+r) % len(ring)]
        result.append(dict(corp=pair['corp'], runner=pairs[j]['runner'], seed=f'{label(r)}/{i}'))
    for side in duel.SIDES:
        require(Counter(game.hash_json(p[side]) for p in result) ==
                Counter(game.hash_json(p[side]) for p in pairs), 'Lost a registration')
    return result


def software(bun):
    files = ('catalog_breadth.py', 'catalog_scaling.py', 'catalog_hard.py', 'span_window.py')
    code = {f: sha256(regular(HERE/f).read_bytes().replace(b'\r\n', b'\n')).hexdigest() for f in files}
    return dict(prior.software(bun), adapter=game.hash_json(code))


def prepare(bun, latest, models):
    field.current(latest)
    raw = json.loads(subprocess.check_output([*game.command(bun, latest, 'catalog_coverage'), '--pairs'],
                                             timeout=120))
    doc, _, net, opt = models
    ids = {k: i for i, k in enumerate(net.spec['cardIds'], 1)}
    original_pairs, registered = game.batch.schedule(raw, ids)
    require(net._expanded_next == (0, START, None) and opt.param_groups[0]['lr'] == .000003
            and len(ids) == 2653 and len(registered) == 2637
            and len(doc['cards']) == len(ids) and (prior.VISIT, prior.MIX) == (4, .25),
            'Wrong initial optimizer, prints or sampler')
    rounds = [rotate(original_pairs, r) for r in range(COUNT)]
    require(game.hash_json(rounds) == 'fda398bfe0def78c1300605ed8754e701b2b03c0bdb245312c80d1c32296d226',
            'Different full-course schedule')
    holdout = game.resolve(bun, latest, duel.requests())
    duel.verify_pairs(holdout, rounds)
    excluded = game.hash_json(sorted(duel.lists(holdout)))
    require(excluded == prior.RESERVED, 'Changed reserved decks')
    for pairs in rounds:
        require(game.resolve(bun, latest, pairs) == pairs, 'Illegal or changed training schedule')
    return rounds, registered, excluded


def record(i, pairs, previous, before, excluded, source):
    return dict(study='E1465', parent=ORIGIN, teacher_free=True, round=i, seed=1465001+i,
                label=label(i), previous=previous, start=before, vocabulary=transfer.EXTENSION,
                course=game.batch.PIN, schedule=game.hash_json(pairs), excluded=excluded,
                revision=field.NEW, rules=field.EXPECTED[field.NEW][1], temperature=1.,
                entropy=.003, visit=prior.VISIT, mix=prior.MIX, passes=2, software=source)


def folder(i):
    # E1310 accepts only direct children of the operator artifact directory.
    return ROOT.with_name(f'{ROOT.name}-round-{i}')


def recover(rounds, excluded, source, models, checkpoint, pin):
    """Validate receipts from the ordinary parent to the requested boundary."""
    previous, before = None, START
    if pin is None:
        return 0, before
    for i, pairs in enumerate(rounds):
        path = folder(i)
        require(path.absolute() == path.resolve(strict=True), 'Linked generation')
        seal = json.loads(regular(path/'verified.json').read_bytes())
        expected = record(i, pairs, previous, before, excluded, source)
        raw = json.loads(regular(path/'games.json').read_bytes())
        receipt = checkpoint.restore(path, seal['sha256'], *models[-2:])
        require(seal['receipt'] == receipt and receipt['adam'][0] == before
                and json.loads(regular(path/'anchors.json').read_bytes()) == expected
                and all(receipt.get(k) == v for k, v in expected.items())
                and raw['pairs'] == pairs and len(raw['choices']) == len(raw['ends']) == len(pairs)
                and game.hash_json(raw) == receipt['tape'] and game.hash_json(raw['ends']) == receipt['audit'],
                'Broken training chain')
        previous, before = seal['sha256'], receipt['adam'][1]
        if previous == pin:
            return i+1, before
    raise ValueError('Unknown training generation')


def run(check, train, previous, verify):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    require(not previous or train, 'Resume only for training')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    checkpoint = template()
    require(ROOT.absolute() == ROOT.resolve(), 'Linked experiment root')
    if train:
        ROOT.mkdir(exist_ok=True)
    bun = shutil.which('bun')
    command = field.NEW
    source = software(bun)
    with TemporaryDirectory() as tmp:
        rules = Path(tmp).resolve()/command
        require(field.stage(rules, command) == field.EXPECTED[command], 'Changed engine')
        models = checkpoint.load(game.command(bun, rules))
        rounds, registered, excluded = prepare(bun, rules, models)
        print('Prepared', len(rounds), len(registered), game.hash_json(rounds), excluded, flush=True)
    if check:
        for i in range(COUNT):
            path = folder(i).absolute()
            require(path.parent == Path('.neural').resolve(strict=True) and path.resolve() == path,
                    'Unexpected generation path')
        return
    with _claim(ROOT):
        index, step = recover(rounds, excluded, source, models, checkpoint, verify or previous)
        if verify:
            index -= 1
            expected = json.loads(regular(folder(index)/'anchors.json').read_bytes())
            step, previous = expected['start'], expected['previous']
        else:
            require(index < COUNT, 'Course already complete')
        validate = _bind(prior.verify, current=field.current, checkpoint=checkpoint)
        for i in range(index, COUNT):
            pairs = rounds[i]
            anchors = record(i, pairs, previous, step, excluded, source)

            def inputs(bun, old, latest):
                field.current(latest)
                game.check_rules(old)
                require(game.resolve(bun, latest, pairs) == pairs and software(bun) == source
                        and (verify or models[-2]._expanded_next == (i, step, previous)), 'Changed run')
                return anchors, pairs, models, registered

            # E1310 plays and checks every trajectory before credit, verifies
            # both PPO passes and restores the new generation on a fresh model.
            start = _bind(prior.run, NEW=command, EXPECTED=field.EXPECTED, stage=field.stage,
                          field=inputs, checkpoint=checkpoint, current=field.current, verify=validate,
                          SEED=anchors['seed'], LABEL=anchors['label'], software=software)
            start(folder(i), verify_pin=verify)
            if verify:
                return
            seal = json.loads(regular(folder(i)/'verified.json').read_bytes())
            previous = seal['sha256']
            step = seal['receipt']['adam'][1]
            require(models[-2]._expanded_next == (i+1, step, previous), 'Changed published generation')
            # Reconstruct weights, optimizer and inference cache at each boundary.
            with TemporaryDirectory() as tmp:
                root = Path(tmp).resolve()/command
                require(field.stage(root, command) == field.EXPECTED[command], 'Changed archive')
                models = checkpoint.load(game.command(bun, root))
            require(checkpoint.restore(folder(i), previous, *models[-2:]) == seal['receipt'], 'Failed resume')


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--train', action='store_true')
    mode.add_argument('--verify')
    cli.add_argument('--previous')
    run(**vars(cli.parse_args()))
