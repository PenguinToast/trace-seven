"""Compare the completed E188 Horizon B run with the C/D replication.

From game/:
  python -B bench/neural/horizon_compare.py B_ATTEMPT CD_ATTEMPT --b-controller B_LOG --cd-controller CD_LOG [--load] [--json]

The verifier recomputes each final-minus-parent difference on that seed's
144 openings. Three transfer rivals share each opening. Intermediate panels,
opponents and seats never provide extra training replicates. Across seeds the
spread includes both training and development draw variation. All three start
from the same parent, so these are descriptive development comparisons.
"""
import argparse
import json
import math
from pathlib import Path
from statistics import fmean, stdev
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import horizon_replicates as horizon
from critic_throughput import _intersection, joint_load
from dual_report import require


B_SHA = '68c31da2ff12b948c2d0482b12136ca703d6faccb3b6e6a67fa6733ef8b0e1a2'
SEEDS = ('horizon-b', 'horizon-c', 'horizon-d')
GROUPS = ('hard', 'transfer')


def endpoint(trial):
    """Keep the verifier's deal-clustered interval, including undefined cases."""
    origin, final = trial['curve'][0], trial['curve'][-1]
    initial = {(r['seat'], r['group']): r for r in origin['rows']}
    rows = []
    for row in final['rows']:
        if row['group'] not in GROUPS:
            continue
        prior = initial[row['seat'], row['group']]
        require(row['initial'] == prior['wins'] and row['hard_control'] == prior['hard_control']
                and row['games'] == prior['games'] == 144 * len(horizon.GROUPS[row['group']])
                and math.isclose(row['pp'], 100 * (row['wins'] - row['initial']) / row['games'],
                                 abs_tol=1e-10), 'Endpoint comparison does not use its own origin')
        rows.append({k: row[k] for k in ('seat', 'group', 'games', 'initial', 'wins', 'hard_control',
                                         'pp', 'paired95_pp')})
    t = trial['training']
    timing = {k: t[k] for k in ('games', 'wall_s', 'games_per_hour', 'choices', 'trainer_s',
                                 'inclusive_s', 'inclusive_games_per_hour')}
    timing.update(choices_per_second=t['choices'] / t['wall_s'],
                  rollout_s=sum(b['rollout_s'] for b in t['blocks']),
                  ppo_s=sum(b['ppo_s'] for b in t['blocks']))
    return dict(seed=trial['seed'], training_seed=trial['training_seed'], openings=144,
                capped_initial=origin['capped'], capped_final=final['capped'], rows=rows, training=timing)


def concurrent(c, d):
    """Intersect disjoint worker command intervals, never prorate game counts.

    The union clock excludes time when neither worker was training. The
    first/last clock includes gaps. The inclusive clock needs both final
    archived timestamps. No device occupancy or isolated-GPU rate is inferred.
    """
    left, right = c['training'], d['training']
    spans = [[(b['start'], b['end']) for b in t['blocks']] for t in (left, right)]
    for lane, t in zip(spans, (left, right), strict=True):
        require(all(a < b for a, b in lane) and all(a[1] <= b[0] for a, b in zip(lane, lane[1:]))
                and math.isclose(sum(b-a for a, b in lane), t['wall_s']), 'Invalid training clock')
    overlap = sum(_intersection(x, y) for x in spans[0] for y in spans[1])
    union = left['wall_s'] + right['wall_s'] - overlap
    elapsed = max(s[-1][1] for s in spans) - min(s[0][0] for s in spans)
    inclusive = None
    if left['inclusive_s'] is not None and right['inclusive_s'] is not None:
        # Origin panel duration runs up to the first training launch.
        starts = [s[0][0] - t['curve'][0]['inclusive_s'] for s, t in zip(spans, (c, d), strict=True)]
        stops = [a + t['inclusive_s'] for a, t in zip(starts, (left, right), strict=True)]
        require(all(b > s[-1][1] for b, s in zip(stops, spans, strict=True)), 'Invalid panel clock')
        inclusive = max(stops) - min(starts)
    games = left['games'] + right['games']
    return dict(games=games, both_training_s=overlap, training_union_s=union,
                union_games_per_hour=games * 3600 / union,
                first_to_last_s=elapsed, first_to_last_games_per_hour=games * 3600 / elapsed,
                inclusive_s=inclusive, inclusive_games_per_hour=games * 3600 / inclusive if inclusive else None)


