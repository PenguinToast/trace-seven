"""E355. Compare the stock board with the guarded joint adjoint under E349 overlap.

Keep E349's 'menu' label on the wire. The E355 reader names it 'joint'.
Require device parity in a separate process before starting either timer.
"""
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import overlap_menu as trial

COVERAGE = dict(narrow=1235, wide=173, joint_slots=133297376, stock_slots=26772992)
PROOF = dict(experiment='E355', guard=32, precision=['fp32', 'bf16'], device='cuda', expected_per_gpu_run=COVERAGE)


def coverage(counts, smoke):
    if not smoke:
        trial.require(dict(counts) == COVERAGE, 'Unexpected joint adjoint coverage')
    else:
        trial.require(counts['narrow'] > 0 and counts['joint_slots'] > 0, 'Missing sparse gradient path')


def child(original, folder, slot, smoke):
    if folder.parent.name == 'control':
        return original(folder, slot, smoke)

    import board_device

    joint = board_device.joint
    counts = Counter()

    def record(pieces, source, *args, **kwargs):
        wide = source.size(1) >= board_device.WIDE
        counts['wide' if wide else 'narrow'] += 1
        counts['stock_slots' if wide else 'joint_slots'] += pieces.size(0)*pieces.size(1)
        return joint(pieces, source, *args, **kwargs)

    with patch.object(board_device, 'joint', record), patch.object(trial.menu, 'menu_reads', board_device.board_reads):
        original(folder, slot, smoke)
    coverage(counts, smoke)


def main():
    if '--child' in sys.argv:
        # Only the child substitutes training. Keep the E349 timers, two-pass
        # population digest, actions, audit, losses and optimizer proofs.
        original = trial.child

        def checked(*args):
            return child(original, *args)

        with patch.object(trial, 'child', checked):
            trial.main()
        return
    smoke = '--cpu-smoke' in sys.argv
    args = [sys.executable, '-B', str(HERE/'test_board_device.py')]
    result = subprocess.run(args if smoke else [*args, '--cuda'], stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=120)
    if result.returncode:
        raise RuntimeError('Board device preflight failed ' + result.stdout.decode(errors='replace')[-1000:])
    print(json.dumps(dict(PROOF, device='cpu') if smoke else PROOF), flush=True)
    with patch.object(trial, '__file__', __file__):
        trial.main()


if __name__ == '__main__':
    main()
