"""E488. Build the matched E449 evaluation replay from game/.

Run python -IB bench/neural/eval_plan.py, then repeat with --check.
Both devices use the same order. --order paired-first selects a separate
replication, with a different rendezvous and launch identity. The ten
retained checkpoint files are checked by the worker on the original host.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
from segment_plan import control_reference, members, read_plan, windows_json
import window_plan as prior


SOURCE = prior.TARGET
TARGET = Path('.neural/cloud-eval-e488')
PREFIX = '.neural/panel-source/bench/neural/'
JOBS = ('eval-a', 'eval-b')
TOKEN = '7d0d8693b1d341c1933699004ee4b592'
PLAN = 'a8f1a63241e049d33f21cb1e6c5d3337e1690c477666b1e80a1eacdf5ed0001d'
LAUNCH = '95ae550dc2a77b993f5650e4066066d295e0334e2990cdb56279e44e19ba939e'
INPUTS = '725085249512c888f08a8e104fd46c9c3d0b769834a7893c6571f4c8f06d9ace'
ORDERS = {
    'serial-first': (TARGET, TOKEN, PLAN, LAUNCH),
    'paired-first': (TARGET.with_name(TARGET.name+'-reverse'), 'eb0486372f314b8cbc0767dac5fa4218',
                     'ebc3333184593dc8cd91d9f94db1ab0f1b12e51e848f68ad9135f4c6a8e334c9',
                     '8ca00adad6902d62c101c1225860d2cf7a05d82650a24e15cbb3aaed1d85f90d'),
}
SCRIPTS = {
    'paired_panels.py': 'b9a5ad470df99b58840d2302c7fe40eb3d1dc6cc861377f10f59bba310cc0d97',
    'queue_eval.py': '7b948b2e372c9e81c3fe999a83148111380ba04b60c0b2e126af13bf8068c5f5',
}


def jobs(order='serial-first'):
    token = ORDERS[order][1]
    specs = [dict(name=name, args=[PREFIX+'queue_eval.py', '--slot', str(i), '--token', token, '--order', order],
                  outputs=['.neural/'+name]) for i, name in enumerate(JOBS)]
    return specs, [[name] for name in JOBS]


def scripts():
    extra = {}
    for name, pin in SCRIPTS.items():
        path = HERE/name
        require(path.resolve(strict=True) == path and path.is_file(), 'Expected a local evaluation worker')
        data = path.read_bytes().replace(b'\r\n', b'\n')
        require(digest(data) == pin, 'Changed E488 worker '+name)
        compile(data, name, 'exec')
        extra[PREFIX+name] = data
    return extra


def verify(root, base, manifest, order):
    plan, lanes, files = read_plan(root)
    specs, groups = jobs(order)
    require(plan == dict(base, inputs=INPUTS, jobs=specs) and lanes == groups and files == manifest
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed E488 job, assignment or source files')
    with tempfile.TemporaryDirectory(dir=root.parent.resolve()) as tmp:
        members(root, plan, files, overlay=Path(tmp), replace={'bun', '.neural/long-d/horizon-past.pt'})
        reference = control_reference(Path(tmp)/'.neural/bounded-ab-source', 'controls.py')
        require(reference == prior.REFERENCE, 'Changed E449 control source')
    _, launch, payload = dual_queue.plan(root)
    require([p.name for p in payload[2:]] == ['queue_pack.py', 'lanes.json', 'gpu_load.py'],
            'Unexpected E488 launcher dependencies')
    pins = dict(plan=fingerprint([plan, lanes, files]), launch=launch, inputs=plan['inputs'],
                files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size, order=order, reference=reference)
    require((pins['plan'], launch) == ORDERS[order][2:], 'Unexpected E488 pins '+str(pins))
    return pins


def build(check=False, order='serial-first'):
    target = ORDERS[order][0]
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (SOURCE, target)),
            'Expected game/ and local study folders')
    base, groups, files = read_plan(SOURCE)
    require(fingerprint([base, groups, files]) == prior.PLAN and dual_queue.plan(SOURCE)[1] == prior.LAUNCH,
            'Changed E449 input or launcher')
    # Preserve the exact tree paired_panels.inputs hashes. Keep the two
    # adapters beside one another outside it. No simulator or training parent.
    keep = {k: v for k, v in files.items() if k.startswith('.neural/bounded-ab-source/')}
    require(fingerprint(keep) == '9ad6a0dd0403e5a1b9e9e394375d1902fdc7ab73b3872e33beca7ad0cf4f81b6',
            'Wrong frozen evaluation sources')
    keep.update({k: files[k] for k in ('bun', '.neural/long-d/horizon-past.pt')})
    extra = scripts()
    manifest = keep | {k: digest(data) for k, data in extra.items()}
    if check:
        members(SOURCE, base, files)
        return verify(target, base, manifest, order)
    if os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        root = Path(tmp)/target.name
        overlay = root/'overlay'
        members(SOURCE, base, files, overlay=overlay, replace=files.keys()-keep.keys())
        for name, data in extra.items():
            out = overlay/name
            out.parent.mkdir(parents=True, exist_ok=True)
            with out.open('xb') as worker:
                worker.write(data)
        specs, groups = jobs(order)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in specs], manifest, overlay/'bun')
        (root/'lanes.json').write_bytes(windows_json(groups))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, base, manifest, order)
        overlay.rename(Path(tmp)/'assembled')
        root.rename(target)
        return pins


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    parser.add_argument('--order', choices=ORDERS, default='serial-first')
    opt = parser.parse_args()
    print(json.dumps(build(opt.check, opt.order), indent=2, allow_nan=False))
