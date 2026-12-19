"""Freeze the two E349 orders from E312 and the checked E300 menu implementation."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
import interleave_plan as prior
import menu_pointer
from dual_report import require
from index_replicates import fingerprint
from segment_plan import members, read_plan, windows_json

TARGET = Path('.neural/cloud-menu-overlap-e349')
PLAN = '76e66ebc6236454306ddf67d8f980091a857fc8908f6664cc65ceee8194d727f'
LAUNCH = '5db5a260d9651bea407ba0ff59ce8db1a5e79642402a164cf2f67629ff04fbf3'
DRIVER = prior.PREFIX+'overlap_menu.py'
MENU = prior.PREFIX+'menu_pointer.py'
MODEL = prior.PREFIX+'model.py'
POINTER_SHA = '6dc23542f82319ba06ff9319989cbd025211e29e7c9fe1d0895e4ad2e90649f1'
ADAPTED_SHA = '3a35a1fe6342e048f2f0cd096b1a0b58b257a78201667b35e8f58e30563677dd'


def jobs():
    specs = [dict(name='menu-overlap-'+str(i), args=[DRIVER, '--order', order], outputs=[])
             for i, order in enumerate(('control-first', 'menu-first'))]
    return specs, [[s['name']] for s in specs]


def additions():
    result = {}
    for name in (DRIVER, MENU):
        path = HERE/Path(name).name
        require(path.resolve(strict=True) == path and path.is_file(), 'Expected local trial sources')
        data = path.read_bytes().replace(b'\r\n', b'\n')
        compile(data, name, 'exec')
        result[name] = data
    require(sha256(result[MENU]).hexdigest() == POINTER_SHA, 'Changed E300 kernel')
    return result


def package(root, base, manifest, scripts):
    overlay = root/'overlay'
    members(prior.TARGET, base, manifest, overlay=overlay)
    path = overlay/MODEL
    path.write_bytes(menu_pointer.inject(path.read_bytes()))
    for name, data in scripts.items():
        with (overlay/name).open('xb') as output:
            output.write(data)
    specs, groups = jobs()
    cloud_queue.build(root, [dict(j, inputs=list(scripts)) for j in specs], manifest, overlay/'bun')
    (root/'lanes.json').write_bytes(windows_json(groups))
    (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))


def verify(root, base, manifest, scripts):
    plan, lanes, files = read_plan(root)
    specs, groups = jobs()
    expected = manifest | {MODEL: ADAPTED_SHA, **{k: sha256(v).hexdigest() for k, v in scripts.items()}}
    require(plan == dict(base, jobs=specs, inputs=plan['inputs']) and lanes == groups and files == expected
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed treatment, frozen inputs or orders')
    members(root, plan, files)
    launch = dual_queue.plan(root)[1]
    key = fingerprint([plan, lanes, files])
    result = dict(plan=key, launch=launch, inputs=plan['inputs'], files=len(files))
    require((key, launch) == (PLAN, LAUNCH), 'Unexpected E349 pins ' + str(result))
    return result


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and TARGET.resolve() == Path.cwd()/TARGET
            and prior.TARGET.resolve() == Path.cwd()/prior.TARGET, 'Run from game/ with checkout-local plans')
    base, lanes, manifest = read_plan(prior.TARGET)
    require(fingerprint([base, lanes, manifest]) == prior.PLAN and dual_queue.plan(prior.TARGET)[1] == prior.LAUNCH
            and manifest[MODEL] == menu_pointer.MODEL and not {MENU, DRIVER}.intersection(manifest),
            'Changed E312 package')
    scripts = additions()
    if check:
        return verify(TARGET, base, manifest, scripts)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        package(root, base, manifest, scripts)
        result = verify(root, base, manifest, scripts)
        (root/'overlay').rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
