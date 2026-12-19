"""E341. Launch inference from validated primary frames before Python row decoding."""
import math
import os
from pathlib import Path
import sys
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from actor_meter import COUNTS
import referee_bench

MODES = ('no-prefill', 'early')
CLOCKS = ('early_frames', 'early_pack_s', 'early_submit_s')


def run(mode, args):
    import native

    if mode not in MODES or args.split_cohorts or not args.stream_audit:
        raise ValueError('Expected a single audited actor')
    library = Path('.neural/libframe_pack.so' if args.device == 'cuda' else '.neural/frame_pack.dll')
    original = native.play

    def play(*a, **kw):
        if mode == 'early' and not kw['simulator'].reference:
            kw['early_frame'] = library
        return original(*a, **kw)

    with patch.object(native, 'play', play):
        return referee_bench.run('referee', args)


def evidence(rows, mode, rounds, cuda):
    proof = referee_bench.evidence(rows, 'referee', rounds, cuda)
    if mode not in MODES or proof['referee_calls'] != rounds:
        raise ValueError('Missing early-frame comparison')
    totals = dict.fromkeys(CLOCKS, 0)
    for i, row in enumerate(rows):
        if 'arena' not in row:
            continue
        stats = row['arena']
        primary = i+1 < len(rows) and 'actor' in rows[i+1]
        if mode == 'early' and primary:
            if not all(k in stats for k in CLOCKS):
                raise ValueError('Missing early launch clocks')
            n, pack, submit = (stats[k] for k in CLOCKS)
            if (type(n) is not int or not n == stats['batches'] > 0
                    or any(type(t) not in (int, float) or not math.isfinite(t) for t in (pack, submit))
                    or not 0 <= pack <= submit <= stats['read_s'] + .00011):
                raise ValueError('Inconsistent early launch coverage')
            for k in CLOCKS:
                totals[k] += stats[k]
        elif any(k in stats for k in CLOCKS):
            raise ValueError('Early launch outside primary treatment')
    return dict(proof, mode=mode, **totals)


def compare(first, second):
    if {first['mode'], second['mode']} != set(MODES):
        raise ValueError('Expected both launch modes')

    def signature(run):
        actor = run['actor']
        expected = sum(b['batches'] for b in actor['bands'].values()) if run['mode'] == 'early' else 0
        if (actor['mode'] != 'stock' or run['early_frames'] != expected
                or run['referee_calls'] != len(actor['dispatch'])):
            raise ValueError('Incomplete primary launch evidence')
        return (run['referee_sha256'], actor['dispatch'], run['graph_activity'], run['reused_rounds'],
                {k: tuple(v[name] for name in COUNTS) for k, v in actor['bands'].items()})

    if signature(first) != signature(second):
        raise ValueError('Changed actor, verifier, graphs or update schedule')


if __name__ == '__main__':
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    import native
    run(sys.argv[1], native.arguments(sys.argv[2:]))
