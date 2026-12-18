"""Read frozen Scratch access-link panels. Run from game/ with no training runtime.

A score is emitted only for a complete requested design. --partial is for
progress, with timing from closed opponent logs and no interim contrasts.
"""
import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path, PureWindowsPath
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import difference
from scorecard import FINAL, SIDES, TRANSFER, Z, load, paired, read_rows


# Trusted local transfers of long-f Scratch 245760, independently compared on
# CPU (all 104 state entries, dtype, step, config, catalog, schema except profile
# and teacher-free parent). Pin the serialized bytes. No checkpoint deserialization.
ARCHIVES = {
    'full': '783c9547ac8eafcfa077464874a8cbbf86975a57f4d29304b3f552dabb74de29',
    'v6': '88dd233c6815652cbc9cb3147b35eb10bc351a7f3e339a0ad122cb76248807a1',
    'v6-pass': 'd90a08e5e83e6bed477dfcefff8c5c0a1b1cd41c7a2137c6f2fdd8acaf733248',
    'v8': '9f5b6cbca8a9293e1f7d9c8170605566c08b2d26823e279ecbd0b49ea5632ad7',
    'v8-pass': '7923737afbec6f1f00cc4b145baa962642cc7599fe5c573d777f4a6a69b77767',
    'past': 'b66f8e37fdc3f5cd710507e12fb667bee58db807ad03c72b1f7d3cf00ff96816',
}
PROFILES = {'full': None, 'v6-pass': 'manual-compact-6-pass', 'v8-pass': 'manual-compact-8-pass'}
PAIRS = [['v6-pass', 'full'], ['v8-pass', 'v6-pass'], ['v8-pass', 'full']]
SOURCE = Path('.neural/long-f/scratch-245760.pt')
PAST = Path('.neural/long-d/imitation-049152.pt')


def verify_archive(path, arm):
    with path.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    if digest != ARCHIVES[arm]:
        raise ValueError(f'Unexpected frozen checkpoint for {arm}')


def local(path):
    return Path(PureWindowsPath(path).as_posix()).resolve()


def plan_check(panel, args, checkpoint, cache, arm, profile):
    plan = json.loads((panel / 'plan.json').read_bytes())
    common = list(plan['common'])
    for flag, expected in [('--checkpoint', checkpoint), ('--control-cache', cache)]:
        if common.count(flag) != 1 or local(common[common.index(flag)+1]) != expected.resolve():
            raise ValueError(f'Wrong {arm} {flag}')
        index = common.index(flag)
        del common[index:index+2]
    expected = ['--pool', 'dev', '--games', str(args['games']), '--deals', args['deals'],
                '--workers', str(args['workers']), '--parallel', str(args['parallel']),
                '--baseline', 'hard', '--runtime', args['runtime'], '--groups', '1',
                '--temperature', '0.6', '--max-steps', '6000', '--sample', '--manual',
                '--binary', '--profile', '--headless', '--deterministic']
    if profile:
        expected.append('--compact')
    if (plan['opponents'] != list(FINAL) or plan['checkpoint'] != ARCHIVES[arm]
            or plan['past'] != ARCHIVES['past'] or common != expected
            or plan.get('profiles') != ({'net': profile} if profile else None)):
        raise ValueError(f'Unexpected {arm} panel plan')


