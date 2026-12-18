"""E289 disposable worker. Both arms disable allocation fill only inside PPO.

Measure the incremental effect of segmented catalogue reads over no-prefill.
The offline evidence and comparison functions do not import Torch.
"""
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import prefill_bench
import segment_bench


MODES = ('no-prefill', 'combined')


def _arm(mode):
    if mode not in MODES:
        raise ValueError('Expected no-prefill or combined')
    return 'padding' if mode == 'no-prefill' else 'segment'


def run(mode, args):
    import native
    import torch
    from benchmark_prefill import prefill

    arm = _arm(mode)
    settings = torch.utils.deterministic
    if not settings.fill_uninitialized_memory:
        raise RuntimeError('Expected stock memory prefill outside PPO')
    epoch = native.epoch

    def measured(net, *a, **kw):
        if net._index_mode != 'padding' or not kw.get('rl') or kw.get('resident') is None:
            raise ValueError('Expected resident PPO with catalogue padding')
        with prefill(False):
            try:
                metrics = epoch(net, *a, **kw)
            finally:
                # prefill checks strict algorithms on entry and restores fill on exit.
                if (not torch.are_deterministic_algorithms_enabled()
                        or torch.is_deterministic_algorithms_warn_only_enabled()):
                    torch.use_deterministic_algorithms(True)
                    raise RuntimeError('PPO changed deterministic algorithms')
            if settings.fill_uninitialized_memory:
                raise RuntimeError('PPO changed memory prefill')
        if not settings.fill_uninitialized_memory:
            raise RuntimeError('Failed to restore memory prefill')
        print(json.dumps(dict(ppo_prefill=False)), flush=True)
        return metrics

    # Segment wraps this inner call. Selector staging, stock collection,
    # repair, catalogue routing setup and checkpoint writes keep normal fill.
    with patch.object(native, 'epoch', measured):
        return segment_bench.run(arm, args)


def evidence(rows, mode, rounds, cuda):
    """Require prefill, optional catalogue report, PPO, in that order every pass."""
    arm = _arm(mode)
    plain = []
    for row in rows:
        if 'catalogue_reads' not in row:
            plain.append(row)
        elif set(row) != {'catalogue_reads'}:
            raise ValueError('Mixed catalogue marker')
    prefill = prefill_bench.evidence(plain, 'no-prefill', rounds, cuda)
    segment = segment_bench.evidence(rows, arm, rounds, cuda)
    return dict(segment, mode=mode, ppo_prefill=prefill['ppo_prefill'])


def compare(first, second):
    def checked(run):
        arm = _arm(run['mode'])
        markers = run['ppo_prefill']
        if (not markers or len(markers) != 2 * len(run['actor']['dispatch'])
                or any(v is not False for v in markers)
                or len(run['catalogue_reads']) != (len(markers) if arm == 'segment' else 0)
                or run['overlap_credit'] is not True or run['catalogue_padding'] is not True):
            raise ValueError('Invalid combined comparison evidence')
        return dict(run, mode=arm)

    segment_bench.compare(checked(first), checked(second))


if __name__ == '__main__':
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    import native
    run(sys.argv[1], native.arguments(sys.argv[2:]))
