"""E1019. Exercise absolute assignment, direct replay and the two host builders."""
from contextlib import nullcontext
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, call, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_gate as gate
import credit_stage
import descriptor_carry
import duplex_worker
from test_circuit_activity import crossover
from test_credit_stage import SPEC, sample, stream, stub
from test_descriptor_gate import receipt


JOBS = ('test-a', 'test-b')
PLAN = gate.Gate(JOBS)


def marker(device, slot, i, *, repair=False, smoke=False):
    job, lane = JOBS[device], f'lane{slot}'
    row = receipt(job, lane, i % 40, repair=repair)
    row['log'][1]['iteration'] = row['upload']['iteration'] = i
    row.update(completed=None, credit_stage=None, compact_referee=gate.compact(device, i),
               referee=dict(direct=True, workers=2 if smoke else 12, seed=f'{job}-{slot}/{i}/0'))
    if smoke:
        row['upload'].update(indexed=False, primary=None, arena=dict(games=2, batches=1, neural_steps=2))
        row['log'][1]['games'] = row['log'][0]['verified'] = 2
        row['stage'].update(carry=False, frames=0, rows=0)
    else:
        row['stage'].update(carry=True, fallback=repair, frames=3, rows=486)
        cache = i >= 16 and bool(device) != ((i-16)//8 % 4 in (1, 2))
        timing = dict(submit_s=.05)
        if not repair:
            timing.update(join_s=.1, worker_s=1., worker_cpu_s=.9)
        row['credit_stage'] = dict(library=gate.CACHE_PIN if cache else gate.PIN,
                                   submitted=True, joined=not repair, timing=timing)
    return row


class Evidence(unittest.TestCase):
    def test_both_pins_and_all_absolute_cursors(self):
        expected = dict(gate.LIBRARIES)
        self.assertEqual(len(set(expected.values())), 2)
        gate.check_libraries(expected.__getitem__)
        for path in expected:
            with patch.dict(expected, {path: 'bad'}), self.assertRaisesRegex(ValueError, 'library'):
                gate.check_libraries(expected.__getitem__)
        for device, job in enumerate(JOBS):
            for slot in range(2):
                lane = f'lane{slot}'
                pins = []
                for i in range(240):
                    row = marker(device, slot, i)
                    proof = PLAN.verify_marker(row, job, lane, i)['credit_stage']
                    pins.append(proof['library'])
                    proof['library'] = gate.PIN if pins[-1] == gate.CACHE_PIN else gate.CACHE_PIN
                    with self.assertRaisesRegex(ValueError, 'credit stage'):
                        PLAN.verify_marker(row, job, lane, i)
                    with patch.dict(row, compact_referee=not row['compact_referee']), self.assertRaisesRegex(
                            ValueError, 'compact referee'):
                        proof['library'] = pins[-1]
                        PLAN.verify_marker(row, job, lane, i)
                self.assertEqual(pins[:16], [gate.PIN]*16)
                self.assertEqual(pins.count(gate.CACHE_PIN), 112)

    def test_client_seal_binding_and_compact_switches(self):
        class Audit:
            def finish(self):
                self._finished = True
                return 'checked'

        device, slot = 0, 1
        lane = Path('cache-a/lane1')
        q = SimpleNamespace(receipt=Mock())
        captured = q.receipt
        for event in ('wrong-mode', 'wrong-seed', 'skipped', 'normal'):
            case = self.assertRaises(ValueError) if event != 'normal' else nullcontext()
            with (case, patch.dict(sys.modules, native_audit=SimpleNamespace(StreamAudit=Audit)),
                  patch.object(duplex_worker, '_Gate'), gate.attestation(slot, q, device)):
                duplex_worker._Gate()
                for i, expected in ((0, False), (1, True), (31, False), (32, True), (63, True), (64, False)):
                    seed = f'cache-a-{slot}/{i}/0'
                    obj = Audit()
                    obj.compact = not expected if event == 'wrong-mode' else expected
                    obj.raw = json.dumps(dict(seed=seed if event != 'wrong-seed' else 'cache-b-1/0/0'))
                    if event != 'skipped':
                        self.assertEqual(obj.finish(), 'checked')
                    q.receipt(lane/f'{i:04d}.ready.json', {})
                    self.assertIs(captured.call_args.args[1]['compact_referee'], expected)
        self.assertEqual(captured.call_count, 6)

    def test_direct_smoke_and_corrupt_repair(self):
        job = JOBS[1]
        row = marker(1, 0, 0, smoke=True)
        PLAN.verify_marker(row, job, 'lane0', 0, smoke=True)
        row['credit_stage'] = marker(1, 0, 0)['credit_stage']
        with self.assertRaises(ValueError):
            PLAN.verify_marker(row, job, 'lane0', 0, smoke=True)
        for i in (15, 16):
            row = marker(1, 0, i, repair=True)
            proof = row['credit_stage']
            for field, bad in (('joined', True), ('submitted', False), ('timing', {'submit_s': float('nan')})):
                with patch.dict(proof, {field: bad}), self.assertRaises(ValueError):
                    PLAN.verify_marker(row, job, 'lane0', i)
            with patch.dict(row, credit_stage=None), self.assertRaises(ValueError):
                PLAN.verify_marker(row, job, 'lane0', i)
            row['referee']['direct'] = False
            with self.assertRaisesRegex(ValueError, 'verifier'):
                PLAN.verify_marker(row, job, 'lane0', i)

    def test_save_windows_require_both_arms_and_an_unbroken_clock(self):
        files, clock = crossover(1)
        for run in clock['runs']:
            run.update(start_iteration=0, end_iteration=240)
        evidence = {}
        for j in range(480):
            i, slot = divmod(j, 2)
            row = marker(1, slot, i, repair=j in (39, 51))
            evidence[j] = PLAN.verify_marker(row, JOBS[1], f'lane{slot}', i)
            epoch = dict(ppo=dict(choices=11+j))
            files[f'lane{slot}/{i:04d}.ready.json'] = json.dumps(dict(log=[dict(decisions=11+j), epoch, epoch, {}]))
        blocks = PLAN.score_blocks(JOBS[1], files, clock, evidence)
        self.assertEqual(len(blocks), 28)
        self.assertEqual([(b['cache'], b['joined'], b['repairs'], b['seconds']) for b in blocks[:2]],
                         [(True, 15, 1, 16), (False, 15, 1, 32)])
        self.assertEqual(blocks[0]['decisions'], sum(range(43, 59)))
        with patch.dict(clock['runs'][1], start_iteration=16), self.assertRaisesRegex(ValueError, 'Incomplete'):
            PLAN.score_blocks(JOBS[1], files, clock, evidence)
        evidence[35]['credit_stage']['library'] = gate.PIN
        with self.assertRaisesRegex(ValueError, 'credit stage'):
            PLAN.score_blocks(JOBS[1], files, clock, evidence)


class Dispatch(unittest.TestCase):
    def run_child(self, start, modes):
        # Exercise the real collector, asynchronous Flight and ordinary repair
        # path on CPU. Stub only the C ABI and final resident layout copies.
        folder, lane = Path('session'), Path('test-b/lane1')
        info = dict(commands=[[], ['workload', str(lane)]], starts=[start+1, start], smoke=False)
        queue = SimpleNamespace(read=lambda _: info, receipt=Mock())
        publish = queue.receipt
        builders = (stub(), stub())
        phase = SimpleNamespace(windows={})

        def primary(*, simulator):
            phase.trial = descriptor_carry.Update(True)
            phase.trial.base.storage = storage
            return results, histories

        phase.play = primary
        with (patch.object(duplex_worker, '_Gate', return_value=phase),
              patch.object(credit_stage, 'Builder', side_effect=builders) as load,
              patch.object(stream, '_Cache', return_value=SimpleNamespace()),
              patch.object(stream, '_Layout', return_value='joined'),
              gate.install(folder, 1, queue, 1)):
            duplex_worker._Gate()
            self.assertEqual(load.call_args_list, [call(*entry) for entry in gate.LIBRARIES])
            for i, mode in enumerate(modes, start):
                phase.index, phase.step = 2*i+1, 2
                phase.windows[phase.index] = dict(primary_end=1.)
                storage, results, histories, sequences = sample()
                if mode == 'retire':
                    results[-1]['winner'] = None
                phase.play(simulator=SimpleNamespace(shadow=True))
                trial = phase.trial
                expected = gate.assigned(1, i)
                self.assertIs(trial.flight.builder, builders[expected])
                with self.assertRaisesRegex(ValueError, 'Unverified'):
                    trial.stage(None, sequences, SPEC, 'cpu', None)
                if mode == 'abort':
                    self.aborted = trial.flight, publish
                    raise RuntimeError('audit interrupted')
                repair = mode in ('repair', 'retire')
                if repair:
                    trial.repair()
                phase.step = 3
                phase.windows[phase.index]['verified'] = 2.
                ordinary = Mock(return_value='fresh')
                out = trial.stage(ordinary, sequences, SPEC, 'cpu', None)
                self.assertEqual(out, 'fresh' if repair else 'joined')
                self.assertEqual(ordinary.call_count, int(repair))
                row = marker(1, 1, i, repair=repair)
                del row['credit_stage']
                queue.receipt(lane/f'{i:04d}.ready.json', row)
                sent = publish.call_args.args[1]
                proof = PLAN.verify_marker(sent, JOBS[1], 'lane1', i)['credit_stage']
                self.assertIs(proof['submitted'], mode != 'retire')
                self.assertIs(proof['joined'], not repair)
        for b in builders:
            self.assertEqual(b.build.call_count, b.free.call_count)
        return queue.receipt.call_count

    def test_abort_and_resume_across_switches(self):
        original = descriptor_carry.Update
        with self.assertRaisesRegex(RuntimeError, 'audit interrupted'):
            self.run_child(16, ['abort'])
        flight, publish = self.aborted
        publish.assert_not_called()
        self.assertTrue(flight.closed)
        flight.builder.free.assert_called_once_with(31)
        self.assertIs(descriptor_carry.Update, original)
        self.assertEqual(self.run_child(16, ['join', 'repair', 'retire']), 3)
        self.assertEqual(self.run_child(23, ['join', 'join', 'repair', 'retire']), 4)

    def test_smoke_does_not_open_either_library(self):
        lane = Path('test-a/lane0')
        info = dict(commands=[['workload', str(lane)]], starts=[0, 0], smoke=True)
        queue = SimpleNamespace(read=lambda _: info, receipt=Mock())
        with (patch.object(duplex_worker, '_Gate'), patch.object(credit_stage, 'Builder') as load,
              gate.install(Path('session'), 0, queue, 0)):
            duplex_worker._Gate()
            queue.receipt(lane/'0000.ready.json', {})
        load.assert_not_called()
        self.assertEqual(queue.receipt.call_args.args[1], dict(credit_stage=None))


if __name__ == '__main__':
    unittest.main()
