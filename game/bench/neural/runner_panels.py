"""E726. Evaluate two independent Scratch lineages on fresh development deals.

From game/ with CUDA hidden, use --check before training. Optionally run
--parents during GPU training. Use --evaluate after both arms finish.
Omit all flags for a verified readback only.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import exclusive
import continued_training
from dual_report import require
import exchange_panels as panels
from exchange_panels import Endpoint, FINAL, FROZEN, PAST, PAST_SHA, REFERENCE, training
from runner_trial import BASE, config, plan


class Parents:
    """Each parent creates one isolated reference shared by its two descendants."""
    def __init__(self, schedule):
        self.schedule = schedule

    def checkpoint(self, arm):
        return self.schedule.parents[arm]

    def fingerprint(self, arm):
        return self.schedule.fingerprints[arm]

    @staticmethod
    def panel(arm):
        return BASE/'panels'/(arm+'-parent')

    @staticmethod
    def cache(arm):
        return BASE/(arm+'-controls')

    @staticmethod
    def deals(arm):
        return 'runner-e726-'+arm+'-dev'

    def validate(self, arm, spec):
        expected = dict(checkpoint=self.fingerprint(arm), reference=REFERENCE, version=2, search=0,
                        pool='dev', deals=self.deals(arm), seed=17, sample=True, manual=True, selective=False,
                        refinement=None, max_steps=6000, routes=False, runtime='bun', groups=1, binary=True,
                        temperature=.6, deterministic=True, workers=6, parallel=144, split_controls=True,
                        headless=True, profiles={'net': 'manual-compact-9-pass'}, past=PAST_SHA, start=0, games=144)
        require(spec == dict(expected, controls=spec['controls']) and set(spec['controls']) == set(FINAL)
                and len(set(spec['controls'].values()) - {None}) == 4, 'Changed E726 parent or field')


def preflight(grid):
    probe = "import sys;sys.path.insert(0,'bench/neural');import controls;print(controls.reference_hash())"
    actual = subprocess.check_output([sys.executable, '-IB', '-c', probe], cwd=FROZEN, text=True).strip()
    require(not torch.cuda.is_available() and actual == REFERENCE and training.digest(PAST) == PAST_SHA,
            'Expected E673 CPU evaluator and reserved Past')
    parents = {a: training.digest(grid.checkpoint(a)) for a in 'ab'}
    require(grid.schedule.rounds == 24 and parents == grid.schedule.fingerprints
            and len(set(parents.values()) | {PAST_SHA}) == 3, 'Changed E726 parents')
    return dict(reference=actual, past=PAST_SHA, parents=parents,
                commands=[panels.command(grid, a, grid=grid) for a in 'ab'])


def seconds(folder, settings, warm):
    require(json.loads((folder/'report.json').read_bytes())['settings'] == settings, 'Wrong E726 receipt')
    return training.timings(folder, warm, settings['controls'])


def compare(rows, before, after):
    old, new = [], []
    result = dict(baseline=before, candidate=after)
    for arm in 'ab':
        prior, current = rows[before][arm], rows[after][arm]
        result[arm] = training.summary(prior, current)
        old.extend(prior)
        new.extend(current)
    result['combined'] = training.summary(old, new)
    return result


def parent_field(grid, *, play):
    if play:
        preflight(grid)
        for arm in 'ab':
            if not (grid.panel(arm)/'report.json').is_file():
                require(not grid.cache(arm).exists(), 'Expected cold controls for '+arm)
        panels.evaluate(grid, grid=grid)
    fields = {a: panels.settings(a, grid=grid, check_cache=play) for a in 'ab'}
    require(len({v for s in fields.values() for v in s['controls'].values()}) == 8, 'Reused controls across grids')
    times = {a: seconds(grid.panel(a), fields[a], False) for a in 'ab'}
    return dict(fields=fields, panel_s=times)


def prepare(grid):
    # The scheduled evaluator can catch up to a slower parent job. Check for
    # existing results only after admission, then validate even on a warm hit.
    with exclusive(BASE/'parents.lock'):
        return parent_field(grid, play=True)


def main(*, check=False, play=False, parents=False):
    grid = Parents(plan())
    if check:
        return preflight(grid)
    if parents:
        return prepare(grid)
    runs = continued_training.compare(BASE/'control', BASE/'runner', config('runner'))
    require(set(runs) == {'control', 'runner'}, 'Expected a matched training pair')
    endpoints = {k: Endpoint(BASE/k/'graph', grid.schedule.rounds-1, runs[k]['learners'])
                 for k in ('control', 'runner')}
    if play:
        for arm in 'ab':
            for point in endpoints.values():
                require(training.digest(point.checkpoint(arm)) == point.fingerprint(arm), 'Wrong final weights')
    reference = prepare(grid) if play else parent_field(grid, play=False)
    fields = reference['fields']
    times = dict(parent=reference['panel_s'])
    rows = dict(parent={})
    for name, point in endpoints.items():
        if play:
            panels.evaluate(point, grid=grid)
        rows[name], times[name] = {}, {}
        for arm in 'ab':
            folder = point.panel(arm)
            change, current, parent, new, old = training.matched_panels(folder, grid.panel(arm))
            require(change == 'checkpoint' and parent == fields[arm]
                    and current == dict(parent, checkpoint=point.fingerprint(arm)), 'Unmatched E726 panel')
            require(rows['parent'].setdefault(arm, old) == old, 'Changed parent outcomes')
            rows[name][arm] = new
            times[name][arm] = seconds(folder, current, True)
    return dict(fields=fields, panel_s=times, games_h={k: r['games_h'] for k, r in runs.items()},
                checkpoints={k: {a: p.fingerprint(a) for a in 'ab'} for k, p in endpoints.items()},
                control_to_runner=compare(rows, 'control', 'runner'),
                parent_to_control=compare(rows, 'parent', 'control'),
                parent_to_runner=compare(rows, 'parent', 'runner'))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    options = parser.add_mutually_exclusive_group()
    options.add_argument('--check', action='store_true')
    options.add_argument('--parents', action='store_true')
    options.add_argument('--evaluate', action='store_true')
    args = parser.parse_args()
    print(json.dumps(main(check=args.check, play=args.evaluate, parents=args.parents), allow_nan=False))
