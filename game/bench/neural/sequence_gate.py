"""E1276. Validate the order labels and the two E859 passes, also during recovery.

Shared by the operator and the sealed learner. Keep this module independent
of the launcher, Torch, and the label builder.
"""
from math import isclose, isfinite
import re

from sequence_registration import ROUNDS, SEEDS, SMOKE, WORKLOADS


def require(ok, message):
    if not ok:
        raise ValueError(message)


def _digest(value):
    return type(value) is str and re.fullmatch('[0-9a-f]{64}', value)


def _counts(row, keys):
    return type(row) is dict and row.keys() == keys and all(type(v) is int and v >= 0 for v in row.values())


def _coverage(labels, update, rows, cpu):
    games, lessons = (2, 0) if cpu else (432, 2)
    require(type(labels) is dict and labels.keys() == {
                'games', 'lessons', 'rows', 'stats', 'menus_sha256', 'corp', 'runner'}
            and labels['games'] == update['games'] == games and labels['lessons'] == lessons
            and labels['rows'] == rows and _digest(labels['menus_sha256'])
            and all(type(labels[k]) is int for k in ('games', 'lessons', 'rows'))
            and all(_counts(labels[s], {'voluntary', 'eligible'}) for s in ('corp', 'runner'))
            and labels['corp']['eligible'] == 0, 'Wrong order coverage')
    runner = labels['runner']
    voluntary = labels['corp']['voluntary'] + runner['voluntary']
    require(voluntary <= update['decisions'] and (lessons or voluntary == update['decisions']),
            'Unexpected ordinary decisions')
    stats = labels['stats']
    require(type(stats) is dict and _digest(stats.get('sha256'))
            and _counts({k: v for k, v in stats.items() if k != 'sha256'},
                        {'events', 'roots', 'multiple', 'matched', 'classes', 'varying', 'nonzero'}),
            'Missing order commitments')
    roots, events = stats['roots'], stats['events']
    varying, nonzero = stats['varying'], stats['nonzero']
    require(roots == runner['eligible'] and bool(roots) == bool(events) == bool(stats['classes'])
            and roots + 2*stats['multiple'] <= events <= runner['voluntary']
            and 2*varying <= nonzero <= stats['matched'] <= stats['multiple'] <= roots
            and stats['matched'] != 1 and bool(nonzero) == bool(varying)
            and varying <= stats['classes'] <= roots - (stats['matched']+1)//2,
            'Inconsistent first-menu or order class counts')
    return roots, nonzero


def verify(log):
    """Validate a single update. The queue checks exact slot and cumulative head age."""
    from stream_epoch import verify as verified_passes

    report = verified_passes(log)
    update, timer = log[-4], log[-1]
    warm = timer['warm_rate']
    cpu = timer['shared']['device'] == 'cpu'
    jobs = [name for name, pair in SEEDS.items() if pair == (warm['seed'], warm['seed'])]
    i = update['iteration']
    require(len(jobs) == 1 and type(warm['seed']) is int and warm['shared'] is True
            and warm['forecast'] in ('probe', 'shared') and warm['parent']['rate'] == warm['rate'] == 3e-6
            and warm['workload'] == (SMOKE if cpu else WORKLOADS)[jobs[0]+'-0']
            and type(i) is int and 0 <= i < (4 if cpu else ROUNDS) and update['teacher_free'] is True
            and _digest(update['rollout_sha256']) and _digest(update['behavior_sha256']),
            'Wrong order learner or update')
    roots, nonzero = _coverage(timer.get('future_labels'), update, report['observations'], cpu)
    previous = baseline = None
    for epoch, counts in zip(log[-3:-1], report['passes'], strict=True):
        stats = epoch['ppo'].get('forecast')
        require(type(stats) is dict and stats.keys() == {'mode', 'eligible', 'squared_error', 'zero_error', 'steps'}
                and stats['mode'] == warm['forecast'] and type(stats['eligible']) is int and stats['eligible'] == roots
                and all(type(stats[k]) is float and isfinite(stats[k]) and stats[k] >= 0
                        for k in ('squared_error', 'zero_error'))
                and (roots or stats['squared_error'] == 0) and bool(stats['zero_error']) == bool(nonzero)
                and type(stats['steps']) is int, 'Wrong order head or first-menu count')
        if previous is None:
            previous = stats['steps'] - counts['backward']
            baseline = stats['zero_error']
            require(previous >= 2*i and (previous == 0) == (i == 0), 'Wrong initial order optimizer age')
        require(stats['steps'] == previous + counts['backward']
                and isclose(stats['zero_error'], baseline, rel_tol=1e-5),
                'Changed order targets or optimizer age between passes')
        previous = stats['steps']
    return report