def compare(b, cd):
    """Consume only horizon_replicates.report results from the two pinned queues."""
    require(b['archives'] == {'horizon-b-scratch-base': B_SHA} and cd['complete']
            and b['parent'] == cd['parent'] and b['rival'] == cd['rival'],
            'Expected the E188 B archive and complete C/D with the same parent and rival')
    trials = b['trials'] + cd['trials']
    require([(t['seed'], t['training_seed']) for t in trials] ==
            [(s, horizon.TRAINING_SEEDS[s]) for s in SEEDS], 'Expected Horizon B, C and D in order')
    seen = set()
    for t in trials:
        hashes = t['training']['rollout_hashes']
        require(len(hashes) == len(set(hashes)) == 16 and seen.isdisjoint(hashes),
                'Missing or repeated training rollouts')
        seen.update(hashes)
    endpoints = [endpoint(t) for t in trials]
    by_seed = [{(r['seat'], r['group']): r['pp'] for r in t['rows']} for t in endpoints]
    spread = []
    for seat in horizon.SIDES:
        for group in GROUPS:
            values = [table[seat, group] for table in by_seed]
            spread.append(dict(seat=seat, group=group, cd_mean_pp=fmean(values[1:]),
                               mean_pp=fmean(values), sd_pp=stdev(values), min_pp=min(values), max_pp=max(values)))
    return dict(start=horizon.START, end=horizon.END, parent=b['parent'], rival=b['rival'],
                attempts=[b['attempt'], cd['attempt']], archives={**b['archives'], **cd['archives']},
                endpoints=endpoints, across_seeds=spread, concurrent_cd=concurrent(*cd['trials']))


def simultaneous_load(path, trials):
    """A different window per block prevents bridging a panel or a command gap."""
    jobs = [dict(name=f"{t['seed']}-{i}", slot=slot, blocks=[block])
            for slot, t in enumerate(trials) for i, block in enumerate(t['training']['blocks'])]
    data = joint_load(path, jobs)
    require(data['samples'] > 0, 'No simultaneous training polls')
    return data


def report(b_attempt, cd_attempt, b_controller, cd_controller, *, load=False):
    # A stopped before training. Only the historical run may lack a sibling.
    b = horizon.report(b_attempt, b_controller, partial=True)
    cd = horizon.report(cd_attempt, cd_controller)
    result = compare(b, cd)
    if load:
        # C and D were checked against their pinned lane order above.
        result['simultaneous_load'] = simultaneous_load(cd_attempt / 'load.jsonl', cd['trials'])
    return result


def display(data):
    print(f"Scratch {data['start']} to {data['end']}. Changes in pp, paired 95% intervals by opening.")
    for t in data['endpoints']:
        timing = t['training']
        full = timing['inclusive_games_per_hour']
        inclusive = f'{full:.0f}' if full is not None else 'unavailable'
        print(f"{t['seed']} ({t['training_seed']})  {timing['games_per_hour']:.0f} training games/h, "
              f"{timing['choices_per_second']:.0f} choices/s, {inclusive} games/h including panels, "
              f"capped {t['capped_initial']} -> {t['capped_final']}")
        for r in t['rows']:
            ci = r['paired95_pp']
            bounds = f'[{ci[0]:+.2f}, {ci[1]:+.2f}]' if ci else 'inconclusive'
            print(f"  {r['seat']:6} {r['group']:8} {r['initial']:3} -> {r['wins']:3} / {r['games']} "
                  f"{r['pp']:+6.2f} {bounds}")
    print('Descriptive pp by seed, including development draw variation. No pooled interval.')
    for r in data['across_seeds']:
        print(f"  {r['seat']:6} {r['group']:8} C/D mean {r['cd_mean_pp']:+.2f}, "
              f"B/C/D mean {r['mean_pp']:+.2f}, SD {r['sd_pp']:.2f}, "
              f"range [{r['min_pp']:+.2f}, {r['max_pp']:+.2f}]")
    if 'simultaneous_load' in data:
        load = data['simultaneous_load']
        c, d = (gpu['util_pct']['mean'] for gpu in load['gpu'])
        print(f"Simultaneous training polls {load['samples']}, average GPU activity C {c:.1f}%, D {d:.1f}%, "
              f"both at least 80% in {load['both_ge80_fraction']:.1%}")
    pair = data['concurrent_cd']
    print(f"C/D {pair['games']} games, overlapping training commands {pair['both_training_s']:.1f}s")
    for title, key in [('training union', 'union'), ('first to last training', 'first_to_last'),
                       ('including all panels', 'inclusive')]:
        rate = pair[key + '_games_per_hour']
        print(f'  {title} {rate:.0f} games/h' if rate is not None else f'  {title} unavailable')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('b_attempt', type=Path)
    parser.add_argument('cd_attempt', type=Path)
    parser.add_argument('--b-controller', type=Path, required=True)
    parser.add_argument('--cd-controller', type=Path, required=True)
    parser.add_argument('--load', action='store_true',
                        help='align the separate C/D monitor with the verified training commands')
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    result = report(args.b_attempt, args.cd_attempt, args.b_controller, args.cd_controller, load=args.load)
    if args.json:
        print(json.dumps(result, indent=2, allow_nan=False))
    else:
        display(result)
