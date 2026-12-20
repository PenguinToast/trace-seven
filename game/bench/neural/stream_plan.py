"""E844. Stage independent streamed learners on the authenticated E763 base."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import phase_weight_plan as paired
from queue_stream import CROSSOVER, EXE, PARENTS, ROUNDS, SCRIPTS, SEEDS, SIM, WORKLOADS, job
from segment_plan import members, read_plan
import shared_retry_plan as source
import stock_overlay as stock
import stream_overlay as stream
import stream_rule as adapter
from warm_plan import parent_file, REFERENCE, REGISTRATIONS


TARGET = Path('.neural/cloud-stream-e844')
WORKERS = (*source.WORKERS[:2], 'queue_stream.py', 'stock_gate.py', 'early_duplex.py', *source.WORKERS[2:])
PLAN = '03fd44941c79afbcc160e4e1345a6a327126ec5ed98a41c078736c903060f640'
LAUNCH = '26f759e8dfd4c03122db0617179903257d858c31a190940a4eb4497fd8823a0b'


def jobs():
    return paired.jobs(sys.modules[__name__])


def overlay(folder):
    base, lanes, files = read_plan(source.TARGET)
    require(fingerprint([base, lanes, files]) == source.PLAN
            and dual_queue.plan(source.TARGET)[1] == source.LAUNCH
            and base['inputs'] == stock.ARCHIVES['shared-e763'][0] and files[EXE] == SIM
            and tuple(SEEDS) == CROSSOVER.jobs, 'Changed E763 source or E844 slots')
    members(source.TARGET, base, files, overlay=folder)
    expected = stream.stage(folder, stock.stage(folder, files))
    for initial, name in zip(source.SEEDS, SEEDS, strict=True):
        old, new = parent_file(initial), parent_file(name)
        require(new not in files and files[old] == PARENTS[name] == adapter.PARENTS[name]['checkpoint'],
                'Unexpected Scratch source')
        (folder/new).parent.mkdir()
        (folder/old).rename(folder/new)
        expected[new] = expected.pop(old)
    rule, warm = stock.PREFIX+'stream_rule.py', stock.PREFIX+'warm_rate.py'
    with (folder/rule).open('xb') as out:
        out.write(Path(adapter.__file__).read_bytes().replace(b'\r\n', b'\n'))
    (folder/warm).write_bytes(adapter.inject((folder/warm).read_bytes()))
    for name in (rule, warm):
        expected[name] = digest((folder/name).read_bytes())
    require(all(expected[stock.PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed stream worker')
    return base, expected


def build(check=False):
    return paired.source.build(check, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
