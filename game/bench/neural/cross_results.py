"""E883. Score both players' learning against old and contemporary independent rivals.

From game/ use CPU Python with NumPy and Torch, --through 120 or 240.
The bootstraps preserve every cell on each opening. No game is replayed.
"""
import argparse
from hashlib import file_digest
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cross_field as field
import cross_games as actor
from dual_report import require

DRAWS = 4000


def cell(c, r):
    return field.ROOT/(c+'-vs-'+r+'.json')


def read(through):
    spec = field.load(through)
    prior = json.loads((field.panels.FIELD/f'through-{through}.json').read_bytes())
    require(prior['reference'] == spec['reference'], 'Changed official evaluator')
    for key, pin in spec['pins'].items():
        side, age = key.split('-')
        expected = prior['panels']['circuit-'+side[0]]['lane'+side[1]+'-'+age]['sha']
        require(pin == expected, 'Changed official endpoint')
    cfg = dict(pool='dev', seed=field.DEALS, parallel=field.SIZE, maxSteps=24000, workers=4,
               runtime='bun', version=2, headless=True, manual=True, binary=True,
               temperature=1., deterministic=True, groups=1)
    runtime = None
    games = {}
    openings = None
    for corp, runner in field.suite(through):
        raw = json.loads(cell(corp, runner).read_bytes())
        if runtime is None:
            runtime = raw['cell']['link']['runtime']
            bun = runtime['bun']
            with Path(bun['executable']).open('rb') as f:
                require(file_digest(f, 'sha256').hexdigest() == bun['sha256'] and bun['version'] == '1.4.4'
                        and runtime['threads'] == 1 and runtime['torch'] == str(actor.torch.__version__),
                        'Changed playing runtime')
        rows = actor.validate(raw, actor.bind(spec, runtime, corp, runner, cfg))
        observed = [(tuple(r['schedule']), tuple(r['lists']), r['corp'], r['runner']) for r in rows]
        if openings is None:
            openings = observed
            require(len(set(r[0] for r in observed)) == field.SIZE, 'Repeated evaluation schedule')
        require(observed == openings, 'Changed opening registrations')
        games[corp, runner] = np.array([int(r['winner'] == 'corp') for r in rows], dtype=float)
    return spec, games


def effects(old_old, new_old, old_new, new_new):
    """All four input rows are Corp wins on common openings, in Corp-Runner age order."""
    corp0, corp1 = new_old-old_old, new_new-old_new
    runner0, runner1 = old_old-old_new, new_old-new_new
    return dict(corp_vs_old=corp0, corp_vs_new=corp1,
                runner_vs_old=runner0, runner_vs_new=runner1,
                corp=(corp0+corp1)/2, runner=(runner0+runner1)/2,
                both=(new_old-old_new)/2, corp_balance=new_new-old_old,
                interaction=corp1-corp0)


def compare(games, start, end):
    by_pair = []
    for a, b in field.PAIRS:
        rows = [games[f'{a}-{corp}', f'{b}-{runner}']
                for corp, runner in ((start, start), (end, start), (start, end), (end, end))]
        by_pair.append(effects(*rows))
    def pool(indices):
        return {key: np.mean([by_pair[i][key] for i in indices], axis=0) for key in by_pair[0]}
    rows = dict(slow=pool([0, 1]), fast=pool([2, 3]), pooled=pool(range(4)))
    rows['difference'] = {k: v-rows['slow'][k] for k, v in rows['fast'].items()}
    draws = np.random.default_rng(field.SEED).multinomial(field.SIZE, [1/field.SIZE]*field.SIZE, size=DRAWS)
    def interval(v):
        lo, hi = np.quantile(draws @ v / field.SIZE, [.025, .975])
        return [round(100*n, 3) for n in (v.mean(), lo, hi)]
    return {label: {k: interval(v) for k, v in data.items()} for label, data in rows.items()}


def report(through):
    spec, games = read(through)
    ages = [n for n in field.panels.AGES if n <= through]
    pairs = [(a, b) for a in ages for b in ages if b > a]
    return dict(input=field.fingerprint(spec), draws=DRAWS, openings=field.SIZE,
                physical_games=len(games)*field.SIZE, ages=ages,
                corp_wins={a+'-'+b: [[int(games[f'{a}-{i}', f'{b}-{j}'].sum()) for j in ages]
                                      for i in ages] for a, b in field.PAIRS},
                change={f'{start}-{end}': compare(games, start, end) for start, end in pairs},
                note='Development only. Percentage points. Row age is Corp, column age is Runner. '
                     'Both is the equal-seat change. Paired percentile intervals condition on policies. '
                     'No randomized rate assignment or test against Hard here.')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--through', type=int, choices=(120, 240), required=True)
    print(json.dumps(report(cli.parse_args().through), allow_nan=False))
