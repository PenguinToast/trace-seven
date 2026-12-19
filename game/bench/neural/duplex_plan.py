"""Lock E348 to the same 620 training files as E344 and four new Scratch streams."""
import argparse
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from bounded_replicates import SAMPLE
import dual_queue
from dual_report import require
from index_replicates import fingerprint
from queue_duplex import SEEDS, TRIAL, WORKER
from segment_plan import read_plan, windows_json

SOURCE = Path('.neural') / SAMPLE.root
TARGET = Path('.neural/cloud-duplex-e348')
PLAN = '9da2087ee6a37f21fdf029e25402669cf91ecd36e9bf12cab81a2e67c3f5f6fe'
LAUNCH = '75e155f6e4f12ed8ddf7c9adf756944434f00029a040c153cbb44dc51fc9e12c'
WORKLOADS = {
    'duplex-a-0': 'c48d8b61872bf416604b8fa8aac91a985979a88d3932e0b27967e664a4717bf8',
    'duplex-a-1': '9de95cfc7667cf6ca7f9f5828fc95afea8f94773a1433031664650c181abc65e',
    'duplex-b-0': 'ac3a92f05df7037b1969f86c87acd9356fd7f0dac7c86fcd1a55e3c5853dffaf',
    'duplex-b-1': '83fea87eb03375a8542db0fc751f197128926168e91f1437ae231b26e4a53c7c',
}
REGISTRATIONS = 'd0b5563461c58fd2a9598b4c93226db647260f6f7d2c83a44f7b1d580e7f8a9c'


def prepare(root, check):
    base, old, manifest = read_plan(SOURCE)
    require(fingerprint([base, old, manifest]) == SAMPLE.manifest and dual_queue.plan(SOURCE)[1] == SAMPLE.launch,
            'Changed sampling base')
    specs = []
    for name, source in zip(SEEDS, base['jobs'], strict=True):
        argv = source['args']
        directory = '.neural/'+name
        require(manifest[argv[0]] == TRIAL and manifest[argv[0].replace('native_trial.py', 'native.py')] == WORKER,
                'Unexpected trainer')
        args = [argv[0], directory, '--duplex', '--scratch', argv[argv.index('--scratch')+1],
                '--exe', argv[argv.index('--exe')+1]]
        specs.append(dict(name=name, args=args, outputs=[directory]))
    plan, lanes = dict(base, jobs=specs), [[name] for name in SEEDS]
    if not check:
        root.mkdir()
        for file in ('inputs.tar.gz', 'files.json'):
            shutil.copyfile(SOURCE/file, root/file)
        (root/'jobs.json').write_bytes(windows_json(plan))
        (root/'lanes.json').write_bytes(windows_json(lanes))
    require(read_plan(root) == [plan, lanes, manifest] and
            (root/'jobs.json').read_bytes() == windows_json(plan) and
            (root/'lanes.json').read_bytes() == windows_json(lanes), 'Changed assignments or inputs')
    _, launch, payload = dual_queue.plan(root)
    require([p.name for p in payload[2:]] == ['queue_pack.py', 'queue_native.py', 'queue_catalogue.py',
                                              'queue_duplex.py', 'duplex_worker.py', 'lanes.json', 'gpu_load.py'],
            'Changed duplex recovery harness')
    key = fingerprint([plan, lanes, manifest])
    result = dict(plan=key, launch=launch, inputs=plan['inputs'], files=len(manifest))
    require((key, launch) == (PLAN, LAUNCH), 'Unexpected duplex launch ' + str(result))
    return result


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd()/SOURCE
            and TARGET.resolve() == Path.cwd()/TARGET, 'Run from game/ with local research inputs')
    if check:
        return prepare(TARGET, True)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent) as tmp:
        root = Path(tmp)/TARGET.name
        result = prepare(root, False)
        root.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
