"""E898/E934. Compare packing or independent verification on published prefixes.

Run python -IB bench/neural/relay_activity.py ATTEMPT from the operator's
game directory. Add --stride for E900. No GPU, network, model loads or
writes. Use relay_results.py or stride_results.py for terminal gate clocks.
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


def commits(files, count, *, stride=False):
    """Call after the course reader checks every marker, including both PPO passes."""
    rows = []
    for j in range(count):
        marker = json.loads(files[f'{LANES[j%2]}/{j//2:04d}.ready.json'])
        log, proof = marker['log'], marker['completed']
        segment, wall = marker['segment'], marker['wall_s']
        choices = log[-4]['decisions']
        timers = segment, wall, log[-1]['staging_s'], log[-1]['rollout_s']
        require(all(type(v) in (int, float) and isfinite(v) and v > 0 for v in timers)
                and type(choices) is int and choices > 0, 'Invalid committed marker')
        row = dict(segment=segment, wall=wall, choices=choices, repaired=marker['stage']['fallback'],
                   staging=log[-1]['staging_s'], rollout=log[-1]['rollout_s'])
        if stride:
            audit, = (r for r in log if 'verified' in r)
            require(proof is None and type(marker['referee']['direct']) is bool
                    and audit['verified'] == GAMES and audit['streamed'] is True
                    and all(type(audit[k]) in (int, float) and isfinite(audit[k]) and audit[k] >= 0
                            for k in ('audit_s', 'native_s', 'recovery_s')), 'Invalid verifier receipt')
            row.update(direct=marker['referee']['direct'], native=audit['native_s'],
                       audit=audit['audit_s'], recovery=audit['recovery_s'])
        else:
            row.update(overlap=proof is not None, ready=proof['ready'] if proof else 0)
        rows.append(row)
    return rows


def blocks(rows, slot, pairs, treatment):
    """The second lane's marker precedes its saved gate by a small unknown interval."""
    result = []
    for n in range(2*pairs):
        i = WARMUP + n*BLOCK
        j = 2*i
        selected = rows[j:j+WIDTH]
        # E901 reuses E859's assignment after the common warmup.
        enabled = completed_gate.overlap(slot, i)
        require(len(selected) == WIDTH and all(r[treatment] is enabled for r in selected),
                'Wrong crossover assignment')
        result.append(dict(
            start=i, enabled=enabled, seconds=selected[-1]['wall']-rows[j-1]['wall'],
            interior_s=selected[-3]['wall']-selected[1]['wall'],
            decisions=sum(r['choices'] for r in selected),
            interior_decisions=sum(r['choices'] for r in selected[2:-2]),
            repairs=sum(r['repaired'] for r in selected),
            staging=fsum(r['staging'] for r in selected),
            rollout=fsum(r['rollout'] for r in selected)))
        if treatment == 'direct':
            for phase in ('native', 'audit', 'recovery'):
                result[-1][phase] = fsum(r[phase] for r in selected)
        else:
            result[-1]['ready'] = sum(r['ready'] for r in selected)
    return result


