"""E520. Compare independent CUDA contexts and private MPS on E470's combined path."""
import argparse
from contextlib import nullcontext
import json
import os
from pathlib import Path
import sys
import tempfile
import time
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import queue_integrated as base
from queue_integrated import digest, require

ARMS = ('ordinary', 'mps')


def order(slot):
    require(type(slot) is int and slot in (0, 1), 'invalid GPU slot')
    return ARMS[::-1] if slot else ARMS


def phase(slot, arm, exe, smoke):
    import duplex_worker
    import mps_session

    require(arm in ARMS, 'unknown scheduling comparison')
    original = duplex_worker.run
    mode = 'submit' if smoke else 'both'
    with tempfile.TemporaryDirectory(prefix='contexts-', dir='.neural') as folder:
        timing = {}

        def measured(*args, **kwargs):
            require(not timing, 'duplicate duplex call')
            timing.update(start=time.time())
            begin = time.monotonic()
            with (nullcontext() if smoke else mps_session.Session(arm == 'mps')) as session:
                clock = original(*args, session=session, **kwargs)
            timing.update(seconds=time.monotonic()-begin, end=time.time(),
                          proof=None if smoke else session.proof())
            return clock

        with patch.object(duplex_worker, 'run', measured):
            result = base.phase(Path(folder), slot, mode, exe, smoke)
        require(timing['seconds'] >= result['clock']['seconds'], 'missing session interval')
        return dict(result, scheduling=arm, session=timing)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--slot', type=int, choices=(0, 1), required=True)
    parser.add_argument('--cpu-smoke', type=Path)
    args = parser.parse_args()
    smoke = args.cpu_smoke is not None
    exe = args.cpu_smoke if smoke else base.EXE
    os.environ.update(TRACE7_POLICY_THREADS='2' if smoke else '6', OMP_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1', CUBLAS_WORKSPACE_CONFIG=':4096:8')
    if smoke:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    require(digest(exe.read_bytes()) == (base.WINDOWS if smoke else base.SIM), 'wrong simulator')
    for arm in order(args.slot):
        data = phase(args.slot, arm, exe, smoke)
        print(json.dumps(data, allow_nan=False, separators=(',', ':')), flush=True)


if __name__ == '__main__':
    main()
