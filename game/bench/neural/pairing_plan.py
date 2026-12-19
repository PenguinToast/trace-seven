"""Build and check the E494 matched registration curriculum. Run from game/ with Bun.

The frozen E428 transfer and evaluation parents stay unchanged. Take only the
measured training implementation from E470, never its test schedules or weights.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import integrated_plan
import ordered_curve_plan as original
import pairing_probe
from pairing_settings import RATINGS, SCRIPTS, WORKLOADS
from queue_pairing import EXE, ROUNDS, SEEDS, SIM, TREATMENT, job
from segment_plan import control_reference, members, read_plan, windows_json
import window_plan


TARGET = Path('.neural/cloud-pairing-e494')
BINARY = Path('.neural/linux-e489/trace7-sim')
REGISTRATIONS = original.REGISTRATIONS
WORKERS = (*window_plan.WORKERS[:2], 'queue_pairing.py', 'pairing_settings.py', 'pairing_probe.py',
           *window_plan.WORKERS[2:])
PLAN = 'fd4ddde7e18b9283f31ca25a27dd7b43d06b81cd199bf7147ae38652542cd591'
LAUNCH = '39cfc65ee62e39ebd3414b7d65f21e5d782ed3e1002d672289d09a0e8bc7ac99'
REFERENCE = '305bd4bfa4503709707b67836a29b2cfccac74ede26fa8429bd09621373beb0b'


def jobs(source):
    result = []
    for old, name in zip(source, SEEDS, strict=True):
        args = old['args']
        require(args[0] == original.PREFIX+'native_trial.py' and args[2:4] == ['--ordered-curve', '40']
                and args[-1] == original.EXE, 'Changed E428 job')
        result.append(job([args[0], '.neural/'+name, '--window-curve', *args[3:-1], EXE]))
    return result


def overlay(folder):
    def pinned(source):
        config, groups, files = read_plan(source.TARGET)
        require(fingerprint([config, groups, files]) == source.PLAN
                and dual_queue.plan(source.TARGET)[1] == source.LAUNCH, 'Changed source package')
        return config, files

    base, files = pinned(original)
    fast, scripts = pinned(integrated_plan)
    prefix = original.PREFIX
    take = {prefix+k: sha for k, sha in SCRIPTS.items()}
    require(files[original.EXE] == original.SIM and EXE not in files
            and all(files[prefix+k] == v for k, v in original.SCRIPTS.items())
            and all(scripts[k] == v for k, v in take.items()), 'Changed E428 or E470 training source')
    members(original.TARGET, base, files, overlay=folder, replace={original.EXE, *take})
    members(integrated_plan.TARGET, fast, scripts, overlay=folder, replace=scripts.keys()-take.keys())
    binary = integrated_plan.read(BINARY)
    require(binary.startswith(b'\x7fELF') and digest(binary) == SIM, 'Expected the E489 Linux simulator')
    with (folder/EXE).open('xb') as out:
        out.write(binary)
    expected = files | take | {EXE: SIM}
    del expected[original.EXE]
    return base, expected


def schedules(extracted):
    require(list(SEEDS.items()) == [('pairing-a', (701, 701)), ('pairing-b', (709, 709))]
            and TREATMENT == {'pairing-a': 1, 'pairing-b': 0} and ROUNDS == 40 and len(RATINGS) == 48,
            'Wrong E494 design')
    actual = {}
    for name, treatment in TREATMENT.items():
        raw = subprocess.check_output(['bun', extracted/'.neural/bounded-ab-source/bench/rust/policy_probe.ts',
                                       '--seed', name+'-0', '--rounds', str(ROUNDS), '--shards', '1', '--shard', '0'])
        paired = pairing_probe.transform(raw, RATINGS)
        actual[f'{name}-{1-treatment}'] = digest(raw)
        actual[f'{name}-{treatment}'] = digest(paired)
    require(actual == WORKLOADS and len(set(actual.values())) == 4, 'Changed pairing or chance schedule')


def verify(root, base, expected, extracted):
    config, groups, files = read_plan(root)
    require(files == expected and groups == [[name] for name in SEEDS]
            and config == dict(base, inputs=config['inputs'], jobs=jobs(base['jobs']))
            and (root/'jobs.json').read_bytes() == windows_json(config)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed E494 manifest or workers')
    members(root, config, files, overlay=extracted)
    reference = control_reference(extracted/'.neural/bounded-ab-source', 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS, 'Changed E494 harness')
    schedules(extracted)
    pins = dict(plan=fingerprint([config, groups, files]), launch=launch, inputs=config['inputs'],
                files=len(files), simulator=SIM, reference=reference)
    require((pins['plan'], launch, reference) == (PLAN, LAUNCH, REFERENCE), 'Unexpected E494 pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in
            (TARGET, original.TARGET, integrated_plan.TARGET, BINARY)), 'Expected local study packages')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        base, files = overlay(root/'overlay')
        if check:
            return verify(TARGET, base, files, Path(tmp)/'check')
        specs = [dict(j, inputs=[j['args'][0]]) for j in jobs(base['jobs'])]
        cloud_queue.build(root, specs, list(files), root/'overlay/bun')
        (root/'lanes.json').write_bytes(windows_json([[name] for name in SEEDS]))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, base, files, Path(tmp)/'check')
        (root/'overlay').rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return pins


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
