"""Measure E695 during E699's new games. No replay or extra optimizer steps.

Use staging_crossover.py ROOT --request after staging the E699 schedules,
before launching continued_training.py ROOT --after --run. If the E695
pilot is absent, use ordinary scheduling. Omit --request for readback.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from stream_fixture import require

PILOT = Path('.neural/stage-e695')
PROTOCOL = 'stage-e705'
ORDER = 'ABBA' 'BAAB' 'ABBA' 'BAAB'
BLOCK = 9
ROUNDS = len(ORDER)*BLOCK


def enabled(index):
    require(type(index) is int and 0 <= index < ROUNDS, 'Unexpected staging round')
    return ORDER[index//BLOCK] == 'B'


def request(root):
    from after_training import PINS, ROUNDS as planned
    require(not (root/'graph').exists() and planned == ROUNDS
            and all(sha256((root/(arm+'.json')).read_bytes()).hexdigest() == PINS[arm] for arm in 'ab'),
            'Request before launch on both fresh schedules')
    with (root/'staging.json').open('x') as file:
        json.dump(dict(protocol=PROTOCOL, order=ORDER, block=BLOCK, pins=PINS), file)


def activate(root):
    from after_training import PINS
    plan = root/'staging.json'
    if not plan.exists():
        return False
    require(json.loads(plan.read_bytes()) == dict(protocol=PROTOCOL, order=ORDER, block=BLOCK, pins=PINS),
            'Changed staging request')
    receipt = PILOT/'pilot.json'
    if not receipt.is_file():
        print('No E695 sign-off. Keeping ordinary scheduling.', file=sys.stderr)
        return False
    from dispatch_trial import report
    result = report(PILOT, prepare=True)
    require(result['verified'] == 432 and json.loads(receipt.read_bytes()) == result,
            'Unverified staging pilot')
    return PROTOCOL


def measure(events, timings):
    """Time complete update pairs between the same save edges on the second lane."""
    require(len(events) == len(timings) == 2, 'Expected both learners')
    for slot, (trace, rows) in enumerate(zip(events, timings)):
        saves = [e for e in trace if e['event'] == 'saved']
        require(len(rows) == ROUNDS and [e['index'] for e in saves] == [2*i+slot for i in range(ROUNDS)],
                'Missing update or save')
        for i, r in enumerate(rows):
            early, reused = r['early_stage_s'], r['reused_stage']
            require(r['stage_requested'] is enabled(i) and 0 <= early <= r['staging_s']
                    and (enabled(i) or early == 0) and (not reused or r['reused_credit'] and early > 0),
                    'Changed preparation schedule')
    stamps = [e['clock'] for e in events[1] if e['event'] == 'saved']
    require(all(a < b for a,b in zip(stamps, stamps[1:])), 'Invalid pair times')
    blocks = []
    for j, mode in enumerate(ORDER):
        start = j*BLOCK
        stop = start+BLOCK
        rows = [r for lane in timings for r in lane[start+1:stop]]
        elapsed = stamps[stop-1]-stamps[start]
        blocks.append(dict(mode=mode, seconds=elapsed, games=432*len(rows),
                           interior_s=stamps[stop-2]-stamps[start],
                           voluntary=sum(r['decisions'] for r in rows), reused=sum(r['reused_stage'] for r in rows),
                           prepared=sum(r['early_stage_s'] > 0 for r in rows),
                           repairs=sum(r['repairs'] for r in rows), audit_s=sum(r['audit_s'] for r in rows),
                           early_s=sum(r['early_stage_s'] for r in rows)))
    result = dict(blocks=blocks)
    for mode in 'AB':
        group = [b for b in blocks if b['mode'] == mode]
        values = {k: sum(b[k] for b in group) for k in ('games', 'voluntary', 'seconds', 'reused', 'prepared', 'early_s', 'repairs', 'audit_s')}
        result[mode] = dict(values, games_h=values['games']*3600/values['seconds'],
                            decisions_s=values['voluntary']/values['seconds'])
    def ratios(key):
        values = []
        for index in range(0, len(blocks), 4):
            group = blocks[index:index+4]
            a, b = (sum(r[key] for r in group if r['mode'] == mode) for mode in 'AB')
            values.append(a/b)
        return values
    result['quartet_ratios'] = ratios('seconds')
    result['omit_last_ratios'] = ratios('interior_s')
    return result


def readback(root, total):
    from native_trial import records
    graph = root/'graph'
    require(json.loads((graph/'clock.json').read_bytes()).get('audit_staging') == PROTOCOL
            and activate(root) == PROTOCOL and total['games'] == ROUNDS*864, 'No complete timing study')
    timings = []
    for arm in 'ab':
        log = records(graph/(arm+'-graph'))
        timers = [r for r in log if 'total_s' in r]
        iterations = [r for r in log if 'iteration' in r]
        audits = [r for r in log if 'audit_s' in r]
        timings.append([dict(t, decisions=i['decisions'], audit_s=a['audit_s'], repairs=len(a['replayed']))
                        for t, i, a in zip(timers, iterations, audits, strict=True)])
    return measure([r['events'] for r in total['timeline']['runs']], timings)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('--request', action='store_true')
    args = parser.parse_args()
    if args.request:
        request(args.root)
    else:
        import after_training, continued_training
        overall, _ = continued_training.report(args.root, after_training.CONFIG)
        require('staging' in overall, 'No timing experiment in this run')
        print(json.dumps(overall['staging'], allow_nan=False))
