"""Replay only the measured handoff clock from an E657 session.

From game/ run python -IB bench/neural/encoder_capacity.py E657_DIR graph
or use dense. No new games and no model updates. This is a sensitivity
calculation with constant contention, not a speed measurement.
"""
import argparse
from pathlib import Path
import json
import math
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require


def duration(rows, *, release=1., primary=1., post=1., learning=1.):
    """One collector gate, one learner gate, no stale weights in either lane."""
    free = [0., 0.]
    next_actor = next_learner = 0.
    for i, (before, tail, finish, learn) in enumerate(rows):
        start = max(free[i % 2], next_actor)
        next_actor = start + before*primary*release
        verified = start + (before+tail)*primary + finish*post
        next_learner = max(verified, next_learner) + learn*learning
        free[i % 2] = next_learner
    return next_learner


def report(measured):
    t = measured['timeline']
    windows = t['handoff']['windows']
    events = {w['index']: {} for w in windows}
    for run in t['runs']:
        for e in run['events']:
            events[e['index']][e['event']] = e['clock']
    rows = []
    for i, w in enumerate(windows):
        e = events[i]
        require(i == w['index'] and e['rollout'] == w['rollout'] and
                e['collected'] == w['release'] <= w['primary_end'] <= w['verified'] <= e['learning'],
                'Invalid primary or verification ordering')
        rows.append((w['release']-w['rollout'], w['primary_end']-w['release'],
                     w['verified']-w['primary_end'], e['saved']-e['learning']))
    outside = events[0]['rollout']-t['start'] + t['end']-events[len(rows)-1]['saved']
    target = measured['games']*3600/100000
    earliest = outside + duration(rows)
    require(len(rows)*432 == measured['games'] and 0 <= outside < earliest <= measured['seconds']+.001,
            'Missing update or impossible schedule')
    trial = {}
    for key in ('release', 'primary', 'post', 'learning'):
        def seconds(factor):
            return outside + duration(rows, **{key: factor})

        # Largest remaining fraction that would still fit the time budget.
        lo, hi = 0., 1.
        for _ in range(40):
            mid = (lo+hi)/2
            if seconds(mid) <= target:
                lo = mid
            else:
                hi = mid
        trial[key] = dict(at_90pct_s=seconds(.9), limit_s=seconds(0),
                          required_cut_pct=None if seconds(0) > target else 100*(1-lo))
    lanes = [math.fsum(sum(row) for row in rows[i::2]) for i in range(2)]
    return dict(seconds=measured['seconds'], goal_s=target, outside_s=outside,
                ideal_dispatch_s=earliest, lane_work_s=lanes,
                phase_s=dict(zip(('before_release', 'primary_tail', 'post', 'learning'),
                                 map(math.fsum, zip(*rows, strict=True)), strict=True)),
                sensitivity=trial)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('mode', choices=['dense', 'graph'])
    args = parser.parse_args()
    from encoder_stretch import check_workloads, session
    check_workloads(args.root)
    print(json.dumps(report(session(args.root, args.mode)[0]), allow_nan=False))
