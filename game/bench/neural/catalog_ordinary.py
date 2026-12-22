"""E1310. One audited, teacher-free CPU update on ordinary constructed presets.

From operator game/ with CUDA hidden and the pinned Bun 1.4.4 on PATH,
run catalog_ordinary.py .neural/catalog-ordinary-e1310 --check to verify
the two engine revisions, registrations and both E1243 checkpoints.
Omit --check to play, audit, train and restore. Use --verify CHILD_SHA
to repeat the terminal readback and full TS replay without training.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import catalog_batch as batch
from catalog_drift import stage, EXPECTED, NEW, OLD
from catalog_refresh import current
import catalog_transfer as transfer
from checkpoint_window import regular, require
from controls import runtime_identity
import expanded_checkpoint as checkpoint
import expanded_course as course
import expanded_duel as duel
import expanded_play as game
from repeat_visits import MIX, VISIT, Visits
from span_window import _bind


LABEL = 'ordinary-e1310'
SEED = 1310001
BUN = 'cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244'
GROW = '6a8a422b2d82203ceb61f265065c885bc0705d8767e543c91fc02c83e729c289'
FIRST = 'e895d8ab06a1df5a8288bb8afd42642d0d230198bf2ecaa2193ee1c28e519bc1'
LAST = 'a7b920b8b76d42a2177e663525aba0ece586a4254c293d63148358501397c9dc'
KEYS = '91bd83c95655ca3f323ae296f5529e189f85c1a4bb30f6b2e4844cf899bb34c4'
SCHEDULE = '97036cd3282cac09d693ef39b15c87b65043a613ffdea6d0d81c872497511576'
RESERVED = 'e3f5385950a287b06b20a23c98d9a3b44a10530d0457573a469ae7b3fd740224'
FORMATS = {'unlimited': 12, 'history:eternal-vantage_point:eternal_points_list_26_03': 12,
           'history:reboot-new_normal:': 20, 'history:standard-system_core_2019:standard_mwl_3_1': 1}


def requests(rules):
    """Use the full same-format crosses of the non-evaluation preset groups."""
    held = {k for pairs in duel.DECKS.values() for p in pairs for k in p}
    items = []
    for name in ('originalDecks', 'eternalSparring', 'rebootPreconstructed'):
        decks = json.loads(regular(rules/'data'/(name+'.json')).read_bytes())
        items.extend(product(*(sorted(k for k, d in decks.items() if d['side'] == side and k not in held)
                               for side in batch.SIDES)))
    items.append(('nrdb72c48286-91df-4a28-ac51-d9a2ba5ef34f', 'nrdb7911fe42-a147-471f-8347-157c1665c90c'))
    rows = [dict(corp=c, runner=r, seed=f'{LABEL}/{i}') for i, (c, r) in enumerate(items)]
    require(len(held) == 48 and not any(k in held for p in items for k in p)
            and len(items) == len(set(items)) == 45 and game.hash_json(rows) == KEYS,
            'Changed preset keys or evaluation overlap')
    return rows


def coverage(pairs, reserved, rounds):
    """Exclude physical aliases even if the key, format or name is different."""
    held = duel.lists(reserved)
    decks = duel.lists(pairs)
    require(len(held) == 48 and game.hash_json(sorted(held)) == RESERVED and not held.intersection(decks),
            'Changed reserve or evaluation alias')
    require(not any(decks.intersection(duel.lists(r)) for r in rounds), 'Reused E1243 registration')

    def matchup(p):
        return tuple((p[s]['identity'], tuple(sorted(p[s]['cards'].items()))) for s in batch.SIDES)

    formats = Counter(p['corp']['format'] for p in pairs)
    ids = {k for p in pairs for s in batch.SIDES for k in (p[s]['identity'], *p[s]['cards'])}
    identities = {d[1] for d in decks}
    require(len(decks) == 25 and len(ids) == 366 and len(identities) == 23 and formats == FORMATS
            and all(p['runner']['format'] == p['corp']['format'] and p['seed'] == f'{LABEL}/{i}'
                    for i, p in enumerate(pairs)) and len({matchup(p) for p in pairs}) == len(pairs) == 45
            and game.hash_json(pairs) == SCHEDULE, 'Changed physical training schedule')
    return dict(decks=len(decks), matches=len(pairs), identities=len(identities), registered=len(ids),
                formats=dict(formats), excluded=len(held)), ids


def ancestor(origin, rounds, net, opt):
    """Restore both generations onto the same optimizer and verify the whole chain."""
    previous, before = None, 1_006_560
    for i, (pin, step) in enumerate(((FIRST, 1_006_946), (LAST, 1_007_352))):
        saved = json.loads(regular(origin/f'round-{i}'/'verified.json').read_bytes())
        receipt = course.resume(origin, pin, net, opt, rounds, i, previous)
        require(saved == dict(sha256=pin, receipt=receipt) and receipt['adam'] == [before, step]
                and receipt['teacher_free'] is True and receipt['parent'] == GROW and receipt['previous'] == previous,
                'Changed E1243 ancestry')
        previous, before = pin, step
    require(net._expanded_next == (2, before, LAST) and opt.param_groups[0]['lr'] == .000003,
            'Wrong expanded optimizer')
    return before


def software(bun):
    runtime = runtime_identity(str(bun))
    require(runtime['version'] == '1.4.4' and runtime['sha256'] == BUN, 'Changed operator Bun')
    files = ('catalog_ordinary.py', 'catalog_drift.py', 'catalog_refresh.py', 'catalog_batch.py',
             'catalog_transfer.py', 'expanded_course.py', 'expanded_checkpoint.py', 'expanded_duel.py',
             'expanded_play.py', 'repeat_visits.py', 'learning.py', 'native.py', 'native_resume.py',
             'offline/catalog_batch.ts', 'offline/expanded_catalog.ts', 'offline/expanded_round.ts',
             'offline/catalog_oracle.ts', 'offline/catalog_preflight.ts', 'offline/catalog_coverage.ts')
    code = {k: sha256(regular(HERE/k).read_bytes().replace(b'\r\n', b'\n')).hexdigest() for k in files}
    return dict(bun=BUN, version=runtime['version'], torch=str(torch.__version__), numpy=np.__version__,
                python=sys.version, threads=torch.get_num_threads(), sources=game.hash_json(code),
                reference=duel.reference_hash())


def field(bun, old, latest):
    game.check_rules(old)
    current(latest)
    require(EXPECTED[OLD] == (668, game.RULES) and checkpoint.PARENT == GROW
            and (VISIT, MIX) == (4,.25), 'Changed E1310 training conditions')
    rounds = course.schedule(bun, old)
    # Registration checks alone. No evaluation schedule goes to play or training.
    reserve = game.resolve(bun, old, duel.requests())
    duel.verify_pairs(reserve, rounds)
    pairs = game.resolve(bun, latest, requests(latest))
    registration, ids = coverage(pairs, reserve, rounds)
    old_doc, _, base, _ = checkpoint.load(game.command(bun, old))
    doc, parent, net, opt = checkpoint.load(game.command(bun, latest))
    require(old_doc['cards'] == doc['cards'] and base.spec == net.spec and torch.equal(base.prints, net.prints),
            'Changed ordered vocabulary or printed features')
    before = ancestor(old.parent/'training-b', rounds, net, opt)
    index = {k: i for i, k in enumerate(net.spec['cardIds'], 1)}
    registered = {index[k] for k in ids}
    groups = {g: len(ids.intersection(doc[g])) for g in ('historical', 'reboot')}
    require(min(groups.values()) > 0 and sum(groups.values()) == sum(i > transfer.ORIGINAL for i in registered),
            'Missing expanded format')
    anchors = dict(study='E1310', seed=SEED, label=LABEL, previous=LAST, parent=GROW, midpoint=FIRST,
                   course=course.COURSE, round=2, old_rules=game.RULES, revision=NEW, rules=EXPECTED[NEW][1],
                   vocabulary=transfer.EXTENSION, schedule=SCHEDULE, keys=KEYS, excluded=RESERVED,
                   teacher_free=True, passes=2, temperature=1., entropy=.003, mix=MIX, visit=VISIT,
                   start=before, software=software(bun), coverage=dict(registration, expanded=groups))
    return anchors, pairs, (doc, parent, net, opt), registered


def exposure(histories, registered):
    """Count physical ID fields, separate from the constant registration rows.

    An action identifying a print need not resolve that print's ability.
    """
    result = {}
    for side in batch.SIDES:
        board, menu, chosen = set(), set(), set()
        for (_, who), history in histories.items():
            if side != who:
                continue
            for row,*_ in history:
                b, a, k = map(int, row[:3])
                require(b > 0 and 0 <= k < a and len(row) == 52+33*b+36*a, 'Bad action tape')
                start = 52+32*b
                entities = row[52:start].reshape(b, 32)
                board.update(map(int, entities[entities[:, 1] > 2, 0]))
                moves = row[start:-b:36]
                menu.update(map(int, moves))
                chosen.add(int(moves[k]))

        def counts(ids):
            return dict(prints=len(ids-{0}), registered=len(ids & registered),
                        expanded=sum(i > transfer.ORIGINAL for i in ids))
        result[side] = dict(board=counts(board), menu=counts(menu), selected=counts(chosen))
    return result


def verify(root, pin, anchors, pairs, bun, latest, *, replay):
    """Restore into a new expanded model and optimizer, and bind it to the audited tape."""
    _, _, net, opt = checkpoint.load(game.command(bun, latest))
    receipt = checkpoint.restore(root, pin, net, opt)
    proof = json.loads(regular(root/'games.json').read_bytes())
    ends, choices = proof['ends'], proof['choices']
    require(json.loads(regular(root/'anchors.json').read_bytes()) == anchors
            and all(receipt.get(k) == v for k, v in anchors.items()) and receipt['adam'][0] == anchors['start']
            and len(ends) == len(choices) == len(pairs) and proof['pairs'] == pairs
            and game.hash_json(proof) == receipt['tape'] and game.hash_json(ends) == receipt['audit'],
            'Changed E1310 evidence')
    if replay:
        with TemporaryDirectory() as tmp:
            source, tape = Path(tmp)/'schedule.json', Path(tmp)/'replay.json'
            game.store(source, pairs)
            game.store(tape, dict(seeds=[p['seed'] for p in pairs], choices=choices))
            audit = json.loads(subprocess.check_output(
                [*game.command(bun, latest, 'expanded_round'), '--audit', source, tape], timeout=1800))
            require(audit == dict(checked=ends), 'Changed full Match replay')
        current(latest)
    return dict(sha256=pin, receipt=receipt)


def run(output, *, check=False, verify_pin=None):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    output = output.absolute()
    require(output.parent == Path('.neural').resolve(strict=True) and output.resolve() == output and
            os.path.lexists(output) == (verify_pin is not None), 'Use a fresh operator .neural directory or verify')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    np.random.seed(SEED)
    random.seed(SEED)
    bun = shutil.which('bun')
    old = Path('.neural/expanded-e1243/rules').absolute()
    with TemporaryDirectory() as tmp:
        latest = Path(tmp).resolve()/NEW
        require(stage(latest, NEW) == EXPECTED[NEW], 'Unexpected E1291 rules')
        anchors, pairs, models, registered = field(bun, old, latest)
        print('Checked', game.hash_json(anchors), json.dumps(anchors, sort_keys=True), flush=True)
        if check:
            return
        if verify_pin is not None:
            verified = verify(output, verify_pin, anchors, pairs, bun, latest, replay=True)
            require(verified == json.loads(regular(output/'verified.json').read_bytes()), 'Different verification')
            print('Restored and replayed', verify_pin, flush=True)
            return
        output.mkdir()
        game.store(output/'anchors.json', anchors)
        doc, parent, net, opt = models
        clock = Visits()
        started = perf_counter()
        ends, choices, histories = _bind(game.play, check_rules=current)(
            bun, latest, pairs,[(net, net)]*len(pairs), label=LABEL, temperature=1., visits=clock)
        elapsed = perf_counter()-started
        proof = dict(pairs=pairs, ends=ends, choices=choices)
        game.store(output/'games.json', proof)
        rows = batch.authorize(ends, dict(checked=ends), choices, histories)
        visible = exposure(histories, registered)
        before = net.design.weight.detach().clone()
        started = perf_counter()
        stats = transfer.train_sample(doc, parent, net, opt, ends, rows, formats=('historical', 'reboot'),
                                      seed=SEED, entropy=anchors['entropy'], visits=clock)
        stats.pop('games')
        moved = set(torch.nonzero((before != net.design.weight.detach()).any(dim=1)).flatten().tolist())
        extra = {i for i in registered if i > transfer.ORIGINAL}
        require(clock.replayed is not None and len(clock.replayed) == len(rows)
                and extra <= moved and stats['adam'][0] == anchors['start'], 'Incomplete expanded update')
        report = dict(anchors, **stats, games=len(pairs), tape=game.hash_json(proof), audit=game.hash_json(ends),
                      steps=sum(e['steps'] for e in ends), skipped=sum(e['passes'] for e in ends),
                      longest=max(e['steps'] for e in ends), wins=dict(Counter(e['winner'] for e in ends)),
                      exposure=visible, visit_rows=clock.summary(), expanded_moved=len(extra & moved),
                      rollout_and_audit_s=elapsed, train_s=perf_counter()-started)
        report = json.loads(json.dumps(report, allow_nan=False))
        current(latest)
        game.check_rules(old)
        require(anchors['software'] == software(bun), 'Operator changed during training')
        pin = checkpoint.publish(output, net, opt, report)
        verified = verify(output, pin, anchors, pairs, bun, latest, replay=False)
        require(verified == dict(sha256=pin, receipt=report), 'Changed E1310 readback')
        game.store(output/'verified.json', verified)
        print('Verified', pin, json.dumps(report, sort_keys=True), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('output', type=Path)
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--verify', dest='verify_pin', metavar='CHILD_SHA')
    run(**vars(cli.parse_args()))
