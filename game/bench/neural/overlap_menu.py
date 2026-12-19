"""E349. Fixed E312 overlap in both arms, varying only E300 menu gradients."""
import argparse
import json
import math
import os
from pathlib import Path
import sys
import tempfile
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import menu_pointer as menu
import native_interleave as prior
from native_interleave import require, digest

ORDERS = {'control-first': ('control', 'menu'), 'menu-first': ('menu', 'control')}
# E347 derived both of these independent constraints before this experiment:
# historical training tensors from E288, and E310's serialized state when
# invoked with E312's in-process command. No diagnostic fallback on mismatch.
REFERENCE = dict(prior.REFERENCE, complete='3d3078ced94bcc1b3216093cc58b88dca6e7a4b58c2d9d4154e17cace4848ef1')
READS = '3dc96fa998afd86a27a5ada32e4a6a347ba7d08e7f08a5a7ef4a566199976691'


def child(folder, slot, smoke):
    import native

    kind = folder.parent.name
    require(kind in ('control', 'menu') and folder.name == 'overlap', 'Unexpected scheduling mode')
    epoch = native.epoch

    def measured(net, *a, **kw):
        with menu.menu_reads(net) as counts:
            result = epoch(net, *a, **kw)
        menu._validate(counts, result)
        print(json.dumps(dict(menu_reads=counts)), flush=True)
        return result

    with patch.object(native, 'epoch', measured if kind == 'menu' else epoch):
        prior.child(folder, slot, smoke)


def trial(root, kind, smoke):
    folder = root / kind
    folder.mkdir()
    read = prior.read

    def collect(output, slot, smoke):
        result = read(output, slot, smoke)
        rows = [json.loads(line) for line in (output/f'{slot}.log').read_bytes().splitlines()
                if line.startswith(b'{')]
        # E312 records gate events between the update and the first pass.
        # Its timeline reader checks them separately from E300's log grammar.
        metrics = [row for row in rows if 'event' not in row]
        proof = menu.evidence(metrics, 'menu' if kind == 'menu' else 'no-prefill', 2 if smoke else 4, not smoke)
        timers = [r for r in rows if 'total_s' in r]
        return dict(result, reads=proof['menu_reads'], passes=[t['epochs_s'] for t in timers],
                    staging=[t['staging_s'] for t in timers], save=[t['save_s'] for t in timers])

    # The original gate and receipt logic still owns both subprocesses.
    with patch.multiple(prior, __file__=__file__, read=collect):
        result = prior.trial(folder, 'overlap', smoke)
    return dict(result, treatment=kind)


def verify(rows, order, smoke=False):
    require([t['treatment'] for t in rows] == list(ORDERS[order]) and rows[0]['end'] <= rows[1]['start'],
            'Changed schedule or arm order')
    expected = rows[0]['runs'][0]['proof'] if smoke else REFERENCE
    if smoke:
        require(expected['historical'] == prior.SMOKE, 'Changed E312 smoke trajectory')
    n = 2 if smoke else 4
    for t in rows:
        require(t['mode'] == 'overlap', 'Expected concurrent collectors and learners')
        prior.timeline(t, smoke)
        for run in t['runs']:
            require(run['proof'] == expected, 'Changed actions, audits, PPO or complete checkpoint')
            reads = run['reads']
            if t['treatment'] == 'control':
                require(reads == [], 'Menu gradients active in control')
            else:
                require(len(reads) == 2*n and (smoke or digest(reads) == READS), 'Unexpected menu population')
            passes = run['passes']
            events = run['events']
            require(len(passes) == len(run['staging']) == len(run['save']) == n,
                    'Missing learner timings')
            for i, (pair, stage, save) in enumerate(zip(passes, run['staging'], run['save'], strict=True)):
                require(len(pair) == 2 and all(type(v) in (float, int) and math.isfinite(v) and v > 0
                                              for v in (*pair, stage, save)), 'Incomplete two-pass clock')
                # E312 waits for the previous save inside staging. Only PPO
                # and the save must fit entirely inside the learning phase.
                _, collected, learning, saved = events[4*i:4*i+4]
                require(sum(pair)+save <= saved['clock']-learning['clock']+.001
                        and stage >= learning['clock']-collected['clock']-.001, 'Impossible PPO clock')
    return digest(expected)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument('--order', choices=ORDERS)
    group.add_argument('--child', type=int, choices=(0, 1))
    parser.add_argument('--work', type=Path)
    parser.add_argument('--cpu-smoke', type=Path)
    args = parser.parse_args()
    smoke = args.cpu_smoke.resolve(strict=True) if args.cpu_smoke else None
    if smoke:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    os.environ['TRACE7_POLICY_THREADS'] = '1' if smoke else '6'
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    if args.child is not None:
        child(args.work, args.child, smoke)
        return
    rows = []
    with tempfile.TemporaryDirectory(dir=Path('.neural').resolve(), prefix='menu-overlap-') as tmp:
        for kind in ORDERS[args.order]:
            rows.append(trial(Path(tmp), kind, smoke))
            print(json.dumps(rows[-1], allow_nan=False), flush=True)
        print(json.dumps(dict(order=args.order, cpu_smoke=bool(smoke), verified=verify(rows, args.order, bool(smoke)))),
              flush=True)


if __name__ == '__main__':
    main()
