"""E856. Compare overlapping completed-game packing against descriptor carry.

The authenticated worker owns every training input. The operator can check
the assignment and receipt without importing Torch or loading a shared object.
Both learners sharing a GPU use the same path in each eight-update block.
"""
from contextlib import contextmanager, ExitStack
from inspect import unwrap
import json
from pathlib import Path
from unittest.mock import patch

from circuit_gate import _adapt, ROUNDS
import descriptor_gate
import stock_gate
from stock_gate import require


LIBRARY = Path('.neural/libcompleted_stream.so')
PIN = 'bad46bf2465e10ef58b61b17ef44fb4a55f3c1c9cf19a53858a2248115f5a403'


def carry(device, i):
    require(type(device) is int and device in (0, 1) and type(i) is int and 0 <= i < ROUNDS,
            'Invalid completed-game cursor')
    return True


def overlap(device, i):
    carry(device, i)
    return i >= 16 and (((i - 16)//8 % 4 in (1, 2)) != bool(device))


class Gate(descriptor_gate.Crossover):
    def verify_marker(self, row, job, lane, i, *, smoke=False):
        with patch.object(descriptor_gate, 'enabled', stock_gate.enabled if smoke else carry):
            tag = super().verify_marker(row, job, lane, i, smoke=smoke)
        enabled = not smoke and overlap(self.jobs.index(job), i)
        require('completed' in row, 'Missing packing assignment')
        proof = row['completed']
        if enabled:
            require(type(proof) is dict and set(proof) == {'library', 'submitted', 'ready', 'joined'}
                    and proof['library'] == PIN
                    and type(proof['ready']) is type(proof['submitted']) is int
                    and 0 <= proof['ready'] <= proof['submitted'] <= 432
                    and proof['joined'] is (not tag['fallback'])
                    and (tag['fallback'] or proof['submitted'] == 432),
                    'Incorrect completed-game evidence')
        else:
            require(proof is None, 'Unexpected packer on descriptor control')
        return dict(tag, completed=proof)

    def verify_archive(self, job, files):
        check = _adapt(stock_gate.Crossover.verify_archive, 'range(40)', f'range({ROUNDS})')
        return check(self, job, files)

    def blocks(self, job, files, clock):
        """Use after verifying the uninterrupted duplex clock and both optimizer histories."""
        return self.score_blocks(job, files, clock, self.verify_archive(job, files))

    def score_blocks(self, job, files, clock, evidence):
        """Score previously authenticated markers after tape and clock verification."""
        import circuit_activity
        require(len(clock['runs']) == 2 and all(run['start_iteration'] == 0
                and run['end_iteration'] == ROUNDS for run in clock['runs']), 'Restarted packing trial')
        require(set(evidence) == set(range(2*ROUNDS)), 'Incomplete packing evidence')
        choices = []
        for j in range(2*ROUNDS):
            log = json.loads(files[f'lane{j%2}/{j//2:04d}.ready.json'])['log']
            count = log[-4]['decisions']
            require(type(count) is int and count > 0 and log[-3]['ppo']['choices']
                    == log[-2]['ppo']['choices'] == count, 'Missing accepted choices')
            choices.append(count)
        # Reuse E851's save boundaries and complementary eight-update
        # schedule. Bind each position to the actual per-learner evidence.
        blocks = circuit_activity._blocks(clock, self.jobs.index(job), choices)
        for b in blocks:
            enabled = b.pop('large')
            start = 2*b['start']
            rows = [evidence[j] for j in range(start, start+16)]
            require(all((r['completed'] is not None) is enabled for r in rows), 'Mixed packing block')
            b.update(overlap=enabled, games=16*432, interior_games=12*432,
                     repairs=sum(r['fallback'] for r in rows),
                     ready=sum(r['completed']['ready'] for r in rows) if enabled else None)
        return blocks

    @contextmanager
    def install(self, folder, slot, queue, *, streamed=True):
        import duplex_worker
        info = queue.read(folder/'run.json')
        smoke = info['smoke']
        cursor = info['starts'][slot]
        lane = Path(info['commands'][slot][1])
        device = self.jobs.index(lane.parent.name)
        current = None

        def attach(*args, **kwargs):
            # This is the first point at which the child has set the import
            # path to the sealed training sources. Bind only in this process.
            gate = create(*args, **kwargs)
            if smoke:
                return gate
            import completed_carry
            import descriptor_carry
            ordinary = descriptor_carry.Update

            def collector(retain):
                nonlocal current
                require(retain is True and current is None and gate.index == 2*cursor+slot,
                        'Missing descriptor retention or overlapping primaries')
                if not overlap(device, cursor):
                    return ordinary(True)
                current = completed_carry.Update(LIBRARY)
                return current

            hooks.enter_context(patch.object(descriptor_carry, 'Update', collector))
            return gate

        def receipt(path, row):
            nonlocal current, cursor
            require('completed' not in row and path == lane/f'{cursor:04d}.ready.json',
                    'Wrong completed-game marker')
            proof = None
            if current is not None:
                require(current.staged and current.pack is None, 'Unfinished completed-game update')
                proof = current.proof
            publish(path, dict(row, completed=proof))
            current = None
            cursor += 1

        install = _adapt(unwrap(stock_gate.Crossover.install),
                         "if info['smoke'] else 40", f"if info['smoke'] else {ROUNDS}")
        with (ExitStack() as hooks, patch.object(stock_gate.Crossover, 'install', install),
              patch.object(descriptor_gate, 'enabled', stock_gate.enabled if smoke else carry),
              super().install(folder, slot, queue, streamed=streamed)):
            create, publish = duplex_worker._Gate, queue.receipt
            try:
                with patch.object(duplex_worker, '_Gate', attach), patch.object(queue, 'receipt', receipt):
                    yield
            finally:
                # A failed verifier can exit between rollout and stage.
                if current is not None:
                    current.close()
        require(current is None, 'Uncommitted completed-game update')
