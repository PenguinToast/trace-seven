"""E919. Compare E917 fused staging to E856 packing while games finish.

Run from the operator game directory with the E917 CPU setup and the
verified E849 attempt. The delay is per nonempty frame, in milliseconds.
The accepted tapes and synthetic policy outputs are reused in both arms.
"""
import argparse
import ctypes as ct
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import peak_fusion as fusion
from stream_fixture import require


def fused_trial(replay, frames, results, delay, path):
    """Read the two maxima while the owning table is live. Never reuse a prior pair."""
    run, free = replay.stream._bindings(path)
    read = fusion.reader(path)
    peaks = (ct.c_size_t * 2)()
    captured = None
    used = False

    def build(*args):
        nonlocal captured
        require(captured is None, 'Second table owner')
        handle = run(*args)
        if handle:
            if read(handle, peaks) != 1:
                free(handle)
                raise ValueError('Missing original counts')
            captured = list(peaks)
        return handle

    def ready(sequences):
        nonlocal used
        require(not used and captured is not None and len(sequences) == 864, 'Wrong count lifetime')
        used = True
        return captured

    with patch.object(replay.stream, '_bindings', return_value=(build, free)), patch.object(replay, 'peaks', ready):
        result = replay.trial(frames, results, False, delay, 'cpu')
    require(used, 'Missed original counts')
    return result


def compare(attempt, library, delays):
    import torch
    torch.set_num_threads(1)
    import completed_replay as replay
    require(not torch.cuda.is_available(), 'Expected CPU only')
    fusion.probe(library)
    for arm, order in (('a', 'FOOF'), ('b', 'OFFO')):
        frames, results = replay.capture(attempt, arm)
        require([r['i'] for r in results] == list(range(432)) and not frames[-1][3]
                and len(frames) == replay.EXPECTED[arm]['frames']+1, 'Wrong deal order')
        def trial(code, ms):
            proof, times = (fused_trial(replay, frames, results, ms/1000, library) if code == 'F'
                            else replay.trial(frames, results, True, ms/1000, 'cpu'))
            require(proof == replay.EXPECTED[arm], 'Changed staging or trajectory evidence')
            if code == 'O':
                times['ready'] = times.pop('completed')['ready']
            return times

        for name in order[:2]:
            trial(name, 0)
        for delay in delays:
            for code in order:
                stats = trial(code, delay)
                print(json.dumps(dict(arm=arm, mode=code, ms=delay, **stats), allow_nan=False), flush=True)
        del frames, results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--delay-ms', type=int, nargs='+', default=[5])
    args = parser.parse_args()
    require(all(0 <= n <= 20 for n in args.delay_ms), 'Expected a delay up to 20 ms')
    with TemporaryDirectory(prefix='e919-') as tmp:
        library = fusion.build(Path(tmp).resolve()/'fused', True)
        code = """import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import fused_replay
fused_replay.compare(Path(sys.argv[2]),Path(sys.argv[3]),list(map(int,sys.argv[4:])))"""
        env = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', TRACE7_POLICY_THREADS='1', RAYON_NUM_THREADS='1',
                   OPENBLAS_NUM_THREADS='1', MKL_NUM_THREADS='1', OMP_NUM_THREADS='1')
        subprocess.run([sys.executable, '-IB', '-c', code, fusion.HERE, args.attempt.resolve(strict=True),
                        library, *map(str, args.delay_ms)], env=env, check=True)
