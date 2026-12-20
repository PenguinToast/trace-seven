"""E802. Compare anchored Scratch with ordinary E769 and its two parents.

From game/ with CUDA hidden use --check, then --evaluate control,
--evaluate parent and --evaluate anchor in any order. Only the last
needs a completed E802 learner report. Use --read NAME for one saved
stage or no arguments to pair the three existing stages without play.
"""
import argparse
from dataclasses import dataclass
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import exclusive
from common_panels import LAUNCHER
from dual_report import digest, require
import e769_inputs as inputs
import exchange_panels as panels
from runner_panels import compare, preflight, seconds
import tail_pairs as control


ROOT = Path('.neural/anchor-e802r')
OUTPUT = Path('.neural/anchor-panels-e802')
STAGES = ('control', 'parent', 'anchor')
FIELD = Path('.neural/seat-e638')
# Bind the original E638 development deals, reference, parameters and
# eight control checksums. No E638 candidate contributes a baseline.
PINS = dict(a='e6262d9b953e6c190414c97a33b20e56bbaba73250b5861271c6d543c28ac1d6',
            b='5603397ecb262f51efeb072ccd494362ff105588c5014c3257d81faf67d40f6e')


class Grid:
    @staticmethod
    def panel(arm):
        return FIELD/'panels'/(arm+'-parent')

    @staticmethod
    def deals(arm):
        return 'seat-e638-'+arm+'-dev'

    @staticmethod
    def cache(arm):
        return FIELD/(arm+'-controls')

    @classmethod
    def validate(cls, arm, spec):
        require(spec['pool'] == 'dev' and spec['deals'] == cls.deals(arm)
                and digest(json.dumps(spec, sort_keys=True).encode()) == PINS[arm],
                'Changed E638 settings or controls')


@dataclass(frozen=True)
class Point:
    name: str
    paths: dict
    hashes: dict

    def panel(self, arm):
        return OUTPUT/self.name/(arm+'-graph')

    def checkpoint(self, arm):
        return self.paths[arm]

    def fingerprint(self, arm):
        return self.hashes[arm]


def endpoint(name, root, report):
    original = panels.Endpoint(root/'graph', 23, report['learners'])
    return Point(name, {a: original.checkpoint(a) for a in 'ab'},
                 {a: original.fingerprint(a) for a in 'ab'})


def verify(points):
    seen = {panels.PAST_SHA}
    for point in points.values():
        for arm in 'ab':
            sha = point.fingerprint(arm)
            require(sha not in seen and panels.training.digest(point.checkpoint(arm)) == sha,
                    'Changed or repeated endpoint in '+point.name)
            seen.add(sha)


def setup(*, anchor, launch):
    schedule = inputs.plan()
    raw = (control.ROOT/'trained.json').read_bytes()
    require(digest(raw) == control.REPORT, 'Expected the verified E769 restart report')
    ordinary = json.loads(raw)
    points = dict(parent=Point('parent', schedule.parents, schedule.fingerprints),
                  control=endpoint('control', control.ROOT, ordinary))
    rates = dict(control=ordinary['games_h'])
    if anchor:
        import anchor_trial
        run = anchor_trial.report()
        require(json.loads(json.dumps(run, allow_nan=False)) == json.loads((ROOT/'trained.json').read_bytes()),
                'Changed E802 receipt')
        points['anchor'] = endpoint('anchor', ROOT, run)
        rates['anchor'] = run['games_h']
    verify(points)
    if launch:
        launcher = panels.FROZEN/'bench/neural/panel.py'
        require(digest(launcher.read_bytes().replace(b'\r\n', b'\n')) == LAUNCHER,
                'Changed E673 launcher')
        # Check the frozen CPU executable, evaluator hash and reserved rival.
        from runner_panels import Parents
        preflight(Parents(schedule))
    fields = {a: panels.settings(a, check_cache=launch, grid=Grid) for a in 'ab'}
    require(len({v for f in fields.values() for v in f['controls'].values()}) == 8,
            'Repeated controls across E638 grids')
    return points, rates, fields


def read(point, fields):
    deals, elapsed = {}, {}
    for arm in 'ab':
        folder = point.panel(arm)
        mode, spec, ref, games, _ = panels.training.matched_panels(folder, Grid.panel(arm))
        require(mode == 'checkpoint' and ref == fields[arm]
                and spec == dict(ref, checkpoint=point.fingerprint(arm)),
                'Different E802 weights or mismatched field')
        elapsed[arm] = seconds(folder, spec, True)
        deals[arm] = games
    return deals, elapsed


def report(*, check=False, name=None, play=False):
    require((not check or name is None) and (not play or name in STAGES), 'Choose one stage')
    points, rates, fields = setup(anchor=not check and name in (None, 'anchor'), launch=check or play)
    jobs = {k: p.hashes for k, p in points.items()}
    settings = {a: dict(fields[a], checkpoint=points['parent'].fingerprint(a)) for a in 'ab'}
    if check:
        return dict(fields=settings, checkpoints=jobs,
                    commands={k: [panels.command(p, a, grid=Grid) for a in 'ab'] for k, p in points.items()})
    if name:
        point = points[name]
        if play:
            # The lock covers both stages' shared CPU slots. A second process
            # reuses a complete sibling and never overwrites a partial panel.
            OUTPUT.mkdir(exist_ok=True)
            with exclusive(OUTPUT/'panels.lock'):
                panels.evaluate(point, grid=Grid)
        _, timing = read(point, fields)
        return dict(stage=name, checkpoints=point.hashes, panel_s=timing)
    rows, timing = {}, {}
    for key, point in points.items():
        rows[key], timing[key] = read(point, fields)
    return dict(fields=settings, checkpoints=jobs, panel_s=timing, games_h=rates,
                parent_to_control=compare(rows, 'parent', 'control'),
                control_to_anchor=compare(rows, 'control', 'anchor'),
                parent_to_anchor=compare(rows, 'parent', 'anchor'))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--evaluate', choices=STAGES)
    mode.add_argument('--read', choices=STAGES)
    args = parser.parse_args()
    print(json.dumps(report(check=args.check, name=args.evaluate or args.read,
                            play=bool(args.evaluate)), allow_nan=False))
