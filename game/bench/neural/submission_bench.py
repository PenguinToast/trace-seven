"""Time two matched audited PPO pairs, reversing the order in the second pair."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from native import schedules
from native_trial import RATES, check_prefix, records, summary
from panel import digest


def check_update(reference, candidate, queued, *, catalogue_padding=False):
    """Compare actual weights, moments and continuation state across treatment flags."""
    def load(path):
        return torch.load(path, map_location='cpu', weights_only=True, mmap=True)

    def equal(a, b):
        if type(a) is not type(b):
            return False
        if torch.is_tensor(a):
            return a.dtype == b.dtype and torch.equal(a, b)
        if isinstance(a, dict):
            return a.keys() == b.keys() and all(equal(a[k], b[k]) for k in a)
        if isinstance(a, (tuple, list)):
            return len(a) == len(b) and all(equal(x, y) for x, y in zip(a, b))
        return a == b

    if queued and catalogue_padding:
        raise ValueError('Compare one optimization at a time')
    a, b = load(reference), load(candidate)
    for state in (a, b):
        meta = state['metadata']
        for part in (meta, meta['resume']['config']):
            for key, active in [('queued_ppo', queued), ('catalogue_padding', catalogue_padding)]:
                if state is b and active:
                    if part.pop(key, None) is not True:
                        raise ValueError(f'Missing {key} update treatment')
                elif key in part:
                    raise ValueError(f'Unexpected {key} update treatment')
    if not equal(a, b):
        raise ValueError(f'Changed update or continuation state at {candidate}')


def phase_totals(stats, times):
    """Count accepted games and voluntary choices once, including the cost of any retries."""
    iterations = stats['iterations_s']
    epochs = [sum(r['epochs_s'][i] for r in times) for i in range(2)]
    return dict(**{k: sum(r[k] for r in times)
                   for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')},
                epochs_s=epochs, ppo_s=sum(sum(r['epochs_s']) for r in times),
                peak_MiB=max(r['peak_MiB'] for r in times),
                wall_games_h=3600 * stats['games'] / stats['wall_s'],
                iteration_games_h=3600 * stats['games'] / iterations,
                iteration_decisions_s=stats['decisions'] / iterations)


def benchmark(args):
    torch.set_num_threads(2)
    root = args.output
    raw = json.loads(args.workload.read_bytes())
    rounds = schedules(raw, len(raw['rounds']), args.parallel)
    inputs = (args.workload, args.checkpoint, args.exe)
    pinned = [digest(p) for p in inputs]
    root.mkdir(parents=True, exist_ok=False)
    command = [sys.executable, '-B', '-u', Path(__file__).with_name('native.py'), args.workload]
    flags = ['--runtime', args.runtime, '--exe', args.exe, '--checkpoint', args.checkpoint,
             '--audit-workers', args.workers, '--stream-audit', '--persistent-audit',
             '--repair-mismatches', '--captions', '--run-history', '--forced-passes',
             '--packed-rollout', '--defer-hashes', '--resident', '--resumable',
             '--parallel', args.parallel, '--iterations', len(rounds), '--seed', 17,
             '--lr', RATES[args.lane], '--kl-penalty', .2, '--entropy', .003,
             '--length', 16, '--batch', 1024, '--epochs', 2, '--device', args.device]
    if args.device == 'cuda':
        flags.extend(['--bf16', '--cuda-graphs', '--compact-graphs'])
    if args.transfer:
        flags.append('--transfer')
    env = dict(os.environ, TRACE7_POLICY_THREADS=str(args.threads))
    results = []
    padding = getattr(args, 'catalogue_padding', False)
    for i, treated in enumerate((False, True, True, False)):
        folder = root / str(i)
        cmd = [*command, folder, *flags]
        if treated:
            cmd.append('--catalogue-padding' if padding else '--queued-ppo')
        with folder.with_suffix('.log').open('xb') as log:
            start = time.perf_counter()
            subprocess.run(list(map(str, cmd)), check=True, env=env, stdout=log)
            wall = time.perf_counter() - start
        if [digest(p) for p in inputs] != pinned:
            raise ValueError('Changed benchmark input')
        stats = summary(folder, rounds, args.lane, wall, run_history=True)
        rows = records(folder)
        metrics = [r['ppo'] for r in rows if 'ppo' in r]
        times = [r for r in rows if 'total_s' in r]
        if len(metrics) != 2 * len(rounds) or any(len(r['epochs_s']) != 2 for r in times):
            raise ValueError('Incomplete epochs')
        if any(not (folder / f'{j:04d}.choices.json').is_file() for j in range(len(rounds))):
            raise ValueError('Missing accepted choices')
        if i == 0:
            reference = metrics
        else:
            check_prefix(root / '0', folder, len(rounds), identical_updates=False)
            if reference != metrics:
                raise ValueError('Changed PPO metrics')
            for j in range(len(rounds)):
                name = f'{j:04d}.pt'
                check_update(root / '0' / name, folder / name, treated and not padding,
                             catalogue_padding=treated and padding)
        stats.update(queued=treated and not padding, **phase_totals(stats, times))
        if padding:
            stats['catalogue_padding'] = treated
        results.append(stats)
        print(json.dumps(stats, allow_nan=False), flush=True)
    ratios = {key: (results[0][key]+results[3][key]) / (results[1][key]+results[2][key])
              for key in ('wall_s', 'iterations_s', 'ppo_s')}
    comparison = {'baseline_over_padding' if padding else 'baseline_over_queued': ratios}
    report = dict(lane=args.lane, device=args.device, workload=pinned[0], parent=pinned[1],
                  simulator=pinned[2], games_per_run=results[0]['games'], runs=results, **comparison)
    (root / 'comparison.json').write_text(json.dumps(report, allow_nan=False, indent=2))
    print(json.dumps(comparison, allow_nan=False))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('workload', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--lane', choices=tuple(RATES), required=True)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--transfer', action='store_true')
    parser.add_argument('--catalogue-padding', action='store_true',
                        help='Compare dense against padded catalogue lookup instead of queued PPO')
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    parser.add_argument('--threads', type=positive, default=6)
    parser.add_argument('--workers', type=positive, default=12)
    parser.add_argument('--parallel', type=positive, default=384)
    benchmark(parser.parse_args())
