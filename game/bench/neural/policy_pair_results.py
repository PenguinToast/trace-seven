"""Verify both E440 Windows CPU development runs without loading any model.

From game/: python -B bench/neural/policy_pair_results.py .neural/duo-e440 [--json]
Use --smoke only for the two-opening CPU rehearsal in .neural/analysis-e440.
"""
import argparse
import json
import math
from pathlib import Path, PureWindowsPath
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import heads_replicates as heads
import policy_pair_worker as worker
from scorecard import FINAL, SIDES, evaluate, load


WORKER = 'c4314b8fba2c843112c8acc508f35eb5791fc8a60cc076143dd4a48f9ae96e9d'
# The Windows frozen tree walks the reference files in Windows path order.
REFERENCE = '56f000cd3de6936f55d045c5de539619cc15fd755aec60f6a1fbcf6cc566300b'
MANIFESTS = {
    'pair-a': '8efe8f43ae0e0b9f74c4434a0d60da85357cfcd225c63c15adb5572dc130abd3',
    'pair-b': '4393a1618c6a79f044d3ec2971e2eca85da7e72c244d7ac7a516fdfac90dd1a4',
}


def read(path):
    return json.loads(path.read_bytes())


def command(name, sha):
    bundle = worker.MODELS/name
    past = Path('.neural/long-d/horizon-past.pt')
    return ['-B', '-u', 'policy_pair_worker.py', '.neural/bounded-ab-source/bench/neural/native_trial.py',
            '.neural/'+name, '--bundle', bundle.as_posix(), '--past', past.as_posix(),
            '--manifest', sha, '--cpu-dev']


def prepare(root):
    """Create an isolated, reproducible worker directory. Do not start games."""
    import curve_plan
    import dual_queue
    from index_replicates import fingerprint
    from segment_plan import members, read_plan

    require(root.parent == Path('.neural') and root.resolve() == root.absolute(), 'Use a new local workspace')
    frozen = curve_plan.TARGET
    plan, groups, files = read_plan(frozen)
    require(fingerprint([plan, groups, files]) == curve_plan.PLAN and dual_queue.plan(frozen)[1] == curve_plan.LAUNCH,
            'Changed E398 evaluation package')
    script = Path(__file__).with_name('policy_pair_worker.py').read_bytes().replace(b'\r\n', b'\n')
    require(heads.digest(script) == WORKER, 'Changed inference worker')
    root.mkdir()
    past = '.neural/long-d/horizon-past.pt'
    omit = {k for k in files if k != past and not k.startswith(worker.SOURCE.as_posix()+'/')}
    members(frozen, plan, files, overlay=root, replace=omit)
    require(worker.source_hash(root/worker.SOURCE) == worker.FROZEN and worker.digest(root/past) == worker.PAST,
            'Changed frozen source or Past')
    (root/'policy_pair_worker.py').write_bytes(script)
    launch = {}
    for name, sha in MANIFESTS.items():
        bundle = worker.MODELS/name
        (root/bundle).mkdir(parents=True)
        manifest = (bundle/'manifest.json').read_bytes()
        require(heads.digest(manifest) == sha, 'Changed exported manifest')
        job = worker.plan(name, json.loads(manifest), sha, False, cpu_dev=True)
        (root/bundle/'manifest.json').write_bytes(manifest)
        for arm, pin in job['digests'].items():
            data = (bundle/(arm+'.pt')).read_bytes()
            require(heads.digest(data) == pin, 'Changed exported candidate')
            (root/bundle/(arm+'.pt')).write_bytes(data)
        launch[name] = command(name, sha)
    (root/'start.json').write_text(json.dumps(launch))
    return launch


def inputs(root, smoke):
    past = Path('.neural/long-d/horizon-past.pt')
    require(worker.digest(root/'policy_pair_worker.py') == WORKER and worker.digest(root/past) == worker.PAST
            and worker.source_hash(root/worker.SOURCE) == worker.FROZEN, 'Changed frozen worker, source or Past')
    jobs, launch = {}, {}
    for name, sha in MANIFESTS.items():
        bundle = worker.MODELS/name
        manifest = root/bundle/'manifest.json'
        require(worker.digest(manifest) == sha, 'Changed E440 export')
        job = worker.plan(name, read(manifest), sha, smoke, cpu_dev=not smoke)
        require(job == read(root/'.neural'/name/'queue.json')
                and all(worker.digest(root/bundle/(k+'.pt')) == d for k, d in job['digests'].items()),
                'Changed run or candidate')
        launch[name] = command(name, sha)
        jobs[name] = job
    require(smoke or read(root/'start.json') == launch, 'Changed CPU development launch')
    return jobs


