"""Compare quarter vs normal critic gradients on repeated development forks.

From game/ (append the B/C attempt directory once both are complete):
  python -B bench/neural/critic_replicates.py .neural/cloud-q/attempt-595e209df9724a969b6df651936faad0 [--json]
For Scratch-only B/C, use --scratch-only with both A and B/C attempts.
This requires complete Scratch evidence for all three seeds and skips Imitation.

Use local queue attempts with jobs.json, files.json and controller *.log completion
receipts in their parent directory. No files are extracted or models loaded.
The numeric training seed and both deal namespaces vary. Evaluation always
uses seed 17. Deal-clustered intervals condition on a single pair of policies.
"""
import argparse
from collections import defaultdict
from dataclasses import dataclass
from hashlib import sha256
import io
import json
import math
from pathlib import Path, PurePosixPath
import re
from statistics import fmean
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fork_curve import compare, critic_setting, read
from scale import assignments, schedule, stats


SEEDS = {'critic-a': 17, 'critic-b': 29, 'critic-c': 43}
LANES = {'scratch': ('long-f', 245760, 8192), 'imitation': ('long-e', 131072, 2048)}
BLOCK = 2048
ARMS = ('control', 'quarter')


@dataclass
class Member:
    """A read-only path for fork_curve. No archive path can access local files."""
    data: dict
    name: PurePosixPath

    def __truediv__(self, part):
        return Member(self.data, self.name / part)

    def with_suffix(self, ext):
        return Member(self.data, self.name.with_suffix(ext))

    def read_bytes(self):
        return self.data[str(self.name)]

    def read_text(self, encoding):
        return self.read_bytes().decode(encoding)

    def open(self, encoding):
        return io.StringIO(self.read_text(encoding))


def receipts(root):
    completed = defaultdict(set)
    for log in root.glob('*.log'):
        if log.is_file() and not log.is_symlink():
            with log.open(encoding='utf8', errors='replace') as lines:
                for line in lines:
                    match = re.fullmatch(r'(critic-[abc]-\S+) completed \d+ \d+ ([0-9a-f]{64}) [0-9.]+\s*', line)
                    if match:
                        completed[match[1]].add(match[2])
    return completed


def archive(folder, job, completed):
    name = job['name']
    path = folder / (name + '.tar.gz')
    if path.is_symlink() or not path.is_file() or path.stat().st_size > 192 * 1024**2:
        raise ValueError(f'Expected a regular critic archive for {name}')
    raw = path.read_bytes()
    digest = sha256(raw).hexdigest()
    if completed.get(name) != {digest}:
        raise ValueError(f'No unique matching local completion receipt for {name}')
    data, size = {}, 0
    report = f'reports/{name}.log'
    with tarfile.open(fileobj=io.BytesIO(raw), mode='r|gz') as tar:
        for m in tar:
            size += m.size
            if (not m.isfile() or m.issparse() or m.name in data or not 0 <= m.size <= 40 * 1024**2
                    or size > 200 * 1024**2 or len(data) >= 1000 or m.name != report and not (
                        any(m.name.startswith(out + '/') for out in job['outputs'])
                        and re.fullmatch(r'\.neural/(?:[\w-][.\w-]*/)*[\w-][.\w-]*\.(?:pt|jsonl?|log)', m.name))):
                raise ValueError(f'Unexpected archive member for {name}')
            if m.name == report or m.name.startswith(f'.neural/{name}/'):
                data[m.name] = tar.extractfile(m).read()
    if name.endswith('-paired'):
        return json.loads(data[report]), digest
    return Member(data, PurePosixPath('.neural') / name), digest


def protocol(fixed, seed, lane, files):
    parent, start, _ = LANES[lane]
    anchor = fixed['anchor']
    base = f'.neural/{parent}/'
    if (fixed['training'] != seed or fixed.get('training_seed', 17) != SEEDS[seed]
            or fixed['lane'] != lane or fixed['evaluation'] != 144 or fixed['games'] != 1024
            or fixed['groups'] != 1 or not fixed['deterministic']
            or fixed.get('imitation_lr_scale', 1.) != (2. if lane == 'imitation' else 1.)
            or anchor['games'] != start or anchor['parent'] != files[base + 'experiment.json']
            or anchor['models'][lane] != files[base + f'{lane}-{start:06d}.pt']
            or anchor['past'][lane] != files[base + f'{lane}-{start - BLOCK:06d}.pt']
            or fixed['rival'] != files['.neural/long-d/imitation-049152.pt']
            or fixed['imitation'] != files['.neural/study/imit-v2.pt']
            or fixed['runtime']['sha256'] != files['bun']):
        raise ValueError(f'Unexpected training seeds, schedule or inputs for {seed} {lane}')
    # Each frozen queue has its own absolute worker path. Check the Bun bytes
    # and version instead. The seed flag was introduced in scale.py after A.
    runtime = {k: v for k, v in fixed['runtime'].items() if k != 'executable'}
    common = {k: v for k, v in fixed.items() if k not in ('training', 'training_seed', 'source', 'runtime')}
    return dict(common, runtime=runtime)


