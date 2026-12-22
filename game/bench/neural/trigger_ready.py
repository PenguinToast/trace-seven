"""Compare two real engines' optional bypass triggers without touching training inputs."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import catalog_drift
from checkpoint_window import require
from span_window import _bind

OLD = catalog_drift.NEW
NEW = '3dff217688d94f8bf1ce5155fdbf7887e92825a1'
EXPECTED = {
    OLD: catalog_drift.EXPECTED[OLD],
    NEW: (673, '2371ed98f11d02ab2a9cdd9a8b21f1e800856e9ddd3a94a827c810fd8e884b5d'),
}


def verify():
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Unexpected runtime')
    stage = _bind(catalog_drift.stage, OLD=OLD, NEW=NEW)
    with TemporaryDirectory() as tmp:
        roots = [Path(tmp) / rev for rev in (OLD, NEW)]
        for root in roots:
            require(stage(root, root.name) == EXPECTED[root.name], 'Different game archive')
        script = HERE / 'offline/trigger_ready.ts'
        return json.loads(subprocess.check_output([bun, '--no-install', '--no-env-file', script, *roots],
                                                  timeout=60))


if __name__ == '__main__':
    print(json.dumps(verify(), sort_keys=True))
