"""E1276. Match E1272 order probes and shared heads on E1275 deal streams."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_gate import _adapt
import completed_gate
import queue_tempo as paired
from queue_tempo import PAST, PAST_SHA, queue
import sequence_gate
from sequence_gate import verify
import sequence_parents as parents
import sequence_registration as schedules
import sequence_rule as rule
from sequence_rule import (SEEDS, ROUNDS, MID, WORKLOADS, SMOKE, TREATMENT, LANES, rate,
                           checkpoint, digest, require)
from span_window import _bind
import stride_gate


EXE = '.neural/progress-e1147'
SIM = '85b3447f9f49ef01891d233492e1980c42bf79a7bea975b085b2dc45e4f70bd8'
REFEREE = {'native_audit.py': '687a6efcbea7572cb4d16ed913e09afe08be6d9a6511354e78f18b9f270ec81d'}
OVERLAY = {
    'encoder_pack.py': '167e96b120b11b4bcf6b0a6ba292423974e901b39857bdc478bae02efb1ae464',
    'learning.py': '4fc40939d58c9fe215b3d12b91773fa6698f1d54f1bc0a0bfc22c1b2a23a0999',
    'ppo_graph.py': '3344e32c0c867acb801134f01adf3eb8b0c3e77785d8fdc06e79702800620694',
    'native.py': 'a452a6b40e2c44f2cbbca1817944e666587973715881935761c0a78ff58d06a2',
}
AUXILIARY = {
    'click_stage.py': '1bed87d04a85d56a2987e848357e847aa7d6b8aa81914ce82e24b73f3e87325f',
    'click_order.py': '262cbb403661888386dd26f25e8049ba68db2c0779da6c48ca18d15092931fc2',
    'click_overlay.py': 'ab0b4372d621fa2fca4a8c959e4a12df529b88b33807384d95c4f97814db2e6a',
    'future_overlay.py': '6310781fa70802f25b46c48772cf74f23eb5c223b074936af95e668ac1ef0bd4',
    'future_menu.py': 'acb9f5d943989828603394c976c0ef7d709a085d3db63b36f7d729a9f798e3a4',
    'future_objective.py': 'f39de564c8aafd0201d60d937c9f67334a49404a48d1b27848f911346cca42d8',
}
EXTRA = tuple(AUXILIARY)
MODULES = (*paired.MODULES, parents, schedules, rule, sequence_gate)


def _fixed():
    return paired._fixed() | REFEREE | OVERLAY | AUXILIARY | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n'))
        for m in (parents, schedules, rule, sequence_gate)}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(rule.binding(manifest))}


def match_opening(left, right):
    require(left == right and type(left) is dict and 'menus_sha256' in left and 'stats' in left,
            'Different opening order labels')


def mode(job, slot):
    return 'shared' if slot == TREATMENT[job] else 'probe'


class Gate(paired.Gate):
    def verify_marker(self, row, job, lane, i, *, smoke=False):
        require(type(i) is int and 0 <= i < (4 if smoke else ROUNDS)
                and not ({'age', 'placement', 'stitch'} & row.keys()), 'Wrong Sequence update')
        # Both slots run the same chance stream, verified independently with E1147.
        marker = _adapt(stride_gate.Gate.verify_marker, '{stock_gate.LANES.index(lane)}', '0')
        with patch.object(stride_gate, 'direct', completed_gate.carry):
            tag = marker(self, row, job, lane, i, smoke=smoke)
        log, identity = row['log'], row['identity']
        timer, slot = log[-1], LANES.index(lane)
        record = timer['warm_rate']
        require(identity['worker'] == OVERLAY['native.py'] and identity['initial'] == record['parent']['checkpoint']
                and identity['workload'] == record['workload'] == (SMOKE if smoke else WORKLOADS)[f'{job}-{slot}']
                and record['seed'] == SEEDS[job][slot] and record['forecast'] == mode(job, slot)
                and timer['shared']['device'] == ('cpu' if smoke else 'cuda'), 'Wrong Sequence assignment')
        passes = verify(log)['passes']
        return dict(tag, backwards=sum(p['backward'] for p in passes),
                    steps=log[-2]['ppo']['forecast']['steps'], labels=timer['future_labels'])

    def verify_archive(self, job, files):
        evidence = super().verify_archive(job, files)
        match_opening(evidence[0]['labels'], evidence[1]['labels'])
        for slot in (0, 1):
            age = 0
            for i in range(ROUNDS):
                tag = evidence[2*i+slot]
                age += tag['backwards']
                require(tag['steps'] == age, 'Changed order optimizer age')
        return evidence


CROSSOVER = Gate(tuple(SEEDS))
job = _bind(paired.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(paired.command, SEEDS=SEEDS, rate=rate, checkpoint=checkpoint)
_summary = _bind(paired._summary, checkpoint=checkpoint, rate=rate)


def prefix(adapter, lane, count, smoke):
    """Reconstruct both optimizer ages even when earlier snapshots were retired."""
    root = lane.parent
    name, slot = root.name, LANES.index(lane.name)
    require(type(smoke) is bool and type(count) is int and 0 <= count <= (4 if smoke else ROUNDS),
            'Invalid Sequence prefix')
    sibling = LANES[1-slot]
    workload = queue.digest(root/(lane.name+'-workload.json'))
    record = adapter.assignment(SEEDS[name][slot], lane.name, workload)
    require(workload == queue.digest(root/(sibling+'-workload.json')) == (SMOKE if smoke else WORKLOADS)[f'{name}-{slot}']
            and queue.digest(checkpoint(root, slot)) == record['parent']['checkpoint']
            and record['rate'] == rate(name, slot) and record['forecast'] == mode(name, slot),
            'Changed Sequence parent or paired schedule')
    age = 0
    other = root/sibling/'0000.ready.json'
    for i in range(count):
        path = lane/f'{i:04d}.ready.json'
        row = queue.read(path)
        require(row['log'][-1]['warm_rate'] == record, 'Changed Sequence prefix assignment')
        tag = CROSSOVER.verify_receipt(path, row, smoke=smoke)
        age += tag['backwards']
        require(tag['steps'] == age, 'Changed order optimizer age')
        if i == 0 and (slot or count > 1 or other.is_file()):
            require(other.is_file(), 'Missing paired opening')
            match_opening(tag['labels'], queue.read(other)['log'][-1]['future_labels'])
    return record['parent']['adam_steps'] + age


# Keep all original package and library checks. Only this queue accepts the
# generated warm_rate binding to the stricter order verifier.
_template = _adapt(unwrap(paired.worker), 'module.verify is stream_epoch.verify', 'module.verify is verify')
worker = contextmanager(_bind(unwrap(_template), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                              WORKLOADS=WORKLOADS, TREATMENT=TREATMENT, job=job, prefix=prefix,
                              EXE=EXE, SIM=SIM, command=command, _summary=_summary, verify=verify))
child = _bind(paired.child, worker=worker, CROSSOVER=CROSSOVER)
main = _bind(paired.main, worker=worker, job=job)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
