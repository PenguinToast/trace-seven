"""E1100. Reverse E1027's compact verifier while always staging ordinary rows.

Use absolute round numbers on both lanes, including restarts. The direct
verifier, ordinary builder, two epochs and both saved-lane barriers stay fixed.
"""
from contextlib import contextmanager
from inspect import unwrap
import json
from math import isfinite
from pathlib import Path
from types import FunctionType
from unittest.mock import patch

import cache_gate
import completed_gate
import credit_gate
from credit_gate import LIBRARY, PIN
from stock_gate import require
import stride_gate


def check_libraries(digest):
    require(digest(LIBRARY) == PIN, 'Changed ordinary credit staging library')


def compact(device, i):
    return not cache_gate.compact(device, i)


def _switch(context, **bindings):
    # These globals are consumed inside the installed callbacks, not in
    # the outer generator. Keep both earlier studies' bindings untouched.
    fn = unwrap(context)
    return contextmanager(FunctionType(fn.__code__, dict(fn.__globals__, **bindings)))


attestation = _switch(cache_gate.attestation, compact=compact)
install = _switch(credit_gate.install, assigned=completed_gate.carry)


class Gate(stride_gate.Gate):
    def verify_marker(self, row, job, lane, i, *, smoke=False):
        with patch.object(stride_gate, 'direct', completed_gate.carry):
            tag = super().verify_marker(row, job, lane, i, smoke=smoke)
        require('credit_stage' in row, 'Missing ordinary credit stage')
        credit_gate.check(row['credit_stage'], not smoke, tag['fallback'])
        require(row.get('compact_referee') is compact(self.jobs.index(job), i),
                'Wrong compact referee seal')
        return dict(tag, credit_stage=row['credit_stage'], compact_referee=row['compact_referee'])

    @contextmanager
    def install(self, folder, slot, queue, *, streamed=True):
        info = queue.read(folder/'run.json')
        device = self.jobs.index(Path(info['commands'][slot][1]).parent.name)
        with (super().install(folder, slot, queue, streamed=streamed),
              attestation(slot, queue, device), install(folder, slot, queue, device)):
            yield

    def score_blocks(self, job, files, clock, evidence):
        """After duplex verification, close on the later save of every round."""
        runs = clock['runs']
        require(len(runs) == 2 and all(run['start_iteration'] == 0 and run['end_iteration'] == 240
                                      for run in runs) and set(evidence) == set(range(480)),
                'Incomplete or restarted sweep')
        ends = [event for run in runs for event in run['events'] if event['event'] == 'saved']
        saves = {event['index']: event['clock'] for event in ends}
        require(len(ends) == 480 and saves.keys() == evidence.keys()
                and all(isfinite(saves[j]) and saves[j] > (saves[j-1] if j else clock['start'])
                        for j in range(480)), 'Incomplete or unordered sweep saves')
        decisions = []
        for j in range(480):
            i, slot = divmod(j, 2)
            lane = f'lane{slot}'
            row = json.loads(files[f'{lane}/{i:04d}.ready.json'])
            require(self.verify_marker(row, job, lane, i) == evidence[j], 'Changed sweep evidence')
            log = row['log']
            count = log[-4]['decisions']
            require(type(count) is int and count > 0 and log[-4]['iteration'] == i
                    and log[-3]['ppo']['choices'] == log[-2]['ppo']['choices'] == count,
                    'Wrong verified decisions')
            decisions.append(count)
        blocks = []
        for start in range(16, 240, 16):
            j = 2*start
            rows = [evidence[k] for k in range(j, j+32)]
            mode = compact(self.jobs.index(job), start)
            require(all(row['compact_referee'] is mode for row in rows), 'Mixed verifier block')
            # Trim one round from either edge, leaving the internal boundary
            # between the old eight-round builder blocks intact.
            blocks.append(dict(start=start, compact=mode,
                               unix_start=clock['unix_start']+(saves[j-1]-clock['start']),
                               seconds=saves[j+31]-saves[j-1], games=32*432,
                               decisions=sum(decisions[j:j+32]), interior_s=saves[j+29]-saves[j+1],
                               interior_games=28*432, interior_decisions=sum(decisions[j+2:j+30]),
                               repairs=sum(row['fallback'] for row in rows),
                               joined=sum(row['credit_stage']['joined'] for row in rows)))
        return blocks
