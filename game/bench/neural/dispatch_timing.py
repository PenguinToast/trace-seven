"""E686–687. Read the dispatch crossover from continued_training.py output.

Run dispatch_timing.py REPORT.json on either the single-run or --compare
JSON. Use a verified report. This reads its clocks without replaying games.
"""
import argparse
import json
import math
from pathlib import Path
from statistics import mean, median


ROUNDS = 24
BLOCK = 4
GAMES = 432
CLOCKS = ('seconds', 'read_s', 'inference_s', 'sample_record_s')
SCOPE = [
    'Warm primary arenas only. Rows include forced choices and provisional play. Recovery is excluded.',
    'Dispatch means send before recording. Negative time differences and positive throughput changes favor it.',
    'Pairs match update index across opposite arms, with different policies and games. Blocks balance both arms.',
    'Read includes simulator wait, decoding and callbacks. Other includes packing, sending and process overhead.',
    'The sibling learner overlaps these clocks. Only wall measures accepted training throughput, in mixed modes.',
    'Results are descriptive. Credit forks share schedules and successive updates are dependent.',
]


def aggregate(rows):
    """Use totals before division, so small rollouts receive no extra weight."""
    n = sum(r['neural_steps'] for r in rows)
    batches = sum(r['batches'] for r in rows)
    times = {k: sum(r[k] for r in rows) for k in CLOCKS}
    times['other_s'] = times['seconds'] - sum(times[k] for k in CLOCKS[1:])
    return dict(updates=len(rows), rows=n, batches=batches, rows_per_batch=n/batches,
                seconds=times['seconds'], rows_s=n/times['seconds'],
                s_per_million_rows={k: v*1e6/n for k, v in times.items()})


def effect(stock, dispatch):
    before, after = stock['s_per_million_rows'], dispatch['s_per_million_rows']
    return dict(rows_s_pct=100*(dispatch['rows_s']/stock['rows_s']-1),
                s_per_million_rows={k: after[k]-v for k, v in before.items()})


def paired(pairs):
    """Average signed per-row differences, giving each update index equal weight."""
    clocks = [p['s_per_million_rows'] for p in pairs]
    return dict(pairs=len(pairs), faster=sum(c['seconds'] < 0 for c in clocks),
                median_s_per_million_rows=median(c['seconds'] for c in clocks),
                mean_s_per_million_rows={k: mean(c[k] for c in clocks) for k in clocks[0]})


def validate(run):
    learners = run['learners']
    if (set(learners) != {'a', 'b'} or run['games'] != 2*ROUNDS*GAMES
            or any(v['games'] != ROUNDS*GAMES for v in learners.values())
            or run['decisions'] != sum(v['decisions'] for v in learners.values())
            or not math.isfinite(run['seconds']) or run['seconds'] <= 0
            or not math.isclose(run['games_h'], 3600*run['games']/run['seconds'])
            or not math.isclose(run['decisions_s'], run['decisions']/run['seconds'])):
        raise ValueError('Incomplete session or inconsistent wall clock')
    for arm, entry in learners.items():
        if len(entry['primary']) != ROUNDS:
            raise ValueError('Incomplete crossover')
        for i, row in enumerate(entry['primary']):
            delayed = (i % BLOCK in (0, 3)) == (arm == 'a')
            if row['index'] != i or row['delayed'] is not delayed:
                raise ValueError('Expected opposite ABBA schedules')
            if (any(type(row[k]) is not int for k in ('batches', 'neural_steps'))
                    or not 0 < row['batches'] <= row['neural_steps'] <= 384*row['batches']
                    or any(not math.isfinite(row[k]) or row[k] <= 0 for k in CLOCKS)
                    or sum(row[k] for k in CLOCKS[1:]) > row['seconds']):
                raise ValueError('Invalid primary clock or row coverage')


def summarize(run):
    if set(run) == {'control', 'two_step'}:
        return {name: summarize(entry) for name, entry in run.items()}
    validate(run)
    stock, dispatch, pairs = [], [], []
    for i in range(BLOCK, ROUNDS):
        a, b = (run['learners'][k]['primary'][i] for k in 'ab')
        before, after = (b, a) if a['delayed'] else (a, b)
        stock.append(before)
        dispatch.append(after)
        pairs.append(dict(index=i, dispatch_arm='a' if a['delayed'] else 'b',
                          **effect(aggregate([before]), aggregate([after]))))
    # Balanced within each block for fixed arm differences and linear time
    # drift. Keep the descriptive, equally weighted contrast separate from
    # the throughput ratio over all observed rows.
    blocks = [dict(first=pairs[i]['index'], last=pairs[i+BLOCK-1]['index'], **paired(pairs[i:i+BLOCK]))
              for i in range(0, len(pairs), BLOCK)]
    original, changed = aggregate(stock), aggregate(dispatch)
    return dict(scope=SCOPE, excluded_per_arm=BLOCK,
                wall={k: run[k] for k in ('games', 'seconds', 'games_h', 'decisions', 'decisions_s')},
                warm=dict(stock=original, dispatch=changed, dispatch_minus_stock=effect(original, changed)),
                paired=paired(pairs), blocks=blocks, updates=pairs)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('report', type=Path)
    args = parser.parse_args()
    print(json.dumps(summarize(json.loads(args.report.read_bytes())), allow_nan=False))
