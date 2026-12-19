"""E532. Two independent ordered Scratch learners per GPU, with and without cached card tables."""
import argparse
import json
import os
from pathlib import Path
import sys
import tempfile
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lean_actor
import queue_integrated as base
from queue_integrated import digest, require


def order(slot):
    require(type(slot) is int and slot in (0, 1), 'unexpected lean device')
    return ('lean', 'control') if slot else ('control', 'lean')


def phase(slot, arm, exe, smoke):
    # CPU tests exercise the recording and comparison paths. Only a CUDA
    # learner can collect data via the two sets of captured graphs.
    mode = 'submit' if smoke else 'both'
    enabled = arm == 'lean' and not smoke
    flags = base.flags(mode) + (['--lean-actor'] if enabled else [])
    with tempfile.TemporaryDirectory(prefix='lean-', dir='.neural') as tmp:
        root = Path(tmp)
        with patch.object(base, 'flags', return_value=flags):
            result = base.phase(root, slot, mode, exe, smoke)
        for lane in result['lanes']:
            directory = root/f"lane{lane['slot']}"
            args = json.loads((directory/'args.json').read_bytes())
            require(args.get('lean_actor', False) is enabled, 'wrong actor setting')
            for row in lane['updates']:
                raw = (directory/('%04d.ready.json' % row['iteration'])).read_bytes()
                marker = json.loads(raw)
                proof = row['timing']['lean_actor']
                require(digest(raw) == row['receipt_sha256']
                        and marker['identity']['args'][-len(flags):] == flags
                        and marker['log'][-1]['lean_actor'] == proof
                        and (proof is not None) == enabled, 'wrong receipt or missing lean coverage')
                if enabled:
                    lean_actor.verify(row['routes']['ordered_actor'], proof)
        return dict(result, arm=arm)


if __name__ == '__main__':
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
        print(json.dumps(phase(args.slot, arm, exe, smoke), allow_nan=False), flush=True)