def training(root, plan, lane, share):
    _, start, games = LANES[lane]
    fixed = plan['fixed']
    expected = list(schedule(start + games, BLOCK, 2. if lane == 'imitation' else 1.,
                             lane=lane, at=start, critic_share=share))[-(games // BLOCK):]
    if critic_setting(fixed) != share or plan['steps'] != expected:
        raise ValueError('Unexpected critic gradient or training plan')
    checkpoints = {start: fixed['anchor']['models'][lane], start - BLOCK: fixed['anchor']['past'][lane]}
    seconds, hashes = 0., []
    for step in expected:
        row = read(root / f"{lane}-{step['end']:06d}.json")
        lines = (root / row['log']).read_text(encoding='utf8').splitlines()
        metrics = stats(lines, gae=.8, critic_share=share)
        if (any(row.get(k) != v for k, v in metrics.items())
                or row['assignments'] != assignments(fixed, step)
                or row['past_sha256'] != checkpoints[step['past']] or row['past_sha256'] == fixed['rival']
                or not math.isfinite(row['seconds']) or row['seconds'] <= 0):
            raise ValueError('Training metrics, schedule or opponent mismatch')
        checkpoints[step['end']] = row['sha256']
        seconds += row['seconds']
        hashes.extend(row['assignments'])
    return dict(games=games, seconds=seconds, games_per_hour=games * 3600 / seconds,
                checkpoint=checkpoints[start + games]), hashes


def trial(folder, jobs, files, completed, lane, seed):
    names = [f'{seed}-{lane}-{suffix}' for suffix in (*ARMS, 'paired')]
    base, fork, report = [jobs[name] for name in names]
    source = base['args'][0].removesuffix('bench/neural/scale.py')
    scale = source + 'bench/neural/scale.py'
    command = [source + 'bench/neural/fork_curve.py', *('.neural/' + n for n in names[:2]),
               '--lane', lane, '--json']
    if (report['args'] != command or report['outputs'] or
            not re.fullmatch(r'\.neural/critic-[abc]-source/', source)):
        raise ValueError('Unexpected comparison script or arms')
    scripts = {k[len(source):]: v for k, v in files.items() if k.startswith(source) and k != scale}
    if 'bench/neural/fork_curve.py' not in scripts:
        raise ValueError('Missing frozen comparison code')
    for job in (base, fork):
        args = job['args']
        if (args[:2] != [scale, '.neural/' + job['name']] or args.count('--deals') != 1
                or args[args.index('--deals') + 1] != seed or args.count('--training-seed') > 1
                or (int(args[args.index('--training-seed') + 1]) if '--training-seed' in args else 17) != SEEDS[seed]):
            raise ValueError('Unexpected scale command or seed')
    (left, right, saved), digests = zip(*(archive(folder, jobs[n], completed) for n in names))
    plans = [read(r / 'experiment.json') for r in (left, right)]
    fixed = plans[0]['fixed']
    common = protocol(fixed, seed, lane, files)
    # Verifies checkpoint bytes, paired schedules and first rollout, identical
    # baseline panels and frozen controls. Recompute from games, not summary rates.
    calculated = compare(left, right, lane)
    if calculated != saved:
        raise ValueError('Recorded paired comparison differs from audited game outcomes')
    arms, schedules = zip(*(training(root, plan, lane, share)
                            for root, plan, share in zip((left, right), plans, (1., .25), strict=True)))
    if schedules[0] != schedules[1]:
        raise ValueError('Unmatched training assignments')
    pair = calculated['lanes'][lane]
    rows = [dict(seat=r['seat'], group=r['group'], games=r['games'], initial=r['initial'],
                 control=r['baseline'], quarter=r['fork'], pp=r['delta'] * 100,
                 paired95_pp=[x * 100 for x in r['paired95']]) for r in pair['rows']]
    return dict(seed=seed, lane=lane, training_seed=SEEDS[seed], evaluation_seed=17,
                start=calculated['start'], deals=calculated['deals'], parent=fixed['anchor']['models'][lane],
                rival=fixed['rival'], source=fixed['source'], scale=files[scale],
                archives=dict(zip(names, digests)), assignments=schedules[0], initial_rollout=pair['initial_rollout'],
                training=dict(zip(ARMS, arms)), rows=rows), dict(settings=common, scripts=scripts)


def spread(values):
    return dict(mean=fmean(values), low=min(values), high=max(values))


def summarize(repeats):
    """One observation per training pair. No pooling or across-seed CI."""
    if not repeats or len({r['seed'] for r in repeats}) != len(repeats):
        raise ValueError('Expected distinct training and development namespaces')
    unique = set()
    rows = defaultdict(list)
    for r in repeats:
        if r['initial_rollout'] in unique or unique.intersection(r['assignments']):
            raise ValueError('Repeats reused a training rollout or assignments')
        unique.update([r['initial_rollout'], *r['assignments']])
        for entry in r['rows']:
            rows[entry['seat'], entry['group']].append(entry['pp'])
    return dict(seeds=len(repeats), rows=[dict(seat=seat, group=group, pp=spread(values))
                                         for (seat, group), values in rows.items()],
                games_per_hour={arm: spread([r['training'][arm]['games_per_hour'] for r in repeats])
                                for arm in ARMS})


def study(folders, *, scratch_only=False):
    repeats = {lane: [] for lane in (('scratch',) if scratch_only else LANES)}
    protocols = {}
    sources = {}
    attempts = []
    for folder in folders:
        plan = read(folder.parent / 'jobs.json')['jobs']
        jobs = {j['name']: j for j in plan}
        seeds = sorted(s for s in SEEDS if any(name.startswith(s + '-') for name in jobs))
        if not seeds or len(jobs) != len(plan):
            raise ValueError('No critic jobs or duplicate job names')
        if scratch_only:
            for seed in seeds:
                for suffix in (*ARMS, 'paired'):
                    name = f'{seed}-scratch-{suffix}'
                    if name not in jobs:
                        raise ValueError(f'Missing Scratch job {name}')
        attempts.append((folder, jobs, seeds))
    if scratch_only and sorted(s for _, _, seeds in attempts for s in seeds) != sorted(SEEDS):
        raise ValueError('Scratch-only requires exactly one pair each for critic-a, critic-b and critic-c')
    for folder, jobs, seeds in attempts:
        completed = receipts(folder.parent)
        files = read(folder.parent / 'files.json')
        for seed in seeds:
            for lane in repeats:
                result, settings = trial(folder, jobs, files, completed, lane, seed)
                if protocols.setdefault(lane, settings) != settings:
                    raise ValueError(f'Changed source beyond scale.py, parent or schedule for {lane}')
                version = 'original' if seed == 'critic-a' else 'seeded'
                pair = result['source'], result['scale']
                if sources.setdefault(version, pair) != pair:
                    raise ValueError('Different source or seed implementation')
                repeats[lane].append(result)
    return {lane: dict(repeats=rows, summary=summarize(rows)) for lane, rows in repeats.items()}


def display(output):
    print('Quarter minus control in pp. 95% intervals pair deals within each seed. '
          'Training games/h includes curriculum and excludes evaluation.')
    for lane, study in output.items():
        for r in study['repeats']:
            print(f"{lane} {r['seed']}  training seed {r['training_seed']}  evaluation seed 17  "
                  f"parent {r['parent'][:12]}  schedules and first rollout matched {r['initial_rollout'][:12]}")
            print('  Training games/h  ' + '  '.join(f"{k} {v['games_per_hour']:,.0f}"
                                                       for k, v in r['training'].items()))
            print('  Seat    Opponent   Games Start Control Quarter  Change [95%]')
            for row in r['rows']:
                lo, hi = row['paired95_pp']
                print(f"  {row['seat']:7} {row['group']:9} {row['games']:6} {row['initial']:5}"
                      f" {row['control']:7} {row['quarter']:7}  {row['pp']:+.2f} [{lo:+.2f}, {hi:+.2f}]")
        if len(study['repeats']) > 1:
            print(f"{lane}  Equal-seed mean [range] across {len(study['repeats'])} repeats")
            for arm, speed in study['summary']['games_per_hour'].items():
                print(f"  {arm} games/h {speed['mean']:,.0f} [{speed['low']:,.0f}, {speed['high']:,.0f}]")
            for row in study['summary']['rows']:
                pp = row['pp']
                print(f"  {row['seat']:7} {row['group']:9} {pp['mean']:+.2f} [{pp['low']:+.2f}, {pp['high']:+.2f}]")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempts', type=Path, nargs='+')
    parser.add_argument('--scratch-only', action='store_true',
                        help='Verify all three Scratch pairs (A, B, C), omitting Imitation')
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    try:
        report = study(args.attempts, scratch_only=args.scratch_only)
    except (ValueError, OSError, KeyError, RuntimeError, IndexError, TypeError, tarfile.TarError) as exc:
        parser.error(str(exc))
    if args.json:
        print(json.dumps(report, allow_nan=False))
    else:
        display(report)
