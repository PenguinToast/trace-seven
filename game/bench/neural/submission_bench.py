"""Time audited PPO in ABBA order or as a matched pair of training processes.

Each process trains through the entire workload. The numeric seed controls
sampling and optimizer shuffles independently of the workload's deal seeds.
"""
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
    pair = getattr(args, 'pair', None)
    credit_order = getattr(args, 'credit_order', None)
    actor_order = getattr(args, 'actor_order', None)
    segment_order = getattr(args, 'segment_order', None)
    paired = pair or credit_order or actor_order or segment_order
    exact = bool(credit_order or actor_order or segment_order)
    current_links = getattr(args, 'current_links', False)
    padding = getattr(args, 'catalogue_padding', False)
    seed = getattr(args, 'seed', 17)
    order = (False, True, True, False)
    if segment_order:
        if pair or credit_order or actor_order or not padding or segment_order not in ('padding-first', 'segment-first'):
            raise ValueError('Use one segment comparison with fixed catalogue padding')
        order = (segment_order == 'segment-first', segment_order == 'padding-first')
    elif actor_order:
        if pair or credit_order or not padding or actor_order not in ('stock-first', 'actor-first'):
            raise ValueError('Use one actor timing comparison with fixed catalogue padding')
        order = (actor_order == 'actor-first', actor_order == 'stock-first')
    elif credit_order:
        if pair or credit_order not in ('serial-first', 'overlap-first'):
            raise ValueError('Choose one CPU credit comparison order')
        order = (credit_order == 'overlap-first', credit_order == 'serial-first')
    elif pair:
        if not padding:
            raise ValueError('--pair requires --catalogue-padding')
        order = (False, True) if pair == 'dense-first' else (True, False)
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
             '--parallel', args.parallel, '--iterations', len(rounds), '--seed', seed,
             '--lr', RATES[args.lane], '--kl-penalty', .2, '--entropy', .003,
             '--length', 16, '--batch', 1024, '--epochs', 2, '--device', args.device]
    if args.device == 'cuda':
        flags.extend(['--bf16', '--cuda-graphs', '--compact-graphs'])
    if actor_order or segment_order:
        flags.extend(['--overlap-credit', '--catalogue-padding'])
        if current_links:
            flags.append('--current-links')
    if credit_order and padding:
        flags.append('--catalogue-padding')
    if args.transfer:
        flags.append('--transfer')
    env = dict(os.environ, TRACE7_POLICY_THREADS=str(args.threads))
    results = []
    for i, treated in enumerate(order):
        folder = root / str(i)
        cmd = [*command, folder, *flags]
        if segment_order:
            mode = 'segment' if treated else 'padding'
            cmd[3:4] = [Path(__file__).with_name('segment_bench.py'), mode]
        elif actor_order:
            mode = 'actor' if treated else 'stock'
            cmd[3:4] = [Path(__file__).with_name('actor_bench.py'), mode]
        elif treated:
            cmd.append('--overlap-credit' if credit_order else
                       '--catalogue-padding' if padding else '--queued-ppo')
        with folder.with_suffix('.log').open('xb') as log:
            start = time.perf_counter()
            subprocess.run(list(map(str, cmd)), check=True, env=env, stdout=log)
            wall = time.perf_counter() - start
        if [digest(p) for p in inputs] != pinned:
            raise ValueError('Changed benchmark input')
        links = dict(access_links=True, current_links=True) if current_links else {}
        stats = summary(folder, rounds, args.lane, wall, run_history=True, **links)
        rows = records(folder)
        metrics = [r['ppo'] for r in rows if 'ppo' in r]
        times = [r for r in rows if 'total_s' in r]
        if len(metrics) != 2 * len(rounds) or any(len(r['epochs_s']) != 2 for r in times):
            raise ValueError('Incomplete epochs')
        if paired:
            from selfplay_cost import check_epochs, cost
            cost(stats, *check_epochs(rows, 2), 2)
        if any(not (folder / f'{j:04d}.choices.json').is_file() for j in range(len(rounds))):
            raise ValueError('Missing accepted choices')
        if i == 0:
            reference = metrics
        else:
            # The comparison strips treatment flags only from the candidate.
            base, candidate = (folder, root / '0') if order[0] else (root / '0', folder)
            check_prefix(base, candidate, len(rounds), identical_updates=exact)
            if reference != metrics:
                raise ValueError('Changed PPO metrics')
            if not exact:
                for j in range(len(rounds)):
                    name = f'{j:04d}.pt'
                    check_update(base / name, candidate / name, treated and not padding,
                                 catalogue_padding=padding and (treated or order[0]))
        stats.update(queued=treated and not padding and not credit_order, **phase_totals(stats, times))
        if segment_order:
            from segment_bench import compare, evidence
            config = json.loads((folder / 'args.json').read_bytes())
            if (config.pop('output') != str(folder) or config['catalogue_padding'] is not True
                    or config['overlap_credit'] is not True or config.get('queued_ppo')):
                raise ValueError('Invalid segment settings')
            stats.update(evidence(rows, mode, len(rounds), args.device == 'cuda'),
                         staging_ppo_s=stats['staging_s'] + stats['ppo_s'])
            settings = config, [r['reused_credit'] for r in times]
            if i:
                if settings != segment_settings:
                    raise ValueError('Changed training settings or credit schedule')
                compare(results[0], stats)
            else:
                segment_settings = settings
        elif actor_order:
            from actor_meter import measurements, compare
            stats.update(actor=measurements(rows, mode, len(rounds)), overlap_credit=True, catalogue_padding=True)
            if i:
                compare(results[0]['actor'], stats['actor'])
        elif credit_order:
            settings = json.loads((folder / 'args.json').read_bytes())
            if (settings.get('overlap_credit', False) is not treated
                    or settings.get('catalogue_padding', False) is not padding
                    or any(not 0 <= r.get('early_credit_s', 0.) <= r['credit_s']
                           or ('early_credit_s' in r) != treated or ('reused_credit' in r) != treated
                           for r in times)):
                raise ValueError('Inconsistent credit timing or comparison arms')
            stats.update(overlap_credit=treated, catalogue_padding=padding,
                         early_credit_s=sum(r.get('early_credit_s', 0.) for r in times),
                         reused_rounds=sum(r.get('reused_credit', False) for r in times))
        elif padding:
            stats['catalogue_padding'] = treated
        results.append(stats)
        print(json.dumps(stats, allow_nan=False), flush=True)
    ratios = {key: sum(r[key] for r, active in zip(results, order) if not active)
              / sum(r[key] for r, active in zip(results, order) if active)
              for key in ('wall_s', 'iterations_s', 'ppo_s')}
    ratio_key = 'serial_over_overlap' if credit_order else 'baseline_over_padding' if padding else 'baseline_over_queued'
    if segment_order:
        ratio_key = 'padding_over_segment'
        baseline, candidate = reversed(results) if order[0] else results
        ratios['staging_ppo_s'] = baseline['staging_ppo_s'] / candidate['staging_ppo_s']
    elif actor_order:
        ratio_key = 'stock_over_actor'
        ratios['native_s'] = sum(r['native_s'] for r in results if r['actor']['mode'] == 'stock') / sum(
            r['native_s'] for r in results if r['actor']['mode'] == 'actor')
    comparison = {ratio_key: ratios}
    report = dict(lane=args.lane, device=args.device, workload=pinned[0], parent=pinned[1],
                  simulator=pinned[2], games_per_run=results[0]['games'], runs=results, **comparison)
    if paired:
        report.update(pair=paired, seed=seed, iterations=len(rounds),
                      checkpoints=[[digest(root / str(i) / f'{j:04d}.pt') for j in range(len(rounds))]
                                   for i in range(len(order))])
    (root / 'comparison.json').write_text(json.dumps(report, allow_nan=False, indent=2))
    print(json.dumps(comparison, allow_nan=False))


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('workload', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--lane', choices=tuple(RATES), required=True)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--transfer', action='store_true')
    parser.add_argument('--catalogue-padding', action='store_true',
                        help='Compare dense against padded catalogue lookup instead of queued PPO')
    order = parser.add_mutually_exclusive_group()
    order.add_argument('--pair', choices=('dense-first', 'padding-first'),
                       help='Run one ordered pair with --catalogue-padding instead of ABBA')
    order.add_argument('--credit-order', choices=('serial-first', 'overlap-first'),
                       help='Compare CPU credit timing alone. With --catalogue-padding both arms use padding.')
    order.add_argument('--actor-order', choices=('stock-first', 'actor-first'),
                       help='Compare deterministic memory prefill during primary collection. Requires catalogue padding.')
    order.add_argument('--segment-order', choices=('padding-first', 'segment-first'),
                       help='Compare segmented catalogue gradients under fixed padding and overlapping credit.')
    parser.add_argument('--current-links', action='store_true', help='Use compact 9 for both actor or segment runs')
    parser.add_argument('--seed', type=positive, default=17, help='Positive training seed for both modes')
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    parser.add_argument('--threads', type=positive, default=6)
    parser.add_argument('--workers', type=positive, default=12)
    parser.add_argument('--parallel', type=positive, default=384)
    args = parser.parse_args(argv)
    if args.actor_order and not args.catalogue_padding:
        parser.error('--actor-order requires --catalogue-padding')
    if args.segment_order and not args.catalogue_padding:
        parser.error('--segment-order requires --catalogue-padding')
    if args.current_links and not (args.actor_order or args.segment_order):
        parser.error('--current-links requires --actor-order or --segment-order')
    if args.pair and not args.catalogue_padding:
        parser.error('--pair requires --catalogue-padding')
    if args.seed >= 2**64:
        parser.error('--seed exceeds the unsigned 64-bit Torch seed range')
    return args


if __name__ == '__main__':
    benchmark(arguments())
