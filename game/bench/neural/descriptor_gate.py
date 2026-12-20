"""E849. Cross frame storage on indexed production actors. Retain the E844 gates.

Imported on the operator without Torch. Only the child runs install(), and
only after its sealed modules become active does it import descriptor_carry.
"""
from contextlib import ExitStack, contextmanager
from pathlib import Path
from unittest.mock import patch

import stock_gate
from stock_gate import LANES, LIBRARY, enabled, require


def _indexed(device, i):
    enabled(device, i)  # Check the cursor even on the initial eight updates.
    return True


class Crossover(stock_gate.Crossover):
    def verify_marker(self, row, job, lane, i, *, smoke=False):
        # The two-game CPU rehearsal uses the stock driver. Every real
        # primary uses the indexed driver, including the row-copy control.
        with patch.object(stock_gate, 'enabled', enabled if smoke else _indexed):
            tag = super().verify_marker(row, job, lane, i, smoke=smoke)
        carry = enabled(self.jobs.index(job), i)
        audit = row['log'][0]
        stage = row.get('stage')
        require(type(audit.get('replayed')) is list and audit.get('streamed') is True
                and audit['verified'] == tag['arena']['games'], 'Missing verification')
        require(type(stage) is dict and set(stage) == {'carry', 'fallback', 'frames', 'rows'}
                and stage['carry'] is carry and stage['fallback'] is (carry and bool(audit['replayed']))
                and type(stage['frames']) is type(stage['rows']) is int
                and stage['frames'] == (tag['primary']['frames'] if carry else 0)
                and stage['rows'] == (tag['primary']['rows'] if carry else 0),
                'Wrong descriptor or repair evidence')
        return dict(tag, **stage)

    def blocks(self, job, files, clock):
        blocks = super().blocks(job, files, clock)
        for block in blocks:
            require(block.pop('indexed') is True, 'Expected indexed production uploads')
            block['carry'] = enabled(self.jobs.index(job), block['start'])
        return blocks

    @contextmanager
    def install(self, folder, slot, queue, *, streamed=False):
        import early_duplex
        require(streamed is True, 'Descriptor treatment requires streamed PPO')
        info = queue.read(folder/'run.json')
        lane = Path(info['commands'][slot][1])
        device = self.jobs.index(lane.parent.name)
        cursor = info['starts'][slot]
        smoke = info['smoke']
        require(type(smoke) is bool and lane.name == LANES[slot], 'Invalid descriptor worker')
        original = early_duplex.EarlyGate.play
        current = None
        builder = None

        def play(gate, original_play, *args, simulator, **kwargs):
            nonlocal current, builder
            if smoke:
                return original(gate, original_play, *args, simulator=simulator, **kwargs)
            require(gate.index == 2*cursor+slot, 'Descriptor cursor drift')
            if not simulator.shadow:
                require(current is not None, 'Replacement without a primary')
                current.repair()
                return original(gate, original_play, *args, simulator=simulator, **kwargs)

            from descriptor_carry import Update
            import streaming_resident
            require(current is None and not kwargs.get('pinned_readback') and not kwargs.get('pipeline'),
                    'Expected one blocking indexed actor')
            if builder is None:
                builder = streaming_resident.stage

                def stage(*a, **kw):
                    require(current is not None and gate.step == 3 and 'verified' in gate.windows[gate.index],
                            'Unverified descriptor stage')
                    return current.stage(builder, *a, **kw)

                hooks.enter_context(patch.object(streaming_resident, 'stage', stage))
            current = Update(enabled(device, cursor))
            with current.collect():
                return original(gate, original_play, *args, simulator=simulator, **kwargs)

        def receipt(path, row):
            nonlocal current, cursor
            require(path == lane/f'{cursor:04d}.ready.json' and 'stage' not in row, 'Wrong descriptor marker')
            if smoke:
                proof = dict(carry=False, fallback=False, frames=0, rows=0)
            else:
                require(current is not None and current.staged, 'Missing descriptor stage')
                proof = current.receipt
            publish(path, dict(row, stage=proof))
            current = None
            cursor += 1

        with (ExitStack() as hooks,
              patch.object(stock_gate, 'enabled', enabled if smoke else _indexed),
              patch.object(early_duplex.EarlyGate, 'play', play),
              super().install(folder, slot, queue, streamed=True)):
            publish = queue.receipt
            with patch.object(queue, 'receipt', receipt):
                yield
        require(current is None, 'Incomplete descriptor update')
