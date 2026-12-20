"""E815. Fork two shared Scratch policies and cross the collector handoff threshold."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
from interaction_overlay import changed_scripts as extend
import interaction_rule as adapter
import phase_weight_plan as paired
from queue_interaction import (CROSSOVER, EXE, LIB, LIB_SHA, PARENTS, ROUNDS, SCRIPTS, SEEDS, SIM,
                             TREATMENT, WORKLOADS, job)
from segment_plan import members, read_plan
import shared_retry_plan as original
from shared_retry_plan import PREFIX, REGISTRATIONS, source
from warm_plan import parent_file


TARGET = Path('.neural/cloud-interaction-e815')
WORKERS = (*original.WORKERS[:2], 'queue_interaction.py', 'early_duplex.py', 'handoff_crossover.py',
           *original.WORKERS[2:])
FIELD = LABEL = 'interaction'
ENABLED = 'diagonal'
REFERENCE = '793a8c4ddfb9fb04047653a5dd8f209b541e7fc1b0ff5feefe7bb4de05e52987'
PLAN = '95f6354340ce3bed1b46f0d487d6fcb9b5ca74452c4bf6e4ec0af53e871c293f'
LAUNCH = '0d6d5b5e1ab754928a0851b4694c713ac2203cd3a024d5c0f90589893d5d7ba5'


def jobs():
    return paired.jobs(sys.modules[__name__])


def changed_scripts(src):
    scripts = extend(src)
    scripts['interaction_rule.py'] = Path(adapter.__file__).read_bytes().replace(b'\r\n', b'\n')
    return scripts


def overlay(folder):
    base, lanes, files = read_plan(original.TARGET)
    require(fingerprint([base, lanes, files]) == original.PLAN
            and dual_queue.plan(original.TARGET)[1] == original.LAUNCH
            and files[LIB.as_posix()] == LIB_SHA and files[EXE] == SIM, 'Changed E763 package')
    members(original.TARGET, base, files, overlay=folder)
    expected = files.copy()
    for initial, name in zip(original.SEEDS, SEEDS, strict=True):
        old, new = parent_file(initial), parent_file(name)
        require(new not in files and files[old] == PARENTS[name] == adapter.PARENTS[name]['checkpoint'],
                'Unexpected E475 weights')
        (folder/new).parent.mkdir()
        (folder/old).rename(folder/new)
        expected[new] = expected.pop(old)
    for name, data in changed_scripts(folder/PREFIX).items():
        (folder/PREFIX/name).write_bytes(data)
        expected[PREFIX+name] = digest(data)
    require(all(expected[PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed diagonal interaction learner')
    return base, expected


def build(check=False):
    return source.build(check, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
