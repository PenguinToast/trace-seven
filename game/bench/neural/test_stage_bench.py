"""The staged seat data must be interchangeable on all normal update paths."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import credit
from resident import Resident, Schedule
from stage_bench import SeatResident, check_updates, fingerprint, stage
from test_belief_loss import SPEC, learner, seat


class StagingTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_tail_repeats_block_history_and_successors_after_shuffling(self):
        a, b = seat(0), seat(1)
        b.rows, b.behavior = b.rows[:1], b.behavior[:1]
        credit(b, .8, .95)
        data = [a, b], SPEC, 3, torch.device('cpu')
        stock = Resident(*data, beliefs=False)
        staged = SeatResident(*data)
        self.assertEqual(fingerprint(stock), fingerprint(staged))
        self.assertEqual(staged.info[:, 5].tolist(), [1, 2, 3, 4, 6, 6])
        self.assertEqual(staged.rows.tolist(), [[0, 1, 2], [3, 4, 4], [5, 5, 5]])
        self.assertEqual(staged.valid.sum().item(), 6)
        chunks = [[(b, 0), (a, 3)], [(a, 0)]]
        schedule = Schedule(staged, chunks)
        for blocks in schedule.chunks:
            torch.testing.assert_close(schedule.gather(blocks, 3, False),
                                       stock.gather(blocks, 3, False), rtol=0, atol=0, check_stride=True)
        staged.hidden[1, 0] += 1
        self.assertNotEqual(fingerprint(stock), fingerprint(staged))

    def test_instrumentation_covers_complete_tables_without_touching_inputs(self):
        seqs = [seat(0), seat(1)]
        before = [row.tobytes() for s in seqs for row in s.rows]
        reference = None
        for arm in ('stock', 'seat'):
            for profiled in (False, True):
                report = stage(seqs, SPEC, 4, torch.device('cpu'), arm, profiled)
                reference = reference or report['sha256']
                self.assertEqual(report['sha256'], reference)
                self.assertEqual(report['upload_s'], 0)
                if profiled:
                    self.assertGreaterEqual(report['joined_bytes'], 10 * 4 * 32 * 2)
                    self.assertAlmostEqual(report['host_s'], report['join_s'] + report['other_host_s'])
        self.assertEqual(before, [row.tobytes() for s in seqs for row in s.rows])

    def test_two_updates_preserve_optimizer_and_reject_changed_credit(self):
        net, opt = learner()
        args = SimpleNamespace(length=3, batch=6, epochs=2, device='cpu', seed=11,
                               entropy=.003, kl_penalty=.2, belief_mode='none', bucket=True)
        capture = net, opt, [seat(1), seat(0)], args
        report = check_updates(capture)
        self.assertEqual(report['steps'], [10, 10])
        self.assertEqual(report['choices'], [8, 8])
        self.assertFalse(opt.state)
        original = SeatResident.__init__

        def damaged(self, *a, **kw):
            original(self, *a, **kw)
            self.targets[0, 0] += 1

        with patch.object(SeatResident, '__init__', damaged), self.assertRaisesRegex(RuntimeError, 'AdamW'):
            check_updates(capture)

    def test_reject_malformed_rows_and_unsupported_layout(self):
        seq = seat(0)
        with self.assertRaisesRegex(ValueError, 'dense'):
            SeatResident([seq], SPEC, 2, 'cpu', share_board=True)
        seq.rows[0] = np.append(seq.rows[0], np.int16(-1))
        with self.assertRaisesRegex(ValueError, 'Incompatible'):
            SeatResident([seq], SPEC, 2, 'cpu')


if __name__ == '__main__':
    unittest.main()
