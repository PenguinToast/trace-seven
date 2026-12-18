"""Disposable, single-policy actor measurement inside a real audited native PPO run.

Invoked by submission_bench.py. The treatment changes deterministic memory
prefill only during primary self-play, including graph capture. Repair,
credit, staging, optimization and saving keep their stock settings.
"""
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
import native
from actor_meter import Meter
from benchmark_prefill import prefill


def measure(play, mode, *args, **kwargs):
    sim = kwargs['simulator']
    if sim.reference:
        return play(*args, **kwargs)  # Repaired games use the ordinary referee path.
    if (not kwargs['packed_rollout'] or kwargs.get('pipeline') or kwargs.get('pinned_readback')
            or not sim.shadow or not sim.defer_hashes or mode not in ('stock', 'actor')):
        raise ValueError('Expected audited single-stream manual collection')
    graphs = kwargs.get('graphs')
    graph = graphs['net'] if graphs else None
    meter = Meter()
    decide = arena._decide

    def measured(batch, networks, memory, pending, generators, record, stats, *rest, **options):
        previous = len(graph.entries) if graph else 0
        answer = decide(batch, networks, memory, pending, generators, record, stats, *rest, **options)
        meter.observe(memory.shape, stats, memory.upload_bytes, len(graph.entries) - previous if graph else 0)
        return answer

    with patch.object(arena, '_decide', measured), prefill(mode == 'stock'):
        outcome = play(*args, **kwargs)
    print(json.dumps(dict(actor=meter.result(mode)), allow_nan=False), flush=True)
    return outcome


def run(mode, args):
    if not (args.epochs == 2 and args.stream_audit and args.audit_workers and getattr(args, 'resumable', False)
            and all(getattr(args, k, False) for k in ('overlap_credit', 'catalogue_padding', 'persistent_audit', 'resident'))
            and not args.split_cohorts and not args.reference):
        raise ValueError('Use the paired audited actor benchmark')
    play = native.play
    with patch.object(native, 'play', lambda *a, **kw: measure(play, mode, *a, **kw)):
        native.run(args)


if __name__ == '__main__':
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    run(sys.argv[1], native.arguments(sys.argv[2:]))
