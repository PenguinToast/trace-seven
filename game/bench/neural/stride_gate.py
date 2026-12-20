"""E901. Require the actual persistent verdict before publishing an update.

Keep the indexed actor and descriptor retention fixed. Switch verifier
projection for both learners together on complementary GPU schedules.
"""
from contextlib import ExitStack, contextmanager
import json
from pathlib import Path
from unittest.mock import patch

import completed_gate
import descriptor_gate
import stock_gate
from stock_gate import require
from completed_gate import overlap as assigned


def direct(device, i):
    completed_gate.carry(device, i)
    if i < 16:
        return (i+device) % 2 == 1
    return assigned(device, i)


class Gate(completed_gate.Gate):
    def verify_marker(self, row, job, lane, i, *, smoke=False):
        with patch.object(descriptor_gate, 'enabled', stock_gate.enabled if smoke else completed_gate.carry):
            tag = descriptor_gate.Crossover.verify_marker(self, row, job, lane, i, smoke=smoke)
        proof = row.get('referee')
        require('completed' in row and row['completed'] is None
                and type(proof) is dict and set(proof) == {'direct', 'workers', 'seed'}
                and proof['direct'] is direct(self.jobs.index(job), i)
                and type(proof['workers']) is int and proof['workers'] == (2 if smoke else 12)
                and proof['seed'] == f'{job}-{stock_gate.LANES.index(lane)}/{i}/0',
                'Unexpected independent verifier assignment')
        return dict(tag, referee=proof)

    @contextmanager
    def install(self, folder, slot, queue, *, streamed=True):
        import duplex_worker
        info = queue.read(folder/'run.json')
        lane = Path(info['commands'][slot][1])
        cursor = info['starts'][slot]
        pending = None

        def setup(*args, **kwargs):
            # The child has just selected the authenticated native_audit.
            import native_audit
            original = native_audit.StreamAudit.finish

            def finish(audit, *pos, **kw):
                nonlocal pending
                rows = original(audit, *pos, **kw)
                require(pending is None and audit._finished and audit._session is not None
                        and audit.command[-3] == Path(native_audit.__file__).resolve().parents[3]
                        /'referee-source/bench/rust/audit.ts', 'Missing sealed referee')
                pending = dict(direct=audit.direct, workers=audit.width, seed=json.loads(audit.raw)['seed'])
                return rows

            hooks.enter_context(patch.object(native_audit.StreamAudit, 'finish', finish))
            return create(*args, **kwargs)

        def receipt(path, row):
            nonlocal pending, cursor
            require(path == lane/f'{cursor:04d}.ready.json' and 'referee' not in row
                    and pending is not None, 'Missing independent replay')
            publish(path, dict(row, referee=pending))
            cursor += 1
            pending = None

        with (ExitStack() as hooks,
              patch.object(completed_gate, 'overlap', lambda *_: False),
              super().install(folder, slot, queue, streamed=streamed)):
            create, publish = duplex_worker._Gate, queue.receipt
            with patch.object(duplex_worker, '_Gate', setup), patch.object(queue, 'receipt', receipt):
                yield
        require(pending is None, 'Unpublished referee evidence')

    def score_blocks(self, job, files, clock, evidence):
        """Compute with the same block widths as E859 but score the actual referee."""
        import circuit_activity
        require(len(clock['runs']) == 2 and all(run['start_iteration'] == 0
                and run['end_iteration'] == 240 for run in clock['runs'])
                and set(evidence) == set(range(480)), 'Incomplete verifier comparison')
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
            require(all(r['referee']['direct'] is expected for r in rows), 'Mixed verifier block')
            block.update(direct=expected, repairs=sum(r['fallback'] for r in rows))
        return blocks
