"""E388. Keep E349's wire format and schedules, replacing only catalogue reads.

The child emits one full board/menu count after both backwards. The reader
renames the historical "menu" arm to "bags". No policy or checkpoint change
is permitted, including on the first timed update.
"""
import json
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import overlap_menu as trial


PROOF = dict(experiment='E388', device='cuda', catalogue='fp32', position_bits=18, dummy_rows=128)


def main():
    if '--child' in sys.argv:
        import catalogue_bags
        with patch.object(trial.menu, 'menu_reads', catalogue_bags.catalogue_reads):
            trial.main()
        return
    smoke = '--cpu-smoke' in sys.argv
    args = [sys.executable, '-B', str(HERE/'test_catalogue_bags.py')]
    result = subprocess.run(args if smoke else [*args, '--cuda'], stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=120)
    if result.returncode:
        raise RuntimeError('Catalogue parity failed ' + result.stdout.decode(errors='replace')[-1400:])
    print(json.dumps(dict(PROOF, device='cpu') if smoke else PROOF), flush=True)
    with patch.object(trial, '__file__', __file__):
        trial.main()


if __name__ == '__main__':
    main()
