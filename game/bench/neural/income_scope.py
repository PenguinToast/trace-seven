"""Check the Corp income family from operator game/ on E1318's pinned engine.

Use --catalog or --tapes to emit the corresponding catalog_replay.py input.
The registry hash covers the stripped original Bun JSON bytes.
"""
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalog_revision import EXPECTED, HERE, NEW, stage
from checkpoint_window import require


def source(*options):
    require(options in ((), ('--catalog',), ('--tapes',)), 'Expected --catalog, --tapes or no options')
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Unexpected runtime')
    with TemporaryDirectory() as tmp:
        root = Path(tmp) / NEW
        require(stage(root, NEW) == EXPECTED[NEW], 'Different game archive')
        return subprocess.check_output([
            bun, '--no-install', '--no-env-file', HERE / 'offline/income_scope.ts', root, *options
        ], timeout=120).strip()


def verify():
    return {'revision': NEW, **json.loads(source())}


if __name__ == '__main__':
    if len(sys.argv) > 1:
        sys.stdout.buffer.write(source(*sys.argv[1:]) + b'\n')
    else:
        print(json.dumps(verify(), sort_keys=True))