def panel(root, job, arm, cache):
    pair, count, checkpoint = job['pair'], job['games'], job['digests'][arm]
    folder = root/'.neural'/pair/arm
    workers = 2 if job['smoke'] else 12
    candidate = str(PureWindowsPath(worker.MODELS)/pair/(arm+'.pt'))
    cache_path = str(PureWindowsPath('.neural')/(pair+'-controls'))
    args = ['--pool', 'dev', '--checkpoint', candidate, '--games', str(count), '--deals', job['deals'],
            '--workers', str(workers), '--parallel', str(count), '--baseline', 'hard', '--runtime', 'bun',
            '--groups', '1', '--control-cache', cache_path, '--temperature', '0.6', '--max-steps', '6000',
            '--sample', '--manual', '--binary', '--profile', '--headless', '--deterministic', '--compact']
    expected = dict(opponents=list(FINAL), common=args, checkpoint=checkpoint,
                    past=worker.PAST, profiles={'net': worker.PROFILE})
    require(read(folder/'plan.json') == expected, 'Panel command changed')
    rows = []
    for rival in ('guarded', 'past', 'medium', 'hard'):
        subset = [json.loads(line) for line in (folder/(rival+'.jsonl')).read_bytes().splitlines()]
        require(all(next((r[s] for s in SIDES if r[s] not in ('net', 'hard')), 'hard') == rival
                    for r in subset), 'Misfiled rival')
        key, ref = subset[0]['control_key'], subset[0]['control_reference']
        controls = [r['outcome'] for r in subset if 'net' not in (r['corp'], r['runner'])]
        require(cache.get(key) == dict(controls=controls, checksum=ref), 'Changed cached controls')
        log = [json.loads(line) for line in (folder/(rival+'.log')).read_bytes().splitlines()]
        receipt, = [r for r in log if 'control_cache_hits' in r]
        cold = arm == job['order'][0]
        n = count if rival == 'hard' else 2*count
        require(log[0] == dict(device='cpu', parameters=2610307, prints=613, prior_choices=0)
                and receipt == dict(control_cache_hits=0 if cold else n, control_games=n,
                                    challenger_games=2*count, control_reference=ref)
                and [r['arena']['games'] for r in log if 'arena' in r] == ([n] if cold else [])+[2*count],
                'Unexpected device, candidate count or control cache hits')
        rows.extend(subset)
    settings, deals, opponents = load(rows, 0, count, False)
    require(settings.pop('checkpoint') == checkpoint and settings.pop('profiles') == {'net': worker.PROFILE}
            and settings == dict(reference=REFERENCE, version=2, search=0, pool='dev', deals=job['deals'], seed=17,
                                 sample=True, manual=True, selective=False, refinement=None, max_steps=6000,
                                 routes=False, runtime='bun', groups=1, binary=True, temperature=.6, deterministic=True,
                                 workers=workers, parallel=count, split_controls=True, headless=True, past=worker.PAST,
                                 start=0, games=count, controls=settings['controls'])
            and set(opponents) == set(FINAL) and not any(d.capped for d in deals)
            and len({d.families for d in deals}) == count
            and (job['smoke'] or all(len({d.families[i] for d in deals}) == 12 for i in (0, 1)))
            and evaluate(rows, games=count, details=True) == read(folder/'report.json'), 'Panel mismatch')
    return settings, deals


def report(root, smoke=False):
    controls, repeats = set(), []
    for name, job in inputs(root, smoke).items():
        cache = {p.stem: read(p) for p in (root/'.neural'/(name+'-controls')/'dev').glob('*.json')}
        require(len(cache) == 4, 'Wrong control population')
        panels = {arm: panel(root, job, arm, cache) for arm in job['order']}
        refs = panels['first'][0]['controls']
        require(len(set(refs.values())) == 4 and not controls.intersection(refs.values()), 'Repeated controls')
        controls.update(refs.values())
        study = read(root/'.neural'/name/'study.json')
        rows = worker.contrasts(panels)
        require(study['rows'] == rows and list(study['seconds']) == job['order']
                and all(math.isfinite(t) and t > 0 for t in study['seconds'].values()), 'Changed study output')
        # Independent scorecard check of the two parent comparisons.
        for parent in ('first', 'second'):
            for diff in heads.compare(panels[parent], panels['mean'], field=True):
                if diff['opponent'] == 'transfer':
                    continue
                row, = [r for r in rows if r['seat'] == diff['seat'] and r['opponent'] == diff['opponent']]
                require((diff['before'], diff['after']) == (row['wins'][parent], row['wins']['mean'])
                        and abs(row['mean_minus'][parent]['pp']-100*diff['delta']) < 1e-9, 'Parent contrast changed')
        repeats.append(dict(job, controls=refs, rows=rows, seconds=study['seconds']))
    return dict(repeats=repeats, note='Each pair has its own opening grid. No pooled interval.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    flags = parser.add_mutually_exclusive_group()
    flags.add_argument('--smoke', action='store_true')
    flags.add_argument('--prepare', action='store_true', help='Stage models and emit CPU commands only')
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    if args.prepare:
        print(json.dumps(prepare(args.directory), indent=2))
        sys.exit(0)
    result = report(args.directory, args.smoke)
    if args.json:
        print(json.dumps(result, indent=2, allow_nan=False))
    else:
        print('Pair     Seat    Rival           Games   First Second Mean    Gain vs parent average [95% pp]')
        for pair in result['repeats']:
            for r in pair['rows']:
                scores = ' '.join(f"{r['wins'][k]:5}" for k in worker.ARMS)
                d = r['mean_minus']['parents']
                lo, hi = d['paired95_pp']
                print(f"{pair['pair']:8} {r['seat']:7} {r['opponent']:15} {r['games']:5}  {scores}    "
                      f"{d['pp']:+.2f} [{lo:+.2f}, {hi:+.2f}]")
