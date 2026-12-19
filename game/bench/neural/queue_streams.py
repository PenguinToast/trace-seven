"""E578. Run E573 under the ordinary two-device scheduler, one study per slot."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from stream_fixture import require, SOURCE, WEIGHTS

TRIAL = HERE/'stream_trial.py'
EXE = Path('.neural/progress-e459')
SIM = '2296c4bc7dec6e2eccee0839484f624833cb5275fff93721d9ada8f3d1d050a9'
WINDOWS = '88b381ff711e6a88dfacf3a11562988a3fa7cb8c2ad02ddfa6ec6b8bca6a7191'


def order(slot):
    require(type(slot) is int and slot in (0, 1), 'Wrong stream slot')
    first, second = ('shared', 'split') if slot else ('split', 'shared')
    return ((first, False), (second, False), (second, True), (first, True))


def compact(root, dest):
    # The transport restricts Python to source directories and .pt to study
    # directories. Join exactly those inputs before the child's tree check.
    shutil.copytree(root/SOURCE, dest, symlinks=True)
    shutil.copytree(root/Path(WEIGHTS).parent, dest, symlinks=True, dirs_exist_ok=True)


def run(slot, windows):
    smoke = windows is not None
    exe = windows if smoke else EXE
    require(sha256(exe.read_bytes()).hexdigest() == (WINDOWS if smoke else SIM), 'Unexpected simulator')
    env = dict(os.environ)
    for k in ('FRAME_PACK_LIBRARY', 'TRACE7_BOARD_LIBRARY'):
        env.pop(k, None)
    if smoke:
        env['CUDA_VISIBLE_DEVICES'] = '-1'
    else:
        require(env.get('CUDA_VISIBLE_DEVICES', '').startswith('GPU-')
                and ',' not in env['CUDA_VISIBLE_DEVICES'], 'Expected one assigned GPU')
    with TemporaryDirectory(dir='.neural') as tmp:
        folder = Path(tmp)/'inputs'
        compact(Path.cwd(), folder)
        base = [sys.executable, '-IB', str(TRIAL), '--inputs', str(folder), '--exe', str(exe)]
        for mode, reverse in ([(None, False)] if smoke else order(slot)):
            args = [] if smoke else ['--cuda', mode, '--pair', 'ab'[slot]]
            if reverse:
                args.append('--reverse')
            start = time.perf_counter()
            unix = time.time()
            proc = subprocess.run(base+args, env=env, capture_output=True)
            end = time.perf_counter()
            stop = time.time()
            if proc.returncode:
                # Keep successful logs machine-readable. Preserve the original
                # exception on a rejected run, without emitting partial results.
                sys.stderr.buffer.write(proc.stderr[-8192:])
                raise RuntimeError(f'Stream child {mode} reverse={reverse} exited {proc.returncode}')
            require(len(proc.stdout) < 192 << 10, 'Unexpected stream report size')
            data = json.loads(proc.stdout)
            if smoke:
                require(data['cpu_only'] is True, 'Expected CPU rehearsal')
            else:
                require(data['mode'] == mode and data['reverse'] is reverse and data['pair'] == 'ab'[slot],
                        'Wrong child arm')
            print(json.dumps(dict(slot=slot, start=start, end=end, unix_start=unix, unix_end=stop, trial=data),
                             separators=(',', ':'), allow_nan=False), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    p.add_argument('--slot', type=int, choices=(0, 1), required=True)
    p.add_argument('--cpu-smoke', type=Path)
    args = p.parse_args()
    run(args.slot, args.cpu_smoke)