def timing(log, rows, opponent, bypass):
    # A cache miss times controls first. The last arena is the isolated live
    # group on both hits and misses. Past is also neural and always full-v2.
    arenas = [r['arena'] for r in log if 'arena' in r]
    summary, = (r for r in log if 'control_cache_hits' in r)
    live = [r['outcome'] for r in rows if 'net' in (r['corp'], r['runner'])]
    controls = len(rows) - len(live)
    hits = summary['control_cache_hits']
    if (hits not in (0, controls) or len(arenas) != (1 if hits else 2)
            or summary['control_reference'] != rows[0]['control_reference']
            or summary['control_games'] != controls or summary['challenger_games'] != len(live)):
        raise ValueError(f'Wrong control group in {opponent} log')
    arena = arenas[-1]
    # compare() excludes stalls in its own paired statistics. Check its raw
    # counts, then score all deals (including any capped nonwins) below.
    for seat in SIDES:
        summary, = (r for r in log if r.get('side') == seat)
        outcomes = [r['outcome'] for r in rows if r[seat] == 'net']
        stalls = sum('winner' not in g for g in outcomes)
        finishes = Counter(g['reason'] for g in outcomes if g.get('winner') == seat)
        if (summary['opponent'] != opponent or summary['pairs'] != len(outcomes) - stalls
                or summary['neural_stalls'] != stalls or summary['excluded'] != stalls
                or summary['wins'] != sum(finishes.values()) or summary['finishes'] != finishes):
            raise ValueError(f'Changed {opponent}/{seat} outcomes')
    choices, seconds, steps = arena['neural_steps'], arena['seconds'], arena['steps']
    if (arena['games'] != len(live) or steps != sum(r['steps'] for r in live)
            or not math.isfinite(seconds) or seconds <= 0 or type(choices) is not int
            or not 0 < choices <= steps or (opponent == 'past' and not bypass and choices != steps)):
        raise ValueError(f'Unmatched candidate timing in {opponent} log')
    return dict(games=len(live), rule_steps=steps, seconds=seconds, cache_hits=hits,
                games_per_s=len(live) / seconds,
                candidate_rows_per_s=None if opponent == 'past' else choices / seconds,
                neural_rows=choices, candidate_rows=None if opponent == 'past' else choices,
                omitted_continues=(steps - choices if opponent == 'past' else None) if bypass else 0,
                **{k: arena[k] for k in ('read_s', 'pack_s', 'inference_s', 'sample_record_s')})


def rates(parts):
    games = sum(p['games'] for p in parts)
    seconds = sum(p['seconds'] for p in parts)
    scripted = [p for p in parts if p['candidate_rows'] is not None]
    rows = sum(p['candidate_rows'] for p in scripted)
    wall = sum(p['seconds'] for p in scripted)
    return dict(games=games, seconds=seconds, games_per_s=games / seconds,
                scripted_games=sum(p['games'] for p in scripted), scripted_seconds=wall,
                scripted_candidate_rows=rows, scripted_candidate_rows_per_s=rows / wall if wall else None)


def timing_delta(before, after):
    fields = ('seconds', 'games_per_s', 'scripted_candidate_rows', 'scripted_candidate_rows_per_s')
    delta = {k: after['total'][k] - before['total'][k] for k in fields}
    delta['past_omitted_continues'] = (after['by_opponent']['past']['omitted_continues']
                                       - before['by_opponent']['past']['omitted_continues'])
    return delta


def compare(old, new):
    for seat in SIDES:
        for rival in (*TRANSFER, 'transfer', 'hard'):
            group = TRANSFER if rival == 'transfer' else (rival,)
            a, b = [paired(ds, seat, group) for ds in (old, new)]
            yield dict(seat=seat, opponent=rival, deals=a['deals'], games=a['games'],
                       family_pairs=a['family_pairs'], before=a['wins'], after=b['wins'],
                       before_rate=a['rate'], after_rate=b['rate'], control_wins=a['hard_wins'],
                       **difference(new, old, seat, group))


