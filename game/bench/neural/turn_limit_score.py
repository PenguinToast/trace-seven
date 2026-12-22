"""E1507. Count every observed opportunity, retaining a known truncated pair.

Use turn_limit_score.py --follow after the E1503 jobs and E1507 partial
collectors have started, then --read to recheck the completed audit files.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from peer_follow import save
import turn_discovery_score as score
from turn_limit import ROOT, study, wide, _claim, game, regular, require, identity, LIMIT
from turn_third import evidence, FAILURES


def split(tape, deal):
    """Number the other games locally for the original complete-game verifier."""
    subset = {}
    for k in ('pairs','ends','logs','choices'):
        rows = tape[k]
        require(len(rows) == 102, 'Incomplete batch')
        subset[k] = rows[:deal]+rows[deal+1:]
    cap = tape['ends'][deal]
    require(cap['winner'] is None and cap['steps'] == LIMIT
            and [e['deal'] for e in tape['ends']] == list(range(102))
            and all(e['winner'] in ('corp','runner') for e in subset['ends']), 'Unexpected censoring')
    subset['ends'] = [dict(e,deal=i) for i,e in enumerate(subset['ends'])]
    return subset, dict(pair=tape['pairs'][deal], choices=tape['choices'][deal], end=cap)


def check(bun, root, doc, arm, draw, deal, read):
    tape = doc['tape']
    subset, prefix = split(tape, deal)
    subset_doc = dict(digest=game.hash_json([doc['digest'],deal,subset]), tape=subset)
    rows, pin = score.audit(bun, root, subset_doc, ROOT/f'{arm}-{draw}-complete.json', read)
    dest = ROOT/f'{arm}-{draw}-prefix.json'
    stamp = dict(remaining=pin, prefix=game.hash_json(prefix), observer=sha256(
        regular(study.HERE/'offline/turn_limit.ts').read_bytes().replace(b'\r\n',b'\n')).hexdigest())
    if not dest.exists():
        require(not read, 'Missing prefix')
        with TemporaryDirectory() as tmp:
            path = Path(tmp)/'prefix.json'
            game.store(path, prefix)
            report = json.loads(subprocess.check_output(
                [*game.command(bun,root,'turn_limit'),path], timeout=1800))
        wide.field.current(root)
        save(dest, dict(stamp=stamp, report=report, digest=game.hash_json([stamp, report])), exclusive=True)
    verified = json.loads(regular(dest).read_bytes())
    report = verified['report']
    require(verified['stamp'] == stamp and verified['digest'] == game.hash_json([stamp,report]),
            'Changed prefix')
    data, seen = score.opportunities(report['turns'], tape['logs'][deal], LIMIT)
    data['capped'] = 1
    rows.insert(deal, (data, seen))
    print('Censored', arm, draw, deal, data['menus'], report['frequent'][:2], file=sys.stderr, flush=True)
    return rows, verified['digest']


def run(follow, read):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and ROOT.resolve(strict=True) == ROOT.absolute(), 'Expected local operator')
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1503)
    torch.set_num_threads(2)
    bun = shutil.which('bun')
    field = wide.field
    data = {}
    with _claim(study.ROOT), TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()/field.NEW
        require(field.stage(root,field.NEW) == field.EXPECTED[field.NEW], 'Changed release')
        study.restore(bun, root)
        # Consume whichever published batch is ready. Presentation and
        # resampling order below are fixed independently of completion time.
        todo = [(arm,draw) for draw in range(study.DRAWS) for arm in study.ARMS]
        cutoff = time.monotonic()+5400
        while todo:
            arm,draw = todo.pop(0)
            capped = (arm,draw) in FAILURES
            path = (ROOT if capped else study.ROOT)/arm/f'{draw}.json'
            if follow and (not path.exists() or time.time()-path.stat().st_mtime < 3):
                require(time.monotonic()<cutoff, 'Still waiting for '+str(path))
                todo.append((arm,draw))
                time.sleep(4)
                continue
            label, pairs = study.schedule(bun, root, draw)
            if capped:
                deal, failure, _ = evidence(arm,draw,pairs)
                doc = study.read(path, identity(bun,arm,label,pairs,failure))
                rows, pin = check(bun,root,doc,arm,draw,deal,read)
            else:
                doc = study.read(path, study.session(bun,arm,label,pairs))
                rows, pin = score.audit(bun,root,doc,study.ROOT/f'{arm}-{draw}.json',read)
            data[arm,draw] = (rows,pin)
            print('Verified', arm, draw, pin, file=sys.stderr, flush=True)
    inputs = [data[a,d][1] for d in range(study.DRAWS) for a in study.ARMS]
    table = {a:[row for d in range(study.DRAWS) for row in data[a,d][0]] for a in study.ARMS}
    report = score.summarize(table)
    masks = [[i for i,(r,_) in enumerate(t) if r['capped']] for t in table.values()]
    expected = [sorted(d*102 + v[0] for (arm,d),v in FAILURES.items() if arm == a) for a in study.ARMS]
    require(masks == expected and 'win' not in report['per_game'], 'Unexpected censoring')
    excluded = set().union(*masks)
    # Show the paired sensitivity without either censored game. Keep
    # completion and the primary per-scheduled-game measurement distinct.
    sensitivity = {}
    for a,rows in table.items():
        complete = [r for i,(r,_) in enumerate(rows) if i not in excluded]
        sensitivity[a] = dict(games=len(complete), **{k:sum(r[k] for r in complete)
                              for k in ('late','found','late_used','used','win','menus','steps')})
    return dict(inputs=inputs, digest=game.hash_json(inputs), results=report, completed=sensitivity, censored=masks)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--follow', action='store_true')
    mode.add_argument('--read', action='store_true')
    print(json.dumps(run(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
