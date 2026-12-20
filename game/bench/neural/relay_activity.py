"""E898. Provisional completed-game packing crossover from published E859 markers.

Run python -IB bench/neural/relay_activity.py ATTEMPT from the operator's
game directory. No GPU, network, model loads or writes. Use relay_results.py
for the authoritative comparison between coordinator save events at closure.
"""
import argparse
import json
from math import fsum, isfinite
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
import completed_gate
import published_window
import relay_results as relay
from relay_rule import LANES, SEEDS, require


WARMUP = 16                    # iterations of each learner
BLOCK = 8                      # iterations of each learner
WIDTH = BLOCK * len(LANES)     # alternating saves per device
GAMES = 432


def commits(files, count):
    """Call after relay._review checks every marker, including packing and PPO."""
    rows = []
    for j in range(count):
        marker = json.loads(files[f'{LANES[j%2]}/{j//2:04d}.ready.json'])
        log, proof = marker['log'], marker['completed']
        segment, wall = marker['segment'], marker['wall_s']
        choices = log[-4]['decisions']
        timers = segment, wall, log[-1]['staging_s'], log[-1]['rollout_s']
        require(all(type(v) in (int, float) and isfinite(v) and v > 0 for v in timers)
                and type(choices) is int and choices > 0, 'Invalid committed marker')
        rows.append(dict(segment=segment, wall=wall, choices=choices, overlap=proof is not None,
                         ready=proof['ready'] if proof else 0, repaired=marker['stage']['fallback'],
                         staging=log[-1]['staging_s'], rollout=log[-1]['rollout_s']))
    return rows


def blocks(rows, slot, pairs):
    """The second lane's marker precedes its saved gate by a small unknown interval."""
    result = []
    for n in range(2*pairs):
        i = WARMUP + n*BLOCK
        j = 2*i
        selected = rows[j:j+WIDTH]
        enabled = completed_gate.overlap(slot, i)
        require(len(selected) == WIDTH and all(r['overlap'] is enabled for r in selected),
                'Wrong packing assignment')
        result.append(dict(
            start=i, overlap=enabled, seconds=selected[-1]['wall']-rows[j-1]['wall'],
            interior_s=selected[-3]['wall']-selected[1]['wall'],
            decisions=sum(r['choices'] for r in selected),
            interior_decisions=sum(r['choices'] for r in selected[2:-2]),
            repairs=sum(r['repaired'] for r in selected),
            ready=sum(r['ready'] for r in selected),
            staging=fsum(r['staging'] for r in selected),
            rollout=fsum(r['rollout'] for r in selected)))
    return result


def compare(groups):
    """Keep only complete adjacent AB/BA pairs at the same positions on both devices."""
    n, = {len(group) for group in groups}
    require(len(groups) in (1, 2) and n >= 2 and n % 2 == 0, 'Incomplete packing pairs')
    if len(groups) == 2:
        require(all(a['start'] == b['start'] and a['overlap'] is not b['overlap']
                    for a, b in zip(*groups, strict=True)), 'Not complementary')
    report = {}
    for mode, enabled in (('carry', False), ('overlap', True)):
        subset = [r for group in groups for r in group if r['overlap'] is enabled]
        seconds, inside = (fsum(r[k] for r in subset) for k in ('seconds', 'interior_s'))
        games, interior = (len(subset)*updates*GAMES for updates in (WIDTH, WIDTH-4))
        report[mode] = dict(
            games=games, seconds=seconds, games_h=3600*games/seconds,
            voluntary_s=sum(r['decisions'] for r in subset)/seconds,
            interior_games=interior, interior_s=inside, interior_games_h=3600*interior/inside,
            interior_voluntary_s=sum(r['interior_decisions'] for r in subset)/inside,
            repaired_updates=sum(r['repairs'] for r in subset),
            staging_s_per_update=fsum(r['staging'] for r in subset)/(WIDTH*len(subset)),
            rollout_s_per_update=fsum(r['rollout'] for r in subset)/(WIDTH*len(subset)))
        if enabled:
            report[mode]['games_ready_at_rollout_end'] = sum(r['ready'] for r in subset)
    for k in ('games_h', 'voluntary_s', 'interior_games_h', 'interior_voluntary_s'):
        report[k+'_ratio'] = report['overlap'][k]/report['carry'][k]
    adjacent = []
    for k in range(0, n, 2):
        pairs = [group[k:k+2] for group in groups]
        require(all(a['overlap'] is not b['overlap'] for a, b in pairs), 'Not adjacent treatments')
        seconds = [fsum(r['seconds'] for pair in pairs for r in pair if r['overlap'] is enabled)
                   for enabled in (False, True)]
        adjacent.append(dict(start=pairs[0][0]['start'], games_h_ratio=seconds[0]/seconds[1]))
    return dict(report, adjacent_pairs=adjacent,
                overlap_faster_pairs=sum(p['games_h_ratio'] > 1 for p in adjacent))


def packing(devices):
    if set(devices) != SEEDS.keys():
        return dict(contrast=None, reason='Waiting for both published devices')
    for rows in devices.values():
        if len({row['segment'] for row in rows}) != 1:
            return dict(contrast=None, reason='Interrupted learner clock')
        require(all(a['wall'] < b['wall'] for a, b in zip(rows, rows[1:])), 'Unordered alternating markers')
    pairs = (min(map(len, devices.values())) - 2*WARMUP) // (2*WIDTH)
    if pairs < 1:
        return dict(contrast=None, reason='Waiting for a complete post-warmup pair')
    groups = {name: blocks(devices[name], slot, pairs) for slot, name in enumerate(SEEDS)}
    return dict(pairs=pairs, through=WARMUP+2*BLOCK*pairs, contrast=compare(list(groups.values())),
                per_device={name: compare([group]) for name, group in groups.items()})


def published(attempt):
    attempt = attempt.absolute()
    require(attempt.resolve(strict=True) == attempt and attempt.parent == relay.plan.TARGET.absolute()
            and re.fullmatch('attempt-[0-9a-f]{32}', attempt.name), 'Unexpected relay attempt')
    deployment = json.loads(regular(attempt/'deployed.json').read_bytes())
    require(deployment['attempt'] == attempt.name and deployment['key'] == relay.protocol().launch
            and len(deployment['devices']) == len(set(deployment['devices'])) == 2, 'Wrong deployment')
    jobs, course, scripts = relay._inputs(attempt)
    sources, devices = {}, {}
    for job in jobs:
        name = job['name']
        if not (attempt/(name+'.tar.gz')).is_file():
            continue
        files, window, sha = published_window.read(attempt, job)
        summary = relay._review(files, window, job, course, scripts)
        devices[name] = commits(files, window['count'])
        sources[name] = dict(archive=sha, terminal=window['terminal'], updates=window['count'],
                             games=summary['games'], pace=summary['pace'])
        del files
    return dict(sources=sources, **packing(devices),
                note='Provisional ratios divide overlap by carry. Matched adjacent eight-iteration blocks '
                     'after 16 warmup iterations per learner. Trim one iteration pair per edge for interior. '
                     'Marker wall times precede gate release. Learner phase timers include concurrent work. '
                     'Terminal gate clocks and the full tape audit remain authoritative.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(published(parser.parse_args().attempt), allow_nan=False))