def interaction(panels):
    """Effect of processing every prompt with access links minus that effect without links."""
    # report() checks matching openings first. Keep all four outcomes and all
    # rivals on the same opening together before estimating sampling error.
    counts = Counter(d.families for d in panels['v6'])
    weights = [1 / (len(counts) * counts[d.families]) for d in panels['v6']]
    n = len(weights)
    for seat in SIDES:
        for rival, group in [('transfer', TRANSFER), ('hard', ('hard',))]:
            keys = [('net', o) if seat == 'corp' else (o, 'net') for o in group]

            def all_minus_bypass(arm):
                return [sum((a.winners[k] == seat) - (b.winners[k] == seat) for k in keys) / len(keys)
                        for a, b in zip(panels[arm], panels[arm + '-pass'], strict=True)]

            def mean(values):
                return math.fsum(w * v for w, v in zip(weights, values, strict=True))

            v6, v8 = all_minus_bypass('v6'), all_minus_bypass('v8')
            changes = [b - a for a, b in zip(v6, v8, strict=True)]
            delta = mean(changes)
            interval = None
            if n > 1 and min(changes) != max(changes):
                # Same deal-clustered estimate as scorecard.paired, with a
                # difference of two effects ranging from -2 to 2.
                variance = n / (n - 1) * math.fsum((w * (x - delta))**2 for w, x in zip(weights, changes))
                half = Z * math.sqrt(variance)
                interval = [max(-2., delta - half), min(2., delta + half)]
            yield dict(seat=seat, opponent=rival, deals=n, games_per_arm=n * len(keys),
                       family_pairs=len(counts), v6_all_minus_bypass=mean(v6), v8_all_minus_bypass=mean(v8),
                       delta=delta, paired95=interval)


def read_arm(folder, cache, args, arm, profile, partial):
    panel = folder / ('scratch-' + arm)
    if partial and not (panel / 'plan.json').is_file():
        return {}, [], {}
    checkpoint = panel.with_suffix('.pt') if profile else SOURCE
    plan_check(panel, args, checkpoint, cache, arm, profile)
    verify_archive(checkpoint, arm)
    groups, times = {}, {}
    for opponent in FINAL:
        path = panel / (opponent + '.jsonl')
        log = panel / (opponent + '.log')
        # The results file can appear while the writer still holds the log.
        if not path.is_file() or not log.is_file() or not log.stat().st_size:
            if partial:
                continue
            raise ValueError(f'Incomplete {arm}/{opponent}')
        logs = list(read_rows([log]))
        if 'seconds' not in logs[-1]:
            if partial:
                continue
            raise ValueError(f'Incomplete {arm}/{opponent} log')
        rows = list(read_rows([path]))
        if not rows:
            raise ValueError(f'Empty {arm}/{opponent} result')
        for i, row in enumerate(rows):
            result = row['outcome']
            if (result['i'] != i or opponent not in (row['corp'], row['runner'])
                    or type(result['steps']) is not int or not 0 < result['steps'] <= 6000
                    or ('winner' in result and not result.get('reason'))
                    or row.get('past') != (ARCHIVES['past'] if opponent == 'past' else None)):
                raise ValueError(f'Unexpected game for {arm}/{opponent} at row {i}')
        times[opponent] = timing(logs, rows, opponent, arm.endswith('-pass'))
        groups[opponent] = rows
    if not groups:
        return {}, [], {}
    data = [row for rows in groups.values() for row in rows]
    settings, deals, rivals = load(data, 0, args['games'], False)
    expected = dict(pool='dev', deals=args['deals'], seed=17, manual=True, version=2, search=0,
                    routes=False, selective=False, runtime=args['runtime'], groups=1, sample=True,
                    workers=args['workers'], parallel=args['parallel'], max_steps=6000, temperature=.6,
                    binary=True, headless=True, deterministic=True, split_controls=True,
                    checkpoint=ARCHIVES[arm], refinement=None, profiles={'net': profile} if profile else None)
    if (set(rivals) != set(times) or any(settings.get(k) != v for k, v in expected.items())
            or not all(settings['controls'].values()) or settings.get('run_audit')):
        raise ValueError(f'Unexpected {arm} development settings')
    for rival, subset in groups.items():
        key = subset[0]['control_key']
        frozen = json.loads((cache / 'dev' / (key + '.json')).read_bytes())
        if (frozen['checksum'] != settings['controls'][rival] or frozen['controls'] != [
                r['outcome'] for r in subset if 'net' not in (r['corp'], r['runner'])]):
            raise ValueError(f'Changed {rival} control cache')
    return settings, deals, times


