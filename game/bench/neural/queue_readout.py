"""E593. Compare both readouts on two independent E573 tapes per GPU."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from queue_streams import EXE, SIM, WINDOWS, compact
from stream_fixture import require


def tags(slot):
    require(type(slot) is int and slot in (0, 1), 'Invalid readout slot')
    return tuple('ab'[slot]+i for i in '01')


def run(slot, windows):
    smoke = windows is not None
    exe = windows if smoke else EXE
    require(sha256(exe.read_bytes()).hexdigest() == (WINDOWS if smoke else SIM), 'Wrong E459 simulator')
    env = dict(os.environ)
    for name in ('FRAME_PACK_LIBRARY', 'TRACE7_BOARD_LIBRARY'):
        env.pop(name, None)
    if smoke:
        env['CUDA_VISIBLE_DEVICES'] = '-1'
    else:
        require(env.get('CUDA_VISIBLE_DEVICES', '').startswith('GPU-')
                and ',' not in env['CUDA_VISIBLE_DEVICES'], 'Expected one assigned device')
    with TemporaryDirectory(dir='.neural') as tmp:
        folder = Path(tmp)/'fixture'
        compact(Path.cwd(), folder)
        for tag in tags(slot):
            # Never carry recurrent state, graph caches or GPU allocations
            # from the previous tape into the next cold measurement.
            cmd = [sys.executable, '-IB', str(HERE/'readout_trial.py'), '--fixture', str(folder),
                   '--tag', tag, '--exe', str(exe)]
            if not smoke:
                cmd.append('--cuda')
            start = time.perf_counter()
            unix = time.time()
            proc = subprocess.run(cmd, env=env, capture_output=True)
            end = time.perf_counter()
            stop = time.time()
            if proc.returncode:
                sys.stderr.buffer.write(proc.stderr[-8192:])
                raise RuntimeError(f'Readout child {tag} failed with code {proc.returncode}')
            require(len(proc.stdout) < 64 << 10, 'Oversized trial output')
            result = json.loads(proc.stdout)
            require(result['tag'] == tag and result['gpu'] is (not smoke)
                    and result['simulator'] == (WINDOWS if smoke else SIM), 'Wrong readout trial')
            print(json.dumps(dict(slot=slot, start=start, end=end, unix_start=unix, unix_end=stop,
                                  trial=result), separators=(',', ':'), allow_nan=False), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    p.add_argument('--slot', type=int, choices=(0, 1), required=True)
    p.add_argument('--cpu-smoke', type=Path)
    args = p.parse_args()
    run(args.slot, args.cpu_smoke)
