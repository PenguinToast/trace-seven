"""E1244. Paired developer screen on 24 fresh openings under the expanded rules.

Run expanded_duel.py RULES OUTPUT --check, then --mirror or --child FOLDER PIN.
A completed round-1 child plays each seat against its frozen expanded parent.
The parent mirror is shared by both comparisons. These are pilot counts only.
"""
from argparse import ArgumentParser
from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import sys
from tempfile import NamedTemporaryFile

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import expanded_checkpoint as checkpoint
import expanded_course as course
import expanded_play as game
from async_snapshot import _claim
from checkpoint_window import regular, require
from controls import reference_hash, runtime_identity

LABEL = 'duel-e1244'
TEMP = .6
SIDES = ('corp', 'runner')
MIRROR = 'mirror'
# Eight physically distinct lists per side per group. The first pair in
# each group is the corresponding E1170 library example, with fresh draws.
DECKS = {
    'standard': (
        ('spar-hb', 'spar-anarch'),
        ('spar-jinteki', 'spar-criminal'),
        ('spar-nbn', 'spar-shaper'),
        ('spar-weyland', 'depthsounder'),
        ('adv-hb', 'adv-shaper'),
        ('adv-jinteki', 'adv-anarch'),
        ('adv-nbn', 'adv-criminal'),
        ('adv-weyland', 'nrdb99237'),
    ),
    'historical': (
        ('nrdb7c54fc80-5de7-4372-8f15-cd94d3035123', 'nrdb7a533a74-68c0-4d74-8a53-0e424123e7c0'),
        ('nrdb538cf6e1-1828-40f0-a39f-00117392a005', 'nrdbbacfab60-09dc-4227-ad5b-fac11bb6f3d4'),
        ('nrdbbfa403e3-d4a9-42ff-970c-d45e87cdb014', 'nrdb0d0a9427-da76-4755-81d1-9f687ad938d1'),
        ('nrdb27b844d9-9efb-4e3c-b875-7c905446e657', 'nrdb9aebe754-16bd-4cd2-93ac-a5183712e615'),
        ('nrdb84103d58-eb11-4302-80dd-9a9b256241d0', 'nrdbaf260ec8-b82c-46d3-ab37-ee033a58488e'),
        ('nrdb5bf3eb4c-87e0-4800-abe7-f6b475d9cf5a', 'nrdb2260285e-7a0d-434e-933b-a2c87dd0037f'),
        ('nrdbe8c1d85b-137c-49ac-a512-79007e99a7d0', 'nrdb1f69c1b3-a9eb-4af9-b41c-97b3087b96ee'),
        ('nrdb2c4797ea-f22e-4729-95d7-21c6dff8727f', 'nrdb9680cbe2-bb19-4733-87d2-ecfc5e0a3f5d'),
    ),
    'reboot': tuple((f'reboot-precon-{c}', f'reboot-precon-{r}')
                    for c, r in [(15,4), (18,5), (19,7), (20,6), (21,8), (23,9), (25,10), (26,11)]),
}
GROUPS = [group for group, pairs in DECKS.items() for _ in pairs]
SCHEDULE = '26e5612f7fbf9cc94d1be3c3f9d6f53a107ecb0fd91b1e8ab3141883fa1d5e1d'


def requests():
    items = [pair for subset in DECKS.values() for pair in subset]
    return [dict(corp=c, runner=r, seed=f'{LABEL}/{i}') for i, (c, r) in enumerate(items)]


def lists(pairs):
    # Names and format tags cannot make the same physical deck a new one.
    return {(side, p[side]['identity'], tuple(sorted(p[side]['cards'].items())))
            for p in pairs for side in SIDES}


def verify_pairs(pairs, rounds):
    require(game.hash_json(pairs) == SCHEDULE and len(pairs) == len(GROUPS) == 24,
            'Changed E1244 registration or seed')
    held = lists(pairs)
    require(len(held) == 48 and all(not held.intersection(lists(r)) for r in rounds),
            'Repeated evaluation deck or training overlap')


def evidence(bun):
    files = ['expanded_duel.py', 'expanded_checkpoint.py', 'expanded_play.py',
             'catalog_batch.py', 'catalog_transfer.py', 'offline/catalog_batch.ts',
             'offline/expanded_round.ts', 'offline/expanded_catalog.ts',
             'offline/catalog_preflight.ts', 'offline/catalog_oracle.ts']
    code = {name: sha256(regular(HERE/name).read_bytes().replace(b'\r\n', b'\n')).hexdigest() for name in files}
    return dict(schedule=SCHEDULE, rules=game.RULES, label=LABEL, parent=checkpoint.PARENT,
                temperature=TEMP, torch=str(torch.__version__), python=sys.version, numpy=np.__version__,
                cpu_threads=torch.get_num_threads(), runtime=runtime_identity(str(bun)),
                reference=reference_hash(), sources=code)


def policies(arm, parent, child):
    # The dispatcher batches by model object. Two separate copies in
    # the mirror preserve the same seat split as the two candidate arms.
    if arm == MIRROR:
        return parent, deepcopy(parent)
    require(arm in SIDES and child is not None and parent is not child, 'Missing candidate')
    return (child, parent) if arm == 'corp' else (parent, child)


def validate(rows):
    require(isinstance(rows, list) and len(rows) == len(GROUPS), 'Incomplete panel')
    for i, row in enumerate(rows):
        require(row['deal'] == i and row['winner'] in SIDES
                and type(row['passes']) is int and type(row['steps']) is int
                and 0 <= row['passes'] < row['steps'] <= 24_000
                and re.fullmatch('[0-9a-f]{64}', row['digest']), 'Incomplete or reordered game')


