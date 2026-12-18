"""Disposable E248 PPO worker. Importing log validation does not require Torch."""
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_meter import COUNTS, graph_activity, measurements


MODES = ('padding', 'no-prefill')


def run(mode, args):
    import actor_bench
    from benchmark_prefill import prefill
    import native
    import torch

    if (mode not in MODES or not args.repair_mismatches or not args.profile
            or not args.packed_rollout or not args.defer_hashes or getattr(args, 'resume', None)
            or getattr(args, 'queued_ppo', False)):
        raise ValueError('Expected a fresh audited PPO prefill comparison')
    stock = mode == 'padding'
    epoch = native.epoch
    settings = torch.utils.deterministic

    def measured(net, *a, **kw):
        if net._index_mode != 'padding' or not kw.get('rl') or kw.get('resident') is None:
            raise ValueError('Expected resident PPO with catalogue padding')
        # This setting is process-wide. The E186 context checks strict deterministic
        # algorithms on entry and restores the original flag in a finally block.
        with prefill(stock):
            metrics = epoch(net, *a, **kw)
            if (settings.fill_uninitialized_memory is not stock
                    or not torch.are_deterministic_algorithms_enabled()
                    or torch.is_deterministic_algorithms_warn_only_enabled()):
                raise RuntimeError('PPO changed deterministic settings')
        if not settings.fill_uninitialized_memory:
            raise RuntimeError('Failed to restore memory prefill')
        print(json.dumps(dict(ppo_prefill=stock)), flush=True)
        return metrics

    with patch.object(native, 'epoch', measured):
        return actor_bench.run('stock', args)


def evidence(rows, mode, rounds, cuda):
    """Require two consecutive marker/metric pairs between each update and its clock."""
    if (mode not in MODES or type(rounds) is not int or rounds < 1
            or not cuda and any('graphs' in r for r in rows)):
        raise ValueError('Invalid prefill benchmark arm, length or device')
    actor = measurements(rows, 'stock', rounds)
    activity = graph_activity(rows, rounds) if cuda else []
    markers, times = [], []
    for row in rows:
        if 'iteration' in row and row['iteration'] != len(times):
            raise ValueError('Unexpected update order')
        if 'ppo_prefill' in row:
            if set(row) != {'ppo_prefill'} or row['ppo_prefill'] is not (mode == 'padding'):
                raise ValueError('Unexpected PPO prefill marker')
            markers.append(row['ppo_prefill'])
        if 'total_s' in row:
            if (type(row['reused_credit']) is not bool
                    or not 0 <= row['early_credit_s'] <= row['credit_s']):
                raise ValueError('Invalid credit measurements')
            times.append(row)
    expected = ('iteration', 'ppo_prefill', 'ppo', 'ppo_prefill', 'ppo', 'total_s')
    fields = set(expected)
    events = [i for i, row in enumerate(rows) if fields.intersection(row)]
    if len(events) != rounds * len(expected):
        raise ValueError('Incomplete PPO prefill measurements')
    for i, pos in enumerate(events):
        if (fields.intersection(rows[pos]) != {expected[i % len(expected)]}
                or i % len(expected) and pos != events[i-1] + 1):
            raise ValueError('Misplaced PPO prefill marker')
    return dict(mode=mode, actor=actor, graph_activity=activity, ppo_prefill=markers,
                overlap_credit=True, catalogue_padding=True,
                early_credit_s=sum(t['early_credit_s'] for t in times),
                reused_rounds=sum(t['reused_credit'] for t in times))


def compare(first, second):
    if {first['mode'], second['mode']} != set(MODES):
        raise ValueError('Expected one padded control and one no-prefill arm')

    def signature(run):
        data = run['actor']
        return (data['mode'], data['dispatch'], run['graph_activity'], run['reused_rounds'],
                {k: tuple(v[name] for name in COUNTS) for k, v in data['bands'].items()})

    if signature(first) != signature(second):
        raise ValueError('Changed actor dispatch, transfers, graphs or credit reuse')


if __name__ == '__main__':
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    import native
    run(sys.argv[1], native.arguments(sys.argv[2:]))
