"""E1415. Train the expanded Scratch learner with one alternative per eligible game.

From operator game/ run catalog_plan.py NEW_OUTPUT on CPU. To verify the
published model, optimizer and both TS tapes later use OUTPUT --verify PIN.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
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
from catalog_lines import Lines
import catalog_loss
import catalog_ordinary as prior
import catalog_parent as parent
from checkpoint_window import regular, require
import expanded_checkpoint as checkpoint
import expanded_play as game


def software(bun):
    files = ('catalog_plan', 'catalog_parent', 'catalog_lines', 'catalog_loss', 'fork_history',
             'fork_coupling', 'fork_race', 'fork_surrogate', 'fork_update', 'actor_drift',
             'arena', 'plan_features', 'span_window', 'circuit_gate')
    hashes = {name: sha256(regular(HERE/(name+'.py')).read_bytes().replace(b'\r\n', b'\n')).hexdigest()
              for name in files}
    return dict(parent.software(bun), planning_code=game.hash_json(hashes))


def totals(proof):
    def summary(tape):
        ends = tape['ends']
        require(len(ends) == len(proof['pairs']) == len(tape['choices'])
                and all(e['deal'] == i and e['steps'] == len(tape['choices'][i])+e['passes']
                        and e['winner'] in prior.batch.SIDES for i, e in enumerate(ends)),
                'Bad expanded results')
        return dict(audit=game.hash_json(ends), steps=sum(e['steps'] for e in ends),
                    rows=sum(map(len, tape['choices'])), wins=dict(Counter(e['winner'] for e in ends)))

    live, other = proof['live'], proof['other']
    roots = {r['deal']: r for r in proof['log']}
    require(0 < len(roots) == len(proof['log']) and set(roots) <= set(range(len(proof['pairs']))),
            'Repeated or missing comparisons')
    for i, (a, b) in enumerate(zip(live['choices'], other['choices'], strict=True)):
        if i not in roots:
            require(a == b and live['ends'][i] == other['ends'][i], 'Missing intervention')
            continue
        root = roots[i]
        t, pair = root['tick'], root['pair']
        require(0 <= t < min(len(a), len(b)) and a[:t] == b[:t]
                and a[t] == pair['live'] and b[t] == pair['extra'] and a[t] != b[t],
                'Changed intervention or prefix')
        for key, tape in (('live', live), ('extra', other)):
            cut = root[key+'_cut']
            if cut is None:
                require(root[key] == (1. if tape['ends'][i]['winner'] == 'runner' else -1.),
                        'Wrong terminal fallback')
            else:
                require(t < cut < len(tape['choices'][i]) and -1 <= root[key] <= 1, 'Wrong forecast')
    return dict(**summary(live), other=summary(other), games=len(proof['pairs']), branches=len(roots),
                terminal={k:sum(r[k+'_cut'] is None for r in roots.values()) for k in ('live', 'extra')},
                tape=game.hash_json(proof))


def verify(output, pin, anchors, pairs, bun, latest, replay):
    _, _, net, opt = checkpoint.load(game.command(bun, latest))
    report = checkpoint.restore(output, pin, net, opt)
    proof = json.loads(regular(output/'games.json').read_bytes())
    require(proof['pairs'] == pairs and report['adam'][0] == anchors['start']
            and all(report.get(k) == v for k, v in {**anchors, **totals(proof)}.items())
            and report['planning']['passes'] == [report['branches']]*2, 'Changed planning evidence')
    if replay:
        with TemporaryDirectory() as tmp:
            source = Path(tmp)/'schedule.json'
            game.store(source, pairs)
            for name in ('live', 'other'):
                tape = Path(tmp)/(name+'.json')
                game.store(tape, dict(seeds=[p['seed'] for p in pairs], choices=proof[name]['choices']))
                audit = json.loads(subprocess.check_output(
                    [*game.command(bun, latest, 'expanded_round'), '--audit', source, tape], timeout=1800))
                require(audit == dict(checked=proof[name]['ends']), 'Changed replay '+name)
        parent.current(latest)
    return dict(sha256=pin, receipt=report)


def run(output, verify_pin):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    output = output.absolute()
    require(output.parent == Path('.neural').resolve(strict=True) and output.resolve() == output
            and os.path.lexists(output) == (verify_pin is not None), 'Use fresh operator output or verify')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(parent.SEED)
    np.random.seed(parent.SEED)
    random.seed(parent.SEED)
    bun = shutil.which('bun')
    old = Path('.neural/expanded-e1243/rules').absolute()
    with TemporaryDirectory() as tmp:
        latest = Path(tmp).resolve()/parent.NEW
        require(parent.stage(latest, parent.NEW) == parent.EXPECTED[parent.NEW], 'Unexpected game archive')
        anchors, pairs, models, registered = parent.field(bun, old, latest)
        anchors['software'] = software(bun)
        print('Field', game.hash_json(anchors), flush=True)
        if verify_pin is not None:
            checked = verify(output, verify_pin, anchors, pairs, bun, latest, True)
            require(checked == json.loads(regular(output/'verified.json').read_bytes()), 'Changed publication')
            print('Restored and replayed', verify_pin, flush=True)
            return

        doc, base, net, opt = models
        lines = Lines(len(pairs), parent.LABEL, anchors['round'])
        start = perf_counter()
        proof, histories, targets = lines.run(bun, latest, parent.current, pairs, net)
        info = totals(proof)
        print('Both tapes verified', json.dumps(info), flush=True)
        elapsed = perf_counter()-start
        live = proof['live']
        ends = live['ends']
        rows = prior.batch.authorize(ends, dict(checked=ends), live['choices'], histories)
        visible = prior.exposure(histories, registered)
        before = net.design.weight.detach().clone()
        start = perf_counter()
        stats = catalog_loss.train_sample(doc, base, net, opt, ends, rows, formats=('historical', 'reboot'),
                                          seed=parent.SEED, entropy=anchors['entropy'],
                                          visits=lines.visits, targets=targets)
        stats.pop('games')
        moved = set(torch.nonzero((before != net.design.weight.detach()).any(dim=1)).flatten().tolist())
        extra = {i for i in registered if i > prior.transfer.ORIGINAL}
        require(extra <= moved and stats['adam'][0] == anchors['start']
                and stats['planning']['roots'] == info['branches'], 'Incomplete update')
        report = dict(anchors, **stats, **info, exposure=visible, visit_rows=lines.visits.summary(),
                      expanded_moved=len(extra), rollout_and_audit_s=elapsed, train_s=perf_counter()-start)
        report = json.loads(json.dumps(report, allow_nan=False))
        parent.current(latest)
        game.check_rules(old)
        require(software(bun) == anchors['software'], 'Operator changed during training')
        output.mkdir()
        game.store(output/'games.json', proof)
        pin = checkpoint.publish(output, net, opt, report)
        checked = verify(output, pin, anchors, pairs, bun, latest, False)
        require(checked == dict(sha256=pin, receipt=report), 'Changed checkpoint')
        game.store(output/'verified.json', checked)
        print('Verified', pin, json.dumps(report, sort_keys=True), flush=True)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    parser.add_argument('--verify', dest='verify_pin')
    run(**vars(parser.parse_args()))
