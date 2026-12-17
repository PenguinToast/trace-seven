"""Paired, audited manual-window PPO pilot on two independent policy lineages."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive, sim_command
from model import load, schema
from native import SCRIPT, schedules
from panel import digest
from profile_trial import ARMS, contrast, evaluate_candidate, transfer

RATES = {'scratch': 3e-6, 'imitation': 6e-6}


def summary(folder, rounds, lane, elapsed, run_history=False, corp_text=False):
    """Count each accepted game once. Include every retry and audit in elapsed time."""
    records = [json.loads(line) for line in folder.with_suffix('.log').read_bytes().splitlines()]
    updates = [r for r in records if 'iteration' in r]
    times = [r['total_s'] for r in records if 'total_s' in r]
    if len(times) != len(rounds) or len(updates) != len(rounds):
        raise ValueError('Incomplete native output')
    totals = dict(games=0, steps=0, decisions=0, replayed=0, disputed=0,
                  native_s=0., recovery_s=0., audit_s=0.)
    for i, (spec, record) in enumerate(zip(rounds, updates, strict=True)):
        file = folder / f'{i:04d}.json'
        snapshot = json.loads(file.read_bytes())
        audit = json.loads(file.with_suffix('.audit.json').read_bytes())
        evidence = audit['checked']
        n = spec['games']
        if (not audit['streamed'] or not snapshot['forced_passes'] or not snapshot['captions']
                or snapshot.get('run_history', False) is not run_history
                or snapshot.get('corp_text', False) is not corp_text
                or any(snapshot[k] != v for k, v in spec.items())
                or record['iteration'] != i or record['games'] != n
                or record['teacher_free'] is not (lane == 'scratch')
                or [row['deal'] for row in evidence] != list(range(n))
                or any(row['winner'] not in ('corp', 'runner') for row in evidence)
                or sum(row['winner'] == 'corp' for row in evidence) != record['corp_wins']):
            raise ValueError('Changed registration, ancestry or incomplete audit')
        totals['games'] += n
        totals['steps'] += sum(row['steps'] for row in evidence)
        totals['decisions'] += record['decisions']
        for k in ('replayed', 'disputed'):
            totals[k] += len(audit[k])
        for k in ('native_s', 'recovery_s', 'audit_s'):
            totals[k] += audit[k]
    return dict(**totals, wall_s=elapsed, iterations_s=sum(times), games_s=totals['games']/elapsed,
                decisions_s=totals['decisions']/elapsed)


def records(folder):
    return [json.loads(line) for line in folder.with_suffix('.log').read_bytes().splitlines()]


def signature(rows):
    return [(r['rollout_sha256'], r['behavior_sha256'], r['teacher_free'], r['decisions'])
            for r in rows if 'iteration' in r]


def check_prefix(left, right, n, *, identical_updates):
    """Learning forks share only round zero's data. Scheduling changes must also reproduce all updates."""
    a, b = (signature(records(f))[:n] for f in (left, right))
    if len(a) != n or a != b:
        raise ValueError('Rollout or PPO input mismatch')
    for i in range(n):
        file, other = (folder / f'{i:04d}.json' for folder in (left, right))
        for suffix in ('.json', '.choices.json', '.provisional.json', '.disputed.json'):
            x, y = file.with_suffix(suffix), other.with_suffix(suffix)
            if x.exists() != y.exists() or x.exists() and digest(x) != digest(y):
                raise ValueError(f'Different schedules or decisions at {x.name}')
        x, y = (json.loads(f.with_suffix('.audit.json').read_bytes()) for f in (file, other))
        if any(x[k] != y[k] for k in ('checked', 'replayed', 'disputed')):
            raise ValueError(f'Different audit at {file.name}')
        if identical_updates and digest(file.with_suffix('.pt')) != digest(other.with_suffix('.pt')):
            raise ValueError(f'Different checkpoint or optimizer at {file.name}')


