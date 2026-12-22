"""E1155. Re-score Sweep starts on the two Sustain opening grids, CPU only.

From operator game/ with pinned Bun and CUDA hidden, pass --through-zero
SHA256 [--play --cpu-mask MASK]. Omit --play to recheck completed scores.
Only challenge games for the four older weights can run. Development only.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim
from checkpoint_window import digest, regular
from choice_temperature import timings
import circuit_panels as panels
from circuit_growth import FINAL, SIDES, TRANSFER, estimate, report, series
from circuit_rule import LANES, ROUNDS, require
from curve import family_effects, matched_panels
from pooled_growth import against_control, difference, paired_changes, pool
from scorecard import read_rows
import sustain_parents

ROOT = Path('.neural/redraw-e1155')
SWEEP = 'ed2a13e2a9c03fa08d9362e08c035113c1922a008ade46bb42ad4db679e42e4a'
# Digest of all E1100 development labels, identities and physical list IDs in deal order.
LINEUPS = '26be47329bdca7495cf583a875f73690ceef3d07010e41338ae49ac1ee844680'
ATTEMPT = 'attempt-c804e8dbce1f407291d42e6d15e97081'


def pinned(path, pin):
    raw = regular(path).read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed source '+str(path))
    return json.loads(raw)


def identities(game):
    require(not game.capped, 'Capped development game')
    return game.identities, game.lists, game.labels


def origins(field, zero):
    """Join E1100 scored checkpoints to their independent E1148 optimizer origins."""
    sweep = panels.study(sweep=True)
    original = pinned(sweep.root/'through-240.json', SWEEP)
    trained = pinned(sweep.plan.TARGET/ATTEMPT/'sweep.verified.json', sustain_parents.REPORT)
    require(trained['games'] == 414720 and len(trained['devices']) == 2
            and original['reference'] == zero['reference']
            and original['linux_reference'] == field.plan.REFERENCE == zero['linux_reference'],
            'Changed Sweep score or reference')
    prior_keys, keys = [{v for group in doc['controls'].values() for v in group.values()}
                        for doc in (original, zero)]
    require(len(keys) == len(prior_keys) == 8 and not keys & prior_keys, 'Reused controls across studies')
    start = sweep.plan._sealed(sweep.plan.TARGET)[1].parents
    end = field.plan._sealed(field.plan.TARGET)[1].parents
    points, weights = {}, {}
    for slot, (old, job) in enumerate(zip(sweep.rule.SEEDS, field.rule.SEEDS, strict=True)):
        device = trained['devices'][slot]
        require(device['job'] == old and old == 'sweep-'+job[-1]
                and digest(sweep.plan.TARGET/ATTEMPT/(old+'.tar.gz')) == device['archive'],
                'Changed Sweep terminal archive')
        for i, lane in enumerate(LANES):
            parent = end[job][lane]
            first, final = [original['panels'][old][f'{lane}-{age}']['sha'] for age in (0, ROUNDS)]
            require(first == start[old][lane]['checkpoint'] == device['training'][lane]['parent']
                    == parent['initial'] and parent['job'] == old and parent['lane'] == i
                    and parent['archive'] == device['archive'] and parent['update'] == ROUNDS
                    and parent['adam_steps'] == device['training'][lane]['steps']
                    and final == device['endpoints'][lane] == parent['checkpoint']
                    == zero['panels'][job][lane+'-0']['sha'], 'Broken Sweep to Sustain continuity')
            weights[job, lane] = regular(sweep.root/'weights'/(first+'.pt')), first
            points[job, lane, 0] = regular(field.root/'weights'/(final+'.pt')), final
    require(len({sha for _, sha in [*points.values(), *weights.values()]}) == 8
            and all(digest(path) == sha for path, sha in weights.values()), 'Changed Sweep starts')
    return points, weights


def cache_files(parent, controls):
    """Validate cache content against the exported cold panel, including every step count."""
    files = {}
    for rival in FINAL:
        rows = list(read_rows([regular(parent/'lane0-0'/(rival+'.jsonl'))]))
        key, = {r['control_key'] for r in rows}
        require(len(key) == 64 and all(c in '0123456789abcdef' for c in key), 'Invalid cache key')
        name = key+'.json'
        raw = regular(parent/'controls/dev'/name).read_bytes()
        outcomes = [r['outcome'] for r in rows if 'net' not in (r['corp'], r['runner'])]
        require(len(outcomes) == (144 if rival == 'hard' else 288)
                and json.loads(raw) == dict(checksum=controls[rival], controls=outcomes),
                'Changed development controls')
        files[name] = raw
    require(len(files) == 4, 'Repeated cache key')
    return files


def source(field, pin):
    zero = pinned(field.root/'through-0.json', pin)
    require(field.reference() == zero['reference'] and zero['mean_gpu_hours_per_learner'] is None,
            'Wrong development reference or age')
    points, weights = origins(field, zero)
    rows, caches, controls, scores = {}, {}, {}, {}
    for job in field.rule.SEEDS:
        controls[job], rows[job] = panels.grid(job, points, zero['reference'], False, field)
        scores[job] = {f'{lane}-{age}': dict(sha=row['sha'], seconds=row['seconds'])
                       for (lane, age), row in rows[job].items()}
        require(len(rows[job]) == 2, 'Missing endpoint')
        for pair in zip(*(g['games'] for g in rows[job].values()), strict=True):
            require(identities(pair[0]) == identities(pair[1]), 'Different Sustain lineups')
        lineup = [identities(g) for g in rows[job][LANES[0], 0]['games']]
        require(sha256(json.dumps(lineup).encode()).hexdigest() == LINEUPS, 'Changed physical lists')
        caches[job] = cache_files(field.root/job, controls[job])
    growth = json.loads(json.dumps(report(rows, [0], rule=field.rule), allow_nan=False))
    require(growth == zero['growth'] and controls == zero['controls'] and scores == zero['panels']
            and len({v for c in controls.values() for v in c.values()}) == 8
            and len({k for cache in caches.values() for k in cache}) == 8, 'Changed Sustain scores')
    return rows, weights, caches, controls


# Run the exact frozen panel in a fresh interpreter. Block any fallback to
# simulating a baseline, even if a different runtime changes the cache key.
WARM_ONLY = """
import runpy, sys
from pathlib import Path
sys.path.insert(0, str(Path(sys.argv[1]).resolve().parent))
from controls import ControlCache
run = ControlCache.run
def warm(self, play):
    def live(jobs):
        if not jobs or any('net' not in (j['corp'], j['runner']) for j in jobs):
            raise ValueError('Refusing control simulation')
        return play(jobs)
    if not self.path or not self.path.is_file() or self.pool != 'dev':
        raise ValueError('Missing frozen development cache')
    return run(self, live)
