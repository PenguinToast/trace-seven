"""E859. Stage the next course only from both complete E851 archives.

Use --preview with the terminal attempt to compute the two new pins in
temporary storage. Publication and subsequent readbacks require both pins.
"""
import argparse
import json
import os
import subprocess
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
import circuit_plan as source
from circuit_plan import PREFIX, TABLE, read_plan, members, digest, require
import cloud_queue
import completed_overlay
import dual_queue
from queue_relay import EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_parents as parents
import relay_registration as registration
from relay_registration import REGISTRATIONS
import relay_rule as adapter
from span_window import _bind


TARGET = Path('.neural/cloud-relay-e859')
BINARY = Path('.neural/linux-e869/trace7-sim')
WORKERS = (*source.WORKERS[:2], *cloud_queue.RELAY_WORKERS, *source.WORKERS[2:])
REFERENCE = '73c9e9a676eb7f5b78550dba738612fd226e971b0ad14bd71abbfef6d3d14a8e'
# Typed choices and structured seat evidence. Keep E851's indexed deal
# generator and compact-9 observation contract for the continuing optimizers.
FROZEN = '.neural/bounded-ab-source/'
SOURCES = {
    'ai/simulation/position.ts': 'a7cc3622e7fe61ad70496b124110b96631d506c897c86754f1dfb97eb38eb53c',
    'bench/neural/options.ts': '78e08349b6496131af341046ad06bacca67a70b207d706b31cd7ccba341c7223',
    'bench/neural/planning.ts': '43dff39e1383bf57359e6a9e99d612400887d2ac5e730ab344761062c0c5be92',
    'bench/neural/refine.ts': 'dc8ef6f0dc98c5b9156e5e233acba4cb1d3da55635d53ae0640b798ad6f9166b',
    'bench/neural/sim.ts': 'b14d131b4425492729a8a4b91f2a38226bb85cea8a441b1c5ea522afc7c6d440',
    'bench/neural/worlds.ts': '125d9cd62b74410d16c473ddfbad5a42fe59f7b3a2062c79fa52fad282d40955',
    'bench/rust/audit.ts': '280743d23a57a4c51a3d674fd94ca7ab5ba6ae1e2f648cb045c0388fc255cd21',
    'bench/rust/captions.ts': '8100977abe79c8b495e7f0b1d0c5e5c5e6426b8d0c9713b41b2c512da6fc8c8b',
    'bench/rust/policy.ts': '6630fb04756aeba2210b1c2e7da0a0658cee47a7326a038d358317b06e68ee60',
    'bench/rust/tensor.ts': 'a7b19f152678a0d51db74febcca6f6acb8401daeead59d015982af54c3d7f818',
    'bench/rust/compact_titles.json': 'f38c6911c070cbc8959b10d8be5717976c438b6844babb6c81dbfcedc74342f2',
    'bench/neural/controls.py': '7e7087788abdfb474eda9beeb8cbf8beca361665af3265241219f94523a7402f',
}
# A launch committed before the four terminal SHA-256s exist could only
# refer to provisional weights. A preview never sets these values.
PLAN = 'e5083cecbbbd591dba3c92c2d33c9f2040745660f91aa92392dbfb47d85a3d62'
LAUNCH = 'e1ba6264c93b00fd15486dfbbb9feb0905ae0f637d09920e956a4cbb7586f5e1'


jobs = _bind(source.jobs, job=job, SEEDS=SEEDS, EXE=EXE)
paths = _bind(source.paths, SEEDS=SEEDS)


def evidence(folder, expected):
    """Pin both the new semantic inputs and their control-cache identity."""
    updated = expected.copy()
    for name, sha in SOURCES.items():
        key = FROZEN+name
        target = folder/key
        if name == 'bench/neural/controls.py':
            old = b"'bench/rust/preview.json',"
            original = regular(target).read_bytes()
            require(original.count(old) == 1, 'Unexpected control sources')
            data = original.replace(old, old+b" 'bench/rust/compact_titles.json',")
        else:
            data = regular(HERE.parents[1]/name).read_bytes().replace(b'\r\n', b'\n')
        require(digest(data) == sha, 'Unreviewed evidence input '+name)
        with target.open('wb' if key in updated else 'xb') as dest:
            dest.write(data)
        updated[key] = sha
    return updated


