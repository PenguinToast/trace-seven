"""E1503. Score actual newly legal Runner plays in verified self-play.

Use turn_discovery_score.py --follow alongside both E1503 arms. Then
use --read to recheck inputs and print results without simulations.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import turn_discovery as study
from turn_discovery import DRAWS, ROOT, ARMS, game, regular, require, wide, _claim
from peer_follow import save


def counts(turns, logs, end):
    require(end['winner'] in ('corp', 'runner'), 'Missing result')
    data, observed = opportunities(turns, logs, end['steps'])
    data.update(win=int(end['winner']=='runner'))
    return data, observed


def opportunities(turns, logs, steps):
    require(len(turns) == len(logs), 'Different turn count')
    data = Counter(games=1, steps=steps, turns=len(turns))
    observed = set()
    for v, log in zip(turns, logs, strict=True):
        target = set(v['hand'])-set(v['offered'])
        found, used = v['found'], v['used']
        limit = v['menus']
        require(v['round'] == log['turn'] and limit == log['menus'] > 0 and v['clicks'] > 0
                and set(used) <= set(found) <= target
                and all(2 <= first <= used.get(k, limit) <= limit for k,first in found.items())
                and 1 <= len(log['kinds']) <= limit, 'Changed main menu or invalid subsequent action')
        observed.update(found)
        data.update(menus=limit, kinds=len(log['kinds']), eligible=int(bool(target)), blocked=len(target),
                    found=len(found), late=sum(i >= 3 for i in found.values()), used=len(used),
                    late_used=sum(found[k] >= 3 for k in used),
                    alignment=log['alignment'], kl=log['kl'], tv=log['tv'])
    data.update(any_late=int(bool(data['late'])), any_found=int(bool(data['found'])),
                prints=len(observed))
    return data, observed


def effect(clean, hold, draws):
    # Each row contains all shuffles of one registration pairing, including
    # games without any initially blocked events or any subsequent moves.
    diff = np.array([h-c for c,h in zip(clean, hold, strict=True)], np.float64)
    require(len(diff) == DRAWS*102 and np.isfinite(diff).all(), 'Incomplete field')
    rows = diff.reshape(DRAWS, 102)
    paired = rows.mean(axis=0)[draws].mean(axis=1)
    return dict(delta=float(diff.mean()), interval=np.quantile(paired, [.025,.975]).tolist(),
                by_shuffle=rows.mean(axis=1).tolist())


def summarize(by_arm):
    result = {}
    totals = {}
    for arm in ARMS:
        rows = by_arm[arm]
        require(len(rows) == 102*DRAWS, 'Unpaired field')
        totals[arm] = Counter()
        for r, _ in rows:
            totals[arm].update(r)
        data = totals[arm]
        result[arm] = dict(total=dict(data), distinct=len(set().union(*(o for _,o in rows))),
                           late_per_1000_mains=1000*data['late']/data['menus'],
                           late_per_blocked=data['late']/data['blocked'] if data['blocked'] else None,
                           kl_per_main=data['kl']/data['menus'], tv_per_main=data['tv']/data['menus'])
    require(totals['clean']['kl'] == totals['clean']['tv'] == 0 and totals['hold']['tv'] > 0,
            'Missing exploration contrast')
    draws = np.random.default_rng(1503).integers(0, 102, size=(12000, 102))
    result['per_game'] = {m:effect(*[[r[m] for r,_ in by_arm[k]] for k in ARMS], draws)
                          for m in ('late','late_used','any_late','found','any_found','used','blocked',
                                    'prints','alignment','win','steps','turns','menus','kinds')}
    if any(x['capped'] for x in totals.values()):
        # A censored prefix contributes to observed offers only. Never
        # report an implicit draw, loss or paired win-rate estimate.
        del result['per_game']['win']
    return result


def audit(bun, root, doc, dest, read):
    stamp = dict(collection=doc['digest'], observer=sha256(
        regular(HERE/'offline/turn_discovery.ts').read_bytes().replace(b'\r\n', b'\n')).hexdigest())
    tape = doc['tape']
    if not dest.exists():
        require(not read, 'Missing turn replay')
        with TemporaryDirectory() as tmp:
            src = Path(tmp)/'replay.json'
            game.store(src, {k:tape[k] for k in ('pairs','ends','choices')})
            report = json.loads(subprocess.check_output(
                [*game.command(bun, root, 'turn_discovery'), src], timeout=1800))
        wide.field.current(root)
        require(report['ends'] == tape['ends'], 'Changed referee')
        digest = game.hash_json([stamp, report])
        save(dest, dict(stamp=stamp, report=report, digest=digest), exclusive=True)
    item = json.loads(regular(dest).read_bytes())
    report = item['report']
    require(item['stamp'] == stamp and item['digest'] == game.hash_json([stamp, report])
            and report['ends'] == tape['ends'], 'Replayed results changed')
    rows = [counts(*r) for r in zip(report['turns'], tape['logs'], tape['ends'], strict=True)]
    return rows, item['digest']


def run(follow, read):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and ROOT.resolve(strict=True) == ROOT.absolute(), 'Expected local CPU session')
    field = wide.field
    bun = shutil.which('bun')
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1503)
    torch.set_num_threads(2)
    with _claim(ROOT), TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()/field.NEW
        require(field.stage(root, field.NEW) == field.EXPECTED[field.NEW], 'Changed rules')
        study.restore(bun, root)
        table = {arm:[] for arm in ARMS}
        inputs = []
        for draw in range(DRAWS):
            label, pairs = study.schedule(bun, root, draw)
            for arm in ARMS:
                src = ROOT/arm/f'{draw}.json'
                dest = ROOT/f'{arm}-{draw}.json'
                if follow:
                    until = time.monotonic()+5400
                    while not src.exists() and time.monotonic() < until:
                        time.sleep(4)
                    # The collector uses create-only writes. A complete JSON
                    # footer must be present before validating the artifact.
                    for _ in range(10):
                        try:
                            json.loads(regular(src).read_bytes())
                        except json.JSONDecodeError:
                            time.sleep(1)
                        else:
                            break
                doc = study.read(src, study.session(bun, arm, label, pairs))
                rows, pin = audit(bun, root, doc, dest, read)
                print('Checked', arm, draw, pin, file=sys.stderr, flush=True)
                inputs.append(pin)
                table[arm].extend(rows)
        return dict(inputs=inputs, digest=game.hash_json(inputs), results=summarize(table))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--follow', action='store_true')
    mode.add_argument('--read', action='store_true')
    print(json.dumps(run(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