ControlCache.run = warm
sys.argv.pop(0)
runpy.run_path(sys.argv[0], run_name='__main__')
"""


def challenge(folder, endpoint, sha, controls):
    change, settings, prior, starts, ends = matched_panels(folder, endpoint)
    require(change == 'checkpoint' and settings == dict(prior, checkpoint=sha)
            and settings['controls'] == controls and settings['pool'] == 'dev'
            and settings == json.loads(regular(folder/'report.json').read_bytes())['settings']
            and len(starts) == 144 and all(identities(a) == identities(b)
                for a, b in zip(starts, ends, strict=True)), 'Changed redraw panel')
    return dict(sha=sha, seconds=timings(folder, True, controls), games=starts)


def play_one(field, job, lane, point, files, controls, play):
    endpoint = field.root/job/(lane+'-0')
    folder = ROOT/job/(lane+'-0')
    result = warm_panel(field, job, folder, point, files, play, lambda path: challenge(path, endpoint, point[1], controls))
    print(job, lane, 'checked', result['seconds'], file=sys.stderr, flush=True)
    return result


def warm_panel(field, job, folder, point, files, play, check):
    """Only run challengers. Validate before publication and on every readback."""
    path, sha = point
    require(digest(path) == sha and folder.resolve() == folder.absolute(), 'Changed checkpoint or destination')
    if play and not folder.exists():
        folder.parent.mkdir(exist_ok=True)
        with TemporaryDirectory(dir=folder.parent.resolve()) as tmp:
            new = Path(tmp)/'candidate'
            cache = Path(tmp)/'controls'
            (cache/'dev').mkdir(parents=True)
            for key, raw in files.items():
                (cache/'dev'/key).write_bytes(raw)
            cmd = panels.command(new, path, job, cache, field=field)
            require(cmd[1:3] == ['-IB', 'bench/neural/panel.py'], 'Unexpected scorer')
            with (Path(tmp)/'panel.log').open('xb') as out:
                status = subprocess.run(cmd[:2]+['-c', WARM_ONLY]+cmd[2:], cwd=field.source/panels.SOURCE,
                                        stdout=out, stderr=subprocess.STDOUT)
            if status.returncode not in (0, 1) or not (new/'report.json').is_file():
                raise RuntimeError((Path(tmp)/'panel.log').read_text(errors='replace')[-1400:])
            require({p.name: regular(p).read_bytes() for p in (cache/'dev').iterdir()} == files
                    and digest(path) == sha, 'Changed cache or policy')
            check(new)
            (Path(tmp)/'panel.log').rename(new/'panel.log')
            new.rename(folder)
    return check(folder)


def screen(runner):
    transfer = runner['transfer']['gain']
    bounds = transfer['paired95_pp']
    flags = dict(negative=transfer['pp'] < 0, both_grids=all(n < 0 for n in transfer['net_by_grid']),
                 upper_below_zero=bounds is not None and bounds[1] < 0,
                 hard_minus_transfer_positive=runner['hard_minus_transfer']['pp'] > 0)
    return dict(flags, replicated=all(flags.values()))


def summarize(rows, rule):
    """Reuse E1151's paired estimator. Both learners on each opening form one observation."""
    groups = {r: (r,) for r in FINAL} | {'transfer': TRANSFER}
    results = {}
    for side in SIDES:
        results[side] = output = {}
        changes = {}
        for name, rivals in groups.items():
            arms = series(rows, side, rivals, ROUNDS, rule=rule)
            totals = pool(arms, rivals)
            control = sum(d['hard'] for d in arms['base'])
            gap = against_control(rows, side, rivals)
            require(sum(gap['net_by_grid']) == totals['end']-2*control, 'Unmatched controls')
            changes[name] = paired_changes(arms)
            output[name] = dict(totals, control_games=288*len(rivals), control_wins=control,
                                end_minus_control=gap)
            if name in ('transfer', 'hard'):
                def at(age):
                    return [game for group in rows.values() for lane in LANES for game in group[lane, age]['games']]
                output[name]['families'] = family_effects(at(ROUNDS), at(0), side, rivals)
        # A transfer group includes three games for each Hard game per learner.
        hard = [[3*x for x in grid] for grid in changes['hard']]
        output['hard_minus_transfer'] = estimate(difference(hard, changes['transfer']), 6)
    return dict(results=results, diagnostic=screen(results['runner']))


