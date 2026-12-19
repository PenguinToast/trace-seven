"""Measure first-pass Rust coverage on fresh full-pool deals under frozen policies."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from time import perf_counter

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import (ACCESS_PROFILE, CURRENT_PROFILE, CATALOG, CORP_PROFILE, HISTORY_PROFILE,
                   CHOICE_PROFILE, STRUCTURED_PROFILE, checkpoint_profile)
from native import SCRIPT, schedules
from native_trial import records, summary
from panel import digest
from scale import LANES, sources


def read(file):
    return json.loads(file.read_bytes())


def recovery_ids(file, spec):
    """Refuse missing first attempts or overlapping counts in a joint-recovery trial."""
    audit = read(file.with_suffix('.audit.json'))
    replayed, disputed = audit['replayed'], audit['disputed']
    n = spec['games']
    if (any(type(i) is not int or not 0 <= i < n for i in replayed + disputed)
            or replayed != sorted(set(replayed)) or len(disputed) != len(set(disputed))
            or not set(disputed) <= set(replayed)):
        raise ValueError('Invalid replacement IDs')
    stopped = sorted(set(replayed) - set(disputed))
    disputed = sorted(disputed)
    for kind, expected in [('retry', stopped), ('referee', disputed),
                           ('combined', replayed if stopped and disputed else [])]:
        subset = file.with_suffix(f'.{kind}.json')
        if not expected and not subset.exists():
            continue
        data = read(subset)
        if (not expected or data['ordinals'] != expected or data['seed'] != spec['seed']
                or data['games'] != len(expected) or data['pairs'] != [spec['pairs'][i] for i in expected]):
            raise ValueError('Recovery changed the scheduled deals')
    if disputed:
        detail = read(file.with_suffix('.disputes.json'))
        if set(detail) != set(map(str, disputed)) or any(
                detail[str(i)]['native']['i'] != i or detail[str(i)]['referee']['deal'] != i for i in disputed):
            raise ValueError('Incomplete dispute evidence')
    accepted = read(file.with_suffix('.choices.json'))
    if (len(accepted) != n or len(audit['checked']) != n or any(
            r['deal'] != i or not seq or len(seq) + r['passes'] != r['steps']
            for i, (seq, r) in enumerate(zip(accepted, audit['checked'], strict=True)))):
        raise ValueError('Incomplete accepted actions')
    original = None
    for ids, suffix in [(stopped, '.provisional.json'), (disputed, '.disputed.json')]:
        if ids:
            trace = read(file.with_suffix(suffix))
            if (len(trace) != n or original is not None and original != trace
                    or any(trace[i] != accepted[i] for i in range(n) if i not in replayed)):
                raise ValueError('Changed a direct game or lost original evidence')
            original = trace
    return dict(seed=spec['seed'], direct=n-len(replayed), stopped=stopped, disputed=disputed)


def result(folder, rounds, lane, elapsed, checkpoint_hash, plan_hash, profile):
    settings = read(folder / 'args.json')
    if (settings['checkpoint_sha256'] != checkpoint_hash or settings['workload_sha256'] != plan_hash
            or settings['profile'] != profile or settings['epochs'] != 0 or settings['reference']
            or not settings['joint_recovery'] or not settings['repair_mismatches']
            or any(folder.glob('*.pt')) or any('ppo' in r or r.get('epochs_s') for r in records(folder))):
        raise ValueError('Expected a frozen native rollout with joint recovery')
    structured = profile == STRUCTURED_PROFILE + '-pass'
    choices = profile == CHOICE_PROFILE + '-pass'
    current = profile == CURRENT_PROFILE + '-pass' or structured or choices
    stats = summary(folder, rounds, lane, elapsed, run_history=True,
                    corp_text=profile == CORP_PROFILE + '-pass',
                    access_links=profile == ACCESS_PROFILE + '-pass' or current,
                    current_links=current, structured_runs=structured, linked_choices=choices)
    detail = [recovery_ids(folder / f'{i:04d}.json', r) for i, r in enumerate(rounds)]
    return dict(**stats, direct=sum(r['direct'] for r in detail),
                stopped=stats['replayed']-stats['disputed'], rounds=detail)


def lanes(args):
    return ('scratch',) if getattr(args, 'scratch_only', False) else LANES


def profile_flags(profile):
    for name, flags in ((HISTORY_PROFILE, ()), (CORP_PROFILE, ('--corp-text',)),
                        (ACCESS_PROFILE, ('--access-links',)), (CURRENT_PROFILE, ('--current-links',)),
                        (STRUCTURED_PROFILE, ('--structured-runs',)), (CHOICE_PROFILE, ('--linked-choices',))):
        if profile == name + '-pass':
            return flags
    raise ValueError('Use compact 6 through 10 pass checkpoints')


def inputs(args):
    return dict(sources=sources(), referee={f.name: digest(f) for f in SCRIPT.parent.glob('*.ts')},
                **{k: digest(getattr(args, k)) for k in (*lanes(args), 'exe', 'runtime')})


def run(args):
    env = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='2', MKL_NUM_THREADS='2',
               TRACE7_POLICY_THREADS='2')
    pinned = inputs(args)
    profile = checkpoint_profile(args.scratch)
    flags = profile_flags(profile)
    if len(set(args.rotations)) != len(args.rotations):
        raise ValueError('Repeated registration rotation')
    for lane in lanes(args):
        if checkpoint_profile(getattr(args, lane)) != profile:
            raise ValueError('Use matching policy profiles')
        state = torch.load(getattr(args, lane), map_location='cpu', weights_only=True, mmap=True)
        if state['metadata'].get('teacher_free') is not (lane == 'scratch'):
            raise ValueError('Unexpected policy ancestry')
    specs = [json.loads(subprocess.check_output(
        [args.runtime, SCRIPT.with_name('policy_probe.ts'), '--seed', args.deals, '--round', str(index)], env=env))
        for index in args.rotations]
    plan = dict(rounds=specs)
    rounds = schedules(plan, len(specs))
    pool = {c['id'] for c in read(CATALOG)}
    for spec, index in zip(rounds, args.rotations, strict=True):
        ids = {k for pair in spec['pairs'] for deck in pair for k in (deck['identity'], *deck['cards'])}
        if ids != pool or spec['seed'] != f'{args.deals}/{index}/0':
            raise ValueError('Expected complete paired registrations and distinct chance streams')
    manifest = dict(arguments=vars(args), frozen=pinned, profile=profile, python=sys.version, torch=torch.__version__,
                    designs=len(pool), games_per_lane=sum(r['games'] for r in rounds))
    if args.validate:
        print(json.dumps(manifest, default=str))
        return
    args.directory.mkdir(parents=True, exist_ok=False)
    schedule = args.directory / 'plan.json'
    schedule.write_text(json.dumps(plan), encoding='utf8')
    manifest['plan_sha256'] = digest(schedule)
    (args.directory / 'experiment.json').write_text(json.dumps(manifest, default=str, indent=2), encoding='utf8')

    def verify():
        if inputs(args) != pinned or digest(schedule) != manifest['plan_sha256']:
            raise ValueError('Changed engine, referee, code, checkpoint or schedule')

    report = {}
    verify()
    for lane in lanes(args):
        folder = args.directory / lane
        command = [sys.executable, '-B', '-u', Path(__file__).with_name('native.py'), schedule, folder,
                   '--checkpoint', getattr(args, lane), '--exe', args.exe, '--runtime', args.runtime,
                   '--iterations', str(len(rounds)), '--seed', str(args.seed), '--audit-workers', '2',
                   '--defer-hashes', '--stream-audit', '--repair-mismatches', '--joint-recovery',
                   '--forced-passes', '--run-history', '--packed-rollout', '--device', 'cpu', '--epochs', '0']
        command.extend(flags)
        start = perf_counter()
        with folder.with_suffix('.log').open('xb') as log, folder.with_suffix('.err').open('xb') as err:
            subprocess.run(command, env=env, stdout=log, stderr=err, check=True)
        elapsed = perf_counter() - start
        verify()
        report[lane] = result(folder, rounds, lane, elapsed, pinned[lane], manifest['plan_sha256'], profile)
        print(json.dumps({lane: report[lane]}), flush=True)
    (args.directory / 'coverage.json').write_text(json.dumps(report, indent=2, allow_nan=False), encoding='utf8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    for name in ('scratch', 'exe', 'runtime'):
        parser.add_argument('--' + name, type=Path, required=True)
    partner = parser.add_mutually_exclusive_group(required=True)
    partner.add_argument('--imitation', type=Path, default=argparse.SUPPRESS)
    partner.add_argument('--scratch-only', action='store_true', default=argparse.SUPPRESS)
    parser.add_argument('--deals', required=True)
    parser.add_argument('--rotations', nargs='+', type=int, required=True)
    parser.add_argument('--seed', type=int, required=True)
    parser.add_argument('--validate', action='store_true')
    options = parser.parse_args()
    if min(options.rotations) < 0 or options.seed < 0 or not options.deals:
        parser.error('Expected a deal name, nonnegative rotations and sampling seed')
    run(options)
