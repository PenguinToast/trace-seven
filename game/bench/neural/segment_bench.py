"""Disposable worker for submission_bench --segment-order.

Both arms use the stock actor. Only the segment arm builds a live-index
plan during staging and routes the two training backwards through it.
"""
from contextlib import nullcontext
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_meter import COUNTS, graph_activity, measurements


def run(mode, args):
    import actor_bench
    import catalogue_backward
    import native
    import resident

    if (mode not in ('padding', 'segment') or not args.repair_mismatches or
            not args.profile or not args.packed_rollout or not args.defer_hashes or
            getattr(args, 'resume', None) or getattr(args, 'queued_ppo', False)):
        raise ValueError('Expected a fresh audited catalogue comparison')
    if mode == 'padding':
        return actor_bench.run('stock', args)

    # native imports Resident at staging, then switches the model to padding
    # just for its epoch calls. Charge CPU metadata once to staging and reuse
    # it on both passes. Never attach a hook during play, repair or saving.
    class SegmentResident(resident.Resident):
        def __init__(self, sequences, spec, *a, **kw):
            super().__init__(sequences, spec, *a, **kw)
            self.designs = len(spec['cardIds']) + 1
            self.catalogue = catalogue_backward._Plan(self, self.designs)

    epoch = native.epoch

    def segmented(net, *a, **kw):
        cache = kw['resident']
        if not isinstance(cache, SegmentResident) or cache.designs != net.design.num_embeddings:
            raise ValueError('Missing staged catalogue selectors')
        # The E199 actor package predates the optional relation module.
        legacy = not hasattr(net, 'relation') and 'relation_attention' not in net.config
        compat = patch.object(net, 'relation', None, create=True) if legacy else nullcontext()
        with compat, catalogue_backward.routed(net, segment=True) as reads:
            metrics = epoch(net, *a, **kw)
        print(json.dumps(dict(catalogue_reads=reads), allow_nan=False), flush=True)
        return metrics

    with patch.object(resident, 'Resident', SegmentResident), patch.object(native, 'epoch', segmented):
        return actor_bench.run('stock', args)


def evidence(rows, mode, rounds, cuda):
    """Cross-check every routed reduction against the actual PPO allocation."""
    if mode not in ('padding', 'segment') or not cuda and any('graphs' in r for r in rows):
        raise ValueError('Invalid segment benchmark arm or device')
    actor = measurements(rows, 'stock', rounds)
    activity = graph_activity(rows, rounds) if cuda else []
    reads = []
    for i, row in enumerate(rows):
        if 'catalogue_reads' in row:
            if mode != 'segment' or i + 1 >= len(rows) or 'ppo' not in rows[i + 1]:
                raise ValueError('Unexpected catalogue report')
        if 'ppo' not in row or mode == 'padding':
            continue
        if not i or 'catalogue_reads' not in rows[i - 1]:
            raise ValueError('Missing catalogue report')
        epoch = rows[i - 1]['catalogue_reads']
        if set(epoch) != {'board', 'actions'}:
            raise ValueError('Missing catalogue channel')
        for channel, counts in epoch.items():
            expected = row['ppo']['padding'][channel]
            n, zero, calls = counts['live'], counts['zero'], counts['calls']
            if (any(type(v) is not int for v in counts.values())
                    or not 0 <= zero <= n or not 0 < calls <= n <= counts['allocated']
                    or counts['allocated'] != expected['allocated'] or n != expected['live']
                    or counts['reduced'] != n or counts['segmented'] != zero
                    or not n * 4 <= counts['selector_bytes'] <= (n + calls) * 4):
                raise ValueError('Incomplete segmented catalogue backward')
        if epoch['board']['calls'] != epoch['actions']['calls']:
            raise ValueError('Unequal catalogue lookup counts')
        reads.append(epoch)
    if mode == 'segment' and (len(reads) != 2 * rounds or
                              not any(group['segmented'] for epoch in reads for group in epoch.values())):
        raise ValueError('Expected two segmented epochs per update')
    times = [r for r in rows if 'total_s' in r]
    if len(times) != rounds or any(type(t['reused_credit']) is not bool or
                                    not 0 <= t['early_credit_s'] <= t['credit_s'] for t in times):
        raise ValueError('Invalid credit measurements')
    return dict(mode=mode, actor=actor, graph_activity=activity, catalogue_reads=reads,
                overlap_credit=True, catalogue_padding=True,
                early_credit_s=sum(t['early_credit_s'] for t in times),
                reused_rounds=sum(t['reused_credit'] for t in times))


def compare(first, second):
    if {first['mode'], second['mode']} != {'padding', 'segment'}:
        raise ValueError('Expected one padding and one segment arm')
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
