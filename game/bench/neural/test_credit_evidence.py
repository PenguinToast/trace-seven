"""E966. Restore the treatment from the absolute cursor and retain repairs."""
from copy import deepcopy
import json
from pathlib import Path
from types import SimpleNamespace
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_gate as gate
from descriptor_carry import Update
from test_circuit_activity import crossover
from test_credit_stage import sample, stub, Flight
from test_descriptor_gate import receipt

JOBS = ('test-a', 'test-b')
PLAN = gate.Gate(JOBS)


def marker(device, i, *, repair=False, retired=False):
    job = JOBS[device]
    row = receipt(job, 'lane0', i % 40, repair=repair)
    row['log'][1]['iteration'] = row['upload']['iteration'] = i
    row['stage'].update(carry=True, fallback=repair, frames=3, rows=486)
    row.update(completed=None, credit_stage=None,
               referee=dict(direct=True, workers=12, seed=f'{job}-0/{i}/0'))
    if i >= 16 and bool(device) != ((i-16)//8 % 4 in (1, 2)):
        timing = {} if retired else dict(submit_s=.05)
        if not repair:
            timing.update(join_s=.4, worker_s=2., worker_cpu_s=1.)
        row['credit_stage'] = dict(library=gate.PIN, submitted=not retired, joined=not repair, timing=timing)
    return row


class Evidence(unittest.TestCase):
    def test_restored_assignment_and_replay_markers(self):
        for device, job in enumerate(JOBS):
            arms = []
            for i in range(240):
                row = marker(device, i)
                parsed = PLAN.verify_marker(row, job, 'lane0', i)
                arms.append(parsed['credit_stage'] is not None)
                row['credit_stage'] = None if arms[-1] else {}
                with self.assertRaises(ValueError):
                    PLAN.verify_marker(row, job, 'lane0', i)
            self.assertEqual(arms[:16], [False]*16)
            self.assertEqual(sum(arms), 112)
        for retired in (False, True):
            row = marker(1, 16, repair=True, retired=retired)
            PLAN.verify_marker(row, JOBS[1], 'lane0', 16)
            row['credit_stage']['joined'] = True
            with self.assertRaises(ValueError):
                PLAN.verify_marker(row, JOBS[1], 'lane0', 16)

    def test_reject_foreign_library_and_inconsistent_clocks(self):
        row = marker(1, 16)
        for field, value in (('library', 'unsealed'), ('submitted', 1), ('joined', False), ('timing', {})):
            altered = deepcopy(row)
            altered['credit_stage'][field] = value
            with self.assertRaises(ValueError):
                PLAN.verify_marker(altered, JOBS[1], 'lane0', 16)
        for error in (-1., True, float('nan')):
            row['credit_stage']['timing']['worker_s'] = error
            with self.assertRaises(ValueError):
                PLAN.verify_marker(row, JOBS[1], 'lane0', 16)
        row = marker(0, 16)
        row['referee']['direct'] = False
        with self.assertRaises(ValueError):
            PLAN.verify_marker(row, JOBS[0], 'lane0', 16)

    def test_save_windows_account_for_both_lanes_and_all_repairs(self):
        files, clock = crossover(1)
        for run in clock['runs']:
            run.update(start_iteration=0, end_iteration=240)
        evidence = {}
        for j in range(480):
            i, lane = divmod(j, 2)
            row = marker(1, i, repair=j == 39)
            epoch = dict(ppo=dict(choices=11+j))
            files[f'lane{lane}/{i:04d}.ready.json'] = json.dumps(
                dict(log=[dict(decisions=11+j), epoch, epoch, {}])).encode()
            evidence[j] = dict(referee=row['referee'], credit_stage=row['credit_stage'], fallback=j == 39)
        blocks = PLAN.score_blocks(JOBS[1], files, clock, evidence)
        self.assertEqual(len(blocks), 28)
        self.assertEqual((blocks[0]['joined'], blocks[0]['repairs'], blocks[0]['seconds']), (15, 1, 16))
        self.assertEqual(blocks[0]['decisions'], sum(range(43, 59)))
        self.assertEqual((blocks[1]['joined'], blocks[1]['seconds']), (0, 32))
        evidence[35]['credit_stage'] = None
        with self.assertRaisesRegex(ValueError, 'Mixed credit'):
            PLAN.score_blocks(JOBS[1], files, clock, evidence)


class Recovery(unittest.TestCase):
    def test_abort_or_replay_wins_over_discarded_worker_error(self):
        for repair in (True, False):
            storage, results, histories, _ = sample()
            base, b = Update(True), stub()
            base.storage = storage
            b.build.side_effect = ValueError('unusable provisional table')
            phase = SimpleNamespace(index=9, step=2, windows={9: dict(primary_end=1.)})
            with self.subTest(repair=repair), self.assertRaisesRegex(RuntimeError, 'original error'):
                with Flight(b) as flight:
                    trial = gate.Trial(base, phase, flight)
                    trial.start(results, histories)
                    if repair:
                        trial.repair()
                        self.assertIsNone(base.storage)
                    raise RuntimeError('original error')
            self.assertTrue(flight.closed)
            b.free.assert_not_called()

    def test_retired_primary_needs_repair_before_staging(self):
        base, b = Update(True), stub()
        base.storage, results, histories, _ = sample()
        results[-1]['winner'] = None
        phase = SimpleNamespace(index=9, step=2, windows={9: dict(primary_end=1.)})
        with Flight(b) as flight:
            trial = gate.Trial(base, phase, flight)
            trial.start(results, histories[:-2])
            self.assertFalse(trial.submitted)
            phase.step = 3
            phase.windows[9]['verified'] = 2.
            with self.assertRaisesRegex(ValueError, 'Unrepaired'):
                trial.stage(None, None, None, 'cpu', None)
            b.build.assert_not_called()


if __name__ == '__main__':
    unittest.main()
