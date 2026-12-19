"""Package E392 from the frozen E367 engine and the audited E385 Linux binary."""
import argparse
from dataclasses import dataclass
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import compact_recent_plan as recent
import dual_queue
from dual_report import digest, require
from horizon_spec import HORIZON
from index_replicates import fingerprint
import panel_pair_plan as panel
from queue_lagged import PAIRS, SIM, WORKER, WORKLOADS
from segment_plan import members, read_plan, windows_json


TARGET = Path('.neural/cloud-rotation-e392')
SOURCE = recent.SOURCE
BINARY = Path('.neural/linux-e385/trace7-sim')
EXE = '.neural/progress-e385'
PREFIX = '.neural/bounded-ab-source/bench/neural/'
MODULES = ('lagged_trial.py', 'lagged_credit.py', 'lagged_actors.py')
PAYLOAD = (*recent.WORKERS[:2], 'queue_lagged.py', 'lagged_proof.py', *recent.WORKERS[2:])
PLAN = '466b0c412cd74d4bc374c350ce3163a4caf6a24aca374bd5ff1e8bcc1d793ba3'
LAUNCH = '7e30fab3903a5f4f705e39b508e9f9ee0bef0f6655503e2a53e3561d22654d31'


@dataclass(frozen=True)
class Rotation:
    target: Path
    binary: Path
    exe: str
    sim: str
    worker: str
    pairs: dict
    workloads: dict
    option: str
    modules: tuple
    payload: tuple
    plan: str
    launch: str


SYMMETRIC = Rotation(TARGET, BINARY, EXE, SIM, WORKER, PAIRS, WORKLOADS,
                     '--rotation-order', MODULES, PAYLOAD, PLAN, LAUNCH)


def jobs(source, v=SYMMETRIC):
    result = []
    for job, (name, (_, order)) in zip(panel.jobs(source), v.pairs.items(), strict=True):
        root = '.neural/'+name
        args = job['args']
        require(args[4::2] == ['--scratch', '--past', '--exe'] and args[-1] == HORIZON.exe,
                'Unexpected sources')
        cmd = [args[0], root, v.option, order[0]+'-first', *args[4:-1], v.exe]
        result.append(dict(name=name, args=cmd, outputs=[root, root+'-controls']))
    return result


def modules(v):
    for name in v.modules:
        path = HERE/name
        require(path.resolve(strict=True) == path and path.is_file(), 'Non-regular learner input')
        data = path.read_bytes().replace(b'\r\n', b'\n')
        compile(data, name, 'exec')
        yield PREFIX+name, data


def expected(files, v=SYMMETRIC):
    native = PREFIX+'native.py'
    require(files[native] == 'fcf66cd07cddd34d5b120b855812967886092ae88872db5798472be05c424607'
            and v.exe not in files and HORIZON.exe in files
            and all(PREFIX+k not in files for k in v.modules), 'Unexpected training source')
    result = files.copy()
    del result[HORIZON.exe]
    result.update({native: v.worker, v.exe: v.sim})
    result.update({k: digest(data) for k, data in modules(v)})
    return result


def assemble(root, base, files, v, inject):
    overlay = root/'overlay'
    members(SOURCE, base, files, overlay=overlay, replace={HORIZON.exe})
    require(v.binary.resolve(strict=True) == v.binary.absolute(), 'Changed binary location')
    data = v.binary.read_bytes()
    require(digest(data) == v.sim, 'Unknown rotation simulator')
    (overlay/v.exe).write_bytes(data)
    native = overlay/PREFIX/'native.py'
    native.write_bytes(inject(native.read_bytes()))
    for name, source in modules(v):
        with (overlay/name).open('xb') as f:
            f.write(source)
    cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in jobs(base['jobs'], v)],
                      list(expected(files, v)), overlay/'bun')
    (root/'lanes.json').write_bytes(windows_json([[k] for k in v.pairs]))
    (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))


def verify(root, base, files, v=SYMMETRIC):
    plan, groups, actual = read_plan(root)
    require(plan == dict(base, inputs=plan['inputs'], jobs=jobs(base['jobs'], v))
            and groups == [[k] for k in v.pairs] and actual == expected(files, v)
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(actual, sort_keys=True).encode(),
            'Changed learner, decks, assignments or engine')
    members(root, plan, actual)
    _, launch, payload = dual_queue.plan(root)
    require(tuple(f.name for f in payload[2:]) == v.payload and v.pairs.keys() == v.workloads.keys(),
            'Changed harness or missing schedule')
    pins = dict(plan=fingerprint([plan, groups, actual]), launch=launch, inputs=plan['inputs'],
                files=len(actual), simulator=v.sim, reference=HORIZON.reference)
    require((pins['plan'], launch) == (v.plan, v.launch), 'Unexpected '+v.target.name+' pins '+str(pins))
    return pins


def build(check=False, *, variant=SYMMETRIC, inject=None):
    target = variant.target
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd()/SOURCE
            and target.resolve() == Path.cwd()/target, 'Run from game/ with checkout-local packages')
    base, groups, files = read_plan(SOURCE)
    require(fingerprint([base, groups, files]) == HORIZON.manifest
            and dual_queue.plan(SOURCE)[1] == HORIZON.launch, 'Changed E367 source')
    if check:
        members(SOURCE, base, files)
        return verify(target, base, files, variant)
    if os.path.lexists(target):
        raise FileExistsError(target)
    if inject is None:
        from lagged_trial import inject
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        root = Path(tmp)/target.name
        assemble(root, base, files, variant, inject)
        pins = verify(root, base, files, variant)
        (root/'overlay').rename(Path(tmp)/'assembled')
        root.rename(target)
        return pins


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--check', action='store_true')
    print(json.dumps(build(p.parse_args().check), indent=2))
