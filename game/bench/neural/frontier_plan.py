"""E849. Seal four teacher-free E712 continuations with fresh registrations."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import descriptor_overlay
import dual_queue
from dual_report import digest, require
import frontier_parents
import frontier_registration
from frontier_registration import REGISTRATIONS
import frontier_rule as adapter
import group_plan
from index_replicates import fingerprint
from ordered_curve_plan import PREFIX
import phase_weight_plan
from queue_frontier import CROSSOVER, EXE, PARENTS, ROUNDS, SCRIPTS, SEEDS, SIM, WORKLOADS, job
from range_plan import registration_source
from segment_plan import members, read_plan
import stream_plan as source
from warm_plan import parent_file


TARGET = Path('.neural/cloud-frontier-e849')
WORKERS = (*source.WORKERS[:2], 'queue_frontier.py', 'descriptor_gate.py', *source.WORKERS[2:])
REFERENCE = '715c810f47ae3787ae6fb83caa099023d4b8515cc218c30f130ad50ff6456fc2'
PLAN = 'b2384b3e49e343f2fac7e23d7b412395f09ff4401efac29d81e34be2d83bb815'
LAUNCH = '2e34fcf271ea9e14cef124e782a4cbaf9b1b8de2d5a30a01874689fb78356480'


def jobs():
    return phase_weight_plan.jobs(sys.modules[__name__])


def overlay(folder):
    base, lanes, files = read_plan(source.TARGET)
    require(fingerprint([base, lanes, files]) == source.PLAN
            and dual_queue.plan(source.TARGET)[1] == source.LAUNCH
            and files[EXE] == SIM and tuple(SEEDS) == CROSSOVER.jobs,
            'Changed E844 package or job order')
    old = {parent_file(name) for name in source.SEEDS}
    members(source.TARGET, base, files, overlay=folder, replace=old)
    expected = descriptor_overlay.stage(folder, {k: v for k, v in files.items() if k not in old})
    probe = '.neural/bounded-ab-source/bench/rust/policy_probe.ts'
    changes = {
        probe: registration_source((folder/probe).read_bytes()),
        PREFIX+'warm_rate.py': adapter.inject((folder/PREFIX/'warm_rate.py').read_bytes()),
        PREFIX+'stream_rule.py': adapter.BRIDGE,
    }
    additions = {Path(probe).with_name('range.json').as_posix(): frontier_registration.table()}
    for name in SEEDS:
        data = frontier_parents.parent_bytes(name)
        require(digest(data) == PARENTS[name] == adapter.PARENTS[name]['checkpoint']
                and PARENTS[name] not in source.PARENTS.values(), 'Unexpected E712 parent')
        additions[parent_file(name)] = data
    for module in (frontier_parents, adapter):
        path = Path(module.__file__)
        additions[PREFIX+path.name] = path.read_bytes().replace(b'\r\n', b'\n')
    require(changes.keys() <= expected.keys() and additions.keys().isdisjoint(expected),
            'Unexpected staged replacements')
    for name, raw in (changes | additions).items():
        if name.endswith('.py'):
            compile(raw, name, 'exec')
        path = folder/name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('wb' if name in changes else 'xb') as out:
            out.write(raw)
        expected[name] = digest(raw)
    require(all(expected[PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed frontier learner')
    return base, expected


def build(check=False):
    return group_plan.build(check, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
