"""E1100. Verify the single-factor schedule, actual seals and full save boundaries."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_gate
import credit_stage
import descriptor_carry
import duplex_worker
import queue_sweep as worker
import sweep_gate as gate
import sweep_referee
from test_cache_gate import marker as previous
from test_circuit_activity import crossover
from test_credit_stage import SPEC, sample, stream, stub


PLAN = worker.CROSSOVER


def marker(device, slot, i, *, repair=False, smoke=False):
    row = previous(device, slot, i, repair=repair, smoke=smoke)
    job = PLAN.jobs[device]
    row['upload']['job'] = job
    row['referee']['seed'] = f'{job}-{slot}/{i}/0'
    row['compact_referee'] = not row['compact_referee']
    if not smoke:
        row['credit_stage']['library'] = gate.PIN
    return row


class Sweep(unittest.TestCase):
    def test_absolute_assignment_and_repair(self):
        self.assertEqual(PLAN.jobs, ('sweep-a', 'sweep-b'))
        self.assertEqual(worker.REFEREE, sweep_referee.SCRIPTS)
        gate.check_libraries({gate.LIBRARY: gate.PIN}.__getitem__)
        with self.assertRaisesRegex(ValueError, 'library'):
            gate.check_libraries(lambda _: cache_gate.CACHE_PIN)
        for device, job in enumerate(PLAN.jobs):
            for slot in (0, 1):
                lane = f'lane{slot}'
                for i in range(240):
                    row = marker(device, slot, i, repair=i%41 == 0)
                    proof = PLAN.verify_marker(row, job, lane, i)
                    self.assertIs(proof['compact_referee'], not cache_gate.compact(device, i))
                    self.assertIs(proof['credit_stage']['joined'], i%41 != 0)
                row = marker(device, slot, 0, smoke=True)
                PLAN.verify_marker(row, job, lane, 0, smoke=True)
                row['credit_stage'] = marker(device, slot, 0)['credit_stage']
                with self.assertRaises(ValueError):
                    PLAN.verify_marker(row, job, lane, 0, smoke=True)
        for field, replacement in [('compact_referee', False), ('compact_referee', 1),
                                   ('credit_stage', None), ('completed', {})]:
            row = marker(0, 0, 16)
            row[field] = replacement
            with self.assertRaises(ValueError):
                PLAN.verify_marker(row, 'sweep-a', 'lane0', 16)
        row = marker(0, 0, 16)
        row['credit_stage']['library'] = cache_gate.CACHE_PIN
        with self.assertRaisesRegex(ValueError, 'credit stage'):
            PLAN.verify_marker(row, 'sweep-a', 'lane0', 16)

    def test_every_block_includes_both_lanes_and_its_repairs(self):
        tape = json.dumps([[0]]*350 + [[0, 0]]*14 + [[0, 0, 0]]*20 + [[0]]*48).encode()
        for device, job in enumerate(PLAN.jobs):
            files, clock = crossover(device)
            for run in clock['runs']:
                run.update(start_iteration=0, end_iteration=240)
            for j in range(480):
                i, slot = divmod(j, 2)
                row = marker(device, slot, i, repair=j in (31, 32, 63, 64))
                stem = f'lane{slot}/{i:04d}'
                row['log'][1]['decisions'] = 100+j
                row['log'][2:2] = [dict(ppo=dict(choices=100+j))]*2
                files[stem+'.ready.json'] = json.dumps(row)
                files[stem+'.choices.json'] = tape
            evidence = PLAN.verify_archive(job, files)
            blocks = PLAN.score_blocks(job, files, clock, evidence)
            self.assertEqual([b['start'] for b in blocks], list(range(16, 240, 16)))
            self.assertEqual(sum(b['compact'] for b in blocks), 7)
            self.assertEqual([b['compact'] for b in blocks[:4]], [not device, bool(device),
                                                                             bool(device), not device])
            self.assertTrue(all(b['games'] == 13824 and b['interior_games'] == 12096
                                and b['seconds'] == 48 and b['interior_s'] == 42 for b in blocks))
            self.assertEqual(blocks[0]['decisions'], sum(range(132, 164)))
            self.assertEqual(blocks[0]['interior_decisions'], sum(range(134, 162)))
            self.assertEqual([(b['repairs'], b['joined']) for b in blocks[:2]], [(2, 30), (1, 31)])
            with patch.dict(clock['runs'][1], start_iteration=10), self.assertRaisesRegex(ValueError, 'restarted'):
                PLAN.score_blocks(job, files, clock, evidence)
            with patch.dict(evidence[32], compact_referee=bool(device)), self.assertRaisesRegex(
                    ValueError, 'Changed sweep'):
                PLAN.score_blocks(job, files, clock, evidence)
            row = json.loads(files['lane0/0016.ready.json'])
            row['log'][-2]['ppo']['choices'] -= 1
            files['lane0/0016.ready.json'] = json.dumps(row)
            with self.assertRaisesRegex(ValueError, 'verified decisions'):
                PLAN.score_blocks(job, files, clock, evidence)

    def test_persistent_seals_and_ordinary_builder_after_resume(self):
        class Audit:
            def finish(self):
                self._finished = True

        lane = Path('sweep-b/lane1')
        info = dict(commands=[[], ['run', str(lane)]], starts=[32, 31], smoke=False)
        queue = SimpleNamespace(read=lambda _: info, receipt=Mock())
        published = queue.receipt
        phase = SimpleNamespace(windows={})

        def primary(*, simulator):
            phase.trial = descriptor_carry.Update(True)
            phase.trial.base.storage = storage
            return results, histories

        phase.play = primary
        builder = stub()
        with (patch.dict(sys.modules, native_audit=SimpleNamespace(StreamAudit=Audit)),
              patch.object(duplex_worker, '_Gate', return_value=phase),
              patch.object(credit_stage, 'Builder', return_value=builder) as load,
              patch.object(stream, '_Cache', return_value=SimpleNamespace()),
              patch.object(stream, '_Layout', return_value='joined'),
              gate.attestation(1, queue, 1), gate.install(Path('folder'), 1, queue, 1)):
            duplex_worker._Gate()
            load.assert_called_once_with(gate.LIBRARY, gate.PIN)
            for i in (31, 32):
                phase.index, phase.step = 2*i+1, 2
                phase.windows[phase.index] = dict(primary_end=1.)
                storage, results, histories, sequences = sample()
                phase.play(simulator=SimpleNamespace(shadow=True))
                trial = phase.trial
                self.assertIs(trial.flight.builder, builder)
                with self.assertRaisesRegex(ValueError, 'Unverified'):
                    trial.stage(None, sequences, SPEC, 'cpu', None)
                audit = Audit()
                audit.raw = json.dumps(dict(seed=f'sweep-b-1/{i}/0'))
                audit.compact = i == 32
                audit.finish()
                phase.step = 3
                phase.windows[phase.index]['verified'] = 2.
                self.assertEqual(trial.stage(None, sequences, SPEC, 'cpu', None), 'joined')
                queue.receipt(lane/f'{i:04d}.ready.json', {})
                sent = published.call_args.args[1]
                self.assertIs(sent['compact_referee'], audit.compact)
                self.assertEqual(sent['credit_stage']['library'], gate.PIN)
        self.assertEqual(builder.build.call_count, 2)
        self.assertEqual(builder.free.call_count, 2)


if __name__ == '__main__':
    unittest.main()