def overlay(folder, manifest, blobs):
    """Keep immutable E851 inputs except the four parents and the reviewed delta."""
    _, _, prior_pins = source._sealed(source.TARGET)
    base, _, files = read_plan(source.TARGET)
    require((source.PLAN, source.LAUNCH) == (parents.PLAN, parents.LAUNCH)
            and prior_pins['native.py'] == parents.WORKER
            and registration.START == source.registration.START + source.ROUNDS,
            'Unexpected training predecessor')
    starts = parents.decode(manifest, digest(manifest))
    old = {source.EXE, TABLE, PREFIX+'warm_rate.py', PREFIX+'circuit_pins.json',
           *(path for _, _, path in source.paths())}
    require({k for k in files if k.endswith('.pt')} == {PAST, *(path for _, _, path in source.paths())},
            'Unexpected weight in E851 archive')
    members(source.TARGET, base, files, overlay=folder, replace=old)
    expected = completed_overlay.stage(folder, {k: v for k, v in files.items() if k not in old})
    expected = evidence(folder, expected)
    changes = {EXE: regular(BINARY).read_bytes(), TABLE: registration.table(),
               PREFIX+'warm_rate.py': adapter.binding(manifest),
               PREFIX+'circuit_pins.json': parents.canonical(scripts(manifest))}
    for module in (adapter, registration, parents):
        path = Path(module.__file__)
        changes[PREFIX+path.name] = regular(path).read_bytes().replace(b'\r\n', b'\n')
    for name, lane, path in paths():
        parents.admit(starts[name][lane], name, lane, blobs[name][lane])
        changes[path] = blobs[name][lane]
    require(digest(changes[EXE]) == SIM and expected.keys().isdisjoint(changes),
            'Changed actor or duplicate relay input')
    for name, data in changes.items():
        if name.endswith('.py'):
            compile(data, name, 'exec')
        path = folder/name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(data)
        expected[name] = digest(data)
    return base, expected


_read_course = _bind(source._read, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration, REFERENCE=REFERENCE)


def _read(root):
    result, course, pins = _read_course(root)
    files = json.loads((root/'files.json').read_bytes())
    require(files[completed_overlay.SIDE] == completed_overlay.PIN, 'Changed completion library')
    require(all(files[FROZEN+k] == sha for k, sha in SOURCES.items()), 'Changed evidence or controls')
    return result, course, pins


assemble = _bind(source.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
verify = _bind(source.verify, REFERENCE=REFERENCE, registration=registration, REGISTRATIONS=REGISTRATIONS,
               WORKLOADS=WORKLOADS, __name__=__name__)


def _sealed(root):
    result, course, pins = _read(root)
    require((result['plan'], result['launch']) == (PLAN, LAUNCH), 'Unverified relay package')
    return result, course, pins


def course(root):
    return _sealed(root)[1]


def script_pins(root):
    return _sealed(root)[2]


def operator_directory(source, cwd):
    """A linked source worktree can serve its own explicitly named primary operator."""
    if cwd == source:
        return True
    owner = os.environ.get('TRACE7_OPERATOR_GAME')
    if (not owner or Path(owner) != cwd or cwd.name != 'game' or source.name != 'game'
            or not (cwd.parent/'.git').is_dir() or not (source.parent/'.git').is_file()):
        return False
    # Do not use an inherited Git directory as proof of membership.
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith('GIT_')}
    info = subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--show-toplevel', '--git-common-dir'],
        cwd=source, env=env, text=True).splitlines()
    return (len(info) == 2 and Path(info[0]) == source.parent and Path(info[1]) == cwd.parent/'.git'
            and Path(info[1]).resolve(strict=True) == Path(info[1]))


def build(attempt=None, check=False, deals=False, *, preview=False):
    require(operator_directory(HERE.parents[1], Path.cwd()) and TARGET.resolve() == TARGET.absolute()
            and not (preview and check), 'Unexpected location or operation')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = TARGET if check else Path(tmp)/TARGET.name
        if check:
            if attempt is not None:
                raw, _ = parents.seal(attempt)
                require(regular(root/'origins.json').read_bytes() == raw, 'Changed source report')
        else:
            require(attempt is not None, 'Expected both final E851 archives')
            assemble(root, *parents.seal(attempt))
        result = (_read if preview else _sealed)(root)[0]
        verify(root, Path(tmp)/'verify', deals)
        if not preview and not check:
            root.rename(TARGET)
        return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
