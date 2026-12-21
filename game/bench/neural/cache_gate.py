"""E1019. Compare two whole-update host builders under the same direct verifier.

Keep E991's absolute eight-round crossover and both prior-save barriers.
The smoke test never loads native packing code. Each training child opens
both pinned libraries once, before collecting any primary rows.
"""
from contextlib import ExitStack, contextmanager
import json
from pathlib import Path
from unittest.mock import patch

import completed_gate
import credit_gate
from credit_gate import LIBRARY, PIN, assigned
from span_window import _bind
from stock_gate import require
import stride_gate


CACHE_LIBRARY = Path('.neural/libcredit_cache.so')
CACHE_PIN = '155d8b8b19e6b0f6dd1e4ce6ca6865b8a0e24d85ef4aa56cda149b3861fb5fdc'
LIBRARIES = ((LIBRARY, PIN), (CACHE_LIBRARY, CACHE_PIN))


def check_libraries(digest):
    """Require both inputs at worker setup, even for smoke or a short resume."""
    for path, pin in LIBRARIES:
        require(digest(path) == pin, 'Changed credit staging library')


def compact(device, i):
    """Hold one verifier fixed during each adjacent pair of cache blocks."""
    completed_gate.carry(device, i)
    if i < 16:
        return (i + device) % 2 == 1
    return ((i-16)//16 % 4 in (1, 2)) != bool(device)


@contextmanager
def attestation(slot, queue, device):
    """Capture the client's sealed mode, independently of the expected schedule."""
    import duplex_worker
    checked = None
    create, publish = duplex_worker._Gate, queue.receipt

    def attach(*args, **kwargs):
        import native_audit
        finish = native_audit.StreamAudit.finish

        def sealed(audit, *pos, **kw):
            nonlocal checked
            verdicts = finish(audit, *pos, **kw)
            require(checked is None and audit._finished and type(audit.compact) is bool,
                    'Missing compact seal')
            checked = audit.compact, json.loads(audit.raw)['seed']
            return verdicts

        hooks.enter_context(patch.object(native_audit.StreamAudit, 'finish', sealed))
        return create(*args, **kwargs)

    def receipt(path, row):
        nonlocal checked
        i = int(path.name.split('.')[0])
        require(checked is not None and 'compact_referee' not in row and checked[0] is compact(device, i)
                and 'referee' not in row and checked[1] == f'{path.parent.parent.name}-{slot}/{i}/0',
                'Missing or incorrect compact referee seal')
        publish(path, dict(row, compact_referee=checked[0]))
        checked = None

    with (ExitStack() as hooks, patch.object(duplex_worker, '_Gate', attach),
          patch.object(queue, 'receipt', receipt)):
        yield
        require(checked is None, 'Unpublished compact seal')


# Keep the pinned E991 submission, admission, repair and evidence checks.
# Bind the second digest privately so an operator can still verify E991.
_CHECK = (credit_gate.check, _bind(credit_gate.check, PIN=CACHE_PIN))


class _CachedTrial(credit_gate.Trial):
    evidence = _bind(credit_gate.Trial.evidence, PIN=CACHE_PIN, check=_CHECK[1])


@contextmanager
def install(folder, slot, queue, device):
    """Select a builder before the Flight starts, using the restored lane cursor."""
    import duplex_worker
    info = queue.read(folder/'run.json')
    lane = Path(info['commands'][slot][1])
    current, cursor = None, info['starts'][slot]
    create, publish = duplex_worker._Gate, queue.receipt

    def attach(*args, **kwargs):
        gate = create(*args, **kwargs)
        if info['smoke']:
            return gate
        import descriptor_carry
        from credit_stage import Builder, Flight
        builders = tuple(Builder(*item) for item in LIBRARIES)
        retain, previous = descriptor_carry.Update, gate.play

        def collector(carry):
            nonlocal current
            require(carry is True and current is None and gate.index == 2*cursor+slot,
                    'Unexpected cache collector')
            cache = assigned(device, cursor)
            trial = _CachedTrial if cache else credit_gate.Trial
            current = trial(retain(carry), gate, hooks.enter_context(Flight(builders[cache])))
            return current

        def play(*a, simulator, **kw):
            result = previous(*a, simulator=simulator, **kw)
            if simulator.shadow:
                require(current is not None, 'Missing cache collector')
                current.start(*result)
            return result

        hooks.enter_context(patch.object(descriptor_carry, 'Update', collector))
        hooks.enter_context(patch.object(gate, 'play', play))
        return gate

    def receipt(path, row):
        nonlocal current, cursor
        require('credit_stage' not in row and path == lane/f'{cursor:04d}.ready.json'
                and (current is None) is info['smoke'], 'Wrong cache worker marker')
        publish(path, dict(row, credit_stage=None if current is None else current.evidence()))
        current = None
        cursor += 1

    with (ExitStack() as hooks, patch.object(duplex_worker, '_Gate', attach),
          patch.object(queue, 'receipt', receipt)):
        yield
        require(current is None, 'Unreported cache stage')


class Gate(stride_gate.Gate):
    def verify_marker(self, row, job, lane, i, *, smoke=False):
        with patch.object(stride_gate, 'direct', completed_gate.carry):
            tag = super().verify_marker(row, job, lane, i, smoke=smoke)
        require('credit_stage' in row, 'Missing cache worker assignment')
        cache = assigned(self.jobs.index(job), i)
        _CHECK[cache](row['credit_stage'], not smoke, tag['fallback'])
        require(row.get('compact_referee') is compact(self.jobs.index(job), i),
                'Unexpected compact referee assignment')
        return dict(tag, credit_stage=row['credit_stage'], compact_referee=row['compact_referee'])

    @contextmanager
    def install(self, folder, slot, queue, *, streamed=True):
        info = queue.read(folder/'run.json')
        device = self.jobs.index(Path(info['commands'][slot][1]).parent.name)
        # Bind after EarlyGate has derived from the original class. Both
        # seals independently check the same path before verify_receipt.
        with (super().install(folder, slot, queue, streamed=streamed),
              attestation(slot, queue, device), install(folder, slot, queue, device)):
            yield

    def score_blocks(self, job, files, clock, evidence):
        """Use uninterrupted save boundaries and charge repairs to the assigned arm."""
        import circuit_activity
        require(len(clock['runs']) == 2 and all(run['start_iteration'] == 0
                and run['end_iteration'] == 240 for run in clock['runs'])
                and set(evidence) == set(range(480)), 'Incomplete cache comparison')
        device = self.jobs.index(job)
        decisions = []
        for j in range(480):
            i, slot = divmod(j, 2)
            log = json.loads(files[f'lane{slot}/{i:04d}.ready.json'])['log']
            count = log[-4]['decisions']
            require(type(count) is int and count > 0
                    and log[-3]['ppo']['choices'] == log[-2]['ppo']['choices'] == count,
                    'Wrong verified decisions')
            decisions.append(count)
            row = evidence[j]
            require(row['referee']['direct'] is True, 'Mixed cache verifier')
            _CHECK[assigned(device, i)](row['credit_stage'], True, row['fallback'])
        blocks = circuit_activity._blocks(clock, device, decisions)
        for block in blocks:
            cache = block.pop('large')
            start = 2*block['start']
            rows = [evidence[j] for j in range(start, start+16)]
            require(all(r['credit_stage']['library'] == LIBRARIES[cache][1] for r in rows),
                    'Mixed cache block')
            mode = compact(device, block['start'])
            require(all(r['compact_referee'] is mode for r in rows), 'Mixed verifier block')
            block.update(cache=cache, compact=mode, repairs=sum(r['fallback'] for r in rows),
                         joined=sum(r['credit_stage']['joined'] for r in rows))
        return blocks
