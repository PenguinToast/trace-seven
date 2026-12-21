"""E966. Stage one frozen self-play update during credit and independent verification.

Both arms keep direct TS verification and the stock prior-save barrier.
Use only in a new worker with the E856 ordered_peaks guard and both
pinned libraries. Nothing in this module selects a live deployment.
"""
from contextlib import ExitStack, contextmanager
import json
from math import isfinite
from pathlib import Path
from unittest.mock import patch

import completed_gate
import stride_gate
from stock_gate import require


LIBRARY = Path('.neural/libcredit_stream.so')
PIN = 'defc1f06849a79eaf17dc2cead4bc65552f9c4005f6ab2ee1c2cf00ce595102e'
# Capture the schedule, since Stride disables the E856 per-game builder.
assigned = completed_gate.overlap


def check(proof, enabled, fallback):
    if not enabled:
        require(proof is None, 'Unexpected credit worker on control')
        return
    require(type(proof) is dict and set(proof) == {'library', 'submitted', 'joined', 'timing'}
            and proof['library'] == PIN and type(proof['submitted']) is bool
            and proof['joined'] is (not fallback) and (proof['submitted'] or fallback),
            'Incorrect credit stage or repair evidence')
    fields = {'submit_s'} if proof['submitted'] else set()
    if proof['joined']:
        fields.update(('join_s', 'worker_s', 'worker_cpu_s'))
    t = proof['timing']
    require(type(t) is dict and set(t) == fields and all(type(v) in (float, int) and isfinite(v)
            and v >= 0 for v in t.values()), 'Missing credit stage timings')


class Trial:
    """Keep unverified packing entirely outside the ordinary repair path."""
    def __init__(self, base, gate, flight):
        self.base, self.gate, self.index = base, gate, gate.index
        self.flight = flight
        self.submitted = self.joined = False
        self.receipt = base.receipt
        self.collect = base.collect

    @property
    def staged(self):
        return self.base.staged

    def start(self, results, histories):
        g = self.gate
        require(g.index == self.index and g.step == 2 and 'primary_end' in g.windows[g.index]
                and 'verified' not in g.windows[g.index] and not self.submitted and not self.flight.closed
                and self.base.pending is None and len(results) == 432, 'Incomplete credit primary')
        if any(r['winner'] is None for r in results):
            # The referee must replay retired games. Never pack this partial input.
            return
        self.flight.submit(self.base.storage, results, histories)
        self.submitted = True

    def repair(self):
        self.flight.discard()
        self.base.repair()

    def stage(self, ordinary, sequences, spec, device, library):
        g = self.gate
        require(g.index == self.index and g.step == 3 and 'verified' in g.windows[g.index]
                and not self.staged and self.base.pending is None, 'Unverified credit admission')
        if self.receipt['fallback']:
            require(self.flight.closed and self.base.storage is None, 'Speculation survived a repair')
            return self.base.stage(ordinary, sequences, spec, device, library)
        require(self.submitted and not self.flight.closed, 'Unrepaired incomplete primary')
        layout = self.flight.admit(sequences, spec, verified=True, device=device)
        self.base.storage = None
        self.base.staged = self.joined = True
        return layout

    def evidence(self):
        require(self.staged and self.flight.closed and self.flight.frames is None and self.flight.future is None,
                'Unfinished host stage')
        proof = dict(library=PIN, submitted=self.submitted, joined=self.joined, timing=dict(self.flight.timing))
        check(proof, True, self.receipt['fallback'])
        return proof


@contextmanager
def install(folder, slot, queue, device):
    """Wrap the already installed verifier. Load native code only in its child."""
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
        builder = Builder(LIBRARY, PIN)
        retain, previous = descriptor_carry.Update, gate.play

        def collector(carry):
            nonlocal current
            require(carry is True and current is None and gate.index == 2*cursor+slot,
                    'Unexpected credit collector')
            base = retain(carry)
            if not assigned(device, cursor):
                return base
            current = Trial(base, gate, hooks.enter_context(Flight(builder)))
            return current

        def play(*a, simulator, **kw):
            result = previous(*a, simulator=simulator, **kw)
            if simulator.shadow and current is not None:
                current.start(*result)
            return result

        hooks.enter_context(patch.object(descriptor_carry, 'Update', collector))
        hooks.enter_context(patch.object(gate, 'play', play))
        return gate

    def receipt(path, row):
        nonlocal current, cursor
        require('credit_stage' not in row and path == lane/f'{cursor:04d}.ready.json'
                and (current is not None) == (not info['smoke'] and assigned(device, cursor)),
                'Wrong credit worker marker')
        publish(path, dict(row, credit_stage=None if current is None else current.evidence()))
        current = None
        cursor += 1

    with (ExitStack() as hooks, patch.object(duplex_worker, '_Gate', attach),
          patch.object(queue, 'receipt', receipt)):
        yield
        require(current is None, 'Unreported credit stage')


class Gate(stride_gate.Gate):
    def verify_marker(self, row, job, lane, i, *, smoke=False):
        # Require the same direct verifier from the two-game rehearsal onward.
        with patch.object(stride_gate, 'direct', completed_gate.carry):
            tag = super().verify_marker(row, job, lane, i, smoke=smoke)
        require('credit_stage' in row, 'Missing credit worker assignment')
        check(row['credit_stage'], not smoke and assigned(self.jobs.index(job), i), tag['fallback'])
        return dict(tag, credit_stage=row['credit_stage'])

    @contextmanager
    def install(self, folder, slot, queue, *, streamed=True):
        info = queue.read(folder/'run.json')
        device = self.jobs.index(Path(info['commands'][slot][1]).parent.name)
        with super().install(folder, slot, queue, streamed=streamed), install(folder, slot, queue, device):
            yield

    def score_blocks(self, job, files, clock, evidence):
        """Compare full save-to-save windows. Include repairs in their assigned arm."""
        import circuit_activity
        require(len(clock['runs']) == 2 and all(run['start_iteration'] == 0
                and run['end_iteration'] == 240 for run in clock['runs'])
                and set(evidence) == set(range(480)), 'Incomplete credit comparison')
        decisions = []
        for j in range(480):
            log = json.loads(files[f'lane{j%2}/{j//2:04d}.ready.json'])['log']
            count = log[-4]['decisions']
            require(type(count) is int and count > 0
                    and log[-3]['ppo']['choices'] == log[-2]['ppo']['choices'] == count,
                    'Wrong verified decisions')
            decisions.append(count)
        blocks = circuit_activity._blocks(clock, self.jobs.index(job), decisions)
        for block in blocks:
            expected = block.pop('large')
            start = 2*block['start']
            rows = [evidence[j] for j in range(start, start+16)]
            require(all(r['referee']['direct'] is True and (r['credit_stage'] is not None) is expected
                        for r in rows), 'Mixed credit block')
            block.update(overlap=expected, repairs=sum(r['fallback'] for r in rows),
                         joined=sum(bool(r['credit_stage'] and r['credit_stage']['joined']) for r in rows))
        return blocks
