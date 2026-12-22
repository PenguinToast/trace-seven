"""CPU development panels for the four continuing policies.

Run with the pinned Bun on PATH and CUDA disabled. Recreate the evaluator
once with --stage. Use --relay for E859, --stride for E900, --credit for E991,
--cache for E1027, --sweep for E1100, --sustain for E1148, --grow for E1201,
--reach for E1239, --ascent for E1268, --summit for E1293, --traverse for E1343, --advance for E1442 or --voyage for E1505.
All subsequent courses reuse the E859 scorer and Past.
Each course has two fresh grids with independent control caches. Each
grid scores six checkpoints on 144 openings, both seats and four opponents.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from types import ModuleType
from typing import Callable
from contextlib import contextmanager
from hashlib import file_digest
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import digest, regular
import circuit_plan as plan
from circuit_rule import LANES, MID, ROUNDS, SEEDS, require
import frontier_plan as prior
from index_replicates import fingerprint
from segment_plan import control_reference, members, read_plan


FIELD = Path('.neural/circuit-field-e851')
SOURCE = '.neural/bounded-ab-source'
FROZEN = FIELD/SOURCE
AGES = (0, MID, ROUNDS)


def reference(stage=False):
    jobs, lanes, files = read_plan(prior.TARGET)
    require(fingerprint([jobs, lanes, files]) == prior.PLAN and files[plan.PAST] == plan.PAST_SHA,
            'Changed E849 panel package')
    active = {k: v for k, v in files.items() if k.startswith(SOURCE+'/') or k == plan.PAST}
    if stage:
        require(not FIELD.exists(), 'Already staged')
        with TemporaryDirectory(dir=FIELD.parent.resolve()) as tmp:
            dest = Path(tmp)/FIELD.name
            members(prior.TARGET, jobs, files, overlay=dest, replace=set(files)-set(active))
            dest.rename(FIELD)
    require(FIELD.resolve(strict=True) == FIELD.absolute()
            and {p.relative_to(FIELD).as_posix(): digest(p) for p in FROZEN.rglob('*') if p.is_file()}
                == {k: v for k, v in active.items() if k != plan.PAST}
            and digest(FIELD/plan.PAST) == plan.PAST_SHA
            and control_reference(FROZEN, 'controls.py') == prior.REFERENCE, 'Changed frozen controls')
    # Windows pathlib glob ordering can differ from Linux. Also read back
    # the native fingerprint used by the frozen CPU runner itself.
    probe = ("import sys;sys.path.insert(0,'bench/neural');import controls,torch;"
             "assert not torch.cuda.is_available();print(controls.reference_hash())")
    return subprocess.check_output([sys.executable, '-IB', '-c', probe], cwd=FROZEN, text=True).strip()


@dataclass(frozen=True)
class Field:
    root: Path
    plan: ModuleType
    results: ModuleType
    rule: ModuleType
    reference: Callable
    receipt: str
    scorer: Path | None = None
    initial_weights: Path | None = None

    @property
    def source(self):
        return self.scorer or self.root


def study(relay=False, *, stride=False, credit=False, cache=False, sweep=False, sustain=False, grow=False,
          reach=False, ascent=False, summit=False, traverse=False, advance=False, voyage=False):
    require(sum((relay, stride, credit, cache, sweep, sustain, grow, reach, ascent, summit, traverse, advance, voyage)) <= 1,
            'Expected a single course')
    if stride or credit or cache or sweep or sustain or grow or reach or ascent or summit or traverse or advance or voyage:
        if voyage:
            import voyage_plan as course
            import voyage_results as results
            import voyage_rule as rule
            name, number = 'voyage', 'e1505'
            require(course.TARGET == Path('.neural/cloud-voyage-e1505')
                    and tuple(course.SEEDS.items()) == tuple(rule.SEEDS.items())
                    and rule.TREATMENT == {'voyage-a': 1, 'voyage-b': 0}, 'Unexpected Voyage assignment')
        elif advance:
            import advance_plan as course
            import advance_results as results
            import advance_rule as rule
            name, number = 'advance', 'e1442'
            require(course.TARGET == Path('.neural/cloud-advance-e1442')
                    and tuple(course.SEEDS.items()) == tuple(rule.SEEDS.items())
                    and rule.TREATMENT == {'advance-a': 1, 'advance-b': 0}, 'Unexpected Advance assignment')
        elif traverse:
            import traverse_plan as course
            import traverse_results as results
            import traverse_rule as rule
            name, number = 'traverse', 'e1343'
            require(course.TARGET == Path('.neural/cloud-traverse-e1343')
                    and tuple(course.SEEDS.items()) == tuple(rule.SEEDS.items())
                    and rule.TREATMENT == {'traverse-a': 1, 'traverse-b': 0}, 'Unexpected Traverse assignment')
        elif summit:
            import summit_plan as course
            import summit_results as results
            import summit_rule as rule
            name, number = 'summit', 'e1293'
            require(course.TARGET == Path('.neural/cloud-summit-e1293')
                    and tuple(course.SEEDS.items()) == tuple(rule.SEEDS.items())
                    and rule.TREATMENT == {'summit-a': 1, 'summit-b': 0}, 'Unexpected Summit assignment')
        elif ascent:
            import ascent_plan as course
            import ascent_results as results
            import ascent_rule as rule
            name, number = 'ascent', 'e1268'
            require(course.TARGET == Path('.neural/cloud-ascent-e1268')
                    and tuple(course.SEEDS.items()) == tuple(rule.SEEDS.items())
                    and rule.TREATMENT == {'ascent-a': 1, 'ascent-b': 0}, 'Unexpected Ascent assignment')
        elif reach:
            import reach_plan as course
            import reach_results as results
            import reach_rule as rule
            name, number = 'reach', 'e1239'
        elif grow:
            import grow_plan as course
            import grow_results as results
            import grow_rule as rule
            name, number = 'grow', 'e1201'
        elif sustain:
            import sustain_plan as course
            import sustain_results as results
            import sustain_rule as rule
            name, number = 'sustain', 'e1148'
        elif sweep:
            import sweep_plan as course
            import sweep_results as results
            import sweep_rule as rule
            name, number = 'sweep', 'e1100'
        elif cache:
            import cache_plan as course
            import cache_results as results
            import cache_rule as rule
            name, number = 'cache', 'e1027'
        elif credit:
            import credit_live_plan as course
            import credit_results as results
            import credit_rule as rule
            name, number = 'credit', 'e991'
        else:
            import stride_plan as course
            import stride_results as results
            import stride_rule as rule
            name, number = 'stride', 'e900'
        prior = study(relay=True)
        root = Path(f'.neural/{name}-field-{number}')
        require((rule.LANES, rule.MID, rule.ROUNDS, course.PAST, course.PAST_SHA, course.REFERENCE) ==
                (LANES, MID, ROUNDS, prior.plan.PAST, prior.plan.PAST_SHA, prior.plan.REFERENCE)
                and tuple(rule.SEEDS) == (name+'-a', name+'-b')
                and prior.rule.SEEDS.keys().isdisjoint(rule.SEEDS), 'Unexpected scoring field')

        def reference_for_course(stage=False):
            key = prior.reference()
            if stage:
                require(root.resolve() == root.absolute(), 'Unexpected scoring path')
                root.mkdir()
            require(root.is_dir() and root.resolve(strict=True) == root.absolute(), 'Missing scoring field')
            return key

        # Use the verified ordinary weights once across fields. Controls
        # and new scores still belong to this course's own deals.
        shared = study(traverse=True).root/'weights' if advance else None
        if voyage:
            shared = study(advance=True).root/'weights'
        return Field(root, course, results, rule, reference_for_course, name+'.verified.json', prior.source,
                     initial_weights=shared)
    if relay:
        import relay_plan
        import relay_reference
        import relay_results
        import relay_rule
        require((relay_rule.LANES, relay_rule.MID, relay_rule.ROUNDS, relay_plan.PAST_SHA)
                == (LANES, MID, ROUNDS, plan.PAST_SHA), 'Incompatible development course')
        return Field(relay_reference.FIELD, relay_plan, relay_results, relay_rule,
                     relay_reference.reference, 'relay.verified.json')
    import circuit_results
    import circuit_rule
    return Field(FIELD, plan, circuit_results, circuit_rule, reference, 'circuit.verified.json')


def pin(path, raw, expected):
    from hashlib import sha256
    require(sha256(raw).hexdigest() == expected, 'Changed checkpoint')
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as f:
            f.write(raw)
    require(digest(path) == expected, 'Changed existing checkpoint')
    return path


@contextmanager
def generations(attempt, through, field=None):
    """Keep a private copy while validating the midpoint and extracting its two weights per GPU."""
    field = field or study()
    seeds = field.rule.SEEDS
    if through != MID:
        # The starts are sealed inputs. The endpoints require the two terminal receipts.
        yield attempt
        return
    with TemporaryDirectory(dir=field.root.resolve(strict=True)) as tmp:
        frozen = Path(tmp)
        for name in seeds:
            path = regular(attempt/(name+'.tar.gz'))
            require(0 < path.stat().st_size <= 768 << 20, 'Oversized circuit generation')
            shutil.copyfile(path, frozen/path.name)
        # A publication may be between replacing the file and appending the receipt.
        # Only wait for the exact digests we copied. Never accept a later file in their place.
        import time
        wanted = {name: digest(frozen/(name+'.tar.gz')) for name in seeds}
        for delay in (0, 1, 2, 4, 8, 15):
            if delay:
                time.sleep(delay)
            journal = regular(attempt/'campaign.log').read_text()
            found = set()
            for line in journal.splitlines():
                fields = line.split()
                if not fields or fields[0] not in wanted:
                    continue
                if fields[1:3] == ['backed', 'up']:
                    fields.pop(2)
                if len(fields) == 6 and fields[1] in ('backed', 'completed') and fields[4] == wanted[fields[0]]:
                    found.add(fields[0])
            if found == seeds.keys():
                (frozen/'campaign.log').write_text(journal)
                yield frozen
                return
        raise ValueError('Unpublished midpoint generation')


def weights(attempt, through, field):
    """Check physical bytes against the launch and published receipts, never unpickle here."""
    results = field.results
    require(attempt.parent.resolve(strict=True) == field.plan.TARGET.resolve(strict=True)
            and attempt.resolve(strict=True) == attempt.absolute(), 'Wrong development attempt')
    jobs, course, scripts = results._inputs(attempt)
    with generations(attempt, through, field) as snapshot:
        return extract(snapshot, through, jobs, course, scripts, field)


def extract(attempt, through, jobs, course, scripts, field):
    results = field.results
    import published_window
    points = {(name, lane, 0): (path, course.parents[name][lane]['checkpoint'])
              for name, lane, path in field.plan.paths()}
    published = {}
    terminal = results.report(attempt) if through == ROUNDS else None
    if through:
        for i, job in enumerate(jobs):
            name = job['name']
            data, manifest, sha = published_window.read(attempt, job)
            published[name] = sha
            if terminal:
                require(terminal['devices'][i]['archive'] == sha, 'Changed development terminal')
            else:
                results._review(data, manifest, job, course, scripts)
            require(manifest['count'] >= through*2, 'Both learners must finish the requested updates')
            for age in AGES[1:]:
                if age > through:
                    continue
                for lane in LANES:
                    stem = f'{lane}/{age-1:04d}'
                    wanted = json.loads(data[stem+'.ready.json'])['files']['.pt']
                    points[name, lane, age] = (f'.neural/{name}/{stem}.pt', wanted)
            del data
    require(len({p[1] for p in points.values()} | {plan.PAST_SHA}) == len(points)+1,
            'Repeated endpoint or evaluation rival')
    sources = {field.plan.TARGET/'inputs.tar.gz': read_plan(field.plan.TARGET)[0]['inputs']}
    if through:
        for job in jobs:
            path = attempt/(job['name']+'.tar.gz')
            sources[path] = published[job['name']]
    output = {}
    for path, checksum in sources.items():
        paths = {key: point for point, (key, _) in points.items()
                 if (point[2] == 0 if path.parent == field.plan.TARGET else
                     point[2] > 0 and path.name == point[0]+'.tar.gz')}
        with regular(path).open('rb') as src:
            require(file_digest(src, 'sha256').hexdigest() == checksum, 'Published generation changed')
            src.seek(0)
            with tarfile.open(fileobj=src, mode='r|gz') as tar:
                for m in tar:
                    if m.name not in paths:
                        continue
                    point = paths[m.name]
                    require(m.isfile() and 0 < m.size <= 64 << 20 and point not in output, 'Bad weight member')
                    sha = points[point][1]
                    raw = tar.extractfile(m).read()
                    if point[2] == 0 and field.initial_weights is not None:
                        from hashlib import sha256
                        verified = regular(field.initial_weights/(sha+'.pt'))
                        require(sha256(raw).hexdigest() == digest(verified) == sha, 'Changed shared start')
                    else:
                        verified = pin(field.root/'weights'/(sha+'.pt'), raw, sha)
                    output[point] = (verified, sha)
    require(output.keys() == points.keys(), 'Weight missing from physical archive')
    hours = terminal['pooled']['gpu_seconds']/14400 if terminal and terminal['pooled'] else None
    return output, hours


def place_scorer(mask):
    """Restrict this new CPU scorer and the children it will start, never a live job."""
    import ctypes
    import os
    if sys.platform != 'win32' or os.environ.get('CUDA_VISIBLE_DEVICES') != '-1':
        raise ValueError('CPU placement requires Windows and CUDA_VISIBLE_DEVICES=-1')
    api = ctypes.WinDLL('kernel32', use_last_error=True)
    handle = ctypes.c_void_p(-1)
    process, system = ctypes.c_size_t(), ctypes.c_size_t()

    def current():
        if not api.GetProcessAffinityMask(handle, ctypes.byref(process), ctypes.byref(system)):
            raise ctypes.WinError(ctypes.get_last_error())
        return process.value

    before = current()
    if mask <= 0 or (mask & before) != mask:
        raise ValueError('Unavailable CPUs')
    if not api.SetProcessAffinityMask(handle, ctypes.c_size_t(mask)):
        raise ctypes.WinError(ctypes.get_last_error())
    if current() != mask:
        raise RuntimeError('Unexpected scorer CPU mask')
    return dict(pid=os.getpid(), original=before, mask=mask)


def command(folder, checkpoint, name, cache, games=144, *, field=None):
    field = field or study()
    return [sys.executable, '-IB', 'bench/neural/panel.py', str(folder.resolve()),
            '--checkpoint', str(checkpoint.resolve()), '--past', str((field.source/field.plan.PAST).resolve()),
            '--control-cache', str(cache.resolve()), '--games', str(games), '--parallel', str(games),
            '--workers', str(min(games, 6)), '--runtime', 'bun', '--deals', name+'-dev',
            '--temperature', '.6', '--manual', '--sample', '--deterministic', '--binary',
            '--headless', '--profile', '--compact']


def play(folder, name, path, cache, field):
    if (folder/'report.json').is_file():
        return
    require(not folder.exists(), 'Partial panel at '+str(folder))
    folder.parent.mkdir(exist_ok=True, parents=True)
    with folder.with_suffix('.log').open('xb') as out:
        status = subprocess.run(command(folder, path, name, cache, field=field), cwd=field.source/SOURCE,
                                stdout=out, stderr=subprocess.STDOUT)
    require(status.returncode in (0, 1) and (folder/'report.json').is_file(),
            'Incomplete CPU panel at '+str(folder))


def grid(name, points, ref, evaluate, field):
    from choice_temperature import timings
    from curve import matched_panels
    from scorecard import FINAL, load, read_rows

    parent = field.root/name
    baseline = parent/'lane0-0'
    cache = parent/'controls'
    require(name in field.rule.SEEDS and cache.resolve() == cache.absolute(),
            'Unexpected grid or shared control path')
    if evaluate and not (baseline/'report.json').is_file():
        require(not cache.exists() or not any(cache.iterdir()), 'Expected a cold development grid')
    output = {}
    controls = None
    for age in AGES:
        for lane in LANES:
            if (name, lane, age) not in points:
                continue
            path, sha = points[name, lane, age]
            require(digest(path) == sha, 'Checkpoint changed')
            folder = parent/f'{lane}-{age}'
            if evaluate:
                play(folder, name, path, cache, field)
            require(digest(path) == sha, 'Checkpoint changed during evaluation')
            if folder == baseline:
                rows = read_rows([folder/(r+'.jsonl') for r in FINAL])
                spec, games, opponents = load(rows, 0, 144, False)
                controls = spec['controls']
                require(set(opponents) == set(controls) == set(FINAL)
                        and len(set(controls.values()) - {None}) == 4, 'Wrong control panel')
            else:
                diff, spec, start, games, _ = matched_panels(folder, baseline)
                require(diff == 'checkpoint' and spec == dict(start, checkpoint=sha),
                        'Changed opponents, deals or controls')
            expected = dict(checkpoint=sha, reference=ref, version=2, search=0, pool='dev',
                            deals=name+'-dev', seed=17, sample=True, manual=True, selective=False,
                            refinement=None, max_steps=6000, routes=False, runtime='bun', groups=1,
                            binary=True, temperature=.6, deterministic=True, workers=6, parallel=144,
                            split_controls=True, headless=True, profiles={'net': 'manual-compact-9-pass'},
                            past=plan.PAST_SHA, start=0, games=144, controls=controls)
            require(expected == spec == json.loads((folder/'report.json').read_bytes())['settings']
                    and len(games) == len({g.families for g in games}) == 144, 'Changed development field')
            elapsed = timings(folder, folder != baseline, controls)
            output[lane, age] = dict(sha=sha, seconds=elapsed, games=games)
            if evaluate:
                print(name, lane, age, 'checked', round(elapsed, 1), file=sys.stderr, flush=True)
    return controls, output


def run(attempt, through, evaluate, field=None):
    import circuit_growth
    field = field or study()
    seeds = field.rule.SEEDS
    ref = field.reference()
    points, hours = weights(attempt, through, field)
    with ThreadPoolExecutor(max_workers=2) as pool:
        groups = {name: pool.submit(grid, name, points, ref, evaluate, field) for name in seeds}
        caches, rows = {}, {}
        for name, future in groups.items():
            caches[name], rows[name] = future.result()
    require(len({v for c in caches.values() for v in c.values()}) == 8,
            'Different grids must not share references')
    panels = {job: {f'{lane}-{age}': dict(sha=r['sha'], seconds=r['seconds'])
                    for (lane, age), r in group.items()} for job, group in rows.items()}
    ages = [age for age in AGES if age <= through]
    return dict(reference=ref, linux_reference=field.plan.REFERENCE, controls=caches, panels=panels,
                mean_gpu_hours_per_learner=hours, growth=circuit_growth.report(rows, ages, hours, rule=field.rule),
                note='Fresh development grids only. Each rate has two different parents. '
                     'Intervals condition on those learners and cluster opponents and both rates by opening. '
                     'The paired change in gains does not isolate the effect of the learning rate.')


class TrainingInterrupted(RuntimeError):
    """An exited worker has no subsequent publication yet."""


def ready(lines, through, seeds=SEEDS):
    """Observe only published generations. The actual reader authenticates them before use."""
    required = max(1, 2*through)
    found, failed = set(), set()
    for line in lines:
        fields = line.split()
        if not fields:
            continue
        if fields[:2] == ['worker', 'exit'] and len(fields) >= 4 and fields[2] in seeds and fields[3] != '0':
            failed.add(fields[2])
            found.discard(fields[2])
        if fields[0] not in seeds:
            continue
        if fields[1:3] == ['backed', 'up']:
            record = fields[3:]
        elif fields[1:2] == ['completed']:
            record = fields[2:]
        else:
            continue
        # A partial last line can be visible while the uploader appends it.
        if len(record) >= 4:
            failed.discard(fields[0])
            if required <= int(record[1]) <= 2*ROUNDS or fields[1] == 'completed' and record[1] == '0':
                found.add(fields[0])
    if failed:
        raise TrainingInterrupted('Training interrupted, resume evaluation after worker recovery')
    return found == seeds.keys()


def follow(attempt, field):
    """Keep the desktop CPU scorer independent of the two training GPUs and their uploader."""
    import time
    from async_snapshot import _claim
    from peer_follow import save
    require(attempt.parent.resolve(strict=True) == field.plan.TARGET.resolve(strict=True)
            and attempt.resolve(strict=True) == attempt.absolute() and field.root.is_dir(),
            'Expected a staged field and its training attempt')
    with _claim(field.root):
        for age in AGES:
            journal = attempt/'campaign.log'
            # Age zero reads only the sealed input archive. It can run while
            # the trainers are still committed to an earlier experiment.
            while age and (not journal.is_file()
                           or not ready(regular(journal).read_text().splitlines(), age, field.rule.SEEDS)
                           or (age == ROUNDS and not (attempt/field.receipt).is_file())):
                time.sleep(30)
            print('Scoring through update', age, flush=True)
            value = run(attempt, age, True, field)
            target = field.root/f'through-{age}.json'
            save(target, value, exclusive=True)
            require(json.loads(regular(target).read_bytes()) == json.loads(json.dumps(value, allow_nan=False)),
                    'Changed panel readback')
            print('Verified both seats through update', age, flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    cli.add_argument('--through', type=int, choices=AGES, default=ROUNDS)
    course = cli.add_mutually_exclusive_group()
    course.add_argument('--relay', action='store_true', help='Use E859 sources, receipts and fresh deals')
    course.add_argument('--stride', action='store_true', help='Use E900 receipts and fresh deals')
    course.add_argument('--sweep', action='store_true', help='Use E1100 receipts and fresh deals')
    course.add_argument('--reach', action='store_true', help='Use E1239 receipts and fresh deals')
    course.add_argument('--summit', action='store_true', help='Use E1293 receipts and fresh deals')
    course.add_argument('--voyage', action='store_true', help='Use E1505 receipts and fresh deals')
    course.add_argument('--advance', action='store_true', help='Use E1442 receipts and fresh deals')
    course.add_argument('--traverse', action='store_true', help='Use E1343 receipts and fresh deals')
    course.add_argument('--ascent', action='store_true', help='Use E1268 receipts and fresh deals')
    course.add_argument('--grow', action='store_true', help='Use E1201 receipts and fresh deals')
    course.add_argument('--sustain', action='store_true', help='Use E1148 receipts and fresh deals')
    course.add_argument('--cache', action='store_true', help='Use E1027 receipts and fresh deals')
    course.add_argument('--credit', action='store_true', help='Use E991 receipts and fresh deals')
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument('--stage', action='store_true')
    mode.add_argument('--play', action='store_true')
    mode.add_argument('--follow', action='store_true', help='Score each milestone when both GPUs publish')
    cli.add_argument('--cpu-mask', type=lambda v: int(v, 0),
                     help='Limit new Windows play/follow processes to these available logical CPUs')
    args = cli.parse_args()
    if args.cpu_mask is not None:
        if args.attempt is None or not (args.play or args.follow):
            cli.error('--cpu-mask requires an attempt and --play or --follow')
        print(json.dumps(place_scorer(args.cpu_mask)), file=sys.stderr, flush=True)
    selected = study(args.relay, stride=args.stride, credit=args.credit, cache=args.cache,
                     sweep=args.sweep, sustain=args.sustain, grow=args.grow, reach=args.reach,
                     ascent=args.ascent, summit=args.summit, traverse=args.traverse, advance=args.advance, voyage=args.voyage)
    if args.stage:
        print(selected.reference(stage=True))
    elif args.attempt is None:
        cli.error('Supply the matching training attempt')
    elif args.follow:
        if args.through != ROUNDS:
            cli.error('--follow covers the whole course')
        follow(args.attempt, selected)
    else:
        print(json.dumps(run(args.attempt, args.through, args.play, selected), allow_nan=False))
