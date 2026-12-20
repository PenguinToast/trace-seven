"""Read E689 and E699 timing receipts without opening weights or replaying games.

From game/ run python -IB bench/neural/credit_lifetime.py. Times attributed to
updates are summed child seconds. On reused updates the credit residual covers
sequence turnover, trajectory deletion and reporting in native._train. There
is no individual timer for any of those operations. Count a block's eight
interior update pairs between the first and ninth saves of the second lane.
"""
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import staging_crossover as crossover
from stream_fixture import require


# Accepted ordinary.log and the two underlying timer logs in learner order.
PINS = {
    'extended-e689': (
        '5200c27218f42a4bafbda180e6df1ef9af6cc48c4da5ed1bbc317f55ac875fc4',
        'd96aa82827f0238c1bdd44e280fec6a30e889a301b81cd3ed956ca0a5ee86594',
        '18a9e5365d3ee9b570881b6fa55b85c10e43375999f84428516c893e9f243fda'),
    'after-e699': (
        '0fb031e3902071631320b7ea018f75ef70209271f69faf9710b8ae183bdd6e6b',
        'e4dc3f1b4431db7ac339a1a66094c05e4607c10321774865e7c40a113da46b86',
        'e3c669f93a5b68750763bb4f2fde9502a8ffb5292c261f06e04785a354ee36ee'),
}


def checked(path, pin):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed timing evidence '+str(path))
    return raw


def lane(log, order, *, staging):
    timers = [r for r in log if 'total_s' in r]
    audits = [r for r in log if 'audit_s' in r]
    updates = [r for r in log if 'iteration' in r]
    require(len(timers) == len(order)*crossover.BLOCK, 'Incomplete timing blocks')
    rows = []
    for i, (t, a, u) in enumerate(zip(timers, audits, updates, strict=True)):
        require(u['iteration'] == i and u['games'] == a['verified'] == 432 and u['teacher_free']
                and a['streamed'] and not a['disputed'] and len(t['epochs_s']) == 2, 'Incomplete acceptance')
        reused, requested = t['reused_credit'], order[i//crossover.BLOCK] == 'B'
        early = t['early_credit_s']
        require(reused is (not a['replayed']) and (early > 0) is reused and 0 <= early <= t['credit_s'],
                'Unexpected credit reuse')
        keys = {'stage_requested', 'early_stage_s', 'reused_stage'}
        require((keys <= t.keys() if staging else keys.isdisjoint(t))
                and t.get('stage_requested', False) is requested
                and t.get('reused_stage', False) is (requested and reused)
                and (t.get('early_stage_s', 0) > 0) is (requested and reused)
                and 0 <= t.get('early_stage_s', 0) <= t['staging_s'], 'Ineligible early staging')
        rows.append(dict(t, decisions=u['decisions'], audit_s=a['audit_s'], repairs=len(a['replayed'])))
    return rows


def summary(rows):
    reused = [r for r in rows if r['reused_credit']]
    # On a repair the difference includes a full credit pass. Never count it
    # as sequence turnover, even when it was assigned to early preparation.
    residual = [r['credit_s']-r['early_credit_s'] for r in reused]
    return dict(updates=len(rows), reused=len(reused), repairs=sum(r['repairs'] for r in rows),
                staged=sum(r.get('reused_stage', False) for r in rows),
                credit_s=sum(r['credit_s'] for r in rows), early_credit_s=sum(r['early_credit_s'] for r in rows),
                residual_s=sum(residual), mean_s=sum(residual)/len(residual) if residual else None,
                median_s=median(residual) if residual else None,
                staging_s=sum(r['staging_s'] for r in rows), audit_s=sum(r['audit_s'] for r in rows))


def release_times(timers):
    """Split E726 residuals. Repairs and the first unpack lack a comparable prior history."""
    keys = ('unpack_s', 'unpack_cpu_s', 'drop_s', 'drop_cpu_s')
    rows = []
    for i, timer in enumerate(timers):
        parts = timer['release']
        residual = timer['credit_s'] - timer['early_credit_s']
        require(set(parts) == set(keys) and all(0 <= value < float('inf') for value in parts.values())
                and parts['unpack_s'] + parts['drop_s'] <= residual + 1e-6, 'Invalid release timing')
        if i and timer['reused_credit']:
            rows.append(dict(parts, residual_s=residual))
    return dict(first=timers[0]['release'], reused=len(rows),
                **{k: sum(row[k] for row in rows) for k in (*keys, 'residual_s')})


def timed(rows, seconds):
    return dict(seconds=seconds, games_h=432*len(rows)*3600/seconds,
                decisions_s=sum(r['decisions'] for r in rows)/seconds, **summary(rows))


def report(root):
    pin, *logs = PINS[root.name]
    total = json.loads(checked(root/'ordinary.log', pin))
    graph = root/'graph'
    clock = json.loads((graph/'clock.json').read_bytes())
    staging = root.name == 'after-e699'
    order = crossover.ORDER if staging else 'A'*8
    rounds = len(order)*crossover.BLOCK
    require(clock['rounds'] == rounds and clock['starts'] == [0, 0] and total['games'] == rounds*864
            and clock.get('audit_staging') == (crossover.PROTOCOL if staging else None), 'Wrong schedule')
    if staging:
        request = json.loads(checked(root/'staging.json',
                                     'd3e0c1e2c3de056d9f31212f7158cc69ea4f15b9fb3192bdb1804846c134109b'))
        pilot = json.loads(checked(root.parent/'stage-e695'/'pilot.json',
                                   'deec93c5ba85ac37e4e2281004348f0a86d28db532d84f6e6e4899df0a632c6a'))
        require(pilot['verified'] == 432 and request['protocol'] == crossover.PROTOCOL
                and request['order'] == order and request['block'] == crossover.BLOCK, 'Changed staging controls')
    lanes = [lane([json.loads(line) for line in checked(graph/(arm+'-graph.log'), digest).splitlines()],
                  order, staging=staging) for arm, digest in zip('ab', logs, strict=True)]
    events = [r['events'] for r in total['timeline']['runs']]
    if staging:
        require(crossover.measure(events, lanes) == total['staging'], 'Changed crossover result')
    stamps = [e['clock'] for e in events[1] if e['event'] == 'saved']
    blocks, groups = [], {}
    for index, mode in enumerate(order):
        first = index*crossover.BLOCK
        stop = first+crossover.BLOCK
        rows = [r for stream in lanes for r in stream[first+1:stop]]
        seconds = stamps[stop-1]-stamps[first]
        blocks.append(dict(first_index=first+1, mode=mode, **timed(rows, seconds)))
        groups.setdefault(mode, []).extend(rows)
    return dict(games=total['games'], seconds=total['seconds'], games_h=total['games_h'], decisions_s=total['decisions_s'],
                overall=summary(lanes[0]+lanes[1]), cold=[summary(stream[:1]) for stream in lanes],
                timed={mode: timed(group, sum(b['seconds'] for b in blocks if b['mode'] == mode))
                       for mode, group in groups.items()}, blocks=blocks)


if __name__ == '__main__':
    print(json.dumps({key: report(Path('.neural')/key) for key in PINS}, allow_nan=False))