def report(root, extra=None, partial=False, *, access_continue_arm=None):
    if access_continue_arm and not extra:
        raise ValueError('--access-continue-arm requires --continue-arm')
    plan = json.loads((root / 'experiment.json').read_bytes())
    args = plan['arguments']
    cache = root / 'controls'
    if (plan['arms'] != PROFILES or plan['pairs'] != PAIRS or args.get('access_links') is not True
            or local(args['directory']) != root.resolve() or local(args['scratch']) != SOURCE.resolve()
            or local(args['past']) != PAST.resolve() or args['games'] <= 0
            or plan['frozen'] != dict(scratch=ARCHIVES['full'], past=ARCHIVES['past'])):
        raise ValueError('Unexpected access trial plan')
    verify_archive(PAST, 'past')
    arms, pairs = PROFILES.copy(), PAIRS.copy()
    extensions = {'v6': extra, 'v8': access_continue_arm}
    for arm, folder in extensions.items():
        if not folder:
            continue
        extension = json.loads((folder / 'experiment.json').read_bytes())
        if (extension['source'] != plan or local(extension['cache']) != cache.resolve()
                or extension['arm'] != arm or extension['expected'] != PROFILES[arm + '-pass'].removesuffix('-pass')):
            raise ValueError('Unmatched Continue experiment')
        arms[arm] = extension['expected']
        pairs.extend([[arm, 'full'], [arm + '-pass', arm]])
    if access_continue_arm:
        pairs.append(['v8', 'v6'])
    panels, progress, common, controls = {}, {}, {}, {}
    for arm, profile in arms.items():
        settings, deals, times = read_arm(extensions.get(arm, root), cache, args, arm, profile, partial)
        progress[arm] = dict(missing=[o for o in FINAL if o not in times], by_opponent=times)
        if not times:
            continue
        lineup = [(d.labels, d.identities, d.lists) for d in deals]
        for k, value in [('reference', settings['reference']), ('lineup', lineup)]:
            if common.setdefault(k, value) != value:
                raise ValueError(f'Changed {k} for {arm}')
        for rival, checksum in settings['controls'].items():
            if controls.setdefault(rival, checksum) != checksum:
                raise ValueError(f'Changed {rival} controls for {arm}')
        progress[arm]['caps'] = [dict(index=i, corp=c, runner=r, turns=n) for i, d in enumerate(deals)
                                 for (c, r), n in d.capped.items()]
        if not progress[arm]['missing']:
            panels[arm] = deals
            progress[arm]['total'] = rates(times.values())
    complete = set(panels) == set(arms)
    if not complete and not partial:
        raise ValueError('Missing requested panels')
    comparisons = [dict(before=old, after=new, timing_delta=timing_delta(progress[old], progress[new]),
                        rows=list(compare(panels[old], panels[new])))
                   for new, old in pairs] if complete else []
    result = dict(
        status='development' if complete else 'incomplete', deals=args['deals'], games=args['games'],
        workers=args['workers'], parallel=args['parallel'], checkpoints={k: ARCHIVES[k] for k in arms},
        reference=common.get('reference'), controls=controls, arms=progress, comparisons=comparisons,
        notes=['Openings matched by seed, index, schedule, list and identity. Hands are not logged.',
               'Family-balanced, paired 95% intervals cluster opponents by deal. Caps count as nonwins.',
               'Timing excludes controls. Past rows include both pilots. Only Past reveals bypass counts.',
               'Rates describe these CPU sessions. Concurrent load and different game lengths can affect them.'])
    if access_continue_arm:
        result['interaction'] = list(interaction(panels)) if complete else []
        result['notes'].append('Interaction = (v8 − v8-pass) − (v6 − v6-pass), paired within each opening.')
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--continue-arm', type=Path, help='Also require the unskipped v6 experiment')
    parser.add_argument('--access-continue-arm', type=Path, help='Add unskipped v8 and the paired interaction')
    parser.add_argument('--partial', action='store_true', help='Allow unfinished arms and withhold comparisons')
    args = parser.parse_args()
    if args.access_continue_arm and not args.continue_arm:
        parser.error('--access-continue-arm requires --continue-arm')
    print(json.dumps(report(args.directory, args.continue_arm, args.partial,
                            access_continue_arm=args.access_continue_arm), allow_nan=False, indent=2))
