"""E734. Score offer-specific and common offsets on E726's frozen dev grids.

From game/ with CUDA hidden, use --evaluate once both training histories
and the E726 panels are complete. Omit the flag for read-only verification.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import exchange_panels as panels
from exchange_panels import Endpoint, training
from runner_panels import Parents, compare, preflight, seconds
import runner_trial


def main(*, play=False):
    import offer_trial
    grid = Parents(runner_trial.plan())
    runs = offer_trial.report()
    names = ('control', 'offer', 'common')
    require(set(runs) == set(names), 'Expected ordinary, offer and common training histories')
    roots = dict(control=runner_trial.BASE, offer=offer_trial.BASE, common=offer_trial.BASE)
    points = {k: Endpoint(roots[k]/k/'graph', grid.schedule.rounds-1, runs[k]['learners']) for k in names}
    checks = {k: {a: p.fingerprint(a) for a in 'ab'} for k, p in points.items()}
    require(len({sha for arm in checks.values() for sha in arm.values()}) == 6, 'Repeated endpoint')
    if play:
        preflight(grid)
        for arm in 'ab':
            require((runner_trial.BASE/'runner'/'graph'/'panels'/(arm+'-graph')/'report.json').is_file(),
                    'Finish the E726 CPU panels first')
    for k, point in points.items():
        for arm in 'ab':
            require(training.digest(point.checkpoint(arm)) == checks[k][arm], 'Wrong final weights')
    fields = {a: panels.settings(a, grid=grid, check_cache=play) for a in 'ab'}
    require(len({v for s in fields.values() for v in s['controls'].values()}) == 8, 'Shared control across grids')
    times = dict(parent={a: seconds(grid.panel(a), fields[a], False) for a in 'ab'})
    rows = dict(parent={})
    # Validate both historical control panels before starting any new games.
    # Matching each candidate to the same baseline also pairs the two treatments.
    for name, point in points.items():
        baseline = 'parent' if name == 'control' else 'control'
        earlier = grid if baseline == 'parent' else points['control']
        if play and name != 'control':
            panels.evaluate(point, grid=grid)
        rows[name], times[name] = {}, {}
        for arm in 'ab':
            folder = point.panel(arm)
            change, current, prior, new, old = training.matched_panels(folder, earlier.panel(arm))
            require(change == 'checkpoint' and prior == dict(fields[arm], checkpoint=earlier.fingerprint(arm))
                    and current == dict(fields[arm], checkpoint=checks[name][arm]), 'Unmatched E734 panel')
            require(rows[baseline].setdefault(arm, old) == old, 'Changed reference outcomes')
            rows[name][arm] = new
            times[name][arm] = seconds(folder, current, True)
    return dict(fields=fields, panel_s=times, games_h={k: r['games_h'] for k, r in runs.items()},
                checkpoints=checks, control_to_offer=compare(rows, 'control', 'offer'),
                control_to_common=compare(rows, 'control', 'common'),
                common_to_offer=compare(rows, 'common', 'offer'))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--evaluate', action='store_true')
    print(json.dumps(main(play=parser.parse_args().evaluate), allow_nan=False))
