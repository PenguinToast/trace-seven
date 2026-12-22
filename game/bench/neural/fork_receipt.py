"""Validate two-round evidence again on publication, restart and operator review."""
from math import isfinite
import re

from checkpoint_window import require


PIN = 'fbcbf2b40ca8ac803c33760f620476452a640477c83936fe94540d4b8c23effe'
ORDER = {'traverse-a': ('paired', 'single'), 'traverse-b': ('single', 'paired')}


# E1365 commitments. The operator also checks these against the complete
# assignment digest before sealing either worker.
INITIAL = {
    'traverse-a/lane0': (182075, 'c4ec7ea308816f31f5649fb685a874db4b5e399f26e685a6cf8c87b4ae4d15c2',
                         '934f620ea2ea96db74bf536d36a85e89aee07e2e37bc6c17098de67a5c1be6a6'),
    'traverse-a/lane1': (188778, '26a8066f0b84c206a087b3717737339653400e52d4c3cf85407bf1ee129ab9f2',
                         '9e48dc1798b240f0e5e0341f4dad38297ee24631c56e7d9ab589670aafa9423b'),
    'traverse-b/lane0': (187277, '4524646c4e6ad9b8b2f8d46950de8c411117911568a0fb84270cdf239b76cfec',
                         '7cc6adb73669ed3760be24fbd64be7fe14d0016e2b01d1fc17ea2df5319a5b89'),
    'traverse-b/lane1': (176806, '2a1bbc97e301d83c0f76b855b5258e6315ab5513f53ae8d90f6f866df9e87e03',
                         'da8ae5c73c37c26c606592b6ac45af3b81083c3876273631264f80c3cd64f874'),
}


def initial(row):
    return row['decisions'], row['rollout_sha256'], row['behavior_sha256']


def _sha(x):
    return type(x) is str and re.fullmatch('[0-9a-f]{64}', x)


def _time(x):
    return type(x) in (float, int) and isfinite(x) and x >= 0


def _ids(ids, games):
    return (type(ids) is list and all(type(i) is int and 0 <= i < games for i in ids)
            and ids == sorted(set(ids)))


def _steps(rows, games):
    require(type(rows) is dict and all(type(k) in (str, int) and str(k).isdecimal()
            and str(int(k)) == str(k) and 0 <= int(k) < games
            and type(s) is int and 0 < s <= 24000 for k, s in rows.items()), 'Invalid planning failure')
    ids = set(map(int, rows))
    require(len(ids) == len(rows), 'Duplicate planning failure')
    return ids


def check(log, job, lane, wave, *, smoke=False):
    timer, update = log[-1], log[-4]
    games = 2 if smoke else 432
    d = timer.get('planning')
    mode = ORDER[job][wave]
    require(type(d) is dict and set(d) == {
        'learner', 'mode', 'pin', 'wave', 'games', 'roots', 'rows', 'history_s', 'openings', 'targets',
        'common', 'cost', 'alternatives', 'terminals', 'cuts', 'seconds'}
        and type(d['wave']) is int and d['wave'] == wave and d['mode'] == mode and d['pin'] == PIN
        and lane in ('lane0', 'lane1') and d['learner'] == job+'/'+lane, 'Changed planning assignment')
    if not smoke and update['iteration'] == 0:
        require(initial(update) == INITIAL[d['learner']], 'Unmatched first ordinary rollout')
    roots = d['roots']
    require(all(type(d[k]) is int for k in ('games', 'roots', 'rows', 'alternatives', 'terminals'))
            and update['games'] == d['games'] == games and 0 <= roots <= games
            and (smoke or roots > 0)
            and timer['ordered_ppo']['observations'] == d['rows'] >= update['decisions'] >= roots
            and _time(d['seconds']) and _time(d['history_s'])
            and d['history_s'] <= d['seconds'] <= timer['staging_s']+1e-5
            and all(_sha(d[k]) for k in ('openings', 'targets', 'common')), 'Invalid planning coverage')
    cost = d['cost']
    if mode == 'single':
        require(cost is None and d['cuts'] is None and d['terminals'] == d['alternatives'] == 0,
                'Single control used alternative evidence')
        return
    require(d['alternatives'] == roots and 0 <= d['terminals'] <= roots and _sha(d['cuts'])
            and type(cost) is dict, 'Unverified paired supervision')
    retry, direct = cost['replayed'], cost['ordinary']
    retired, disputed = (_steps(cost[k], games) for k in ('retired', 'disputed'))
    audit, = [r for r in log if 'verified' in r]
    require(_ids(retry, games) and _ids(direct, games) and set(direct) <= set(audit['replayed'])
            and retry == sorted([*direct, *retired, *disputed]) and len(retry) <= roots
            and set(cost) == {'ordinary', 'retired', 'disputed', 'replayed', 'native'} |
            ({'reference'} if retry else set()), 'Missing or repeated auxiliary replacement')
    elapsed = d['history_s']
    count = 0
    for phase in (['native', 'reference'] if retry else ['native']):
        record = cost[phase]
        require(type(record) is dict and set(record) == {'rows', 'actor_s', 'verify_s'}
                and type(record['rows']) is int and record['rows'] >= 0
                and _time(record['actor_s']) and _time(record['verify_s']), 'Bad supplementary clock')
        elapsed += record['actor_s'] + record['verify_s']
        count += record['rows']
    require(count >= roots - d['terminals'] and elapsed <= d['seconds']+1e-5,
            'Incomplete supplementary accounting')
