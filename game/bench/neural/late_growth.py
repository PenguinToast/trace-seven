"""E836. Opening-paired growth after early and delayed conversion.

From game/ run python -IB bench/neural/late_growth.py for E449 only.
Pass an E834 attempt after publication to include delayed conversion.
No worker checkpoints are deserialized. Only development panels are used.
"""
import argparse
import json
from math import hypot, sqrt
from pathlib import Path
from statistics import fmean, stdev
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import late_results as late
from scorecard import FINAL, SIDES, Z


GRIDS = tuple(late.worker.CONTROLS.values())
AGES = {'direct': ('direct',), **{str(n): tuple(f'{lane}-{n}' for lane in late.base.LANES)
                                for n in (16, 40)}}


def published(attempt, previous, archived):
    """Require both terminal receipts and bind each archive to the operator's E834 comparison."""
    require(attempt.parent == late.plan.TARGET.resolve(), 'Wrong delayed study')
    saved = json.loads(late.late_origins.regular(attempt/'late.verified.json').read_bytes())
    spec = late.protocol()
    receipts = late.heads.receipts(attempt/'campaign.log', attempt, study=spec)
    jobs, _ = late.heads.plan(attempt.parent, study=spec)
    devices = saved['devices']
    require(late.summarize(devices, previous) == saved, 'Changed delayed summary')
    panels = {}
    for job, device, prior in zip(jobs, devices, previous, strict=True):
        name = job['name']
        cache = {}
        require(name == device['job'] and device['archive'] == receipts[name], 'Unverified delayed archive')
        files, hashes = late.heads.read_archive(attempt/(name+'.tar.gz'), job, receipts[name], cache_hashes=cache,
                                               extended=True, curve=True)
        queue = json.loads(files['queue.json'])
        require(queue['args'] == job['args'][1:] and queue['past'] == late.worker.PAST_SHA
                and cache == device['cache'] and hashes['scratch.pt'] == device['initial']
                and {k: hashes[k] for k in late.base.PATHS.values()} == device['window']['measured'],
                'Changed delayed evaluation inputs')
        run = {k: late.base.checked_panel(files, cache, queue, k, job['args'][1]+'/'+p, hashes[p], spec)
               for k, p in late.base.PATHS.items()}
        detail = late.comparison(files, run, name=name, archived=archived, original_cache=prior['cache'])
        require(detail == device['detail'], 'Changed delayed comparison')
        panels[late.worker.CONTROLS[name]] = late.matched_controls(run, prior['controls'], detail.get('rekeyed'))
        del files
    return panels


def validate(arms):
    """Distinct chance streams, each shared across fitting seeds, ages, origins and rivals."""
    for arm in arms.values():
        require(arm.keys() == set(GRIDS) and all(p.keys() == late.base.PATHS.keys() for p in arm.values()),
                'Missing grid or panel')
    references = set()
    common = arms['early'][GRIDS[0]]['direct'][0]
    for grid in GRIDS:
        base = arms['early'][grid]['direct']
        settings, deals = base
        require(settings['pool'] == 'dev' and settings['deals'] == grid+'-dev'
                and all(settings[k] == v for k, v in common.items() if k not in ('deals', 'controls'))
                and len(deals) == len({d.families for d in deals}) == 144
                and all(len({d.families[i] for d in deals}) == 12 for i in (0, 1)),
                'Wrong development grid')
        keys = settings['controls']
        require(set(keys) == set(FINAL) and len(set(keys.values())) == len(FINAL)
                and not references.intersection(keys.values()), 'Repeated control')
        references.update(keys.values())
        for arm in arms.values():
            for panel in arm[grid].values():
                # Exhaust the existing per-opening deal, list and control checks.
                list(late.heads.compare(base, panel))


def difference(new, old):
    return [[x-y for x, y in zip(a, b, strict=True)] for a, b in zip(new, old, strict=True)]


def effect(grids, bound=100):
    """Within each grid, one score per opening. Combine independent grid means equally."""
    means = [100*fmean(x) for x in grids]
    pp = fmean(means)
    errors = [100*stdev(x)/sqrt(len(x)) for x in grids]
    half = Z*hypot(*errors)/len(errors)
    ci = [max(-bound, pp-half), min(bound, pp+half)] if all(errors) else None
    return dict(pp=pp, paired95_pp=ci, by_grid_pp=means)


def comparison(arms, seat, rivals):
    def scores(arm, labels, pilot='net'):
        keys = [(pilot, r) if seat == 'corp' else (r, pilot) for r in rivals]
        counts = [[sum(d.winners[k] == seat for d in opening for k in keys)
                   for opening in zip(*(arm[g][label][1] for label in labels), strict=True)] for g in GRIDS]
        width = len(keys)*len(labels)
        return (dict(wins=sum(map(sum, counts)), games=sum(map(len, counts))*width),
                [[n/width for n in grid] for grid in counts])

    baseline, control = scores(arms['early'], AGES['direct'], 'hard')
    result = dict(hard_control=baseline)
    rates = {}
    for arm, panels in arms.items():
        result[arm], rates[arm] = {}, {}
        for age, labels in AGES.items():
            totals, values = scores(panels, labels)
            rates[arm][age] = values
            result[arm][age] = dict(**totals, versus_hard_control=effect(difference(values, control)))
    if 'late' in arms:
        rates['late_minus_early'] = {k: difference(rates['late'][k], rates['early'][k]) for k in AGES}
        result['late_minus_early'] = {k: effect(v) for k, v in rates['late_minus_early'].items()}
    for arm, stages in rates.items():
        # Pair the four cells before estimating uncertainty. The effect on
        # growth can range from -200 to +200 pp even though each gap is ±100.
        bound = 200 if arm == 'late_minus_early' else 100
        for age in ('16', '40'):
            result[arm][age]['growth'] = effect(difference(stages[age], stages['direct']), bound)
        result[arm]['40']['since_16'] = effect(difference(stages['40'], stages['16']), bound)
    return result


def report(attempt=None):
    previous, archived = late.archived_panels()
    arms = dict(early=archived)
    if attempt is not None:
        arms['late'] = published(attempt, previous, archived)
    validate(arms)
    return dict(grids=GRIDS, openings=2*late.heads.GAMES,
                seats={s: {k: comparison(arms, s, r) for k, r in late.GROUPS.items()} for s in SIDES},
                note='Growth is change since direct. Growth in late_minus_early is delayed growth minus '
                     'early growth. Cluster both seeds and all rivals by opening. Paired 95% intervals '
                     'condition on the fits and independent development deal draws. Delayed conversion '
                     'cost 32,768 extra full-model games per origin.')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    folder = cli.parse_args().attempt
    print(json.dumps(report(folder.resolve(strict=True) if folder else None), allow_nan=False))
