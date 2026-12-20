"""E873. Estimate progress across both rates on already scored development grids.

Read the verified E851 panels with --through 120 or --through 240.
Use --relay for the E859 grids. Never run a candidate or read confirmation.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels as panels
from circuit_growth import FINAL, SIDES, TRANSFER, estimate, series
from circuit_rule import LANES, MID, ROUNDS, require


def pool(arms, rivals):
    """Both learners on a grid reuse each opening and all its control outcomes."""
    paired = []
    for base, fast in zip(arms['base'], arms['fast'], strict=True):
        require(base['job'] == fast['job'] and base['hard'] == fast['hard'], 'Changed grid or controls')
        paired.append([x+y for x, y in zip(base['gains'], fast['gains'], strict=True)])
    gain = estimate(paired, 2*len(rivals))
    totals = {k: sum(row[k] for group in arms.values() for row in group) for k in ('start', 'end')}
    require(sum(gain['net_by_grid']) == totals['end']-totals['start'], 'Inconsistent gains')
    return dict(games=2*len(rivals)*sum(map(len, paired)), **totals, gain=gain)


def report(field, age):
    prior = json.loads((field.root/f'through-{age}.json').read_bytes())
    rows = {}
    for job in field.rule.SEEDS:
        points = {}
        for lane in LANES:
            for when in (0, age):
                sha = prior['panels'][job][f'{lane}-{when}']['sha']
                require(len(sha) == 64 and all(c in '0123456789abcdef' for c in sha), 'Invalid checkpoint')
                points[job, lane, when] = field.root/'weights'/(sha+'.pt'), sha
        controls, rows[job] = panels.grid(job, points, prior['reference'], False, field)
        require(controls == prior['controls'][job], 'Changed controls')
    require(len({v for controls in prior['controls'].values() for v in controls.values()}) == 8,
            'Control overlap between grids')
    groups = {r: (r,) for r in FINAL} | {'transfer': TRANSFER, 'scripted': ('medium', 'guarded')}
    results = {}
    for seat in SIDES:
        results[seat] = {}
        for label, rivals in groups.items():
            arms = series(rows, seat, rivals, age, field.rule)
            if label != 'scripted':
                saved = prior['growth'][str(age)][seat][label]
                for rate, devices in arms.items():
                    for k in ('start', 'end', 'hard'):
                        require(saved[rate][k] == sum(row[k] for row in devices), 'Changed paired counts')
            results[seat][label] = pool(arms, rivals)
    return results


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--through', type=int, choices=(MID, ROUNDS), required=True)
    cli.add_argument('--relay', action='store_true')
    args = cli.parse_args()
    print(json.dumps(report(panels.study(args.relay), args.through), allow_nan=False))
