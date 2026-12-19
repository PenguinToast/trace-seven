"""E383. Keep every E367 input except the simulator for a paired history study.

Run python -B bench/neural/compact_recent_plan.py from game/ to build locally.
Use --check to revalidate an existing immutable plan without writing to it.
"""
import argparse
from collections.abc import Callable
from dataclasses import dataclass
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


@dataclass(frozen=True)
class Variant:
    """Repackage E367 with one new simulator and an external job harness."""
    target: Path
    binary: Path
    exe: str
    digest: str
    command: Callable[[list], list]
    workers: tuple
    plan: str
    launch: str


def recent():
    return Variant(TARGET, SIM, EXE, SIM_SHA, jobs, WORKERS, PLAN, LAUNCH)


def expected_files(files, variant=None):
    v = variant or recent()
    require(HORIZON.exe in files and v.exe not in files and files[HORIZON.exe] != v.digest,
            'Unexpected source simulator')
    result = files.copy()
    del result[HORIZON.exe]
    result[v.exe] = v.digest
    return result


def assemble(root, base, files, variant=None):
    v = variant or recent()
    require(v.binary.resolve(strict=True) == v.binary.absolute() and v.binary.is_file(), 'Expected local simulator')
    binary = v.binary.read_bytes()
    require(digest(binary) == v.digest, 'Changed '+v.exe.split('-')[-1].upper()+' simulator')
    overlay = root/'overlay'
    members(SOURCE, base, files, overlay=overlay, replace={HORIZON.exe})
    with (overlay/v.exe).open('xb') as f:
        f.write(binary)
    queue = [dict(j, inputs=[j['args'][0]]) for j in v.command(base['jobs'])]
    cloud_queue.build(root, queue, list(expected_files(files, v)), overlay/'bun')
    (root/'lanes.json').write_bytes(windows_json([[j['name']] for j in queue]))
    (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))


def verify_inputs(root, base, files, variant=None):
    v = variant or recent()
    plan, groups, actual = read_plan(root)
    wanted = v.command(base['jobs'])
    require(plan == dict(base, inputs=plan['inputs'], jobs=wanted)
            and groups == [[j['name']] for j in wanted] and actual == expected_files(files, v)
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(actual, sort_keys=True).encode(),
            'Changed '+v.target.name.split('-')[-1].upper()+' files or assignments')
    members(root, plan, actual)
    return dict(plan=fingerprint([plan, groups, actual]), inputs=plan['inputs'], files=len(actual))


def verify(root, base, files, variant=None):
    v = variant or recent()
    result = verify_inputs(root, base, files, v)
    _, launch, payload = dual_queue.plan(root)
    require(tuple(f.name for f in payload[2:]) == v.workers, 'Changed launch scripts')
    result.update(launch=launch, simulator=v.digest, reference=HORIZON.reference)
    require((result['plan'], launch) == (v.plan, v.launch), 'Unexpected pins '+str(result))
    return result


def build(check=False, *, variant=None):
    if variant is None:
        from queue_compact_recent import PAIRS as worker_pairs
        require(worker_pairs == PAIRS, 'Changed E383 assignments')
    v = variant or recent()
    target = v.target
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd()/SOURCE
            and target.parent == SOURCE.parent and target.resolve() == Path.cwd()/target,
            'Run from game/ with checkout-local packages')
    base, groups, files = read_plan(SOURCE)
    require(fingerprint([base, groups, files]) == HORIZON.manifest
            and dual_queue.plan(SOURCE)[1] == HORIZON.launch, 'Changed E367 package or worker')
    if check:
        members(SOURCE, base, files)
        return verify(target, base, files, v)
    if os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        root = Path(tmp)/target.name
        assemble(root, base, files, v)
        result = verify(root, base, files, v)
        (root/'overlay').rename(Path(tmp)/'assembled')
        root.rename(target)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