def run(field, pin, play, *, with_rows=False):
    ends, weights, caches, controls = source(field, pin)

    def collect(job):
        return {lane: play_one(field, job, lane, weights[job, lane], caches[job], controls[job], play)
                for lane in LANES}

    jobs = tuple(field.rule.SEEDS)
    with ThreadPoolExecutor(max_workers=2) as pool:
        starts = dict(zip(jobs, pool.map(collect, jobs), strict=True))
    if play:
        require((ends, weights, caches, controls) == source(field, pin), 'Changed evidence while scoring')
    rows, lineage = {}, {}
    for job in jobs:
        rows[job], lineage[job] = {}, {}
        for lane in LANES:
            first, final = starts[job][lane], ends[job][lane, 0]
            rows[job][lane, 0], rows[job][lane, ROUNDS] = first, final
            lineage[job][lane] = dict(start=first['sha'], end=final['sha'], seconds=first['seconds'])
    report = dict(**summarize(rows, field.rule), through_zero=pin, sweep=SWEEP,
                receipt=sustain_parents.REPORT, pairs=lineage, controls=controls,
                note='Same four trained Sweep policies on two fresh Sustain development grids. '
                     'Intervals condition on these learners and cluster both siblings and all '
                     'relevant opponents by opening. No new training seeds or confirmation games.')

    return (report, rows) if with_rows else report


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--through-zero', required=True, metavar='SHA256')
    cli.add_argument('--play', action='store_true')
    cli.add_argument('--cpu-mask', type=lambda s: int(s, 0))
    args = cli.parse_args()
    if args.cpu_mask is not None:
        print(json.dumps(panels.place_scorer(args.cpu_mask)), file=sys.stderr, flush=True)
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and ROOT.resolve() == ROOT.absolute(), 'CPU-only operator scoring required')
    field = panels.study(sustain=True)
    pinned(field.root/'through-0.json', args.through_zero)
    if args.play:
        ROOT.mkdir(exist_ok=True)
    lock = ROOT/'uploads.lock'
    require(lock.resolve() == lock.absolute(), 'Unexpected lock')
    with _claim(ROOT):
        path = ROOT/'report.json'
        result = run(field, args.through_zero, args.play and not path.exists())
        raw = json.dumps(result, sort_keys=True, allow_nan=False).encode()
        if args.play and not path.exists():
            with TemporaryDirectory(dir=ROOT.resolve()) as tmp:
                new = Path(tmp)/'report.json'
                new.write_bytes(raw)
                new.rename(path)
        require(regular(path).read_bytes() == raw, 'Changed E1155 report')
        print(json.dumps(dict(report=sha256(raw).hexdigest(), diagnostic=result['diagnostic'])))


if __name__ == '__main__':
    main()
