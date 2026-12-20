"""E802. Regularized two-seat training from E769's independent parents.

Run --stage, --train, --report. The latter only reads the saved training.
See anchor_panels.py for the CPU stages and matched score readback.
"""
import argparse
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_learner
import continued_training as training
from dual_report import digest, require
import e769_inputs as controls
import native
import tail_pairs as tapes


ROOT = Path('.neural/anchor-e802')
CONFIG = dict(dispatch=False, two_step=False, scatter_crossover=True, anchor_credit=True)


def opening(folder, n):
    old = controls.ROOT/'graph'/folder.name
    require(n in (1, 2) and folder.parent == ROOT/'graph', 'Unexpected anchored opening')
    training.check_prefix(folder, old, n, identical_updates=False, standard_credit=True)
    rows = [r for r in training.records(folder) if 'iteration' in r]
    require(all((row['behavior_sha256'] == row['baseline_behavior_sha256']) == (i == 0)
                for i, row in enumerate(rows[:n])), 'Missing or premature credit transformation')


def stage():
    require(not ROOT.exists(), 'E802 directory already exists')
    plan = controls.plan()
    require(digest((tapes.ROOT/'trained.json').read_bytes()) == tapes.REPORT, 'Unknown baseline')
    raw = {a: (controls.ROOT/(a+'.json')).read_bytes() for a in 'ab'}
    require({a: digest(v) for a, v in raw.items()} == plan.pins, 'Changed deals')
    ROOT.mkdir()
    for arm, data in raw.items():
        (ROOT/(arm+'.json')).write_bytes(data)
    return check()


def check():
    plan = training.check(ROOT, CONFIG)
    require(plan == controls.plan() and plan.rounds == 24, 'Wrong E769 pair')
    for slot, arm in enumerate('ab'):
        path = ROOT/'graph'/(arm+'-graph')
        opts = vars(native.arguments(training.command(ROOT, slot, path, CONFIG)))
        ordinary = dict(CONFIG)
        del ordinary['anchor_credit']
        prior = vars(native.arguments(training.command(ROOT, slot, path, ordinary)))
        require(opts == dict(prior, anchor_credit=True) and 'anchor_credit' not in prior
                and opts['epochs'] == 2 and opts['carry_adam'] and opts['shared_encoder']
                and opts['checkpoint'] == plan.parents[arm] and opts['exe'] == plan.exe
                and opts['seed'] == plan.seeds[arm] and opts['workload'] == ROOT/(arm+'.json'),
                'Changed treatment settings')
    return dict(seeds=plan.seeds, parents=plan.fingerprints, deals=plan.pins, coefficient=anchor_learner.COEFFICIENT)


RECOVERY = Path('.neural/anchor-e802r')
START = 3
HASHES = ('1df9a605db9fd01afa87705302256a14cd9f49aa4f9fb6857a70a18e4b618d2d',
          'efe6727257cdba150b80cae4083f50fc850893ed4793a77cc18f33357474021a')


def checkpoint(slot):
    path = ROOT/'graph'/('ab'[slot]+'-graph')/'0002.pt'
    require(digest(path.read_bytes()) == HASHES[slot], 'Changed verified boundary')
    return path


def check_replay(folder, slot):
    """Bind the one unsaved update per policy to its original verification."""
    original = ROOT/'graph'/folder.name
    old, new = [p/'0003.json' for p in (original, folder)]
    for suffix in ('.json', '.choices.json'):
        require(old.with_suffix(suffix).read_bytes() == new.with_suffix(suffix).read_bytes(),
                'Changed aborted tape')
    a, b = [json.loads(p.with_suffix('.audit.json').read_bytes()) for p in (old, new)]
    require(all(a[k] == b[k] for k in ('checked', 'disputed', 'replayed')), 'Changed audit')
    if slot == 0:
        before, after = [next(u for u in training.records(f) if u.get('iteration') == START)
                         for f in (original, folder)]
        require(all(before[k] == after[k] for k in ('rollout_sha256', 'baseline_behavior_sha256', 'behavior_sha256'))
                and before['anchor_credit']['reference_sha256'] == after['anchor_credit']['reference_sha256'],
                'Shared reference graphs changed behavior or training inputs')


def recover():
    check()
    require(not RECOVERY.exists() and not (ROOT/'graph/finish.json').exists(), 'Already recovered or finished')
    for slot, arm in enumerate('ab'):
        checkpoint(slot)
        folder = ROOT/'graph'/(arm+'-graph')
        opening(folder, 2)
        require(sum('total_s' in row for row in training.records(folder)) == START
                and not (folder/'0003.pt').exists(), 'Changed recovery cursor')
    RECOVERY.mkdir()
    for arm in 'ab':
        (RECOVERY/(arm+'.json')).write_bytes((ROOT/(arm+'.json')).read_bytes())
    training.train(RECOVERY, CONFIG)


def report():
    if RECOVERY.exists():
        from anchor_readback import report as verified
        return verified()
    plan = check()
    run, _ = training.report(ROOT, CONFIG)
    require(json.loads((ROOT/'graph/clock.json').read_bytes())['caps'] == [.27, .65], 'Changed memory split')
    for arm in 'ab':
        folder = ROOT/'graph'/(arm+'-graph')
        opening(folder, 2)
        def opts(root):
            return json.loads((root/'graph'/folder.name/'args.json').read_bytes())
        old, new = opts(controls.ROOT), opts(ROOT)
        require('anchor_credit' not in old and new == dict(old, anchor_credit=True, output=str(folder),
                                                         workload=str(ROOT/(arm+'.json'))), 'Changed matched settings')
        updates = [r for r in training.records(folder) if 'iteration' in r]
        stats = run['learners'][arm]
        spent = 0.
        for i, row in enumerate(updates):
            p = row['anchor_credit']
            require(p['coefficient'] == plan['coefficient'] and p['parent'] == plan['parents'][arm]
                    and p['seconds'] > 0 and len(bytes.fromhex(p['reference_sha256'])) == 32
                    and p['rows'] >= row['decisions'] == p['corp']['choices'] + p['runner']['choices']
                    and (row['behavior_sha256'] == row['baseline_behavior_sha256']) == (i == 0),
                    'Reference proof mismatch')
            spent += p['seconds']
            for side in ('corp', 'runner'):
                r = p[side]
                require(all(map(math.isfinite, r.values())) and 0 <= r['changed'] <= r['choices']
                        and (r['changed'] == r['kl'] == r['change2'] == 0 if i == 0
                             else min(r['changed'], r['kl'], r['change2']) > 0), 'Wrong actor credit')
        require(len(updates) == 24 and sum(r['anchor_credit']['rows'] for r in updates)
                == stats['steps']-sum(r['forced_passes'] for r in updates), 'Lost reference inputs')
        stats.update(reference_s=spent, final_cost=updates[-1]['anchor_credit'])
    return run


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    for name in ('stage', 'check', 'train', 'report', 'recover'):
        mode.add_argument('--'+name, action='store_true')
    args = parser.parse_args()
    if args.recover:
        recover()
    if args.train:
        check()
        training.train(ROOT, CONFIG)
    print(json.dumps(stage() if args.stage else check() if args.check else report(), allow_nan=False))
