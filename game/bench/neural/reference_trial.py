"""E848. Direct two-seat KL on the E769 control schedule.

From game/ run --stage once, --check for CPU preflight, --train in the
E769 GPU environment, then --report for offline verification. Keep E802
and all ordinary E769 controls intact.
"""
import argparse
from io import BytesIO
import json
import math
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as training
from dual_report import digest, require
import e769_inputs as controls
import native
from reference_kl import COEFFICIENT, PERIOD, SEATS, fingerprint
import tail_pairs as baseline


ROOT = Path('.neural/reference-e848')
RECOVERY = Path('.neural/reference-e848r')
START = 6
CAPS = [.39, .53]
HASHES = ('5611eae9433fb8309405cb82beff1042a4f5e6879248d23b8946061f4c46fb03',
          '4830266357fffa6b04aa559f086a44d94a31711237f551c87ceed03b02e0413e')
CONFIG = dict(dispatch=False, two_step=False, scatter_crossover=True, reference_kl=True)


def checkpoint(slot):
    path = ROOT/'graph'/('ab'[slot]+'-graph')/f'{START-1:04d}.pt'
    require(digest(path.read_bytes()) == HASHES[slot], 'Changed E848 restore checkpoint')
    return path


def crossover(args):
    from scatter_crossover import BLOCK, ORDER
    require(args.reference_kl and (args.resume, args.resume_sha256) in
            [(checkpoint(slot), HASHES[slot]) for slot in range(2)] and START % BLOCK == 0,
            'Unexpected E848 crossover restart')
    return dict(start=START, block=BLOCK, order=ORDER[START//BLOCK:])


def retry(folder):
    """A completed one extra audit. B only wrote its next schedule."""
    require(folder.parent == RECOVERY/'graph' and folder.name in ('a-graph', 'b-graph'), 'Unknown E848 retry')
    old = ROOT/'graph'/folder.name/f'{START:04d}.json'
    new = folder/old.name
    require(new.read_bytes() == old.read_bytes(), 'Changed interrupted schedule')
    if folder.name == 'b-graph':
        return 0
    require(old.with_suffix('.choices.json').read_bytes() == new.with_suffix('.choices.json').read_bytes(),
            'Changed accepted choices after restore')
    a, b = [json.loads(p.with_suffix('.audit.json').read_bytes()) for p in (old, new)]
    require(a['streamed'] is b['streamed'] is True and len(a['checked']) == 432
            and all(a[k] == b[k] for k in ('checked', 'replayed', 'disputed')), 'Changed interrupted audit')
    return sum(r['steps']-r['passes'] for r in a['checked'])


def opening(folder):
    require(folder.parent == ROOT/'graph' and folder.name in ('a-graph', 'b-graph'), 'Wrong E848 learner')
    training.check_prefix(folder, controls.ROOT/'graph'/folder.name, 1, identical_updates=False)


def stage():
    require(not ROOT.exists(), 'E848 directory already exists')
    raw = {arm: (controls.ROOT/(arm+'.json')).read_bytes() for arm in 'ab'}
    require({a: digest(v) for a, v in raw.items()} == controls.PINS, 'Changed E769 schedules')
    ROOT.mkdir()
    for arm, data in raw.items():
        with (ROOT/(arm+'.json')).open('xb') as f:
            f.write(data)
    return check()


def check():
    plan = training.check(ROOT, CONFIG)
    require(plan == controls.plan() and plan.rounds == 24 and PERIOD == 8 and COEFFICIENT == .03
            and digest((baseline.ROOT/'trained.json').read_bytes()) == baseline.REPORT, 'Wrong E769 control')
    for slot, arm in enumerate('ab'):
        folder = ROOT/'graph'/(arm+'-graph')
        opts = vars(native.arguments(training.command(ROOT, slot, folder, CONFIG)))
        ordinary = dict(CONFIG)
        del ordinary['reference_kl']
        old = vars(native.arguments(training.command(ROOT, slot, folder, ordinary)))
        require(opts == dict(old, reference_kl=True) and 'reference_kl' not in old
                and 'anchor_credit' not in opts and opts['epochs'] == 2 and opts['carry_adam']
                and opts['shared_encoder'] and opts['entropy'] == .003 and opts['kl_penalty'] == .2
                and opts['lr'] == 3e-6 and opts['checkpoint'] == plan.parents[arm] and opts['exe'] == plan.exe
                and opts['seed'] == plan.seeds[arm] and opts['workload'] == ROOT/(arm+'.json'),
                'Changed reference trial settings')
    return dict(seeds=plan.seeds, parents=plan.fingerprints, deals=plan.pins, coefficient=COEFFICIENT, period=PERIOD)


def verify(i, parent, update, epochs, expected, saved):
    p = update['reference_kl']
    reset = i % PERIOD == 0
    require(update['iteration'] == i and update['behavior_sha256'] == update['baseline_behavior_sha256']
            and 'anchor_credit' not in update and p['coefficient'] == COEFFICIENT and p['period'] == PERIOD
            and p['start'] == i-i % PERIOD and p['reset'] is reset and p['parent'] == parent
            and p['weights_sha256'] == expected and len(bytes.fromhex(p['reference_sha256'])) == 32
            and 0 < p['seconds'] < math.inf and p['rows'] >= update['decisions'] == sum(p[s]['choices'] for s in SEATS),
            'Changed reference, credit or choice coverage')
    for s in SEATS:
        kl = p[s]['kl']
        require(p[s]['choices'] > 0 and math.isfinite(kl) and (kl == 0 if reset else kl > 0),
                'Wrong reference on '+s)
    require(len(epochs) == 2 and all(e['steps'] == p['rows'] and e['choices'] == update['decisions']
                                    and 0 < e['reference_kl'] < math.inf for e in epochs),
            'Missing differentiable reference KL on a PPO pass')
    if (i+1) % PERIOD:
        require(saved is not None and saved['start'] == p['start'] and saved['period'] == PERIOD
                and saved['coefficient'] == COEFFICIENT and saved['sha256'] == expected
                and fingerprint(saved['weights']) == expected, 'Broken mid-block restart')
    else:
        require(saved is None, 'Stale reference on restart boundary')


def report():
    if (RECOVERY/'graph').exists():
        from reference_readback import report as combined
        return combined()
    settings = check()
    run, _ = training.report(ROOT, CONFIG)
    require(json.loads((ROOT/'graph/clock.json').read_bytes())['caps'] == [.27, .65], 'Wrong GPU split')
    for arm in 'ab':
        folder = ROOT/'graph'/(arm+'-graph')
        opening(folder)
        old = json.loads((controls.ROOT/'graph'/folder.name/'args.json').read_bytes())
        new = json.loads((folder/'args.json').read_bytes())
        require('reference_kl' not in old and new == dict(old, reference_kl=True, output=str(folder),
                                                         workload=str(ROOT/(arm+'.json'))), 'Changed E769 settings')
        log = training.records(folder)
        updates = [r for r in log if 'iteration' in r]
        passes = [r['ppo'] for r in log if 'ppo' in r]
        stats = run['learners'][arm]
        parent = settings['parents'][arm]
        source = controls.PARENTS[arm].read_bytes()
        require(len(updates) == 24 and len(passes) == 48 and digest(source) == parent, 'Missing verified rotation')
        expected = fingerprint(torch.load(BytesIO(source), map_location='cpu', weights_only=True)['model'])
        for i, row in enumerate(updates):
            raw = (folder/f'{i:04d}.pt').read_bytes()
            require(digest(raw) == stats['checkpoints'][i], 'Changed reference trial checkpoint')
            state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
            verify(i, parent, row, passes[2*i:2*i+2], expected, state['metadata']['resume']['reference_state'])
            if (i+1) % PERIOD == 0:
                expected = fingerprint(state['model'])
        stats.update(reference_s=sum(r['reference_kl']['seconds'] for r in updates),
                     reset_iterations=[r['iteration'] for r in updates if r['reference_kl']['reset']],
                     mean_reference_kl=sum(e['reference_kl']*e['choices'] for e in passes)/sum(e['choices'] for e in passes))
    return run


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    for name in ('stage', 'check', 'train', 'report', 'preflight', 'recover'):
        mode.add_argument('--'+name, action='store_true')
    args = parser.parse_args()
    if args.preflight or args.recover:
        from reference_readback import preflight
        print(json.dumps(preflight(), allow_nan=False), flush=True, file=sys.stderr)
        if args.preflight:
            raise SystemExit(0)
        training.train(RECOVERY, CONFIG)
    if args.train:
        check()
        training.train(ROOT, CONFIG)
    print(json.dumps(stage() if args.stage else check() if args.check else report(), allow_nan=False))
