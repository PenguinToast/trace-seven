"""E383. Keep every E367 input except the simulator for a paired history study.

Run python -B bench/neural/compact_recent_plan.py from game/ to build locally.
Use --check to revalidate an existing immutable plan without writing to it.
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
from horizon_spec import HORIZON
from index_replicates import fingerprint
import panel_pair_plan as panel
from segment_plan import members, read_plan, windows_json


SOURCE = Path('.neural') / HORIZON.root
TARGET = Path('.neural/cloud-compact-recent-e383')
SIM = Path('.neural/linux-e382/trace7-sim')
EXE = '.neural/progress-e382'
SIM_SHA = 'ed9901610137d68d75df0cdb14d6a21f9c5b00620d9328c1bc5843b2fe7b2179'
PLAN = '2a1c2ab01b2f6c6fe0e76c68b33dc9c8e05069888113aaf34c1f128d53ade595'
LAUNCH = '5db007d9d696ae1cd5cb5df05f84584731ca21699dabb76703ea9f736351d30c'
PAIRS = {'recent-i': (503, ('control', 'recent')), 'recent-j': (509, ('recent', 'control'))}
WORKERS = (*panel.WORKERS[:2], 'queue_compact_recent.py', 'recent_worker.py', *panel.WORKERS[2:])

# Raw E367 policy_probe.ts --seed NAME --rounds 32 --shards 1 --shard 0 and
# the ordered JSON of all 32 pairs arrays, using compact separators.
WORKLOADS = {
    'recent-i': 'eb0c80668d7f2ef9cf024d9941543035b5ad5d4434764fcb6259ece92bed61cc',
    'recent-j': '8df329738ea393b71f3f1ade5ba048930925fb610392a976f231ba533512d964',
}
REGISTRATIONS = '808c1fa536f15d2668d319e6a16a65ebf4e904793d2c80b7da94757f24f89130'


def jobs(source):
    # E379 already validates the E367 assignment, learner and both references.
    result = []
    for spec, (name, (_, order)) in zip(panel.jobs(source), PAIRS.items(), strict=True):
        root = '.neural/'+name
        args = spec['args']
        require(args[4::2] == ['--scratch', '--past', '--exe'] and args[-1] == HORIZON.exe,
                'Changed E367 evaluation or simulator arguments')
        cmd = [args[0], root, '--compact-recent', order[0]+'-first', *args[4:-1], EXE]
        result.append(dict(name=name, args=cmd, outputs=[root, root+'-controls']))
    return result


def expected_files(files):
    require(HORIZON.exe in files and EXE not in files and files[HORIZON.exe] != SIM_SHA,
            'Unexpected source simulator')
    result = files.copy()
    del result[HORIZON.exe]
    result[EXE] = SIM_SHA
    return result


def assemble(root, base, files):
    require(SIM.resolve(strict=True) == SIM.absolute() and SIM.is_file(), 'Expected local E382 simulator')
    binary = SIM.read_bytes()
    require(digest(binary) == SIM_SHA, 'Changed E382 simulator')
    overlay = root/'overlay'
    members(SOURCE, base, files, overlay=overlay, replace={HORIZON.exe})
    with (overlay/EXE).open('xb') as f:
        f.write(binary)
    queue = [dict(j, inputs=[j['args'][0]]) for j in jobs(base['jobs'])]
    cloud_queue.build(root, queue, list(expected_files(files)), overlay/'bun')
    (root/'lanes.json').write_bytes(windows_json([[name] for name in PAIRS]))
    (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))


def verify_inputs(root, base, files):
    plan, groups, actual = read_plan(root)
    require(plan == dict(base, inputs=plan['inputs'], jobs=jobs(base['jobs']))
            and groups == [[name] for name in PAIRS] and actual == expected_files(files)
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(actual, sort_keys=True).encode(),
            'Changed E383 files or assignments')
    members(root, plan, actual)
    return dict(plan=fingerprint([plan, groups, actual]), inputs=plan['inputs'], files=len(actual))


def verify(root, base, files):
    from queue_compact_recent import PAIRS as worker_pairs
    result = verify_inputs(root, base, files)
    _, launch, payload = dual_queue.plan(root)
    require(worker_pairs == PAIRS and tuple(f.name for f in payload[2:]) == WORKERS,
            'Changed E383 assignments or launch scripts')
    result.update(launch=launch, simulator=SIM_SHA, reference=HORIZON.reference)
    require((result['plan'], launch) == (PLAN, LAUNCH), 'Unexpected E383 pins '+str(result))
    return result


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd()/SOURCE
            and TARGET.resolve() == Path.cwd()/TARGET, 'Run from game/ with checkout-local packages')
    base, groups, files = read_plan(SOURCE)
    require(fingerprint([base, groups, files]) == HORIZON.manifest
            and dual_queue.plan(SOURCE)[1] == HORIZON.launch, 'Changed E367 package or worker')
    if check:
        members(SOURCE, base, files)
        return verify(TARGET, base, files)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        assemble(root, base, files)
        result = verify(root, base, files)
        (root/'overlay').rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