def compare(groups, control, treatment):
    """Keep only complete adjacent AB/BA pairs at the same positions on both devices."""
    n, = {len(group) for group in groups}
    require(len(groups) in (1, 2) and n >= 2 and n % 2 == 0, 'Incomplete crossover pairs')
    if len(groups) == 2:
        require(all(a['start'] == b['start'] and a['enabled'] is not b['enabled']
                    for a, b in zip(*groups, strict=True)), 'Not complementary')
    report = {}
    for mode, enabled in ((control, False), (treatment, True)):
        subset = [r for group in groups for r in group if r['enabled'] is enabled]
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
        if treatment == 'direct':
            for phase in ('native', 'audit', 'recovery'):
                report[mode][phase+'_s_per_update'] = fsum(r[phase] for r in subset)/(WIDTH*len(subset))
        elif enabled:
            report[mode]['games_ready_at_rollout_end'] = sum(r['ready'] for r in subset)
    for k in ('games_h', 'voluntary_s', 'interior_games_h', 'interior_voluntary_s'):
        report[k+'_ratio'] = report[treatment][k]/report[control][k]
    adjacent = []
    for k in range(0, n, 2):
        pairs = [group[k:k+2] for group in groups]
        require(all(a['enabled'] is not b['enabled'] for a, b in pairs), 'Not adjacent treatments')
        seconds = [fsum(r['seconds'] for pair in pairs for r in pair if r['enabled'] is enabled)
                   for enabled in (False, True)]
        adjacent.append(dict(start=pairs[0][0]['start'], games_h_ratio=seconds[0]/seconds[1]))
    report[treatment+'_faster_pairs'] = sum(p['games_h_ratio'] > 1 for p in adjacent)
    return dict(report, adjacent_pairs=adjacent)


def packing(devices, *, stride=False):
    if stride:
        from stride_rule import SEEDS as seeds
        control, treatment = 'ordinary', 'direct'
    else:
        seeds, control, treatment = SEEDS, 'carry', 'overlap'
    if set(devices) != seeds.keys():
        return dict(contrast=None, reason='Waiting for both published devices')
    for rows in devices.values():
        if len({row['segment'] for row in rows}) != 1:
            return dict(contrast=None, reason='Interrupted learner clock')
        require(all(a['wall'] < b['wall'] for a, b in zip(rows, rows[1:])), 'Unordered alternating markers')
    pairs = (min(map(len, devices.values())) - 2*WARMUP) // (2*WIDTH)
    if pairs < 1:
        return dict(contrast=None, reason='Waiting for a complete post-warmup pair')
    groups = {name: blocks(devices[name], slot, pairs, treatment) for slot, name in enumerate(seeds)}
    return dict(pairs=pairs, through=WARMUP+2*BLOCK*pairs,
                contrast=compare(list(groups.values()), control, treatment),
                per_device={name: compare([group], control, treatment) for name, group in groups.items()})


def published(attempt, *, stride=False):
    if stride:
        import stride_results as reader
        ratio = 'direct by ordinary'
    else:
        reader, ratio = relay, 'overlap by carry'
    attempt = attempt.absolute()
    require(attempt.resolve(strict=True) == attempt and attempt.parent == reader.plan.TARGET.absolute()
            and re.fullmatch('attempt-[0-9a-f]{32}', attempt.name), 'Unexpected course attempt')
    deployment = json.loads(regular(attempt/'deployed.json').read_bytes())
    require(deployment['attempt'] == attempt.name and deployment['key'] == reader.protocol().launch
            and len(deployment['devices']) == len(set(deployment['devices'])) == 2, 'Wrong deployment')
    jobs, course, scripts = reader._inputs(attempt)
    sources, devices = {}, {}
    for job in jobs:
        name = job['name']
        if not (attempt/(name+'.tar.gz')).is_file():
            continue
        files, window, sha = published_window.read(attempt, job)
        summary = reader._review(files, window, job, course, scripts)
        devices[name] = commits(files, window['count'], stride=stride)
        sources[name] = dict(archive=sha, terminal=window['terminal'], updates=window['count'],
                             **{k: summary[k] for k in ('games', 'pace', 'decisions', 'disputes', 'replays')})
        del files
    return dict(sources=sources, **packing(devices, stride=stride),
                note=f'Provisional ratios divide {ratio}. Matched adjacent eight-iteration blocks '
                     'after 16 warmup iterations per learner. Trim one iteration pair per edge for interior. '
                     'Marker wall times precede gate release. Learner phase timers include concurrent work. '
                     'Terminal gate clocks and the full tape audit remain authoritative.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--stride', action='store_true')
    print(json.dumps(published(**vars(parser.parse_args())), allow_nan=False))
