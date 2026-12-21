"""E1205. Package the matched mixed-Runner controls as a separate dual queue.

From operator game/ use --preview with CPU Torch for the launch digest.
Publication requires its pin. --check verifies the package without Torch.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
import cloud_queue
from input_delta import _copy, _input, _members
import mixed_control_package as package
import response_deploy as prior
from response_deploy import BINARIES, BUN
from response_plan import BASE, FILES, canonical, digest, require
from segment_plan import windows_json
from span_window import _bind


TARGET = Path('.neural/cloud-mixed-e1205')
LAUNCH = '63737edd091f3f34968329b12578962f6eb7c8f00db60b8dd35f57621e641a2c'
INPUTS = package.INPUTS
ORDER = package.ORDER
SOURCE = '.neural/mixed-source/'
STUDY = '.neural/study/mixed/'
WORKER = SOURCE+'bench/neural/queue_mixed.py'
INVENTORY = STUDY+'inventory.json'


def jobs():
    return [dict(name=j['name'], args=[WORKER, j['origin'], str(j['replicate'])],
                 outputs=['.neural/'+j['name']]) for j in package.jobs()]


def lanes():
    return package.lanes()


def _worker():
    code = regular(HERE/'queue_mixed.py').read_bytes().replace(b'\r\n', b'\n')
    compile(code, 'queue_mixed.py', 'exec')
    return code


_target = _bind(prior._target, SOURCE=SOURCE, STUDY=STUDY)


def _manifest(inventory):
    require(digest(canonical(inventory)) == INPUTS, 'Changed 50/50 logical inventory')
    files = {_target(name): pin for name, pin in inventory.items()}
    return files | {'bun': BUN, WORKER: digest(_worker()), INVENTORY: INPUTS}


def _assemble(root):
    manifest = regular(BASE/'files.json').read_bytes()
    require(digest(manifest) == FILES and json.loads(manifest)['bun'] == BUN, 'Changed E1148 runtime manifest')
    raw = root.parent/'mixed'
    inventory = package.stage(raw, smoke=False)
    files = _manifest(inventory)
    overlay = root/'overlay'
    overlay.mkdir(parents=True)
    for name in inventory:
        dest = overlay/_target(name)
        dest.parent.mkdir(parents=True, exist_ok=True)
        regular(raw/name).rename(dest)
    (overlay/INVENTORY).write_bytes(canonical(inventory))
    (overlay/WORKER).parent.mkdir(parents=True, exist_ok=True)
    (overlay/WORKER).write_bytes(_worker())
    with _input(regular(BASE/'inputs.tar.gz')) as (source, _, _), (overlay/'bun').open('xb') as out:
        _, member = next(_members(source))
        require(member.name == 'bun' and 0 < member.size <= 128 << 20
                and _copy(source, member.size, out) == BUN, 'Changed Linux Bun')
    cloud_queue.build(root, [dict(job, inputs=[WORKER]) for job in jobs()], files, overlay/'bun')
    (root/'lanes.json').write_bytes(windows_json(lanes()))
    (root/'jobs.json').write_bytes(windows_json(json.loads((root/'jobs.json').read_bytes())))
    require(overlay.resolve(strict=True) == overlay and root.parent.resolve() == root.parent, 'Unsafe staging path')
    overlay.rename(root.parent/'assembled')


def _read(root, *, preview):
    # Reuse the E1189 transport, payload and byte-level archive checks in a
    # private namespace. Nothing overwrites the existing response campaign.
    read = _bind(prior._read, TARGET=TARGET, LAUNCH=LAUNCH, INPUTS=INPUTS, SOURCE=SOURCE,
                 STUDY=STUDY, INVENTORY=INVENTORY, jobs=jobs, lanes=lanes, _manifest=_manifest)
    return read(root, preview=preview)


def build(check=False, *, preview=False):
    publish = _bind(prior.build, TARGET=TARGET, _read=_read, _assemble=_assemble)
    return publish(check, preview=preview)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--preview', action='store_true')
    operation.add_argument('--check', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args())), sort_keys=True))