def score(table):
    require(set(table) == {MIRROR, *SIDES}, 'All three panels required')
    for rows in table.values():
        validate(rows)

    def change(indices, side):
        delta = [int(table[side][i]['winner'] == side)-int(table[MIRROR][i]['winner'] == side)
                 for i in indices]
        wins = sum(table[side][i]['winner'] == side for i in indices)
        return dict(games=len(indices), parent=wins-sum(delta), child=wins,
                    gained=delta.count(1), lost=delta.count(-1), net=sum(delta),
                    pp=100*sum(delta)/len(delta))

    panels = {}
    for group in ('all', *DECKS):
        indices = [i for i, g in enumerate(GROUPS) if group == 'all' or group == g]
        panels[group] = {s: change(indices, s) for s in SIDES}
    return panels


def publish(path, record):
    """Keep partial arms private and never turn them into a result."""
    tmp = NamedTemporaryFile(dir=path.parent, suffix='.partial', delete=False)
    try:
        with tmp as out:
            out.write(json.dumps(record, sort_keys=True, allow_nan=False).encode())
            out.flush()
            os.fsync(out.fileno())
        # Do not overwrite an existing arm or depend on Windows hard links.
        if os.name == 'nt':
            os.rename(tmp.name, path)
        else:
            os.link(tmp.name, path)
    finally:
        Path(tmp.name).unlink(missing_ok=True)
    require(json.loads(regular(path).read_bytes()) == record, 'Failed publication readback')


def collect(file, arm, field, pin, simulate):
    key = dict(field=field, arm=arm, child=None if arm == MIRROR else pin)
    if not os.path.lexists(file):
        rows = simulate()
        validate(rows)
        publish(file, dict(key=key, rows=rows, digest=game.hash_json([key, rows])))
    result = json.loads(regular(file).read_bytes())
    rows = result['rows']
    require(result['key'] == key and result['digest'] == game.hash_json([key, rows]),
            'Changed controller, policy, deal or outcome')
    validate(rows)
    return rows


def reload_child(folder, pin, parent, opt, rounds):
    """Recover both training receipts and the terminal learner from independent readback."""
    root = folder.absolute().parent
    require(folder.name == 'round-1' and root.resolve(strict=True) == root,
            'Expected a completed expanded course')
    first, last = (json.loads(regular(root/f'round-{i}'/'verified.json').read_bytes()) for i in (0, 1))
    require(last['sha256'] == pin and last['receipt']['previous'] == first['sha256'],
            'Different child or midpoint')
    # Deep copy the pair together to preserve the optimizer's parameter references.
    actor, optimizer = deepcopy((parent, opt))
    mid = course.resume(root, first['sha256'], actor, optimizer, rounds, 0, None)
    end = course.resume(root, pin, actor, optimizer, rounds, 1, first['sha256'])
    require(mid == first['receipt'] and end == last['receipt'] and mid['adam'][1] == end['adam'][0],
            'Changed expanded training evidence')
    return actor.eval(), end


def run(rules, output, bun, child, mirror, check):
    require(sum((bool(child), mirror, check)) == 1, 'Choose one operation')
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'Use CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1244)
    rounds = course.schedule(bun, rules)
    pairs = game.resolve(bun, rules, requests())
    verify_pairs(pairs, rounds)
    field = evidence(bun)
    doc, _, parent, opt = checkpoint.load(game.command(bun, rules))
    for group, subset in DECKS.items():
        require(tuple(doc['pairs'][group][s] for s in SIDES) == subset[0], 'Changed original preset')
    parent.eval()
    if check:
        return dict(field=game.hash_json(field), schedule=SCHEDULE, deals=len(pairs), decks=len(lists(pairs)))
    pin, actor = None, None
    if child:
        folder, pin = child
        actor, receipt = reload_child(Path(folder), pin, parent, opt, rounds)

    output = output.absolute()
    require(output.parent.resolve(strict=True) == output.parent, 'Unsafe output location')
    output.mkdir(exist_ok=True)
    require(output.resolve(strict=True) == output, 'Linked output directory')
    table = {}
    with _claim(output):
        for arm in ((MIRROR,) if mirror else (MIRROR, *SIDES)):
            file = output/('mirror.json' if arm == MIRROR else f'{pin}-{arm}.json')

            def simulate():
                nets = policies(arm, parent, actor)
                result = game.play(bun, rules, pairs, [nets]*len(pairs), label=LABEL, temperature=TEMP)
                require(field == evidence(bun) and game.hash_json(pairs) == SCHEDULE, 'Field changed during play')
                return result[0]

            table[arm] = collect(file, arm, field, pin, simulate)
            print('Verified', arm, game.hash_json(table[arm]), file=sys.stderr, flush=True)
        game.check_rules(rules)
        require(field == evidence(bun), 'Field changed')
        if mirror:
            return dict(control=game.hash_json(table[MIRROR]), games=len(pairs))
        result = dict(control=game.hash_json(table[MIRROR]), checkpoint=pin, field=game.hash_json(field),
                      receipt=game.hash_json(receipt), outcomes=game.hash_json(table), scores=score(table))
        file = output/f'{pin}-score.json'
        if os.path.lexists(file):
            require(json.loads(regular(file).read_bytes()) == result, 'Different completed trial')
        else:
            publish(file, result)
        return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('rules', type=Path)
    cli.add_argument('output', type=Path)
    cli.add_argument('--bun', default=shutil.which('bun'))
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--mirror', action='store_true')
    mode.add_argument('--child', nargs=2, metavar=('FOLDER', 'PIN'))
    print(json.dumps(run(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
