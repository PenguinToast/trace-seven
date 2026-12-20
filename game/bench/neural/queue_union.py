"""E606. One ordered PPO comparison per device on a frozen first update."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from queue_streams import EXE, SIM, WINDOWS, compact
import stream_fixture as fixture
from stream_fixture import require

LIB = Path('.neural/libunion_pack.so')
LIB_SHA = '13faa0a64e442bc3dd7424a818c0a5cd6e4ddd9b4753aedd07196a0e858aa92b'
WIN_LIB = '4f92621b137ec1c229027901a2b22d1dd0a584863af3a9f0d7302f667ace5c75'


def run(slot, smoke, library):
    require((smoke is None) == (library is None), 'CPU rehearsal needs both Windows paths')
    gpu = smoke is None
    exe, lib = (EXE, LIB) if gpu else (smoke, library)
    require(sha256(exe.read_bytes()).hexdigest() == (SIM if gpu else WINDOWS) and
            sha256(lib.read_bytes()).hexdigest() == (LIB_SHA if gpu else WIN_LIB), 'Unrecognized simulator or layout')
    os.environ.update(CUBLAS_WORKSPACE_CONFIG=':4096:8', OMP_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1', TRACE7_POLICY_THREADS='1')
    for k in ('FRAME_PACK_LIBRARY', 'TRACE7_BOARD_LIBRARY'):
        os.environ.pop(k, None)
    if gpu:
        require(os.environ.get('CUDA_VISIBLE_DEVICES', '').startswith('GPU-')
                and ',' not in os.environ['CUDA_VISIBLE_DEVICES'], 'Expose one assigned GPU')
    else:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    from union_trial import compare
    start, unix = time.perf_counter(), time.time()
    with TemporaryDirectory(dir='.neural') as tmp:
        tree, folder = (Path(tmp).resolve()/name for name in ('input', 'fixture'))
        compact(Path.cwd(), tree)
        fixture.stage(tree, folder)
        data = compare(slot, folder, gpu, exe.resolve(strict=True), lib.resolve(strict=True))
    record = dict(slot=slot, start=start, end=time.perf_counter(), unix_start=unix, unix_end=time.time(), trial=data)
    print(json.dumps(record, separators=(',', ':'), allow_nan=False), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--slot', type=int, choices=(0, 1), required=True)
    parser.add_argument('--cpu-smoke', type=Path)
    parser.add_argument('--library', type=Path)
    args = parser.parse_args()
    run(args.slot, args.cpu_smoke, args.library)
