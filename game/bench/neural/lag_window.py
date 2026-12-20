"""E783. Charge refresh to a two-collector, one-learner pipeline.

Use lag_window.py from game/. Fixed E726/E772 durations, fixed E782 refresh
costs. Keep verification and both PPO passes. Projections only, ignoring
contention, staging the cache and the cost of recalculating corrected credit.
"""
import json
from pathlib import Path
from hashlib import sha256
import sys
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from stream_capacity import GAMES


TRAINED = 'a763ab8403f09c330378377f659e3377f875a98fa722f1751784037f74138ae8'
COSTS = '8029b9b8b8f41f869194100805677c1f3edccd1a6abcba2261452fbfd944fef2'


def project(t, refresh):
    """None keeps synchronous learning. A numeric charge permits exactly one update of lag."""
    require(refresh is None or refresh >= 0, 'Invalid refresh cost')
    require([r['slot'] for r in t['runs']] == [0, 1], 'Expected two alternating learners')
    previous = [r['startup_s'] for r in t['runs']]
    ready = previous.copy()
    release = end = 0.
    for i, window in enumerate(t['handoff']['windows']):
        slot = i % 2
        events = t['runs'][slot]['events']
        learn, saved = events[4*(i//2)+2:4*(i//2)+4]
        require(i == window['index'] == learn['index'] == saved['index']
                and window['rollout'] < window['release'] <= window['verified'] <= learn['clock'] < saved['clock'],
                'Wrong ordering or duration')
        start = max(release, ready[slot])
        release = start + window['release'] - window['rollout']
        verified = release + window['verified'] - window['release']
        if refresh is not None:
            # A second rollout cannot reuse this collector while any recovery
            # is pending or start a second update ahead of its own learner.
            ready[slot] = max(previous[slot], verified)
        cost = refresh if refresh is not None and i >= 2 else 0.
        end = max(verified, end) + cost + saved['clock'] - learn['clock']
        previous[slot] = end
        if refresh is None:
            ready[slot] = end
    return max(r['finish_s']+clock for r,clock in zip(t['runs'], previous, strict=True))


def allowance(t, target):
    low, high = 0., 10.
    require(project(t, low) <= target < project(t, high), 'Unbracketed deadline')
    for _ in range(40):
        mid = (low+high)/2
        if project(t, mid) <= target:
            low = mid
        else:
            high = mid
    return low


def report():
    runs = Path('.neural/terminal-e772/trained.json').read_bytes()
    timings = Path('.neural/refresh-e782/gpu.jsonl').read_bytes()
    require(sha256(runs).hexdigest() == TRAINED and sha256(timings).hexdigest() == COSTS,
            'Wrong clock or warm refresh results')
    costs = [json.loads(line)['warm'] for line in timings.splitlines()]
    options = dict(sync=None, free=0., **{k: fmean(x[k] for x in costs) for k in costs[0]})
    result = {}
    for name, run in json.loads(runs).items():
        t = run['timeline']
        times = {k: project(t, v) for k, v in options.items()}
        require(run['games'] == 48*GAMES and len(t['handoff']['windows']) == 48
                and abs(times['sync']-run['seconds']) < .3, 'Failed to recover original schedule')
        target = 3600*run['games']/100_000
        budget = allowance(t, times['sync'])
        result[name] = dict(seconds=times, observed_s=run['seconds'], match_s=budget,
                            max_cost_for_100k_s=allowance(t, target),
                            spare_after_pinned_s=min(budget, allowance(t, target))-options['pinned'],
                            projected_games_h={k: 3600*run['games']/v for k, v in times.items()})
    return dict(refresh_s=options, estimates=result)


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