def compare_rollouts(packed, control, rounds, *, overlap=False, readback=False, pipeline=False):
    """Compare sampled transcriptions and all saved updates from the same starting policy."""
    check_prefix(packed, control, rounds, identical_updates=True)
    a, b = records(packed), records(control)
    if len(signature(b)) != rounds:
        raise ValueError('Expected just the matched prefix in the control')

    def rates(records):
        times = [r for r in records if 'total_s' in r][:rounds]
        total = sum(r['total_s'] for r in times)
        if len(times) != rounds or total <= 0:
            raise ValueError('Expected timings for every matched update')
        return dict(total_s=total, decisions_s=sum(r[3] for r in signature(records)[:rounds])/total,
                    stages={k: sum(r[k] for r in times)
                            for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')},
                    ppo_s=sum(sum(r['epochs_s']) for r in times))
    if pipeline:
        return dict(exact_rounds=rounds, pipeline=rates(a), alternating=rates(b))
    if readback:
        return dict(exact_rounds=rounds, pinned=rates(a), blocking=rates(b))
    if overlap:
        return dict(exact_rounds=rounds, overlap=rates(a), packed=rates(b))
    return dict(exact_rounds=rounds, packed=rates(a), dense=rates(b))


def learning_forks(args, lane, opts, rounds, launch, verify, arm, base):
    """Vary a single objective or a single residual on the same transferred policy."""
    root = args.directory
    initial = root / (lane + '.pt')
    anchor = digest(initial)
    schedule = digest(root / 'workload.json')
    arms = {'control': {}, 'no-mechanics': {'mechanics_weight': 0.},
            'attention': {'action_attention_lr': 3e-4}}
    panels, stats, changes = {}, {}, []
    for name, treatment in arms.items():
        folder = root / name
        command = opts.copy()
        command[command.index(root / lane)] = folder
        for k, v in treatment.items():
            command.extend(['--'+k.replace('_', '-'), v])
        if digest(initial) != anchor:
            raise ValueError('Study initialization changed')
        stats[name] = launch(folder, command, rounds)
        saved = json.loads((folder / 'args.json').read_bytes())
        after = folder / f'{len(rounds)-1:04d}.pt'
        model, state = load(after, dict(base, profile=ARMS[arm]), 'cpu')
        meta = state['metadata']
        if (digest(initial) != anchor or saved['checkpoint_sha256'] != anchor or saved['workload_sha256'] != schedule
                or meta['teacher_free'] is not (lane == 'scratch') or meta['games'] != stats[name]['games']
                or bool(model.config.get('action_attention')) != ('action_attention_lr' in treatment)
                or not all(torch.isfinite(p).all() for p in model.parameters())
                or any(meta.get(k) != treatment.get(k) for k in ('mechanics_weight', 'action_attention_lr'))):
            raise ValueError('Changed policy inputs or missing treatment')
        del model, state
        settings = {k: v for k, v in saved.items() if k != 'output'}
        if name == 'control':
            reference = settings
        else:
            if settings != dict(reference, **treatment):
                raise ValueError('Unrelated learning or sampling settings changed')
            check_prefix(folder, root / 'control', 1, identical_updates=False)
        panels[name] = evaluate_candidate(args, name + '-after', after, arm)
        verify()
        if name != 'control':
            changes.append(dict(treatment=name, rows=list(contrast(panels['control'], panels[name]))))
            print(json.dumps(changes[-1], allow_nan=False), flush=True)
        print(json.dumps(dict(arm=name, **stats[name])), flush=True)
    report = dict(lane=lane, initial=anchor, workload=schedule, treatments=arms, performance=stats, comparisons=changes)
    (root / 'study.json').write_text(json.dumps(report, indent=2, allow_nan=False), encoding='utf8')


def run(args):
    torch.set_num_threads(2)
    root = args.directory
    history = args.run_history or args.corp_text
    arm = 'v7-pass' if args.corp_text else 'v6-pass' if history else 'v5-pass'
    base = schema(2, args.runtime)
    command = [*sim_command(args.runtime)[:-1], SCRIPT.with_name('policy_probe.ts'), '--seed', args.seed,
               '--rounds', str(args.iterations), '--shards', '1', '--shard', '0']
    raw = subprocess.check_output(command)
    if args.smoke:
        manifest = json.loads(raw)
        for item in manifest['rounds']:
            item.update(games=2, parallel=2, pairs=[item['pairs'][0], item['pairs'][-1]])
        raw = json.dumps(manifest).encode()
    rounds = schedules(json.loads(raw), args.iterations, args.slots)
    frozen = {k: digest(getattr(args, k)) for k in (*RATES, 'past', 'exe')}
    root.mkdir(parents=True, exist_ok=False)
    schedule = root / 'workload.json'
    schedule.write_bytes(raw)
    plan = dict(arguments=vars(args), rates=RATES, frozen=frozen, workload=digest(schedule), arm=arm)
    (root / 'experiment.json').write_text(json.dumps(plan, default=str, indent=2), encoding='utf8')

    def verify():
        if (digest(schedule) != plan['workload']
                or any(digest(getattr(args, k)) != v for k, v in frozen.items())):
            raise ValueError('A frozen input changed during the trial')

    lanes = [args.study] if args.study else list(RATES)
    for lane in lanes:
        transfer(getattr(args, lane), root / (lane + '.pt'), base, ARMS[arm], lane == 'scratch')
    verify()
    if args.validate:
        print('Validated', ', '.join(lanes), 'and', sum(r['games'] for r in rounds), 'registrations per lane')
        return
    performance, candidates = {}, {}
    for lane in lanes:
        rate = RATES[lane]
        folder = root / lane
        opts = [sys.executable, '-B', '-u', Path(__file__).with_name('native.py'), schedule, folder,
                '--checkpoint', root / (lane + '.pt'), '--runtime', args.runtime, '--exe', args.exe,
                '--captions', '--forced-passes', '--stream-audit', '--repair-mismatches',
                '--audit-workers', args.workers, '--parallel', args.slots, '--iterations', args.iterations,
                '--lr', rate, '--kl-penalty', .2, '--entropy', .003, '--length', 16, '--batch', 1024,
                '--seed', 17, '--epochs', 2, '--resident', '--device', args.device]
        if args.pinned_readback:
            opts.append('--pinned-readback')
        if args.split_cohorts:
            opts.append('--split-cohorts')
        if args.pipeline:
            opts.append('--pipeline')
        if args.defer_hashes:
            opts.append('--defer-hashes')
        if args.packed_rollout:
            opts.append('--packed-rollout')
        if args.corp_text:
            opts.append('--corp-text')
        elif history:
            opts.append('--run-history')
        if args.device == 'cuda':
            opts.extend(['--bf16', '--cuda-graphs', '--compact-graphs'])
        env = dict(os.environ, TRACE7_POLICY_THREADS=str(args.threads))
        def launch(output, command, workload):
            verify()
            start = time.monotonic()
            with output.with_suffix('.log').open('xb') as f:
                subprocess.run(list(map(str, command)), stdout=f, check=True, env=env)
            elapsed = time.monotonic()-start
            verify()
            return summary(output, workload, lane, elapsed, history, args.corp_text)

        if args.study:
            return learning_forks(args, lane, opts, rounds, launch, verify, arm, base)

        # Both drivers read the same initial checkpoint. The control
        # has no effect on the subsequent optimizer state.
        n = args.compare_dense or args.compare_packed or args.compare_blocking or args.compare_alternating
        if n:
            if args.compare_alternating:
                suffix, flag = '-alternating', '--pipeline'
            elif args.compare_blocking:
                suffix, flag = '-blocking', '--pinned-readback'
            elif args.compare_packed:
                suffix, flag = '-packed', '--defer-hashes'
            else:
                suffix, flag = '-dense', '--packed-rollout'
            baseline = root / (lane + suffix)
            prefix = root / (lane + '-prefix.json')
            prefix.write_text(json.dumps(dict(rounds=rounds[:n])), encoding='utf8')
            control = opts.copy()
            control.remove(flag)
            control[control.index(schedule)] = prefix
            control[control.index(folder)] = baseline
            control[control.index('--iterations')+1] = n
            if lane == 'scratch':
                launch(baseline, control, rounds[:n])
        performance[lane] = launch(folder, opts, rounds)
        if n:
            if lane != 'scratch':
                launch(baseline, control, rounds[:n])
            comparison = compare_rollouts(folder, baseline, n, overlap=bool(args.compare_packed),
                                          readback=bool(args.compare_blocking), pipeline=bool(args.compare_alternating))
            (root / (lane + '-packing.json')).write_text(json.dumps(comparison, indent=2), encoding='utf8')
            print(json.dumps(dict(lane=lane, **comparison)), flush=True)
        print(json.dumps(dict(lane=lane, **performance[lane])), flush=True)
        before = root / (lane + '.pt')
        after = folder / f'{len(rounds)-1:04d}.pt'
        saved = json.loads((folder / 'args.json').read_bytes())
        model, state = load(after, dict(base, profile=ARMS[arm]), 'cpu')
        if (saved['packed_rollout'] is not args.packed_rollout or saved['defer_hashes'] is not args.defer_hashes
                or saved['pinned_readback'] is not args.pinned_readback
                or saved['split_cohorts'] is not args.split_cohorts or saved['pipeline'] is not args.pipeline
                or saved['checkpoint_sha256'] != digest(before) or saved['workload_sha256'] != plan['workload']
                or state['metadata']['teacher_free'] is not (lane == 'scratch')
                or state['metadata']['games'] != performance[lane]['games']
                or not all(torch.isfinite(p).all() for p in model.parameters())):
            raise ValueError('Invalid native weights or checkpoint ancestry')
        candidates[lane] = before, after
    (root / 'performance.json').write_text(json.dumps(performance, indent=2), encoding='utf8')

    baseline, comparisons = None, []
    for lane, (before, after) in candidates.items():
        verify()
        old = evaluate_candidate(args, lane + '-before', before, arm)
        new = evaluate_candidate(args, lane + '-after', after, arm)
        verify()
        if baseline is not None:
            list(contrast(baseline, old))
        baseline = old
        result = dict(lane=lane, rows=list(contrast(old, new)))
        comparisons.append(result)
        print(json.dumps(result, allow_nan=False), flush=True)
    (root / 'comparisons.json').write_text(json.dumps(comparisons, indent=2, allow_nan=False), encoding='utf8')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    for key in (*RATES, 'past', 'exe'):
        p.add_argument('--' + key, type=Path, required=True)
    p.add_argument('--runtime', default='node')
    p.add_argument('--defer-hashes', action='store_true', help='Overlap hash and row copies with packed inference')
    p.add_argument('--pinned-readback', action='store_true', help='Test packed pinned readback on all rollouts')
    p.add_argument('--split-cohorts', action='store_true', help='split one update across two Rust processes')
    p.add_argument('--pipeline', action='store_true', help='launch both cohorts before waiting on replies')
    comparison = p.add_mutually_exclusive_group()
    comparison.add_argument('--study', choices=tuple(RATES),
                            help='Compare ordinary PPO, zero mechanics loss and direct action attention on one lane')
    comparison.add_argument('--compare-alternating', type=positive, metavar='ROUNDS',
                            help='compare pipelined and blocking answers on identical split schedules')
    comparison.add_argument('--compare-blocking', type=positive, metavar='ROUNDS',
                            help='Repeat with synchronous readback and require exact parity')
    comparison.add_argument('--compare-packed', type=positive, metavar='ROUNDS',
                   help='Repeat the prefix with packed transfer and immediate hashes, requiring exact parity')
    comparison.add_argument('--compare-dense', type=positive, metavar='ROUNDS',
                   help='Repeat this prefix from initialization with dense staging and require exact parity')
    p.add_argument('--packed-rollout', action='store_true', help='Use packed staging for every self-play attempt')
    p.add_argument('--corp-text', action='store_true', help='Use compact 7 with extra Corp captions')
    p.add_argument('--run-history', action='store_true',
                   help='Use compact 6 for training and both matched evaluation checkpoints')
    p.add_argument('--seed', required=True, help='Training deal prefix')
    p.add_argument('--deals', required=True, help='Separate development deal prefix')
    p.add_argument('--workers', type=positive, default=12)
    p.add_argument('--threads', type=positive, default=6)
    p.add_argument('--iterations', type=positive, default=8)
    p.add_argument('--slots', type=positive, default=384)
    p.add_argument('--smoke', action='store_true', help='Use the first and last deals of each round')
    p.add_argument('--games', type=positive, default=144)
    p.add_argument('--parallel', type=positive, default=144)
    p.add_argument('--device', choices=('cuda', 'cpu'), default='cuda')
    p.add_argument('--validate', action='store_true', help='Only prepare and verify the two initial policies')
    args = p.parse_args()
    if args.compare_packed and not args.defer_hashes or args.compare_dense and args.defer_hashes:
        p.error('Use --compare-packed only with --defer-hashes and --compare-dense only without it')
    if args.compare_blocking and not args.pinned_readback or args.compare_dense and args.pinned_readback:
        p.error('Pinned readback requires packed input in both arms of a comparison')
    if (args.defer_hashes or args.compare_dense or args.pinned_readback) and not args.packed_rollout:
        p.error('Use --packed-rollout with deferred hashes, pinned readback or staging comparisons')
    if args.split_cohorts and (not args.packed_rollout or args.threads % 2 or args.threads > 64
                               or not args.smoke and args.slots % 2 or args.compare_dense):
        p.error('Split cohorts need packed input, even slots and an even number of Rust threads up to 64')
    if args.pipeline and (not args.split_cohorts or not args.pinned_readback or args.compare_blocking):
        p.error('Pipelining requires two cohorts and pinned readback in both arms')
    if args.compare_alternating and not args.pipeline:
        p.error('Use --compare-alternating with --pipeline')
    if (args.compare_dense or args.compare_packed or args.compare_blocking or args.compare_alternating or 0) > args.iterations:
        p.error('Keep the comparison prefix no longer than --iterations')
    if not args.deals or not args.seed or args.seed == args.deals:
        p.error('Choose different training and development deal prefixes')
    if args.smoke:
        args.slots = 2
    run(args)
