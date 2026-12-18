"""Price a million accepted self-play games from a finished native_trial.

Only the timed training subprocess counts. Include startup, all recovered
trajectories, residual audit waits, PPO and saves. Never count an epoch,
retry or forced pass as a new voluntary decision.
"""
import argparse
import json
from math import isclose, isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))

PHASES = ('rollout_s', 'credit_s', 'staging_s', 'epochs_s', 'save_s')


def read(path):
    return json.loads(path.read_bytes())


def positive(x):
    return type(x) in (int, float) and isfinite(x) and x > 0


def cost(stats, updates, timings, epochs):
    wall = stats['wall_s']
    games, choices = stats['games'], stats['decisions']
    if (not positive(wall) or not positive(games) or not positive(choices)
            or type(epochs) is not int or epochs <= 0 or not timings or len(updates) != len(timings)
            or sum(u['games'] for u in updates) != games or sum(u['decisions'] for u in updates) != choices):
        raise ValueError('Missing completed training rounds')
    total = sum(t['total_s'] for t in timings)
    if (not all(positive(t['total_s']) for t in timings) or total > wall
            or not isclose(total, stats['iterations_s'])):
        raise ValueError('Inconsistent wall clock')
    result = dict(games=games, decisions=choices, updates=len(updates), epochs=epochs,
                  wall_s=wall, iterations_s=total, games_per_hour=games * 3600 / wall,
                  decisions_per_second=choices / wall,
                  hours_per_million=wall * 1e6 / (3600 * games))
    if not any(k in t for t in timings for k in PHASES):
        return result  # Early runs only recorded the total update wall time.
    phases = {k: 0. for k in PHASES}
    for t in timings:
        if not set(PHASES) <= t.keys() or len(t['epochs_s']) != epochs:
            raise ValueError('Partial phase breakdown')
        block = {**t, 'epochs_s': sum(t['epochs_s'])}
        if (not all(positive(x) for x in t['epochs_s']) or
                any(not isfinite(block[k]) or block[k] < 0 for k in phases)
                or not isclose(sum(block[k] for k in phases), t['total_s'], abs_tol=.05)):
            raise ValueError('Overlapping or incomplete phase timers')
        for k in phases:
            phases[k] += block[k]
    # Native, recovery and residual verifier times are components of rollout.
    # Streamed verifier work overlaps simulation. Do not add it to the wall.
    result['seconds'] = dict(phases, outside_iterations_s=wall-total)
    result['if_halved_hours_per_million'] = {
        k: (wall - phases[k] / 2) * 1e6 / (3600 * games) for k in ('rollout_s', 'epochs_s')}
    return result


def check_epochs(records, epochs):
    """An accepted update must be used exactly once per optimizer epoch."""
    updates, timings = [], []
    current, passes = None, 0
    for r in records:
        if 'iteration' in r:
            if current is not None or r['iteration'] != len(updates):
                raise ValueError('Repeated or missing round')
            current, passes = r, 0
        elif 'ppo' in r:
            if current is None or r['ppo']['choices'] != current['decisions']:
                raise ValueError('Changed voluntary PPO sample count')
            passes += 1
        elif 'total_s' in r:
            if current is None or passes != epochs:
                raise ValueError('Incomplete PPO update')
            updates.append(current)
            timings.append(r)
            current = None
    if current is not None or not updates:
        raise ValueError('Unfinished training')
    return updates, timings


def report(root):
    from native import schedules
    from native_trial import check_prefix, records, summary
    from panel import digest
    plan = read(root/'experiment.json')
    args = plan['arguments']
    schedule = root / 'workload.json'
    lanes = set(plan['rates'])
    if not lanes or not lanes <= {'scratch', 'imitation'} or digest(schedule) != plan['workload']:
        raise ValueError('Changed schedule or missing learner')
    reuse = args.get('reuse')
    if reuse:
        study = read(root/'study.json')
        logged = study['performance']
        if (lanes != {reuse} or study['lane'] != reuse or study['workload'] != plan['workload']
                or study['initial'] != digest(root/(reuse+'.pt')) or set(logged) != {'control', 'single'}
                or study['treatments'] != {'control': {}, 'single': {'epochs': 1}}):
            raise ValueError('Not a matched reuse experiment')
        check_prefix(root/'control', root/'single', 1, identical_updates=False)
    else:
        logged = read(root/'performance.json')
        if set(logged) != lanes:
            raise ValueError('Missing trained lane')
    rounds = schedules(read(schedule), args['iterations'], args['slots'])
    results = {}
    for name, saved in logged.items():
        lane, folder = reuse or name, root / name
        settings = read(folder/'args.json')
        if reuse and settings['epochs'] != (1 if name == 'single' else 2):
            raise ValueError('Changed reuse treatment')
        if (settings['reference'] or settings['device'] != args['device']
                or settings['iterations'] != len(rounds) or settings['workload_sha256'] != plan['workload']
                or settings['checkpoint_sha256'] != digest(root/(lane+'.pt'))
                or any(not (folder/f'{i:04d}.pt').is_file() for i in range(len(rounds)))):
            raise ValueError('Missing checkpoint or mismatched training inputs')
        links = args.get('access_links', False)
        stats = summary(folder, rounds, lane, saved['wall_s'],
                        args.get('run_history', False) or args.get('corp_text', False) or links,
                        args.get('corp_text', False), links, args.get('current_links', False))
        if any(k not in saved or not isclose(saved[k], v) for k, v in stats.items()):
            raise ValueError('Timing or accepted game count changed')
        updates, timings = check_epochs(records(folder), settings['epochs'])
        results[name] = dict(cost(stats, updates, timings, settings['epochs']), lane=lane,
                             replayed=stats['replayed'], disputed=stats['disputed'])
    return dict(run=root.name, device=args['device'], arm=plan['arm'], smoke=args.get('smoke', False),
                exe=plan['frozen']['exe'], results=results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('runs', nargs='+', type=Path)
    for directory in parser.parse_args().runs:
        print(json.dumps(report(directory), allow_nan=False))
