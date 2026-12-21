"""E1138 and E1167. Apply E570's fixed colder sampling rule to four later Scratch policies.

Use --sustain for the later Sweep endpoints. Run --play once from the operator game directory. With no argument, verify
all scored results and controls from disk. No weights or scorers are copied.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import digest, regular
from choice_temperature import timings
import circuit_panels as cp
from curve import matched_panels
from dual_report import require

ROOT = Path('.neural/cooling-e1138')
MID = 'd63a9c0df396fff70baa4ad26c5a6893f2348a9cf7b18e831d9a490d2f3a2d41'
PRIMARY = ('Runner transfer at .3 minus .6, average rates within deal. '
           'Require pooled paired 95% lower >0, both grids and both rates positive, '
           'at least two of Medium, Guarded and Past improve, no caps. Hard diagnostic only.')


def check_cache(source, target, controls, stage):
    paths = sorted(source.glob('*.json'))
    require(len(paths) == 4 and {json.loads(regular(p).read_bytes())['checksum'] for p in paths}
            == set(controls.values()), 'Wrong reference games')
    if stage:
        target.mkdir(parents=True)
    for p in paths:
        out = target/p.name
        if stage:
            with out.open('xb') as f:
                f.write(regular(p).read_bytes())
        require(regular(out).read_bytes() == regular(p).read_bytes(), 'Changed control copy')
    require({p.name for p in target.iterdir()} == {p.name for p in paths}, 'Unexpected controls')


def cold(folder, name, lane, path, cache, field):
    args = cp.command(folder, path, name, cache, field=field)
    pos = args.index('--temperature')+1
    require(args[pos] == '.6' and name+'-dev' in args and lane in field.rule.LANES,
            'Wrong baseline command')
    args[pos] = '.3'
    if (folder/'report.json').is_file():
        return
    require(not os.path.lexists(folder), 'Incomplete prior evaluation')
    with folder.with_suffix('.log').open('xb') as out:
        status = subprocess.run(args, cwd=field.source/cp.SOURCE, stdout=out, stderr=subprocess.STDOUT)
    require(status.returncode in (0, 1) and (folder/'report.json').is_file(), 'Incomplete CPU panel')


SUSTAIN_ROOT = Path('.neural/cooling-e1167')
SUSTAIN_INPUT = '64675cc608ada25610d0909387b97fe27041abd5821a590ade02aa6dc54e1d98'
SUSTAIN_PRIMARY = ('Runner transfer at .3 minus .6 on both 3e-6 Sweep endpoints. '
                   'Require paired 95% lower >0, both grids positive, at least two of Medium, Guarded '
                   'and Past improve and no caps. Rate interaction secondary. Hard diagnostic only.')


def run(play=False, *, sustain=False):
    if sustain:
        root, source_hash, endpoint, update = SUSTAIN_ROOT, SUSTAIN_INPUT, SUSTAIN_PRIMARY, 0
    else:
        root, source_hash, endpoint, update = ROOT, MID, PRIMARY, 120
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and root.absolute() == root.resolve(),
            'Expected isolated CPU study')
    field = cp.study(sustain=sustain, sweep=not sustain)
    ref = field.reference()
    source = regular(field.root/f'through-{update}.json')
    require(digest(source) == source_hash, 'Changed baseline assessment')
    mid = json.loads(source.read_bytes())
    require(mid['reference'] == ref, 'Different CPU scorer')
    if sustain:
        origins = regular(field.plan.TARGET/'origins.json').read_bytes()
        parents = field.plan.parents.decode(origins, field.rule.PARENTS)
        for job, lanes in parents.items():
            for i, lane in enumerate(field.rule.LANES):
                row = lanes[lane]
                require(row['update'] == 240 and row['job'] == 'sweep-'+job[-1] and row['lane'] == i
                        and row['rate'] == field.rule.rate(job, i)
                        and row['checkpoint'] == mid['panels'][job][lane+'-0']['sha'], 'Wrong Sweep endpoint')
    stage = play and not os.path.lexists(root)
    plan = dict(primary=endpoint, source=source_hash, reference=ref, temperature=.3, jobs={})
    for name in field.rule.SEEDS:
        points = {}
        for lane in field.rule.LANES:
            for age in sorted({0, update}):
                sha = mid['panels'][name][f'{lane}-{age}']['sha']
                points[name, lane, age] = regular(field.root/'weights'/(sha+'.pt')), sha
        controls, rows = cp.grid(name, points, ref, False, field)
        require(mid['controls'][name] == controls, 'Changed reference set')
        check_cache(field.root/name/'controls/dev', root/name/'controls/dev', controls, stage)
        plan['jobs'][name] = dict(controls=controls, points={k: rows[k, update]['sha'] for k in field.rule.LANES})
    raw = json.dumps(plan, sort_keys=True, allow_nan=False).encode()
    if stage:
        with (root/'plan.json').open('xb') as f:
            f.write(raw)
    require(regular(root/'plan.json').read_bytes() == raw, 'Changed preregistration')

    def grid(name):
        job = plan['jobs'][name]
        elapsed = {}
        for lane in field.rule.LANES:
            sha = job['points'][lane]
            path = regular(field.root/'weights'/(sha+'.pt'))
            output = root/name/lane
            require(output.resolve() == output.absolute() and digest(path) == sha, 'Changed input')
            if play:
                print('Playing', name, lane, file=sys.stderr, flush=True)
                cold(output, name, lane, path, root/name/'controls', field)
            change, spec, start, rows, _ = matched_panels(output, field.root/name/f'{lane}-{update}')
            require(change == 'temperature' and spec == dict(start, temperature=.3)
                    and start['temperature'] == .6 and spec['controls'] == job['controls']
                    and spec['reference'] == ref and digest(path) == sha == spec['checkpoint']
                    and len(rows) == 144 and json.loads(regular(output/'report.json').read_bytes())['settings'] == spec,
                    'Changed play settings')
            elapsed[lane] = timings(output, True, job['controls'])
            if play:
                print('Checked', name, lane, elapsed[lane], file=sys.stderr, flush=True)
        check_cache(field.root/name/'controls/dev', root/name/'controls/dev', job['controls'], False)
        return elapsed

    with ThreadPoolExecutor(max_workers=2) as pool:
        results = dict(zip(plan['jobs'], pool.map(grid, plan['jobs']), strict=True))
    require(field.reference() == ref and digest(source) == source_hash and regular(root/'plan.json').read_bytes() == raw,
            'Changed experiment')
    return results


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--sustain', action='store_true')
    cli.add_argument('--play', action='store_true')
    print(json.dumps(run(**vars(cli.parse_args())), allow_nan=False))
