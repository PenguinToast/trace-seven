"""E541. Freeze two dual-GPU packages for the four E538 Scratch pairs.

Use python -IB bench/neural/peer_plan.py ab (then cd) in game/, with Bun
on PATH. Add --check to rederive the original inputs without publishing.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
from ordered_curve_plan import PREFIX
import peer_fork
from peer_league import NAMES, PARENT, PEERS, ROLE_SEED, ROOT, SEEDS
import queue_peer as worker
from segment_plan import control_reference, members, read_plan, windows_json
import warm_plan as prior


BINARY = Path('.neural/linux-e534/trace7-sim')
PINS = {
    'ab': ('23c49a2feb937bc46487d020ad1cb0319f78a89405cc5f73f293635a02d1ac34',
           '803ad00f09801b3ee0b27d6bdc1aef33127bcc087ff718aaedf8a69de50325c8'),
    'cd': ('ab6e6397e451840700590f645f3b30e0c617b77b79f1ef4b91f75e4d51cb9662',
           'bd19936d244763ef5770e4dc3272ce64dc1d61eb17ff8c12d2ccc8de2412826f'),
}
WORKERS = (*prior.WORKERS[:2], 'queue_peer.py', *prior.WORKERS[2:])
ADDED = (*peer_fork.MODULES, 'peer_proof.py', 'lagged_proof.py')


def study(group):
    require(group in PINS and NAMES == ('peer-a', 'peer-b', 'peer-c', 'peer-d')
            and SEEDS == (743, 751, 757, 761) and ROLE_SEED == 743
            and worker.SEEDS == {k: (s, s) for k, s in zip(NAMES, SEEDS, strict=True)}
            and worker.PARENTS == dict.fromkeys(NAMES, PARENT)
            and worker.TREATMENT == dict(zip(NAMES, (1, 0, 1, 0)))
            and worker.ROUNDS == 40 and worker.PAST_SHA == prior.PAST_SHA
            and worker.PAST == prior.PAST and len(set(PEERS)) == 4
            and not {PARENT, prior.PAST_SHA}.intersection(PEERS), 'Invalid peer design')
    names = ['peer-'+letter for letter in group]
    plan, launch = PINS[group]
    return SimpleNamespace(
        __name__='peer_plan', TARGET=Path(f'.neural/cloud-peer-{group}-e541'),
        SEEDS={k: worker.SEEDS[k] for k in names}, PARENTS={k: PARENT for k in names},
        TREATMENT={k: worker.TREATMENT[k] for k in names}, PLAN=plan, LAUNCH=launch,
        REFERENCE=prior.REFERENCE, REGISTRATIONS=prior.REGISTRATIONS, EXE=worker.EXE, SIM=worker.SIM,
        PAST=prior.PAST, PAST_SHA=prior.PAST_SHA, ROUNDS=worker.ROUNDS, SCRIPTS=worker.SCRIPTS,
        WORKERS=WORKERS, WORKLOADS={f'{k}-{i}': worker.WORKLOADS[f'{k}-{i}'] for k in names for i in (0, 1)})


def jobs(spec):
    return [worker.job([PREFIX+'native_trial.py', '.neural/'+name, '--window-curve', '40', '--scratch',
                        prior.parent_file(name), '--past', spec.PAST, '--exe', spec.EXE]) for name in spec.SEEDS]


def overlay(spec, folder):
    base, lanes, files = read_plan(prior.TARGET)
    require(fingerprint([base, lanes, files]) == prior.PLAN and dual_queue.plan(prior.TARGET)[1] == prior.LAUNCH
            and files[prior.EXE] == prior.SIM and files[spec.PAST] == spec.PAST_SHA
            and files[prior.parent_file('warm-a')] == PARENT
            and all(files[PREFIX+k] == v for k, v in prior.SCRIPTS.items()), 'Changed E475 package')
    remove = {prior.EXE, prior.parent_file('warm-b')}
    members(prior.TARGET, base, files, overlay=folder, replace=remove)
    parent = folder/prior.parent_file('warm-a')
    raw = parent.read_bytes()
    parent.unlink()
    expected = {k: v for k, v in files.items() if k not in remove and k != prior.parent_file('warm-a')}
    require([p for p in expected if p.endswith('.pt')] == [spec.PAST], 'Unexpected reserved weights')

    def add(key, data, pin):
        path = folder/key
        require(key not in expected and digest(data) == pin, 'Unexpected '+key)
        path.parent.mkdir(exist_ok=True, parents=True)
        with path.open('xb') as f:
            f.write(data)
        expected[key] = pin

    add(spec.EXE, BINARY.read_bytes(), spec.SIM)
    for name in spec.SEEDS:
        add(prior.parent_file(name), raw, PARENT)
    for i, pin in enumerate(PEERS):
        p = ROOT/f'peer-{i}.pt'
        require(p.resolve(strict=True) == p.absolute() and p.stat().st_size <= 64 << 20, 'Invalid peer path')
        add(p.as_posix(), p.read_bytes(), pin)
    for name in ADDED:
        add(PREFIX+name, (HERE/name).read_bytes().replace(b'\r\n', b'\n'), spec.SCRIPTS[name])
    for name in peer_fork.PINS:
        key = PREFIX+name
        p = folder/key
        p.write_bytes(peer_fork.inject(name, p.read_bytes()))
        expected[key] = digest(p.read_bytes())
    require(all(expected[PREFIX+k] == v for k, v in spec.SCRIPTS.items()), 'Changed learner')
    return base, expected


def verify(spec, root, base, expected, extracted):
    plan, lanes, files = read_plan(root)
    require(files == expected and lanes == [[k] for k in spec.SEEDS]
            and plan == dict(base, inputs=plan['inputs'], jobs=jobs(spec))
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed peer assignments or input bytes')
    members(root, plan, files, overlay=extracted)
    source = extracted/'.neural/bounded-ab-source'
    reference = control_reference(source, 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS
            and len(set(spec.WORKLOADS.values())) == 2, 'Changed worker or deal schedule')
    for name in spec.SEEDS:
        raw = subprocess.check_output(['bun', source/'bench/rust/policy_probe.ts', '--seed', name+'-0',
                                       '--rounds', '40', '--shards', '1', '--shard', '0'])
        require(digest(raw) == spec.WORKLOADS[name+'-0'] == spec.WORKLOADS[name+'-1'], 'Changed paired deals')
        pairs = [r['pairs'] for r in json.loads(raw)['rounds']]
        require(digest(json.dumps(pairs, separators=(',', ':')).encode()) == spec.REGISTRATIONS,
                'Changed registration schedule')
    pins = dict(plan=fingerprint([plan, lanes, files]), launch=launch, reference=reference,
                inputs=plan['inputs'], files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], launch, reference) == (spec.PLAN, spec.LAUNCH, spec.REFERENCE),
            'Unexpected E541 pins '+str(pins))
    return pins


def build(group, check=False):
    spec = study(group)
    target = spec.TARGET
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == p.absolute() for p in
            (prior.TARGET, target, BINARY)), 'Expected local game/ checkout')
    if not check and os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        root = Path(tmp)/target.name
        folder = root/'overlay'
        base, files = overlay(spec, folder)
        if check:
            return verify(spec, target, base, files, Path(tmp)/'check')
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in jobs(spec)], files, folder/'bun')
        (root/'lanes.json').write_bytes(windows_json([[k] for k in spec.SEEDS]))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(spec, root, base, files, Path(tmp)/'check')
        folder.rename(Path(tmp)/'assembled')
        root.rename(target)
        return pins


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('group', choices=PINS)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    print(json.dumps(build(args.group, args.check), indent=2))
