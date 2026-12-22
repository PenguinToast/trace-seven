"""E1318. Inspect exact-key replay and independently play the complete expanded grid.

From operator game/, use catalog_revision.py drift or
catalog_revision.py play NEW_OUTPUT. Keep the old E1254 reference in the
standard refresh record. Report changes relative to E1292 separately.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_drift
from checkpoint_window import regular, require
from span_window import _bind
from trigger_ready import HERE, OLD, NEW, EXPECTED

TAPE = 'c10847cf026c0af90a5f36183771cca2455c0de31b078f2123408885bc2a95bb'
PRIOR = Path('.neural/expanded-refresh-e1292/games.json')
stage = _bind(catalog_drift.stage, OLD=OLD, NEW=NEW)


def prior():
    tape = regular(PRIOR.absolute()).read_bytes()
    require(sha256(tape).hexdigest() == TAPE, 'Changed E1292 games')
    return json.loads(tape)


def drift(bun):
    prior()
    with TemporaryDirectory() as tmp:
        roots = [Path(tmp) / rev for rev in (OLD, NEW)]
        for root in roots:
            require(stage(root, root.name) == EXPECTED[root.name], 'Unexpected game archive')
        report = json.loads(subprocess.check_output([
            bun, '--no-install', '--no-env-file', HERE/'offline/catalog_drift.ts', *roots, PRIOR.absolute()
        ], cwd=HERE.parents[2], timeout=1200))
        prior()
        return report


def play(output):
    import catalog_refresh as refresh
    before = prior()
    # Keep E1292's original checkpoint, action RNG, registrations and checks.
    # Only the successor engine changes. None of the tape decisions are forced.
    check = _bind(refresh.current, NEW=NEW, EXPECTED=EXPECTED)
    run = _bind(refresh.run, NEW=NEW, EXPECTED=EXPECTED, stage=stage, current=check)
    report = run(output)
    tape = regular(output.absolute()/'games.json').read_bytes()
    after = json.loads(tape)
    require(sha256(tape).hexdigest() == report['tape'] and report['current'] == NEW and
            before['pairs'] == after['pairs'] and len(after['pairs']) == report['games'] == 102,
            'Changed panel')
    changes = {k: [i for i, (a,b) in enumerate(zip(before['ends'], after['ends'], strict=True)) if a[k] != b[k]]
               for k in ('winner', 'digest', 'steps', 'passes')}
    changes['indices'] = [i for i, (a,b) in enumerate(zip(before['choices'], after['choices'], strict=True)) if a != b]
    return dict(prior=TAPE, new=report['tape'], changes=changes,
                games=report['games'], steps=report['steps'], observations=report['observations'])


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    commands = cli.add_subparsers(dest='mode', required=True)
    commands.add_parser('drift')
    commands.add_parser('play').add_argument('output', type=Path)
    args = cli.parse_args()
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Unexpected runtime')
    result = drift(bun) if args.mode == 'drift' else play(args.output)
    print(json.dumps(result, sort_keys=True, allow_nan=False))
