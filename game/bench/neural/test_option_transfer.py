"""Legitimate information, plan collapse, paired evidence and replication controls."""
import sys
from pathlib import Path
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_policy import Options
import option_transfer as play
import option_transfer_results as results
import plan_learning


class FrozenTransfer(unittest.TestCase):
    def test_every_executed_logit_and_unweighted_mean(self):
        torch.manual_seed(1317)
        head = Options(6)
        head.action.data.normal_()
        moves = torch.randn(4, 9, 6)
        context = torch.randn(4, 6)
        base = torch.randn(4, 9)
        base[:, 8] = -torch.inf
        direct = torch.stack([head(context, moves, base, torch.zeros(4), torch.full((4,), i))[0]
                              for i in range(4)], dim=1)
        torch.testing.assert_close(play.scores(base, moves, head), direct, rtol=0., atol=0.)
        torch.testing.assert_close(play.collapse(base, moves, head), direct.mean(1))
        # A softmax-probability mixture is a different intervention.
        self.assertFalse(torch.allclose(play.collapse(base, moves, head).softmax(-1),
                                        direct.softmax(-1).mean(1)))

    def test_reject_privileged_labels_and_changed_clock(self):
        row = np.zeros(52+33+2*36, dtype='<i2')
        row[0:4] = [1, 2, -1, 0]
        row[4:8] = [1, 1, 7, 2]
        row[18], row[-1] = 4, -1
        frame = dict(row=row.tobytes(), count=2, turn=7, main=True)
        play.visible(frame)
        leak = row.copy()
        leak[-1] = 3
        for changed in (dict(turn=6), dict(row=leak.tobytes()), dict(main=False), dict(count=1)):
            with self.assertRaises(ValueError):
                play.visible({**frame, **changed})

    def test_require_every_arm_rival_and_opening_once(self):
        rows = [dict(j, winner='runner' if j['arm'] == 'grouped' else 'corp')
                for shard in range(play.SHARDS) for i in play.offsets(shard) for j in play.jobs(i)['jobs']]
        wins = results.outcomes(rows[::-1])
        self.assertEqual(wins.shape, (144, 3, 5))
        self.assertEqual(wins.sum(), 432)
        for bad in (rows[:-1], [*rows[:-1], rows[0]], [dict(rows[0], winner='cap'), *rows[1:]]):
            with self.assertRaises(ValueError):
                results.outcomes(bad)

    def test_fresh_seed_retains_exact_registration_order(self):
        streams = set()
        for step in range(plan_learning.BLOCKS):
            old, new = [plan_learning.work({}, list(range(512)), step, repeat=r) for r in (False, True)]
            streams.update([old.pop('seed'), new.pop('seed')])
            self.assertEqual(old, new)
        self.assertEqual(len(streams), 16)


if __name__ == '__main__':
    unittest.main()
