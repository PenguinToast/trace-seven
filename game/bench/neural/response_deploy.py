"""E1189. Bind the four Corp response forks to one retained dual-GPU queue.

From operator game/ use --preview with CPU Torch to compute the launch pin.
Publication requires that pin. --check is entirely offline and needs no Torch.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
import cloud_queue
import dual_queue
from input_delta import _copy, _input, _members
from response_plan import ACTIVE, BASE, FILES, canonical, digest, require
from segment_plan import members, read_plan, windows_json


TARGET = Path('.neural/cloud-response-e1189')
LAUNCH = '8bceefb3cf8e09bce163047550ce32700147b5a0bf49f317ca1e3ced94b782e4'
INPUTS = '8cd095b61969c0677d9f90d2568af11d807034eda80bd4369b6729b7e2a77057'
BUN = '10702245766b225e70bbf6235fd6b47214fd94b4760d00ffaed8ab0df57ac235'
SOURCE = '.neural/response-source/'
STUDY = '.neural/study/response/'
WORKER = SOURCE+'bench/neural/queue_response.py'
INVENTORY = STUDY+'inventory.json'
BINARIES = {'trace7-sim': '.neural/progress-e1147', 'libunion_pack.so': '.neural/libunion_pack.so'}
ORDER = (('a0', 'a1'), ('b1', 'b0'), ('a0', 'b0'), ('b1', 'a1'))


def jobs():
    require(set(ORDER) == {(p, r) for p in ACTIVE for r in ACTIVE[p]}, 'Changed response assignments')
    return [dict(name=f'response-{p}-{r}', args=[WORKER, p, r], outputs=[f'.neural/response-{p}-{r}'])
            for p, r in ORDER]


def lanes():
    return [[job['name'] for job in jobs()[i::2]] for i in range(2)]


def _worker():
    code = regular(HERE/'queue_response.py').read_bytes().replace(b'\r\n', b'\n')
    compile(code, 'queue_response.py', 'exec')
    return code


def _target(name):
    if name in BINARIES:
        return BINARIES[name]
    if name.startswith('source/'):
        return SOURCE+name
    require('/' not in name and name.endswith(('.json', '.pt')), 'Unexpected response input')
    return STUDY+name


def _manifest(inventory):
    require(digest(canonical(inventory)) == INPUTS, 'Changed E1188 logical inventory')
    files = {_target(name): pin for name, pin in inventory.items()}
    return files | {'bun': BUN, WORKER: digest(_worker()), INVENTORY: INPUTS}


def _assemble(root):
    import response_package
    manifest = regular(BASE/'files.json').read_bytes()
    require(digest(manifest) == FILES and json.loads(manifest)['bun'] == BUN, 'Changed E1148 runtime manifest')
    raw = root.parent/'response'
    inventory = response_package.stage(raw, smoke=False)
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
                and _copy(source, member.size, out) == files['bun'], 'Changed Linux Bun')
    cloud_queue.build(root, [dict(job, inputs=[WORKER]) for job in jobs()], files, overlay/'bun')
    (root/'lanes.json').write_bytes(windows_json(lanes()))
    (root/'jobs.json').write_bytes(windows_json(json.loads((root/'jobs.json').read_bytes())))
    require(overlay.resolve(strict=True) == overlay and root.parent.resolve() == root.parent, 'Unsafe staging path')
    overlay.rename(root.parent/'assembled')


def _read(root, *, preview):
    for name in ('inputs.tar.gz', 'jobs.json', 'files.json', 'lanes.json'):
        regular(root/name)
    plan, order, files = read_plan(root)
    _, launch, payload = dual_queue.plan(root)
    require(preview or launch == LAUNCH, 'Unsealed response launch')
    require(root.name == TARGET.name and order == lanes()
            and plan == dict(version=1, image=cloud_queue.IMAGE, inputs=plan['inputs'], jobs=jobs())
            and [p.name for p in payload] == ['inputs.tar.gz', 'jobs.json', 'queue_pack.py', 'lanes.json', 'gpu_load.py']
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(order)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed response jobs or controller')
    inventory = {name: files[path] for name, path in BINARIES.items()}
    for name, pin in files.items():
        if name.startswith(SOURCE+'source/'):
            inventory[name.removeprefix(SOURCE)] = pin
        elif name.startswith(STUDY) and name != INVENTORY:
            inventory[name.removeprefix(STUDY)] = pin
    require(files == _manifest(inventory), 'Changed response worker or transport mapping')
    members(root, plan, files)
    return dict(plan=digest(canonical([plan, order, files])), launch=launch, inputs=plan['inputs'],
                inventory=INPUTS, files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)


def build(check=False, *, preview=False):
    from relay_plan import operator_directory
    require(operator_directory(HERE.parents[1], Path.cwd()) and TARGET.resolve() == TARGET.absolute()
            and not (check and preview), 'Unexpected operator location or operation')
    if check:
        return _read(TARGET, preview=False)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Use the CPU operator')
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve(strict=True)) as tmp:
        root = Path(tmp)/TARGET.name
        _assemble(root)
        result = _read(root, preview=preview)
        if not preview:
            require(root.resolve(strict=True) == root and TARGET.resolve() == TARGET.absolute()
                    and not os.path.lexists(TARGET), 'Changed deployment path')
            root.rename(TARGET)
        return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--preview', action='store_true')
    operation.add_argument('--check', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args())), sort_keys=True))
