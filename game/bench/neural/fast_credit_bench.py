"""E1029. Compare ordinary and fused CPU credit under E991 and E1014 staging.

From operator game/ on Windows with the process restricted to 0xf0000:
python -IB fast_credit_bench.py E849_ATTEMPT

Use synthetic policy outputs for authenticated recorded moves. Only the
record, credit and verified host stage are timed. Neither live training
nor new strength games are run.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from stream_fixture import require


def compare(attempt, libraries):
    import torch
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    require(not torch.cuda.is_available(), 'Expected a CPU worker')
    import completed_replay as replay
    import credit_replay
    from credit_stage import Builder
    import fast_credit

    builders = {}
    for key, (path, pin) in libraries.items():
        builders[key] = Builder(path, pin)
    require(list(builders) == ['E991', 'E1014'], 'Missing library')
    results_log = []
    for tag, first in (('a', 'SF'), ('b', 'FS')):
        frames, results = replay.capture(attempt, tag)
        gold = replay.EXPECTED[tag]
        require(len(frames) == gold['frames']+1 and not frames[-1][3]
                and [r['i'] for r in results] == list(range(432))
                and sum(r['steps']-r['forced_passes'] for r in results) == gold['rows'], 'Wrong E849 tape')

        def trial(lib, arm, warm):
            base, learner = replay.baseline, replay.native
            record, prepare = ((base._record, learner._prepare_credit) if arm == 'S' else
                               (fast_credit.record, fast_credit.prepare))
            with patch.object(base, '_record', record), patch.object(learner, '_prepare_credit', prepare):
                proof, elapsed = credit_replay.concurrent(replay, frames, results, gold, builders[lib])
            require(proof == gold, 'Changed replay evidence')
            stats = dict(tape=tag, lib=lib, arm=arm, warm=warm, **elapsed)
            print(json.dumps(stats, allow_nan=False), flush=True)
            if not warm:
                results_log.append(stats)

        print(json.dumps(dict(tape=tag, **gold)), flush=True)
        order = list(builders)[::1 if tag == 'a' else -1]
        for lib in order:
            for arm in first:
                trial(lib, arm, True)
        # Reverse the library and arm order on B. Within each library
        # alternate ABBA and BAAB to balance monotonic warm-up and drift.
        for key in (first, first[::-1]):
            for lib in order:
                for arm in key+key[::-1]:
                    trial(lib, arm, False)
            order.reverse()
        del frames, results

    fields = ('record', 'credit', 'stage', 'total', 'cpu', 'join_s', 'worker_s', 'worker_cpu_s')
    for tag in ('a', 'b', None):
        for lib in builders:
            rows = [r for r in results_log if r['lib'] == lib and (tag is None or tag == r['tape'])]
            medians = {a: {f: median(r[f] for r in rows if r['arm'] == a) for f in fields} for a in 'SF'}
            print(json.dumps(dict(median=tag or 'pooled', library=lib, per_arm=len(rows)//2, **medians),
                             allow_nan=False), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    args = cli.parse_args()
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', RAYON_NUM_THREADS='1', TRACE7_POLICY_THREADS='1')
    from circuit_panels import place_scorer
    require(place_scorer(0xf0000)['original'] == 0xf0000, 'Use the efficiency CPU mask')
    from cache_update import cached
    import peak_fusion
    with TemporaryDirectory(prefix='e1029-') as temp:
        root = Path(temp).resolve()
        stock = peak_fusion.build(root/'stock', True)
        with patch.object(peak_fusion, 'fuse', cached):
            cached_path = peak_fusion.build(root/'cached', True)
        builds = {k: (str(p), sha256(p.read_bytes()).hexdigest())
                  for k, p in [('E991', stock), ('E1014', cached_path)]}
        child = """import json, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from circuit_panels import place_scorer
assert place_scorer(0xf0000)['original'] == 0xf0000
from fast_credit_bench import compare
compare(Path(sys.argv[2]), json.loads(sys.argv[3]))"""
        subprocess.run([sys.executable, '-IB', '-u', '-c', child, HERE, args.attempt.resolve(strict=True),
                        json.dumps(builds)], check=True)
